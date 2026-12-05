//! CurseForge API client and installer for Mylaris Launcher.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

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
const MAX_MODPACK_FILE_CONCURRENCY: usize = 4;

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
    let path = config_file_path().await?;
    if !tokio::fs::try_exists(&path).await? {
        return Ok(MylarisConfig::default());
    }
    let bytes = tokio::fs::read(&path).await?;
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn save_config(config: &MylarisConfig) -> crate::Result<()> {
    let path = config_file_path().await?;
    if let Some(parent) = path.parent() {
        io::create_dir_all(parent).await?;
    }
    let json = serde_json::to_vec_pretty(config)?;
    tokio::fs::write(&path, json).await?;
    Ok(())
}

fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}...{suffix}")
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

enum ApiKeyValidation {
    Valid,
    Rejected(String),
    Transient(String),
}

async fn check_api_key_online(api_key: &str) -> ApiKeyValidation {
    if api_key.starts_with("$2a$10$") && api_key.len() < 55 {
        return ApiKeyValidation::Rejected(format!(
            "Ключ скопирован не полностью ({} из 60 символов). Нажмите кнопку копирования (два квадрата справа от поля) в консоли CurseForge, а не выделяйте текст мышью.",
            api_key.len()
        ));
    }

    // Validate against `/v1/mods/search` (handled directly by Kestrel) rather than
    // `/v1/games/432` so edge-cached responses never mask key validity.
    let url = format!(
        "{CURSEFORGE_API_BASE}/v1/mods/search?gameId={MINECRAFT_GAME_ID}&pageSize=1"
    );
    let response = match REQWEST_CLIENT
        .get(url)
        .header("x-api-key", api_key)
        .header("Accept", "application/json")
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(err) => {
            return ApiKeyValidation::Transient(format!(
                "Ошибка сети при проверке ключа CurseForge: {err}"
            ));
        }
    };

    let status = response.status();
    if status.is_success() {
        return ApiKeyValidation::Valid;
    }

    let body = response.text().await.unwrap_or_default();
    if matches!(
        status,
        reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
    ) {
        return ApiKeyValidation::Rejected(format!(
            "Ключ CurseForge недействителен или отозван ({status}: {body}). Проверьте или скопируйте ключ заново в console.curseforge.com."
        ));
    }

    ApiKeyValidation::Transient(format!(
        "CurseForge API вернул {status}: {body}"
    ))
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
    validate_stored: bool,
) -> crate::Result<(Option<String>, &'static str)> {
    let config = load_config().await?;
    if let Some(key) = config
        .curseforge_api_key
        .as_deref()
        .map(clean_api_key)
        .filter(|k| !k.is_empty())
    {
        if validate_stored {
            if let ApiKeyValidation::Rejected(_) = check_api_key_online(&key).await {
                clear_stored_api_key().await?;
            } else {
                return Ok((Some(key), "settings"));
            }
        } else {
            return Ok((Some(key), "settings"));
        }
    }

    if let Ok(key) = std::env::var("CURSEFORGE_API_KEY") {
        let cleaned = clean_api_key(&key);
        if !cleaned.is_empty() {
            return Ok((Some(cleaned), "env"));
        }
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
            "API-ключ CurseForge не настроен. Откройте console.curseforge.com, скопируйте ключ и подключите его на странице CurseForge.".to_string(),
        )
        .into()
    })
}

pub async fn get_api_key_status() -> crate::Result<CfKeyStatus> {
    let (key, source) = resolve_api_key(true).await?;
    Ok(CfKeyStatus {
        configured: key.is_some(),
        source: source.to_string(),
        masked_key: key.as_deref().map(mask_key),
    })
}

