//! Upstream Modrinth App update detection and local Mylaris synchronization.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::ErrorKind;
use crate::util::fetch::REQWEST_CLIENT;

const MODRINTH_UPDATES_URL: &str = "https://launcher-files.modrinth.com/updates.json";
const STATE_FILE_NAME: &str = "modrinth_update_sync.json";
const LOCK_FILE_NAME: &str = "modrinth_update_sync.lock";
const SCHEDULED_TASK_NAME: &str = "MylarisModrinthUpdateSync";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedSyncState {
    pub auto_sync_enabled: bool,
    pub status: String,
    pub synced_modrinth_version: Option<String>,
    pub synced_upstream_commit: Option<String>,
    pub installed_modrinth_version: Option<String>,
    pub installed_modrinth_path: Option<String>,
    pub online_modrinth_version: Option<String>,
    pub online_pub_date: Option<String>,
    pub online_notes: Option<String>,
    pub target_version: Option<String>,
    pub pending_upstream_commit: Option<String>,
    pub pending_binary_path: Option<String>,
    pub conflict_files: Vec<String>,
    pub message: Option<String>,
    pub last_checked_at: Option<String>,
    pub last_sync_at: Option<String>,
}

impl Default for PersistedSyncState {
    fn default() -> Self {
        Self {
            auto_sync_enabled: true,
            status: "up_to_date".to_string(),
            synced_modrinth_version: None,
            synced_upstream_commit: None,
            installed_modrinth_version: None,
            installed_modrinth_path: None,
            online_modrinth_version: None,
            online_pub_date: None,
            online_notes: None,
            target_version: None,
            pending_upstream_commit: None,
            pending_binary_path: None,
            conflict_files: Vec::new(),
            message: None,
            last_checked_at: None,
            last_sync_at: None,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthSyncStatus {
    pub auto_sync_enabled: bool,
    pub background_task_installed: bool,
    pub status: String,
    pub synced_modrinth_version: Option<String>,
    pub synced_upstream_commit: Option<String>,
    pub installed_modrinth_version: Option<String>,
    pub installed_modrinth_path: Option<String>,
    pub online_modrinth_version: Option<String>,
    pub online_pub_date: Option<String>,
    pub online_notes: Option<String>,
    pub latest_modrinth_version: Option<String>,
    pub target_version: Option<String>,
    pub pending_upstream_commit: Option<String>,
    pub pending_binary_ready: bool,
    pub update_available: bool,
    pub conflict_files: Vec<String>,
    pub message: Option<String>,
    pub last_checked_at: Option<String>,
    pub last_sync_at: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
struct OnlineModrinthRelease {
    version: Option<String>,
    pub_date: Option<String>,
    notes: Option<String>,
}

fn app_data_dir() -> crate::Result<PathBuf> {
    let base = dirs::data_dir().ok_or_else(|| {
        ErrorKind::LauncherError("Failed to locate user AppData directory".to_string())
    })?;
    Ok(base.join("MylarisLauncher"))
}

fn state_file_path() -> crate::Result<PathBuf> {
    Ok(app_data_dir()?.join(STATE_FILE_NAME))
}

fn lock_file_path() -> crate::Result<PathBuf> {
    Ok(app_data_dir()?.join(LOCK_FILE_NAME))
}

fn find_workspace_root() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors() {
            if ancestor
                .join("scripts")
                .join("sync-modrinth-update.ps1")
                .is_file()
                && ancestor.join("code").join(".git").exists()
            {
                return Some(ancestor.to_path_buf());
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors() {
            if ancestor
                .join("scripts")
                .join("sync-modrinth-update.ps1")
                .is_file()
                && ancestor.join("code").join(".git").exists()
            {
                return Some(ancestor.to_path_buf());
            }
        }
    }

    None
}

fn sync_script_path() -> crate::Result<PathBuf> {
    let root = find_workspace_root().ok_or_else(|| {
        ErrorKind::InputError(
            "Не найден скрипт синхронизации scripts/sync-modrinth-update.ps1.".to_string(),
        )
    })?;
    Ok(root.join("scripts").join("sync-modrinth-update.ps1"))
}

fn apply_script_path() -> crate::Result<PathBuf> {
    let root = find_workspace_root().ok_or_else(|| {
        ErrorKind::InputError(
            "Не найден скрипт применения обновления scripts/apply-pending-update.ps1.".to_string(),
        )
    })?;
    Ok(root.join("scripts").join("apply-pending-update.ps1"))
}

fn parse_version_parts(raw: &str) -> [u64; 4] {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next().unwrap_or("");
    let mut parts = [0u64; 4];
    for (idx, seg) in core.split('.').take(4).enumerate() {
        let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(val) = digits.parse::<u64>() {
            parts[idx] = val;
        }
    }
    parts
}

pub fn compare_semver(a: &str, b: &str) -> Ordering {
    parse_version_parts(a).cmp(&parse_version_parts(b))
}

async fn load_state() -> PersistedSyncState {
    let Ok(path) = state_file_path() else {
        return PersistedSyncState::default();
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return PersistedSyncState::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

async fn save_state(state: &PersistedSyncState) -> crate::Result<()> {
    let dir = app_data_dir()?;
    tokio::fs::create_dir_all(&dir).await?;
    let path = dir.join(STATE_FILE_NAME);
    let tmp = dir.join(format!("{STATE_FILE_NAME}.tmp"));
    let json = serde_json::to_vec_pretty(state)?;
    tokio::fs::write(&tmp, &json).await?;
    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        let _ = tokio::fs::remove_file(&path).await;
    }
    tokio::fs::rename(&tmp, &path).await?;
    Ok(())
}

async fn current_repo_head_short() -> Option<String> {
    let root = find_workspace_root()?;
    let repo_dir = root.join("code");
    let mut cmd = tokio::process::Command::new("git");
    cmd.args(["-C"])
        .arg(&repo_dir)
        .args(["rev-parse", "--short", "HEAD"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().await.ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

async fn read_installed_modrinth_info() -> (Option<String>, Option<String>) {
    #[cfg(windows)]
    {
        let script = r#"
$exeCandidates = @(
    (Join-Path $env:LOCALAPPDATA 'Modrinth App\Modrinth App.exe'),
    (Join-Path $env:ProgramFiles 'Modrinth App\Modrinth App.exe'),
    (Join-Path ${env:ProgramFiles(x86)} 'Modrinth App\Modrinth App.exe')
) | Where-Object { $_ }
foreach ($c in $exeCandidates) {
    if (Test-Path -LiteralPath $c) {
        $vi = (Get-Item -LiteralPath $c).VersionInfo
        $v = if ($vi.ProductVersion) { $vi.ProductVersion } else { $vi.FileVersion }
        if ($v) {
            Write-Output ($v.Trim() + "`n" + $c)
            exit 0
        }
    }
}
foreach ($rp in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*')) {
    $e = Get-ItemProperty $rp -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like '*Modrinth*' -and $_.DisplayVersion } | Select-Object -First 1
    if ($e) {
        $loc = if ($e.InstallLocation) { $e.InstallLocation.Trim('"') } else { '' }
        Write-Output ($e.DisplayVersion.ToString().Trim() + "`n" + $loc)
        exit 0
    }
}
"#;
        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW);

        if let Ok(output) = cmd.output().await
            && output.status.success()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            let mut lines = text.lines();
            let ver = lines
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let path = lines
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            return (ver, path);
        }
    }
    (None, None)
}

async fn fetch_online_modrinth_release() -> Option<OnlineModrinthRelease> {
    let response = REQWEST_CLIENT
        .get(MODRINTH_UPDATES_URL)
        .timeout(Duration::from_secs(8))
        .header("User-Agent", crate::launcher_user_agent())
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.json::<OnlineModrinthRelease>().await.ok()
}

async fn is_background_task_installed() -> bool {
    #[cfg(windows)]
    {
        let mut cmd = tokio::process::Command::new("schtasks");
        cmd.args(["/Query", "/TN", SCHEDULED_TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW);
        if let Ok(status) = cmd.status().await {
            return status.success();
        }
    }
    false
}

async fn is_sync_lock_active() -> bool {
    let Ok(path) = lock_file_path() else {
        return false;
    };
    let Ok(meta) = tokio::fs::metadata(&path).await else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    modified
        .elapsed()
        .is_ok_and(|elapsed| elapsed < Duration::from_secs(45 * 60))
}

fn max_version(a: Option<&str>, b: Option<&str>) -> Option<String> {
    match (a.filter(|s| !s.trim().is_empty()), b.filter(|s| !s.trim().is_empty())) {
        (Some(va), Some(vb)) => {
            if compare_semver(va, vb) == Ordering::Less {
                Some(vb.to_string())
            } else {
                Some(va.to_string())
            }
        }
        (Some(va), None) => Some(va.to_string()),
        (None, Some(vb)) => Some(vb.to_string()),
        (None, None) => None,
    }
}

fn build_status(
    state: PersistedSyncState,
    background_task_installed: bool,
    pending_binary_ready: bool,
) -> ModrinthSyncStatus {
    let latest_modrinth_version = max_version(
        state.installed_modrinth_version.as_deref(),
        state.online_modrinth_version.as_deref(),
    );

    let update_available = match (
        latest_modrinth_version.as_deref(),
        state.synced_modrinth_version.as_deref(),
    ) {
        (Some(latest), Some(synced)) => compare_semver(latest, synced) == Ordering::Greater,
        (Some(_), None) => true,
        (None, _) => false,
    };

    ModrinthSyncStatus {
        auto_sync_enabled: state.auto_sync_enabled,
        background_task_installed,
        status: state.status,
        synced_modrinth_version: state.synced_modrinth_version,
        synced_upstream_commit: state.synced_upstream_commit,
        installed_modrinth_version: state.installed_modrinth_version,
        installed_modrinth_path: state.installed_modrinth_path,
        online_modrinth_version: state.online_modrinth_version,
        online_pub_date: state.online_pub_date,
        online_notes: state.online_notes,
        latest_modrinth_version,
        target_version: state.target_version,
        pending_upstream_commit: state.pending_upstream_commit,
        pending_binary_ready,
        update_available,
        conflict_files: state.conflict_files,
        message: state.message,
        last_checked_at: state.last_checked_at,
        last_sync_at: state.last_sync_at,
    }
}

pub async fn get_modrinth_update_sync_status(
    check_online: bool,
) -> crate::Result<ModrinthSyncStatus> {
    let mut state = load_state().await;

    let (installed_ver, installed_path) = read_installed_modrinth_info().await;
    if installed_ver.is_some() {
        state.installed_modrinth_version = installed_ver;
    }
    if installed_path.is_some() {
        state.installed_modrinth_path = installed_path;
    }

    if state.synced_upstream_commit.is_none() {
        state.synced_upstream_commit = current_repo_head_short().await;
    }

    if check_online {
        if let Some(release) = fetch_online_modrinth_release().await {
            if let Some(ver) = release.version.filter(|s| !s.trim().is_empty()) {
                state.online_modrinth_version = Some(ver);
            }
            if release.pub_date.is_some() {
                state.online_pub_date = release.pub_date;
            }
            if release.notes.is_some() {
                state.online_notes = release.notes;
            }
        }
        state.last_checked_at = Some(chrono::Utc::now().to_rfc3339());
    }

    let pending_binary_ready = state
        .pending_binary_path
        .as_deref()
        .map(Path::new)
        .is_some_and(Path::is_file);

    if state.status == "syncing" && !is_sync_lock_active().await && !pending_binary_ready {
        state.status = "up_to_date".to_string();
    }

    let latest = max_version(
        state.installed_modrinth_version.as_deref(),
        state.online_modrinth_version.as_deref(),
    );
    let newer_than_synced = match (latest.as_deref(), state.synced_modrinth_version.as_deref()) {
        (Some(l), Some(s)) => compare_semver(l, s) == Ordering::Greater,
        (Some(_), None) => true,
        (None, _) => false,
    };

    if pending_binary_ready {
        state.status = "ready_to_restart".to_string();
    } else if state.status != "syncing" && state.status != "conflict" && state.status != "error" {
        if newer_than_synced {
            state.status = "update_available".to_string();
            if let Some(ref l) = latest {
                state.target_version = Some(l.clone());
                state.message = Some(format!("Доступно обновление Modrinth App v{l}"));
            }
        } else {
            state.status = "up_to_date".to_string();
            state.conflict_files.clear();
        }
    }

    let _ = save_state(&state).await;
    let bg_installed = is_background_task_installed().await;

    Ok(build_status(state, bg_installed, pending_binary_ready))
}

pub async fn start_modrinth_update_sync(force: bool) -> crate::Result<ModrinthSyncStatus> {
    let script = sync_script_path()?;
    let mut state = load_state().await;

    if state.status == "syncing" && is_sync_lock_active().await {
        let pending_ready = state
            .pending_binary_path
            .as_deref()
            .map(Path::new)
            .is_some_and(Path::is_file);
        let bg_installed = is_background_task_installed().await;
        return Ok(build_status(state, bg_installed, pending_ready));
    }

    let (installed_ver, installed_path) = read_installed_modrinth_info().await;
    if installed_ver.is_some() {
        state.installed_modrinth_version = installed_ver;
    }
    if installed_path.is_some() {
        state.installed_modrinth_path = installed_path;
    }
    if let Some(release) = fetch_online_modrinth_release().await
        && let Some(ver) = release.version.filter(|s| !s.trim().is_empty())
    {
        state.online_modrinth_version = Some(ver);
    }

    let latest = max_version(
        state.installed_modrinth_version.as_deref(),
        state.online_modrinth_version.as_deref(),
    );

    state.status = "syncing".to_string();
    state.conflict_files.clear();
    if let Some(ref ver) = latest {
        state.target_version = Some(ver.clone());
    }
    state.message = Some(
        "Запускаем изолированную синхронизацию и сборку обновления Mylaris Launcher..."
            .to_string(),
    );
    save_state(&state).await?;

    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script);
        if force {
            cmd.arg("-Force");
        }
        cmd.arg("-Quiet");
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| {
            ErrorKind::InputError(format!("Не удалось запустить скрипт синхронизации: {e}"))
        })?;
    }

    #[cfg(not(windows))]
    {
        let _ = (script, force);
        return Err(ErrorKind::InputError(
            "Автосинхронизация через PowerShell поддерживается только на Windows.".to_string(),
        )
        .into());
    }

    let bg_installed = is_background_task_installed().await;
    Ok(build_status(state, bg_installed, false))
}

pub async fn set_modrinth_auto_sync(enabled: bool) -> crate::Result<ModrinthSyncStatus> {
    #[cfg(windows)]
    {
        let script = sync_script_path()?;
        let script_str = script.to_string_lossy().to_string();
        if enabled {
            let ps = r#"
$taskName = 'MylarisModrinthUpdateSync'
$scriptPath = $env:MYLARIS_SYNC_SCRIPT
$arg = "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$scriptPath`" -Quiet"
$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $arg
$logonUser = if ($env:USERDOMAIN) { "$env:USERDOMAIN\$env:USERNAME" } else { $env:USERNAME }
$t1 = New-ScheduledTaskTrigger -AtLogOn -User $logonUser
$t2 = New-ScheduledTaskTrigger -Once -At ([DateTime]::Now.AddMinutes(2)) -RepetitionInterval (New-TimeSpan -Minutes 30)
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -ExecutionTimeLimit (New-TimeSpan -Hours 1) -Hidden
Register-ScheduledTask -TaskName $taskName -Action $action -Trigger @($t1, $t2) -Settings $settings -Description 'Synchronizes upstream Modrinth App updates into Mylaris Launcher' -Force | Out-Null
"#;
            let mut cmd = tokio::process::Command::new("powershell");
            cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps])
                .env("MYLARIS_SYNC_SCRIPT", &script_str)
                .creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output().await.map_err(|e| {
                ErrorKind::InputError(format!("Не удалось настроить задачу Windows: {e}"))
            })?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(ErrorKind::InputError(format!(
                    "Не удалось создать задачу автосинхронизации Windows: {err}"
                ))
                .into());
            }
        } else {
            let mut cmd = tokio::process::Command::new("schtasks");
            cmd.args(["/Delete", "/TN", SCHEDULED_TASK_NAME, "/F"])
                .creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output().await;
        }
    }

