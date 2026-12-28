use crate::event::InstancePayloadType;
use crate::event::emit::{
    emit_instance, emit_instance_groups_changed, emit_onboarding_checklist,
};
use crate::state::{
    OnboardingChecklistItem, Settings, mark_onboarding_checklist_item,
};
use crate::{ErrorKind, State};
use chrono::Utc;
use fs4::tokio::AsyncFileExt;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use sqlx::{Connection, Row, SqliteConnection};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, UNIX_EPOCH};
use tokio::sync::Mutex;

const SYNC_CONFIG_FILE_NAME: &str = "original_instance_sync.json";
const BACKGROUND_SYNC_INTERVAL_SECS: u64 = 10;

static SYNC_MUTEX: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static SYNC_CONFIG_CACHE: LazyLock<
    tokio::sync::RwLock<Option<(PathBuf, OriginalInstanceSyncConfig)>>,
> = LazyLock::new(|| tokio::sync::RwLock::new(None));
static WATCHER_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OriginalLauncherInfo {
    pub path: String,
    pub exists: bool,
    pub has_db: bool,
    pub is_currently_linked: bool,
    pub is_locked_by_other_process: bool,
    pub instances_count: i64,
    pub instance_names_preview: Vec<String>,
    pub minecraft_accounts: Vec<String>,
    pub modrinth_accounts_count: i64,
    pub skins_count: i64,
    pub java_versions_count: i64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OriginalLauncherSyncResult {
    pub linked_directory: Option<String>,
    pub instances_synced: i64,
    #[serde(default)]
    pub instances_added: i64,
    #[serde(default)]
    pub instances_updated: i64,
    #[serde(default)]
    pub instances_removed: i64,
    pub minecraft_accounts_imported: i64,
    pub modrinth_accounts_imported: i64,
    pub skins_imported: i64,
    pub requires_restart: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackedOriginalInstance {
    pub path: String,
    pub source_modified: i64,
    pub source_last_played: Option<i64>,
    pub source_name: String,
    pub source_icon_path: Option<String>,
    pub source_applied_content_set_id: Option<String>,
    pub source_install_stage: String,
    pub source_content_entries_count: i64,
    pub source_files_count: i64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct OriginalInstanceSyncConfig {
    pub auto_sync_enabled: bool,
    pub mirror_deletions: bool,
    pub source_dir: Option<String>,
    pub last_source_fingerprint: Option<String>,
    pub last_sync_at: Option<String>,
    pub last_added: i64,
    pub last_updated: i64,
    pub last_removed: i64,
    pub last_error: Option<String>,
    pub tracked_instances: HashMap<String, TrackedOriginalInstance>,
}

impl Default for OriginalInstanceSyncConfig {
    fn default() -> Self {
        Self {
            auto_sync_enabled: true,
            mirror_deletions: true,
            source_dir: None,
            last_source_fingerprint: None,
            last_sync_at: None,
            last_added: 0,
            last_updated: 0,
            last_removed: 0,
            last_error: None,
            tracked_instances: HashMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OriginalInstanceSyncStatus {
    pub linked: bool,
    pub source_dir: Option<String>,
    pub auto_sync_enabled: bool,
    pub mirror_deletions: bool,
    pub tracked_instances_count: usize,
    pub last_sync_at: Option<String>,
    pub last_added: i64,
    pub last_updated: i64,
    pub last_removed: i64,
    pub last_error: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OriginalInstancesLiveSyncResult {
    pub source_dir: String,
    pub added: i64,
    pub updated: i64,
    pub removed: i64,
    pub skipped: i64,
    pub unchanged: bool,
    pub synced_at: String,
}

#[derive(Debug, Clone)]
struct InstanceRowMeta {
    id: String,
    path: String,
    name: String,
    modified: i64,
    last_played: Option<i64>,
    submitted_time_played: i64,
    icon_path: Option<String>,
    applied_content_set_id: Option<String>,
    install_stage: String,
    content_entries_count: i64,
    files_count: i64,
}

struct DifferentialSyncOutput {
    source_instances_total: i64,
    added_instances: Vec<(String, String)>,
    updated_ids: Vec<String>,
    removed_instances: Vec<(String, String)>,
    skipped: i64,
    unchanged: bool,
    synced_at: String,
}

const PER_INSTANCE_TABLES: &[&str] = &[
    "instance_links",
    "instance_group_memberships",
    "instance_content_sets",
    "instance_files",
    "instance_content_entries",
    "instance_content_locks",
    "instance_content_update_checks",
    "instance_launch_overrides",
    "instance_icon_configs",
    "instance_quarantines",
    "instance_servers",
    "instance_sync_preferences",
    "instance_sync_checkpoints",
    "instance_game_option_pack_bases",
    "instance_game_option_update_state",
    "instance_server_pack_state",
    "instance_server_projection_entries",
    "hidden_instances",
    "attached_world_data",
    "join_log",
    "screenshots",
    "store_instance_files",
];

const CONTENT_SET_CHILD_TABLES: &[&str] = &[
    "instance_content_set_remote_refs",
    "instance_content_set_sync_state",
];

const GLOBAL_REPLACE_TABLES: &[&str] = &[
    "instance_groups",
    "recent_instance_icon_configs",
    "synced_servers",
    "synced_server_state",
    "sync_feature_settings",
    "synced_game_option_preferences",
    "synced_game_option_state",
    "synced_game_option_values",
    "synced_hotbar_state",
    "game_option_locale_origins",
    "screenshot_groups",
    "screenshot_group_memberships",
];

const GLOBAL_IGNORE_TABLES: &[&str] = &[
    "store_blobs",
    "store_retained_refs",
    "java_versions",
];

const METADATA_KEYS: &[&str] = &[
    "store_layout_version",
    "store_synced_packs_migrated",
    "game_locales_layout_version",
    "store_cache_limit_bytes",
];

fn normalize_path(path: &Path) -> PathBuf {
    crate::util::io::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let a = normalize_path(a);
    let b = normalize_path(b);
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn sync_config_path(settings_dir: &Path) -> PathBuf {
    settings_dir.join(SYNC_CONFIG_FILE_NAME)
}

async fn load_sync_config(settings_dir: &Path) -> OriginalInstanceSyncConfig {
    if let Some((cached_dir, cached_cfg)) = SYNC_CONFIG_CACHE.read().await.as_ref()
        && cached_dir == settings_dir
    {
        return cached_cfg.clone();
    }
    let path = sync_config_path(settings_dir);
    let loaded = match tokio::fs::read(&path).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => OriginalInstanceSyncConfig::default(),
    };
    *SYNC_CONFIG_CACHE.write().await = Some((settings_dir.to_path_buf(), loaded.clone()));
    loaded
}

async fn save_sync_config(
    settings_dir: &Path,
    config: &OriginalInstanceSyncConfig,
) -> crate::Result<()> {
    tokio::fs::create_dir_all(settings_dir).await?;
    let path = sync_config_path(settings_dir);
    let tmp = settings_dir.join(format!("{SYNC_CONFIG_FILE_NAME}.tmp"));
    let json = serde_json::to_vec_pretty(config)?;
    tokio::fs::write(&tmp, &json).await?;
    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&path).await;
    }
    tokio::fs::rename(&tmp, &path).await?;
    *SYNC_CONFIG_CACHE.write().await = Some((settings_dir.to_path_buf(), config.clone()));
    Ok(())
}

async fn file_stamp(path: &Path) -> Option<String> {
    let meta = tokio::fs::metadata(path).await.ok()?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some(format!("{}:{modified}", meta.len()))
}

async fn compute_source_db_fingerprint(source_root: &Path) -> Option<String> {
    let db_stamp = file_stamp(&source_root.join("app.db")).await?;
    let wal_stamp = file_stamp(&source_root.join("app.db-wal"))
        .await
        .unwrap_or_else(|| "none".to_string());
    Some(format!("{db_stamp}|{wal_stamp}"))
}

pub fn default_original_launcher_candidates() -> Vec<PathBuf> {
    let Some(data_dir) = dirs::data_dir() else {
        return Vec::new();
    };
    let all = [
        data_dir.join("ModrinthApp"),
        data_dir.join("com.modrinth.theseus"),
    ];
    let mut with_db = Vec::new();
    let mut existing = Vec::new();
    for path in all {
        if path.join("app.db").is_file() {
            with_db.push(path);
        } else if path.is_dir() {
            existing.push(path);
        }
    }
    with_db.extend(existing);
    with_db
}

fn is_valid_sql_ident(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

async fn table_exists(
    conn: &mut SqliteConnection,
    schema: &str,
    table: &str,
) -> crate::Result<bool> {
    let query_str = match schema {
        "main" => {
            "SELECT COUNT(*) FROM main.sqlite_master WHERE type = 'table' AND name = ?1"
        }
        "ext_src" => {
            "SELECT COUNT(*) FROM ext_src.sqlite_master WHERE type = 'table' AND name = ?1"
        }
        other => {
            return Err(ErrorKind::InputError(format!(
                "Unsupported SQLite schema name: {other}"
            ))
            .into());
        }
    };
    let count: i64 = sqlx::query_scalar(query_str)
        .bind(table)
        .fetch_one(conn)
        .await?;
    Ok(count > 0)
}

async fn table_columns(
    conn: &mut SqliteConnection,
    schema: &str,
    table: &str,
) -> crate::Result<Vec<String>> {
    if !matches!(schema, "main" | "ext_src") || !is_valid_sql_ident(table) {
        return Err(ErrorKind::InputError(format!(
            "Invalid SQLite identifier: {schema}.{table}"
        ))
        .into());
    }
    let query_str = format!("PRAGMA \"{schema}\".table_info(\"{table}\")");
    let rows = sqlx::query(sqlx::AssertSqlSafe(query_str))
        .fetch_all(conn)
        .await?;
    let mut cols = Vec::with_capacity(rows.len());
    for row in rows {
        let name: String = row.try_get("name")?;
        if is_valid_sql_ident(&name) {
            cols.push(name);
        }
    }
    Ok(cols)
}

async fn common_table_columns(
    conn: &mut SqliteConnection,
    table: &str,
) -> crate::Result<Vec<String>> {
    if !is_valid_sql_ident(table)
        || !table_exists(conn, "main", table).await?
        || !table_exists(conn, "ext_src", table).await?
    {
        return Ok(Vec::new());
    }

    let main_cols = table_columns(conn, "main", table).await?;
    let ext_cols: HashSet<String> = table_columns(conn, "ext_src", table)
        .await?
        .into_iter()
        .collect();

    Ok(main_cols
        .into_iter()
        .filter(|col| ext_cols.contains(col))
        .collect())
}

async fn copy_table_common_columns_query(
    conn: &mut SqliteConnection,
    table: &str,
    insert_or_ignore: bool,
    where_filter: Option<(&str, &str)>,
) -> crate::Result<u64> {
    let common = common_table_columns(conn, table).await?;
    if common.is_empty() {
        return Ok(0);
    }

    let cols_sql = common
        .iter()
        .map(|col| format!("\"{col}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let verb = if insert_or_ignore {
        "INSERT OR IGNORE"
    } else {
        "INSERT OR REPLACE"
    };
    let insert_sql = match where_filter {
        Some((where_sql, _)) => format!(
            "{verb} INTO main.\"{table}\" ({cols_sql}) SELECT {cols_sql} FROM ext_src.\"{table}\" WHERE {where_sql}"
        ),
        None => format!(
            "{verb} INTO main.\"{table}\" ({cols_sql}) SELECT {cols_sql} FROM ext_src.\"{table}\""
        ),
    };

    let query = sqlx::query(sqlx::AssertSqlSafe(insert_sql));
    let query = match where_filter {
        Some((_, bind_val)) => query.bind(bind_val),
        None => query,
    };
    let result = query.execute(conn).await?;
    Ok(result.rows_affected())
}

async fn copy_table_common_columns(
    conn: &mut SqliteConnection,
    table: &str,
) -> crate::Result<u64> {
    copy_table_common_columns_query(conn, table, false, None).await
}

async fn read_instance_counts(
    conn: &mut SqliteConnection,
    schema: &str,
    table: &str,
) -> crate::Result<HashMap<String, i64>> {
    if !matches!(schema, "main" | "ext_src")
        || !is_valid_sql_ident(table)
        || !table_exists(conn, schema, table).await?
    {
        return Ok(HashMap::new());
    }
    let cols: HashSet<String> = table_columns(conn, schema, table)
        .await?
        .into_iter()
        .collect();
    if !cols.contains("instance_id") {
        return Ok(HashMap::new());
    }
    let sql = format!(
        "SELECT instance_id, COUNT(*) AS cnt FROM \"{schema}\".\"{table}\" GROUP BY instance_id"
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(&mut *conn)
        .await?;
    let mut map = HashMap::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("instance_id")?;
        let cnt: i64 = row.try_get("cnt")?;
        map.insert(id, cnt);
    }
    Ok(map)
}

async fn read_instance_meta_map(
    conn: &mut SqliteConnection,
    schema: &str,
) -> crate::Result<(HashMap<String, InstanceRowMeta>, HashSet<String>)> {
    if !matches!(schema, "main" | "ext_src") {
        return Err(ErrorKind::InputError(format!(
            "Unsupported SQLite schema name: {schema}"
        ))
        .into());
    }
    if !table_exists(conn, schema, "instances").await? {
        return Ok((HashMap::new(), HashSet::new()));
    }
    let cols: HashSet<String> = table_columns(conn, schema, "instances")
        .await?
        .into_iter()
        .collect();
    if !cols.contains("id") || !cols.contains("path") || !cols.contains("name") {
        return Ok((HashMap::new(), HashSet::new()));
    }

    let select_expr = |col: &str, fallback: &str| -> String {
        if cols.contains(col) {
            format!("\"{col}\"")
        } else {
            format!("{fallback} AS \"{col}\"")
        }
    };

    let sql = format!(
        "SELECT id, path, name, {}, {}, {}, {}, {}, {} FROM \"{schema}\".\"instances\"",
        select_expr("modified", "0"),
        select_expr("last_played", "NULL"),
        select_expr("submitted_time_played", "0"),
        select_expr("icon_path", "NULL"),
        select_expr("applied_content_set_id", "NULL"),
        select_expr("install_stage", "'installed'"),
    );

    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(&mut *conn)
        .await?;
    let entries_counts =
        read_instance_counts(conn, schema, "instance_content_entries").await?;
    let files_counts =
        read_instance_counts(conn, schema, "instance_files").await?;

    let mut map = HashMap::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id")?;
        let path: String = row.try_get("path")?;
        let name: String = row.try_get("name")?;
        let modified: i64 = row.try_get("modified")?;
        let last_played: Option<i64> = row.try_get("last_played")?;
        let submitted_time_played: i64 =
            row.try_get("submitted_time_played")?;
        let icon_path: Option<String> = row.try_get("icon_path")?;
        let applied_content_set_id: Option<String> =
            row.try_get("applied_content_set_id")?;
        let install_stage: String = row.try_get("install_stage")?;
        let content_entries_count =
            entries_counts.get(&id).copied().unwrap_or(0);
        let files_count = files_counts.get(&id).copied().unwrap_or(0);

        map.insert(
            id.clone(),
            InstanceRowMeta {
                id,
                path,
                name,
                modified,
                last_played,
                submitted_time_played,
                icon_path,
                applied_content_set_id,
                install_stage,
                content_entries_count,
                files_count,
            },
        );
    }

    Ok((map, cols))
}

impl InstanceRowMeta {
    fn to_tracked_snapshot(&self) -> TrackedOriginalInstance {
        TrackedOriginalInstance {
            path: self.path.clone(),
            source_modified: self.modified,
            source_last_played: self.last_played,
            source_name: self.name.clone(),
            source_icon_path: self.icon_path.clone(),
            source_applied_content_set_id: self.applied_content_set_id.clone(),
            source_install_stage: self.install_stage.clone(),
            source_content_entries_count: self.content_entries_count,
            source_files_count: self.files_count,
        }
    }
}

struct DiffSchemaCache {
    has_main_instances: bool,
    has_main_content_sets: bool,
    has_ext_content_sets: bool,
    main_table_cols: HashMap<&'static str, HashSet<String>>,
    common_cols_sql: HashMap<&'static str, (HashSet<String>, String)>,
}

impl DiffSchemaCache {
    async fn load(conn: &mut SqliteConnection) -> crate::Result<Self> {
        let has_main_instances = table_exists(conn, "main", "instances").await?;
        let has_main_content_sets =
            table_exists(conn, "main", "instance_content_sets").await?;
        let has_ext_content_sets =
            table_exists(conn, "ext_src", "instance_content_sets").await?;

        let mut main_table_cols = HashMap::new();
        let mut common_cols_sql = HashMap::new();

        let format_cols = |cols: &[String]| {
            cols.iter()
                .map(|c| format!("\"{c}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };

        let instances_common = common_table_columns(conn, "instances").await?;
        if !instances_common.is_empty() {
            let cols_sql = format_cols(&instances_common);
            let col_set = instances_common.into_iter().collect();
            common_cols_sql.insert("instances", (col_set, cols_sql));
        }

        for &table in PER_INSTANCE_TABLES
            .iter()
            .chain(CONTENT_SET_CHILD_TABLES.iter())
        {
            if table_exists(conn, "main", table).await? {
                let cols: HashSet<String> = table_columns(conn, "main", table)
                    .await?
                    .into_iter()
                    .collect();
                main_table_cols.insert(table, cols);
            }
            let common = common_table_columns(conn, table).await?;
            if !common.is_empty() {
                let cols_sql = format_cols(&common);
                let col_set = common.into_iter().collect();
                common_cols_sql.insert(table, (col_set, cols_sql));
            }
        }

        Ok(Self {
            has_main_instances,
            has_main_content_sets,
            has_ext_content_sets,
            main_table_cols,
            common_cols_sql,
        })
    }
}

async fn delete_instance_children_rows(
    conn: &mut SqliteConnection,
    schema: &DiffSchemaCache,
    instance_id: &str,
) -> crate::Result<()> {
    if schema.has_main_content_sets {
        for table in CONTENT_SET_CHILD_TABLES {
            if schema
                .main_table_cols
                .get(table)
                .is_some_and(|cols| cols.contains("content_set_id"))
            {
                let sql = format!(
                    "DELETE FROM main.\"{table}\" WHERE content_set_id IN (SELECT id FROM main.instance_content_sets WHERE instance_id = ?1)"
                );
                sqlx::query(sqlx::AssertSqlSafe(sql))
                    .bind(instance_id)
                    .execute(&mut *conn)
                    .await?;
            }
        }
    }

    for table in PER_INSTANCE_TABLES {
        if schema
            .main_table_cols
            .get(table)
            .is_some_and(|cols| cols.contains("instance_id"))
        {
            let sql = format!("DELETE FROM main.\"{table}\" WHERE instance_id = ?1");
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(instance_id)
                .execute(&mut *conn)
                .await?;
        }
    }

    Ok(())
}

async fn delete_instance_cascade(
    conn: &mut SqliteConnection,
    schema: &DiffSchemaCache,
    instance_id: &str,
) -> crate::Result<()> {
    delete_instance_children_rows(conn, schema, instance_id).await?;
    if schema.has_main_instances {
        sqlx::query("DELETE FROM main.instances WHERE id = ?1")
            .bind(instance_id)
            .execute(conn)
            .await?;
    }
    Ok(())
}

async fn copy_table_with_cached_cols(
    conn: &mut SqliteConnection,
    table: &str,
    cols_sql: &str,
    where_sql: &str,
    bind_val: &str,
) -> crate::Result<u64> {
    let insert_sql = format!(
        "INSERT OR REPLACE INTO main.\"{table}\" ({cols_sql}) SELECT {cols_sql} FROM ext_src.\"{table}\" WHERE {where_sql}"
    );
    let done = sqlx::query(sqlx::AssertSqlSafe(insert_sql))
        .bind(bind_val)
        .execute(conn)
        .await?;
    Ok(done.rows_affected())
}

async fn copy_instance_row_and_children(
    conn: &mut SqliteConnection,
    schema: &DiffSchemaCache,
    instance_id: &str,
) -> crate::Result<()> {
    if let Some((_, cols_sql)) = schema.common_cols_sql.get("instances") {
        let _ = copy_table_with_cached_cols(
            conn,
            "instances",
            cols_sql,
            "id = ?1",
            instance_id,
        )
        .await?;
    }

    for table in PER_INSTANCE_TABLES {
        if let Some((cols, cols_sql)) = schema.common_cols_sql.get(table)
            && cols.contains("instance_id")
        {
            let _ = copy_table_with_cached_cols(
                conn,
                table,
                cols_sql,
                "instance_id = ?1",
                instance_id,
            )
            .await?;
        }
    }

    if schema.has_main_content_sets && schema.has_ext_content_sets {
        for table in CONTENT_SET_CHILD_TABLES {
            if let Some((cols, cols_sql)) = schema.common_cols_sql.get(table)
                && cols.contains("content_set_id")
            {
                let _ = copy_table_with_cached_cols(
                    conn,
                    table,
                    cols_sql,
                    "content_set_id IN (SELECT id FROM ext_src.instance_content_sets WHERE instance_id = ?1)",
                    instance_id,
                )
                .await?;
            }
        }
    }

    Ok(())
}

async fn copy_global_support_tables(
    conn: &mut SqliteConnection,
) -> crate::Result<()> {
    for table in GLOBAL_REPLACE_TABLES {
        let _ = copy_table_common_columns_query(conn, table, false, None).await?;
    }
    for table in GLOBAL_IGNORE_TABLES {
        let _ = copy_table_common_columns_query(conn, table, true, None).await?;
    }

    if table_exists(conn, "main", "app_metadata").await?
        && table_exists(conn, "ext_src", "app_metadata").await?
    {
        let main_cols: HashSet<String> =
            table_columns(conn, "main", "app_metadata")
                .await?
                .into_iter()
                .collect();
        let ext_cols: HashSet<String> =
            table_columns(conn, "ext_src", "app_metadata")
                .await?
                .into_iter()
                .collect();
        if main_cols.contains("key")
            && main_cols.contains("value")
            && main_cols.contains("updated_at")
            && ext_cols.contains("key")
            && ext_cols.contains("value")
            && ext_cols.contains("updated_at")
        {
            for key in METADATA_KEYS {
                sqlx::query(
                    "INSERT OR REPLACE INTO main.app_metadata (key, value, updated_at)
                     SELECT key, value, updated_at FROM ext_src.app_metadata WHERE key = ?1",
                )
                .bind(key)
                .execute(&mut *conn)
                .await?;
            }
        }
    }

    Ok(())
}

async fn check_store_locked(dir: &Path) -> bool {
    let lock_path = dir.join("store.lock");
    if !lock_path.exists() {
        return false;
    }
    let Ok(file) = tokio::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock_path)
        .await
    else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(fs4::TryLockError::WouldBlock) => true,
        Err(fs4::TryLockError::Error(_)) => false,
    }
}

pub async fn inspect_original_launcher_dir(
    source_dir: &Path,
    current_config_dir: Option<&Path>,
) -> crate::Result<OriginalLauncherInfo> {
    let normalized = normalize_path(source_dir);
    let exists = normalized.is_dir();
    let db_path = normalized.join("app.db");
    let has_db = exists && db_path.is_file();
    let is_currently_linked = current_config_dir
        .is_some_and(|current| same_dir(&normalized, current));
    let is_locked_by_other_process = if exists {
        check_store_locked(&normalized).await
    } else {
        false
    };

    let mut info = OriginalLauncherInfo {
        path: normalized.to_string_lossy().into_owned(),
        exists,
        has_db,
        is_currently_linked,
        is_locked_by_other_process,
        instances_count: 0,
        instance_names_preview: Vec::new(),
        minecraft_accounts: Vec::new(),
        modrinth_accounts_count: 0,
        skins_count: 0,
        java_versions_count: 0,
    };

    if !has_db {
        return Ok(info);
    }

    let opts = SqliteConnectOptions::new()
        .filename(&db_path)
        .read_only(true)
        .busy_timeout(Duration::from_secs(5));
    let mut conn = SqliteConnection::connect_with(&opts).await?;

    if table_exists(&mut conn, "main", "instances").await? {
        info.instances_count =
            sqlx::query_scalar("SELECT COUNT(*) FROM instances")
                .fetch_one(&mut conn)
                .await?;
        let cols: HashSet<String> = table_columns(&mut conn, "main", "instances")
            .await?
            .into_iter()
            .collect();
        if cols.contains("name") {
            let preview_query = if cols.contains("last_played")
                && cols.contains("modified")
                && cols.contains("created")
            {
                "SELECT name FROM instances ORDER BY COALESCE(last_played, modified, created) DESC LIMIT 8"
            } else {
                "SELECT name FROM instances ORDER BY rowid DESC LIMIT 8"
            };
            info.instance_names_preview = sqlx::query_scalar(preview_query)
                .fetch_all(&mut conn)
                .await?;
        }
    }

    if table_exists(&mut conn, "main", "minecraft_users").await? {
        let cols: HashSet<String> =
            table_columns(&mut conn, "main", "minecraft_users")
                .await?
                .into_iter()
                .collect();
        if cols.contains("username") {
            let users_query = if cols.contains("active") {
                "SELECT username FROM minecraft_users ORDER BY active DESC, username ASC"
            } else {
                "SELECT username FROM minecraft_users ORDER BY username ASC"
            };
            info.minecraft_accounts = sqlx::query_scalar(users_query)
                .fetch_all(&mut conn)
                .await?;
        }
    }

    if table_exists(&mut conn, "main", "modrinth_users").await? {
        info.modrinth_accounts_count =
            sqlx::query_scalar("SELECT COUNT(*) FROM modrinth_users")
                .fetch_one(&mut conn)
                .await?;
    }

    if table_exists(&mut conn, "main", "custom_minecraft_skins").await? {
        info.skins_count =
            sqlx::query_scalar("SELECT COUNT(*) FROM custom_minecraft_skins")
                .fetch_one(&mut conn)
                .await?;
    }

    if table_exists(&mut conn, "main", "java_versions").await? {
        info.java_versions_count =
            sqlx::query_scalar("SELECT COUNT(*) FROM java_versions")
                .fetch_one(&mut conn)
                .await?;
    }

    let _ = conn.close().await;
    Ok(info)
}

async fn import_minecraft_accounts(
    conn: &mut SqliteConnection,
) -> crate::Result<i64> {
    let _ = copy_table_common_columns(conn, "minecraft_device_tokens").await?;

    if !table_exists(conn, "main", "minecraft_users").await?
        || !table_exists(conn, "ext_src", "minecraft_users").await?
    {
        return Ok(0);
    }

    let src_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM ext_src.minecraft_users")
            .fetch_one(&mut *conn)
            .await?;
    if src_count == 0 {
        return Ok(0);
    }

    let had_active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM main.minecraft_users WHERE active = 1",
    )
    .fetch_one(&mut *conn)
    .await?;

    if had_active > 0 {
        sqlx::query(
            "INSERT INTO main.minecraft_users (uuid, active, username, access_token, refresh_token, expires)
             SELECT uuid, 0, username, access_token, refresh_token, expires FROM ext_src.minecraft_users
             WHERE TRUE
             ON CONFLICT(uuid) DO UPDATE SET
                 username = excluded.username,
                 access_token = excluded.access_token,
                 refresh_token = excluded.refresh_token,
                 expires = excluded.expires
             WHERE excluded.expires > main.minecraft_users.expires",
        )
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query(
            "INSERT OR REPLACE INTO main.minecraft_users (uuid, active, username, access_token, refresh_token, expires)
             SELECT uuid, active, username, access_token, refresh_token, expires FROM ext_src.minecraft_users",
        )
        .execute(&mut *conn)
        .await?;

        let now_active: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM main.minecraft_users WHERE active = 1",
        )
        .fetch_one(&mut *conn)
        .await?;
        if now_active == 0 {
            sqlx::query(
                "UPDATE main.minecraft_users SET active = 1
                 WHERE rowid = (SELECT MIN(rowid) FROM main.minecraft_users)",
            )
            .execute(&mut *conn)
            .await?;
        }
    }

    Ok(src_count)
}

async fn import_modrinth_accounts(
    conn: &mut SqliteConnection,
) -> crate::Result<i64> {
    if !table_exists(conn, "main", "modrinth_users").await?
        || !table_exists(conn, "ext_src", "modrinth_users").await?
    {
        return Ok(0);
    }

    let src_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM ext_src.modrinth_users")
            .fetch_one(&mut *conn)
            .await?;
    if src_count == 0 {
        return Ok(0);
    }

    let had_active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM main.modrinth_users WHERE active = 1",
    )
    .fetch_one(&mut *conn)
    .await?;

    if had_active > 0 {
        sqlx::query(
            "INSERT INTO main.modrinth_users (id, active, session_id, expires)
             SELECT id, 0, session_id, expires FROM ext_src.modrinth_users
             WHERE TRUE
             ON CONFLICT(id) DO UPDATE SET
                 session_id = excluded.session_id,
                 expires = excluded.expires",
        )
        .execute(&mut *conn)
        .await?;
    } else {
        sqlx::query(
            "INSERT OR REPLACE INTO main.modrinth_users (id, active, session_id, expires)
             SELECT id, active, session_id, expires FROM ext_src.modrinth_users",
        )
        .execute(&mut *conn)
        .await?;

        let now_active: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM main.modrinth_users WHERE active = 1",
        )
        .fetch_one(&mut *conn)
        .await?;
        if now_active == 0 {
            sqlx::query(
                "UPDATE main.modrinth_users SET active = 1
                 WHERE rowid = (SELECT MIN(rowid) FROM main.modrinth_users)",
            )
            .execute(&mut *conn)
            .await?;
        }
    }

    Ok(src_count)
}

fn opt_i64_max(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

async fn apply_differential_instances_in_tx(
    conn: &mut SqliteConnection,
    config: &mut OriginalInstanceSyncConfig,
    force: bool,
    mirror_deletions: bool,
    running_instance_ids: &HashSet<String>,
) -> crate::Result<DifferentialSyncOutput> {
    let (src_map, _) = read_instance_meta_map(conn, "ext_src").await?;
    let (main_by_id, main_cols) = read_instance_meta_map(conn, "main").await?;

    let mut main_by_path: HashMap<String, String> =
        HashMap::with_capacity(main_by_id.len());
    for row in main_by_id.values() {
        main_by_path.insert(row.path.clone(), row.id.clone());
    }

    copy_global_support_tables(conn).await?;

    let mut seen_source_ids = HashSet::with_capacity(src_map.len());
    let mut added_instances: Vec<(String, String)> = Vec::new();
    let mut updated_ids: Vec<String> = Vec::new();
    let mut removed_instances: Vec<(String, String)> = Vec::new();
    let mut skipped: i64 = 0;

    let schema = DiffSchemaCache::load(conn).await?;

    let mut src_ids: Vec<String> = src_map.keys().cloned().collect();
    src_ids.sort();

    for src_id in src_ids {
        let Some(src) = src_map.get(&src_id) else {
            continue;
        };
        seen_source_ids.insert(src.id.clone());

        if matches!(
            src.install_stage.as_str(),
            "minecraft_installing" | "pack_installing"
        ) {
            skipped += 1;
            continue;
        }

        let snapshot = src.to_tracked_snapshot();
        match main_by_id.get(&src.id) {
            None => {
                if let Some(conflicting_id) = main_by_path.get(&src.path) {
                    tracing::warn!(
                        instance_id = %src.id,
                        conflicting_id = %conflicting_id,
                        path = %src.path,
                        "Skipping new original instance due to existing path collision in Mylaris"
                    );
                    skipped += 1;
                    continue;
                }

                copy_instance_row_and_children(conn, &schema, &src.id).await?;
                main_by_path.insert(src.path.clone(), src.id.clone());
                config.tracked_instances.insert(src.id.clone(), snapshot);
                added_instances.push((src.id.clone(), src.path.clone()));
            }
            Some(main_row) => {
                let prev_tracked = config.tracked_instances.get(&src.id);
                let changed = force || prev_tracked != Some(&snapshot);
                if !changed {
                    skipped += 1;
                    continue;
                }

                if !force && main_row.modified > src.modified {
                    if let (Some(src_lp), true) =
                        (src.last_played, main_cols.contains("last_played"))
                        && src_lp > main_row.last_played.unwrap_or(0)
                    {
                        sqlx::query(
                            "UPDATE main.instances SET last_played = ?1 WHERE id = ?2",
                        )
                        .bind(src_lp)
                        .bind(&src.id)
                        .execute(&mut *conn)
                        .await?;
                    }
                    config.tracked_instances.insert(src.id.clone(), snapshot);
                    skipped += 1;
                    continue;
                }

                if let Some(other_id) = main_by_path.get(&src.path)
                    && other_id != &src.id
                {
                    tracing::warn!(
                        instance_id = %src.id,
                        conflicting_id = %other_id,
                        path = %src.path,
                        "Skipping original instance update due to path collision in Mylaris"
                    );
                    skipped += 1;
                    continue;
                }

                delete_instance_children_rows(conn, &schema, &src.id).await?;
                copy_instance_row_and_children(conn, &schema, &src.id).await?;

                let merged_last_played =
                    opt_i64_max(main_row.last_played, src.last_played);
                if main_cols.contains("last_played")
                    && let Some(lp) = merged_last_played
                {
                    sqlx::query(
                        "UPDATE main.instances SET last_played = ?1 WHERE id = ?2",
                    )
                    .bind(lp)
                    .bind(&src.id)
                    .execute(&mut *conn)
                    .await?;
                }
                if main_cols.contains("submitted_time_played") {
                    let merged_playtime = main_row
                        .submitted_time_played
                        .max(src.submitted_time_played);
                    sqlx::query(
                        "UPDATE main.instances SET submitted_time_played = ?1 WHERE id = ?2",
                    )
                    .bind(merged_playtime)
                    .bind(&src.id)
                    .execute(&mut *conn)
                    .await?;
                }

                config.tracked_instances.insert(src.id.clone(), snapshot);
                updated_ids.push(src.id.clone());
            }
        }
    }

    let stale_ids: Vec<String> = config
        .tracked_instances
        .keys()
        .filter(|id| !seen_source_ids.contains(*id))
        .cloned()
        .collect();

    for stale_id in stale_ids {
        if mirror_deletions {
            if running_instance_ids.contains(&stale_id) {
                skipped += 1;
                continue;
            }
            if let Some(main_row) = main_by_id.get(&stale_id) {
                delete_instance_cascade(conn, &schema, &stale_id).await?;
                removed_instances.push((stale_id.clone(), main_row.path.clone()));
            }
        }
        config.tracked_instances.remove(&stale_id);
    }

    Ok(DifferentialSyncOutput {
        source_instances_total: src_map.len() as i64,
        added_instances,
        updated_ids,
        removed_instances,
        skipped,
        unchanged: false,
        synced_at: Utc::now().to_rfc3339(),
    })
}

async fn sync_instances_differential_db(
    source_dir: &Path,
    target_settings_dir: &Path,
    force: bool,
    mirror_deletions: bool,
    running_instance_ids: &HashSet<String>,
    update_custom_dir: bool,
) -> crate::Result<DifferentialSyncOutput> {
    let _guard = SYNC_MUTEX.lock().await;
    sync_instances_differential_db_locked(
        source_dir,
        target_settings_dir,
        force,
        mirror_deletions,
        running_instance_ids,
        update_custom_dir,
    )
    .await
}

async fn sync_instances_differential_db_locked(
    source_dir: &Path,
    target_settings_dir: &Path,
    force: bool,
    mirror_deletions: bool,
    running_instance_ids: &HashSet<String>,
    update_custom_dir: bool,
) -> crate::Result<DifferentialSyncOutput> {
    let source_root = normalize_path(source_dir);
    let target_root = normalize_path(target_settings_dir);
    if same_dir(&source_root, &target_root) {
        return Err(ErrorKind::InputError(
            "Source directory cannot be the same as Mylaris Launcher settings directory"
                .to_string(),
        )
        .into());
    }

    let source_db = source_root.join("app.db");
    if !source_db.is_file() {
        return Err(ErrorKind::InputError(format!(
            "No Modrinth App database (app.db) found in {}",
            source_root.display()
        ))
        .into());
    }

    let target_db = target_root.join("app.db");
    if !target_db.is_file() {
        return Err(ErrorKind::FSError(format!(
            "Target database does not exist at {}",
            target_db.display()
        ))
        .into());
    }

    let mut config = load_sync_config(&target_root).await;
    let fingerprint = compute_source_db_fingerprint(&source_root).await;
    if !force
        && !update_custom_dir
        && fingerprint.is_some()
        && config.last_source_fingerprint == fingerprint
    {
        return Ok(DifferentialSyncOutput {
            source_instances_total: config.tracked_instances.len() as i64,
            added_instances: Vec::new(),
            updated_ids: Vec::new(),
            removed_instances: Vec::new(),
            skipped: config.tracked_instances.len() as i64,
            unchanged: true,
            synced_at: config
                .last_sync_at
                .unwrap_or_else(|| Utc::now().to_rfc3339()),
        });
    }

    let source_dir_str = source_root.to_string_lossy().into_owned();
    let source_db_str = source_db.to_string_lossy().into_owned();

    let opts = SqliteConnectOptions::new()
        .filename(&target_db)
        .busy_timeout(Duration::from_secs(30))
        .journal_mode(SqliteJournalMode::Wal);
    let mut conn = SqliteConnection::connect_with(&opts).await?;

    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut conn)
        .await?;
    if let Err(err) = sqlx::query("ATTACH DATABASE ?1 AS ext_src")
        .bind(&source_db_str)
        .execute(&mut conn)
        .await
    {
        let _ = sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&mut conn)
            .await;
        let _ = conn.close().await;
        return Err(err.into());
    }

    let sync_outcome: crate::Result<DifferentialSyncOutput> = async {
        sqlx::query("BEGIN IMMEDIATE").execute(&mut conn).await?;
        let tx_res: crate::Result<DifferentialSyncOutput> = async {
            let outcome = apply_differential_instances_in_tx(
                &mut conn,
                &mut config,
                force,
                mirror_deletions,
                running_instance_ids,
            )
            .await?;

            if update_custom_dir {
                sqlx::query(
                    "UPDATE main.settings SET custom_dir = ?1, prev_custom_dir = ?1",
                )
                .bind(&source_dir_str)
                .execute(&mut conn)
                .await?;
            }

            Ok(outcome)
        }
        .await;

        match tx_res {
            Ok(outcome) => {
                sqlx::query("COMMIT").execute(&mut conn).await?;
                Ok(outcome)
            }
            Err(err) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut conn).await;
                Err(err)
            }
        }
    }
    .await;

    let _ = sqlx::query("DETACH DATABASE ext_src")
        .execute(&mut conn)
        .await;
    let _ = sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&mut conn)
        .await;
    let _ = conn.close().await;

    match &sync_outcome {
        Ok(outcome) => {
            config.source_dir = Some(source_dir_str);
            config.last_source_fingerprint =
                compute_source_db_fingerprint(&source_root)
                    .await
                    .or(fingerprint);
            config.last_sync_at = Some(outcome.synced_at.clone());
            config.last_added = outcome.added_instances.len() as i64;
            config.last_updated = outcome.updated_ids.len() as i64;
            config.last_removed = outcome.removed_instances.len() as i64;
            config.last_error = None;
            save_sync_config(&target_root, &config).await?;
        }
        Err(err) => {
            let mut err_config = load_sync_config(&target_root).await;
            err_config.last_error = Some(err.to_string());
            let _ = save_sync_config(&target_root, &err_config).await;
        }
    }

    sync_outcome
}

