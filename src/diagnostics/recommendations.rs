use serde::{Deserialize, Serialize};

use crate::diagnostics::collector::SystemSnapshot;
use crate::i18n::{tr, tr_args};
use crate::ui::preferences::Language;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub severity: Severity,
    pub impact_points: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Recommendation {
    pub finding_id: String,
    pub action_key: String,
    pub title: String,
    pub rationale: String,
    pub reversible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HealthReport {
    pub score: u8,
    pub status_label: String,
    pub findings: Vec<Finding>,
    pub recommendations: Vec<Recommendation>,
}

const KNOWN_BLOAT_PREFIXES: &[&str] = &[
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.MixedReality.Portal",
    "Microsoft.People",
    "Microsoft.SkypeApp",
    "Microsoft.Xbox",
    "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo",
    "Clipchamp.Clipchamp",
];

/// Evaluates a `SystemSnapshot` into a deterministic health score, findings, and actionable recommendations.
pub fn evaluate_snapshot(snapshot: &SystemSnapshot, lang: Language) -> HealthReport {
    let mut findings = Vec::new();
    let mut recommendations = Vec::new();
    let mut penalty: u16 = 0;

    if snapshot.memory.usage_percent >= 85.0 {
        let id = "F-RAM-HIGH".to_string();
        penalty += 25;
        findings.push(Finding {
            id: id.clone(),
            title: tr(lang, "find.ram_high.title"),
            detail: tr_args(
                lang,
                "find.ram_high.detail",
                &[
                    ("pct", &format!("{:.1}", snapshot.memory.usage_percent)),
                    ("used", &snapshot.memory.used_mb.to_string()),
                    ("total", &snapshot.memory.total_mb.to_string()),
                ],
            ),
            severity: Severity::Critical,
            impact_points: 25,
        });
        recommendations.push(Recommendation {
            finding_id: id,
            action_key: "lightener.startup".to_string(),
            title: tr(lang, "rec.ram_high.title"),
            rationale: tr(lang, "rec.ram_high.rationale"),
            reversible: true,
        });
    } else if snapshot.memory.usage_percent >= 70.0 {
        let id = "F-RAM-MED".to_string();
        penalty += 12;
        findings.push(Finding {
            id: id.clone(),
            title: tr(lang, "find.ram_med.title"),
            detail: tr_args(
                lang,
                "find.ram_med.detail",
                &[("pct", &format!("{:.1}", snapshot.memory.usage_percent))],
            ),
            severity: Severity::Warning,
            impact_points: 12,
        });
        recommendations.push(Recommendation {
            finding_id: id,
            action_key: "lightener.settings".to_string(),
            title: tr(lang, "rec.ram_med.title"),
            rationale: tr(lang, "rec.ram_med.rationale"),
            reversible: true,
        });
    }

    if let Some(low_disk) = snapshot.disks.iter().find(|d| d.free_percent < 15.0) {
        let id = "F-DISK-LOW".to_string();
        let sev = if low_disk.free_percent < 7.0 {
            penalty += 25;
            Severity::Critical
        } else {
            penalty += 15;
            Severity::Warning
        };
        findings.push(Finding {
            id: id.clone(),
            title: tr(lang, "find.disk_low.title"),
            detail: tr_args(
                lang,
                "find.disk_low.detail",
                &[
                    ("drive", &low_disk.mount_point),
                    ("pct", &format!("{:.1}", low_disk.free_percent)),
                    ("gb", &format!("{:.1}", low_disk.available_gb)),
                ],
            ),
            severity: sev,
            impact_points: if sev == Severity::Critical { 25 } else { 15 },
        });
        recommendations.push(Recommendation {
            finding_id: id,
            action_key: "lightener.cleanup".to_string(),
            title: tr(lang, "rec.disk_low.title"),
            rationale: tr(lang, "rec.disk_low.rationale"),
            reversible: true,
        });
    }

    if snapshot.startup_entries.len() >= 5 {
        let id = "F-STARTUP-MANY".to_string();
        let pts = ((snapshot.startup_entries.len() as u16).min(10) * 2) as u8;
        penalty += pts as u16;
        findings.push(Finding {
            id: id.clone(),
            title: tr(lang, "find.startup_many.title"),
            detail: tr_args(
                lang,
                "find.startup_many.detail",
                &[("count", &snapshot.startup_entries.len().to_string())],
            ),
            severity: Severity::Warning,
            impact_points: pts,
        });
        recommendations.push(Recommendation {
            finding_id: id,
            action_key: "lightener.startup".to_string(),
            title: tr(lang, "rec.startup_many.title"),
            rationale: tr(lang, "rec.startup_many.rationale"),
            reversible: true,
        });
    }

    let bloat_count = snapshot
        .uwp_apps
        .iter()
        .filter(|app| {
            KNOWN_BLOAT_PREFIXES
                .iter()
                .any(|prefix| app.name.starts_with(prefix))
        })
        .count();

    if bloat_count > 0 {
        let id = "F-UWP-BLOAT".to_string();
        let pts = (bloat_count.min(5) * 3) as u8;
        penalty += pts as u16;
        findings.push(Finding {
            id: id.clone(),
            title: tr(lang, "find.uwp_bloat.title"),
            detail: tr_args(
                lang,
                "find.uwp_bloat.detail",
                &[("count", &bloat_count.to_string())],
            ),
            severity: Severity::Info,
            impact_points: pts,
        });
        recommendations.push(Recommendation {
            finding_id: id,
            action_key: "lightener.appx".to_string(),
            title: tr(lang, "rec.uwp_bloat.title"),
            rationale: tr(lang, "rec.uwp_bloat.rationale"),
            reversible: true,
        });
    }

    let score = 100u16.saturating_sub(penalty.min(100)) as u8;
    let status_label = match score {
        85..=100 => tr(lang, "status.healthy"),
        60..=84 => tr(lang, "status.light_opt"),
        _ => tr(lang, "status.high_load"),
    };

    HealthReport {
        score,
        status_label,
        findings,
        recommendations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::collector::{
        CpuMetrics, DiskMetrics, MemoryMetrics, StartupEntry, StartupSource, UwpAppInfo,
    };
    use chrono::Utc;

    fn base_snapshot() -> SystemSnapshot {
        SystemSnapshot {
            collected_at: Utc::now(),
            os_version: "Windows 11".to_string(),
            cpu: CpuMetrics {
                usage_percent: 12.0,
                logical_cores: 8,
                brand: "Test CPU".to_string(),
            },
            memory: MemoryMetrics {
                total_mb: 16384,
                used_mb: 5000,
                available_mb: 11384,
                usage_percent: 30.5,
            },
            disks: vec![DiskMetrics {
                mount_point: "C:\\".to_string(),
                total_gb: 256.0,
                available_gb: 120.0,
                free_percent: 46.8,
            }],
            process_count: 90,
            startup_entries: Vec::new(),
            uwp_apps: Vec::new(),
            issue_hints: Vec::new(),
        }
    }

    #[test]
    fn healthy_system_scores_100() {
        let report = evaluate_snapshot(&base_snapshot(), Language::Id);
        assert_eq!(report.score, 100);
        assert!(report.findings.is_empty());
        assert!(report.recommendations.is_empty());
    }

    #[test]
    fn english_report_uses_english_labels_and_text() {
        let mut snap = base_snapshot();
        snap.memory.usage_percent = 90.0;
        let report = evaluate_snapshot(&snap, Language::En);
        assert_eq!(report.status_label, "Needs Light Optimization");
        assert_eq!(report.findings[0].title, "High RAM Usage");
        assert!(report.findings[0].detail.starts_with("RAM usage is 90.0%"));
        assert_eq!(
            report.recommendations[0].title,
            "Reduce background startup programs"
        );
    }

    #[test]
    fn degraded_system_generates_linked_findings_and_recommendations() {
        let mut snap = base_snapshot();
        snap.memory.usage_percent = 90.0;
        snap.disks[0].free_percent = 5.0;
        for i in 0..6 {
            snap.startup_entries.push(StartupEntry {
                name: format!("App{i}"),
                command: format!("C:\\App{i}.exe"),
                source: StartupSource::RegistryCurrentUser,
                location: "HKCU\\Run".to_string(),
            });
        }
        snap.uwp_apps.push(UwpAppInfo {
            name: "Microsoft.BingNews".to_string(),
            package_full_name: "Microsoft.BingNews_1.0_x64".to_string(),
            publisher: "Microsoft".to_string(),
        });

        let report = evaluate_snapshot(&snap, Language::Id);
        assert!(report.score < 60);
        assert_eq!(report.findings.len(), 4);
        assert_eq!(report.recommendations.len(), 4);
        for rec in &report.recommendations {
            assert!(
                report.findings.iter().any(|f| f.id == rec.finding_id),
                "recommendation {} must reference an existing finding",
                rec.action_key
            );
        }
    }
}
