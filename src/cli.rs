use std::io::{self, Write};
use std::path::PathBuf;

use serde::Serialize;

use crate::actions::WindowsCapabilities;
use crate::db::Database;
use crate::diagnostics::{
    collect_startup_entries, collect_uwp_apps, evaluate_snapshot, DiagnosticsCollector,
    SystemMetricsCollector, WindowsDiagnosticsCollector,
};
use crate::history::reconcile_interrupted_sessions;
use crate::i18n::{tr, tr_args};
use crate::lightener::appx::{is_protected_package, is_safe_debloat_package};
use crate::lightener::{
    apply_setting_change, cleaner_allowed_roots, cleanup_to_recycle_bin,
    compute_optimization_metrics, debloat_appx_package, disable_startup_target,
    is_allowed_cleaner_path, is_startup_folder_location, localized_tweaks_catalog,
    scan_cleaner_categories, startup_target_from_location, AppxCategory, AppxPackageEntry,
    CleanupCategory, PresetLevel, StartupTarget, TweakRisk, WindowsAppxAdapter,
    WindowsSettingsAdapter, WindowsStartupAdapter,
};
use crate::paths::AppPaths;
use crate::recovery::{
    rollback_action, BackupManager, RestorePointProvider, WindowsRestorePointProvider,
};
use crate::repair::{
    apply_dns_servers, flush_dns_cache, get_current_dns_servers, is_valid_guid, list_power_plans,
    list_system_restore_points, ping_dns_providers, repair_network, repair_shell_and_cache,
    repair_windows_update, reset_dns_to_dhcp, set_power_plan, validate_ipv4, IntegrityContext,
    IntegrityTool, RepairProgress, SystemConnectivityProbe,
};
use crate::ui::preferences::{Language, Preferences};
use crate::windows::{is_elevated, relaunch_with_args_as_administrator, SystemCommandRunner};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    Version,
    Scan,
    TweaksList,
    TweaksApply {
        id: String,
    },
    TweaksPreset {
        preset: PresetLevel,
    },
    StartupList,
    StartupDisable {
        name: String,
    },
    DebloatList,
    DebloatRemove {
        package: String,
    },
    CleanerScan,
    CleanerRun {
        category: String,
    },
    RepairIntegrity {
        tool: IntegrityTool,
        drive: Option<String>,
    },
    RepairWindowsUpdate,
    RepairNetwork,
    RepairShell,
    DnsShow,
    DnsPing,
    DnsSet {
        primary: String,
        secondary: Option<String>,
    },
    DnsReset,
    DnsFlush,
    HistoryList,
    HistoryShow {
        session_id: i64,
    },
    HistoryRollback {
        action_id: i64,
    },
    PowerList,
    PowerSet {
        guid: String,
    },
    RestorePointList,
    RestorePointCreate {
        description: String,
    },
}

impl CliCommand {
    /// Every operational command mutates or inspects the live system and therefore requires
    /// an elevated (Administrator) token. Only Help and Version run unelevated.
    pub fn requires_admin(&self) -> bool {
        !matches!(self, CliCommand::Help | CliCommand::Version)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub json: bool,
    pub yes: bool,
    pub elevate: bool,
    pub pause: bool,
    pub lang: Option<Language>,
    pub command: CliCommand,
}

pub fn parse_language(value: &str) -> Result<Language, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "id" | "id-id" | "indonesia" => Ok(Language::Id),
        "en" | "en-us" | "english" => Ok(Language::En),
        other => Err(format!(
            "Bahasa tidak dikenal: '{other}'. Gunakan 'id' atau 'en'."
        )),
    }
}

fn parse_preset(value: &str) -> Result<PresetLevel, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "safe" => Ok(PresetLevel::Safe),
        "balanced" => Ok(PresetLevel::Balanced),
        "max" | "maxperformance" | "max-performance" => Ok(PresetLevel::MaxPerformance),
        other => Err(format!(
            "Preset tidak dikenal: '{other}'. Gunakan 'safe', 'balanced', atau 'max'."
        )),
    }
}

fn parse_integrity_tool(value: &str) -> Result<IntegrityTool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "sfc" => Ok(IntegrityTool::Sfc),
        "dism" => Ok(IntegrityTool::Dism),
        "chkdsk" => Ok(IntegrityTool::ChkdskReadOnly),
        other => Err(format!(
            "Alat integritas tidak dikenal: '{other}'. Gunakan 'sfc', 'dism', atau 'chkdsk'."
        )),
    }
}

fn parse_id(value: &str, what: &str) -> Result<i64, String> {
    value
        .parse::<i64>()
        .map_err(|_| format!("{what} harus berupa angka: '{value}'."))
}

fn require_subcommand<'a>(
    rest: &'a [String],
    parent: &str,
    usage: &str,
) -> Result<(&'a str, &'a [String]), String> {
    rest.split_first()
        .map(|(head, tail)| (head.as_str(), tail))
        .ok_or_else(|| format!("Perintah '{parent}' membutuhkan subcommand. Contoh: {usage}"))
}

fn join_value(rest: &[String], what: &str, usage: &str) -> Result<String, String> {
    if rest.is_empty() {
        return Err(format!("{what} belum diisi. Contoh: {usage}"));
    }
    Ok(rest.join(" "))
}

fn no_extra(rest: &[String], usage: &str) -> Result<(), String> {
    if rest.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Argumen tidak dikenal: '{}'. Contoh: {usage}",
            rest.join(" ")
        ))
    }
}

/// Parses CLI arguments. Global flags (`--json`, `--yes`, `--elevate`, `--pause`, `--lang`)
/// may appear anywhere in the argument list.
pub fn parse_args(args: &[String]) -> Result<CliOptions, String> {
    let mut json = false;
    let mut yes = false;
    let mut elevate = false;
    let mut pause = false;
    let mut lang: Option<Language> = None;
    let mut positional: Vec<String> = Vec::new();

    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--json" => json = true,
            "--yes" | "-y" => yes = true,
            "--elevate" => elevate = true,
            "--pause" => pause = true,
            "--lang" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--lang membutuhkan nilai 'id' atau 'en'.".to_string())?;
                lang = Some(parse_language(value)?);
            }
            "-h" | "--help" => {
                return Ok(CliOptions {
                    json,
                    yes,
                    elevate,
                    pause,
                    lang,
                    command: CliCommand::Help,
                })
            }
            "-V" | "--version" => {
                return Ok(CliOptions {
                    json,
                    yes,
                    elevate,
                    pause,
                    lang,
                    command: CliCommand::Version,
                })
            }
            other if other.starts_with("--lang=") => {
                lang = Some(parse_language(&other["--lang=".len()..])?);
            }
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(format!("Opsi tidak dikenal: '{other}'."));
            }
            other => positional.push(other.to_string()),
        }
        index += 1;
    }

    let command = match positional.split_first() {
        None => CliCommand::Help,
        Some((head, rest)) => match head.as_str() {
            "scan" => {
                no_extra(rest, "enteng-cli scan --json")?;
                CliCommand::Scan
            }
            "tweaks" => parse_tweaks(rest)?,
            "startup" => parse_startup(rest)?,
            "debloat" => parse_debloat(rest)?,
            "cleaner" => parse_cleaner(rest)?,
            "repair" => parse_repair(rest)?,
            "dns" => parse_dns(rest)?,
            "history" => parse_history(rest)?,
            "power" => parse_power(rest)?,
            "restore-point" => parse_restore_point(rest)?,
            other => return Err(format!("Perintah tidak dikenal: '{other}'.")),
        },
    };

    Ok(CliOptions {
        json,
        yes,
        elevate,
        pause,
        lang,
        command,
    })
}