pub async fn sync_from_original_launcher_db(
    source_dir: &Path,
    target_settings_dir: &Path,
    current_config_dir: Option<&Path>,
    link_instances: bool,
    import_accounts: bool,
) -> crate::Result<OriginalLauncherSyncResult> {
    if !link_instances && !import_accounts {
        return Err(ErrorKind::InputError(
            "At least one of link_instances or import_accounts must be enabled"
                .to_string(),
        )
        .into());
    }

    let _guard = SYNC_MUTEX.lock().await;
    let source_root = normalize_path(source_dir);
    let target_root = normalize_path(target_settings_dir);
    if same_dir(&source_root, &target_root) {
        return Err(ErrorKind::InputError(
            "Source directory cannot be the same as Mylaris Launcher settings directory"
                .to_string(),
        )
        .into());
    }

    let source_db = source_root.join("app.db");
    if !source_db.is_file() {
        return Err(ErrorKind::InputError(format!(
            "No Modrinth App database (app.db) found in {}",
            source_root.display()
        ))
        .into());
    }

    let target_db = target_root.join("app.db");
    if !target_db.is_file() {
        return Err(ErrorKind::FSError(format!(
            "Target database does not exist at {}",
            target_db.display()
        ))
        .into());
    }

    let already_linked = current_config_dir
        .is_some_and(|current| same_dir(&source_root, current));
    let source_dir_str = source_root.to_string_lossy().into_owned();

    let mut diff_outcome: Option<DifferentialSyncOutput> = None;
    if link_instances {
        let running = HashSet::new();
        let mirror = load_sync_config(&target_root).await.mirror_deletions;
        diff_outcome = Some(
            sync_instances_differential_db_locked(
                &source_root,
                &target_root,
                true,
                mirror,
                &running,
                true,
            )
            .await?,
        );
    }

    let mut minecraft_accounts_imported = 0;
    let mut modrinth_accounts_imported = 0;
    let mut skins_imported = 0;

    if import_accounts {
        let source_db_str = source_db.to_string_lossy().into_owned();
        let opts = SqliteConnectOptions::new()
            .filename(&target_db)
            .busy_timeout(Duration::from_secs(30))
            .journal_mode(SqliteJournalMode::Wal);
        let mut conn = SqliteConnection::connect_with(&opts).await?;

        sqlx::query("PRAGMA foreign_keys = OFF")
            .execute(&mut conn)
            .await?;
        if let Err(err) = sqlx::query("ATTACH DATABASE ?1 AS ext_src")
            .bind(&source_db_str)
            .execute(&mut conn)
            .await
        {
            let _ = sqlx::query("PRAGMA foreign_keys = ON")
                .execute(&mut conn)
                .await;
            let _ = conn.close().await;
            return Err(err.into());
        }

        let accounts_outcome: crate::Result<(i64, i64, i64)> = async {
            sqlx::query("BEGIN IMMEDIATE").execute(&mut conn).await?;
            let tx_res: crate::Result<(i64, i64, i64)> = async {
                let mc = import_minecraft_accounts(&mut conn).await?;
                let mr = import_modrinth_accounts(&mut conn).await?;
                let _ = copy_table_common_columns(
                    &mut conn,
                    "custom_minecraft_skin_textures",
                )
                .await?;
                let _ = copy_table_common_columns(
                    &mut conn,
                    "custom_minecraft_skins",
                )
                .await?;
                let skins = if table_exists(
                    &mut conn,
                    "ext_src",
                    "custom_minecraft_skins",
                )
                .await?
                {
                    sqlx::query_scalar(
                        "SELECT COUNT(*) FROM ext_src.custom_minecraft_skins",
                    )
                    .fetch_one(&mut conn)
                    .await?
                } else {
                    0
                };
                Ok((mc, mr, skins))
            }
            .await;

            match tx_res {
                Ok(res) => {
                    sqlx::query("COMMIT").execute(&mut conn).await?;
                    Ok(res)
                }
                Err(err) => {
                    let _ = sqlx::query("ROLLBACK").execute(&mut conn).await;
                    Err(err)
                }
            }
        }
        .await;

        let _ = sqlx::query("DETACH DATABASE ext_src")
            .execute(&mut conn)
            .await;
        let _ = sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&mut conn)
            .await;
        let _ = conn.close().await;

        let (mc, mr, skins) = accounts_outcome?;
        minecraft_accounts_imported = mc;
        modrinth_accounts_imported = mr;
        skins_imported = skins;
    }

    let (instances_synced, instances_added, instances_updated, instances_removed) =
        match diff_outcome {
            Some(out) => (
                out.source_instances_total,
                out.added_instances.len() as i64,
                out.updated_ids.len() as i64,
                out.removed_instances.len() as i64,
            ),
            None => (0, 0, 0, 0),
        };

    Ok(OriginalLauncherSyncResult {
        linked_directory: link_instances.then_some(source_dir_str),
        instances_synced,
        instances_added,
        instances_updated,
        instances_removed,
        minecraft_accounts_imported,
        modrinth_accounts_imported,
        skins_imported,
        requires_restart: link_instances && !already_linked,
    })
}

