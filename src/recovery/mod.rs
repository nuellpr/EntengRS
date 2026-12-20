pub mod backup;
pub mod dispatch;
pub mod rollback;

pub use backup::{
    sha256_hex, verify_artifact_file, BackupArtifact, BackupError, BackupManager, BackupSpec,
    RestorePointProvider, WindowsRestorePointProvider,
};
pub use dispatch::{format_rollback_outcome, rollback_action};
pub use rollback::{
    RollbackApplier, RollbackError, RollbackManager, RollbackOutcome, WindowsRecoveryGuide,
};
