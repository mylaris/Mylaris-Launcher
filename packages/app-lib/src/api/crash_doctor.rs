//! Local Crash Doctor analyzer inspired by Crash Assistant.
//!
//! Collects diagnostic files (`crash-reports/*.txt`, `hs_err_pid*.log`,
//! `latest.log`, and launcher stderr), diffs active mods against the previous
//! launch snapshot, detects common failure signatures (OOM, GPU/native drivers,
//! integrated GPU warnings, Java version mismatches, dependency/duplicate mod
//! errors, and Mixin/suspected culprit mods), and supports manual redacted
//! upload to `mclo.gs`.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use sysinfo::{MemoryRefreshKind, RefreshKind};

use crate::prelude::Credentials;
use crate::util::fetch::INSECURE_REQWEST_CLIENT;
use crate::util::redactions::CensoredString;
use crate::{ErrorKind, State};

const MAX_TAIL_BYTES: usize = 512 * 1024;
const MAX_EXCERPT_LINES: usize = 60;
const MAX_MCLOGS_CHARS: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CrashSeverity {
    Critical,
    Warning,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CrashAction {
    DisableMod {
        #[serde(rename = "filePath")]
        file_path: String,
        #[serde(rename = "fileName")]
        file_name: String,
    },
    IncreaseRam {
        #[serde(rename = "currentMb")]
        current_mb: u32,
        #[serde(rename = "recommendedMb")]
        recommended_mb: u32,
    },
    OpenLogFile {
        path: String,
        label: String,
    },
    OpenInstanceSettings {
        tab: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashFinding {
    pub id: String,
    pub severity: CrashSeverity,
    pub category: String,
    pub title: String,
    pub description: String,
    pub evidence: Option<String>,
    pub culprit_mods: Vec<String>,
    pub actions: Vec<CrashAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModDiffEntry {
    pub file_name: String,
    pub rel_path: String,
    /// One of `"added"`, `"updated"`, or `"removed"`.
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashLogArtifact {
    /// One of `"crash_report"`, `"hs_err"`, `"latest_log"`, or `"launcher_log"`.
    pub kind: String,
    pub file_name: String,
    pub full_path: String,
    pub modified_secs: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReportAnalysis {
    pub instance_id: String,
    pub instance_name: String,
    pub exit_code: Option<i32>,
    pub analyzed_at: u64,
    pub summary: String,
    pub findings: Vec<CrashFinding>,
    pub mod_diff: Vec<ModDiffEntry>,
    pub artifacts: Vec<CrashLogArtifact>,
    pub current_memory_mb: u32,
    pub system_total_memory_mb: u32,
    pub primary_log_excerpt: Option<CensoredString>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MclogsUploadResult {
    pub id: String,
    pub url: String,
    pub raw_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledMod {
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_secs: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ModSnapshotFile {
    #[serde(default)]
    previous: Vec<InstalledMod>,
    #[serde(default)]
    current: Vec<InstalledMod>,
}

#[derive(Debug, Deserialize)]
struct MclogsApiResponse {
    success: bool,
    id: Option<String>,
    url: Option<String>,
    raw: Option<String>,
    error: Option<String>,
}

fn unix_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn now_secs() -> u64 {
    unix_secs(SystemTime::now())
}

fn sanitize_snapshot_key(instance_id: &str) -> String {
    instance_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn snapshot_file_path(state: &State, instance_id: &str) -> PathBuf {
    state
        .directories
        .caches_dir()
        .join("crash_doctor")
        .join(format!("{}.json", sanitize_snapshot_key(instance_id)))
}

fn scan_installed_mods_sync(instance_dir: &Path) -> Vec<InstalledMod> {
    let mods_dir = instance_dir.join("mods");
    let Ok(entries) = std::fs::read_dir(&mods_dir) else {
        return Vec::new();
    };

    let mut mods = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if !file_name.to_ascii_lowercase().ends_with(".jar") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified_secs = meta.modified().map(unix_secs).unwrap_or(0);
        mods.push(InstalledMod {
            file_name,
            size_bytes: meta.len(),
            modified_secs,
        });
    }
    mods.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    mods
}

pub fn compute_mod_diff(
    previous: &[InstalledMod],
    current: &[InstalledMod],
) -> Vec<ModDiffEntry> {
    if previous.is_empty() {
        return Vec::new();
    }

    let prev_map: BTreeMap<&str, &InstalledMod> = previous
        .iter()
        .map(|m| (m.file_name.as_str(), m))
        .collect();
    let curr_map: BTreeMap<&str, &InstalledMod> = current
        .iter()
        .map(|m| (m.file_name.as_str(), m))
        .collect();

    let mut diff = Vec::new();

    for (name, curr) in &curr_map {
        match prev_map.get(name) {
            None => diff.push(ModDiffEntry {
                file_name: (*name).to_string(),
                rel_path: format!("mods/{name}"),
                status: "added".to_string(),
            }),
            Some(prev)
                if prev.size_bytes != curr.size_bytes
                    || prev.modified_secs != curr.modified_secs =>
            {
                diff.push(ModDiffEntry {
                    file_name: (*name).to_string(),
                    rel_path: format!("mods/{name}"),
                    status: "updated".to_string(),
                });
            }
            Some(_) => {}
        }
    }

    for name in prev_map.keys() {
        if !curr_map.contains_key(name) {
            diff.push(ModDiffEntry {
                file_name: (*name).to_string(),
                rel_path: format!("mods/{name}"),
                status: "removed".to_string(),
            });
        }
    }

    diff
}

/// Captures the active `mods/*.jar` snapshot at instance launch so Crash Doctor
/// can highlight newly added, updated, or removed mods if the game crashes.
pub async fn record_launch_mod_snapshot(
    instance_id: &str,
    instance_dir: &Path,
) {
    let Ok(state) = State::get().await else {
        return;
    };

    let snapshot_path = snapshot_file_path(&state, instance_id);
    let mods = scan_installed_mods_sync(instance_dir);

    let previous = if let Ok(raw) = tokio::fs::read_to_string(&snapshot_path).await {
        serde_json::from_str::<ModSnapshotFile>(&raw)
            .map(|parsed| parsed.current)
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let updated = ModSnapshotFile {
        previous,
        current: mods,
    };

    if let Some(parent) = snapshot_path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    if let Ok(json) = serde_json::to_vec(&updated) {
        let _ = tokio::fs::write(&snapshot_path, json).await;
    }
}

async fn load_mod_diff(state: &State, instance_id: &str) -> Vec<ModDiffEntry> {
    let snapshot_path = snapshot_file_path(state, instance_id);
    let Ok(raw) = tokio::fs::read_to_string(&snapshot_path).await else {
        return Vec::new();
    };
    let Ok(snapshot) = serde_json::from_str::<ModSnapshotFile>(&raw) else {
        return Vec::new();
    };
    compute_mod_diff(&snapshot.previous, &snapshot.current)
}

fn read_file_tail_sync(path: &Path, max_bytes: usize) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let max_u64 = max_bytes as u64;
    if len > max_u64 {
        file.seek(SeekFrom::Start(len - max_u64)).ok()?;
    }
    let mut buf = Vec::with_capacity(len.min(max_u64) as usize);
    file.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn collect_artifacts_sync(instance_dir: &Path) -> Vec<CrashLogArtifact> {
    let mut artifacts = Vec::new();

    // Newest crash report from crash-reports/
    let crash_dir = instance_dir.join("crash-reports");
    if let Ok(entries) = std::fs::read_dir(&crash_dir) {
        let mut reports: Vec<CrashLogArtifact> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_file() {
                    return None;
                }
                let file_name = entry.file_name().to_string_lossy().into_owned();
                if !file_name.to_ascii_lowercase().ends_with(".txt") {
                    return None;
                }
                let meta = entry.metadata().ok()?;
                Some(CrashLogArtifact {
                    kind: "crash_report".to_string(),
                    file_name,
                    full_path: path.to_string_lossy().into_owned(),
                    modified_secs: meta.modified().map(unix_secs).unwrap_or(0),
                    size_bytes: meta.len(),
                })
            })
            .collect();
        reports.sort_by(|a, b| b.modified_secs.cmp(&a.modified_secs));
        if let Some(latest) = reports.into_iter().next() {
            artifacts.push(latest);
        }
    }

    // Newest JVM native crash log hs_err_pid*.log
    if let Ok(entries) = std::fs::read_dir(instance_dir) {
        let mut hs_errs: Vec<CrashLogArtifact> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if !path.is_file() {
                    return None;
                }
                let file_name = entry.file_name().to_string_lossy().into_owned();
                let lower = file_name.to_ascii_lowercase();
                if !(lower.starts_with("hs_err_pid") && lower.ends_with(".log")) {
                    return None;
                }
                let meta = entry.metadata().ok()?;
                Some(CrashLogArtifact {
                    kind: "hs_err".to_string(),
                    file_name,
                    full_path: path.to_string_lossy().into_owned(),
                    modified_secs: meta.modified().map(unix_secs).unwrap_or(0),
                    size_bytes: meta.len(),
                })
            })
            .collect();
        hs_errs.sort_by(|a, b| b.modified_secs.cmp(&a.modified_secs));
        if let Some(latest) = hs_errs.into_iter().next() {
            artifacts.push(latest);
        }
    }

    // logs/latest.log
    let latest_log = instance_dir.join("logs").join("latest.log");
    if let Ok(meta) = std::fs::metadata(&latest_log)
        && meta.is_file()
    {
        artifacts.push(CrashLogArtifact {
            kind: "latest_log".to_string(),
            file_name: "latest.log".to_string(),
            full_path: latest_log.to_string_lossy().into_owned(),
            modified_secs: meta.modified().map(unix_secs).unwrap_or(0),
            size_bytes: meta.len(),
        });
    }

    // logs/launcher_log.txt
    let launcher_log = instance_dir.join("logs").join("launcher_log.txt");
    if let Ok(meta) = std::fs::metadata(&launcher_log)
        && meta.is_file()
    {
        artifacts.push(CrashLogArtifact {
            kind: "launcher_log".to_string(),
            file_name: "launcher_log.txt".to_string(),
            full_path: launcher_log.to_string_lossy().into_owned(),
            modified_secs: meta.modified().map(unix_secs).unwrap_or(0),
            size_bytes: meta.len(),
        });
    }

    artifacts
}

fn find_matching_line<'a>(text: &'a str, needle: &str) -> Option<String> {
    let needle_lower = needle.to_ascii_lowercase();
    text.lines()
        .find(|line| line.to_ascii_lowercase().contains(&needle_lower))
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.len() > 260 {
                format!("{}...", &trimmed[..260])
            } else {
                trimmed.to_string()
            }
        })
}

fn recommended_memory_mb(current_mb: u32, system_total_mb: u32) -> Option<u32> {
    if system_total_mb == 0 {
        return None;
    }
    let cap = (system_total_mb.saturating_mul(65) / 100) / 512 * 512;
    let target = current_mb.saturating_add(2048).min(cap);
    let rounded = (target / 512) * 512;
    if rounded > current_mb {
        Some(rounded)
    } else {
        None
    }
}

fn java_major_from_class_version(class_version: u32) -> Option<u32> {
    class_version.checked_sub(44)
}

fn normalize_mod_token(input: &str) -> String {
    input
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

fn match_tokens_to_mods(
    tokens: &[String],
    installed_mods: &[InstalledMod],
    mod_diff: &[ModDiffEntry],
) -> Vec<String> {
    let changed_names: HashSet<&str> = mod_diff
        .iter()
        .filter(|d| d.status == "added" || d.status == "updated")
        .map(|d| d.file_name.as_str())
        .collect();

    let mut matched = Vec::new();
    let mut seen = HashSet::new();

    for token in tokens {
        let norm_token = normalize_mod_token(token);
        if norm_token.len() < 3 {
            continue;
        }
        // Skip generic identifiers that cause false positives.
        if matches!(
            norm_token.as_str(),
            "minecraft" | "java" | "fabric" | "fabricloader" | "forge" | "neoforge" | "mixin" | "mods" | "mod" | "client" | "server"
        ) {
            continue;
        }
        for installed in installed_mods {
            let norm_file = normalize_mod_token(&installed.file_name);
            if norm_file.contains(&norm_token) && seen.insert(installed.file_name.clone()) {
                matched.push(installed.file_name.clone());
            }
        }
    }

    // Prioritize mods that were recently added or updated.
    matched.sort_by_key(|name| (!changed_names.contains(name.as_str()), name.clone()));
    matched.truncate(8);
    matched
}

fn extract_suspected_tokens(text: &str) -> Vec<String> {
    static SUSPECTED_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:Suspected Mods?|Blaming(?:\s+mod)?|Mod\s+causing\s+error)\s*:\s*(.+)")
            .expect("valid regex")
    });
    static JAR_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"([A-Za-z0-9._+-]+\.jar)").expect("valid regex")
    });
    static MIXIN_MOD_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:from mod|in mod|mod\s+'?)([a-z0-9][a-z0-9_-]{2,40})")
            .expect("valid regex")
    });
    static MIXIN_FILE_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)([a-z0-9_-]{3,40})\.mixins?\.json").expect("valid regex")
    });

    let mut tokens = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |raw: &str| {
        let trimmed = raw.trim().trim_matches(|c: char| {
            matches!(c, '"' | '\'' | '(' | ')' | '[' | ']' | ',' | ';')
        });
        if trimmed.len() >= 3 && seen.insert(trimmed.to_ascii_lowercase()) {
            tokens.push(trimmed.to_string());
        }
    };

    for cap in SUSPECTED_RE.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            for part in m.as_str().split([',', ';']) {
                let candidate = part
                    .split('(')
                    .next()
                    .unwrap_or("")
                    .trim();
                push(candidate);
            }
        }
    }

    for cap in JAR_RE.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            push(m.as_str());
        }
    }

    for cap in MIXIN_MOD_RE.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            push(m.as_str());
        }
    }

    for cap in MIXIN_FILE_RE.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            push(m.as_str());
        }
    }

    tokens
}

