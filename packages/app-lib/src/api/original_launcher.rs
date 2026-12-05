use crate::state::Settings;
use crate::{ErrorKind, State};
use fs4::tokio::AsyncFileExt;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use sqlx::{Connection, Row, SqliteConnection};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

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
    pub minecraft_accounts_imported: i64,
    pub modrinth_accounts_imported: i64,
    pub skins_imported: i64,
    pub requires_restart: bool,
}

const INSTANCE_TABLES: &[&str] = &[
    "instances",
    "instance_groups",
    "instance_group_memberships",
    "instance_content_sets",
    "instance_files",
    "instance_content_entries",
    "instance_content_locks",
    "instance_content_set_remote_refs",
    "instance_content_set_sync_state",
    "instance_content_update_checks",
    "instance_launch_overrides",
    "instance_icon_configs",
    "recent_instance_icon_configs",
    "instance_links",
    "instance_quarantines",
    "instance_servers",
    "synced_servers",
    "synced_server_state",
    "sync_feature_settings",
    "instance_sync_preferences",
    "instance_sync_checkpoints",
    "instance_game_option_pack_bases",
    "instance_game_option_update_state",
    "instance_server_pack_state",
    "instance_server_projection_entries",
    "synced_game_option_preferences",
    "synced_game_option_state",
    "synced_game_option_values",
    "synced_hotbar_state",
    "hidden_instances",
    "attached_world_data",
    "join_log",
    "screenshots",
    "screenshot_groups",
    "screenshot_group_memberships",
    "store_blobs",
    "store_instance_files",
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

async fn copy_table_common_columns(
    conn: &mut SqliteConnection,
    table: &str,
) -> crate::Result<u64> {
    if !is_valid_sql_ident(table)
        || !table_exists(conn, "main", table).await?
        || !table_exists(conn, "ext_src", table).await?
    {
        return Ok(0);
    }

    let main_cols = table_columns(conn, "main", table).await?;
    let ext_cols: HashSet<String> = table_columns(conn, "ext_src", table)
        .await?
        .into_iter()
        .collect();

    let common: Vec<String> = main_cols
        .into_iter()
        .filter(|col| ext_cols.contains(col))
        .collect();
    if common.is_empty() {
        return Ok(0);
    }

    let cols_sql = common
        .iter()
        .map(|col| format!("\"{col}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let insert_sql = format!(
        "INSERT OR REPLACE INTO main.\"{table}\" ({cols_sql}) SELECT {cols_sql} FROM ext_src.\"{table}\""
    );
    let result = sqlx::query(sqlx::AssertSqlSafe(insert_sql))
        .execute(conn)
        .await?;
    Ok(result.rows_affected())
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
    let is_locked_by_other_process = if exists && !is_currently_linked {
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
                 expires = excluded.expires",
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
        return Err(err.into());
    }

    let sync_outcome: crate::Result<OriginalLauncherSyncResult> = async {
        sqlx::query("BEGIN IMMEDIATE").execute(&mut conn).await?;
        let tx_res: crate::Result<(i64, i64, i64, i64)> = async {
            let mut instances_synced = 0;
            let mut minecraft_accounts_imported = 0;
            let mut modrinth_accounts_imported = 0;
            let mut skins_imported = 0;

            if link_instances {
                for table in INSTANCE_TABLES {
                    let _ = copy_table_common_columns(&mut conn, table).await?;
                }

                if table_exists(&mut conn, "main", "app_metadata").await?
                    && table_exists(&mut conn, "ext_src", "app_metadata").await?
                {
                    let main_cols: HashSet<String> =
                        table_columns(&mut conn, "main", "app_metadata")
                            .await?
                            .into_iter()
                            .collect();
                    let ext_cols: HashSet<String> =
                        table_columns(&mut conn, "ext_src", "app_metadata")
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
                            .execute(&mut conn)
                            .await?;
                        }
                    }
                }

                sqlx::query(
                    "UPDATE main.settings SET custom_dir = ?1, prev_custom_dir = ?1",
                )
                .bind(&source_dir_str)
                .execute(&mut conn)
                .await?;

                if table_exists(&mut conn, "ext_src", "instances").await? {
                    instances_synced = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM ext_src.instances",
                    )
                    .fetch_one(&mut conn)
                    .await?;
                }
            }

            if import_accounts {
                minecraft_accounts_imported =
                    import_minecraft_accounts(&mut conn).await?;
                modrinth_accounts_imported =
                    import_modrinth_accounts(&mut conn).await?;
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
                if table_exists(&mut conn, "ext_src", "custom_minecraft_skins")
                    .await?
                {
                    skins_imported = sqlx::query_scalar(
                        "SELECT COUNT(*) FROM ext_src.custom_minecraft_skins",
                    )
                    .fetch_one(&mut conn)
                    .await?;
                }
            }

            Ok((
                instances_synced,
                minecraft_accounts_imported,
                modrinth_accounts_imported,
                skins_imported,
            ))
        }
        .await;

        match tx_res {
            Ok((
                instances_synced,
                minecraft_accounts_imported,
                modrinth_accounts_imported,
                skins_imported,
            )) => {
                sqlx::query("COMMIT").execute(&mut conn).await?;
                Ok(OriginalLauncherSyncResult {
                    linked_directory: link_instances
                        .then_some(source_dir_str.clone()),
                    instances_synced,
                    minecraft_accounts_imported,
                    modrinth_accounts_imported,
                    skins_imported,
                    requires_restart: link_instances && !already_linked,
                })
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

    sync_outcome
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

    sync_from_original_launcher_db(
        Path::new(trimmed),
        &state.directories.settings_dir,
        Some(&state.directories.config_dir),
        link_instances,
        import_accounts,
    )
    .await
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
    Ok(())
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
