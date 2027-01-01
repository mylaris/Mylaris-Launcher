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
const WALLPAPERS_SUBFOLDER: &str = "wallpapers";
const COVERS_SUBFOLDER: &str = "covers";
const MAX_THEME_SIZE: usize = 2 * 1024 * 1024;
const MAX_WALLPAPER_SIZE: u64 = 50 * 1024 * 1024;
const MAX_COVER_SIZE: u64 = 20 * 1024 * 1024;

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("themes")
        .invoke_handler(tauri::generate_handler![
            themes_get_dir,
            themes_list,
            themes_save,
            themes_delete,
            themes_fetch_url,
            themes_open_dir,
            themes_list_wallpapers,
            themes_import_wallpaper,
            themes_delete_wallpaper,
            themes_list_instance_covers,
            themes_import_instance_cover,
            themes_remove_instance_cover,
        ])
        .build()
}

#[derive(Serialize)]
pub struct ThemeFile {
    pub file_name: String,
    pub content: String,
    pub modified: Option<i64>,
}

#[derive(Serialize)]
pub struct WallpaperFile {
    pub file_name: String,
    pub file_path: String,
    pub media_type: String,
    pub size_bytes: u64,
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

async fn ensure_wallpapers_dir() -> Result<PathBuf> {
    let dir = ensure_themes_dir().await?.join(WALLPAPERS_SUBFOLDER);
    tokio::fs::create_dir_all(&dir).await?;
    Ok(dir)
}

fn classify_wallpaper_media_type(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => Some("image"),
        "webm" | "mp4" => Some("video"),
        _ => None,
    }
}

fn sanitize_wallpaper_name(file_name: &str) -> Result<String> {
    let trimmed = file_name.trim();
    let has_valid_ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .and_then(classify_wallpaper_media_type)
        .is_some();

    let valid = !trimmed.is_empty()
        && trimmed.len() <= 160
        && !trimmed.starts_with('.')
        && has_valid_ext
        && !trimmed.contains('/')
        && !trimmed.contains('\\')
        && !trimmed.contains("..")
        && trimmed.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ')
        })
        && Path::new(trimmed).file_name().and_then(|n| n.to_str()) == Some(trimmed);

    if valid {
        Ok(trimmed.to_string())
    } else {
        Err(anyhow::anyhow!("Invalid wallpaper file name: {file_name}").into())
    }
}

fn build_wallpaper_slug(raw_name: &str) -> String {
    let path = Path::new(raw_name);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wallpaper");
    let cleaned_stem: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed_stem = cleaned_stem.trim_matches(|c| c == '-' || c == '_');
    let safe_stem = if trimmed_stem.is_empty() {
        "wallpaper"
    } else {
        trimmed_stem
    };
    let max_stem_len = 120usize.saturating_sub(ext.len() + 1);
    let short_stem: String = safe_stem.chars().take(max_stem_len).collect();
    format!("{short_stem}.{ext}")
}

#[tauri::command]
pub async fn themes_list_wallpapers() -> Result<Vec<WallpaperFile>> {
    let dir = ensure_wallpapers_dir().await?;
    let mut entries = tokio::fs::read_dir(&dir).await?;
    let mut wallpapers = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(media_type) = path
            .extension()
            .and_then(|e| e.to_str())
            .and_then(classify_wallpaper_media_type)
        else {
            continue;
        };
        let metadata = entry.metadata().await?;
        if !metadata.is_file() || metadata.len() > MAX_WALLPAPER_SIZE {
            continue;
        }
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64);

        wallpapers.push(WallpaperFile {
            file_name: file_name.to_string(),
            file_path: path.to_string_lossy().into_owned(),
            media_type: media_type.to_string(),
            size_bytes: metadata.len(),
            modified,
        });
    }

    wallpapers.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(wallpapers)
}

#[tauri::command]
pub async fn themes_import_wallpaper(source_path: String) -> Result<WallpaperFile> {
    let src = PathBuf::from(source_path.trim());
    let metadata = tokio::fs::metadata(&src)
        .await
        .map_err(|_| anyhow::anyhow!("Selected wallpaper file does not exist"))?;
    if !metadata.is_file() {
        return Err(anyhow::anyhow!("Selected path is not a file").into());
    }
    if metadata.len() > MAX_WALLPAPER_SIZE {
        return Err(anyhow::anyhow!("Wallpaper file is too large (max 50 MB)").into());
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| anyhow::anyhow!("Unsupported wallpaper file extension"))?;
    let media_type = classify_wallpaper_media_type(&ext)
        .ok_or_else(|| anyhow::anyhow!("Unsupported wallpaper format: .{ext}"))?;

    let raw_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("wallpaper");
    let base_name = build_wallpaper_slug(raw_name);
    let base_path = Path::new(&base_name);
    let stem = base_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wallpaper");

    let dir = ensure_wallpapers_dir().await?;
    let mut candidate = base_name.clone();
    let mut counter = 1u32;
    while tokio::fs::try_exists(dir.join(&candidate)).await? {
        candidate = format!("{stem}-{counter}.{ext}");
        counter = counter.saturating_add(1);
    }

    let dest = dir.join(&candidate);
    tokio::fs::copy(&src, &dest).await?;
    let copied_meta = tokio::fs::metadata(&dest).await?;
    let modified = copied_meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64);

    Ok(WallpaperFile {
        file_name: candidate,
        file_path: dest.to_string_lossy().into_owned(),
        media_type: media_type.to_string(),
        size_bytes: copied_meta.len(),
        modified,
    })
}

