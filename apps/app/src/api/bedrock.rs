//! Mylaris Launcher: Minecraft Bedrock Edition detection and launching.
//!
//! Detects official Windows installations (Release and Preview — both modern
//! GDK and legacy UWP packages), reports their version and running state,
//! launches them via `shell:AppsFolder\<AUMID>`, opens their data folder, and
//! opens the corresponding Microsoft Store page when not installed.

use serde::{Deserialize, Serialize};
use tauri::Runtime;
use tauri_plugin_opener::OpenerExt;

use crate::api::Result;

const RELEASE_PACKAGE_NAME: &str = "Microsoft.MinecraftUWP";
const RELEASE_PACKAGE_FAMILY: &str = "Microsoft.MinecraftUWP_8wekyb3d8bbwe";
const RELEASE_STORE_URL: &str = "ms-windows-store://pdp/?productid=9NBLGGH2JHXJ";

const PREVIEW_PACKAGE_NAME: &str = "Microsoft.MinecraftWindowsBeta";
const PREVIEW_PACKAGE_FAMILY: &str = "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe";
const PREVIEW_STORE_URL: &str = "ms-windows-store://pdp/?productid=9P5X4QVLC2XR";

pub fn init<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("bedrock")
        .invoke_handler(tauri::generate_handler![
            bedrock_get_status,
            bedrock_launch,
            bedrock_open_data_dir,
            bedrock_open_store,
        ])
        .build()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BedrockEdition {
    Release,
    Preview,
}

