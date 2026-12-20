pub mod dns;
pub mod integrity;
pub mod network;
pub mod shell;
pub mod utilities;
pub mod windows_update;

pub use dns::{
    apply_dns_servers, flush_dns_cache, get_current_dns_servers, ping_dns_providers,
    preset_dns_providers, reset_dns_to_dhcp, validate_ipv4, DnsError, DnsPingResult, DnsProvider,
};
pub use integrity::{
    parse_progress_line, IntegrityContext, IntegrityTool, RepairError, RepairProgress,
    RepairSummary,
};
pub use network::{
    repair_network, ConnectivityProbe, NetworkRepairError, NetworkRepairResult,
    SystemConnectivityProbe,
};
pub use shell::{
    repair_shell_and_cache, rollback_shell_cache, ShellRepairError, ShellRepairResult,
};
pub use utilities::{
    is_valid_guid, list_power_plans, list_system_restore_points, parse_powercfg_list,
    parse_restore_points_json, set_power_plan, PowerPlanInfo, RestorePointEntry, UtilitiesError,
};
pub use windows_update::{
    repair_windows_update, rollback_windows_update, WindowsUpdateError, WindowsUpdateRepairResult,
};