#[tauri::command]
pub async fn themes_delete_wallpaper(file_name: String) -> Result<()> {
    let safe_name = sanitize_wallpaper_name(&file_name)?;
    let path = ensure_wallpapers_dir().await?.join(safe_name);
    if tokio::fs::try_exists(&path).await? {
        tokio::fs::remove_file(path).await?;
    }
    Ok(())
}

async fn ensure_covers_dir() -> Result<PathBuf> {
    let dir = ensure_themes_dir().await?.join(COVERS_SUBFOLDER);
    tokio::fs::create_dir_all(&dir).await?;
    Ok(dir)
}

fn is_supported_cover_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif"
    )
}

fn sanitize_cover_instance_id(instance_id: &str) -> Result<String> {
    let trimmed = instance_id.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 128
        && !trimmed.contains('/')
        && !trimmed.contains('\\')
        && !trimmed.contains("..")
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));

    if valid {
        Ok(trimmed.to_string())
    } else {
        Err(anyhow::anyhow!("Invalid instance id for cover: {instance_id}").into())
    }
}

async fn remove_existing_covers_for_id(dir: &Path, safe_id: &str) -> Result<()> {
    let mut entries = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.file_stem().and_then(|s| s.to_str()) == Some(safe_id)
            && path.is_file()
        {
            let _ = tokio::fs::remove_file(path).await;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn themes_list_instance_covers() -> Result<std::collections::HashMap<String, String>> {
    let dir = ensure_covers_dir().await?;
    let mut entries = tokio::fs::read_dir(&dir).await?;
    let mut covers = std::collections::HashMap::new();

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !is_supported_cover_ext(ext) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let metadata = entry.metadata().await?;
        if !metadata.is_file() || metadata.len() > MAX_COVER_SIZE {
            continue;
        }
        covers.insert(stem.to_string(), path.to_string_lossy().into_owned());
    }

    Ok(covers)
}

#[tauri::command]
pub async fn themes_import_instance_cover(
    instance_id: String,
    source_path: String,
) -> Result<String> {
    let safe_id = sanitize_cover_instance_id(&instance_id)?;
    let src = PathBuf::from(source_path.trim());
    let metadata = tokio::fs::metadata(&src)
        .await
        .map_err(|_| anyhow::anyhow!("Selected cover file does not exist"))?;
    if !metadata.is_file() {
        return Err(anyhow::anyhow!("Selected path is not a file").into());
    }
    if metadata.len() > MAX_COVER_SIZE {
        return Err(anyhow::anyhow!("Cover image is too large (max 20 MB)").into());
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| anyhow::anyhow!("Unsupported cover image extension"))?;
    if !is_supported_cover_ext(&ext) {
        return Err(anyhow::anyhow!("Unsupported cover format: .{ext}").into());
    }

    let dir = ensure_covers_dir().await?;
    remove_existing_covers_for_id(&dir, &safe_id).await?;
    let dest = dir.join(format!("{safe_id}.{ext}"));
    tokio::fs::copy(&src, &dest).await?;
    Ok(dest.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn themes_remove_instance_cover(instance_id: String) -> Result<()> {
    let safe_id = sanitize_cover_instance_id(&instance_id)?;
    let dir = ensure_covers_dir().await?;
    remove_existing_covers_for_id(&dir, &safe_id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_supported_wallpaper_media_types() {
        assert_eq!(classify_wallpaper_media_type("png"), Some("image"));
        assert_eq!(classify_wallpaper_media_type("JPG"), Some("image"));
        assert_eq!(classify_wallpaper_media_type("jpeg"), Some("image"));
        assert_eq!(classify_wallpaper_media_type("webp"), Some("image"));
        assert_eq!(classify_wallpaper_media_type("gif"), Some("image"));
        assert_eq!(classify_wallpaper_media_type("webm"), Some("video"));
        assert_eq!(classify_wallpaper_media_type("MP4"), Some("video"));
        assert_eq!(classify_wallpaper_media_type("svg"), None);
        assert_eq!(classify_wallpaper_media_type("css"), None);
        assert_eq!(classify_wallpaper_media_type("exe"), None);
    }

    #[test]
    fn sanitizes_wallpaper_names_strictly() {
        assert_eq!(
            sanitize_wallpaper_name("my_bg-01.webp").unwrap(),
            "my_bg-01.webp"
        );
        assert_eq!(
            sanitize_wallpaper_name("loop.mp4").unwrap(),
            "loop.mp4"
        );
        assert!(sanitize_wallpaper_name("../secret.png").is_err());
        assert!(sanitize_wallpaper_name("folder/bg.png").is_err());
        assert!(sanitize_wallpaper_name(".hidden.png").is_err());
        assert!(sanitize_wallpaper_name("theme.css").is_err());
        assert!(sanitize_wallpaper_name("script.html").is_err());
    }

    #[test]
    fn validates_cover_instance_ids_and_extensions() {
        assert_eq!(
            sanitize_cover_instance_id("abc-123_XYZ").unwrap(),
            "abc-123_XYZ"
        );
        assert!(sanitize_cover_instance_id("../evil").is_err());
        assert!(sanitize_cover_instance_id("a/b").is_err());
        assert!(sanitize_cover_instance_id("a.b").is_err());
        assert!(sanitize_cover_instance_id("").is_err());

        assert!(is_supported_cover_ext("png"));
        assert!(is_supported_cover_ext("WEBP"));
        assert!(is_supported_cover_ext("gif"));
        assert!(!is_supported_cover_ext("mp4"));
        assert!(!is_supported_cover_ext("svg"));
    }
}