async fn apply_live_sync_side_effects(
    state: &State,
    emit_instance_events: bool,
    added: &[(String, String)],
    updated: &[String],
    removed: &[(String, String)],
    imported_mc_accounts: i64,
    imported_mr_accounts: i64,
) {
    if emit_instance_events {
        let mut changed_ids =
            Vec::with_capacity(added.len() + updated.len() + removed.len());

        for (id, path) in added {
            crate::state::instances::watcher::watch_instance_folder(
                id,
                path,
                &state.file_watcher,
                &state.directories,
            )
            .await;
            let _ = emit_instance(id, InstancePayloadType::Created).await;
            changed_ids.push(id.clone());
        }

        for id in updated {
            let _ = emit_instance(id, InstancePayloadType::Synced).await;
            changed_ids.push(id.clone());
        }

        for (id, path) in removed {
            crate::state::instances::watcher::unwatch_instance_folder(
                id,
                path,
                &state.file_watcher,
                &state.directories,
            )
            .await;
            let _ = emit_instance(id, InstancePayloadType::Removed).await;
            changed_ids.push(id.clone());
        }

        if !changed_ids.is_empty() {
            let _ = emit_instance_groups_changed(&changed_ids).await;
        }
    }

    if !added.is_empty()
        && let Ok(Some(checklist)) = mark_onboarding_checklist_item(
            OnboardingChecklistItem::CreatedInstance,
            &state.pool,
        )
        .await
    {
        let _ = emit_onboarding_checklist(checklist).await;
    }

    if imported_mc_accounts > 0
        && let Ok(Some(checklist)) = mark_onboarding_checklist_item(
            OnboardingChecklistItem::LoggedIntoMinecraft,
            &state.pool,
        )
        .await
    {
        let _ = emit_onboarding_checklist(checklist).await;
    }

    if imported_mr_accounts > 0
        && let Ok(Some(checklist)) = mark_onboarding_checklist_item(
            OnboardingChecklistItem::LoggedIntoModrinth,
            &state.pool,
        )
        .await
    {
        let _ = emit_onboarding_checklist(checklist).await;
    }
}

