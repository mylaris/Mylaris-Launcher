//! Mylaris Launcher: user theme storage.
//!
//! Custom themes are plain `.css` files (optionally named `*.theme.css`) that
//! live in `<settings dir>/themes`. The frontend parses their metadata header
//! and injects them into the document. This module only deals with the files
//! themselves: listing, reading, saving, deleting, downloading from a URL and
//! opening the folder in the system file manager.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::Runtime;
use theseus::prelude::DirectoryInfo;

use crate::api::Result;

const THEMES_FOLDER_NAME: &str = "themes";
const MAX_THEME_SIZE: usize = 2 * 1024 * 1024;

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("themes")
        .invoke_handler(tauri::generate_handler![
            themes_get_dir,
            themes_list,
            themes_save,
            themes_delete,
            themes_fetch_url,
            themes_open_dir,
        ])
        .build()
}

#[derive(Serialize)]
pub struct ThemeFile {
    pub file_name: String,
    pub content: String,
    pub modified: Option<i64>,
}

fn themes_dir() -> Result<PathBuf> {
    let dirs = DirectoryInfo::global_handle_if_ready()
        .ok_or_else(|| anyhow::anyhow!("Launcher state is not initialized yet"))?;
    Ok(dirs.settings_dir.join(THEMES_FOLDER_NAME))
}

async fn ensure_themes_dir() -> Result<PathBuf> {
    let dir = themes_dir()?;
    tokio::fs::create_dir_all(&dir).await?;
    Ok(dir)
}

/// Only allow simple file names like `my-theme.theme.css` so the frontend can
/// never escape the themes folder.
fn sanitize_file_name(file_name: &str) -> Result<String> {
    let trimmed = file_name.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed.to_ascii_lowercase().ends_with(".css")
        && !trimmed.starts_with('.')
        && trimmed.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ')
        })
        && Path::new(trimmed).file_name().and_then(|n| n.to_str()) == Some(trimmed);

    if valid {
        Ok(trimmed.to_string())
    } else {
        Err(anyhow::anyhow!("Invalid theme file name: {file_name}").into())
    }
}

#[tauri::command]
pub async fn themes_get_dir() -> Result<PathBuf> {
    ensure_themes_dir().await
}

#[tauri::command]
pub async fn themes_list(only_files: Option<Vec<String>>) -> Result<Vec<ThemeFile>> {
    let filter_set = only_files.map(|list| {
        list.into_iter()
            .collect::<std::collections::HashSet<String>>()
    });
    if filter_set
        .as_ref()
        .is_some_and(std::collections::HashSet::is_empty)
    {
        return Ok(Vec::new());
    }

    let dir = ensure_themes_dir().await?;
    let mut entries = tokio::fs::read_dir(&dir).await?;
    let mut themes = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !file_name.to_ascii_lowercase().ends_with(".css") {
            continue;
        }
        if let Some(ref allowed) = filter_set
            && !allowed.contains(file_name)
        {
            continue;
        }
        let metadata = entry.metadata().await?;
        if !metadata.is_file() || metadata.len() as usize > MAX_THEME_SIZE {
            continue;
        }
        let content = match tokio::fs::read_to_string(&path).await {
            Ok(content) => content,
            Err(error) => {
                tracing::warn!("Failed to read theme {file_name}: {error}");
                continue;
            }
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64);

        themes.push(ThemeFile {
            file_name: file_name.to_string(),
            content,
            modified,
        });
    }

    themes.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(themes)
}

#[tauri::command]
pub async fn themes_save(file_name: String, content: String) -> Result<String> {
    if content.len() > MAX_THEME_SIZE {
        return Err(anyhow::anyhow!("Theme file is too large (max 2 MB)").into());
    }
    let file_name = sanitize_file_name(&file_name)?;
    let dir = ensure_themes_dir().await?;
    tokio::fs::write(dir.join(&file_name), content).await?;
    Ok(file_name)
}

#[tauri::command]
pub async fn themes_delete(file_name: String) -> Result<()> {
    let file_name = sanitize_file_name(&file_name)?;
    let path = ensure_themes_dir().await?.join(file_name);
    if tokio::fs::try_exists(&path).await? {
        tokio::fs::remove_file(path).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn themes_fetch_url(url: String) -> Result<String> {
    static THEMES_HTTP_CLIENT: std::sync::LazyLock<tauri_plugin_http::reqwest::Client> =
        std::sync::LazyLock::new(|| {
            tauri_plugin_http::reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .unwrap_or_else(|_| tauri_plugin_http::reqwest::Client::new())
        });

    let parsed = url::Url::parse(url.trim())?;
    if parsed.scheme() != "https" {
        return Err(anyhow::anyhow!("Only https:// theme links are supported").into());
    }

    let response = THEMES_HTTP_CLIENT
        .get(parsed)
        .header("User-Agent", "MylarisLauncher (themes)")
        .send()
        .await?
        .error_for_status()?;

    if response
        .content_length()
        .is_some_and(|len| len as usize > MAX_THEME_SIZE)
    {
        return Err(anyhow::anyhow!("Theme file is too large (max 2 MB)").into());
    }

    let bytes = response.bytes().await?;
    if bytes.len() > MAX_THEME_SIZE {
        return Err(anyhow::anyhow!("Theme file is too large (max 2 MB)").into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command]
pub async fn themes_open_dir<R: Runtime>(app: tauri::AppHandle<R>) -> Result<()> {
    let dir = ensure_themes_dir().await?;
    super::utils::open_path(app, dir).await;
    Ok(())
}
