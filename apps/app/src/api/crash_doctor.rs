//! Tauri plugin exposing Crash Doctor local diagnostics and redacted mclo.gs upload.

use tauri::Runtime;
use tauri_plugin_opener::OpenerExt;
use theseus::crash_doctor::{self, CrashReportAnalysis, MclogsUploadResult};

use crate::api::Result;

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("crash-doctor")
        .invoke_handler(tauri::generate_handler![
            crash_doctor_analyze,
            crash_doctor_upload_mclogs,
            crash_doctor_open_file,
        ])
        .build()
}

#[tauri::command]
pub async fn crash_doctor_analyze(
    instance_id: String,
    exit_code: Option<i32>,
) -> Result<CrashReportAnalysis> {
    Ok(crash_doctor::analyze_instance_crash(&instance_id, exit_code).await?)
}

#[tauri::command]
pub async fn crash_doctor_upload_mclogs(
    instance_id: String,
) -> Result<MclogsUploadResult> {
    Ok(crash_doctor::upload_crash_logs_to_mclogs(&instance_id).await?)
}

#[tauri::command]
pub async fn crash_doctor_open_file<R: Runtime>(
    app: tauri::AppHandle<R>,
    path: String,
) -> Result<()> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| anyhow::anyhow!("Failed to open file: {e}"))?;
    Ok(())
}