fn running_instance_ids(state: &State) -> HashSet<String> {
    state
        .process_manager
        .get_all()
        .into_iter()
        .map(|p| p.instance_id)
        .collect()
}

pub async fn detect_original_launcher(
    custom_path: Option<String>,
) -> crate::Result<Option<OriginalLauncherInfo>> {
    let state = State::get().await?;
    let current_config = Some(state.directories.config_dir.as_path());

    if let Some(custom) = custom_path.map(|s| s.trim().to_string())
        && !custom.is_empty()
    {
        let info =
            inspect_original_launcher_dir(Path::new(&custom), current_config)
                .await?;
        return Ok(Some(info));
    }

    for candidate in default_original_launcher_candidates() {
        let info =
            inspect_original_launcher_dir(&candidate, current_config).await?;
        if info.exists {
            return Ok(Some(info));
        }
    }

    Ok(None)
}

pub async fn link_original_launcher(
    path: String,
    link_instances: bool,
    import_accounts: bool,
) -> crate::Result<OriginalLauncherSyncResult> {
    let state = State::get().await?;
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(ErrorKind::InputError(
            "Original launcher directory path cannot be empty".to_string(),
        )
        .into());
    }

    let result = sync_from_original_launcher_db(
        Path::new(trimmed),
        &state.directories.settings_dir,
        Some(&state.directories.config_dir),
        link_instances,
        import_accounts,
    )
    .await?;

    if result.instances_synced > 0 && result.requires_restart {
        if let Ok(Some(checklist)) = mark_onboarding_checklist_item(
            OnboardingChecklistItem::CreatedInstance,
            &state.pool,
        )
        .await
        {
            let _ = emit_onboarding_checklist(checklist).await;
        }
    }

    apply_live_sync_side_effects(
        &state,
        link_instances && !result.requires_restart,
        &[],
        &[],
        &[],
        result.minecraft_accounts_imported,
        result.modrinth_accounts_imported,
    )
    .await;

    if link_instances && !result.requires_restart {
        let _ = sync_original_launcher_instances_inner(&state, true).await;
    }

    Ok(result)
}

