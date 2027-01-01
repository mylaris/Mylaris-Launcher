//! CurseForge API client and installer for Mylaris Launcher.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use anyhow::Context;
use bytes::Bytes;
use futures::StreamExt;
use serde::{Deserialize, Serialize};

use crate::ErrorKind;
use crate::event::InstancePayloadType;
use crate::event::emit::emit_instance;
use crate::state::instances::commands::set_instance_install_stage;
use crate::state::{
    ContentSourceKind, DirectoryInfo, InstanceInstallStage, InstanceLink,
    ModLoader, ProjectType, State,
};
use crate::util::fetch::REQWEST_CLIENT;
use crate::util::io;

const CURSEFORGE_API_BASE: &str = "https://api.curseforge.com";
const MODRINTH_API_BASE: &str = "https://api.modrinth.com/v2";
pub const MINECRAFT_GAME_ID: u32 = 432;
pub const CLASS_MODS: u32 = 6;
pub const CLASS_MODPACKS: u32 = 4471;
pub const CLASS_RESOURCEPACKS: u32 = 12;
pub const CLASS_SHADERS: u32 = 6552;

const RELATION_REQUIRED_DEPENDENCY: u32 = 3;
const MAX_DEPENDENCY_DEPTH: usize = 2;
const MAX_DEPENDENCY_COUNT: usize = 16;
const MAX_DOWNLOAD_CLAIM_BYTES: u64 = 250 * 1024 * 1024;
const MAX_SEARCH_OFFSET_PLUS_LIMIT: u32 = 10_000;

const CONFIG_FILE_NAME: &str = "mylaris_config.json";
const CF_LINK_FILE_NAME: &str = "mylaris_cf_link.json";
const CATEGORIES_CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const SHA1_BLOCKING_THRESHOLD_BYTES: usize = 256 * 1024;

include!(concat!(env!("OUT_DIR"), "/cf_builtin_key.rs"));

static CONFIG_CACHE: OnceLock<tokio::sync::RwLock<Option<MylarisConfig>>> = OnceLock::new();
static CATEGORIES_CACHE: OnceLock<
    tokio::sync::RwLock<HashMap<u32, (Instant, Vec<CfCategory>)>>,
> = OnceLock::new();

fn config_cache() -> &'static tokio::sync::RwLock<Option<MylarisConfig>> {
    CONFIG_CACHE.get_or_init(|| tokio::sync::RwLock::new(None))
}