fn parse_tweaks(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "tweaks", "enteng-cli tweaks list")?;
    match sub {
        "list" => {
            no_extra(tail, "enteng-cli tweaks list")?;
            Ok(CliCommand::TweaksList)
        }
        "apply" => Ok(CliCommand::TweaksApply {
            id: join_value(
                tail,
                "ID tweak",
                "enteng-cli tweaks apply svc-diagtrack-manual",
            )?,
        }),
        "preset" => Ok(CliCommand::TweaksPreset {
            preset: parse_preset(&join_value(
                tail,
                "Nama preset",
                "enteng-cli tweaks preset balanced",
            )?)?,
        }),
        other => Err(format!(
            "Subcommand tweaks tidak dikenal: '{other}'. Gunakan 'list', 'apply', atau 'preset'."
        )),
    }
}

fn parse_startup(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "startup", "enteng-cli startup list")?;
    match sub {
        "list" => {
            no_extra(tail, "enteng-cli startup list")?;
            Ok(CliCommand::StartupList)
        }
        "disable" => Ok(CliCommand::StartupDisable {
            name: join_value(
                tail,
                "Nama item startup",
                "enteng-cli startup disable OneDrive",
            )?,
        }),
        other => Err(format!(
            "Subcommand startup tidak dikenal: '{other}'. Gunakan 'list' atau 'disable'."
        )),
    }
}

fn parse_debloat(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "debloat", "enteng-cli debloat list")?;
    match sub {
        "list" => {
            no_extra(tail, "enteng-cli debloat list")?;
            Ok(CliCommand::DebloatList)
        }
        "remove" => Ok(CliCommand::DebloatRemove {
            package: join_value(
                tail,
                "Nama paket",
                "enteng-cli debloat remove Microsoft.BingNews",
            )?,
        }),
        other => Err(format!(
            "Subcommand debloat tidak dikenal: '{other}'. Gunakan 'list' atau 'remove'."
        )),
    }
}

fn parse_cleaner(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "cleaner", "enteng-cli cleaner scan")?;
    match sub {
        "scan" => {
            no_extra(tail, "enteng-cli cleaner scan")?;
            Ok(CliCommand::CleanerScan)
        }
        "run" => Ok(CliCommand::CleanerRun {
            category: join_value(tail, "ID kategori", "enteng-cli cleaner run temp")?,
        }),
        other => Err(format!(
            "Subcommand cleaner tidak dikenal: '{other}'. Gunakan 'scan' atau 'run'."
        )),
    }
}

fn parse_repair(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "repair", "enteng-cli repair network")?;
    match sub {
        "integrity" => {
            let (tool, args) = require_subcommand(
                tail,
                "repair integrity",
                "enteng-cli repair integrity sfc",
            )?;
            let drive = args.first().cloned();
            if args.len() > 1 {
                return Err(
                    "Argumen berlebih. Contoh: enteng-cli repair integrity chkdsk C:".to_string(),
                );
            }
            if let Some(drive) = drive.as_deref() {
                let valid = drive.len() == 2
                    && drive.ends_with(':')
                    && drive.as_bytes()[0].is_ascii_alphabetic();
                if !valid {
                    return Err(format!(
                        "Huruf drive tidak valid: '{drive}'. Gunakan format seperti 'C:'."
                    ));
                }
            }
            Ok(CliCommand::RepairIntegrity {
                tool: parse_integrity_tool(tool)?,
                drive,
            })
        }
        "windows-update" => {
            no_extra(tail, "enteng-cli repair windows-update")?;
            Ok(CliCommand::RepairWindowsUpdate)
        }
        "network" => {
            no_extra(tail, "enteng-cli repair network")?;
            Ok(CliCommand::RepairNetwork)
        }
        "shell" => {
            no_extra(tail, "enteng-cli repair shell")?;
            Ok(CliCommand::RepairShell)
        }
        other => Err(format!(
            "Subcommand repair tidak dikenal: '{other}'. Gunakan 'integrity', 'windows-update', 'network', atau 'shell'."
        )),
    }
}

fn parse_dns(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "dns", "enteng-cli dns show")?;
    match sub {
        "show" => {
            no_extra(tail, "enteng-cli dns show")?;
            Ok(CliCommand::DnsShow)
        }
        "ping" => {
            no_extra(tail, "enteng-cli dns ping")?;
            Ok(CliCommand::DnsPing)
        }
        "set" => {
            if tail.is_empty() || tail.len() > 2 {
                return Err(
                    "Gunakan: enteng-cli dns set <primary> [secondary]".to_string(),
                );
            }
            Ok(CliCommand::DnsSet {
                primary: tail[0].clone(),
                secondary: tail.get(1).cloned(),
            })
        }
        "reset" => {
            no_extra(tail, "enteng-cli dns reset")?;
            Ok(CliCommand::DnsReset)
        }
        "flush" => {
            no_extra(tail, "enteng-cli dns flush")?;
            Ok(CliCommand::DnsFlush)
        }
        other => Err(format!(
            "Subcommand dns tidak dikenal: '{other}'. Gunakan 'show', 'ping', 'set', 'reset', atau 'flush'."
        )),
    }
}

fn parse_history(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "history", "enteng-cli history list")?;
    match sub {
        "list" => {
            no_extra(tail, "enteng-cli history list")?;
            Ok(CliCommand::HistoryList)
        }
        "show" => Ok(CliCommand::HistoryShow {
            session_id: parse_id(
                &join_value(tail, "ID sesi", "enteng-cli history show 1")?,
                "ID sesi",
            )?,
        }),
        "rollback" => Ok(CliCommand::HistoryRollback {
            action_id: parse_id(
                &join_value(tail, "ID aksi", "enteng-cli history rollback 3")?,
                "ID aksi",
            )?,
        }),
        other => Err(format!(
            "Subcommand history tidak dikenal: '{other}'. Gunakan 'list', 'show', atau 'rollback'."
        )),
    }
}

fn parse_power(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "power", "enteng-cli power list")?;
    match sub {
        "list" => {
            no_extra(tail, "enteng-cli power list")?;
            Ok(CliCommand::PowerList)
        }
        "set" => Ok(CliCommand::PowerSet {
            guid: join_value(tail, "GUID power plan", "enteng-cli power set <guid>")?,
        }),
        other => Err(format!(
            "Subcommand power tidak dikenal: '{other}'. Gunakan 'list' atau 'set'."
        )),
    }
}