pub async fn unlink_original_launcher() -> crate::Result<()> {
    let state = State::get().await?;
    let mut settings = Settings::get(&state.pool).await?;
    let default_dir = normalize_path(&state.directories.settings_dir)
        .to_string_lossy()
        .into_owned();
    settings.custom_dir = Some(default_dir.clone());
    settings.prev_custom_dir = Some(default_dir);
    settings.update(&state.pool).await?;

    let _guard = SYNC_MUTEX.lock().await;
    let mut config = load_sync_config(&state.directories.settings_dir).await;
    config.source_dir = None;
    config.last_source_fingerprint = None;
    config.last_error = None;
    save_sync_config(&state.directories.settings_dir, &config).await?;
    Ok(())
}

pub async fn get_original_instance_sync_status()
-> crate::Result<OriginalInstanceSyncStatus> {
    let state = State::get().await?;
    let linked = state.directories.is_external_shared_dir();
    let config = load_sync_config(&state.directories.settings_dir).await;
    let source_dir = if linked {
        Some(
            normalize_path(&state.directories.config_dir)
                .to_string_lossy()
                .into_owned(),
        )
    } else {
        config.source_dir.clone()
    };

    Ok(OriginalInstanceSyncStatus {
        linked,
        source_dir,
        auto_sync_enabled: config.auto_sync_enabled,
        mirror_deletions: config.mirror_deletions,
        tracked_instances_count: config.tracked_instances.len(),
        last_sync_at: config.last_sync_at,
        last_added: config.last_added,
        last_updated: config.last_updated,
        last_removed: config.last_removed,
        last_error: config.last_error,
    })
}

