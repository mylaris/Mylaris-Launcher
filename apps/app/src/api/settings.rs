use crate::api::Result;
use tauri::Runtime;
use theseus::prelude::*;

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("settings")
        .invoke_handler(tauri::generate_handler![
            settings_get,
            settings_set,
            store_usage,
            store_cleanup,
            store_set_cache_limit,
            cancel_directory_change,
            default_app_directory,
            detect_original_launcher,
            link_original_launcher,
            unlink_original_launcher,
            get_original_instance_sync_status,
            sync_original_launcher_instances,
            set_original_instance_sync_options,
            get_modrinth_update_sync_status,
            start_modrinth_update_sync,
            set_modrinth_auto_sync,
            apply_pending_modrinth_update,
            settings_sandbox_unavailable_reason,
            reset_analytics_installation_id
        ])
        .build()
}

#[tauri::command]
pub async fn default_app_directory() -> Result<std::path::PathBuf> {
    Ok(settings::default_app_directory().await?)
}

#[tauri::command]
pub async fn detect_original_launcher(
    custom_path: Option<String>,
) -> Result<Option<theseus::original_launcher::OriginalLauncherInfo>> {
    Ok(theseus::original_launcher::detect_original_launcher(custom_path).await?)
}

#[tauri::command]
pub async fn link_original_launcher(
    path: String,
    link_instances: bool,
    import_accounts: bool,
) -> Result<theseus::original_launcher::OriginalLauncherSyncResult> {
    Ok(theseus::original_launcher::link_original_launcher(
        path,
        link_instances,
        import_accounts,
    )
    .await?)
}

#[tauri::command]
pub async fn unlink_original_launcher() -> Result<()> {
    Ok(theseus::original_launcher::unlink_original_launcher().await?)
}

#[tauri::command]
pub async fn get_original_instance_sync_status()
-> Result<theseus::original_launcher::OriginalInstanceSyncStatus> {
    Ok(theseus::original_launcher::get_original_instance_sync_status().await?)
}

#[tauri::command]
pub async fn sync_original_launcher_instances(
    force: Option<bool>,
) -> Result<theseus::original_launcher::OriginalInstancesLiveSyncResult> {
    Ok(
        theseus::original_launcher::sync_original_launcher_instances(
            force.unwrap_or(true),
        )
        .await?,
    )
}

#[tauri::command]
pub async fn set_original_instance_sync_options(
    auto_sync_enabled: bool,
    mirror_deletions: bool,
) -> Result<theseus::original_launcher::OriginalInstanceSyncStatus> {
    Ok(
        theseus::original_launcher::set_original_instance_sync_options(
            auto_sync_enabled,
            mirror_deletions,
        )
        .await?,
    )
}

#[tauri::command]
pub async fn get_modrinth_update_sync_status(
    check_online: Option<bool>,
) -> Result<theseus::upstream_sync::ModrinthSyncStatus> {
    Ok(theseus::upstream_sync::get_modrinth_update_sync_status(
        check_online.unwrap_or(true),
    )
    .await?)
}

#[tauri::command]
pub async fn start_modrinth_update_sync(
    force: Option<bool>,
) -> Result<theseus::upstream_sync::ModrinthSyncStatus> {
    Ok(theseus::upstream_sync::start_modrinth_update_sync(force.unwrap_or(false)).await?)
}

#[tauri::command]
pub async fn set_modrinth_auto_sync(
    enabled: bool,
) -> Result<theseus::upstream_sync::ModrinthSyncStatus> {
    Ok(theseus::upstream_sync::set_modrinth_auto_sync(enabled).await?)
}

#[tauri::command]
pub async fn apply_pending_modrinth_update<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<()> {
    theseus::upstream_sync::apply_pending_modrinth_update().await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn settings_sandbox_unavailable_reason() -> Result<Option<String>> {
    Ok(settings::sandbox_unavailable_reason().await?)
}

#[tauri::command]
pub async fn store_usage() -> Result<settings::StoreUsage> {
    Ok(settings::store_usage().await?)
}

#[tauri::command]
pub async fn store_cleanup() -> Result<u64> {
    Ok(settings::store_cleanup().await?)
}

#[tauri::command]
pub async fn store_set_cache_limit(bytes: u64) -> Result<()> {
    Ok(settings::store_set_cache_limit(bytes).await?)
}

// Get full settings
// invoke('plugin:settings|settings_get')
#[tauri::command]
pub async fn settings_get() -> Result<Settings> {
    let res = settings::get().await?;
    Ok(res)
}

// Set full settings
// invoke('plugin:settings|settings_set', settings)
#[tauri::command]
pub async fn settings_set(settings: Settings) -> Result<()> {
    settings::set(settings).await?;
    Ok(())
}

/// Replaces the analytics installation ID with a new random one and returns
/// it.
///
/// invoke('plugin:settings|reset_analytics_installation_id')
#[tauri::command]
pub async fn reset_analytics_installation_id() -> Result<uuid::Uuid> {
    Ok(theseus::analytics::reset_installation_id().await?)
}

#[tauri::command]
pub async fn cancel_directory_change<R: Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<()> {
    let identifier = &app.config().identifier;
    settings::cancel_directory_change(identifier).await?;
    Ok(())
}