pub async fn set_api_key(api_key: Option<String>) -> crate::Result<CfKeyStatus> {
    let cleaned = api_key
        .as_deref()
        .map(clean_api_key)
        .filter(|k| !k.is_empty());

    let Some(key) = cleaned else {
        clear_stored_api_key().await?;
        return get_api_key_status().await;
    };

    match check_api_key_online(&key).await {
        ApiKeyValidation::Valid => {}
        ApiKeyValidation::Rejected(msg) | ApiKeyValidation::Transient(msg) => {
            return Err(ErrorKind::InputError(msg).into());
        }
    }

    let mut config = load_config().await?;
    config.curseforge_api_key = Some(key.clone());
    save_config(&config).await?;

    Ok(CfKeyStatus {
        configured: true,
        source: "settings".to_string(),
        masked_key: Some(mask_key(&key)),
    })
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
            let _ = clear_stored_api_key().await;
            return Err(ErrorKind::InputError(format!(
                "Ключ CurseForge недействителен или отозван ({status}: {body}). Скопируйте полный ключ (60 символов) кнопкой копирования в console.curseforge.com."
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

fn verify_sha1_if_present(file: &CfFile, bytes: &[u8]) -> crate::Result<()> {
    if let Some(expected) = cf_file_sha1(file) {
        let actual = sha1_smol::Sha1::from(bytes).hexdigest();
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
        verify_sha1_if_present(file, &bytes)?;
        return Ok(Ok((bytes, false)));
    }

    if let Some(sha1) = cf_file_sha1(file) {
        let map = lookup_modrinth_urls_by_sha1(&[sha1.clone()]).await;
        if let Some(modrinth_url) = map.get(&sha1)
            && let Ok(bytes) = download_bytes(modrinth_url).await
            && verify_sha1_if_present(file, &bytes).is_ok()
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

        let mut queue: VecDeque<(u64, usize)> = file
            .dependencies
            .iter()
            .filter(|d| d.relation_type == RELATION_REQUIRED_DEPENDENCY)
            .filter(|d| visited_mods.insert(d.mod_id))
            .map(|d| (d.mod_id, 1))
            .collect();

        while let Some((dep_mod_id, depth)) = queue.pop_front() {
            if installed_dependencies.len() + blocked_files.len()
                >= MAX_DEPENDENCY_COUNT
            {
                break;
            }
            let Some(dep_file) =
                fetch_best_dependency_file(dep_mod_id, &gv, cf_loader_id).await
            else {
                continue;
            };

            let dep_file_lower = dep_file.file_name.to_ascii_lowercase();
            if existing_filenames.contains(&dep_file_lower) {
                continue;
            }
            existing_filenames.insert(dep_file_lower);

            let dep_mod = get_mod(dep_mod_id).await.ok();
            let dep_label = dep_mod
                .as_ref()
                .map(|m| m.name.clone())
                .unwrap_or_else(|| dep_file.file_name.clone());

            match download_cf_or_modrinth_mirror(
                &dep_file,
                dep_mod.as_ref(),
                dep_mod_id,
            )
            .await
            {
                Ok(Ok((dep_bytes, dep_mirrored))) => {
                    if dep_mirrored {
                        mirrored_from_modrinth += 1;
                    }
                    let cid = dep_mod
                        .as_ref()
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
                        queue.push_back((nested.mod_id, depth + 1));
                    }
                }
            }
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

fn extract_pack_overrides_sync(
    zip_bytes: &[u8],
    overrides_dir_name: &str,
    instance_dir: &Path,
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
        let target = instance_dir.join(relative_path);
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

    let pre_instance_res: crate::Result<(bytes::Bytes, CfPackManifest)> = async {
        let pack_file = get_mod_file(mod_id, file_id, &api_key).await?;
        let pack_download_url = if let Some(url) = pack_file.download_url.clone() {
            url
        } else if let Some(sha1) = cf_file_sha1(&pack_file) {
            let mirror_map = lookup_modrinth_urls_by_sha1(&[sha1.clone()]).await;
            mirror_map.get(&sha1).cloned().ok_or_else(|| {
                ErrorKind::InputError(format!(
                    "This CurseForge modpack has disabled third-party downloads. Download it manually at {}",
                    manual_download_url(Some(&mod_info), mod_id, file_id)
                ))
            })?
        } else {
            return Err(ErrorKind::InputError(format!(
                "This CurseForge modpack has disabled third-party downloads. Download it manually at {}",
                manual_download_url(Some(&mod_info), mod_id, file_id)
            ))
            .into());
        };

        let zip_bytes = download_bytes(&pack_download_url).await?;
        let zip_bytes_clone = zip_bytes.clone();
        let manifest = tokio::task::spawn_blocking(move || {
            read_manifest_from_zip_sync(&zip_bytes_clone)
        })
        .await??;
        Ok((zip_bytes, manifest))
    }
    .await;

    let (zip_bytes, manifest) = match pre_instance_res {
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
        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(&instance_id),
            "resolving_files",
            0,
            required_files.len(),
            0.16,
            None,
        );

        let file_ids: Vec<u64> =
            required_files.iter().map(|f| f.file_id).collect();
        let resolved_files = get_files_batch(&file_ids, &api_key).await?;

        let files_by_id: HashMap<u64, CfFile> =
            resolved_files.into_iter().map(|f| (f.id, f)).collect();

        let mut project_ids_to_lookup: Vec<u64> = Vec::new();
        let mut seen_projects = HashSet::new();
        for entry in &required_files {
            if let Some(f) = files_by_id.get(&entry.file_id)
                && f.download_url.is_none()
                && seen_projects.insert(entry.project_id)
            {
                project_ids_to_lookup.push(entry.project_id);
            }
        }

        let mut mods_by_id: HashMap<u64, CfMod> = HashMap::new();
        if !project_ids_to_lookup.is_empty() {
            let url = format!("{CURSEFORGE_API_BASE}/v1/mods");
            for chunk in project_ids_to_lookup.chunks(200) {
                let body = serde_json::json!({ "modIds": chunk });
                if let Ok(resp) = REQWEST_CLIENT
                    .post(&url)
                    .header("x-api-key", &api_key)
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

        let mut missing_hashes: Vec<String> = Vec::new();
        for entry in &required_files {
            if let Some(f) = files_by_id.get(&entry.file_id)
                && f.download_url.is_none()
                && let Some(sha1) = cf_file_sha1(f)
            {
                missing_hashes.push(sha1);
            }
        }
        let modrinth_mirror_urls =
            lookup_modrinth_urls_by_sha1(&missing_hashes).await;

        let mut blocked_files = Vec::new();
        let mut downloadable: Vec<(CfFile, CfBlockedFile)> = Vec::new();
        let mut mirrored_from_modrinth: usize = 0;

        for entry in required_files {
            if let Some(cf_file) = files_by_id.get(&entry.file_id) {
                let mut blocked_fallback = build_blocked_file(
                    cf_file,
                    mods_by_id.get(&entry.project_id),
                    entry.project_id,
                );
                if blocked_fallback.class_id.is_none() {
                    blocked_fallback.class_id = Some(CLASS_MODS);
                }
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
                    class_id: Some(CLASS_MODS),
                });
            }
        }

        let total_mods = downloadable.len();
        final_total_mods = total_mods;
        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(&instance_id),
            "downloading_mods",
            0,
            total_mods,
            0.22,
            None,
        );

        let completed = Arc::new(AtomicUsize::new(0));
        let instance_id_ref = instance_id.as_str();
        let state_ref = &state;
        let on_progress_ref = &on_progress;
        let job_id_ref = job_id.as_str();
        let title_ref = title.as_str();
        let icon_ref = icon_url.as_deref();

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
                        if verify_sha1_if_present(&cf_file, &bytes).is_err() {
                            return Err(blocked_fallback);
                        }
                        if add_bytes_to_instance(
                            instance_id_ref,
                            &cf_file.file_name,
                            bytes,
                            None,
                            state_ref,
                        )
                        .await
                        .is_err()
                        {
                            return Err(blocked_fallback);
                        }
                        Ok(())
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
        .buffer_unordered(MAX_MODPACK_FILE_CONCURRENCY)
        .collect::<Vec<_>>()
        .await;

        let mut installed_files = 0usize;
        for res in download_results {
            match res {
                Ok(()) => installed_files += 1,
                Err(failed_blocked) => blocked_files.push(failed_blocked),
            }
        }

        emit_cf_progress(
            &on_progress,
            &job_id,
            &title,
            icon_url.as_deref(),
            Some(&instance_id),
            "extracting_overrides",
            total_mods,
            total_mods,
            0.88,
            None,
        );

        let instance_metadata = crate::api::instance::get(&instance_id)
            .await?
            .ok_or_else(|| {
                ErrorKind::InputError("Created instance not found".to_string())
            })?;
        let instance_dir = state
            .directories
            .instances_dir()
            .join(&instance_metadata.instance.path);
        let overrides_name = manifest
            .overrides
            .unwrap_or_else(|| "overrides".to_string());
        let zip_bytes_overrides = zip_bytes;
        tokio::task::spawn_blocking(move || {
            extract_pack_overrides_sync(
                &zip_bytes_overrides,
                &overrides_name,
                &instance_dir,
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
            total_mods,
            total_mods,
            0.95,
            None,
        );

        crate::state::sync_content_files(&instance_id, &state).await?;

        Ok((
            CfInstallModpackResult {
                instance_id: instance_id.clone(),
                instance_name,
                installed_files,
                blocked_files,
                installed_dependencies: Vec::new(),
                mirrored_from_modrinth,
            },
            total_mods,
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
    let mut sha1_cache: HashMap<PathBuf, (String, Vec<u8>)> = HashMap::new();
    let mut claimed_file_ids = Vec::new();
    let mut claimed_file_names = Vec::new();

    for item in &pending {
        let expected_lower = item.file_name.to_ascii_lowercase();
        let mut matched_path: Option<(PathBuf, Vec<u8>)> = None;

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
            if let Some(expected_sha1) = item.sha1.as_deref() {
                let actual = sha1_smol::Sha1::from(&bytes).hexdigest();
                if !actual.eq_ignore_ascii_case(expected_sha1) {
                    continue;
                }
            }
            matched_path = Some((cand_path.clone(), bytes));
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
                if !sha1_cache.contains_key(cand_path)
                    && let Ok(bytes) = tokio::fs::read(cand_path).await
                    && !bytes.is_empty()
                {
                    let digest = sha1_smol::Sha1::from(&bytes).hexdigest();
                    sha1_cache.insert(cand_path.clone(), (digest, bytes));
                }
                if let Some((digest, bytes)) = sha1_cache.get(cand_path)
                    && digest.eq_ignore_ascii_case(expected_sha1)
                {
                    matched_path = Some((cand_path.clone(), bytes.clone()));
                    break;
                }
            }
        }

        if let Some((path, bytes)) = matched_path
            && add_bytes_to_instance(
                instance_id,
                &item.file_name,
                Bytes::from(bytes),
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
}