async fn sync_original_launcher_instances_inner(
    state: &State,
    force: bool,
) -> crate::Result<OriginalInstancesLiveSyncResult> {
    if !state.directories.is_external_shared_dir() {
        return Err(ErrorKind::InputError(
            "Сначала подключите папку оригинального Modrinth App в настройках управления ресурсами."
                .to_string(),
        )
        .into());
    }

    let source_dir = normalize_path(&state.directories.config_dir);
    let source_dir_str = source_dir.to_string_lossy().into_owned();
    let mirror = load_sync_config(&state.directories.settings_dir)
        .await
        .mirror_deletions;
    let running = running_instance_ids(state);

    let outcome = sync_instances_differential_db(
        &source_dir,
        &state.directories.settings_dir,
        force,
        mirror,
        &running,
        false,
    )
    .await?;

    if !outcome.unchanged {
        apply_live_sync_side_effects(
            state,
            true,
            &outcome.added_instances,
            &outcome.updated_ids,
            &outcome.removed_instances,
            0,
            0,
        )
        .await;
    }

    Ok(OriginalInstancesLiveSyncResult {
        source_dir: source_dir_str,
        added: outcome.added_instances.len() as i64,
        updated: outcome.updated_ids.len() as i64,
        removed: outcome.removed_instances.len() as i64,
        skipped: outcome.skipped,
        unchanged: outcome.unchanged,
        synced_at: outcome.synced_at,
    })
}

pub async fn sync_original_launcher_instances(
    force: bool,
) -> crate::Result<OriginalInstancesLiveSyncResult> {
    let state = State::get().await?;
    sync_original_launcher_instances_inner(&state, force).await
}

pub async fn set_original_instance_sync_options(
    auto_sync_enabled: bool,
    mirror_deletions: bool,
) -> crate::Result<OriginalInstanceSyncStatus> {
    let state = State::get().await?;
    {
        let _guard = SYNC_MUTEX.lock().await;
        let mut config = load_sync_config(&state.directories.settings_dir).await;
        config.auto_sync_enabled = auto_sync_enabled;
        config.mirror_deletions = mirror_deletions;
        save_sync_config(&state.directories.settings_dir, &config).await?;
    }

    if auto_sync_enabled && state.directories.is_external_shared_dir() {
        let _ = sync_original_launcher_instances_inner(&state, false).await;
    }

    get_original_instance_sync_status().await
}

