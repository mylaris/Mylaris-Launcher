//! Theseus process management interface

use crate::ErrorKind;
use crate::state::ProcessMetadata;
pub use crate::{
    State,
    state::{Hooks, MemorySettings, Settings, WindowSize},
};
use chrono::Utc;
use parking_lot::Mutex;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use uuid::Uuid;

const GC_LOG_SCAN_LIMIT: usize = 2_000;
const HIGH_MEMORY_PERCENT_THRESHOLD: f64 = 85.0;
const LOW_SYSTEM_RAM_MB_THRESHOLD: u64 = 1024;
const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;
const BYTES_PER_MIB_U64: u64 = 1024 * 1024;

static PROCESS_MONITOR_SYSTEM: LazyLock<Mutex<sysinfo::System>> =
    LazyLock::new(|| Mutex::new(sysinfo::System::new()));

static GC_PAUSE_DURATION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\d+(?:[.,]\d+)?)\s*(ms|secs?|s)\b")
        .expect("valid GC pause duration regex")
});

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct GcLogSummary {
    pub gc_pause_count: u32,
    pub full_gc_count: u32,
    pub oom_warning_count: u32,
    pub last_gc_pause_ms: Option<f64>,
    pub gc_collector: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInstanceStats {
    pub instance_id: String,
    pub running: bool,
    pub process_count: usize,
    pub pids: Vec<u32>,
    pub memory_rss_mb: f64,
    pub memory_virtual_mb: f64,
    pub allocated_memory_mb: u32,
    pub memory_usage_percent: f64,
    pub system_total_memory_mb: u64,
    pub system_available_memory_mb: u64,
    pub cpu_percent: f32,
    pub cpu_raw_percent: f32,
    pub cpu_cores: usize,
    pub uptime_secs: u64,
    pub high_memory_warning: bool,
    pub memory_warning_reason: Option<String>,
    pub gc: GcLogSummary,
}

fn detect_gc_collector(line: &str) -> Option<&'static str> {
    if line.contains("UseZGC") || line.contains("ZGC") {
        Some("ZGC")
    } else if line.contains("UseShenandoahGC") || line.contains("Shenandoah") {
        Some("Shenandoah")
    } else if line.contains("UseParallelGC") {
        Some("ParallelGC")
    } else if line.contains("UseG1GC")
        || line.contains("G1 Evacuation")
        || line.contains("G1 Humongous")
        || line.contains("G1 Old")
        || line.contains("G1 Young")
        || line.contains("G1 Periodic")
        || line.contains("G1 Compaction")
        || line.contains("G1 ")
    {
        Some("G1GC")
    } else {
        None
    }
}

fn parse_pause_ms(line: &str) -> Option<f64> {
    let mut last_ms = None;
    for caps in GC_PAUSE_DURATION_RE.captures_iter(line) {
        let Some(num_match) = caps.get(1) else {
            continue;
        };
        let Some(unit_match) = caps.get(2) else {
            continue;
        };
        let Ok(value) = num_match.as_str().replace(',', ".").parse::<f64>()
        else {
            continue;
        };
        if !value.is_finite() || value < 0.0 {
            continue;
        }
        let unit = unit_match.as_str().to_ascii_lowercase();
        let ms = if unit == "ms" { value } else { value * 1000.0 };
        last_ms = Some(ms);
    }
    last_ms
}

pub fn parse_gc_log_summary(lines: &[String]) -> GcLogSummary {
    let start = lines.len().saturating_sub(GC_LOG_SCAN_LIMIT);
    let mut summary = GcLogSummary::default();

    for line in &lines[start..] {
        if summary.gc_collector.is_none()
            && let Some(collector) = detect_gc_collector(line)
        {
            summary.gc_collector = Some(collector.to_string());
        }

        let lower = line.to_ascii_lowercase();
        let is_full_or_stall = lower.contains("pause full")
            || lower.contains("[full gc")
            || lower.contains("allocation stall");
        let is_gc_line = is_full_or_stall
            || lower.contains("[gc")
            || line.contains("GC(")
            || lower.contains("pause young");

        if is_gc_line {
            summary.gc_pause_count = summary.gc_pause_count.saturating_add(1);
            if is_full_or_stall {
                summary.full_gc_count = summary.full_gc_count.saturating_add(1);
            }
            if let Some(pause_ms) = parse_pause_ms(line) {
                summary.last_gc_pause_ms = Some(pause_ms);
            }
        }

        let is_oom_or_lag = line.contains("OutOfMemoryError")
            || lower.contains("gc overhead limit exceeded")
            || lower.contains("allocation stall")
            || lower.contains("can't keep up!");
        if is_oom_or_lag {
            summary.oom_warning_count =
                summary.oom_warning_count.saturating_add(1);
        }
    }

    summary
}