/// Pure, deterministic crash signature analyzer.
pub fn analyze_crash_text(
    combined_text: &str,
    exit_code: Option<i32>,
    installed_mods: &[InstalledMod],
    mod_diff: &[ModDiffEntry],
    current_memory_mb: u32,
    system_total_memory_mb: u32,
) -> Vec<CrashFinding> {
    let lower = combined_text.to_ascii_lowercase();
    let mut findings = Vec::new();

    // 1. Out of Memory / Heap / Native memory exhaustion
    let is_oom = lower.contains("java.lang.outofmemoryerror")
        || lower.contains("insufficient memory for the java runtime environment")
        || lower.contains("direct buffer memory")
        || lower.contains("metaspace") && lower.contains("outofmemory")
        || exit_code == Some(-805_306_369);

    if is_oom {
        let mut actions = Vec::new();
        let rec_text = if let Some(recommended_mb) =
            recommended_memory_mb(current_memory_mb, system_total_memory_mb)
        {
            actions.push(CrashAction::IncreaseRam {
                current_mb: current_memory_mb,
                recommended_mb,
            });
            format!(
                "Increase allocated RAM from {current_memory_mb} MB to {recommended_mb} MB."
            )
        } else {
            "Close background programs or reduce render distance / shader quality.".to_string()
        };

        let evidence = find_matching_line(combined_text, "OutOfMemoryError")
            .or_else(|| find_matching_line(combined_text, "Insufficient memory"))
            .or_else(|| {
                (exit_code == Some(-805_306_369))
                    .then(|| "Process exited with code -805306369 (out of memory)".to_string())
            });

        findings.push(CrashFinding {
            id: "oom".to_string(),
            severity: CrashSeverity::Critical,
            category: "memory".to_string(),
            title: "Out of memory (RAM)".to_string(),
            description: format!(
                "Minecraft or the JVM ran out of available memory. {rec_text}"
            ),
            evidence,
            culprit_mods: Vec::new(),
            actions,
        });
    }

    // 2. GPU / Driver / Native crash
    let gpu_driver = if lower.contains("nvoglv64.dll") || lower.contains("nvoglv32.dll") {
        Some("NVIDIA OpenGL driver (nvoglv64.dll)")
    } else if lower.contains("atio6axx.dll") || lower.contains("amdxc64.dll") {
        Some("AMD graphics driver (atio6axx.dll / amdxc64.dll)")
    } else if lower.contains("igxelpicd64.dll") || lower.contains("ig75icd64.dll") {
        Some("Intel graphics driver (igxelpicd64.dll)")
    } else {
        None
    };

    let is_graphics_crash = gpu_driver.is_some()
        || lower.contains("glfw error")
        || lower.contains("pixel format not accelerated")
        || lower.contains("exception_access_violation")
        || matches!(exit_code, Some(-1_073_740_791) | Some(-1_073_741_819));

    if is_graphics_crash {
        let title = if let Some(driver) = gpu_driver {
            format!("Graphics driver crash: {driver}")
        } else if lower.contains("glfw error") || lower.contains("pixel format not accelerated") {
            "OpenGL / GLFW initialization failed".to_string()
        } else {
            "Native JVM access violation".to_string()
        };

        let evidence = gpu_driver
            .and_then(|d| {
                let dll = d.split('(').nth(1).unwrap_or(d).trim_end_matches(')');
                let first_dll = dll.split('/').next().unwrap_or(dll).trim();
                find_matching_line(combined_text, first_dll)
            })
            .or_else(|| find_matching_line(combined_text, "EXCEPTION_ACCESS_VIOLATION"))
            .or_else(|| find_matching_line(combined_text, "GLFW error"))
            .or_else(|| find_matching_line(combined_text, "Pixel format not accelerated"));

        findings.push(CrashFinding {
            id: "graphics_native".to_string(),
            severity: CrashSeverity::Critical,
            category: "graphics".to_string(),
            title,
            description: "The game crashed inside a graphics driver or native library. Update your GPU drivers, disable overlays, or test without shaders.".to_string(),
            evidence,
            culprit_mods: Vec::new(),
            actions: vec![CrashAction::OpenInstanceSettings {
                tab: "java".to_string(),
            }],
        });
    }

    // 3. Integrated GPU warning (paired with graphics or memory issues)
    if (is_graphics_crash || is_oom)
        && (lower.contains("intel(r) uhd graphics")
            || lower.contains("intel(r) hd graphics")
            || lower.contains("intel(r) iris")
            || lower.contains("amd radeon(tm) graphics"))
    {
        let evidence = find_matching_line(combined_text, "Intel(R)")
            .or_else(|| find_matching_line(combined_text, "AMD Radeon(TM) Graphics"));
        findings.push(CrashFinding {
            id: "integrated_gpu".to_string(),
            severity: CrashSeverity::Warning,
            category: "graphics".to_string(),
            title: "Integrated GPU detected".to_string(),
            description: "Minecraft appears to be running on an integrated GPU. If your system has a dedicated graphics card, assign javaw.exe to High Performance in Windows Graphics Settings.".to_string(),
            evidence,
            culprit_mods: Vec::new(),
            actions: Vec::new(),
        });
    }

    // 4. Java version mismatch
    static CLASS_VER_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)class file version (\d+)").expect("valid regex")
    });
    if lower.contains("unsupportedclassversionerror") || lower.contains("incompatible java version")
    {
        let required_java = CLASS_VER_RE
            .captures(combined_text)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<u32>().ok())
            .and_then(java_major_from_class_version);

        let desc = if let Some(java_ver) = required_java {
            format!("A mod or loader requires Java {java_ver} (or newer). Select a compatible Java installation in Instance Settings.")
        } else {
            "The selected Java version is incompatible with this Minecraft version or mod set. Change it in Instance Settings.".to_string()
        };

        findings.push(CrashFinding {
            id: "java_version".to_string(),
            severity: CrashSeverity::Critical,
            category: "java".to_string(),
            title: "Incompatible Java version".to_string(),
            description: desc,
            evidence: find_matching_line(combined_text, "UnsupportedClassVersionError")
                .or_else(|| find_matching_line(combined_text, "Incompatible Java version")),
            culprit_mods: Vec::new(),
            actions: vec![CrashAction::OpenInstanceSettings {
                tab: "java".to_string(),
            }],
        });
    }

    // 5. Missing/incompatible dependencies or duplicate mods
    let is_dep_error = lower.contains("incompatible mods found")
        || lower.contains("requires version")
        || lower.contains("duplicate mod")
        || lower.contains("missing or unsupported mandatory dependencies")
        || lower.contains("mod loading has failed")
        || lower.contains("needs language provider");

    if is_dep_error {
        let evidence = find_matching_line(combined_text, "Incompatible mods found")
            .or_else(|| find_matching_line(combined_text, "Duplicate mod"))
            .or_else(|| {
                find_matching_line(
                    combined_text,
                    "Missing or unsupported mandatory dependencies",
                )
            })
            .or_else(|| find_matching_line(combined_text, "needs language provider"))
            .or_else(|| find_matching_line(combined_text, "requires version"));

        let tokens = extract_suspected_tokens(combined_text);
        let culprits = match_tokens_to_mods(&tokens, installed_mods, mod_diff);
        let actions = culprits
            .iter()
            .take(3)
            .map(|file_name| CrashAction::DisableMod {
                file_path: format!("mods/{file_name}"),
                file_name: file_name.clone(),
            })
            .collect();

        findings.push(CrashFinding {
            id: "dependencies".to_string(),
            severity: CrashSeverity::Critical,
            category: "mods".to_string(),
            title: "Missing, incompatible, or duplicate mods".to_string(),
            description: "Mod loader reported a dependency conflict, duplicate mod ID, or missing requirement. Check the evidence below and update or disable conflicting mods.".to_string(),
            evidence,
            culprit_mods: culprits,
            actions,
        });
    }

    // 6. Mixin / suspected culprit mod detection
    let has_mixin_error = lower.contains("mixinapplyerror")
        || lower.contains("mixintransformererror")
        || lower.contains("suspected mods:")
        || lower.contains("blaming:");

    if has_mixin_error {
        let tokens = extract_suspected_tokens(combined_text);
        let culprits = match_tokens_to_mods(&tokens, installed_mods, mod_diff);
        let actions: Vec<CrashAction> = culprits
            .iter()
            .take(4)
            .map(|file_name| CrashAction::DisableMod {
                file_path: format!("mods/{file_name}"),
                file_name: file_name.clone(),
            })
            .collect();

        findings.push(CrashFinding {
            id: "culprit_mod".to_string(),
            severity: CrashSeverity::Critical,
            category: "mods".to_string(),
            title: if culprits.is_empty() {
                "Mod Mixin or loading error".to_string()
            } else {
                format!("Suspected mod conflict ({})", culprits.len())
            },
            description: if culprits.is_empty() {
                "A Mixin injection or mod initialization failed. Review recently changed mods or upload the log for deeper inspection.".to_string()
            } else {
                "The crash log points to the mod files below. You can disable a suspected mod directly and try launching again.".to_string()
            },
            evidence: find_matching_line(combined_text, "Suspected Mods")
                .or_else(|| find_matching_line(combined_text, "MixinApplyError"))
                .or_else(|| find_matching_line(combined_text, "MixinTransformerError"))
                .or_else(|| find_matching_line(combined_text, "Blaming:")),
            culprit_mods: culprits,
            actions,
        });
    }

    // 7. Highlight recently added/updated mods when no specific culprit was found
    if findings.is_empty() {
        let recent: Vec<String> = mod_diff
            .iter()
            .filter(|d| d.status == "added" || d.status == "updated")
            .map(|d| d.file_name.clone())
            .take(5)
            .collect();

        if !recent.is_empty() {
            let actions = recent
                .iter()
                .take(3)
                .map(|file_name| CrashAction::DisableMod {
                    file_path: format!("mods/{file_name}"),
                    file_name: file_name.clone(),
                })
                .collect();

            findings.push(CrashFinding {
                id: "recent_mods".to_string(),
                severity: CrashSeverity::Warning,
                category: "mods".to_string(),
                title: "No known crash signature matched".to_string(),
                description: "These mods were added or updated since the previous launch and are worth testing first.".to_string(),
                evidence: None,
                culprit_mods: recent,
                actions,
            });
        } else {
            findings.push(CrashFinding {
                id: "unknown".to_string(),
                severity: CrashSeverity::Info,
                category: "general".to_string(),
                title: "Unknown crash cause".to_string(),
                description: "No built-in crash rule matched the available logs. Open the full crash report or upload a redacted log to mclo.gs to share with support.".to_string(),
                evidence: exit_code.map(|c| format!("Exit code: {c}")),
                culprit_mods: Vec::new(),
                actions: Vec::new(),
            });
        }
    }

    findings
}