    let mut state = load_state().await;
    state.auto_sync_enabled = enabled;
    save_state(&state).await?;

    get_modrinth_update_sync_status(false).await
}

pub async fn apply_pending_modrinth_update() -> crate::Result<()> {
    let state = load_state().await;
    let pending_path = state.pending_binary_path.ok_or_else(|| {
        ErrorKind::InputError("Подготовленный файл обновления не найден.".to_string())
    })?;
    if !Path::new(&pending_path).is_file() {
        return Err(ErrorKind::InputError(
            "Подготовленный файл обновления отсутствует на диске.".to_string(),
        )
        .into());
    }

    let target_exe = std::env::current_exe().map_err(|e| {
        ErrorKind::InputError(format!("Не удалось определить путь к текущему процессу: {e}"))
    })?;
    let apply_script = apply_script_path()?;
    let state_file = state_file_path()?;

    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&apply_script)
        .args(["-ParentPid", &std::process::id().to_string(), "-TargetExe"])
        .arg(&target_exe)
        .arg("-PendingExe")
        .arg(&pending_path)
        .arg("-StateFile")
        .arg(&state_file);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| {
            ErrorKind::InputError(format!("Не удалось запустить скрипт применения обновления: {e}"))
        })?;
    }

    #[cfg(not(windows))]
    {
        let _ = (apply_script, state_file, target_exe, pending_path);
        return Err(ErrorKind::InputError(
            "Применение обновления через PowerShell поддерживается только на Windows.".to_string(),
        )
        .into());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_semver_orders_versions_correctly() {
        assert_eq!(compare_semver("0.24.0", "0.23.1"), Ordering::Greater);
        assert_eq!(compare_semver("v0.24.0", "0.24.0"), Ordering::Equal);
        assert_eq!(compare_semver("0.24.1", "0.24.0"), Ordering::Greater);
        assert_eq!(compare_semver("0.9.5", "0.10.0"), Ordering::Less);
        assert_eq!(compare_semver("1.0.0-beta.1", "0.24.9"), Ordering::Greater);
    }

    #[test]
    fn persisted_state_roundtrip_and_default() {
        let def = PersistedSyncState::default();
        assert!(def.auto_sync_enabled);
        assert_eq!(def.status, "up_to_date");

        let json = serde_json::to_string(&def).unwrap();
        let back: PersistedSyncState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.auto_sync_enabled, def.auto_sync_enabled);
        assert_eq!(back.status, "up_to_date");

        let partial = r#"{"syncedModrinthVersion":"0.24.0","autoSyncEnabled":false}"#;
        let parsed: PersistedSyncState = serde_json::from_str(partial).unwrap();
        assert!(!parsed.auto_sync_enabled);
        assert_eq!(parsed.synced_modrinth_version.as_deref(), Some("0.24.0"));
        assert!(parsed.conflict_files.is_empty());
    }
}