fn parse_restore_point(rest: &[String]) -> Result<CliCommand, String> {
    let (sub, tail) = require_subcommand(rest, "restore-point", "enteng-cli restore-point list")?;
    match sub {
        "list" => {
            no_extra(tail, "enteng-cli restore-point list")?;
            Ok(CliCommand::RestorePointList)
        }
        "create" => Ok(CliCommand::RestorePointCreate {
            description: join_value(
                tail,
                "Deskripsi restore point",
                "enteng-cli restore-point create \"Sebelum optimasi\"",
            )?,
        }),
        other => Err(format!(
            "Subcommand restore-point tidak dikenal: '{other}'. Gunakan 'list' atau 'create'."
        )),
    }
}

pub fn help_text() -> String {
    format!(
        r#"EntengRS CLI {version} — utilitas Windows (wajib Administrator)

PENGGUNAAN:
  enteng-cli [opsi global] <perintah> [subcommand] [argumen]

OPSI GLOBAL:
  --json            Keluaran berformat JSON (untuk skrip/otomasi)
  -y, --yes         Lewati konfirmasi interaktif
  --elevate         Buka ulang lewat prompt UAC sebagai Administrator
  --pause           Tunggu Enter sebelum keluar (berguna saat jendela baru)
  --lang <id|en>    Bahasa keluaran (default: preferensi aplikasi)
  -h, --help        Tampilkan bantuan ini
  -V, --version     Tampilkan versi

PERINTAH:
  scan                                    Pemindaian baca-saja + skor kesehatan
  tweaks list                             Daftar katalog tweak
  tweaks apply <id>                       Terapkan satu tweak
  tweaks preset <safe|balanced|max>       Terapkan preset tweak
  startup list                            Daftar item startup
  startup disable <nama>                  Nonaktifkan item startup
  debloat list                            Daftar paket UWP + klasifikasi
  debloat remove <nama|package>           Hapus paket UWP kategori aman
  cleaner scan                            Pindai 6 kategori pembersih
  cleaner run <kategori>                  Pindahkan file kategori ke Recycle Bin
  repair integrity <sfc|dism|chkdsk> [C:] Jalankan alat integritas (progres live)
  repair windows-update                   Reset komponen Windows Update
  repair network                          Flush DNS + reset Winsock/TCP-IP
  repair shell                            Mulai ulang Explorer + karantina cache
  dns show                                Lihat server DNS aktif
  dns ping                                Uji latensi penyedia DNS preset
  dns flush                               Bersihkan cache resolver DNS
  dns set <primary> [secondary]           Terapkan DNS kustom
  dns reset                               Kembalikan DNS ke DHCP
  history list                            Lihat riwayat sesi
  history show <sesi>                     Lihat detail aksi, event, cadangan
  history rollback <aksi>                 Urungkan aksi yang didukung
  power list                              Lihat power plan
  power set <guid>                        Ganti power plan aktif
  restore-point list                      Lihat restore point
  restore-point create <deskripsi>        Buat restore point baru

CONTOH:
  enteng-cli scan --json
  enteng-cli tweaks preset balanced --yes
  enteng-cli cleaner run temp --yes
  enteng-cli repair integrity sfc
  enteng-cli history rollback 3

Semua perintah operasional wajib dijalankan sebagai Administrator. Jika belum,
buka PowerShell/CMD sebagai Administrator atau tambahkan --elevate.
"#,
        version = env!("CARGO_PKG_VERSION")
    )
}

fn configure_console() {
    // Windows consoles default to a legacy code page; switch to UTF-8 so Indonesian
    // text and symbols print correctly from both PowerShell and CMD.
    unsafe {
        windows_sys::Win32::System::Console::SetConsoleOutputCP(65001);
        windows_sys::Win32::System::Console::SetConsoleCP(65001);
    }
}

fn wait_for_enter() {
    println!();
    print!("Tekan Enter untuk keluar...");
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().read_line(&mut line);
}

/// CLI entry point. Returns the process exit code: 0 sukses, 1 gagal, 2 kesalahan
/// penggunaan atau bukan Administrator.
pub fn run(args: Vec<String>) -> i32 {
    configure_console();

    let opts = match parse_args(&args) {
        Ok(opts) => opts,
        Err(err) => {
            eprintln!("Kesalahan: {err}");
            eprintln!("Jalankan 'enteng-cli --help' untuk melihat daftar perintah.");
            return 2;
        }
    };

    match opts.command {
        CliCommand::Help => {
            println!("{}", help_text());
            return 0;
        }
        CliCommand::Version => {
            println!("enteng-cli {}", env!("CARGO_PKG_VERSION"));
            return 0;
        }
        _ => {}
    }

    if !is_elevated() {
        if opts.elevate {
            let mut relaunch_args: Vec<String> = Vec::new();
            let mut has_pause = false;
            for arg in &args {
                if arg == "--elevate" {
                    continue;
                }
                if arg == "--pause" {
                    has_pause = true;
                }
                relaunch_args.push(arg.clone());
            }
            if !has_pause {
                relaunch_args.push("--pause".to_string());
            }
            println!("Meminta hak Administrator (UAC)...");
            return match relaunch_with_args_as_administrator(&relaunch_args) {
                Ok(()) => 0,
                Err(err) => {
                    eprintln!("Gagal membuka ulang sebagai Administrator: {err}");
                    2
                }
            };
        }
        eprintln!("EntengRS CLI harus dijalankan sebagai Administrator.");
        eprintln!(
            "Buka PowerShell/CMD sebagai Administrator, atau tambahkan --elevate untuk memunculkan prompt UAC."
        );
        if opts.pause {
            wait_for_enter();
        }
        return 2;
    }

    let code = match execute(&opts) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Gagal: {err}");
            1
        }
    };
    if opts.pause {
        wait_for_enter();
    }
    code
}

struct CliContext<'a> {
    opts: &'a CliOptions,
    paths: &'a AppPaths,
    db: &'a Database,
    bm: &'a BackupManager,
    lang: Language,
}