fn build_excerpt(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(MAX_EXCERPT_LINES);
    lines[start..].join("\n")
}

fn read_combined_logs(artifacts: &[CrashLogArtifact]) -> (String, Option<String>) {
    let mut combined = String::new();
    let mut primary_excerpt = None;

    for artifact in artifacts {
        if let Some(content) = read_file_tail_sync(Path::new(&artifact.full_path), MAX_TAIL_BYTES) {
            if primary_excerpt.is_none()
                && (artifact.kind == "crash_report"
                    || artifact.kind == "hs_err"
                    || artifact.kind == "latest_log")
            {
                primary_excerpt = Some(build_excerpt(&content));
            }
            combined.push_str(&format!("\n===== {} ({}) =====\n", artifact.file_name, artifact.kind));
            combined.push_str(&content);
            combined.push('\n');
        }
    }

    (combined, primary_excerpt)
}

fn total_system_memory_mb() -> u32 {
    let bytes = sysinfo::System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    )
    .total_memory();
    (bytes / (1024 * 1024)) as u32
}

/// Analyzes crash reports, JVM `hs_err` logs, `latest.log`, and mod list diffs
/// for the given instance.
#[tracing::instrument]
pub async fn analyze_instance_crash(
    instance_id: &str,
    exit_code: Option<i32>,
) -> crate::Result<CrashReportAnalysis> {
    let state = State::get().await?;
    let meta = crate::api::instance::get(instance_id)
        .await?
        .ok_or_else(|| ErrorKind::InputError(format!("unknown instance id {instance_id}")))?;

    let settings = crate::state::Settings::get(&state.pool).await?;
    let current_memory_mb = meta
        .launch_overrides
        .memory
        .map_or(settings.memory.maximum, |m| m.maximum);
    let system_total_memory_mb = total_system_memory_mb();

    let instance_dir = state.directories.instances_dir().join(&meta.instance.path);
    let artifacts = collect_artifacts_sync(&instance_dir);
    let installed_mods = scan_installed_mods_sync(&instance_dir);
    let mod_diff = load_mod_diff(&state, instance_id).await;
    let (combined_text, raw_excerpt) = read_combined_logs(&artifacts);

    let mut findings = analyze_crash_text(
        &combined_text,
        exit_code,
        &installed_mods,
        &mod_diff,
        current_memory_mb,
        system_total_memory_mb,
    );

    if let Some(primary) = artifacts
        .iter()
        .find(|a| a.kind == "crash_report" || a.kind == "hs_err")
        .or_else(|| artifacts.iter().find(|a| a.kind == "latest_log"))
    {
        if let Some(first) = findings.first_mut() {
            first.actions.push(CrashAction::OpenLogFile {
                path: primary.full_path.clone(),
                label: primary.file_name.clone(),
            });
        }
    }

    let summary = findings
        .first()
        .map_or_else(|| "Analysis complete.".to_string(), |f| f.title.clone());

    let credentials = Credentials::get_all(&state.pool)
        .await
        .map(|map| map.into_iter().map(|(_, c)| c).collect::<Vec<_>>())
        .unwrap_or_default();
    let primary_log_excerpt = raw_excerpt.map(|raw| CensoredString::censor(raw, &credentials));

    Ok(CrashReportAnalysis {
        instance_id: meta.instance.id,
        instance_name: meta.instance.name,
        exit_code,
        analyzed_at: now_secs(),
        summary,
        findings,
        mod_diff,
        artifacts,
        current_memory_mb,
        system_total_memory_mb,
        primary_log_excerpt,
    })
}