pub(crate) async fn sync_from_linked_original_on_startup(state: &State) {
    if !state.directories.is_external_shared_dir() {
        return;
    }
    let config = load_sync_config(&state.directories.settings_dir).await;
    if !config.auto_sync_enabled {
        return;
    }
    if let Err(err) = sync_original_launcher_instances_inner(state, false).await
    {
        tracing::warn!(
            "Failed to sync instances from linked Modrinth App on startup: {err}"
        );
    }
}

pub(crate) fn spawn_original_launcher_sync_watcher(state: Arc<State>) {
    if WATCHER_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(
            BACKGROUND_SYNC_INTERVAL_SECS,
        ));
        interval.set_missed_tick_behavior(
            tokio::time::MissedTickBehavior::Skip,
        );
        interval.tick().await;
        loop {
            interval.tick().await;
            if !state.directories.is_external_shared_dir() {
                continue;
            }
            let config =
                load_sync_config(&state.directories.settings_dir).await;
            if !config.auto_sync_enabled {
                continue;
            }
            if let Err(err) =
                sync_original_launcher_instances_inner(&state, false).await
            {
                tracing::debug!(
                    "Background original Modrinth App instance sync deferred: {err}"
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::DirectoryInfo;
    use sqlx::Executor;

    async fn create_test_db(path: &Path, sql: &'static str) {
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let mut conn = SqliteConnection::connect_with(&opts).await.unwrap();
        conn.execute(sql).await.unwrap();
        conn.close().await.unwrap();
    }

    async fn exec_sql(path: &Path, sql: &'static str) {
        let opts = SqliteConnectOptions::new().filename(path);
        let mut conn = SqliteConnection::connect_with(&opts).await.unwrap();
        conn.execute(sql).await.unwrap();
        conn.close().await.unwrap();
    }

    #[tokio::test]
    async fn inspect_and_sync_preserves_theme_and_handles_extra_columns() {
        let tmp = tempfile::tempdir().unwrap();
        let src_dir = tmp.path().join("ModrinthApp");
        let dst_dir = tmp.path().join("MylarisLauncher");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();

        let src_schema = r#"
            CREATE TABLE settings (
                id INTEGER PRIMARY KEY,
                theme TEXT NOT NULL,
                custom_dir TEXT,
                prev_custom_dir TEXT
            );
            INSERT INTO settings (id, theme, custom_dir, prev_custom_dir) VALUES (0, 'oled', '', '');

            CREATE TABLE app_metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL);
            INSERT INTO app_metadata VALUES ('store_layout_version', '1', 100);
            INSERT INTO app_metadata VALUES ('app_version', '0.23.4', 100);

            CREATE TABLE instances (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL,
                name TEXT NOT NULL,
                last_played INTEGER,
                modified INTEGER NOT NULL,
                created INTEGER NOT NULL,
                extra_future_col TEXT
            );
            INSERT INTO instances VALUES ('inst-1', 'Pack One', 'Pack One', 50, 50, 10, 'ignored');

            CREATE TABLE store_blobs (sha512 TEXT PRIMARY KEY, size INTEGER NOT NULL);
            INSERT INTO store_blobs VALUES ('abc123', 4096);

            CREATE TABLE minecraft_device_tokens (id INTEGER PRIMARY KEY, token TEXT NOT NULL);
            INSERT INTO minecraft_device_tokens VALUES (0, 'dev-tok');

            CREATE TABLE minecraft_users (
                uuid TEXT PRIMARY KEY,
                active INTEGER NOT NULL,
                username TEXT NOT NULL,
                access_token TEXT NOT NULL,
                refresh_token TEXT NOT NULL,
                expires INTEGER NOT NULL
            );
            INSERT INTO minecraft_users VALUES ('u1', 1, 'Alice', 'secret_a', 'secret_ra', 9999);
            INSERT INTO minecraft_users VALUES ('u2', 0, 'Bob', 'secret_b', 'secret_rb', 9999);

            CREATE TABLE modrinth_users (
                id TEXT PRIMARY KEY,
                active INTEGER NOT NULL,
                session_id TEXT NOT NULL,
                expires INTEGER NOT NULL
            );
            INSERT INTO modrinth_users VALUES ('mr1', 1, 'mr-secret', 9999);

            CREATE TABLE custom_minecraft_skin_textures (texture_key TEXT PRIMARY KEY, image BLOB NOT NULL);
            INSERT INTO custom_minecraft_skin_textures VALUES ('tex1', X'0102');

            CREATE TABLE custom_minecraft_skins (
                minecraft_user_uuid TEXT NOT NULL,
                texture_key TEXT NOT NULL,
                PRIMARY KEY (minecraft_user_uuid, texture_key)
            );
            INSERT INTO custom_minecraft_skins VALUES ('u1', 'tex1');
        "#;

        let dst_schema = r#"
            CREATE TABLE settings (
                id INTEGER PRIMARY KEY,
                theme TEXT NOT NULL,
                custom_dir TEXT,
                prev_custom_dir TEXT
            );
            INSERT INTO settings (id, theme, custom_dir, prev_custom_dir) VALUES (0, 'pastel-purple', '', '');

            CREATE TABLE app_metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at INTEGER NOT NULL);
            INSERT INTO app_metadata VALUES ('app_version', '1.0.0-local', 200);

            CREATE TABLE instances (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL,
                name TEXT NOT NULL,
                last_played INTEGER,
                modified INTEGER NOT NULL,
                created INTEGER NOT NULL
            );

            CREATE TABLE store_blobs (sha512 TEXT PRIMARY KEY, size INTEGER NOT NULL);
            CREATE TABLE minecraft_device_tokens (id INTEGER PRIMARY KEY, token TEXT NOT NULL);

            CREATE TABLE minecraft_users (
                uuid TEXT PRIMARY KEY,
                active INTEGER NOT NULL,
                username TEXT NOT NULL,
                access_token TEXT NOT NULL,
                refresh_token TEXT NOT NULL,
                expires INTEGER NOT NULL
            );
            INSERT INTO minecraft_users VALUES ('u-existing', 1, 'ExistingUser', 'tok', 'rtok', 8888);

            CREATE TABLE modrinth_users (
                id TEXT PRIMARY KEY,
                active INTEGER NOT NULL,
                session_id TEXT NOT NULL,
                expires INTEGER NOT NULL
            );

            CREATE TABLE custom_minecraft_skin_textures (texture_key TEXT PRIMARY KEY, image BLOB NOT NULL);
            CREATE TABLE custom_minecraft_skins (
                minecraft_user_uuid TEXT NOT NULL,
                texture_key TEXT NOT NULL,
                PRIMARY KEY (minecraft_user_uuid, texture_key)
            );
        "#;

        create_test_db(&src_dir.join("app.db"), src_schema).await;
        create_test_db(&dst_dir.join("app.db"), dst_schema).await;

        let info = inspect_original_launcher_dir(&src_dir, None).await.unwrap();
        assert!(info.exists);
        assert!(info.has_db);
        assert!(!info.is_currently_linked);
        assert_eq!(info.instances_count, 1);
        assert_eq!(info.instance_names_preview, vec!["Pack One".to_string()]);
        assert_eq!(
            info.minecraft_accounts,
            vec!["Alice".to_string(), "Bob".to_string()]
        );
        assert_eq!(info.modrinth_accounts_count, 1);
        assert_eq!(info.skins_count, 1);

        let res = sync_from_original_launcher_db(
            &src_dir, &dst_dir, None, true, true,
        )
        .await
        .unwrap();
        assert_eq!(res.instances_synced, 1);
        assert_eq!(res.instances_added, 1);
        assert_eq!(res.minecraft_accounts_imported, 2);
        assert_eq!(res.modrinth_accounts_imported, 1);
        assert_eq!(res.skins_imported, 1);
        assert!(res.requires_restart);

        let opts = SqliteConnectOptions::new()
            .filename(dst_dir.join("app.db"))
            .read_only(true);
        let mut conn = SqliteConnection::connect_with(&opts).await.unwrap();

        let theme: String = sqlx::query_scalar("SELECT theme FROM settings")
            .fetch_one(&mut conn)
            .await
            .unwrap();
        assert_eq!(theme, "pastel-purple");

        let custom_dir: String =
            sqlx::query_scalar("SELECT custom_dir FROM settings")
                .fetch_one(&mut conn)
                .await
                .unwrap();
        let prev_custom_dir: String =
            sqlx::query_scalar("SELECT prev_custom_dir FROM settings")
                .fetch_one(&mut conn)
                .await
                .unwrap();
        assert_eq!(custom_dir, prev_custom_dir);
        assert_eq!(
            PathBuf::from(&custom_dir),
            normalize_path(&src_dir)
        );

        let app_ver: String = sqlx::query_scalar(
            "SELECT value FROM app_metadata WHERE key = 'app_version'",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(app_ver, "1.0.0-local");

        let store_ver: String = sqlx::query_scalar(
            "SELECT value FROM app_metadata WHERE key = 'store_layout_version'",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(store_ver, "1");

        let active_users: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM minecraft_users WHERE active = 1",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(active_users, 1);

        let total_users: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM minecraft_users")
                .fetch_one(&mut conn)
                .await
                .unwrap();
        assert_eq!(total_users, 3);

        let skins_cnt: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM custom_minecraft_skins")
                .fetch_one(&mut conn)
                .await
                .unwrap();
        assert_eq!(skins_cnt, 1);

        conn.close().await.unwrap();
    }

    #[tokio::test]
    async fn differential_sync_handles_add_update_preserve_delete_and_transient() {
        let tmp = tempfile::tempdir().unwrap();
        let src_dir = tmp.path().join("ModrinthApp");
        let dst_dir = tmp.path().join("MylarisLauncher");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();

        let base_schema = r#"
            CREATE TABLE settings (
                id INTEGER PRIMARY KEY,
                theme TEXT NOT NULL,
                custom_dir TEXT,
                prev_custom_dir TEXT
            );
            CREATE TABLE instances (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                name TEXT NOT NULL,
                install_stage TEXT NOT NULL DEFAULT 'installed',
                last_played INTEGER,
                modified INTEGER NOT NULL,
                created INTEGER NOT NULL,
                submitted_time_played INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE instance_content_sets (
                id TEXT PRIMARY KEY,
                instance_id TEXT NOT NULL,
                name TEXT NOT NULL
            );
            CREATE TABLE instance_content_set_remote_refs (
                content_set_id TEXT NOT NULL,
                ref_type TEXT NOT NULL,
                PRIMARY KEY (content_set_id, ref_type)
            );
            CREATE TABLE instance_content_entries (
                id TEXT PRIMARY KEY,
                instance_id TEXT NOT NULL
            );
        "#;

        let src_db = src_dir.join("app.db");
        let dst_db = dst_dir.join("app.db");
        create_test_db(&src_db, base_schema).await;
        create_test_db(&dst_db, base_schema).await;

        exec_sql(
            &src_db,
            r#"
            INSERT INTO settings VALUES (0, 'dark', '', '');
            INSERT INTO instances VALUES ('orig-1', 'OrigOne', 'Original One', 'installed', 100, 100, 10, 20);
            INSERT INTO instances VALUES ('orig-2', 'OrigTwo', 'Original Two', 'installed', 100, 100, 10, 10);
            INSERT INTO instances VALUES ('orig-3', 'OrigThree', 'Original Three', 'pack_installing', NULL, 100, 10, 0);
            INSERT INTO instance_content_sets VALUES ('cs-1', 'orig-1', 'Set 1');
            INSERT INTO instance_content_set_remote_refs VALUES ('cs-1', 'stale_ref');
            INSERT INTO instance_content_entries VALUES ('e-1', 'orig-1');
            "#,
        )
        .await;

        exec_sql(
            &dst_db,
            r#"
            INSERT INTO settings VALUES (0, 'pastel-purple', '', '');
            INSERT INTO instances VALUES ('cf-only', 'CursePack', 'CurseForge Pack', 'installed', 50, 500, 10, 0);
            INSERT INTO instance_content_entries VALUES ('e-cf', 'cf-only');
            "#,
        )
        .await;

        let running = HashSet::new();
        let out1 = sync_instances_differential_db(
            &src_dir, &dst_dir, false, true, &running, false,
        )
        .await
        .unwrap();
        assert!(!out1.unchanged);
        assert_eq!(out1.added_instances.len(), 2);
        assert_eq!(out1.updated_ids.len(), 0);
        assert_eq!(out1.removed_instances.len(), 0);
        assert_eq!(out1.skipped, 1);

        // Unchanged fingerprint returns unchanged=true cleanly.
        let out_unchanged = sync_instances_differential_db(
            &src_dir, &dst_dir, false, true, &running, false,
        )
        .await
        .unwrap();
        assert!(out_unchanged.unchanged);

        // Update orig-1 in source, remove orig-2 in source, finish orig-3, and bump orig-1 newer on target first to check preservation?
        // Actually make orig-1 newer in source AND give target higher playtime, while another test or step checks newer target edit.
        // Here: simulate user playing CurseForge pack + editing cf-only, plus keep running set empty for orig-2 removal.
        exec_sql(
            &dst_db,
            "UPDATE instances SET submitted_time_played = 99 WHERE id = 'orig-1';",
        )
        .await;

        tokio::time::sleep(Duration::from_millis(25)).await;
        exec_sql(
            &src_db,
            r#"
            UPDATE instances SET name = 'Original One v2', modified = 200, last_played = 300 WHERE id = 'orig-1';
            DELETE FROM instance_content_set_remote_refs WHERE content_set_id = 'cs-1';
            INSERT INTO instance_content_set_remote_refs VALUES ('cs-1', 'new_ref');
            DELETE FROM instances WHERE id = 'orig-2';
            UPDATE instances SET install_stage = 'installed', modified = 210 WHERE id = 'orig-3';
            "#,
        )
        .await;

        // With orig-2 marked running, deletion must be deferred.
        let running_with_2 = HashSet::from(["orig-2".to_string()]);
        let out2 = sync_instances_differential_db(
            &src_dir,
            &dst_dir,
            false,
            true,
            &running_with_2,
            false,
        )
        .await
        .unwrap();
        assert_eq!(out2.added_instances.len(), 1); // orig-3 now installed
        assert_eq!(out2.updated_ids, vec!["orig-1".to_string()]);
        assert_eq!(out2.removed_instances.len(), 0);

        // Force sync after stopping orig-2 completes deferred deletion, preserving cf-only.
        let out3 = sync_instances_differential_db(
            &src_dir, &dst_dir, true, true, &running, false,
        )
        .await
        .unwrap();
        assert_eq!(out3.removed_instances.len(), 1);
        assert_eq!(out3.removed_instances[0].0, "orig-2");

        // Now simulate local edit in Mylaris (modified = 999 > src.modified = 200)
        // and verify non-forced sync preserves local name when source modifies another field with lower modified (250).
        exec_sql(
            &dst_db,
            "UPDATE instances SET name = 'Mylaris Renamed', modified = 999 WHERE id = 'orig-1';",
        )
        .await;
        tokio::time::sleep(Duration::from_millis(25)).await;
        exec_sql(
            &src_db,
            "UPDATE instances SET name = 'Old Source Edit', modified = 250, last_played = 950 WHERE id = 'orig-1';",
        )
        .await;

        let out4 = sync_instances_differential_db(
            &src_dir, &dst_dir, false, true, &running, false,
        )
        .await
        .unwrap();
        assert_eq!(out4.updated_ids.len(), 0);

        let mut check_conn = SqliteConnection::connect_with(
            &SqliteConnectOptions::new().filename(&dst_db).read_only(true),
        )
        .await
        .unwrap();

        let cf_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM instances WHERE id = 'cf-only'",
        )
        .fetch_one(&mut check_conn)
        .await
        .unwrap();
        assert_eq!(cf_exists, 1);

        let orig2_exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM instances WHERE id = 'orig-2'",
        )
        .fetch_one(&mut check_conn)
        .await
        .unwrap();
        assert_eq!(orig2_exists, 0);

        let (name1, playtime1, lp1): (String, i64, Option<i64>) =
            sqlx::query_as(
                "SELECT name, submitted_time_played, last_played FROM instances WHERE id = 'orig-1'",
            )
            .fetch_one(&mut check_conn)
            .await
            .unwrap();
        assert_eq!(name1, "Mylaris Renamed");
        assert_eq!(playtime1, 99);
        assert_eq!(lp1, Some(950));

        let ref_type: String = sqlx::query_scalar(
            "SELECT ref_type FROM instance_content_set_remote_refs WHERE content_set_id = 'cs-1'",
        )
        .fetch_one(&mut check_conn)
        .await
        .unwrap();
        assert_eq!(ref_type, "new_ref");

        check_conn.close().await.unwrap();
    }

    #[test]
    fn external_shared_dir_detection() {
        let tmp = tempfile::tempdir().unwrap();
        let settings_dir = tmp.path().join("MylarisLauncher");
        let external_dir = tmp.path().join("ModrinthApp");
        std::fs::create_dir_all(&settings_dir).unwrap();
        std::fs::create_dir_all(&external_dir).unwrap();

        let self_info = DirectoryInfo {
            settings_dir: settings_dir.clone(),
            config_dir: settings_dir.clone(),
            app_identifier: "MylarisLauncher".into(),
        };
        assert!(!self_info.is_external_shared_dir());

        let no_db_external = DirectoryInfo {
            settings_dir: settings_dir.clone(),
            config_dir: external_dir.clone(),
            app_identifier: "MylarisLauncher".into(),
        };
        assert!(!no_db_external.is_external_shared_dir());

        std::fs::write(external_dir.join("app.db"), b"").unwrap();
        assert!(no_db_external.is_external_shared_dir());
    }
}