impl CliContext<'_> {
    fn confirm(&self, prompt: &str) -> Result<(), String> {
        if self.opts.yes {
            return Ok(());
        }
        print!("{prompt} [y/N]: ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        let read = io::stdin().read_line(&mut line).unwrap_or(0);
        let answer = line.trim().to_ascii_lowercase();
        if read > 0 && matches!(answer.as_str(), "y" | "ya" | "yes") {
            Ok(())
        } else {
            Err("Dibatalkan oleh pengguna.".to_string())
        }
    }

    fn print_json<T: Serialize>(&self, value: &T) -> Result<(), String> {
        let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
        println!("{text}");
        Ok(())
    }

    fn finish_session(&self, session_id: i64, status: &str, summary: &serde_json::Value) {
        let _ = self
            .db
            .finish_session(session_id, status, &summary.to_string());
    }

    fn cmd_scan(&self) -> Result<(), String> {
        let snapshot = WindowsDiagnosticsCollector
            .collect()
            .map_err(|e| e.to_string())?;
        let report = evaluate_snapshot(&snapshot, self.lang);
        if self.opts.json {
            return self.print_json(&serde_json::json!({
                "score": report.score,
                "status": report.status_label,
                "ram_used_mb": snapshot.memory.used_mb,
                "ram_total_mb": snapshot.memory.total_mb,
                "process_count": snapshot.process_count,
                "startup_count": snapshot.startup_entries.len(),
                "uwp_count": snapshot.uwp_apps.len(),
                "findings": &report.findings,
                "recommendations": &report.recommendations,
            }));
        }
        println!("EntengRS — Pemindaian Sistem");
        println!("Skor kesehatan : {}/100", report.score);
        println!("Status         : {}", report.status_label);
        println!(
            "RAM            : {} / {} MB",
            snapshot.memory.used_mb, snapshot.memory.total_mb
        );
        println!("Proses         : {}", snapshot.process_count);
        println!("Startup        : {} entri", snapshot.startup_entries.len());
        println!("Paket UWP      : {}", snapshot.uwp_apps.len());
        println!();
        println!("Temuan ({}):", report.findings.len());
        if report.findings.is_empty() {
            println!("  (tidak ada temuan)");
        }
        for finding in &report.findings {
            println!(
                "  - [{:?}] {}: {}",
                finding.severity, finding.title, finding.detail
            );
        }
        if !report.recommendations.is_empty() {
            println!();
            println!("Rekomendasi ({}):", report.recommendations.len());
            for rec in &report.recommendations {
                println!("  - {} — {}", rec.title, rec.rationale);
            }
        }
        Ok(())
    }

    fn cmd_tweaks_list(&self) -> Result<(), String> {
        let os_build = WindowsCapabilities::detect_current().os_build;
        let items = localized_tweaks_catalog(self.lang);
        if self.opts.json {
            let list: Vec<serde_json::Value> = items
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "id": t.id,
                        "title": t.title,
                        "category": format!("{:?}", t.category),
                        "risk": format!("{:?}", t.risk),
                        "supported": os_build >= t.min_windows_build,
                        "requires_admin": t.setting.reg_key.to_ascii_uppercase().starts_with("HKLM\\"),
                    })
                })
                .collect();
            return self.print_json(&serde_json::json!({
                "os_build": os_build,
                "tweaks": list,
            }));
        }
        println!("{:<30} {:<10} {:<8} JUDUL", "ID", "RISIKO", "STATUS");
        for t in &items {
            let supported = if os_build >= t.min_windows_build {
                "ya"
            } else {
                "tidak"
            };
            println!(
                "{:<30} {:<10} {:<8} {}",
                t.id,
                format!("{:?}", t.risk),
                supported,
                t.title
            );
        }
        println!();
        println!("Total: {} tweak.", items.len());
        Ok(())
    }

    fn cmd_tweaks_apply(&self, id: &str) -> Result<(), String> {
        let tweak = localized_tweaks_catalog(self.lang)
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| tr_args(self.lang, "err.tweak_not_found", &[("id", id)]))?;
        let os_build = WindowsCapabilities::detect_current().os_build;
        if os_build < tweak.min_windows_build {
            return Err(tr_args(
                self.lang,
                "err.tweak_win11_only",
                &[
                    ("title", &tweak.title),
                    ("min", &tweak.min_windows_build.to_string()),
                    ("build", &os_build.to_string()),
                ],
            ));
        }
        if !self.opts.json {
            println!("Tweak    : {}", tweak.title);
            println!("Dampak   : {}", tweak.description);
            println!("Rollback : {}", tweak.rollback_note);
            println!(
                "Target   : {}\\{}",
                tweak.setting.reg_key, tweak.setting.reg_value
            );
        }
        self.confirm("Terapkan tweak ini?")?;
        let sid = self
            .db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        match apply_setting_change(
            self.db,
            self.bm,
            &WindowsSettingsAdapter,
            sid,
            &tweak.setting,
        ) {
            Ok(action_id) => {
                self.finish_session(
                    sid,
                    "succeeded",
                    &serde_json::json!({ "tweak_id": tweak.id }),
                );
                if self.opts.json {
                    return self.print_json(&serde_json::json!({
                        "session_id": sid,
                        "action_id": action_id,
                        "status": "succeeded",
                        "tweak_id": tweak.id,
                    }));
                }
                println!(
                    "Berhasil diterapkan. action_id={action_id} (urungkan: enteng-cli history rollback {action_id})."
                );
                Ok(())
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_tweaks_preset(&self, preset: PresetLevel) -> Result<(), String> {
        let os_build = WindowsCapabilities::detect_current().os_build;
        let targets: Vec<_> = localized_tweaks_catalog(self.lang)
            .into_iter()
            .filter(|t| os_build >= t.min_windows_build)
            .filter(|t| match preset {
                PresetLevel::Safe => matches!(t.risk, TweakRisk::Safe),
                PresetLevel::Balanced => matches!(t.risk, TweakRisk::Safe | TweakRisk::Balanced),
                PresetLevel::MaxPerformance => true,
            })
            .collect();
        if targets.is_empty() {
            return Err("Tidak ada tweak yang cocok untuk preset ini.".to_string());
        }
        if !self.opts.json {
            println!(
                "Preset {:?}: {} tweak akan diterapkan.",
                preset,
                targets.len()
            );
        }
        self.confirm("Terapkan preset ini?")?;
        let collector = SystemMetricsCollector;
        let before = collector.collect().map_err(|e| e.to_string())?;
        let sid = self
            .db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        let mut applied = 0usize;
        let mut failed = 0usize;
        let mut errors = Vec::new();
        for tweak in &targets {
            match apply_setting_change(
                self.db,
                self.bm,
                &WindowsSettingsAdapter,
                sid,
                &tweak.setting,
            ) {
                Ok(_) => applied += 1,
                Err(err) => {
                    failed += 1;
                    errors.push(format!("{}: {err}", tweak.title));
                }
            }
        }
        let after = collector.collect().unwrap_or_else(|_| before.clone());
        let metrics = compute_optimization_metrics(
            preset,
            before.memory.used_mb,
            after.memory.used_mb,
            before.process_count,
            after.process_count,
            0,
        );
        let status = if failed == 0 {
            "succeeded"
        } else if applied > 0 {
            "partial_failed"
        } else {
            "failed"
        };
        self.finish_session(
            sid,
            status,
            &serde_json::json!({
                "preset": format!("{preset:?}"),
                "total": targets.len(),
                "applied": applied,
                "failed": failed,
                "metrics": &metrics,
            }),
        );
        if self.opts.json {
            self.print_json(&serde_json::json!({
                "session_id": sid,
                "preset": format!("{preset:?}"),
                "total": targets.len(),
                "applied": applied,
                "failed": failed,
                "status": status,
                "metrics": metrics,
                "errors": errors,
            }))?;
        } else {
            println!(
                "Preset {:?}: {}/{} tweak berhasil, {} gagal (sesi {}).",
                preset,
                applied,
                targets.len(),
                failed,
                sid
            );
            println!(
                "Metrik: RAM {} -> {} MB, proses {} -> {}.",
                before.memory.used_mb,
                after.memory.used_mb,
                before.process_count,
                after.process_count
            );
            for message in &errors {
                println!("  - {message}");
            }
        }
        if failed > 0 && applied == 0 {
            Err(format!("{failed} tweak gagal diterapkan."))
        } else {
            Ok(())
        }
    }

    fn cmd_startup_list(&self) -> Result<(), String> {
        let entries = collect_startup_entries();
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "entries": entries }));
        }
        if entries.is_empty() {
            println!("Tidak ada item startup yang terdeteksi.");
            return Ok(());
        }
        println!("{:<30} {:<14} PERINTAH", "NAMA", "SUMBER");
        for entry in &entries {
            println!(
                "{:<30} {:<14} {}",
                entry.name,
                format!("{:?}", entry.source),
                entry.command
            );
        }
        Ok(())
    }

    fn cmd_startup_disable(&self, name: &str) -> Result<(), String> {
        let entries = collect_startup_entries();
        let matches: Vec<_> = entries
            .iter()
            .filter(|e| e.name.eq_ignore_ascii_case(name))
            .collect();
        let entry = match matches.len() {
            0 => {
                return Err(format!(
                    "Item startup '{name}' tidak ditemukan. Jalankan 'enteng-cli startup list'."
                ))
            }
            1 => matches[0],
            _ => {
                return Err(format!(
                "Ditemukan lebih dari satu item startup bernama '{name}'. Gunakan nama yang unik."
            ))
            }
        };
        let target = startup_target_from_location(&entry.location, &entry.name, &entry.command);
        if matches!(target, StartupTarget::StartupFolder { .. })
            && !is_startup_folder_location(&entry.location)
        {
            return Err(format!(
                "Lokasi startup tidak valid untuk target folder: '{}'.",
                entry.location
            ));
        }
        if !self.opts.json {
            println!("Item     : {}", entry.name);
            println!("Lokasi   : {}", entry.location);
            println!("Perintah : {}", entry.command);
        }
        self.confirm("Nonaktifkan item startup ini?")?;
        let sid = self
            .db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        match disable_startup_target(self.db, self.bm, &WindowsStartupAdapter, sid, &target) {
            Ok(action_id) => {
                self.finish_session(sid, "succeeded", &serde_json::json!({ "name": entry.name }));
                if self.opts.json {
                    return self.print_json(&serde_json::json!({
                        "session_id": sid,
                        "action_id": action_id,
                        "status": "succeeded",
                        "name": entry.name,
                    }));
                }
                println!(
                    "Item startup dinonaktifkan. action_id={action_id} (urungkan: enteng-cli history rollback {action_id})."
                );
                Ok(())
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_debloat_list(&self) -> Result<(), String> {
        let apps = collect_uwp_apps();
        let classified: Vec<serde_json::Value> = apps
            .iter()
            .map(|app| {
                serde_json::json!({
                    "name": app.name,
                    "package_full_name": app.package_full_name,
                    "publisher": app.publisher,
                    "classification": classify_package(&app.name),
                })
            })
            .collect();
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "packages": classified }));
        }
        println!("{:<40} {:<12} PACKAGE FULL NAME", "PAKET", "STATUS");
        for app in &apps {
            println!(
                "{:<40} {:<12} {}",
                app.name,
                classify_package(&app.name),
                app.package_full_name
            );
        }
        println!();
        println!("Total: {} paket.", apps.len());
        Ok(())
    }

    fn cmd_debloat_remove(&self, query: &str) -> Result<(), String> {
        let apps = collect_uwp_apps();
        let exact: Vec<_> = apps
            .iter()
            .filter(|a| {
                a.name.eq_ignore_ascii_case(query)
                    || a.package_full_name.eq_ignore_ascii_case(query)
            })
            .collect();
        let candidates: Vec<_> = if exact.is_empty() {
            let lower = query.to_ascii_lowercase();
            apps.iter()
                .filter(|a| {
                    a.name.to_ascii_lowercase().contains(&lower)
                        || a.package_full_name.to_ascii_lowercase().contains(&lower)
                })
                .collect()
        } else {
            exact
        };
        let app = match candidates.len() {
            0 => {
                return Err(format!(
                    "Paket '{query}' tidak ditemukan. Jalankan 'enteng-cli debloat list'."
                ))
            }
            1 => candidates[0],
            _ => {
                return Err(format!(
                    "Lebih dari satu paket cocok dengan '{query}'. Gunakan nama package full name."
                ))
            }
        };
        match classify_package(&app.name) {
            "protected" => {
                return Err(format!(
                    "Paket '{}' adalah komponen sistem yang dilindungi dan tidak boleh dihapus.",
                    app.name
                ))
            }
            "advanced" => {
                return Err(format!(
                    "Paket '{}' bukan kategori Safe; penghapusan diblokir.",
                    app.name
                ))
            }
            _ => {}
        }
        if !self.opts.json {
            println!("Paket : {}", app.name);
            println!("Full  : {}", app.package_full_name);
        }
        self.confirm("Hapus paket UWP ini?")?;
        let sid = self
            .db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        let pkg = AppxPackageEntry {
            name: app.name.clone(),
            package_full_name: app.package_full_name.clone(),
            category: AppxCategory::Safe,
            install_manifest_path: None,
        };
        match debloat_appx_package(self.db, self.bm, &WindowsAppxAdapter, sid, &pkg) {
            Ok(action_id) => {
                self.finish_session(sid, "succeeded", &serde_json::json!({ "name": app.name }));
                if self.opts.json {
                    return self.print_json(&serde_json::json!({
                        "session_id": sid,
                        "action_id": action_id,
                        "status": "succeeded",
                        "name": app.name,
                        "package_full_name": app.package_full_name,
                    }));
                }
                println!(
                    "Paket dihapus. action_id={action_id} (pulihkan: enteng-cli history rollback {action_id})."
                );
                Ok(())
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_cleaner_scan(&self) -> Result<(), String> {
        let categories = scan_cleaner_categories();
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "categories": categories }));
        }
        println!("{:<16} {:>6} {:>12}  NAMA", "ID", "FILE", "UKURAN");
        for cat in &categories {
            println!(
                "{:<16} {:>6} {:>12}  {}",
                cat.id,
                cat.file_count,
                format_bytes(cat.total_bytes),
                cat.name
            );
        }
        Ok(())
    }

    fn cmd_cleaner_run(&self, category_id: &str) -> Result<(), String> {
        let category_id = category_id.trim().to_ascii_lowercase();
        if category_id == "recycle_bin" {
            return Err(tr(self.lang, "err.recycle_bin_again"));
        }
        let categories = scan_cleaner_categories();
        let cat = categories
            .iter()
            .find(|c| c.id.eq_ignore_ascii_case(&category_id))
            .ok_or_else(|| {
                let ids: Vec<&str> = categories.iter().map(|c| c.id.as_str()).collect();
                format!(
                    "Kategori cleaner tidak dikenal: '{category_id}'. Pilihan: {}.",
                    ids.join(", ")
                )
            })?;
        let roots = cleaner_allowed_roots();
        let paths: Vec<PathBuf> = cat
            .file_paths
            .iter()
            .filter(|p| is_allowed_cleaner_path(p, &roots))
            .cloned()
            .collect();
        if paths.is_empty() {
            println!(
                "Tidak ada file yang dapat dibersihkan pada kategori '{}'.",
                cat.name
            );
            return Ok(());
        }
        if !self.opts.json {
            println!("Kategori : {} ({})", cat.name, cat.id);
            println!("File     : {}", paths.len());
            println!("Ukuran   : {}", format_bytes(cat.total_bytes));
        }
        self.confirm("Pindahkan file kategori ini ke Recycle Bin?")?;
        let cleanup_category = match category_id.as_str() {
            "temp" | "prefetch" => CleanupCategory::TempFiles,
            "windows_update" => CleanupCategory::WindowsUpdateCache,
            "thumbnails" => CleanupCategory::BrowserAndShaderCache,
            _ => CleanupCategory::OldLogs,
        };
        let sid = self
            .db
            .create_session("lightener", "running", "{}")
            .map_err(|e| e.to_string())?;
        match cleanup_to_recycle_bin(self.db, sid, cleanup_category, &paths) {
            Ok(res) => {
                self.finish_session(
                    sid,
                    "succeeded",
                    &serde_json::to_value(&res).unwrap_or_else(|_| serde_json::json!({})),
                );
                if self.opts.json {
                    return self.print_json(&res);
                }
                println!(
                    "{} file ({}) dipindahkan ke Recycle Bin; {} dilewati. action_id={}.",
                    res.files_moved,
                    format_bytes(res.bytes_reclaimed),
                    res.files_skipped,
                    res.action_id
                );
                Ok(())
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_repair_integrity(&self, tool: IntegrityTool, drive: Option<&str>) -> Result<(), String> {
        if !self.opts.json {
            println!(
                "Alat integritas : {}",
                match tool {
                    IntegrityTool::Sfc => "SFC (/scannow)",
                    IntegrityTool::Dism => "DISM (/RestoreHealth)",
                    IntegrityTool::ChkdskReadOnly => "CHKDSK (baca-saja)",
                }
            );
            if let Some(drive) = drive {
                println!("Drive           : {drive}");
            }
        }
        self.confirm("Jalankan alat integritas ini?")?;
        let sid = self
            .db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        let ctx = IntegrityContext {
            db: self.db,
            backup_mgr: self.bm,
            runner: &SystemCommandRunner,
            session_id: sid,
            lang: self.lang,
        };
        let json = self.opts.json;
        let mut on_progress = |progress: &RepairProgress| {
            if json {
                return;
            }
            match progress {
                RepairProgress::Percentage { percent, message } => {
                    println!("[{percent:>5.1}%] {message}")
                }
                RepairProgress::Activity { message } => println!("[  ...  ] {message}"),
            }
        };
        let result = ctx.run_streaming(tool, drive, "{}", &mut on_progress);
        match result {
            Ok(summary) => {
                let status = if summary.succeeded {
                    "succeeded"
                } else {
                    "failed"
                };
                self.finish_session(
                    sid,
                    status,
                    &serde_json::to_value(&summary).unwrap_or_else(|_| serde_json::json!({})),
                );
                if self.opts.json {
                    self.print_json(&summary)?;
                } else {
                    println!();
                    println!("{}", summary.summary);
                    for step in &summary.next_steps {
                        println!("  - {step}");
                    }
                }
                if summary.succeeded {
                    Ok(())
                } else {
                    Err(format!(
                        "Alat integritas selesai dengan exit code {}.",
                        summary.exit_code
                    ))
                }
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_repair_windows_update(&self) -> Result<(), String> {
        if !self.opts.json {
            println!(
                "Menghentikan wuauserv/bits, mencadangkan SoftwareDistribution & Catroot2, lalu memulai ulang layanan."
            );
        }
        self.confirm("Lanjutkan reset Windows Update?")?;
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let sd = PathBuf::from(&sys_root).join("SoftwareDistribution");
        let cr = PathBuf::from(&sys_root).join("System32").join("catroot2");
        let sid = self
            .db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        match repair_windows_update(self.db, self.bm, &SystemCommandRunner, sid, &sd, &cr) {
            Ok(res) => {
                let status = if res.reboot_required {
                    "waiting_reboot"
                } else if res.succeeded {
                    "succeeded"
                } else {
                    "failed"
                };
                self.finish_session(
                    sid,
                    status,
                    &serde_json::to_value(&res).unwrap_or_else(|_| serde_json::json!({})),
                );
                if self.opts.json {
                    self.print_json(&res)?;
                } else {
                    println!(
                        "Reset Windows Update selesai (status: {status}, {} folder dicadangkan).",
                        res.renamed_dirs.len()
                    );
                }
                if status == "failed" {
                    Err(tr(self.lang, "msg.wu_failed"))
                } else {
                    Ok(())
                }
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_repair_network(&self) -> Result<(), String> {
        if !self.opts.json {
            println!("Flush DNS, reset Winsock, dan reset TCP/IP.");
        }
        self.confirm("Lanjutkan perbaikan jaringan?")?;
        let sid = self
            .db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        match repair_network(
            self.db,
            self.bm,
            &SystemCommandRunner,
            &SystemConnectivityProbe,
            sid,
            self.lang,
        ) {
            Ok(res) => {
                let all_ok = res.dns_flushed && res.winsock_reset && res.tcpip_reset;
                let status = if res.reboot_required {
                    "waiting_reboot"
                } else if all_ok {
                    "succeeded"
                } else {
                    "failed"
                };
                self.finish_session(
                    sid,
                    status,
                    &serde_json::to_value(&res).unwrap_or_else(|_| serde_json::json!({})),
                );
                if self.opts.json {
                    self.print_json(&res)?;
                } else {
                    println!("{}", res.summary);
                    println!(
                        "flushdns={} winsock={} tcpip={} reboot_required={}",
                        res.dns_flushed, res.winsock_reset, res.tcpip_reset, res.reboot_required
                    );
                }
                if status == "failed" {
                    Err(res.summary)
                } else {
                    Ok(())
                }
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_repair_shell(&self) -> Result<(), String> {
        if !self.opts.json {
            println!("Memulai ulang Explorer dan memindahkan cache bermasalah ke karantina.");
        }
        self.confirm("Lanjutkan perbaikan shell?")?;
        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let explorer_dir = PathBuf::from(local_app)
            .join("Microsoft")
            .join("Windows")
            .join("Explorer");
        let mut cache_files = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&explorer_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("iconcache_") || name.starts_with("thumbcache_") {
                    cache_files.push(entry.path());
                }
            }
        }
        let sid = self
            .db
            .create_session("repair", "running", "{}")
            .map_err(|e| e.to_string())?;
        match repair_shell_and_cache(
            self.db,
            self.bm,
            &SystemCommandRunner,
            &self.paths.quarantine_dir,
            sid,
            &cache_files,
            true,
        ) {
            Ok(res) => {
                let status = if res.explorer_restarted {
                    "succeeded"
                } else {
                    "failed"
                };
                self.finish_session(
                    sid,
                    status,
                    &serde_json::to_value(&res).unwrap_or_else(|_| serde_json::json!({})),
                );
                if self.opts.json {
                    self.print_json(&res)?;
                } else if res.explorer_restarted {
                    println!(
                        "Perbaikan shell selesai; {} file cache dikarantina. action_id={}.",
                        res.cache_files_quarantined, res.action_id
                    );
                } else {
                    println!("{}", tr(self.lang, "msg.shell_failed"));
                }
                if res.explorer_restarted {
                    Ok(())
                } else {
                    Err(tr(self.lang, "msg.shell_failed"))
                }
            }
            Err(err) => {
                self.finish_session(
                    sid,
                    "failed",
                    &serde_json::json!({ "error": err.to_string() }),
                );
                Err(err.to_string())
            }
        }
    }

    fn cmd_dns_show(&self) -> Result<(), String> {
        let servers = get_current_dns_servers(&SystemCommandRunner);
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "servers": servers }));
        }
        if servers.is_empty() {
            println!("Tidak ada server DNS yang terdeteksi.");
        } else {
            println!("Server DNS aktif:");
            for server in &servers {
                println!("  - {server}");
            }
        }
        Ok(())
    }

    fn cmd_dns_ping(&self) -> Result<(), String> {
        let results = ping_dns_providers();
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "providers": results }));
        }
        println!("{:<14} {:<16} {:<10} STATUS", "PENYEDIA", "DNS", "LATENSI");
        for item in &results {
            let latency = item
                .latency_ms
                .map(|ms| format!("{ms} ms"))
                .unwrap_or_else(|| "-".to_string());
            println!(
                "{:<14} {:<16} {:<10} {}",
                item.name,
                item.primary,
                latency,
                if item.reachable { "OK" } else { "tidak" }
            );
        }
        Ok(())
    }

    fn cmd_dns_set(&self, primary: &str, secondary: Option<&str>) -> Result<(), String> {
        validate_ipv4(primary).map_err(|e| e.to_string())?;
        if let Some(secondary) = secondary {
            validate_ipv4(secondary).map_err(|e| e.to_string())?;
        }
        if !self.opts.json {
            println!(
                "DNS baru: primary={primary}, secondary={}",
                secondary.unwrap_or("-")
            );
        }
        self.confirm("Terapkan konfigurasi DNS ini?")?;
        let message = apply_dns_servers(&SystemCommandRunner, primary, secondary, self.lang)
            .map_err(|e| e.to_string())?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({
                "primary": primary,
                "secondary": secondary,
                "message": message,
            }));
        }
        println!("{message}");
        Ok(())
    }

    fn cmd_dns_reset(&self) -> Result<(), String> {
        self.confirm("Kembalikan DNS ke DHCP otomatis?")?;
        let message =
            reset_dns_to_dhcp(&SystemCommandRunner, self.lang).map_err(|e| e.to_string())?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "message": message }));
        }
        println!("{message}");
        Ok(())
    }

    fn cmd_dns_flush(&self) -> Result<(), String> {
        let message =
            flush_dns_cache(&SystemCommandRunner, self.lang).map_err(|e| e.to_string())?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "message": message }));
        }
        println!("{message}");
        Ok(())
    }

    fn cmd_history_list(&self) -> Result<(), String> {
        let sessions = self.db.list_sessions().map_err(|e| e.to_string())?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "sessions": sessions }));
        }
        if sessions.is_empty() {
            println!("Belum ada riwayat sesi.");
            return Ok(());
        }
        println!(
            "{:<6} {:<12} {:<16} {:<24} SELESAI",
            "ID", "JENIS", "STATUS", "MULAI"
        );
        for s in &sessions {
            println!(
                "{:<6} {:<12} {:<16} {:<24} {}",
                s.id,
                s.kind,
                s.status,
                s.started_at,
                s.finished_at.as_deref().unwrap_or("-")
            );
        }
        Ok(())
    }

    fn cmd_history_show(&self, session_id: i64) -> Result<(), String> {
        let actions = self
            .db
            .list_actions_for_session(session_id)
            .map_err(|e| e.to_string())?;
        let mut details = Vec::new();
        for action in &actions {
            let events = self
                .db
                .list_events_for_action(action.id)
                .map_err(|e| e.to_string())?;
            let backups = self
                .db
                .list_backups_for_action(action.id)
                .map_err(|e| e.to_string())?;
            details.push(serde_json::json!({
                "action": action,
                "events": events,
                "backups": backups,
            }));
        }
        if self.opts.json {
            return self.print_json(&serde_json::json!({
                "session_id": session_id,
                "actions": details,
            }));
        }
        if actions.is_empty() {
            println!("Sesi {session_id} tidak memiliki aksi.");
            return Ok(());
        }
        for action in &actions {
            println!(
                "Aksi #{} — {} (status: {})",
                action.id, action.action_key, action.status
            );
            for event in self
                .db
                .list_events_for_action(action.id)
                .map_err(|e| e.to_string())?
            {
                println!("  [{}] {} {}", event.created_at, event.level, event.message);
            }
            let backups = self
                .db
                .list_backups_for_action(action.id)
                .map_err(|e| e.to_string())?;
            if !backups.is_empty() {
                println!(
                    "  Cadangan: {}",
                    backups
                        .iter()
                        .map(|b| format!("{}={}", b.kind, b.status))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            println!();
        }
        Ok(())
    }

    fn cmd_history_rollback(&self, action_id: i64) -> Result<(), String> {
        let action = self
            .db
            .get_action(action_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                tr_args(
                    self.lang,
                    "err.action_id_not_found",
                    &[("id", &action_id.to_string())],
                )
            })?;
        if !self.opts.json {
            println!(
                "Aksi #{} — {} (status: {})",
                action.id, action.action_key, action.status
            );
        }
        self.confirm("Urungkan aksi ini?")?;
        let message = rollback_action(self.db, self.bm, action_id, self.lang)?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({
                "action_id": action_id,
                "action_key": action.action_key,
                "message": message,
            }));
        }
        println!("{message}");
        Ok(())
    }

    fn cmd_power_list(&self) -> Result<(), String> {
        let plans = list_power_plans(&SystemCommandRunner);
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "plans": plans }));
        }
        for plan in &plans {
            println!(
                "{} {} — {}",
                if plan.active { "*" } else { " " },
                plan.guid,
                plan.name
            );
        }
        Ok(())
    }

    fn cmd_power_set(&self, guid: &str) -> Result<(), String> {
        if !is_valid_guid(guid) {
            return Err(format!("GUID power plan tidak valid: '{guid}'."));
        }
        self.confirm("Ganti power plan aktif?")?;
        set_power_plan(&SystemCommandRunner, guid).map_err(|e| e.to_string())?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "guid": guid, "status": "succeeded" }));
        }
        println!("Power plan berhasil diubah.");
        Ok(())
    }

    fn cmd_restore_point_list(&self) -> Result<(), String> {
        let points = list_system_restore_points(&SystemCommandRunner);
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "restore_points": points }));
        }
        if points.is_empty() {
            println!("Tidak ada restore point yang terdeteksi.");
            return Ok(());
        }
        for point in &points {
            println!(
                "#{} — {} ({})",
                point.sequence_number, point.description, point.creation_time
            );
        }
        Ok(())
    }

    fn cmd_restore_point_create(&self, description: &str) -> Result<(), String> {
        self.confirm(&format!("Buat restore point '{description}'?"))?;
        let name = WindowsRestorePointProvider
            .create_restore_point(description)
            .map_err(|e| e.to_string())?;
        if self.opts.json {
            return self.print_json(&serde_json::json!({ "name": name }));
        }
        println!("Restore point dibuat: {name}");
        Ok(())
    }
}

