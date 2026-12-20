pub mod appx;
pub mod cleaner_scan;
pub mod cleanup;
pub mod presets;
pub mod settings;
pub mod startup;
pub mod tweaks;

pub use appx::{
    debloat_appx_package, restore_appx_package, AppxAdapter, AppxCategory, AppxError,
    AppxPackageEntry, WindowsAppxAdapter,
};
pub use cleaner_scan::{scan_cleaner_categories, scan_dirs, CleanerCategoryScan};
pub use cleanup::{
    cleaner_allowed_roots, cleanup_to_recycle_bin, cleanup_via_quarantine, is_allowed_cleaner_path,
    restore_quarantined_files, send_file_to_recycle_bin, CleanupCategory, CleanupError,
    CleanupResult, QuarantineManifest, QuarantinedItem,
};
pub use presets::{
    compute_optimization_metrics, run_preset_with_metrics, OptimizationMetrics, PresetError,
    PresetLevel,
};
pub use settings::{
    apply_setting_change, ensure_not_core_security, rollback_setting_change, SettingChange,
    SettingKind, SettingsAdapter, SettingsError, WindowsSettingsAdapter,
};
pub use startup::{
    disable_startup_target, is_startup_folder_location, restore_startup_target,
    startup_target_from_location, StartupAdapter, StartupError, StartupTarget,
    WindowsStartupAdapter,
};
pub use tweaks::{
    curated_tweaks_catalog, localized_tweaks_catalog, validate_all_curated_tweaks,
    TweakCatalogItem, TweakCategory, TweakRisk,
};
