#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use enteng_rs::tauri_commands::{self, AppState};
use enteng_rs::windows::run_elevated_worker_json;

fn main() {
    if let Err(err) = run() {
        eprintln!("EntengRS error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if let Some(flag) = args.next() {
        if flag == "--elevated-worker" {
            let payload = args
                .next()
                .ok_or("payload --elevated-worker tidak ditemukan")?;
            let output = run_elevated_worker_json(&payload)?;
            std::process::exit(output.exit_code);
        }
    }

    let app_state = AppState::initialize()?;

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            tauri_commands::get_app_info,
            tauri_commands::get_live_telemetry,
            tauri_commands::relaunch_as_admin,
            tauri_commands::save_preferences,
            tauri_commands::scan_system,
            tauri_commands::get_action_catalog,
            tauri_commands::preview_action,
            tauri_commands::preview_tweak,
            tauri_commands::preview_startup_item,
            tauri_commands::get_tweaks,
            tauri_commands::apply_tweak_by_id,
            tauri_commands::apply_preset_tweaks,
            tauri_commands::restart_explorer,
            tauri_commands::disable_startup_item,
            tauri_commands::debloat_uwp_app,
            tauri_commands::scan_cleaner,
            tauri_commands::run_cleaner_quarantine,
            tauri_commands::run_cleaner_recycle_bin,
            tauri_commands::run_integrity_tool,
            tauri_commands::run_windows_update_repair,
            tauri_commands::run_network_repair,
            tauri_commands::run_shell_repair,
            tauri_commands::get_dns_presets,
            tauri_commands::ping_dns,
            tauri_commands::get_current_dns,
            tauri_commands::flush_dns,
            tauri_commands::apply_dns,
            tauri_commands::reset_dns_dhcp,
            tauri_commands::get_power_plans,
            tauri_commands::switch_power_plan,
            tauri_commands::get_restore_points,
            tauri_commands::create_system_restore_point,
            tauri_commands::list_history_sessions,
            tauri_commands::get_session_details,
            tauri_commands::reconcile_history,
            tauri_commands::rollback_history_action,
        ])
        .run(tauri::generate_context!())
        .map_err(|e| format!("gagal menjalankan EntengRS Tauri: {e}"))?;

    Ok(())
}
