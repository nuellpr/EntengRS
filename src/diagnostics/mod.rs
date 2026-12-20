pub mod collector;
pub mod recommendations;

pub use collector::{
    CpuMetrics, DiagnosticsCollector, DiagnosticsError, DiskMetrics, MemoryMetrics, StartupEntry,
    StartupSource, SystemIssueHint, SystemMetricsCollector, SystemSnapshot, UwpAppInfo,
    WindowsDiagnosticsCollector,
};
pub use recommendations::{evaluate_snapshot, Finding, HealthReport, Recommendation, Severity};