/// Combines the newest crash diagnostics, redacts tokens and personal paths
/// using `CensoredString::censor`, and uploads the result to `mclo.gs`.
#[tracing::instrument]
pub async fn upload_crash_logs_to_mclogs(
    instance_id: &str,
) -> crate::Result<MclogsUploadResult> {
    let state = State::get().await?;
    let meta = crate::api::instance::get(instance_id)
        .await?
        .ok_or_else(|| ErrorKind::InputError(format!("unknown instance id {instance_id}")))?;

    let instance_dir = state.directories.instances_dir().join(&meta.instance.path);
    let artifacts = collect_artifacts_sync(&instance_dir);
    let (mut combined, _) = read_combined_logs(&artifacts);

    if combined.trim().is_empty() {
        return Err(
            ErrorKind::InputError("No crash reports or log files found for this instance.".into())
                .into(),
        );
    }

    if combined.chars().count() > MAX_MCLOGS_CHARS {
        let len = combined.len();
        let mut start = len.saturating_sub(MAX_MCLOGS_CHARS);
        while start < len && !combined.is_char_boundary(start) {
            start += 1;
        }
        combined = combined[start..].to_string();
    }

    let credentials = Credentials::get_all(&state.pool)
        .await
        .map(|map| map.into_iter().map(|(_, c)| c).collect::<Vec<_>>())
        .unwrap_or_default();
    let censored = CensoredString::censor(combined, &credentials);
    let content = serde_json::to_value(&censored)?
        .as_str()
        .unwrap_or_default()
        .to_string();

    let resp = INSECURE_REQWEST_CLIENT
        .post("https://api.mclo.gs/1/log")
        .form(&[("content", content.as_str())])
        .send()
        .await?;

    let body: MclogsApiResponse = resp.json().await?;
    if !body.success {
        let err = body
            .error
            .unwrap_or_else(|| "mclo.gs rejected the upload".to_string());
        return Err(ErrorKind::LauncherError(err).into());
    }

    let id = body.id.ok_or_else(|| ErrorKind::LauncherError("missing mclo.gs id".into()))?;
    let url = body.url.unwrap_or_else(|| format!("https://mclo.gs/{id}"));
    let raw_url = body
        .raw
        .unwrap_or_else(|| format!("https://api.mclo.gs/1/raw/{id}"));

    Ok(MclogsUploadResult { id, url, raw_url })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_oom_and_recommends_ram() {
        let findings = analyze_crash_text(
            "java.lang.OutOfMemoryError: Java heap space",
            Some(1),
            &[],
            &[],
            4096,
            16384,
        );
        assert_eq!(findings[0].id, "oom");
        assert!(findings[0].actions.iter().any(|a| matches!(
            a,
            CrashAction::IncreaseRam {
                current_mb: 4096,
                recommended_mb: 6144
            }
        )));
    }

    #[test]
    fn detects_nvidia_driver_and_integrated_gpu_warning() {
        let findings = analyze_crash_text(
            "# Problematic frame:\n# C  [nvoglv64.dll+0x1234]\nRenderer: Intel(R) UHD Graphics 630",
            Some(-1_073_741_819),
            &[],
            &[],
            4096,
            16384,
        );
        assert!(findings.iter().any(|f| f.id == "graphics_native"));
        assert!(findings.iter().any(|f| f.id == "integrated_gpu"));
    }

    #[test]
    fn detects_java_version_mismatch() {
        let findings = analyze_crash_text(
            "java.lang.UnsupportedClassVersionError: class file version 65.0",
            Some(1),
            &[],
            &[],
            4096,
            16384,
        );
        assert_eq!(findings[0].id, "java_version");
        assert!(findings[0].description.contains("Java 21"));
    }

    #[test]
    fn detects_fabric_dependency_and_culprit_mods() {
        let mods = vec![
            InstalledMod {
                file_name: "sodium-fabric-0.6.0.jar".to_string(),
                size_bytes: 100,
                modified_secs: 1,
            },
            InstalledMod {
                file_name: "iris-fabric-1.8.0.jar".to_string(),
                size_bytes: 200,
                modified_secs: 1,
            },
        ];
        let diff = vec![ModDiffEntry {
            file_name: "iris-fabric-1.8.0.jar".to_string(),
            rel_path: "mods/iris-fabric-1.8.0.jar".to_string(),
            status: "added".to_string(),
        }];
        let findings = analyze_crash_text(
            "Incompatible mods found!\nSuspected Mods: sodium, iris\nMixinApplyError: failed in iris.mixins.json",
            Some(1),
            &mods,
            &diff,
            4096,
            16384,
        );
        let deps = findings.iter().find(|f| f.id == "dependencies").unwrap();
        assert_eq!(deps.culprit_mods[0], "iris-fabric-1.8.0.jar");
        assert!(deps.culprit_mods.contains(&"sodium-fabric-0.6.0.jar".to_string()));
    }

    #[test]
    fn computes_mod_diff() {
        let prev = vec![
            InstalledMod {
                file_name: "a.jar".to_string(),
                size_bytes: 10,
                modified_secs: 1,
            },
            InstalledMod {
                file_name: "b.jar".to_string(),
                size_bytes: 20,
                modified_secs: 1,
            },
            InstalledMod {
                file_name: "c.jar".to_string(),
                size_bytes: 30,
                modified_secs: 1,
            },
        ];
        let curr = vec![
            InstalledMod {
                file_name: "a.jar".to_string(),
                size_bytes: 10,
                modified_secs: 1,
            },
            InstalledMod {
                file_name: "b.jar".to_string(),
                size_bytes: 25,
                modified_secs: 2,
            },
            InstalledMod {
                file_name: "d.jar".to_string(),
                size_bytes: 40,
                modified_secs: 3,
            },
        ];
        let diff = compute_mod_diff(&prev, &curr);
        assert_eq!(
            diff,
            vec![
                ModDiffEntry {
                    file_name: "b.jar".to_string(),
                    rel_path: "mods/b.jar".to_string(),
                    status: "updated".to_string(),
                },
                ModDiffEntry {
                    file_name: "d.jar".to_string(),
                    rel_path: "mods/d.jar".to_string(),
                    status: "added".to_string(),
                },
                ModDiffEntry {
                    file_name: "c.jar".to_string(),
                    rel_path: "mods/c.jar".to_string(),
                    status: "removed".to_string(),
                },
            ]
        );
    }
}