fn classify_package(name: &str) -> &'static str {
    if is_protected_package(name) {
        "protected"
    } else if is_safe_debloat_package(name) {
        "safe"
    } else {
        "advanced"
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

fn execute(opts: &CliOptions) -> Result<(), String> {
    let paths = AppPaths::resolve().map_err(|e| e.to_string())?;
    let db = Database::open(&paths.db_path).map_err(|e| e.to_string())?;
    let _ = reconcile_interrupted_sessions(&db);
    let bm = BackupManager::new(
        paths.backups_dir.clone(),
        Box::new(WindowsRestorePointProvider),
    );
    let prefs = Preferences::load(&paths.preferences_path);
    let lang = opts.lang.unwrap_or(prefs.language);
    let ctx = CliContext {
        opts,
        paths: &paths,
        db: &db,
        bm: &bm,
        lang,
    };

    match &opts.command {
        CliCommand::Help | CliCommand::Version => Ok(()),
        CliCommand::Scan => ctx.cmd_scan(),
        CliCommand::TweaksList => ctx.cmd_tweaks_list(),
        CliCommand::TweaksApply { id } => ctx.cmd_tweaks_apply(id),
        CliCommand::TweaksPreset { preset } => ctx.cmd_tweaks_preset(*preset),
        CliCommand::StartupList => ctx.cmd_startup_list(),
        CliCommand::StartupDisable { name } => ctx.cmd_startup_disable(name),
        CliCommand::DebloatList => ctx.cmd_debloat_list(),
        CliCommand::DebloatRemove { package } => ctx.cmd_debloat_remove(package),
        CliCommand::CleanerScan => ctx.cmd_cleaner_scan(),
        CliCommand::CleanerRun { category } => ctx.cmd_cleaner_run(category),
        CliCommand::RepairIntegrity { tool, drive } => {
            ctx.cmd_repair_integrity(*tool, drive.as_deref())
        }
        CliCommand::RepairWindowsUpdate => ctx.cmd_repair_windows_update(),
        CliCommand::RepairNetwork => ctx.cmd_repair_network(),
        CliCommand::RepairShell => ctx.cmd_repair_shell(),
        CliCommand::DnsShow => ctx.cmd_dns_show(),
        CliCommand::DnsPing => ctx.cmd_dns_ping(),
        CliCommand::DnsSet { primary, secondary } => ctx.cmd_dns_set(primary, secondary.as_deref()),
        CliCommand::DnsReset => ctx.cmd_dns_reset(),
        CliCommand::DnsFlush => ctx.cmd_dns_flush(),
        CliCommand::HistoryList => ctx.cmd_history_list(),
        CliCommand::HistoryShow { session_id } => ctx.cmd_history_show(*session_id),
        CliCommand::HistoryRollback { action_id } => ctx.cmd_history_rollback(*action_id),
        CliCommand::PowerList => ctx.cmd_power_list(),
        CliCommand::PowerSet { guid } => ctx.cmd_power_set(guid),
        CliCommand::RestorePointList => ctx.cmd_restore_point_list(),
        CliCommand::RestorePointCreate { description } => ctx.cmd_restore_point_create(description),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_scan_with_global_flags_in_any_position() {
        let opts = parse_args(&args(&["scan", "--json", "--lang", "en"])).unwrap();
        assert!(opts.json);
        assert_eq!(opts.lang, Some(Language::En));
        assert_eq!(opts.command, CliCommand::Scan);
        assert!(opts.command.requires_admin());

        let opts = parse_args(&args(&["--yes", "--lang=id", "scan"])).unwrap();
        assert!(opts.yes);
        assert_eq!(opts.lang, Some(Language::Id));
        assert_eq!(opts.command, CliCommand::Scan);
    }

    #[test]
    fn parses_tweak_commands_and_presets() {
        let opts = parse_args(&args(&["tweaks", "apply", "svc-diagtrack-manual"])).unwrap();
        assert_eq!(
            opts.command,
            CliCommand::TweaksApply {
                id: "svc-diagtrack-manual".to_string()
            }
        );

        let opts = parse_args(&args(&["tweaks", "preset", "max"])).unwrap();
        assert_eq!(
            opts.command,
            CliCommand::TweaksPreset {
                preset: PresetLevel::MaxPerformance
            }
        );

        let opts = parse_args(&args(&["tweaks", "preset", "balanced", "-y"])).unwrap();
        assert!(opts.yes);
        assert_eq!(
            opts.command,
            CliCommand::TweaksPreset {
                preset: PresetLevel::Balanced
            }
        );

        assert!(parse_args(&args(&["tweaks", "preset", "turbo"])).is_err());
    }

    #[test]
    fn parses_dns_repair_and_history_commands() {
        let opts = parse_args(&args(&["dns", "set", "1.1.1.1", "1.0.0.1", "--yes"])).unwrap();
        assert_eq!(
            opts.command,
            CliCommand::DnsSet {
                primary: "1.1.1.1".to_string(),
                secondary: Some("1.0.0.1".to_string()),
            }
        );

        let opts = parse_args(&args(&["repair", "integrity", "chkdsk", "C:"])).unwrap();
        assert_eq!(
            opts.command,
            CliCommand::RepairIntegrity {
                tool: IntegrityTool::ChkdskReadOnly,
                drive: Some("C:".to_string()),
            }
        );

        let opts = parse_args(&args(&["history", "rollback", "12"])).unwrap();
        assert_eq!(opts.command, CliCommand::HistoryRollback { action_id: 12 });

        assert!(parse_args(&args(&["history", "show", "abc"])).is_err());
        assert!(parse_args(&args(&["repair", "integrity", "sfc", "ZZ:"])).is_err());
        assert!(parse_args(&args(&["repair", "integrity", "sfc", "C:", "extra"])).is_err());
    }

    #[test]
    fn parses_multi_word_arguments_and_help_without_admin() {
        let opts = parse_args(&args(&["startup", "disable", "My App"])).unwrap();
        assert_eq!(
            opts.command,
            CliCommand::StartupDisable {
                name: "My App".to_string()
            }
        );

        let opts = parse_args(&args(&["restore-point", "create", "Sebelum optimasi"])).unwrap();
        assert_eq!(
            opts.command,
            CliCommand::RestorePointCreate {
                description: "Sebelum optimasi".to_string()
            }
        );

        let help = parse_args(&args(&["--help"])).unwrap();
        assert_eq!(help.command, CliCommand::Help);
        assert!(!help.command.requires_admin());

        let version = parse_args(&args(&["-V"])).unwrap();
        assert_eq!(version.command, CliCommand::Version);
        assert!(!version.command.requires_admin());
    }

    #[test]
    fn rejects_unknown_commands_and_flags() {
        assert!(parse_args(&args(&["frobnicate"])).is_err());
        assert!(parse_args(&args(&["scan", "--bogus"])).is_err());
        assert!(parse_args(&args(&["--lang"])).is_err());
        assert!(parse_args(&args(&["scan", "extra"])).is_err());
        assert!(parse_args(&args(&["tweaks"])).is_err());
    }

    #[test]
    fn help_text_lists_every_command_group() {
        let help = help_text();
        for needle in [
            "scan",
            "tweaks apply",
            "startup disable",
            "debloat remove",
            "cleaner run",
            "repair integrity",
            "dns set",
            "history rollback",
            "power set",
            "restore-point create",
            "--elevate",
        ] {
            assert!(help.contains(needle), "help tidak memuat '{needle}'");
        }
    }
}