impl BedrockEdition {
    #[cfg(target_os = "windows")]
    fn package_name(self) -> &'static str {
        match self {
            Self::Release => RELEASE_PACKAGE_NAME,
            Self::Preview => PREVIEW_PACKAGE_NAME,
        }
    }

    fn package_family_name(self) -> &'static str {
        match self {
            Self::Release => RELEASE_PACKAGE_FAMILY,
            Self::Preview => PREVIEW_PACKAGE_FAMILY,
        }
    }

    fn store_url(self) -> &'static str {
        match self {
            Self::Release => RELEASE_STORE_URL,
            Self::Preview => PREVIEW_STORE_URL,
        }
    }

    #[cfg(target_os = "windows")]
    fn gdk_data_folder_name(self) -> &'static str {
        match self {
            Self::Release => "Minecraft Bedrock",
            Self::Preview => "Minecraft Bedrock Preview",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BedrockInstallation {
    pub edition: BedrockEdition,
    pub installed: bool,
    pub version: Option<String>,
    pub package_family_name: String,
    pub app_id: Option<String>,
    pub install_location: Option<String>,
    pub data_dir: Option<String>,
    pub data_dir_exists: bool,
    pub is_running: bool,
    pub store_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BedrockStatus {
    pub supported: bool,
    pub installations: Vec<BedrockInstallation>,
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[derive(Debug, Deserialize)]
    struct PsQueryResult {
        #[serde(default)]
        packages: Vec<PsPackage>,
        #[serde(default)]
        processes: Vec<PsProcess>,
    }

    #[derive(Debug, Deserialize)]
    struct PsPackage {
        #[serde(rename = "Name")]
        name: Option<String>,
        #[serde(rename = "PackageFamilyName")]
        package_family_name: Option<String>,
        #[serde(rename = "Version")]
        version: Option<String>,
        #[serde(rename = "InstallLocation")]
        install_location: Option<String>,
        #[serde(rename = "AppId")]
        app_id: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    struct PsProcess {
        #[serde(rename = "Path")]
        path: Option<String>,
    }

    const PS_QUERY_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$names = @('Microsoft.MinecraftUWP', 'Microsoft.MinecraftWindowsBeta')
$packages = @(
    foreach ($name in $names) {
        $pkg = Get-AppxPackage -Name $name | Select-Object -First 1
        if ($null -ne $pkg) {
            $appId = 'App'
            if ($pkg.InstallLocation) {
                $manifestPath = Join-Path $pkg.InstallLocation 'AppxManifest.xml'
                if (Test-Path -LiteralPath $manifestPath) {
                    try {
                        [xml]$xml = Get-Content -LiteralPath $manifestPath -Raw
                        $firstId = $xml.Package.Applications.Application | Select-Object -First 1 -ExpandProperty Id
                        if ($firstId) {
                            $appId = [string]$firstId
                        }
                    } catch {}
                }
            }
            [PSCustomObject]@{
                Name = [string]$pkg.Name
                PackageFamilyName = [string]$pkg.PackageFamilyName
                Version = [string]$pkg.Version
                InstallLocation = [string]$pkg.InstallLocation
                AppId = $appId
            }
        }
    }
)
$processes = @(
    Get-Process -Name 'Minecraft.Windows' -ErrorAction SilentlyContinue | ForEach-Object {
        $p = $null
        try { $p = [string]$_.Path } catch {}
        [PSCustomObject]@{ Path = $p }
    }
)
@{
    packages = @($packages)
    processes = @($processes)
} | ConvertTo-Json -Depth 4 -Compress
"#;

    fn resolve_data_dir(edition: BedrockEdition) -> (Option<PathBuf>, bool) {
        let gdk_path = std::env::var_os("APPDATA")
            .map(|base| PathBuf::from(base).join(edition.gdk_data_folder_name()));
        if let Some(ref path) = gdk_path
            && path.exists()
        {
            return (gdk_path, true);
        }

        let uwp_path = std::env::var_os("LOCALAPPDATA").map(|base| {
            PathBuf::from(base)
                .join("Packages")
                .join(edition.package_family_name())
                .join("LocalState")
                .join("games")
                .join("com.mojang")
        });
        if let Some(ref path) = uwp_path
            && path.exists()
        {
            return (uwp_path, true);
        }

        if gdk_path.is_some() {
            (gdk_path, false)
        } else {
            (uwp_path, false)
        }
    }

    fn query_windows_bedrock() -> Result<PsQueryResult> {
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                PS_QUERY_SCRIPT,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| anyhow::anyhow!("Failed to run PowerShell to detect Bedrock: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "PowerShell Bedrock detection failed (status {}): {}",
                output.status,
                stderr.trim()
            )
            .into());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim();
        if trimmed.is_empty() {
            return Ok(PsQueryResult {
                packages: Vec::new(),
                processes: Vec::new(),
            });
        }

        let parsed: PsQueryResult = serde_json::from_str(trimmed).map_err(|e| {
            anyhow::anyhow!("Failed to parse Bedrock detection output: {e}")
        })?;
        Ok(parsed)
    }

    fn path_matches_install(proc_path: &str, install_location: &str) -> bool {
        let norm_proc = proc_path.replace('/', "\\").to_ascii_lowercase();
        let norm_loc = install_location
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        !norm_loc.is_empty() && norm_proc.starts_with(&norm_loc)
    }

    pub async fn get_status() -> Result<BedrockStatus> {
        let query = tokio::task::spawn_blocking(query_windows_bedrock)
            .await
            .map_err(|e| anyhow::anyhow!("Bedrock detection task failed: {e}"))??;

        let editions = [BedrockEdition::Release, BedrockEdition::Preview];
        let mut installations = Vec::with_capacity(editions.len());

        let has_unknown_path_process = query
            .processes
            .iter()
            .any(|p| p.path.as_deref().is_none_or(|s| s.trim().is_empty()));

        for edition in editions {
            let pkg = query.packages.iter().find(|p| {
                p.name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(edition.package_name()))
            });

            let (data_dir_path, data_dir_exists) = resolve_data_dir(edition);
            let data_dir = data_dir_path.map(|p| p.to_string_lossy().into_owned());

            if let Some(pkg) = pkg {
                let install_location = pkg
                    .install_location
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string);
                let package_family_name = pkg
                    .package_family_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| edition.package_family_name())
                    .to_string();
                let app_id = pkg
                    .app_id
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string)
                    .or_else(|| Some("App".to_string()));
                let version = pkg
                    .version
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string);

                let is_running = install_location.as_deref().is_some_and(|loc| {
                    query.processes.iter().any(|proc_info| {
                        proc_info
                            .path
                            .as_deref()
                            .is_some_and(|p| path_matches_install(p, loc))
                    })
                });

                installations.push(BedrockInstallation {
                    edition,
                    installed: true,
                    version,
                    package_family_name,
                    app_id,
                    install_location,
                    data_dir,
                    data_dir_exists,
                    is_running,
                    store_url: edition.store_url().to_string(),
                });
            } else {
                installations.push(BedrockInstallation {
                    edition,
                    installed: false,
                    version: None,
                    package_family_name: edition.package_family_name().to_string(),
                    app_id: None,
                    install_location: None,
                    data_dir,
                    data_dir_exists,
                    is_running: false,
                    store_url: edition.store_url().to_string(),
                });
            }
        }

        // Fallback when Minecraft.Windows.exe is running with an unreadable path
        // (e.g. elevated or protected process): mark the sole installed edition,
        // or Release if both are installed.
        if has_unknown_path_process && !installations.iter().any(|i| i.is_running) {
            let installed_indices: Vec<usize> = installations
                .iter()
                .enumerate()
                .filter_map(|(idx, i)| i.installed.then_some(idx))
                .collect();
            if let Some(&idx) = installed_indices.first() {
                installations[idx].is_running = true;
            }
        }

        Ok(BedrockStatus {
            supported: true,
            installations,
        })
    }

    pub async fn launch(edition: BedrockEdition) -> Result<()> {
        let status = get_status().await?;
        let info = status
            .installations
            .into_iter()
            .find(|i| i.edition == edition)
            .ok_or_else(|| anyhow::anyhow!("Unknown Bedrock edition"))?;

        if !info.installed {
            return Err(anyhow::anyhow!(
                "Minecraft Bedrock Edition is not installed"
            )
            .into());
        }

        let app_id = info.app_id.as_deref().unwrap_or("Game");
        let aumid = format!("{}!{}", info.package_family_name, app_id);
        let shell_target = format!("shell:AppsFolder\\{aumid}");

        tracing::info!("Launching Minecraft Bedrock via {shell_target}");
        Command::new("explorer.exe")
            .arg(&shell_target)
            .spawn()
            .map_err(|e| anyhow::anyhow!("Failed to launch Minecraft Bedrock: {e}"))?;

        Ok(())
    }

    pub async fn open_data_dir<R: Runtime>(
        app: tauri::AppHandle<R>,
        edition: BedrockEdition,
    ) -> Result<()> {
        let (path, exists) = resolve_data_dir(edition);
        let Some(path) = path else {
            return Err(anyhow::anyhow!(
                "Could not determine Minecraft Bedrock data directory"
            )
            .into());
        };
        if !exists {
            return Err(anyhow::anyhow!(
                "Data directory does not exist yet. Launch the game at least once first."
            )
            .into());
        }
        crate::api::utils::open_path(app, path).await;
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use super::*;

    pub async fn get_status() -> Result<BedrockStatus> {
        let installations = [BedrockEdition::Release, BedrockEdition::Preview]
            .into_iter()
            .map(|edition| BedrockInstallation {
                edition,
                installed: false,
                version: None,
                package_family_name: edition.package_family_name().to_string(),
                app_id: None,
                install_location: None,
                data_dir: None,
                data_dir_exists: false,
                is_running: false,
                store_url: edition.store_url().to_string(),
            })
            .collect();

        Ok(BedrockStatus {
            supported: false,
            installations,
        })
    }

    pub async fn launch(_edition: BedrockEdition) -> Result<()> {
        Err(anyhow::anyhow!(
            "Minecraft Bedrock Edition launching is only supported on Windows"
        )
        .into())
    }

    pub async fn open_data_dir<R: Runtime>(
        _app: tauri::AppHandle<R>,
        _edition: BedrockEdition,
    ) -> Result<()> {
        Err(anyhow::anyhow!(
            "Minecraft Bedrock Edition data folder is only available on Windows"
        )
        .into())
    }
}

#[tauri::command]
pub async fn bedrock_get_status() -> Result<BedrockStatus> {
    platform::get_status().await
}

#[tauri::command]
pub async fn bedrock_launch(edition: BedrockEdition) -> Result<()> {
    platform::launch(edition).await
}

#[tauri::command]
pub async fn bedrock_open_data_dir<R: Runtime>(
    app: tauri::AppHandle<R>,
    edition: BedrockEdition,
) -> Result<()> {
    platform::open_data_dir(app, edition).await
}

#[tauri::command]
pub async fn bedrock_open_store<R: Runtime>(
    app: tauri::AppHandle<R>,
    edition: BedrockEdition,
) -> Result<()> {
    app.opener()
        .open_url(edition.store_url(), None::<&str>)
        .map_err(|e| anyhow::anyhow!("Failed to open Microsoft Store: {e}"))?;
    Ok(())
}