fn evaluate_memory_warning(
    memory_usage_percent: f64,
    system_available_memory_mb: u64,
    oom_warning_count: u32,
) -> (bool, Option<String>) {
    if oom_warning_count > 0 {
        (true, Some("oom_detected".to_string()))
    } else if memory_usage_percent >= HIGH_MEMORY_PERCENT_THRESHOLD {
        (true, Some("near_allocated_limit".to_string()))
    } else if system_available_memory_mb > 0
        && system_available_memory_mb < LOW_SYSTEM_RAM_MB_THRESHOLD
    {
        (true, Some("low_system_ram".to_string()))
    } else {
        (false, None)
    }
}

// Gets each running stored process in the state
#[tracing::instrument]
pub async fn get_all() -> crate::Result<Vec<ProcessMetadata>> {
    let state = State::get().await?;
    let processes = state.process_manager.get_all();
    Ok(processes)
}

pub async fn resolve_instance_id(instance: &str) -> crate::Result<String> {
    let state = State::get().await?;
    resolve_instance_id_with_state(instance, &state)
        .await?
        .ok_or(
            ErrorKind::InputError(format!(
                "unknown instance id or path {instance}"
            ))
            .into(),
        )
}

async fn resolve_instance_id_with_state(
    instance: &str,
    state: &State,
) -> crate::Result<Option<String>> {
    sqlx::query_scalar!(
        "
		SELECT id
		FROM instances
		WHERE id = ? OR path = ?
		ORDER BY CASE WHEN id = ? THEN 0 ELSE 1 END
		LIMIT 1
		",
        instance,
        instance,
        instance,
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(Into::into)
}

// Gets the UUID of each stored process in the state by instance id
#[tracing::instrument]
pub async fn get_by_instance_id(
    instance_id: &str,
) -> crate::Result<Vec<ProcessMetadata>> {
    let state = State::get().await?;
    let processes = state
        .process_manager
        .get_all()
        .into_iter()
        .filter(|x| x.instance_id == instance_id)
        .collect();
    Ok(processes)
}

// Kill a child process stored in the state by UUID, as a string
#[tracing::instrument]
pub async fn kill(uuid: Uuid) -> crate::Result<()> {
    let state = State::get().await?;
    state.process_manager.kill(uuid).await?;

    Ok(())
}

// Wait for a child process stored in the state by UUID
#[tracing::instrument]
pub async fn wait_for(uuid: Uuid) -> crate::Result<()> {
    let state = State::get().await?;
    state.process_manager.wait_for(uuid).await?;

    Ok(())
}

// Collect live RAM, CPU, uptime, and JVM GC metrics for a running instance
#[tracing::instrument]
pub async fn get_stats(instance_id: &str) -> crate::Result<ProcessInstanceStats> {
    let state = State::get().await?;
    let settings = Settings::get(&state.pool).await?;
    let allocated_memory_mb =
        crate::state::instances::commands::get_instance_launch_context(
            instance_id,
            &state.pool,
        )
        .await
        .ok()
        .flatten()
        .and_then(|ctx| ctx.launch_overrides.memory)
        .unwrap_or(settings.memory)
        .maximum;

    let tracked = state.process_manager.get_pids_for_instance(instance_id);
    let running = !tracked.is_empty();
    let pids: Vec<u32> = tracked.iter().filter_map(|(_, pid)| *pid).collect();
    let process_count = tracked.len();

    let earliest_start = tracked.iter().map(|(meta, _)| meta.start_time).min();
    let uptime_secs = earliest_start
        .map(|start| (Utc::now() - start).num_seconds().max(0) as u64)
        .unwrap_or(0);

    let log_lines = crate::state::get_log_buffer(instance_id);
    let gc = parse_gc_log_summary(&log_lines);

    let pids_for_scan = pids.clone();
    let (
        memory_rss_bytes,
        memory_virtual_bytes,
        cpu_raw_percent,
        cpu_cores,
        system_total_memory_mb,
        system_available_memory_mb,
    ) = tokio::task::spawn_blocking(move || {
        let mut system = PROCESS_MONITOR_SYSTEM.lock();
        system.refresh_memory();
        if system.cpus().is_empty() {
            system.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        }
        let cores = system.cpus().len().max(1);

        let mut rss_bytes: u64 = 0;
        let mut virtual_bytes: u64 = 0;
        let mut cpu_raw: f32 = 0.0;

        if !pids_for_scan.is_empty() {
            let sys_pids: Vec<sysinfo::Pid> = pids_for_scan
                .iter()
                .map(|&pid| sysinfo::Pid::from_u32(pid))
                .collect();
            system.refresh_processes_specifics(
                sysinfo::ProcessesToUpdate::Some(&sys_pids),
                false,
                sysinfo::ProcessRefreshKind::nothing()
                    .with_memory()
                    .with_cpu(),
            );

            for sys_pid in sys_pids {
                if let Some(proc) = system.process(sys_pid) {
                    rss_bytes = rss_bytes.saturating_add(proc.memory());
                    virtual_bytes =
                        virtual_bytes.saturating_add(proc.virtual_memory());
                    cpu_raw += proc.cpu_usage();
                }
            }
        }

        let total_mb = system.total_memory() / BYTES_PER_MIB_U64;
        let available_mb = system.available_memory() / BYTES_PER_MIB_U64;
        (rss_bytes, virtual_bytes, cpu_raw, cores, total_mb, available_mb)
    })
    .await?;

    let memory_rss_mb = (memory_rss_bytes as f64) / BYTES_PER_MIB;
    let memory_virtual_mb = (memory_virtual_bytes as f64) / BYTES_PER_MIB;
    let memory_usage_percent = if allocated_memory_mb > 0 {
        (memory_rss_mb / (allocated_memory_mb as f64)) * 100.0
    } else {
        0.0
    };
    let cpu_percent = (cpu_raw_percent / (cpu_cores as f32)).clamp(0.0, 100.0);

    let (high_memory_warning, memory_warning_reason) = evaluate_memory_warning(
        memory_usage_percent,
        system_available_memory_mb,
        gc.oom_warning_count,
    );

    Ok(ProcessInstanceStats {
        instance_id: instance_id.to_string(),
        running,
        process_count,
        pids,
        memory_rss_mb,
        memory_virtual_mb,
        allocated_memory_mb,
        memory_usage_percent,
        system_total_memory_mb,
        system_available_memory_mb,
        cpu_percent,
        cpu_raw_percent,
        cpu_cores,
        uptime_secs,
        high_memory_warning,
        memory_warning_reason,
        gc,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_g1gc_pauses_and_collector() {
        let lines = vec![
            "[0.120s][info][gc] Using G1".to_string(),
            "[12.345s][info][gc] GC(14) Pause Young (Normal) (G1 Evacuation Pause) 1800M->640M(4096M) 23.45ms".to_string(),
            "[45.678s][info][gc] GC(15) Pause Full (G1 Compaction Pause) 3900M->2100M(4096M) 1.25s".to_string(),
        ];

        let summary = parse_gc_log_summary(&lines);
        assert_eq!(summary.gc_collector.as_deref(), Some("G1GC"));
        assert_eq!(summary.gc_pause_count, 3);
        assert_eq!(summary.full_gc_count, 1);
        assert_eq!(summary.oom_warning_count, 0);
        assert!((summary.last_gc_pause_ms.unwrap() - 1250.0).abs() < 0.01);
    }

    #[test]
    fn parses_zgc_allocation_stalls_and_oom_warnings() {
        let lines = vec![
            "[0.050s][info][gc] Using ZGC".to_string(),
            "[20.110s][info][gc] GC(3) Allocation Stall (Render thread) 412.8ms".to_string(),
            "[21.000s][Server thread/WARN]: Can't keep up! Is the server overloaded?".to_string(),
            "java.lang.OutOfMemoryError: Java heap space".to_string(),
        ];

        let summary = parse_gc_log_summary(&lines);
        assert_eq!(summary.gc_collector.as_deref(), Some("ZGC"));
        assert_eq!(summary.gc_pause_count, 2);
        assert_eq!(summary.full_gc_count, 1);
        assert_eq!(summary.oom_warning_count, 3);
        assert!((summary.last_gc_pause_ms.unwrap() - 412.8).abs() < 0.01);
    }

    #[test]
    fn evaluates_memory_warnings_by_priority() {
        assert_eq!(
            evaluate_memory_warning(95.0, 512, 1),
            (true, Some("oom_detected".to_string()))
        );
        assert_eq!(
            evaluate_memory_warning(85.0, 4096, 0),
            (true, Some("near_allocated_limit".to_string()))
        );
        assert_eq!(
            evaluate_memory_warning(50.0, 800, 0),
            (true, Some("low_system_ram".to_string()))
        );
        assert_eq!(evaluate_memory_warning(50.0, 4096, 0), (false, None));
    }

    #[test]
    fn detects_shenandoah_and_parallel_collectors() {
        let shenandoah = vec!["[info][gc] Using Shenandoah".to_string()];
        assert_eq!(
            parse_gc_log_summary(&shenandoah).gc_collector.as_deref(),
            Some("Shenandoah")
        );

        let parallel = vec!["-XX:+UseParallelGC".to_string()];
        assert_eq!(
            parse_gc_log_summary(&parallel).gc_collector.as_deref(),
            Some("ParallelGC")
        );
    }
}