fn categories_cache()
-> &'static tokio::sync::RwLock<HashMap<u32, (Instant, Vec<CfCategory>)>> {
    CATEGORIES_CACHE.get_or_init(|| tokio::sync::RwLock::new(HashMap::new()))
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
struct MylarisConfig {
    #[serde(default)]
    curseforge_api_key: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfKeyStatus {
    pub configured: bool,
    pub source: String,
    pub masked_key: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CfSearchParams {
    pub query: Option<String>,
    pub class_id: Option<u32>,
    pub game_version: Option<String>,
    #[serde(default)]
    pub game_versions: Option<Vec<String>>,
    pub mod_loader_type: Option<u32>,
    #[serde(default)]
    pub mod_loader_types: Option<Vec<u32>>,
    #[serde(default)]
    pub category_id: Option<u32>,
    #[serde(default)]
    pub category_ids: Option<Vec<u32>>,
    pub sort_field: Option<u32>,
    #[serde(default)]
    pub sort_order: Option<String>,
    pub index: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfAuthor {
    pub id: u64,
    pub name: String,
    pub url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfLogo {
    pub id: u64,
    pub title: Option<String>,
    pub thumbnail_url: Option<String>,
    pub url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfCategory {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub slug: Option<String>,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub is_class: Option<bool>,
    #[serde(default)]
    pub class_id: Option<u64>,
    #[serde(default)]
    pub parent_category_id: Option<u64>,
    #[serde(default)]
    pub display_index: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfFileHash {
    pub value: String,
    pub algo: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfFileDependency {
    pub mod_id: u64,
    pub relation_type: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfFile {
    pub id: u64,
    pub mod_id: u64,
    pub display_name: String,
    pub file_name: String,
    pub release_type: u32,
    pub file_date: String,
    pub file_length: u64,
    #[serde(default)]
    pub file_fingerprint: u32,
    #[serde(default)]
    pub download_count: u64,
    pub download_url: Option<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub hashes: Vec<CfFileHash>,
    #[serde(default)]
    pub dependencies: Vec<CfFileDependency>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfModLinks {
    pub website_url: Option<String>,
    pub wiki_url: Option<String>,
    pub issues_url: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfMod {
    pub id: u64,
    pub game_id: u32,
    pub name: String,
    pub slug: String,
    pub links: Option<CfModLinks>,
    #[serde(default)]
    pub summary: String,
    pub status: u32,
    #[serde(default)]
    pub download_count: u64,
    pub is_featured: Option<bool>,
    pub primary_category_id: Option<u32>,
    #[serde(default)]
    pub categories: Vec<CfCategory>,
    pub class_id: Option<u32>,
    #[serde(default)]
    pub authors: Vec<CfAuthor>,
    pub logo: Option<CfLogo>,
    #[serde(default)]
    pub latest_files: Vec<CfFile>,
    pub date_created: Option<String>,
    pub date_modified: Option<String>,
    pub date_released: Option<String>,
    pub allow_mod_distribution: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfPagination {
    pub index: u32,
    pub page_size: u32,
    pub result_count: u32,
    pub total_count: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfSearchResponse {
    pub data: Vec<CfMod>,
    pub pagination: CfPagination,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfFilesResponse {
    pub data: Vec<CfFile>,
    pub pagination: Option<CfPagination>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfBlockedFile {
    pub project_id: u64,
    pub file_id: u64,
    pub file_name: String,
    pub download_page_url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub class_id: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfInstallModResult {
    pub installed_path: Option<String>,
    pub file_name: String,
    pub blocked_file: Option<CfBlockedFile>,
    #[serde(default)]
    pub blocked_files: Vec<CfBlockedFile>,
    #[serde(default)]
    pub installed_dependencies: Vec<String>,
    #[serde(default)]
    pub mirrored_from_modrinth: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfInstallModpackResult {
    pub instance_id: String,
    pub instance_name: String,
    pub installed_files: usize,
    pub blocked_files: Vec<CfBlockedFile>,
    #[serde(default)]
    pub installed_dependencies: Vec<String>,
    #[serde(default)]
    pub mirrored_from_modrinth: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfClaimDownloadsResult {
    pub claimed_file_ids: Vec<u64>,
    pub claimed_file_names: Vec<String>,
    pub remaining_count: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CfInstanceLink {
    pub mod_id: u64,
    pub file_id: u64,
    pub mod_name: String,
    pub mod_slug: String,
    pub website_url: Option<String>,
    pub logo_url: Option<String>,
    pub file_display_name: String,
    pub file_name: String,
    pub file_date: Option<String>,
    pub linked_at: String,
    #[serde(default)]
    pub managed_files: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfResolvedModpackRef {
    pub mod_info: CfMod,
    pub suggested_file_id: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfModpackUpdateInfo {
    pub link: CfInstanceLink,
    pub update_available: bool,
    pub latest_file: Option<CfFile>,
    pub available_files: Vec<CfFile>,
    pub newer_count: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfUpdateModpackResult {
    pub instance_id: String,
    pub instance_name: String,
    pub installed_files: usize,
    pub skipped_files: usize,
    pub removed_files: usize,
    pub blocked_files: Vec<CfBlockedFile>,
    #[serde(default)]
    pub mirrored_from_modrinth: usize,
    pub link: CfInstanceLink,
}

#[derive(Deserialize)]
struct CfSingleModWrapper {
    data: CfMod,
}

#[derive(Deserialize)]
struct CfCategoriesWrapper {
    data: Vec<CfCategory>,
}

#[derive(Deserialize)]
struct CfSingleFileWrapper {
    data: CfFile,
}

#[derive(Deserialize)]
struct CfDescriptionWrapper {
    data: String,
}

#[derive(Deserialize)]
struct CfFilesListWrapper {
    data: Vec<CfFile>,
}

#[derive(Deserialize)]
struct CfModsListWrapper {
    data: Vec<CfMod>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfPackManifest {
    minecraft: CfPackMinecraft,
    name: Option<String>,
    #[serde(default)]
    overrides: Option<String>,
    #[serde(default)]
    files: Vec<CfPackManifestFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfPackMinecraft {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<CfPackModLoader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfPackModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfPackManifestFile {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "default_true")]
    required: bool,
}

fn default_true() -> bool {
    true
}

async fn config_file_path() -> crate::Result<PathBuf> {
    if let Some(dirs) = DirectoryInfo::global_handle_if_ready() {
        return Ok(dirs.settings_dir.join(CONFIG_FILE_NAME));
    }
    let state = State::get().await?;
    Ok(state.directories.settings_dir.join(CONFIG_FILE_NAME))
}

async fn load_config() -> crate::Result<MylarisConfig> {
    if let Some(cached) = config_cache().read().await.as_ref() {
        return Ok(cached.clone());
    }

    let path = config_file_path().await?;
    let loaded = if !tokio::fs::try_exists(&path).await? {
        MylarisConfig::default()
    } else {
        let bytes = tokio::fs::read(&path).await?;
        serde_json::from_slice(&bytes).unwrap_or_default()
    };

    *config_cache().write().await = Some(loaded.clone());
    Ok(loaded)
}

async fn save_config(config: &MylarisConfig) -> crate::Result<()> {
    let path = config_file_path().await?;
    if let Some(parent) = path.parent() {
        io::create_dir_all(parent).await?;
    }
    let json = serde_json::to_vec_pretty(config)?;
    tokio::fs::write(&path, json).await?;
    *config_cache().write().await = Some(config.clone());
    Ok(())
}

fn builtin_api_key() -> Option<String> {
    if CF_BUILTIN_KEY_ENC.is_empty() {
        return None;
    }
    let bytes: Vec<u8> = CF_BUILTIN_KEY_ENC
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ CF_BUILTIN_KEY_MASK[i % CF_BUILTIN_KEY_MASK.len()])
        .collect();
    let decoded = String::from_utf8(bytes).ok()?;
    let cleaned = clean_api_key(&decoded);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

/// Normalizes a user-supplied CurseForge API key, extracting `$2a$10$...` tokens
/// from surrounding prose, quotes, or header prefixes when pasted from clipboard.
fn clean_api_key(raw: &str) -> String {
    if let Some(idx) = raw.find("$2a$10$") {
        let token: String = raw[idx..]
            .chars()
            .take_while(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '`' | ',' | ';' | ')' | ']' | '}'))
            .collect();
        if token.len() >= 20 {
            return token;
        }
    }

    let trimmed = raw
        .trim()
        .trim_matches(|c| matches!(c, '"' | '\'' | '`'))
        .trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("x-api-key:") {
        return trimmed["x-api-key:".len()..]
            .trim()
            .trim_matches(|c| matches!(c, '"' | '\'' | '`'))
            .trim()
            .to_string();
    }
    trimmed.to_string()
}

async fn clear_stored_api_key() -> crate::Result<()> {
    let mut config = load_config().await?;
    if config.curseforge_api_key.is_some() {
        config.curseforge_api_key = None;
        save_config(&config).await?;
    }
    Ok(())
}

async fn resolve_api_key(
    _validate_stored: bool,
) -> crate::Result<(Option<String>, &'static str)> {
    if let Ok(key) = std::env::var("CURSEFORGE_API_KEY") {
        let cleaned = clean_api_key(&key);
        if !cleaned.is_empty() {
            return Ok((Some(cleaned), "env"));
        }
    }

    if let Some(key) = builtin_api_key() {
        return Ok((Some(key), "builtin"));
    }

    if let Some(key) = option_env!("CURSEFORGE_API_KEY") {
        let cleaned = clean_api_key(key);
        if !cleaned.is_empty() {
            return Ok((Some(cleaned), "build_env"));
        }
    }

    Ok((None, "none"))
}

async fn require_api_key() -> crate::Result<String> {
    let (key, _) = resolve_api_key(false).await?;
    key.ok_or_else(|| {
        ErrorKind::InputError(
            "API-ключ CurseForge не встроен в эту сборку и не задан через переменную окружения CURSEFORGE_API_KEY.".to_string(),
        )
        .into()
    })
}

pub async fn get_api_key_status() -> crate::Result<CfKeyStatus> {
    let (key, source) = resolve_api_key(false).await?;
    Ok(CfKeyStatus {
        configured: key.is_some(),
        source: source.to_string(),
        masked_key: None,
    })
}

pub async fn set_api_key(_api_key: Option<String>) -> crate::Result<CfKeyStatus> {
    let _ = clear_stored_api_key().await;
    get_api_key_status().await
}

async fn decode_cf_json<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
    context_label: &str,
) -> crate::Result<T> {
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let is_auth_rejection = status == reqwest::StatusCode::UNAUTHORIZED
            || (status == reqwest::StatusCode::FORBIDDEN
                && body.to_ascii_lowercase().contains("api key"));
        if is_auth_rejection {
            return Err(ErrorKind::InputError(format!(
                "Встроенный ключ CurseForge отклонен сервером ({status}: {body}). Попробуйте обновить Mylaris Launcher."
            ))
            .into());
        }
        return Err(ErrorKind::InputError(format!(
            "{context_label} ({status}): {body}"
        ))
        .into());
    }

    Ok(response.json::<T>().await?)
}

async fn cf_get_json<T: serde::de::DeserializeOwned>(
    url: &str,
    query: &[(&str, String)],
    api_key: &str,
) -> crate::Result<T> {
    let response = REQWEST_CLIENT
        .get(url)
        .header("x-api-key", api_key)
        .header("Accept", "application/json")
        .query(query)
        .send()
        .await?;

    decode_cf_json(response, "CurseForge API error").await
}

fn collect_unique_u32(
    many: Option<&[u32]>,
    single: Option<u32>,
    max_items: usize,
) -> Vec<u32> {
    let mut out = Vec::new();
    if let Some(items) = many {
        for &item in items {
            if item > 0 && !out.contains(&item) {
                out.push(item);
                if out.len() >= max_items {
                    break;
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(item) = single.filter(|&v| v > 0) {
            out.push(item);
        }
    }
    out
}

fn build_search_query_params(params: &CfSearchParams) -> Vec<(&'static str, String)> {
    let sort_order = if params
        .sort_order
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("asc"))
    {
        "asc"
    } else {
        "desc"
    };

    let mut query: Vec<(&'static str, String)> = vec![
        ("gameId", MINECRAFT_GAME_ID.to_string()),
        ("sortOrder", sort_order.to_string()),
    ];

    if let Some(class_id) = params.class_id {
        query.push(("classId", class_id.to_string()));
    }
    if let Some(q) = params
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        query.push(("searchFilter", q.to_string()));
    }

    let mut versions: Vec<String> = Vec::new();
    if let Some(list) = params.game_versions.as_deref() {
        for ver in list {
            let trimmed = ver.trim();
            if !trimmed.is_empty() && !versions.iter().any(|v| v == trimmed) {
                versions.push(trimmed.to_string());
                if versions.len() >= 4 {
                    break;
                }
            }
        }
    }
    if versions.is_empty() {
        if let Some(gv) = params
            .game_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            versions.push(gv.to_string());
        }
    }
    if versions.len() == 1 {
        query.push(("gameVersion", versions.remove(0)));
    } else if versions.len() > 1 {
        if let Ok(encoded) = serde_json::to_string(&versions) {
            query.push(("gameVersions", encoded));
        }
    }

    let loaders = collect_unique_u32(
        params.mod_loader_types.as_deref(),
        params.mod_loader_type,
        5,
    );
    if loaders.len() == 1 {
        query.push(("modLoaderType", loaders[0].to_string()));
    } else if loaders.len() > 1 {
        if let Ok(encoded) = serde_json::to_string(&loaders) {
            query.push(("modLoaderTypes", encoded));
        }
    }

    let categories =
        collect_unique_u32(params.category_ids.as_deref(), params.category_id, 10);
    if categories.len() == 1 {
        query.push(("categoryId", categories[0].to_string()));
    } else if categories.len() > 1 {
        if let Ok(encoded) = serde_json::to_string(&categories) {
            query.push(("categoryIds", encoded));
        }
    }

    let sort_field = params.sort_field.unwrap_or(2);
    query.push(("sortField", sort_field.to_string()));

    let page_size = params.page_size.unwrap_or(20).clamp(1, 50);
    let max_index = MAX_SEARCH_OFFSET_PLUS_LIMIT.saturating_sub(page_size);
    let index = params.index.unwrap_or(0).min(max_index);
    query.push(("index", index.to_string()));
    query.push(("pageSize", page_size.to_string()));

    query
}

pub async fn search(params: CfSearchParams) -> crate::Result<CfSearchResponse> {
    let api_key = require_api_key().await?;
    let query = build_search_query_params(&params);
    let url = format!("{CURSEFORGE_API_BASE}/v1/mods/search");
    cf_get_json(&url, &query, &api_key).await
}

pub async fn get_categories(class_id: u32) -> crate::Result<Vec<CfCategory>> {
    if let Some((fetched_at, cached)) = categories_cache().read().await.get(&class_id)
        && fetched_at.elapsed() < CATEGORIES_CACHE_TTL
    {
        return Ok(cached.clone());
    }

    let api_key = require_api_key().await?;
    let query = [
        ("gameId", MINECRAFT_GAME_ID.to_string()),
        ("classId", class_id.to_string()),
    ];
    let url = format!("{CURSEFORGE_API_BASE}/v1/categories");
    let wrapper: CfCategoriesWrapper = cf_get_json(&url, &query, &api_key).await?;

    let mut seen_ids = std::collections::HashSet::new();
    let mut categories: Vec<CfCategory> = wrapper
        .data
        .into_iter()
        .filter(|cat| cat.is_class != Some(true) && !cat.name.trim().is_empty())
        .filter(|cat| seen_ids.insert(cat.id))
        .collect();

    categories.sort_by(|a, b| {
        a.display_index
            .unwrap_or(i64::MAX)
            .cmp(&b.display_index.unwrap_or(i64::MAX))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    categories_cache()
        .write()
        .await
        .insert(class_id, (Instant::now(), categories.clone()));

    Ok(categories)
}

pub async fn get_mod(mod_id: u64) -> crate::Result<CfMod> {
    let api_key = require_api_key().await?;
    let url = format!("{CURSEFORGE_API_BASE}/v1/mods/{mod_id}");
    let wrapper: CfSingleModWrapper = cf_get_json(&url, &[], &api_key).await?;
    Ok(wrapper.data)
}

pub async fn get_mod_description(mod_id: u64) -> crate::Result<String> {
    let api_key = require_api_key().await?;
    let url = format!("{CURSEFORGE_API_BASE}/v1/mods/{mod_id}/description");
    let wrapper: CfDescriptionWrapper = cf_get_json(&url, &[], &api_key).await?;
    Ok(wrapper.data)
}

pub async fn get_mod_files(
    mod_id: u64,
    game_version: Option<String>,
    mod_loader_type: Option<u32>,
    index: Option<u32>,
    page_size: Option<u32>,
) -> crate::Result<CfFilesResponse> {
    let api_key = require_api_key().await?;
    let mut query: Vec<(&str, String)> = Vec::new();
    if let Some(gv) = game_version.filter(|s| !s.trim().is_empty()) {
        query.push(("gameVersion", gv));
    }
    if let Some(loader) = mod_loader_type.filter(|l| *l > 0) {
        query.push(("modLoaderType", loader.to_string()));
    }
    query.push(("index", index.unwrap_or(0).to_string()));
    query.push((
        "pageSize",
        page_size.unwrap_or(25).clamp(1, 50).to_string(),
    ));

    let url = format!("{CURSEFORGE_API_BASE}/v1/mods/{mod_id}/files");
    cf_get_json(&url, &query, &api_key).await
}

async fn get_mod_file(
    mod_id: u64,
    file_id: u64,
    api_key: &str,
) -> crate::Result<CfFile> {
    let url = format!("{CURSEFORGE_API_BASE}/v1/mods/{mod_id}/files/{file_id}");
    let wrapper: CfSingleFileWrapper = cf_get_json(&url, &[], api_key).await?;
    Ok(wrapper.data)
}

async fn get_files_batch(
    file_ids: &[u64],
    api_key: &str,
) -> crate::Result<Vec<CfFile>> {
    if file_ids.is_empty() {
        return Ok(Vec::new());
    }

    let url = format!("{CURSEFORGE_API_BASE}/v1/mods/files");
    let mut all_files = Vec::with_capacity(file_ids.len());

    for chunk in file_ids.chunks(500) {
        let body = serde_json::json!({ "fileIds": chunk });
        let response = REQWEST_CLIENT
            .post(&url)
            .header("x-api-key", api_key)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await?;

        let wrapper: CfFilesListWrapper =
            decode_cf_json(response, "CurseForge batch files API error").await?;
        all_files.extend(wrapper.data);
    }

    Ok(all_files)
}

fn manual_download_url(mod_info: Option<&CfMod>, project_id: u64, file_id: u64) -> String {
    if let Some(base) = mod_info
        .and_then(|m| m.links.as_ref())
        .and_then(|l| l.website_url.as_deref())
    {
        return format!("{}/download/{}", base.trim_end_matches('/'), file_id);
    }
    if let Some(m) = mod_info {
        let section = match m.class_id {
            Some(CLASS_MODPACKS) => "modpacks",
            Some(CLASS_RESOURCEPACKS) => "texture-packs",
            Some(CLASS_SHADERS) => "shaders",
            _ => "mc-mods",
        };
        return format!(
            "https://www.curseforge.com/minecraft/{section}/{}/download/{file_id}",
            m.slug
        );
    }
    format!("https://www.curseforge.com/projects/{project_id}/files/{file_id}")
}

fn project_type_for_class(class_id: Option<u32>, file_name: &str) -> ProjectType {
    match class_id {
        Some(CLASS_RESOURCEPACKS) => ProjectType::ResourcePack,
        Some(CLASS_SHADERS) => ProjectType::ShaderPack,
        Some(CLASS_MODS) => ProjectType::Mod,
        _ => {
            if file_name.to_ascii_lowercase().ends_with(".jar") {
                ProjectType::Mod
            } else {
                ProjectType::ResourcePack
            }
        }
    }
}

async fn download_bytes(url: &str) -> crate::Result<Bytes> {
    let response = REQWEST_CLIENT.get(url).send().await?;
    if !response.status().is_success() {
        return Err(ErrorKind::InputError(format!(
            "Failed to download {url}: HTTP {}",
            response.status()
        ))
        .into());
    }
    Ok(response.bytes().await?)
}

fn cf_file_sha1(file: &CfFile) -> Option<String> {
    file.hashes
        .iter()
        .find(|h| h.algo == 1)
        .map(|h| h.value.trim().to_ascii_lowercase())
        .filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

async fn sha1_hex_async(bytes: Bytes) -> String {
    if bytes.len() > SHA1_BLOCKING_THRESHOLD_BYTES {
        tokio::task::spawn_blocking(move || {
            sha1_smol::Sha1::from(&bytes[..]).hexdigest()
        })
        .await
        .unwrap_or_default()
    } else {
        sha1_smol::Sha1::from(&bytes[..]).hexdigest()
    }
}

async fn verify_sha1_if_present_async(
    file: &CfFile,
    bytes: Bytes,
) -> crate::Result<()> {
    if let Some(expected) = cf_file_sha1(file) {
        let actual = sha1_hex_async(bytes).await;
        if !actual.eq_ignore_ascii_case(&expected) {
            return Err(ErrorKind::InputError(format!(
                "Downloaded file {} failed SHA1 verification",
                file.file_name
            ))
            .into());
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct ModrinthFileHashes {
    sha1: Option<String>,
}

#[derive(Deserialize)]
struct ModrinthVersionFile {
    url: String,
    hashes: ModrinthFileHashes,
}

#[derive(Deserialize)]
struct ModrinthVersionLookup {
    #[serde(default)]
    files: Vec<ModrinthVersionFile>,
}

async fn lookup_modrinth_urls_by_sha1(
    hashes: &[String],
) -> HashMap<String, String> {
    let mut unique_hashes: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for raw in hashes {
        let norm = raw.trim().to_ascii_lowercase();
        if norm.len() == 40
            && norm.bytes().all(|b| b.is_ascii_hexdigit())
            && seen.insert(norm.clone())
        {
            unique_hashes.push(norm);
        }
    }

    let mut url_by_sha1 = HashMap::new();
    if unique_hashes.is_empty() {
        return url_by_sha1;
    }

    let endpoint = format!("{MODRINTH_API_BASE}/version_files");
    for chunk in unique_hashes.chunks(200) {
        let body = serde_json::json!({
            "hashes": chunk,
            "algorithm": "sha1",
        });
        let Ok(resp) = REQWEST_CLIENT
            .post(&endpoint)
            .header("Accept", "application/json")
            .json(&body)
            .send()
            .await
        else {
            continue;
        };

        if !resp.status().is_success() {
            continue;
        }

        let Ok(map) =
            resp.json::<HashMap<String, ModrinthVersionLookup>>().await
        else {
            continue;
        };

        for (queried_hash, version) in map {
            let norm = queried_hash.trim().to_ascii_lowercase();
            if let Some(matched_file) = version.files.into_iter().find(|f| {
                f.hashes
                    .sha1
                    .as_deref()
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case(&norm))
            }) {
                url_by_sha1.insert(norm, matched_file.url);
            }
        }
    }

    url_by_sha1
}

async fn add_bytes_to_instance(
    instance_id: &str,
    file_name: &str,
    bytes: Bytes,
    class_id: Option<u32>,
    state: &State,
) -> crate::Result<String> {
    if let Some(cid) = class_id {
        let project_type = project_type_for_class(Some(cid), file_name);
        return crate::state::instances::commands::add_project_bytes(
            instance_id,
            file_name,
            bytes,
            None,
            Some(project_type),
            ContentSourceKind::Local,
            None,
            None,
            state,
        )
        .await;
    }

    let is_jar = file_name.to_ascii_lowercase().ends_with(".jar");
    let initial_type = if is_jar { Some(ProjectType::Mod) } else { None };
    let primary = crate::state::instances::commands::add_project_bytes(
        instance_id,
        file_name,
        bytes.clone(),
        None,
        initial_type,
        ContentSourceKind::Local,
        None,
        None,
        state,
    )
    .await;

    if primary.is_err() && initial_type.is_none() {
        return crate::state::instances::commands::add_project_bytes(
            instance_id,
            file_name,
            bytes,
            None,
            Some(ProjectType::ResourcePack),
            ContentSourceKind::Local,
            None,
            None,
            state,
        )
        .await;
    }

    primary
}

fn mod_loader_to_cf_id(loader: ModLoader) -> Option<u32> {
    match loader {
        ModLoader::Forge => Some(1),
        ModLoader::Fabric => Some(4),
        ModLoader::Quilt => Some(5),
        ModLoader::NeoForge => Some(6),
        _ => None,
    }
}

fn mod_loader_to_cf_name(loader: ModLoader) -> Option<&'static str> {
    match loader {
        ModLoader::Forge => Some("Forge"),
        ModLoader::Fabric => Some("Fabric"),
        ModLoader::Quilt => Some("Quilt"),
        ModLoader::NeoForge => Some("NeoForge"),
        _ => None,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfModUpdateCandidate {
    pub mod_id: u64,
    pub mod_name: String,
    pub mod_slug: String,
    pub icon_url: Option<String>,
    pub current_file_id: u64,
    pub current_file_name: String,
    pub current_rel_path: String,
    pub latest_file_id: u64,
    pub latest_file_name: String,
    pub latest_display_name: String,
    pub latest_file_date: String,
    pub release_type: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfInstanceModUpdates {
    pub instance_id: String,
    pub checked_files: usize,
    pub updates: Vec<CfModUpdateCandidate>,
    pub skipped_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfModUpdateSelection {
    pub mod_id: u64,
    pub old_rel_path: String,
    pub new_file_id: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfModUpdateFailure {
    pub mod_id: u64,
    pub file_name: String,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfApplyModUpdatesResult {
    pub updated_count: usize,
    pub failed: Vec<CfModUpdateFailure>,
    pub blocked_files: Vec<CfBlockedFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFingerprintMatch {
    id: u64,
    file: CfFile,
    #[serde(default)]
    latest_files: Vec<CfFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFingerprintData {
    #[serde(default)]
    exact_matches: Vec<CfFingerprintMatch>,
}

#[derive(Deserialize)]
struct CfFingerprintResponse {
    data: CfFingerprintData,
}

/// Computes the CurseForge Murmur2 (seed `1`) fingerprint over non-whitespace bytes.
pub fn compute_cf_fingerprint(bytes: &[u8]) -> u32 {
    const M: u32 = 0x5bd1_e995;
    const R: u32 = 24;

    let filtered: Vec<u8> = bytes
        .iter()
        .copied()
        .filter(|b| !matches!(*b, 0x09 | 0x0A | 0x0D | 0x20))
        .collect();

    let len = filtered.len() as u32;
    let mut h: u32 = 1 ^ len;

    let mut chunks = filtered.chunks_exact(4);
    for chunk in &mut chunks {
        let mut k = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        k = k.wrapping_mul(M);
        k ^= k >> R;
        k = k.wrapping_mul(M);
        h = h.wrapping_mul(M);
        h ^= k;
    }

    let rem = chunks.remainder();
    match rem.len() {
        3 => {
            h ^= (rem[2] as u32) << 16;
            h ^= (rem[1] as u32) << 8;
            h ^= rem[0] as u32;
            h = h.wrapping_mul(M);
        }
        2 => {
            h ^= (rem[1] as u32) << 8;
            h ^= rem[0] as u32;
            h = h.wrapping_mul(M);
        }
        1 => {
            h ^= rem[0] as u32;
            h = h.wrapping_mul(M);
        }
        _ => {}
    }

    h ^= h >> 13;
    h = h.wrapping_mul(M);
    h ^= h >> 15;
    h
}

fn contains_bounded_version_token(haystack: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut offset = 0usize;
    while let Some(rel) = haystack[offset..].find(token) {
        let start = offset + rel;
        let end = start + token.len();
        let before_ok = start == 0
            || !matches!(bytes[start - 1], b'0'..=b'9' | b'.');
        let after_ok = end == bytes.len()
            || !matches!(bytes[end], b'0'..=b'9' | b'.');
        if before_ok && after_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

fn filename_targets_other_mc_version(
    text: &str,
    target_gv: &str,
    file_game_versions: &[String],
) -> bool {
    if target_gv.is_empty() || contains_bounded_version_token(text, target_gv) {
        return false;
    }

    for gv in file_game_versions {
        if gv != target_gv
            && gv.starts_with(|c: char| c.is_ascii_digit())
            && gv.contains('.')
            && contains_bounded_version_token(text, gv)
        {
            return true;
        }
    }

    if let Some((major, _)) = target_gv.split_once('.') {
        let prefix = format!("{major}.");
        let bytes = text.as_bytes();
        let mut offset = 0usize;
        while let Some(rel) = text[offset..].find(&prefix) {
            let start = offset + rel;
            let before_ok = start == 0
                || !matches!(bytes[start - 1], b'0'..=b'9' | b'.');
            if before_ok {
                let mut end = start + prefix.len();
                let mut has_digit = false;
                while end < bytes.len()
                    && (bytes[end].is_ascii_digit() || bytes[end] == b'.')
                {
                    if bytes[end].is_ascii_digit() {
                        has_digit = true;
                    }
                    end += 1;
                }
                while end > start + prefix.len() && bytes[end - 1] == b'.' {
                    end -= 1;
                }
                if has_digit {
                    let candidate = &text[start..end];
                    if candidate != target_gv {
                        return true;
                    }
                }
            }
            offset = start + 1;
        }
    }

    false
}

fn select_compatible_latest_cf_file<'a>(
    current: &CfFile,
    latest_files: &'a [CfFile],
    game_version: &str,
    loader_name: Option<&str>,
) -> Option<&'a CfFile> {
    let mut candidates: Vec<&CfFile> = latest_files
        .iter()
        .filter(|f| {
            let matches_gv = game_version.is_empty()
                || f.game_versions.iter().any(|v| v == game_version);
            let matches_loader = loader_name.is_none_or(|name| {
                f.game_versions
                    .iter()
                    .any(|v| v.eq_ignore_ascii_case(name))
            });
            let wrong_mc_in_name = filename_targets_other_mc_version(
                &f.file_name,
                game_version,
                &f.game_versions,
            ) || filename_targets_other_mc_version(
                &f.display_name,
                game_version,
                &f.game_versions,
            );
            let is_newer = f.id != current.id
                && (f.file_date > current.file_date || f.id > current.id);
            matches_gv && matches_loader && !wrong_mc_in_name && is_newer
        })
        .collect();

    candidates.sort_by(|a, b| {
        let rank = |rt: u32| match rt {
            1 => 0u8,
            2 => 1u8,
            _ => 2u8,
        };
        rank(a.release_type)
            .cmp(&rank(b.release_type))
            .then_with(|| b.file_date.cmp(&a.file_date))
            .then_with(|| b.id.cmp(&a.id))
    });

    candidates.into_iter().next()
}

/// Checks active `mods/*.jar` files in an instance against CurseForge fingerprints
/// to find newer compatible releases.
pub async fn check_instance_mod_updates(
    instance_id: &str,
) -> crate::Result<CfInstanceModUpdates> {
    let api_key = match require_api_key().await {
        Ok(key) => key,
        Err(_) => {
            return Ok(CfInstanceModUpdates {
                instance_id: instance_id.to_string(),
                checked_files: 0,
                updates: Vec::new(),
                skipped_reason: Some("CurseForge API key not configured".into()),
            });
        }
    };

    let state = State::get().await?;
    let meta = crate::api::instance::get(instance_id)
        .await?
        .ok_or_else(|| {
            crate::ErrorKind::InputError(format!("unknown instance id {instance_id}"))
        })?;

    let game_version = meta.applied_content_set.game_version.clone();
    let loader_name = mod_loader_to_cf_name(meta.applied_content_set.loader);
    let mods_dir = state
        .directories
        .instances_dir()
        .join(&meta.instance.path)
        .join("mods");

    let Ok(mut entries) = tokio::fs::read_dir(&mods_dir).await else {
        return Ok(CfInstanceModUpdates {
            instance_id: instance_id.to_string(),
            checked_files: 0,
            updates: Vec::new(),
            skipped_reason: None,
        });
    };

    let mut fp_to_file: HashMap<u32, (String, String)> = HashMap::new();
    let mut fingerprints = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if !file_name.to_ascii_lowercase().ends_with(".jar") {
            continue;
        }
        let Ok(bytes) = tokio::fs::read(entry.path()).await else {
            continue;
        };
        let fp = compute_cf_fingerprint(&bytes);
        let rel_path = format!("mods/{file_name}");
        if fp_to_file.insert(fp, (file_name, rel_path)).is_none() {
            fingerprints.push(fp);
        }
    }

    let checked_files = fingerprints.len();
    if fingerprints.is_empty() {
        return Ok(CfInstanceModUpdates {
            instance_id: instance_id.to_string(),
            checked_files: 0,
            updates: Vec::new(),
            skipped_reason: None,
        });
    }

    let fp_url = format!("{CURSEFORGE_API_BASE}/v1/fingerprints/432");
    let mut matches = Vec::new();
    for chunk in fingerprints.chunks(500) {
        let response = REQWEST_CLIENT
            .post(&fp_url)
            .header("x-api-key", &api_key)
            .header("Accept", "application/json")
            .json(&serde_json::json!({ "fingerprints": chunk }))
            .send()
            .await?;
        let parsed: CfFingerprintResponse =
            decode_cf_json(response, "CurseForge fingerprints API error").await?;
        matches.extend(parsed.data.exact_matches);
    }

    let mut pending: Vec<(CfFingerprintMatch, CfFile, String, String)> = Vec::new();
    let mut mod_ids = Vec::new();
    let mut seen_mods = HashSet::new();

    for m in matches {
        let fp = m.file.file_fingerprint;
        let Some((local_name, rel_path)) = fp_to_file.get(&fp).cloned() else {
            continue;
        };
        let Some(latest) = select_compatible_latest_cf_file(
            &m.file,
            &m.latest_files,
            &game_version,
            loader_name,
        )
        .cloned() else {
            continue;
        };
        if seen_mods.insert(m.id) {
            mod_ids.push(m.id);
        }
        pending.push((m, latest, local_name, rel_path));
    }

    if pending.is_empty() {
        return Ok(CfInstanceModUpdates {
            instance_id: instance_id.to_string(),
            checked_files,
            updates: Vec::new(),
            skipped_reason: None,
        });
    }

    let mut mods_map: HashMap<u64, CfMod> = HashMap::new();
    let mods_url = format!("{CURSEFORGE_API_BASE}/v1/mods");
    for chunk in mod_ids.chunks(100) {
        if let Ok(resp) = REQWEST_CLIENT
            .post(&mods_url)
            .header("x-api-key", &api_key)
            .header("Accept", "application/json")
            .json(&serde_json::json!({ "modIds": chunk }))
            .send()
            .await
            && let Ok(wrapper) =
                decode_cf_json::<CfModsListWrapper>(resp, "CurseForge batch mods error").await
        {
            for mod_info in wrapper.data {
                mods_map.insert(mod_info.id, mod_info);
            }
        }
    }

    let mut updates: Vec<CfModUpdateCandidate> = pending
        .into_iter()
        .map(|(m, latest, local_name, rel_path)| {
            let info = mods_map.get(&m.id);
            let mod_name = info
                .map(|i| i.name.clone())
                .unwrap_or_else(|| format!("CurseForge Mod {}", m.id));
            let mod_slug = info.map(|i| i.slug.clone()).unwrap_or_default();
            let icon_url = info
                .and_then(|i| i.logo.as_ref())
                .and_then(|l| l.thumbnail_url.clone().or_else(|| l.url.clone()));

            CfModUpdateCandidate {
                mod_id: m.id,
                mod_name,
                mod_slug,
                icon_url,
                current_file_id: m.file.id,
                current_file_name: local_name,
                current_rel_path: rel_path,
                latest_file_id: latest.id,
                latest_file_name: latest.file_name,
                latest_display_name: latest.display_name,
                latest_file_date: latest.file_date,
                release_type: latest.release_type,
            }
        })
        .collect();
    updates.sort_by(|a, b| a.mod_name.to_lowercase().cmp(&b.mod_name.to_lowercase()));

    Ok(CfInstanceModUpdates {
        instance_id: instance_id.to_string(),
        checked_files,
        updates,
        skipped_reason: None,
    })
}

/// Applies selected CurseForge mod updates inside an instance and removes
/// replaced `.jar` files once the new file is installed cleanly.
pub async fn apply_instance_mod_updates(
    instance_id: &str,
    updates: Vec<CfModUpdateSelection>,
) -> crate::Result<CfApplyModUpdatesResult> {
    let api_key = require_api_key().await?;
    let state = State::get().await?;
    let meta = crate::api::instance::get(instance_id)
        .await?
        .ok_or_else(|| {
            crate::ErrorKind::InputError(format!("unknown instance id {instance_id}"))
        })?;
    let instance_dir = state.directories.instances_dir().join(&meta.instance.path);

    let mut updated_count = 0usize;
    let mut failed = Vec::new();
    let mut blocked_files = Vec::new();

    for selection in updates {
        let mod_info = match get_mod(selection.mod_id).await {
            Ok(info) => info,
            Err(err) => {
                failed.push(CfModUpdateFailure {
                    mod_id: selection.mod_id,
                    file_name: selection.old_rel_path,
                    error: err.to_string(),
                });
                continue;
            }
        };
        let file = match get_mod_file(selection.mod_id, selection.new_file_id, &api_key).await {
            Ok(file) => file,
            Err(err) => {
                failed.push(CfModUpdateFailure {
                    mod_id: selection.mod_id,
                    file_name: selection.old_rel_path,
                    error: err.to_string(),
                });
                continue;
            }
        };

        let new_file_name = file.file_name.clone();
        match install_mod_file_resolved(instance_id, mod_info, file, &state).await {
            Ok(res) => {
                let is_main_blocked = res
                    .blocked_files
                    .iter()
                    .any(|b| b.project_id == selection.mod_id && b.file_id == selection.new_file_id);
                blocked_files.extend(res.blocked_files);

                if !is_main_blocked && res.installed_path.is_some() {
                    updated_count += 1;
                    let old_name = Path::new(&selection.old_rel_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    if !old_name.is_empty()
                        && !old_name.eq_ignore_ascii_case(&new_file_name)
                        && let Some(clean_rel) = sanitize_zip_relative_path(&selection.old_rel_path)
                    {
                        let _ = tokio::fs::remove_file(instance_dir.join(clean_rel)).await;
                    }
                }
            }
            Err(err) => {
                failed.push(CfModUpdateFailure {
                    mod_id: selection.mod_id,
                    file_name: new_file_name,
                    error: err.to_string(),
                });
            }
        }
    }

    Ok(CfApplyModUpdatesResult {
        updated_count,
        failed,
        blocked_files,
    })
}

async fn list_existing_instance_filenames(
    instance_id: &str,
    state: &State,
) -> HashSet<String> {
    let mut names = HashSet::new();
    let Ok(Some(meta)) = crate::api::instance::get(instance_id).await else {
        return names;
    };
    let mods_dir = state
        .directories
        .instances_dir()
        .join(&meta.instance.path)
        .join("mods");
    let Ok(mut entries) = tokio::fs::read_dir(mods_dir).await else {
        return names;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if let Some(stripped) = lower.strip_suffix(".disabled") {
            names.insert(stripped.to_string());
        }
        names.insert(lower);
    }
    names
}

fn build_blocked_file(
    file: &CfFile,
    mod_info: Option<&CfMod>,
    mod_id: u64,
) -> CfBlockedFile {
    CfBlockedFile {
        project_id: mod_id,
        file_id: file.id,
        file_name: file.file_name.clone(),
        download_page_url: manual_download_url(mod_info, mod_id, file.id),
        sha1: cf_file_sha1(file),
        class_id: mod_info.and_then(|m| m.class_id),
    }
}

async fn download_cf_or_modrinth_mirror(
    file: &CfFile,
    mod_info: Option<&CfMod>,
    mod_id: u64,
) -> crate::Result<Result<(Bytes, bool), CfBlockedFile>> {
    if let Some(url) = file.download_url.as_deref() {
        let bytes = download_bytes(url).await?;
        verify_sha1_if_present_async(file, bytes.clone()).await?;
        return Ok(Ok((bytes, false)));
    }

    if let Some(sha1) = cf_file_sha1(file) {
        let map = lookup_modrinth_urls_by_sha1(&[sha1.clone()]).await;
        if let Some(modrinth_url) = map.get(&sha1)
            && let Ok(bytes) = download_bytes(modrinth_url).await
            && verify_sha1_if_present_async(file, bytes.clone()).await.is_ok()
        {
            return Ok(Ok((bytes, true)));
        }
    }

    Ok(Err(build_blocked_file(file, mod_info, mod_id)))
}

async fn fetch_best_dependency_file(
    dep_mod_id: u64,
    game_version: &str,
    cf_loader_id: Option<u32>,
) -> Option<CfFile> {
    let primary = get_mod_files(
        dep_mod_id,
        Some(game_version.to_string()),
        cf_loader_id,
        Some(0),
        Some(15),
    )
    .await
    .ok()?;

    if let Some(best) = primary
        .data
        .iter()
        .find(|f| f.release_type == 1)
        .or_else(|| primary.data.first())
    {
        return Some(best.clone());
    }

    if cf_loader_id.is_some()
        && let Ok(fallback) = get_mod_files(
            dep_mod_id,
            Some(game_version.to_string()),
            None,
            Some(0),
            Some(15),
        )
        .await
    {
        return fallback
            .data
            .iter()
            .find(|f| f.release_type == 1)
            .or_else(|| fallback.data.first())
            .cloned();
    }

    None
}

async fn install_mod_file_resolved(
    instance_id: &str,
    mod_info: CfMod,
    file: CfFile,
    state: &State,
) -> crate::Result<CfInstallModResult> {
    let mod_id = mod_info.id;
    let mut blocked_files: Vec<CfBlockedFile> = Vec::new();
    let mut installed_dependencies: Vec<String> = Vec::new();
    let mut mirrored_from_modrinth: usize = 0;

    let installed_path =
        match download_cf_or_modrinth_mirror(&file, Some(&mod_info), mod_id)
            .await?
        {
            Ok((bytes, mirrored)) => {
                if mirrored {
                    mirrored_from_modrinth += 1;
                }
                let cid = mod_info.class_id.unwrap_or(CLASS_MODS);
                let path = add_bytes_to_instance(
                    instance_id,
                    &file.file_name,
                    bytes,
                    Some(cid),
                    state,
                )
                .await?;
                Some(path)
            }
            Err(blocked) => {
                blocked_files.push(blocked);
                None
            }
        };

    // Resolve required dependencies recursively for modded loaders up to MAX_DEPENDENCY_DEPTH.
    if let Ok(Some(inst_meta)) = crate::api::instance::get(instance_id).await
        && inst_meta.applied_content_set.loader != ModLoader::Vanilla
    {
        let gv = inst_meta.applied_content_set.game_version.clone();
        let cf_loader_id =
            mod_loader_to_cf_id(inst_meta.applied_content_set.loader);
        let mut existing_filenames =
            list_existing_instance_filenames(instance_id, state).await;
        existing_filenames.insert(file.file_name.to_ascii_lowercase());

        let mut visited_mods = HashSet::new();
        visited_mods.insert(mod_id);

        let mut current_level: Vec<u64> = file
            .dependencies
            .iter()
            .filter(|d| d.relation_type == RELATION_REQUIRED_DEPENDENCY)
            .filter(|d| visited_mods.insert(d.mod_id))
            .map(|d| d.mod_id)
            .collect();

        let api_key_opt = require_api_key().await.ok();

        for depth in 1..=MAX_DEPENDENCY_DEPTH {
            if current_level.is_empty() {
                break;
            }
            let remaining = MAX_DEPENDENCY_COUNT
                .saturating_sub(installed_dependencies.len() + blocked_files.len());
            if remaining == 0 {
                break;
            }
            current_level.truncate(remaining);

            let resolved_files = futures::stream::iter(
                current_level.into_iter().map(|dep_mod_id| {
                    let gv_ref = gv.as_str();
                    async move {
                        let dep_file =
                            fetch_best_dependency_file(dep_mod_id, gv_ref, cf_loader_id)
                                .await;
                        (dep_mod_id, dep_file)
                    }
                }),
            )
            .buffer_unordered(6)
            .collect::<Vec<_>>()
            .await;

            let mut to_install: Vec<(u64, CfFile)> = Vec::new();
            for (dep_mod_id, dep_file_opt) in resolved_files {
                let Some(dep_file) = dep_file_opt else {
                    continue;
                };
                let dep_file_lower = dep_file.file_name.to_ascii_lowercase();
                if !existing_filenames.insert(dep_file_lower) {
                    continue;
                }
                to_install.push((dep_mod_id, dep_file));
            }
            if to_install.is_empty() {
                break;
            }

            let mut dep_mods_by_id: HashMap<u64, CfMod> = HashMap::new();
            if let Some(ref api_key) = api_key_opt {
                let dep_ids: Vec<u64> =
                    to_install.iter().map(|(id, _)| *id).collect();
                let url = format!("{CURSEFORGE_API_BASE}/v1/mods");
                for chunk in dep_ids.chunks(200) {
                    let body = serde_json::json!({ "modIds": chunk });
                    if let Ok(resp) = REQWEST_CLIENT
                        .post(&url)
                        .header("x-api-key", api_key)
                        .header("Accept", "application/json")
                        .json(&body)
                        .send()
                        .await
                        && resp.status().is_success()
                        && let Ok(wrapper) = resp.json::<serde_json::Value>().await
                        && let Some(arr) =
                            wrapper.get("data").and_then(|d| d.as_array())
                    {
                        for item in arr {
                            if let Ok(m) =
                                serde_json::from_value::<CfMod>(item.clone())
                            {
                                dep_mods_by_id.insert(m.id, m);
                            }
                        }
                    }
                }
            }

            let dep_mods_ref = &dep_mods_by_id;
            let download_outcomes = futures::stream::iter(
                to_install.into_iter().map(|(dep_mod_id, dep_file)| async move {
                    let dep_mod = dep_mods_ref.get(&dep_mod_id);
                    let dl = download_cf_or_modrinth_mirror(
                        &dep_file,
                        dep_mod,
                        dep_mod_id,
                    )
                    .await;
                    (dep_mod_id, dep_file, dl)
                }),
            )
            .buffer_unordered(4)
            .collect::<Vec<_>>()
            .await;

            let mut next_level: Vec<u64> = Vec::new();
            for (dep_mod_id, dep_file, dl_res) in download_outcomes {
                let dep_mod = dep_mods_by_id.get(&dep_mod_id);
                let dep_label = dep_mod
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| dep_file.file_name.clone());

                match dl_res {
                    Ok(Ok((dep_bytes, dep_mirrored))) => {
                        if dep_mirrored {
                            mirrored_from_modrinth += 1;
                        }
                        let cid = dep_mod
                            .and_then(|m| m.class_id)
                            .unwrap_or(CLASS_MODS);
                        if add_bytes_to_instance(
                            instance_id,
                            &dep_file.file_name,
                            dep_bytes,
                            Some(cid),
                            state,
                        )
                        .await
                        .is_ok()
                        {
                            installed_dependencies.push(dep_label);
                        }
                    }
                    Ok(Err(dep_blocked)) => {
                        blocked_files.push(dep_blocked);
                    }
                    Err(_) => continue,
                }

                if depth < MAX_DEPENDENCY_DEPTH {
                    for nested in &dep_file.dependencies {
                        if nested.relation_type == RELATION_REQUIRED_DEPENDENCY
                            && visited_mods.insert(nested.mod_id)
                        {
                            next_level.push(nested.mod_id);
                        }
                    }
                }
            }

            current_level = next_level;
        }
    }

    crate::state::sync_content_files(instance_id, state).await?;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;

    Ok(CfInstallModResult {
        installed_path,
        file_name: file.file_name,
        blocked_file: blocked_files.first().cloned(),
        blocked_files,
        installed_dependencies,
        mirrored_from_modrinth,
    })
}

pub async fn install_mod_file(
    instance_id: &str,
    mod_id: u64,
    file_id: u64,
) -> crate::Result<CfInstallModResult> {
    let api_key = require_api_key().await?;
    let mod_info = get_mod(mod_id).await?;
    let file = get_mod_file(mod_id, file_id, &api_key).await?;
    let state = State::get().await?;
    install_mod_file_resolved(instance_id, mod_info, file, &state).await
}

fn parse_cf_loader(mod_loaders: &[CfPackModLoader]) -> (ModLoader, Option<String>) {
    let selected = mod_loaders
        .iter()
        .find(|l| l.primary)
        .or_else(|| mod_loaders.first());

    let Some(loader) = selected else {
        return (ModLoader::Vanilla, None);
    };

    let lower = loader.id.trim().to_ascii_lowercase();
    if let Some(ver) = lower.strip_prefix("forge-") {
        return (ModLoader::Forge, Some(ver.to_string()));
    }
    if let Some(ver) = lower.strip_prefix("neoforge-") {
        return (ModLoader::NeoForge, Some(ver.to_string()));
    }
    if let Some(ver) = lower.strip_prefix("fabric-") {
        return (ModLoader::Fabric, Some(ver.to_string()));
    }
    if let Some(ver) = lower.strip_prefix("quilt-") {
        return (ModLoader::Quilt, Some(ver.to_string()));
    }
    (ModLoader::Vanilla, None)
}

fn sanitize_zip_relative_path(raw: &str) -> Option<PathBuf> {
    let mut clean = PathBuf::new();
    for component in Path::new(raw).components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn should_preserve_user_override_file(relative_path: &Path) -> bool {
    let normalized = relative_path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "options.txt"
            | "optionsof.txt"
            | "optionsshaders.txt"
            | "servers.dat"
            | "servers.dat_old"
    )
}

fn extract_pack_overrides_sync(
    zip_bytes: &[u8],
    overrides_dir_name: &str,
    instance_dir: &Path,
    preserve_user_files: bool,
) -> crate::Result<usize> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip_bytes))
        .context("Failed to open CurseForge modpack zip archive")?;

    let prefix = format!(
        "{}/",
        overrides_dir_name.trim_matches('/')
    );
    let client_prefix = "client-overrides/";
    let mut extracted = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name()?.replace('\\', "/");
        let relative_str = if let Some(rest) = name.strip_prefix(&prefix) {
            rest
        } else if let Some(rest) = name.strip_prefix(client_prefix) {
            rest
        } else {
            continue;
        };

        let Some(relative_path) = sanitize_zip_relative_path(relative_str) else {
            continue;
        };
        let target = instance_dir.join(&relative_path);
        if preserve_user_files
            && should_preserve_user_override_file(&relative_path)
            && target.exists()
        {
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&target)?;
        std::io::copy(&mut entry, &mut out)?;
        extracted += 1;
    }

    Ok(extracted)
}

fn read_manifest_from_zip_sync(zip_bytes: &[u8]) -> crate::Result<CfPackManifest> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip_bytes))
        .context("Failed to read CurseForge modpack archive")?;
    let mut manifest_file = archive
        .by_name("manifest.json")
        .context("Archive does not contain a CurseForge manifest.json")?;
    let mut contents = String::new();
    manifest_file.read_to_string(&mut contents)?;
    let manifest: CfPackManifest = serde_json::from_str(&contents)
        .context("Failed to parse CurseForge manifest.json")?;
    Ok(manifest)
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CfInstallProgressEvent {
    pub job_id: String,
    pub title: String,
    pub icon_url: Option<String>,
    pub instance_id: Option<String>,
    pub stage: String,
    pub current: usize,
    pub total: usize,
    pub progress: f64,
    pub error: Option<String>,
}

pub type CfProgressCallback = Arc<dyn Fn(CfInstallProgressEvent) + Send + Sync>;

fn mod_icon_url(mod_info: &CfMod) -> Option<String> {
    mod_info
        .logo
        .as_ref()
        .and_then(|l| l.url.as_deref().or(l.thumbnail_url.as_deref()))
        .map(str::to_string)
}

fn emit_cf_progress(
    cb: &Option<CfProgressCallback>,
    job_id: &str,
    title: &str,
    icon_url: Option<&str>,
    instance_id: Option<&str>,
    stage: &str,
    current: usize,
    total: usize,
    progress: f64,
    error: Option<String>,
) {
    if let Some(callback) = cb {
        callback(CfInstallProgressEvent {
            job_id: job_id.to_string(),
            title: title.to_string(),
            icon_url: icon_url.map(str::to_string),
            instance_id: instance_id.map(str::to_string),
            stage: stage.to_string(),
            current,
            total,
            progress: progress.clamp(0.0, 1.0),
            error,
        });
    }
}

fn mod_download_progress(done: usize, total: usize) -> f64 {
    if total == 0 {
        return 0.85;
    }
    0.22 + 0.63 * (done.min(total) as f64 / total as f64)
}

fn cf_link_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join(CF_LINK_FILE_NAME)
}

async fn instance_dir_for_id(
    instance_id: &str,
    state: &State,
) -> crate::Result<(crate::state::InstanceMetadata, PathBuf)> {
    let metadata = crate::api::instance::get(instance_id)
        .await?
        .ok_or_else(|| {
            ErrorKind::InputError(format!("Инстанс {instance_id} не найден."))
        })?;
    let dir = state.directories.instances_dir().join(&metadata.instance.path);
    Ok((metadata, dir))
}

async fn read_instance_link(
    instance_dir: &Path,
) -> crate::Result<Option<CfInstanceLink>> {
    let path = cf_link_path(instance_dir);
    if !tokio::fs::try_exists(&path).await? {
        return Ok(None);
    }
    let bytes = tokio::fs::read(&path).await?;
    let parsed: CfInstanceLink = serde_json::from_slice(&bytes)
        .context("Failed to parse CurseForge link metadata")?;
    Ok(Some(parsed))
}

async fn write_instance_link(
    instance_dir: &Path,
    link: &CfInstanceLink,
) -> crate::Result<()> {
    let path = cf_link_path(instance_dir);
    io::create_dir_all(instance_dir).await?;
    let json = serde_json::to_vec_pretty(link)?;
    tokio::fs::write(&path, json).await?;
    Ok(())
}

async fn delete_instance_link(instance_dir: &Path) -> crate::Result<()> {
    let path = cf_link_path(instance_dir);
    if tokio::fs::try_exists(&path).await? {
        tokio::fs::remove_file(&path).await?;
    }
    Ok(())
}

pub(crate) async fn get_instance_modpack_url(
    instance_dir: &Path,
) -> Option<String> {
    let link = read_instance_link(instance_dir).await.ok()??;
    if let Some(url) = link.website_url.filter(|u| !u.trim().is_empty()) {
        return Some(url);
    }
    if !link.mod_slug.trim().is_empty() {
        return Some(format!(
            "https://www.curseforge.com/minecraft/modpacks/{}",
            link.mod_slug.trim()
        ));
    }
    None
}

fn mod_website_url(mod_info: &CfMod) -> Option<String> {
    mod_info
        .links
        .as_ref()
        .and_then(|l| l.website_url.clone())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if mod_info.slug.trim().is_empty() {
                None
            } else {
                let section = match mod_info.class_id {
                    Some(CLASS_MODPACKS) => "modpacks",
                    Some(CLASS_RESOURCEPACKS) => "texture-packs",
                    Some(CLASS_SHADERS) => "shaders",
                    _ => "mc-mods",
                };
                Some(format!(
                    "https://www.curseforge.com/minecraft/{section}/{}",
                    mod_info.slug
                ))
            }
        })
}

fn normalize_managed_path(raw: &str) -> Option<String> {
    let clean = sanitize_zip_relative_path(&raw.replace('\\', "/"))?;
    let normalized = clean.to_string_lossy().replace('\\', "/");
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

fn build_instance_link(
    mod_info: &CfMod,
    file: &CfFile,
    managed_files: Vec<String>,
) -> CfInstanceLink {
    let mut deduped = Vec::new();
    let mut seen = HashSet::new();
    for raw in managed_files {
        if let Some(norm) = normalize_managed_path(&raw) {
            let key = norm.to_ascii_lowercase();
            if seen.insert(key) {
                deduped.push(norm);
            }
        }
    }

    CfInstanceLink {
        mod_id: mod_info.id,
        file_id: file.id,
        mod_name: mod_info.name.clone(),
        mod_slug: mod_info.slug.clone(),
        website_url: mod_website_url(mod_info),
        logo_url: mod_icon_url(mod_info),
        file_display_name: file.display_name.clone(),
        file_name: file.file_name.clone(),
        file_date: Some(file.file_date.clone()),
        linked_at: chrono::Utc::now().to_rfc3339(),
        managed_files: deduped,
    }
}

fn compute_stale_managed_files(
    old_managed: &[String],
    new_managed: &HashSet<String>,
) -> Vec<String> {
    let new_normalized: HashSet<String> = new_managed
        .iter()
        .filter_map(|p| normalize_managed_path(p))
        .map(|p| p.to_ascii_lowercase())
        .collect();
    let new_stems: HashSet<String> = new_normalized
        .iter()
        .map(|p| p.trim_end_matches(".disabled").to_string())
        .collect();

    let mut stale = Vec::new();
    let mut seen = HashSet::new();
    for old in old_managed {
        let Some(norm) = normalize_managed_path(old) else {
            continue;
        };
        let lower = norm.to_ascii_lowercase();
        let stem = lower.trim_end_matches(".disabled");
        if !new_normalized.contains(&lower)
            && !new_stems.contains(stem)
            && seen.insert(lower)
        {
            stale.push(norm);
        }
    }
    stale
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParsedCfRef {
    ModId {
        mod_id: u64,
        file_id: Option<u64>,
    },
    Slug {
        slug: String,
        file_id: Option<u64>,
    },
}

fn parse_trailing_file_id(segments: &[&str]) -> Option<u64> {
    for pair in segments.windows(2) {
        if (pair[0].eq_ignore_ascii_case("files")
            || pair[0].eq_ignore_ascii_case("download"))
            && let Ok(fid) = pair[1].parse::<u64>()
        {
            return Some(fid);
        }
    }
    None
}

fn parse_cf_modpack_reference(raw: &str) -> Option<ParsedCfRef> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(mod_id) = trimmed.parse::<u64>() {
        return Some(ParsedCfRef::ModId {
            mod_id,
            file_id: None,
        });
    }

    let without_query = trimmed
        .split(['?', '#'])
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches('/');

    if without_query.contains("://")
        || without_query.to_ascii_lowercase().contains("curseforge.com")
    {
        let path_part = if let Some(idx) = without_query.find("://") {
            let after_scheme = &without_query[idx + 3..];
            after_scheme.split_once('/').map(|(_, p)| p).unwrap_or("")
        } else if let Some(idx) =
            without_query.to_ascii_lowercase().find("curseforge.com")
        {
            let after_host = &without_query[idx + "curseforge.com".len()..];
            after_host.trim_start_matches('/')
        } else {
            without_query
        };

        let segments: Vec<&str> = path_part
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();

        for (i, seg) in segments.iter().enumerate() {
            if seg.eq_ignore_ascii_case("projects")
                && let Some(id_seg) = segments.get(i + 1)
                && let Ok(mod_id) = id_seg.parse::<u64>()
            {
                let file_id = parse_trailing_file_id(&segments[i + 2..]);
                return Some(ParsedCfRef::ModId { mod_id, file_id });
            }
            if seg.eq_ignore_ascii_case("modpacks")
                && let Some(slug_seg) = segments.get(i + 1)
            {
                let slug = slug_seg.trim().to_ascii_lowercase();
                if !slug.is_empty() {
                    let file_id = parse_trailing_file_id(&segments[i + 2..]);
                    return Some(ParsedCfRef::Slug { slug, file_id });
                }
            }
        }
        return None;
    }

    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(ParsedCfRef::Slug {
            slug: trimmed.to_ascii_lowercase(),
            file_id: None,
        });
    }

    None
}

fn parse_cf_file_timestamp(raw: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(raw.trim())
        .ok()
        .map(|dt| dt.timestamp_millis())
}

fn compare_cf_files_desc(a: &CfFile, b: &CfFile) -> std::cmp::Ordering {
    match (
        parse_cf_file_timestamp(&a.file_date),
        parse_cf_file_timestamp(&b.file_date),
    ) {
        (Some(ta), Some(tb)) => tb.cmp(&ta).then_with(|| b.id.cmp(&a.id)),
        _ => b
            .file_date
            .cmp(&a.file_date)
            .then_with(|| b.id.cmp(&a.id)),
    }
}

fn is_newer_cf_file(
    candidate: &CfFile,
    current_date: Option<&str>,
    current_file_id: u64,
) -> bool {
    if candidate.id == current_file_id {
        return false;
    }
    match (
        parse_cf_file_timestamp(&candidate.file_date),
        current_date.and_then(parse_cf_file_timestamp),
    ) {
        (Some(tc), Some(tcur)) => {
            tc > tcur || (tc == tcur && candidate.id > current_file_id)
        }
        _ => candidate.id > current_file_id,
    }
}

async fn download_and_parse_modpack_zip(
    mod_info: &CfMod,
    file_id: u64,
    api_key: &str,
) -> crate::Result<(CfFile, Bytes, CfPackManifest)> {
    let pack_file = get_mod_file(mod_info.id, file_id, api_key).await?;
    let pack_download_url = if let Some(url) = pack_file.download_url.clone() {
        url
    } else if let Some(sha1) = cf_file_sha1(&pack_file) {
        let mirror_map = lookup_modrinth_urls_by_sha1(&[sha1.clone()]).await;
        mirror_map.get(&sha1).cloned().ok_or_else(|| {
            ErrorKind::InputError(format!(
                "This CurseForge modpack has disabled third-party downloads. Download it manually at {}",
                manual_download_url(Some(mod_info), mod_info.id, file_id)
            ))
        })?
    } else {
        return Err(ErrorKind::InputError(format!(
            "This CurseForge modpack has disabled third-party downloads. Download it manually at {}",
            manual_download_url(Some(mod_info), mod_info.id, file_id)
        ))
        .into());
    };

    let zip_bytes = download_bytes(&pack_download_url).await?;
    verify_sha1_if_present_async(&pack_file, zip_bytes.clone()).await?;
    let zip_bytes_clone = zip_bytes.clone();
    let manifest = tokio::task::spawn_blocking(move || {
        read_manifest_from_zip_sync(&zip_bytes_clone)
    })
    .await??;
    Ok((pack_file, zip_bytes, manifest))
}

async fn index_existing_instance_files(
    instance_dir: &Path,
) -> HashMap<String, Vec<(String, PathBuf, u64)>> {
    let mut index: HashMap<String, Vec<(String, PathBuf, u64)>> = HashMap::new();
    for folder in ["mods", "resourcepacks", "shaderpacks"] {
        let dir = instance_dir.join(folder);
        let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(meta) = entry.metadata().await else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let entry_val = (format!("{folder}/{name}"), entry.path(), meta.len());
            index.entry(lower).or_default().push(entry_val);
        }
    }
    index
}

async fn find_matching_existing_file_indexed(
    index: &HashMap<String, Vec<(String, PathBuf, u64)>>,
    cf_file: &CfFile,
) -> Option<String> {
    if !path_util::is_safe_file_name(&cf_file.file_name) {
        return None;
    }
    let expected_sha1 = cf_file_sha1(cf_file);
    let lower = cf_file.file_name.to_ascii_lowercase();
    let disabled_lower = format!("{lower}.disabled");

    for key in [lower.as_str(), disabled_lower.as_str()] {
        let Some(matches) = index.get(key) else {
            continue;
        };
        for (rel_path, full_path, len) in matches {
            if cf_file.file_length > 0 && *len != cf_file.file_length {
                continue;
            }
            if let Some(ref sha1) = expected_sha1 {
                let Ok(bytes) = tokio::fs::read(full_path).await else {
                    continue;
                };
                let actual = sha1_hex_async(Bytes::from(bytes)).await;
                if actual.eq_ignore_ascii_case(sha1) {
                    return Some(rel_path.clone());
                }
            } else if cf_file.file_length > 0 {
                return Some(rel_path.clone());
            }
        }
    }
    None
}

struct ManifestInstallOutcome {
    installed_files: usize,
    skipped_files: usize,
    total_download_candidates: usize,
    blocked_files: Vec<CfBlockedFile>,
    mirrored_from_modrinth: usize,
    managed_files: Vec<String>,
}

struct CfProgressCtx<'a> {
    on_progress: &'a Option<CfProgressCallback>,
    job_id: &'a str,
    title: &'a str,
    icon_url: Option<&'a str>,
    instance_id: &'a str,
}

async fn install_manifest_files_to_instance(
    required_files: Vec<CfPackManifestFile>,
    api_key: &str,
    state: &State,
    existing_instance_dir: Option<&Path>,
    progress: &CfProgressCtx<'_>,
) -> crate::Result<ManifestInstallOutcome> {
    emit_cf_progress(
        progress.on_progress,
        progress.job_id,
        progress.title,
        progress.icon_url,
        Some(progress.instance_id),
        "resolving_files",
        0,
        required_files.len(),
        0.16,
        None,
    );

    let file_ids: Vec<u64> =
        required_files.iter().map(|f| f.file_id).collect();
    let resolved_files = get_files_batch(&file_ids, api_key).await?;

    let files_by_id: HashMap<u64, CfFile> =
        resolved_files.into_iter().map(|f| (f.id, f)).collect();

    let mut skipped_files: usize = 0;
    let mut managed_files: Vec<String> = Vec::new();
    let pending_entries: Vec<CfPackManifestFile> =
        if let Some(existing_dir) = existing_instance_dir {
            let existing_index = index_existing_instance_files(existing_dir).await;
            let checks = futures::stream::iter(required_files.into_iter().map(
                |entry| {
                    let cf_file = files_by_id.get(&entry.file_id);
                    let existing_index = &existing_index;
                    async move {
                        if let Some(cf_file) = cf_file
                            && let Some(rel_path) =
                                find_matching_existing_file_indexed(
                                    existing_index,
                                    cf_file,
                                )
                                .await
                        {
                            (entry, Some(rel_path))
                        } else {
                            (entry, None)
                        }
                    }
                },
            ))
            .buffer_unordered(8)
            .collect::<Vec<_>>()
            .await;

            let mut pending = Vec::with_capacity(checks.len());
            for (entry, matched) in checks {
                if let Some(rel_path) = matched {
                    managed_files.push(rel_path);
                    skipped_files += 1;
                } else {
                    pending.push(entry);
                }
            }
            pending
        } else {
            required_files
        };

    let mut project_ids_to_lookup: Vec<u64> = Vec::new();
    let mut seen_projects = HashSet::new();
    let mut missing_hashes: Vec<String> = Vec::new();
    for entry in &pending_entries {
        if let Some(f) = files_by_id.get(&entry.file_id)
            && f.download_url.is_none()
        {
            if seen_projects.insert(entry.project_id) {
                project_ids_to_lookup.push(entry.project_id);
            }
            if let Some(sha1) = cf_file_sha1(f) {
                missing_hashes.push(sha1);
            }
        }
    }

    let lookup_mods_fut = async {
        let mut mods_by_id: HashMap<u64, CfMod> = HashMap::new();
        if !project_ids_to_lookup.is_empty() {
            let url = format!("{CURSEFORGE_API_BASE}/v1/mods");
            for chunk in project_ids_to_lookup.chunks(200) {
                let body = serde_json::json!({ "modIds": chunk });
                if let Ok(resp) = REQWEST_CLIENT
                    .post(&url)
                    .header("x-api-key", api_key)
                    .header("Accept", "application/json")
                    .json(&body)
                    .send()
                    .await
                    && resp.status().is_success()
                    && let Ok(wrapper) = resp.json::<serde_json::Value>().await
                    && let Some(arr) =
                        wrapper.get("data").and_then(|d| d.as_array())
                {
                    for item in arr {
                        if let Ok(m) =
                            serde_json::from_value::<CfMod>(item.clone())
                        {
                            mods_by_id.insert(m.id, m);
                        }
                    }
                }
            }
        }
        mods_by_id
    };

    let (mods_by_id, modrinth_mirror_urls) = tokio::join!(
        lookup_mods_fut,
        lookup_modrinth_urls_by_sha1(&missing_hashes),
    );

    let mut blocked_files = Vec::new();
    let mut downloadable: Vec<(CfFile, CfBlockedFile)> = Vec::new();
    let mut mirrored_from_modrinth: usize = 0;

    for entry in pending_entries {
        if let Some(cf_file) = files_by_id.get(&entry.file_id) {
            let blocked_fallback = build_blocked_file(
                cf_file,
                mods_by_id.get(&entry.project_id),
                entry.project_id,
            );
            if cf_file.download_url.is_some() {
                downloadable.push((cf_file.clone(), blocked_fallback));
            } else if let Some(sha1) = cf_file_sha1(cf_file)
                && let Some(modrinth_url) = modrinth_mirror_urls.get(&sha1)
            {
                let mut cloned = cf_file.clone();
                cloned.download_url = Some(modrinth_url.clone());
                mirrored_from_modrinth += 1;
                downloadable.push((cloned, blocked_fallback));
            } else {
                blocked_files.push(blocked_fallback);
            }
        } else {
            blocked_files.push(CfBlockedFile {
                project_id: entry.project_id,
                file_id: entry.file_id,
                file_name: format!("file-{}.jar", entry.file_id),
                download_page_url: manual_download_url(
                    mods_by_id.get(&entry.project_id),
                    entry.project_id,
                    entry.file_id,
                ),
                sha1: None,
                class_id: mods_by_id
                    .get(&entry.project_id)
                    .and_then(|m| m.class_id),
            });
        }
    }

    let total_mods = downloadable.len();
    emit_cf_progress(
        progress.on_progress,
        progress.job_id,
        progress.title,
        progress.icon_url,
        Some(progress.instance_id),
        "downloading_mods",
        0,
        total_mods,
        0.22,
        None,
    );

    let completed = Arc::new(AtomicUsize::new(0));
    let instance_id_ref = progress.instance_id;
    let on_progress_ref = progress.on_progress;
    let job_id_ref = progress.job_id;
    let title_ref = progress.title;
    let icon_ref = progress.icon_url;

    let concurrency = crate::state::Settings::get(&state.pool)
        .await
        .ok()
        .map(|s| s.max_concurrent_downloads.clamp(4, 12))
        .unwrap_or(8);

    let download_results = futures::stream::iter(
        downloadable.into_iter().map(|(cf_file, blocked_fallback)| {
            let completed = Arc::clone(&completed);
            async move {
                let item_res = async {
                    let Some(url) = cf_file.download_url.as_deref() else {
                        return Err(blocked_fallback);
                    };
                    let bytes = match download_bytes(url).await {
                        Ok(b) => b,
                        Err(_) => return Err(blocked_fallback),
                    };
                    if verify_sha1_if_present_async(&cf_file, bytes.clone())
                        .await
                        .is_err()
                    {
                        return Err(blocked_fallback);
                    }
                    match add_bytes_to_instance(
                        instance_id_ref,
                        &cf_file.file_name,
                        bytes,
                        blocked_fallback.class_id,
                        state,
                    )
                    .await
                    {
                        Ok(rel_path) => Ok(rel_path),
                        Err(_) => Err(blocked_fallback),
                    }
                }
                .await;

                let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
                emit_cf_progress(
                    on_progress_ref,
                    job_id_ref,
                    title_ref,
                    icon_ref,
                    Some(instance_id_ref),
                    "downloading_mods",
                    done,
                    total_mods,
                    mod_download_progress(done, total_mods),
                    None,
                );
                item_res
            }
        }),
    )
    .buffer_unordered(concurrency)
    .collect::<Vec<_>>()
    .await;

    let mut installed_files = 0usize;
    for res in download_results {
        match res {
            Ok(rel_path) => {
                installed_files += 1;
                managed_files.push(rel_path);
            }
            Err(failed_blocked) => blocked_files.push(failed_blocked),
        }
    }

    Ok(ManifestInstallOutcome {
        installed_files,
        skipped_files,
        total_download_candidates: total_mods,
        blocked_files,
        mirrored_from_modrinth,
        managed_files,
    })
}

pub async fn install_modpack(
    mod_id: u64,
    file_id: u64,
    custom_name: Option<String>,
) -> crate::Result<CfInstallModpackResult> {
    install_modpack_with_progress(mod_id, file_id, custom_name, None).await
}

pub async fn install_modpack_with_progress(
    mod_id: u64,
    file_id: u64,
    custom_name: Option<String>,
    on_progress: Option<CfProgressCallback>,
) -> crate::Result<CfInstallModpackResult> {
    let api_key = require_api_key().await?;
    let mod_info = get_mod(mod_id).await?;
    let job_id = format!("cf-pack-{}", uuid::Uuid::new_v4());
    let custom_trimmed = custom_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut title = custom_trimmed
        .clone()
        .unwrap_or_else(|| mod_info.name.clone());
    let icon_url = mod_icon_url(&mod_info);

    emit_cf_progress(
        &on_progress,
        &job_id,
        &title,
        icon_url.as_deref(),
        None,
        "downloading_pack",
        0,
        0,
        0.03,
        None,
    );

    let (pack_file, zip_bytes, manifest) =
        match download_and_parse_modpack_zip(&mod_info, file_id, &api_key).await
        {
            Ok(res) => res,
            Err(err) => {
                emit_cf_progress(
                    &on_progress,
                    &job_id,
                    &title,
                    icon_url.as_deref(),
                    None,
                    "failed",
                    0,
                    0,
                    0.0,
                    Some(err.to_string()),
                );
                return Err(err);
            }
        };

    let instance_name = custom_trimmed
        .or_else(|| manifest.name.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| mod_info.name.clone());
    title = instance_name.clone();

    emit_cf_progress(
        &on_progress,
        &job_id,
        &title,
        icon_url.as_deref(),
        None,
        "creating_instance",
        0,
        0,
        0.10,
        None,
    );

    let game_version = manifest.minecraft.version.clone();
    let (loader, raw_loader_version) =
        parse_cf_loader(&manifest.minecraft.mod_loaders);

    let state = State::get().await?;
    let instance_id = match provision_curseforge_instance(
        instance_name.clone(),
        &game_version,
        loader,
        raw_loader_version.as_deref(),
        &mod_info,
        &state,
    )
    .await
    {
        Ok(id) => id,
        Err(err) => {
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                None,
                "failed",
                0,
                0,
                0.0,
                Some(err.to_string()),
            );
            return Err(err);
        }
    };

    set_instance_install_stage(
        &instance_id,
        InstanceInstallStage::PackInstalling,
        &state.pool,
    )
    .await?;
    let _ = emit_instance(&instance_id, InstancePayloadType::Edited).await;

    let required_files: Vec<CfPackManifestFile> = manifest
        .files
        .into_iter()
        .filter(|f| f.required)
        .collect();
    let mut final_total_mods = required_files.len();

    let install_body: crate::Result<(CfInstallModpackResult, usize)> = async {
        let progress_ctx = CfProgressCtx {
            on_progress: &on_progress,
            job_id: &job_id,
            title: &title,
            icon_url: icon_url.as_deref(),
            instance_id: &instance_id,
        };
        let outcome = install_manifest_files_to_instance(
            required_files,
            &api_key,
            &state,
            None,
            &progress_ctx,
        )
        .await?;
        final_total_mods = outcome.total_download_candidates;

        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(&instance_id),
            "extracting_overrides",
            outcome.total_download_candidates,
            outcome.total_download_candidates,
            0.88,
            None,
        );

        let (_, instance_dir) =
            instance_dir_for_id(&instance_id, &state).await?;
        let overrides_name = manifest
            .overrides
            .unwrap_or_else(|| "overrides".to_string());
        let zip_bytes_overrides = zip_bytes;
        let instance_dir_overrides = instance_dir.clone();
        tokio::task::spawn_blocking(move || {
            extract_pack_overrides_sync(
                &zip_bytes_overrides,
                &overrides_name,
                &instance_dir_overrides,
                false,
            )
        })
        .await??;

        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(&instance_id),
            "finalizing",
            outcome.total_download_candidates,
            outcome.total_download_candidates,
            0.95,
            None,
        );

        let link = build_instance_link(&mod_info, &pack_file, outcome.managed_files);
        write_instance_link(&instance_dir, &link).await?;

        crate::state::sync_content_files(&instance_id, &state).await?;

        Ok((
            CfInstallModpackResult {
                instance_id: instance_id.clone(),
                instance_name,
                installed_files: outcome.installed_files,
                blocked_files: outcome.blocked_files,
                installed_dependencies: Vec::new(),
                mirrored_from_modrinth: outcome.mirrored_from_modrinth,
            },
            outcome.total_download_candidates,
        ))
    }
    .await;

    match install_body {
        Ok((result, done_total)) => {
            set_instance_install_stage(
                &instance_id,
                InstanceInstallStage::Installed,
                &state.pool,
            )
            .await?;
            emit_instance(&instance_id, InstancePayloadType::Edited).await?;
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                Some(&instance_id),
                "succeeded",
                done_total,
                done_total,
                1.0,
                None,
            );
            Ok(result)
        }
        Err(err) => {
            let _ = set_instance_install_stage(
                &instance_id,
                InstanceInstallStage::NotInstalled,
                &state.pool,
            )
            .await;
            let _ = emit_instance(&instance_id, InstancePayloadType::Edited).await;
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                Some(&instance_id),
                "failed",
                0,
                final_total_mods,
                0.0,
                Some(err.to_string()),
            );
            Err(err)
        }
    }
}

pub async fn get_instance_link(
    instance_id: &str,
) -> crate::Result<Option<CfInstanceLink>> {
    let state = State::get().await?;
    let (_, instance_dir) = instance_dir_for_id(instance_id, &state).await?;
    read_instance_link(&instance_dir).await
}

pub async fn link_instance(
    instance_id: &str,
    mod_id: u64,
    file_id: Option<u64>,
) -> crate::Result<CfInstanceLink> {
    let api_key = require_api_key().await?;
    let state = State::get().await?;
    let (_, instance_dir) = instance_dir_for_id(instance_id, &state).await?;

    let mod_info = get_mod(mod_id).await?;
    if mod_info.class_id.is_some_and(|c| c != CLASS_MODPACKS) {
        return Err(ErrorKind::InputError(format!(
            "Проект CurseForge #{} («{}») не является сборкой (Modpack).",
            mod_info.id, mod_info.name
        ))
        .into());
    }

    let pack_file = if let Some(fid) = file_id {
        get_mod_file(mod_id, fid, &api_key).await?
    } else {
        let mut files_resp =
            get_mod_files(mod_id, None, None, Some(0), Some(15)).await?;
        files_resp.data.sort_by(compare_cf_files_desc);
        files_resp.data.into_iter().next().ok_or_else(|| {
            ErrorKind::InputError(format!(
                "У сборки «{}» нет доступных файлов на CurseForge.",
                mod_info.name
            ))
        })?
    };

    let existing_managed = read_instance_link(&instance_dir)
        .await?
        .filter(|prev| prev.mod_id == mod_id && prev.file_id == pack_file.id)
        .map(|prev| prev.managed_files)
        .unwrap_or_default();

    let link = build_instance_link(&mod_info, &pack_file, existing_managed);
    write_instance_link(&instance_dir, &link).await?;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;
    Ok(link)
}

pub async fn unlink_instance(instance_id: &str) -> crate::Result<()> {
    let state = State::get().await?;
    let (_, instance_dir) = instance_dir_for_id(instance_id, &state).await?;
    delete_instance_link(&instance_dir).await?;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;
    Ok(())
}

pub async fn resolve_modpack_ref(
    reference: &str,
) -> crate::Result<CfResolvedModpackRef> {
    let parsed = parse_cf_modpack_reference(reference).ok_or_else(|| {
        ErrorKind::InputError(
            "Укажите корректную ссылку CurseForge, slug сборки или числовой Project ID."
                .to_string(),
        )
    })?;

    let api_key = require_api_key().await?;
    match parsed {
        ParsedCfRef::ModId { mod_id, file_id } => {
            let mod_info = get_mod(mod_id).await?;
            if mod_info.class_id.is_some_and(|c| c != CLASS_MODPACKS) {
                return Err(ErrorKind::InputError(format!(
                    "Проект CurseForge #{} («{}») не является сборкой (Modpack).",
                    mod_info.id, mod_info.name
                ))
                .into());
            }
            Ok(CfResolvedModpackRef {
                mod_info,
                suggested_file_id: file_id,
            })
        }
        ParsedCfRef::Slug { slug, file_id } => {
            let url = format!("{CURSEFORGE_API_BASE}/v1/mods/search");
            let query = [
                ("gameId", MINECRAFT_GAME_ID.to_string()),
                ("classId", CLASS_MODPACKS.to_string()),
                ("slug", slug.clone()),
            ];
            let resp: CfSearchResponse =
                cf_get_json(&url, &query, &api_key).await?;
            if let Some(found) = resp
                .data
                .into_iter()
                .find(|m| m.slug.eq_ignore_ascii_case(&slug))
            {
                return Ok(CfResolvedModpackRef {
                    mod_info: found,
                    suggested_file_id: file_id,
                });
            }

            let fallback = search(CfSearchParams {
                class_id: Some(CLASS_MODPACKS),
                query: Some(slug.replace('-', " ")),
                page_size: Some(25),
                ..Default::default()
            })
            .await?;

            let matched = fallback
                .data
                .into_iter()
                .find(|m| m.slug.eq_ignore_ascii_case(&slug))
                .ok_or_else(|| {
                    ErrorKind::InputError(format!(
                        "Сборка «{slug}» не найдена на CurseForge."
                    ))
                })?;

            Ok(CfResolvedModpackRef {
                mod_info: matched,
                suggested_file_id: file_id,
            })
        }
    }
}

pub async fn check_modpack_update(
    instance_id: &str,
) -> crate::Result<CfModpackUpdateInfo> {
    let state = State::get().await?;
    let (_, instance_dir) = instance_dir_for_id(instance_id, &state).await?;
    let link = read_instance_link(&instance_dir).await?.ok_or_else(|| {
        ErrorKind::InputError(
            "Этот инстанс не привязан к сборке CurseForge.".to_string(),
        )
    })?;

    let mut files_resp =
        get_mod_files(link.mod_id, None, None, Some(0), Some(50)).await?;
    files_resp.data.sort_by(compare_cf_files_desc);

    let current_date_owned = files_resp
        .data
        .iter()
        .find(|f| f.id == link.file_id)
        .map(|f| f.file_date.clone())
        .or_else(|| link.file_date.clone());
    let current_date = current_date_owned.as_deref();

    let newer_count = files_resp
        .data
        .iter()
        .filter(|f| is_newer_cf_file(f, current_date, link.file_id))
        .count();

    let latest_file = files_resp.data.first().cloned();
    let update_available = latest_file
        .as_ref()
        .is_some_and(|f| is_newer_cf_file(f, current_date, link.file_id));

    Ok(CfModpackUpdateInfo {
        link,
        update_available,
        latest_file,
        available_files: files_resp.data,
        newer_count,
    })
}

pub async fn update_linked_modpack_with_progress(
    instance_id: &str,
    target_file_id: u64,
    on_progress: Option<CfProgressCallback>,
) -> crate::Result<CfUpdateModpackResult> {
    let api_key = require_api_key().await?;
    let state = State::get().await?;
    let (instance_metadata, instance_dir) =
        instance_dir_for_id(instance_id, &state).await?;

    if instance_metadata.content_locked {
        return Err(ErrorKind::InputError(
            "Контент этого инстанса заблокирован от изменений.".to_string(),
        )
        .into());
    }
    if instance_metadata.instance.install_stage
        != InstanceInstallStage::Installed
    {
        return Err(ErrorKind::InputError(
            "Дождитесь завершения текущей установки перед обновлением сборки."
                .to_string(),
        )
        .into());
    }

    let link = read_instance_link(&instance_dir).await?.ok_or_else(|| {
        ErrorKind::InputError(
            "Этот инстанс не привязан к сборке CurseForge.".to_string(),
        )
    })?;

    let mod_info = get_mod(link.mod_id).await?;
    let job_id = format!("cf-pack-update-{}", uuid::Uuid::new_v4());
    let title = instance_metadata.instance.name.clone();
    let icon_url = mod_icon_url(&mod_info).or_else(|| link.logo_url.clone());

    emit_cf_progress(
        &on_progress,
        &job_id,
        &title,
        icon_url.as_deref(),
        Some(instance_id),
        "downloading_pack",
        0,
        0,
        0.04,
        None,
    );

    let (pack_file, zip_bytes, manifest) = match download_and_parse_modpack_zip(
        &mod_info,
        target_file_id,
        &api_key,
    )
    .await
    {
        Ok(res) => res,
        Err(err) => {
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                Some(instance_id),
                "failed",
                0,
                0,
                0.0,
                Some(err.to_string()),
            );
            return Err(err);
        }
    };

    let new_game_version = manifest.minecraft.version.clone();
    let (new_loader, raw_loader_version) =
        parse_cf_loader(&manifest.minecraft.mod_loaders);
    let resolved_loader_version = resolve_loader_version_for_instance(
        &new_game_version,
        new_loader,
        raw_loader_version.as_deref(),
        &state,
    )
    .await;

    let loader_changed = new_game_version
        != instance_metadata.applied_content_set.game_version
        || new_loader != instance_metadata.applied_content_set.loader
        || resolved_loader_version
            != instance_metadata.applied_content_set.loader_version;

    if loader_changed {
        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(instance_id),
            "updating_loader",
            0,
            0,
            0.10,
            None,
        );

        let loader_res: crate::Result<()> = async {
            crate::state::edit_instance(
                instance_id,
                crate::state::EditInstance {
                    content_set_patch: Some(
                        crate::state::AppliedContentSetPatch {
                            game_version: Some(new_game_version),
                            loader: Some(new_loader),
                            loader_version: Some(resolved_loader_version),
                            ..Default::default()
                        },
                    ),
                    ..Default::default()
                },
                &state,
            )
            .await?;

            let job = crate::install::install_existing_instance(
                instance_id.to_string(),
                false,
            )
            .await?;
            let job_uuid = uuid::Uuid::parse_str(&job.job_id)
                .context("Invalid install job UUID")?;
            crate::install::runner::wait_for_job(job_uuid, &state.pool).await?;
            Ok(())
        }
        .await;

        if let Err(err) = loader_res {
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                Some(instance_id),
                "failed",
                0,
                0,
                0.0,
                Some(err.to_string()),
            );
            return Err(err);
        }
    }

    set_instance_install_stage(
        instance_id,
        InstanceInstallStage::PackInstalling,
        &state.pool,
    )
    .await?;
    let _ = emit_instance(instance_id, InstancePayloadType::Edited).await;

    let required_files: Vec<CfPackManifestFile> = manifest
        .files
        .into_iter()
        .filter(|f| f.required)
        .collect();
    let mut final_total_mods = required_files.len();

    let update_body: crate::Result<(CfUpdateModpackResult, usize)> = async {
        let progress_ctx = CfProgressCtx {
            on_progress: &on_progress,
            job_id: &job_id,
            title: &title,
            icon_url: icon_url.as_deref(),
            instance_id,
        };
        let outcome = install_manifest_files_to_instance(
            required_files,
            &api_key,
            &state,
            Some(&instance_dir),
            &progress_ctx,
        )
        .await?;
        final_total_mods = outcome.total_download_candidates;

        let new_managed_set: HashSet<String> = outcome
            .managed_files
            .iter()
            .filter_map(|p| normalize_managed_path(p))
            .map(|p| p.to_ascii_lowercase())
            .collect();
        let stale_files =
            compute_stale_managed_files(&link.managed_files, &new_managed_set);
        let mut removed_files = 0usize;
        for stale_rel in stale_files {
            if let Some(clean) = sanitize_zip_relative_path(&stale_rel) {
                let target = instance_dir.join(&clean);
                if tokio::fs::try_exists(&target).await.unwrap_or(false)
                    && tokio::fs::remove_file(&target).await.is_ok()
                {
                    removed_files += 1;
                }
                let disabled_rel = format!(
                    "{}.disabled",
                    stale_rel.trim_end_matches(".disabled")
                );
                if !new_managed_set.contains(&disabled_rel.to_ascii_lowercase())
                    && let Some(clean_disabled) =
                        sanitize_zip_relative_path(&disabled_rel)
                {
                    let disabled_target = instance_dir.join(&clean_disabled);
                    if tokio::fs::try_exists(&disabled_target)
                        .await
                        .unwrap_or(false)
                        && tokio::fs::remove_file(&disabled_target)
                            .await
                            .is_ok()
                    {
                        removed_files += 1;
                    }
                }
            }
        }

        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(instance_id),
            "extracting_overrides",
            outcome.total_download_candidates,
            outcome.total_download_candidates,
            0.88,
            None,
        );

        let overrides_name = manifest
            .overrides
            .unwrap_or_else(|| "overrides".to_string());
        let zip_bytes_overrides = zip_bytes;
        let instance_dir_overrides = instance_dir.clone();
        tokio::task::spawn_blocking(move || {
            extract_pack_overrides_sync(
                &zip_bytes_overrides,
                &overrides_name,
                &instance_dir_overrides,
                true,
            )
        })
        .await??;

        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(instance_id),
            "finalizing",
            outcome.total_download_candidates,
            outcome.total_download_candidates,
            0.95,
            None,
        );

        let updated_link =
            build_instance_link(&mod_info, &pack_file, outcome.managed_files);
        write_instance_link(&instance_dir, &updated_link).await?;

        crate::state::sync_content_files(instance_id, &state).await?;

        Ok((
            CfUpdateModpackResult {
                instance_id: instance_id.to_string(),
                instance_name: instance_metadata.instance.name,
                installed_files: outcome.installed_files,
                skipped_files: outcome.skipped_files,
                removed_files,
                blocked_files: outcome.blocked_files,
                mirrored_from_modrinth: outcome.mirrored_from_modrinth,
                link: updated_link,
            },
            outcome.total_download_candidates,
        ))
    }
    .await;

    match update_body {
        Ok((result, done_total)) => {
            set_instance_install_stage(
                instance_id,
                InstanceInstallStage::Installed,
                &state.pool,
            )
            .await?;
            emit_instance(instance_id, InstancePayloadType::Edited).await?;
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                Some(instance_id),
                "succeeded",
                done_total,
                done_total,
                1.0,
                None,
            );
            Ok(result)
        }
        Err(err) => {
            let _ = set_instance_install_stage(
                instance_id,
                InstanceInstallStage::Installed,
                &state.pool,
            )
            .await;
            let _ = emit_instance(instance_id, InstancePayloadType::Edited).await;
            emit_cf_progress(
                &on_progress,
                &job_id,
                &title,
                icon_url.as_deref(),
                Some(instance_id),
                "failed",
                0,
                final_total_mods,
                0.0,
                Some(err.to_string()),
            );
            Err(err)
        }
    }
}

async fn resolve_loader_version_for_instance(
    game_version: &str,
    loader: ModLoader,
    raw_loader_version: Option<&str>,
    state: &State,
) -> Option<String> {
    if loader == ModLoader::Vanilla {
        return None;
    }

    let preferred = raw_loader_version.or(Some("stable"));
    let primary_match = crate::launcher::get_loader_version_from_profile(
        game_version,
        loader,
        preferred,
        &state.directories,
    )
    .await
    .ok()
    .flatten();

    if let Some(ver) = primary_match {
        return Some(ver.id);
    }

    if let Some(raw) = raw_loader_version {
        let combined = format!("{game_version}-{raw}");
        return crate::launcher::get_loader_version_from_profile(
            game_version,
            loader,
            Some(&combined),
            &state.directories,
        )
        .await
        .ok()
        .flatten()
        .map(|ver| ver.id);
    }

    None
}

async fn cache_mod_logo(mod_info: &CfMod, state: &State) -> Option<String> {
    let icon_url = mod_info
        .logo
        .as_ref()
        .and_then(|l| l.url.as_deref().or(l.thumbnail_url.as_deref()))?;
    let bytes = download_bytes(icon_url).await.ok()?;
    crate::api::instance::cache_icon(bytes, state)
        .await
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

async fn provision_curseforge_instance(
    instance_name: String,
    game_version: &str,
    loader: ModLoader,
    raw_loader_version: Option<&str>,
    mod_info: &CfMod,
    state: &State,
) -> crate::Result<String> {
    let resolved_loader_version = resolve_loader_version_for_instance(
        game_version,
        loader,
        raw_loader_version,
        state,
    )
    .await;
    let cached_icon_path = cache_mod_logo(mod_info, state).await;

    let job = crate::install::create_instance(
        instance_name,
        game_version.to_string(),
        loader,
        resolved_loader_version,
        cached_icon_path,
        None,
        InstanceLink::Unmanaged,
    )
    .await?;

    let instance_id = job.instance_id.clone().ok_or_else(|| {
        ErrorKind::LauncherError(
            "Failed to obtain instance id for new CurseForge instance"
                .to_string(),
        )
    })?;

    let job_uuid = uuid::Uuid::parse_str(&job.job_id)
        .context("Invalid install job UUID")?;
    crate::install::runner::wait_for_job(job_uuid, &state.pool).await?;

    Ok(instance_id)
}

fn cf_loader_id_to_mod_loader(loader_id: u32) -> Option<ModLoader> {
    match loader_id {
        1 => Some(ModLoader::Forge),
        4 => Some(ModLoader::Fabric),
        5 => Some(ModLoader::Quilt),
        6 => Some(ModLoader::NeoForge),
        _ => None,
    }
}

fn is_mc_version_tag(tag: &str) -> bool {
    let trimmed = tag.trim();
    !trimmed.is_empty()
        && trimmed.starts_with("1.")
        && trimmed.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn infer_version_and_loader(
    file: &CfFile,
    class_id: Option<u32>,
    preferred_version: Option<&str>,
    preferred_loader: Option<u32>,
) -> (String, ModLoader) {
    let resolved_version = preferred_version
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            file.game_versions
                .iter()
                .find(|v| is_mc_version_tag(v))
                .map(|v| v.trim().to_string())
        })
        .unwrap_or_else(|| "1.21.4".to_string());

    if let Some(loader) = preferred_loader.and_then(cf_loader_id_to_mod_loader)
    {
        return (resolved_version, loader);
    }

    if class_id == Some(CLASS_RESOURCEPACKS) {
        return (resolved_version, ModLoader::Vanilla);
    }

    let detected_loader = file.game_versions.iter().find_map(|tag| {
        match tag.trim().to_ascii_lowercase().as_str() {
            "neoforge" => Some(ModLoader::NeoForge),
            "fabric" => Some(ModLoader::Fabric),
            "quilt" => Some(ModLoader::Quilt),
            "forge" => Some(ModLoader::Forge),
            _ => None,
        }
    });

    let fallback_loader = if class_id == Some(CLASS_SHADERS) {
        ModLoader::Vanilla
    } else {
        ModLoader::Fabric
    };

    (resolved_version, detected_loader.unwrap_or(fallback_loader))
}

/// Creates a new managed Minecraft instance matching a CurseForge file's
/// version/loader and immediately installs that file into the created instance.
pub async fn install_mod_to_new_instance(
    mod_id: u64,
    file_id: u64,
    instance_name: Option<String>,
    game_version: Option<String>,
    mod_loader: Option<u32>,
) -> crate::Result<CfInstallModpackResult> {
    install_mod_to_new_instance_with_progress(
        mod_id,
        file_id,
        instance_name,
        game_version,
        mod_loader,
        None,
    )
    .await
}

pub async fn install_mod_to_new_instance_with_progress(
    mod_id: u64,
    file_id: u64,
    instance_name: Option<String>,
    game_version: Option<String>,
    mod_loader: Option<u32>,
    on_progress: Option<CfProgressCallback>,
) -> crate::Result<CfInstallModpackResult> {
    let api_key = require_api_key().await?;
    let mod_info = get_mod(mod_id).await?;
    let job_id = format!("cf-inst-{}", uuid::Uuid::new_v4());
    let icon_url = mod_icon_url(&mod_info);
    let resolved_instance_name = instance_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| mod_info.name.clone());

    emit_cf_progress(
        &on_progress,
        &job_id,
        &resolved_instance_name,
        icon_url.as_deref(),
        None,
        "creating_instance",
        0,
        0,
        0.15,
        None,
    );

    let file = match get_mod_file(mod_id, file_id, &api_key).await {
        Ok(f) => f,
        Err(err) => {
            emit_cf_progress(
                &on_progress,
                &job_id,
                &resolved_instance_name,
                icon_url.as_deref(),
                None,
                "failed",
                0,
                0,
                0.0,
                Some(err.to_string()),
            );
            return Err(err);
        }
    };

    let (resolved_game_version, loader) = infer_version_and_loader(
        &file,
        mod_info.class_id,
        game_version.as_deref(),
        mod_loader,
    );

    let state = State::get().await?;
    let instance_id = match provision_curseforge_instance(
        resolved_instance_name.clone(),
        &resolved_game_version,
        loader,
        None,
        &mod_info,
        &state,
    )
    .await
    {
        Ok(id) => id,
        Err(err) => {
            emit_cf_progress(
                &on_progress,
                &job_id,
                &resolved_instance_name,
                icon_url.as_deref(),
                None,
                "failed",
                0,
                0,
                0.0,
                Some(err.to_string()),
            );
            return Err(err);
        }
    };

    set_instance_install_stage(
        &instance_id,
        InstanceInstallStage::PackInstalling,
        &state.pool,
    )
    .await?;
    let _ = emit_instance(&instance_id, InstancePayloadType::Edited).await;

    emit_cf_progress(
        &on_progress,
        &job_id,
        &resolved_instance_name,
        icon_url.as_deref(),
        Some(&instance_id),
        "downloading_mods",
        0,
        1,
        0.40,
        None,
    );

    let install_res =
        match install_mod_file_resolved(&instance_id, mod_info, file, &state)
            .await
        {
            Ok(res) => res,
            Err(err) => {
                let _ = set_instance_install_stage(
                    &instance_id,
                    InstanceInstallStage::NotInstalled,
                    &state.pool,
                )
                .await;
                let _ =
                    emit_instance(&instance_id, InstancePayloadType::Edited)
                        .await;
                emit_cf_progress(
                    &on_progress,
                    &job_id,
                    &resolved_instance_name,
                    icon_url.as_deref(),
                    Some(&instance_id),
                    "failed",
                    0,
                    1,
                    0.0,
                    Some(err.to_string()),
                );
                return Err(err);
            }
        };

    emit_cf_progress(
        &on_progress,
        &job_id,
        &resolved_instance_name,
        icon_url.as_deref(),
        Some(&instance_id),
        "finalizing",
        1,
        1,
        0.90,
        None,
    );

    set_instance_install_stage(
        &instance_id,
        InstanceInstallStage::Installed,
        &state.pool,
    )
    .await?;
    emit_instance(&instance_id, InstancePayloadType::Edited).await?;

    let blocked_files = install_res.blocked_files;
    let installed_files = usize::from(install_res.installed_path.is_some())
        + install_res.installed_dependencies.len();

    emit_cf_progress(
        &on_progress,
        &job_id,
        &resolved_instance_name,
        icon_url.as_deref(),
        Some(&instance_id),
        "succeeded",
        installed_files.max(1),
        installed_files.max(1),
        1.0,
        None,
    );

    Ok(CfInstallModpackResult {
        instance_id,
        instance_name: resolved_instance_name,
        installed_files,
        blocked_files,
        installed_dependencies: install_res.installed_dependencies,
        mirrored_from_modrinth: install_res.mirrored_from_modrinth,
    })
}

fn is_partial_download_name(name_lower: &str) -> bool {
    name_lower.ends_with(".crdownload")
        || name_lower.ends_with(".part")
        || name_lower.ends_with(".tmp")
        || name_lower.ends_with(".opdownload")
        || name_lower.ends_with(".download")
}

fn strip_browser_copy_suffix(stem: &str) -> &str {
    let Some(open_idx) = stem.rfind(" (") else {
        return stem;
    };
    if let Some(inner) = stem[open_idx + 2..].strip_suffix(')')
        && !inner.is_empty()
        && inner.chars().all(|c| c.is_ascii_digit())
    {
        return &stem[..open_idx];
    }
    stem
}

fn matches_expected_download_name(
    candidate_lower: &str,
    expected_lower: &str,
) -> bool {
    if candidate_lower == expected_lower {
        return true;
    }

    let (Some((exp_stem, exp_ext)), Some((cand_stem, cand_ext))) =
        (expected_lower.rsplit_once('.'), candidate_lower.rsplit_once('.'))
    else {
        return false;
    };

    if exp_ext != cand_ext {
        return false;
    }

    let cand_base = strip_browser_copy_suffix(cand_stem);
    if cand_base == exp_stem {
        return true;
    }

    let normalize = |s: &str| {
        s.replace(['+', ' '], "_")
            .trim_matches('_')
            .to_string()
    };
    normalize(cand_base) == normalize(exp_stem)
}

/// Scans the user's system Downloads folder for manually downloaded blocked
/// CurseForge files, verifies them by SHA1 (when known) or filename, moves
/// matching files into the target instance, and deletes them from Downloads.
pub async fn claim_blocked_from_downloads(
    instance_id: &str,
    pending: Vec<CfBlockedFile>,
) -> crate::Result<CfClaimDownloadsResult> {
    if pending.is_empty() {
        return Ok(CfClaimDownloadsResult {
            claimed_file_ids: Vec::new(),
            claimed_file_names: Vec::new(),
            remaining_count: 0,
        });
    }

    let Some(downloads_dir) = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
    else {
        return Ok(CfClaimDownloadsResult {
            claimed_file_ids: Vec::new(),
            claimed_file_names: Vec::new(),
            remaining_count: pending.len(),
        });
    };

    let Ok(mut dir_entries) = tokio::fs::read_dir(&downloads_dir).await else {
        return Ok(CfClaimDownloadsResult {
            claimed_file_ids: Vec::new(),
            claimed_file_names: Vec::new(),
            remaining_count: pending.len(),
        });
    };

    let now = SystemTime::now();
    let max_age = Duration::from_secs(2 * 60 * 60);
    let mut all_names_lower: HashSet<String> = HashSet::new();
    let mut all_candidates: Vec<(PathBuf, String, bool)> = Vec::new();

    while let Ok(Some(entry)) = dir_entries.next_entry().await {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();
        let lower = file_name.to_ascii_lowercase();
        all_names_lower.insert(lower.clone());

        if is_partial_download_name(&lower) {
            continue;
        }
        if !lower.ends_with(".jar") && !lower.ends_with(".zip") {
            continue;
        }

        let Ok(meta) = entry.metadata().await else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_DOWNLOAD_CLAIM_BYTES {
            continue;
        }
        let is_recent = meta
            .modified()
            .ok()
            .is_none_or(|m| now.duration_since(m).map_or(true, |age| age <= max_age));
        all_candidates.push((path, lower, is_recent));
    }

    let ready_candidates: Vec<(PathBuf, String, bool)> = all_candidates
        .into_iter()
        .filter(|(_, lower, _)| {
            !all_names_lower.contains(&format!("{lower}.crdownload"))
                && !all_names_lower.contains(&format!("{lower}.part"))
                && !all_names_lower.contains(&format!("{lower}.opdownload"))
        })
        .collect();

    if ready_candidates.is_empty() {
        return Ok(CfClaimDownloadsResult {
            claimed_file_ids: Vec::new(),
            claimed_file_names: Vec::new(),
            remaining_count: pending.len(),
        });
    }

    let state = State::get().await?;
    let mut used_paths: HashSet<PathBuf> = HashSet::new();
    let mut sha1_cache: HashMap<PathBuf, String> = HashMap::new();
    let mut claimed_file_ids = Vec::new();
    let mut claimed_file_names = Vec::new();

    for item in &pending {
        let expected_lower = item.file_name.to_ascii_lowercase();
        let mut matched_path: Option<(PathBuf, Bytes)> = None;

        // Pass 1: check filename match candidates first.
        for (cand_path, cand_lower, _) in &ready_candidates {
            if used_paths.contains(cand_path) {
                continue;
            }
            if !matches_expected_download_name(cand_lower, &expected_lower) {
                continue;
            }
            let Ok(bytes) = tokio::fs::read(cand_path).await else {
                continue;
            };
            if bytes.is_empty() {
                continue;
            }
            let buf = Bytes::from(bytes);
            if let Some(expected_sha1) = item.sha1.as_deref() {
                let actual = sha1_hex_async(buf.clone()).await;
                if !actual.eq_ignore_ascii_case(expected_sha1) {
                    continue;
                }
            }
            matched_path = Some((cand_path.clone(), buf));
            break;
        }

        // Pass 2: if exact SHA1 is known, scan recent archives in Downloads by SHA1.
        if matched_path.is_none()
            && let Some(expected_sha1) = item.sha1.as_deref()
        {
            for (cand_path, _, is_recent) in &ready_candidates {
                if !*is_recent || used_paths.contains(cand_path) {
                    continue;
                }
                if let Some(digest) = sha1_cache.get(cand_path) {
                    if digest.eq_ignore_ascii_case(expected_sha1)
                        && let Ok(bytes) = tokio::fs::read(cand_path).await
                        && !bytes.is_empty()
                    {
                        matched_path = Some((cand_path.clone(), Bytes::from(bytes)));
                        break;
                    }
                } else if let Ok(bytes) = tokio::fs::read(cand_path).await
                    && !bytes.is_empty()
                {
                    let buf = Bytes::from(bytes);
                    let digest = sha1_hex_async(buf.clone()).await;
                    let is_match = digest.eq_ignore_ascii_case(expected_sha1);
                    sha1_cache.insert(cand_path.clone(), digest);
                    if is_match {
                        matched_path = Some((cand_path.clone(), buf));
                        break;
                    }
                }
            }
        }

        if let Some((path, bytes)) = matched_path
            && add_bytes_to_instance(
                instance_id,
                &item.file_name,
                bytes,
                item.class_id,
                &state,
            )
            .await
            .is_ok()
        {
            used_paths.insert(path.clone());
            let _ = tokio::fs::remove_file(&path).await;
            claimed_file_ids.push(item.file_id);
            claimed_file_names.push(item.file_name.clone());
        }
    }

    if !claimed_file_ids.is_empty() {
        crate::state::sync_content_files(instance_id, &state).await?;
        emit_instance(instance_id, InstancePayloadType::Edited).await?;
    }

    let remaining_count = pending.len().saturating_sub(claimed_file_ids.len());
    Ok(CfClaimDownloadsResult {
        claimed_file_ids,
        claimed_file_names,
        remaining_count,
    })
}

/// Creates a `Mylaris Launcher.lnk` shortcut on the current user's Windows Desktop.
pub async fn create_desktop_shortcut() -> crate::Result<String> {
    #[cfg(not(windows))]
    {
        Err(ErrorKind::InputError(
            "Создание ярлыка на рабочем столе поддерживается только на Windows.".to_string(),
        )
        .into())
    }

    #[cfg(windows)]
    {
        let exe_path = std::env::current_exe().context(
            "Не удалось определить путь к исполняемому файлу Mylaris Launcher",
        )?;
        let work_dir = exe_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| exe_path.clone());

        let dev_icon = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/app/icons/icon.ico"
        ));
        let sibling_icon = work_dir.join("icons").join("icon.ico");
        let source_icon = if dev_icon.is_file() {
            dev_icon
        } else if sibling_icon.is_file() {
            sibling_icon
        } else {
            exe_path.clone()
        };

        let icon_path = if source_icon.extension().is_some_and(|e| e == "ico")
            && let Some(data_dir) = dirs::data_dir()
        {
            let cached_ico =
                data_dir.join("MylarisLauncher").join("mylaris-icon-v4.ico");
            if let Some(parent) = cached_ico.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::copy(&source_icon, &cached_ico).is_ok() {
                cached_ico
            } else {
                source_icon
            }
        } else {
            source_icon
        };

        let ps_script = r#"
$desktop = [Environment]::GetFolderPath('Desktop')
$lnkPath = Join-Path $desktop 'Mylaris Launcher.lnk'
$shell = New-Object -ComObject WScript.Shell
$sc = $shell.CreateShortcut($lnkPath)
$sc.TargetPath = $env:MYLARIS_TARGET_EXE
$sc.WorkingDirectory = $env:MYLARIS_WORK_DIR
$sc.IconLocation = "$($env:MYLARIS_ICON_PATH),0"
$sc.Description = 'Mylaris Launcher'
$sc.Save()
Write-Output $lnkPath
"#;

        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            ps_script,
        ])
        .env("MYLARIS_TARGET_EXE", &exe_path)
        .env("MYLARIS_WORK_DIR", &work_dir)
        .env("MYLARIS_ICON_PATH", &icon_path)
        .creation_flags(0x0800_0000);

        let output = cmd
            .output()
            .await
            .context("Не удалось запустить PowerShell для создания ярлыка")?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(ErrorKind::InputError(format!(
                "Не удалось создать ярлык на рабочем столе: {err}"
            ))
            .into());
        }

        let shortcut_path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(shortcut_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_file(
        file_name: &str,
        game_versions: Vec<&str>,
        hashes: Vec<CfFileHash>,
    ) -> CfFile {
        CfFile {
            id: 1,
            mod_id: 2,
            display_name: file_name.to_string(),
            file_name: file_name.to_string(),
            release_type: 1,
            file_date: "2026-01-01T00:00:00Z".to_string(),
            file_length: 1024,
            file_fingerprint: 0,
            download_count: 100,
            download_url: None,
            game_versions: game_versions.into_iter().map(str::to_string).collect(),
            hashes,
            dependencies: Vec::new(),
        }
    }

    #[test]
    fn clean_api_key_extracts_bcrypt_token_from_quotes_and_headers() {
        let token = "$2a$10$AbCdEfGhIjKlMnOpQrStUvWxYz0123456789./abcdefghijklm";
        assert_eq!(clean_api_key(&format!("  \"{token}\"  ")), token);
        assert_eq!(clean_api_key(&format!("x-api-key: `{token}`,")), token);
        assert_eq!(clean_api_key("x-api-key: 'custom-dev-key'"), "custom-dev-key");
    }

    #[test]
    fn download_matching_handles_browser_copies_and_plus_normalization() {
        assert!(matches_expected_download_name("sodium-1.0.jar", "sodium-1.0.jar"));
        assert!(matches_expected_download_name(
            "sodium-1.0 (1).jar",
            "sodium-1.0.jar"
        ));
        assert!(matches_expected_download_name(
            "mod_fabric_1.21 (2).jar",
            "mod+fabric+1.21.jar"
        ));
        assert!(!matches_expected_download_name(
            "sodium-1.0.zip",
            "sodium-1.0.jar"
        ));
        assert!(is_partial_download_name("mod.jar.crdownload"));
        assert!(is_partial_download_name("mod.jar.part"));
        assert!(!is_partial_download_name("mod.jar"));
    }

    #[test]
    fn cf_file_sha1_validates_algo_and_hex_length() {
        let valid_sha1 = "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3";
        let f = sample_file(
            "mod.jar",
            vec![],
            vec![
                CfFileHash {
                    value: "not_sha1_md5".to_string(),
                    algo: 2,
                },
                CfFileHash {
                    value: valid_sha1.to_ascii_uppercase(),
                    algo: 1,
                },
            ],
        );
        assert_eq!(cf_file_sha1(&f).as_deref(), Some(valid_sha1));

        let invalid = sample_file(
            "mod.jar",
            vec![],
            vec![CfFileHash {
                value: "short".to_string(),
                algo: 1,
            }],
        );
        assert_eq!(cf_file_sha1(&invalid), None);
    }

    #[test]
    fn infer_version_and_loader_respects_filters_and_tags() {
        let f = sample_file("jei.jar", vec!["1.20.1", "NeoForge"], vec![]);
        assert_eq!(
            infer_version_and_loader(&f, Some(CLASS_MODS), None, None),
            ("1.20.1".to_string(), ModLoader::NeoForge)
        );
        assert_eq!(
            infer_version_and_loader(&f, Some(CLASS_MODS), Some("1.21.4"), Some(4)),
            ("1.21.4".to_string(), ModLoader::Fabric)
        );
        assert_eq!(
            infer_version_and_loader(&f, Some(CLASS_RESOURCEPACKS), None, None),
            ("1.20.1".to_string(), ModLoader::Vanilla)
        );
    }

    #[test]
    fn build_search_query_params_handles_single_multi_and_clamping() {
        let legacy = CfSearchParams {
            class_id: Some(CLASS_MODS),
            query: Some("  jei  ".to_string()),
            game_version: Some("1.20.1".to_string()),
            mod_loader_type: Some(4),
            category_id: Some(406),
            sort_field: Some(6),
            ..Default::default()
        };
        let legacy_q = build_search_query_params(&legacy);
        assert!(legacy_q.contains(&("gameId", "432".to_string())));
        assert!(legacy_q.contains(&("sortOrder", "desc".to_string())));
        assert!(legacy_q.contains(&("searchFilter", "jei".to_string())));
        assert!(legacy_q.contains(&("gameVersion", "1.20.1".to_string())));
        assert!(legacy_q.contains(&("modLoaderType", "4".to_string())));
        assert!(legacy_q.contains(&("categoryId", "406".to_string())));
        assert!(legacy_q.contains(&("sortField", "6".to_string())));

        let multi = CfSearchParams {
            class_id: Some(CLASS_MODS),
            game_versions: Some(vec![
                "1.21.4".to_string(),
                "1.21.4".to_string(),
                "1.21.1".to_string(),
                "1.20.1".to_string(),
                "1.19.2".to_string(),
                "1.16.5".to_string(),
            ]),
            mod_loader_types: Some(vec![0, 1, 4, 1]),
            category_ids: Some((1..=15).collect()),
            sort_field: Some(4),
            sort_order: Some("asc".to_string()),
            ..Default::default()
        };
        let multi_q = build_search_query_params(&multi);
        assert!(multi_q.contains(&("sortOrder", "asc".to_string())));
        assert!(multi_q.contains(&(
            "gameVersions",
            r#"["1.21.4","1.21.1","1.20.1","1.19.2"]"#.to_string()
        )));
        assert!(multi_q.contains(&("modLoaderTypes", "[1,4]".to_string())));
        assert!(multi_q.contains(&("categoryIds", "[1,2,3,4,5,6,7,8,9,10]".to_string())));
    }

    #[test]
    fn install_progress_event_serializes_camel_case_and_clamps_bounds() {
        let captured = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured_clone = std::sync::Arc::clone(&captured);
        let cb: Option<CfProgressCallback> = Some(Arc::new(move |ev| {
            captured_clone.lock().unwrap().push(ev);
        }));

        emit_cf_progress(
            &cb,
            "cf-pack-123",
            "Test Pack",
            Some("https://example.invalid/logo.png"),
            Some("inst-1"),
            "downloading_mods",
            3,
            10,
            1.4,
            None,
        );

        let events = captured.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].progress, 1.0);
        let json = serde_json::to_value(&events[0]).unwrap();
        assert_eq!(json["jobId"], "cf-pack-123");
        assert_eq!(json["iconUrl"], "https://example.invalid/logo.png");
        assert_eq!(json["instanceId"], "inst-1");
        assert_eq!(json["stage"], "downloading_mods");
        assert_eq!(json["current"], 3);
        assert_eq!(json["total"], 10);
        assert_eq!(mod_download_progress(0, 0), 0.85);
        assert!((mod_download_progress(5, 10) - 0.535).abs() < 1e-6);
    }

    #[test]
    fn parse_cf_modpack_reference_handles_ids_urls_and_slugs() {
        assert_eq!(
            parse_cf_modpack_reference("  925200 "),
            Some(ParsedCfRef::ModId {
                mod_id: 925200,
                file_id: None
            })
        );
        assert_eq!(
            parse_cf_modpack_reference(
                "https://www.curseforge.com/minecraft/modpacks/all-the-mods-10/"
            ),
            Some(ParsedCfRef::Slug {
                slug: "all-the-mods-10".to_string(),
                file_id: None
            })
        );
        assert_eq!(
            parse_cf_modpack_reference(
                "https://www.curseforge.com/minecraft/modpacks/all-the-mods-10/files/6123456?foo=bar"
            ),
            Some(ParsedCfRef::Slug {
                slug: "all-the-mods-10".to_string(),
                file_id: Some(6123456)
            })
        );
        assert_eq!(
            parse_cf_modpack_reference(
                "https://www.curseforge.com/minecraft/modpacks/prominence-2-rpg/download/5987654"
            ),
            Some(ParsedCfRef::Slug {
                slug: "prominence-2-rpg".to_string(),
                file_id: Some(5987654)
            })
        );
        assert_eq!(
            parse_cf_modpack_reference("https://www.curseforge.com/projects/925200/files/111"),
            Some(ParsedCfRef::ModId {
                mod_id: 925200,
                file_id: Some(111)
            })
        );
        assert_eq!(
            parse_cf_modpack_reference("better-mc-fabric-bmc2"),
            Some(ParsedCfRef::Slug {
                slug: "better-mc-fabric-bmc2".to_string(),
                file_id: None
            })
        );
        assert_eq!(parse_cf_modpack_reference("   "), None);
        assert_eq!(parse_cf_modpack_reference("https://example.com/not-cf"), None);
    }

    #[test]
    fn compute_stale_managed_files_respects_case_disabled_and_traversal() {
        let old = vec![
            "mods/KeepMe.jar".to_string(),
            "mods/DisabledKept.jar".to_string(),
            "mods/RemovedMod.jar".to_string(),
            "../escape.jar".to_string(),
        ];
        let mut new_set = HashSet::new();
        new_set.insert("mods/keepme.jar".to_string());
        new_set.insert("mods/disabledkept.jar.disabled".to_string());
        new_set.insert("mods/added.jar".to_string());

        let stale = compute_stale_managed_files(&old, &new_set);
        assert_eq!(stale, vec!["mods/RemovedMod.jar".to_string()]);
    }

    #[test]
    fn cf_instance_link_round_trips_json() {
        let link = CfInstanceLink {
            mod_id: 925200,
            file_id: 6123456,
            mod_name: "All the Mods 10".to_string(),
            mod_slug: "all-the-mods-10".to_string(),
            website_url: Some("https://www.curseforge.com/minecraft/modpacks/all-the-mods-10".to_string()),
            logo_url: Some("https://media.forgecdn.net/logo.png".to_string()),
            file_display_name: "ATM10-2.0.zip".to_string(),
            file_name: "ATM10-2.0.zip".to_string(),
            file_date: Some("2026-01-01T00:00:00Z".to_string()),
            linked_at: "2026-12-06T09:00:00Z".to_string(),
            managed_files: vec!["mods/jei.jar".to_string()],
        };
        let serialized = serde_json::to_string(&link).unwrap();
        let deserialized: CfInstanceLink = serde_json::from_str(&serialized).unwrap();
        assert_eq!(link, deserialized);
    }

    #[test]
    fn compute_cf_fingerprint_ignores_whitespace_and_is_deterministic() {
        let a = compute_cf_fingerprint(b"hello world\n\t\r ");
        let b = compute_cf_fingerprint(b"helloworld");
        assert_eq!(a, b);
        assert_ne!(a, compute_cf_fingerprint(b"hello!"));
    }

    #[test]
    fn select_compatible_latest_cf_file_prefers_release_and_matches_loader() {
        let make_file = |id: u64, date: &str, rt: u32, gvs: &[&str]| CfFile {
            id,
            mod_id: 1,
            display_name: format!("file-{id}"),
            file_name: format!("mod-{id}.jar"),
            release_type: rt,
            file_date: date.to_string(),
            file_length: 100,
            file_fingerprint: 0,
            download_count: 0,
            download_url: None,
            game_versions: gvs.iter().map(|s| (*s).to_string()).collect(),
            hashes: Vec::new(),
            dependencies: Vec::new(),
        };
        let current = make_file(10, "2026-01-01T00:00:00Z", 1, &["1.21.4", "Fabric"]);
        let latest = vec![
            make_file(11, "2026-02-01T00:00:00Z", 2, &["1.21.4", "Fabric"]),
            make_file(12, "2026-01-15T00:00:00Z", 1, &["1.21.4", "Fabric"]),
            make_file(13, "2026-03-01T00:00:00Z", 1, &["1.21.4", "Forge"]),
        ];
        let picked = select_compatible_latest_cf_file(&current, &latest, "1.21.4", Some("Fabric"))
            .unwrap();
        assert_eq!(picked.id, 12);
    }

    #[test]
    fn rejects_cross_version_jar_even_when_multi_tagged() {
        let make_named = |id: u64, name: &str, date: &str, gvs: &[&str]| CfFile {
            id,
            mod_id: 1,
            display_name: name.to_string(),
            file_name: name.to_string(),
            release_type: 1,
            file_date: date.to_string(),
            file_length: 100,
            file_fingerprint: 0,
            download_count: 0,
            download_url: None,
            game_versions: gvs.iter().map(|s| (*s).to_string()).collect(),
            hashes: Vec::new(),
            dependencies: Vec::new(),
        };

        let current_263 = make_named(
            1,
            "visuality-0.7.15+26.3.jar",
            "2026-01-01T00:00:00Z",
            &["26.3", "Fabric"],
        );
        let bad_264_multitag = vec![make_named(
            2,
            "visuality-0.8.0-26.4.jar",
            "2026-02-01T00:00:00Z",
            &["26.3", "26.4", "Fabric"],
        )];
        assert!(
            select_compatible_latest_cf_file(
                &current_263,
                &bad_264_multitag,
                "26.3",
                Some("Fabric")
            )
            .is_none()
        );

        let good_263 = vec![make_named(
            3,
            "visuality-0.7.16+26.3.jar",
            "2026-02-01T00:00:00Z",
            &["26.3", "Fabric"],
        )];
        assert_eq!(
            select_compatible_latest_cf_file(
                &current_263,
                &good_263,
                "26.3",
                Some("Fabric")
            )
            .unwrap()
            .id,
            3
        );

        let current_1214 = make_named(
            10,
            "mod-1.0.0-1.21.4.jar",
            "2026-01-01T00:00:00Z",
            &["1.21.4", "Fabric"],
        );
        let bad_1215 = vec![make_named(
            11,
            "mod-1.1.0-1.21.5.jar",
            "2026-02-01T00:00:00Z",
            &["1.21.4", "1.21.5", "Fabric"],
        )];
        assert!(
            select_compatible_latest_cf_file(
                &current_1214,
                &bad_1215,
                "1.21.4",
                Some("Fabric")
            )
            .is_none()
        );
    }
}
