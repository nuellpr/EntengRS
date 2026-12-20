pub mod catalog;
pub mod preview;

pub use catalog::{
    validate_capability, ActionCatalog, ActionCategory, ActionSpec, BackupKind, CapabilityResult,
    RecoveryMode, TargetArch, WindowsCapabilities,
};
pub use preview::{compute_fingerprint, ActionPreview, PreviewEngine, PreviewError};
