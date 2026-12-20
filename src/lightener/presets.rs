use serde::{Deserialize, Serialize};

use crate::db::{Database, DbError};
use crate::diagnostics::{DiagnosticsCollector, DiagnosticsError};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PresetLevel {
    Safe,
    Balanced,
    MaxPerformance,
}

impl PresetLevel {
    pub fn action_keys(self) -> &'static [&'static str] {
        match self {
            PresetLevel::Safe => &["lightener.startup", "lightener.cleanup"],
            PresetLevel::Balanced => &["lightener.startup", "lightener.cleanup", "lightener.appx"],
            PresetLevel::MaxPerformance => &[
                "lightener.startup",
                "lightener.cleanup",
                "lightener.appx",
                "lightener.settings",
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OptimizationMetrics {
    pub preset: PresetLevel,
    pub ram_used_before_mb: u64,
    pub ram_used_after_mb: u64,
    pub ram_saved_mb: i64,
    pub processes_before: usize,
    pub processes_after: usize,
    pub processes_reduced: isize,
    pub disk_reclaimed_bytes: u64,
    pub improvement_detected: bool,
    pub summary_text: String,
}

pub fn compute_optimization_metrics(
    preset: PresetLevel,
    ram_used_before_mb: u64,
    ram_used_after_mb: u64,
    processes_before: usize,
    processes_after: usize,
    disk_reclaimed_bytes: u64,
) -> OptimizationMetrics {
    let ram_saved_mb = ram_used_before_mb as i64 - ram_used_after_mb as i64;
    let processes_reduced = processes_before as isize - processes_after as isize;
    let improvement_detected =
        ram_saved_mb > 0 || processes_reduced > 0 || disk_reclaimed_bytes > 0;

    let summary_text = if improvement_detected {
        format!(
            "Hasil terukur: penghematan RAM {} MB, pengurangan proses latar belakang {}, ruang disk dibebaskan {} byte.",
            ram_saved_mb.max(0),
            processes_reduced.max(0),
            disk_reclaimed_bytes
        )
    } else {
        "Hasil terukur nihil: tidak ada penurunan RAM, proses, atau ruang disk yang tercatat pada sesi ini.".to_string()
    };

    OptimizationMetrics {
        preset,
        ram_used_before_mb,
        ram_used_after_mb,
        ram_saved_mb,
        processes_before,
        processes_after,
        processes_reduced,
        disk_reclaimed_bytes,
        improvement_detected,
        summary_text,
    }
}

pub fn run_preset_with_metrics<F>(
    db: &Database,
    collector: &dyn DiagnosticsCollector,
    preset: PresetLevel,
    apply_fn: F,
) -> Result<(i64, OptimizationMetrics), PresetError>
where
    F: FnOnce(i64) -> Result<u64, String>,
{
    let before = collector.collect()?;
    let sid = db.create_session("lightener", "running", "{}")?;

    match apply_fn(sid) {
        Ok(disk_reclaimed_bytes) => {
            let after = collector.collect()?;
            let metrics = compute_optimization_metrics(
                preset,
                before.memory.used_mb,
                after.memory.used_mb,
                before.process_count,
                after.process_count,
                disk_reclaimed_bytes,
            );
            let summary_json = serde_json::to_string(&metrics).unwrap_or_else(|_| "{}".to_string());
            db.finish_session(sid, "succeeded", &summary_json)?;
            Ok((sid, metrics))
        }
        Err(err) => {
            let err_json = serde_json::json!({ "error": err }).to_string();
            db.finish_session(sid, "failed", &err_json)?;
            Err(PresetError::Execution(err))
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PresetError {
    #[error("diagnostik gagal: {0}")]
    Diagnostics(#[from] DiagnosticsError),
    #[error("database gagal: {0}")]
    Db(#[from] DbError),
    #[error("eksekusi preset gagal: {0}")]
    Execution(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::{CpuMetrics, DiskMetrics, MemoryMetrics, SystemSnapshot};
    use chrono::Utc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct SequenceCollector {
        calls: AtomicUsize,
        second_ram_mb: u64,
        second_procs: usize,
    }

    impl DiagnosticsCollector for SequenceCollector {
        fn collect(&self) -> Result<SystemSnapshot, DiagnosticsError> {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            let (ram, procs) = if n == 0 {
                (6000, 120)
            } else {
                (self.second_ram_mb, self.second_procs)
            };
            Ok(SystemSnapshot {
                collected_at: Utc::now(),
                os_version: "Windows 11".to_string(),
                cpu: CpuMetrics {
                    usage_percent: 10.0,
                    logical_cores: 8,
                    brand: "CPU".to_string(),
                },
                memory: MemoryMetrics {
                    total_mb: 16384,
                    used_mb: ram,
                    available_mb: 16384 - ram,
                    usage_percent: (ram as f32 / 16384.0) * 100.0,
                },
                disks: vec![DiskMetrics {
                    mount_point: "C:\\".to_string(),
                    total_gb: 256.0,
                    available_gb: 100.0,
                    free_percent: 39.0,
                }],
                process_count: procs,
                startup_entries: Vec::new(),
                uwp_apps: Vec::new(),
                issue_hints: Vec::new(),
            })
        }
    }

    #[test]
    fn preset_records_positive_and_zero_delta_truthfully() {
        let db = Database::open_in_memory().unwrap();
        let col_pos = SequenceCollector {
            calls: AtomicUsize::new(0),
            second_ram_mb: 5200,
            second_procs: 105,
        };
        let (sid1, m1) =
            run_preset_with_metrics(&db, &col_pos, PresetLevel::Safe, |_| Ok(4096)).unwrap();
        assert!(m1.improvement_detected);
        assert_eq!(m1.ram_saved_mb, 800);
        assert_eq!(m1.processes_reduced, 15);
        assert!(db
            .list_sessions()
            .unwrap()
            .iter()
            .find(|s| s.id == sid1)
            .unwrap()
            .summary_json
            .contains("800"));

        let col_zero = SequenceCollector {
            calls: AtomicUsize::new(0),
            second_ram_mb: 6100,
            second_procs: 122,
        };
        let (_sid2, m2) =
            run_preset_with_metrics(&db, &col_zero, PresetLevel::Balanced, |_| Ok(0)).unwrap();
        assert!(!m2.improvement_detected);
        assert!(m2.summary_text.contains("nihil"));
    }

    #[test]
    fn staged_presets_include_expected_actions() {
        assert_eq!(
            PresetLevel::Safe.action_keys(),
            &["lightener.startup", "lightener.cleanup"]
        );
        assert!(PresetLevel::Balanced
            .action_keys()
            .contains(&"lightener.appx"));
        assert!(PresetLevel::MaxPerformance
            .action_keys()
            .contains(&"lightener.settings"));
    }
}
