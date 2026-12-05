use std::sync::Arc;

use tauri::{Emitter, Runtime};
use theseus::curseforge::{
    self, CfBlockedFile, CfCategory, CfClaimDownloadsResult, CfFilesResponse,
    CfInstallModResult, CfInstallModpackResult, CfKeyStatus, CfMod,
    CfProgressCallback, CfSearchParams, CfSearchResponse,
};

use crate::api::Result;

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("curseforge")
        .invoke_handler(tauri::generate_handler![
            cf_get_api_key_status,
            cf_set_api_key,
            cf_search,
            cf_get_categories,
            cf_get_mod,
            cf_get_mod_description,
            cf_get_mod_files,
            cf_install_mod_file,
            cf_install_modpack,
            cf_install_mod_to_new_instance,
            cf_create_desktop_shortcut,
            cf_claim_blocked_from_downloads,
        ])
        .build()
}

#[tauri::command]
pub async fn cf_get_api_key_status() -> Result<CfKeyStatus> {
    Ok(curseforge::get_api_key_status().await?)
}

#[tauri::command]
pub async fn cf_set_api_key(api_key: Option<String>) -> Result<CfKeyStatus> {
    Ok(curseforge::set_api_key(api_key).await?)
}

#[tauri::command]
pub async fn cf_search(params: CfSearchParams) -> Result<CfSearchResponse> {
    Ok(curseforge::search(params).await?)
}

#[tauri::command]
pub async fn cf_get_categories(class_id: u32) -> Result<Vec<CfCategory>> {
    Ok(curseforge::get_categories(class_id).await?)
}

#[tauri::command]
pub async fn cf_get_mod(mod_id: u64) -> Result<CfMod> {
    Ok(curseforge::get_mod(mod_id).await?)
}

#[tauri::command]
pub async fn cf_get_mod_description(mod_id: u64) -> Result<String> {
    Ok(curseforge::get_mod_description(mod_id).await?)
}

#[tauri::command]
pub async fn cf_get_mod_files(
    mod_id: u64,
    game_version: Option<String>,
    mod_loader_type: Option<u32>,
    index: Option<u32>,
    page_size: Option<u32>,
) -> Result<CfFilesResponse> {
    Ok(curseforge::get_mod_files(
        mod_id,
        game_version,
        mod_loader_type,
        index,
        page_size,
    )
    .await?)
}

#[tauri::command]
pub async fn cf_install_mod_file(
    instance_id: String,
    mod_id: u64,
    file_id: u64,
) -> Result<CfInstallModResult> {
    Ok(curseforge::install_mod_file(&instance_id, mod_id, file_id).await?)
}

#[tauri::command]
pub async fn cf_install_modpack<R: Runtime>(
    app: tauri::AppHandle<R>,
    mod_id: u64,
    file_id: u64,
    custom_name: Option<String>,
) -> Result<CfInstallModpackResult> {
    let cb: CfProgressCallback = Arc::new(move |event| {
        let _ = app.emit("curseforge-install-progress", event);
    });
    Ok(
        curseforge::install_modpack_with_progress(
            mod_id,
            file_id,
            custom_name,
            Some(cb),
        )
        .await?,
    )
}

#[tauri::command]
pub async fn cf_install_mod_to_new_instance<R: Runtime>(
    app: tauri::AppHandle<R>,
    mod_id: u64,
    file_id: u64,
    instance_name: Option<String>,
    game_version: Option<String>,
    mod_loader: Option<u32>,
) -> Result<CfInstallModpackResult> {
    let cb: CfProgressCallback = Arc::new(move |event| {
        let _ = app.emit("curseforge-install-progress", event);
    });
    Ok(
        curseforge::install_mod_to_new_instance_with_progress(
            mod_id,
            file_id,
            instance_name,
            game_version,
            mod_loader,
            Some(cb),
        )
        .await?,
    )
}

#[tauri::command]
pub async fn cf_create_desktop_shortcut() -> Result<String> {
    Ok(curseforge::create_desktop_shortcut().await?)
}

#[tauri::command]
pub async fn cf_claim_blocked_from_downloads(
    instance_id: String,
    pending: Vec<CfBlockedFile>,
) -> Result<CfClaimDownloadsResult> {
    Ok(curseforge::claim_blocked_from_downloads(&instance_id, pending).await?)
}
