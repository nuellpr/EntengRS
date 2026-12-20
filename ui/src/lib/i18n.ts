import type { Language } from "./tauri";

const ID = {
  // Sidebar / navigation
  dashboard: "Dashboard",
  tweaks: "Tweaks & Preset",
  debloat: "Debloat+",
  cleaner: "System Cleaner",
  utilities: "Utilities & Repair",
  dns: "DNS Manager",
  restore: "Riwayat & Pemulihan",
  settings: "Pengaturan",
  menuMain: "Menu Utama",
  relaunchTip: "Klik untuk membuka ulang EntengRS sebagai Administrator",
  themeDarkShort: "Gelap",
  themeLightShort: "Terang",

  // Shared actions / states
  scanPc: "Pindai PC",
  scanning: "Memindai Sistem...",
  scanningShort: "Memindai",
  readyToScan: "Siap Dipindai",
  readOnlyBadge: "Baca-Saja • Tanpa Mutasi",
  uacAdmin: "UAC: Administrator",
  uacUser: "UAC: Standard User",
  preview: "Pratinjau",
  apply: "Terapkan",
  applying: "Menerapkan...",
  rollback: "Urungkan",
  refresh: "Muat Ulang",
  darkTheme: "Obsidian Forge (Gelap)",
  lightTheme: "Alabaster Studio (Terang)",

  // Toast notifications (App.tsx)
  toastScanDone: "Pemindaian selesai — Skor Kesehatan: {score}/100",
  toastOpeningModule: "Membuka modul untuk: {title}",
  toastPresetSummary: "Preset {preset}: {detail}.",
  toastPresetApplied: "{applied}/{total} tweak berhasil diterapkan",
  toastPresetSkippedAdmin: "{count} butuh Admin",
  toastPresetFailed: "{count} gagal",
  toastPresetMetrics: "RAM dihemat {ram} MB, proses berkurang {proc}",
  toastCleanerMoved: "{files} file ({size}) dipindahkan ke Recycle Bin{skipped}.",
  toastCleanerSkipped: " ({count} file sedang dipakai/dilewati)",
  toastPowerPlanSwitched: "Power Plan berhasil diubah.",
  toastRestorePointCreated: "Restore Point dibuat: {name}",

  // Dashboard
  dashTitle: "Dashboard & Diagnostik",
  dashSubtitle:
    "Pemindaian baca-saja untuk memantau CPU, RAM, Disk, startup, dan paket UWP Windows 10/11.",
  dashStage1: "Mengumpulkan metrik CPU, RAM & Disk...",
  dashStage2: "Memeriksa entri Startup HKCU/HKLM...",
  dashStage3: "Menginventarisasi paket UWP bawaan...",
  dashStage4: "Menghitung skor kesehatan & saran...",
  dashStage5: "Pemindaian selesai!",
  dashHealthTitle: "Status Kesehatan Sistem Windows",
  dashScanningPct: "Memindai {pct}%",
  dashMemTitle: "MEMORI (RAM)",
  dashLogicalCores: "{count} logical cores",
  dashDiskFree: "bebas ({pct}%)",
  dashInventory: "INVENTARIS",
  dashStartupCount: "{count} startup",
  dashProcessCount: "{count} proses",
  dashUwpProcessSummary: "{uwp} UWP • {proc} proses",
  dashInventoryHint: "Klik Pindai PC untuk startup & UWP",
  dashFeat1Title: "Telemetri Real-Time",
  dashFeat1Desc: "Membaca beban CPU, penggunaan RAM, kapasitas disk, dan jumlah proses aktif.",
  dashFeat2Title: "Inventaris Startup & UWP",
  dashFeat2Desc: "Mendeteksi aplikasi startup HKCU/HKLM dan paket UWP bawaan secara aman.",
  dashFeat3Title: "Rekomendasi Reversible",
  dashFeat3Desc: "Setiap saran dilengkapi pratinjau dry-run, cadangan wajib, dan rollback 1-klik.",
  dashFindingsTitle: "Temuan & Saran Tindakan ({count})",
  dashNoFindings: "Tidak ada temuan kritis. Sistem Anda berada dalam kondisi optimal.",
  dashSuggestion: "Saran: {title}",

  // Health status labels (mapped from backend status_label)
  statusHealthy: "Sehat",
  statusLightOpt: "Perlu Optimasi Ringan",
  statusHighLoad: "Beban Tinggi / Perlu Perhatian",

  // Tweaks
  tweaksTitle: "Tweaks & Preset Optimasi",
  tweaksSubtitle:
    "{count} tweak reversible across 7 kategori (terinspirasi WinUtil, Win11Debloat & Optimizer) dengan cadangan Registry otomatis.",
  tweaksRestarting: "Memulai Ulang...",
  tweaksRestartExplorer: "Restart Explorer",
  tweaksPresetSafeTitle: "Preset Aman",
  tweaksPresetSafeDesc: "Hanya tweak berisiko nol tanpa mengganggu fitur Windows.",
  tweaksPresetBalancedTitle: "Preset Seimbang",
  tweaksPresetBalancedDesc: "Optimasi performa + privasi + gaming ringan yang stabil.",
  tweaksPresetMaxTitle: "Performa Maksimal",
  tweaksPresetMaxDesc: "Seluruh tweak lanjutan untuk latensi dan beban terendah.",
  tweaksApplyAll: "Terapkan Semua",
  tweaksApplyingPreset: "Menerapkan paket {preset} ({count} tweak) dengan cadangan Registry...",
  tweaksWin11Only: "Khusus Windows 11 ({count})",
  tweaksAllOs: "Semua OS ({count})",
  tweaksSearchPlaceholder: "Cari tweak...",
  tweaksBadgeWin11: "Win 11 Only",
  tweaksBadgeWin10And11: "Win 10 & 11",
  tweaksUnsupported: "Tidak Didukung",
  tweaksCategoryAll: "Semua",

  // Debloat
  debloatTitle: "Debloat+ & Manajemen Startup",
  debloatSubtitle:
    "Tinjau aplikasi UWP bawaan dan program startup HKCU/HKLM dengan verifikasi pemulihan.",
  debloatRescan: "Pindai Inventaris Ulang",
  debloatTabUwp: "Aplikasi UWP ({count})",
  debloatTabStartup: "Startup Windows ({count})",
  debloatSearchPlaceholder: "Cari paket atau startup...",
  debloatEmptyBefore: "Belum ada data inventaris. Klik ",
  debloatEmptyAfter: " atau jalankan pemindaian dari Dashboard.",
  debloatColName: "Nama Paket",
  debloatColAction: "Tindakan",
  debloatSafeDebloat: "Debloat Aman",
  debloatProtected: "Paket Sistem • Dilindungi",
  debloatNotSafe: "Bukan Kategori Aman",
  debloatFooterNote:
    "EntengRS memblokir penghapusan paket UWP yang tidak memiliki manifest pemulihan terverifikasi.",
  debloatDisableBackup: "Nonaktifkan (Backup)",

  // Cleaner
  cleanerSubtitle:
    "6 kategori pembersihan (Temp, Prefetch, Recycle Bin, Windows Update, Thumbnail, Error Reports) dipindahkan ke Recycle Bin Windows — bukan hapus permanen.",
  cleanerScanningPct: "Memindai... {pct}%",
  cleanerScanBtn: "Pindai Ruang Sampah",
  cleanerStage1: "Memindai folder Temp & Prefetch...",
  cleanerStage2: "Memeriksa cache Windows Update & Thumbnail...",
  cleanerStage3: "Menghitung ukuran log error & Recycle Bin...",
  cleanerStage4: "Menyelesaikan pemindaian ruang sampah...",
  cleanerMovingFiles: "Memindahkan file sampah ke Windows Recycle Bin...",
  cleanerPotential: "Potensi Ruang Dapat Dibersihkan",
  cleanerReversibleBadge: "100% Dapat Dikembalikan via Recycle Bin",
  cleanerFilesDetected: "{count} file terdeteksi",
  cleanerAlreadyInBin: "Sudah di Recycle Bin",
  cleanerMoving: "Memindahkan...",
  cleanerMoveToBin: "Pindahkan ke Recycle Bin",
  cleanerCatTempName: "File Sementara (Temp)",
  cleanerCatTempDesc: "File sementara aplikasi dan sistem di %TEMP% serta Windows\\Temp.",
  cleanerCatPrefetchName: "Cache Prefetch",
  cleanerCatPrefetchDesc: "Data prefetch aplikasi lama di C:\\Windows\\Prefetch.",
  cleanerCatWuName: "Cache Windows Update",
  cleanerCatWuDesc:
    "File instalasi unduhan Windows Update yang sudah selesai di SoftwareDistribution\\Download.",
  cleanerCatThumbsName: "Cache Thumbnail & Ikon",
  cleanerCatThumbsDesc: "Database cache thumbnail dan ikon Explorer (iconcache_*.db / thumbcache_*.db).",
  cleanerCatErrName: "Laporan Error & Crash Log",
  cleanerCatErrDesc: "File Windows Error Reporting (WER) dan dump lama.",
  cleanerCatBinName: "Recycle Bin ($Recycle.Bin)",
  cleanerCatBinDesc: "File terhapus sementara yang masih tersimpan di Recycle Bin sistem.",

  // Utilities
  utilSubtitle:
    "Perbaikan integritas sistem, Windows Update, jaringan, shell Explorer/Store, serta pengelola Power Plan.",
  utilSectionIntegrity: "Integritas Sistem (Fase 1)",
  utilBadgeUacRestore: "Perlu UAC • Restore Point",
  utilSfcDesc: "Memeriksa dan memulihkan file sistem Windows yang rusak.",
  utilSfcBtn: "Jalankan SFC",
  utilDismDesc: "Memperbaiki component store image Windows secara terarah.",
  utilDismBtn: "Jalankan DISM",
  utilChkdskTitle: "CHKDSK (Baca-Saja)",
  utilBadgeReadOnly: "Baca-Saja • Aman",
  utilChkdskDesc: "Memeriksa sistem file drive C: tanpa mengubah partisi.",
  utilChkdskBtn: "Periksa Disk",
  utilRunning: "Menjalankan...",
  utilSectionRecovery: "Pemulihan Komponen Windows (Fase 3–4)",
  utilWuDesc: "Hentikan wuauserv/bits, cadangkan SoftwareDistribution & Catroot2, lalu mulai ulang.",
  utilNetTitle: "Reset Jaringan & Winsock",
  utilNetDesc: "Flush DNS serta reset Winsock & TCP/IP dengan pelacakan status reboot.",
  utilShellTitle: "Perbaiki Explorer & Store",
  utilShellDesc:
    "Karantina cache ikon/thumbnail, restart explorer.exe, dan registrasi Microsoft Store.",
  utilRunBtn: "Jalankan",
  utilSectionPower: "Power Plan Windows",
  utilActiveSuffix: "(Aktif)",
  utilConsoleHeader: "KONSOL EKSEKUSI & PROGRES",
  utilLogReady: "Siap. Pilih salah satu utilitas perbaikan Windows di atas untuk memulai.",
  utilLogRunningTool: "Menjalankan {tool} dengan validasi cadangan & parameter...",
  utilLogRunningModule: "Menjalankan modul {id}...",
  utilLogFailed: "Gagal: {error}",
  utilLogCancelled: "Dibatalkan oleh pengguna.",

  // DNS Manager
  dnsSubtitle:
    "Uji latensi DNS tercepat secara real-time, ganti penyedia DNS, atau bersihkan cache DNS Windows.",
  dnsMeasuring: "Mengukur Latensi...",
  dnsFindFastest: "Cari DNS Tercepat",
  dnsCurrentLabel: "DNS Aktif Saat Ini:",
  dnsAutoDhcp: "Otomatis (DHCP) / Belum dibaca",
  dnsBenchTitle: "Hasil Benchmark Latensi DNS (Port 53)",
  dnsActive: "Aktif",
  dnsRecommended: "Rekomendasi",
  dnsInUse: "Sedang Digunakan",
  dnsUseThis: "Gunakan DNS Ini",
  dnsCustomTitle: "DNS Kustom (IPv4)",
  dnsCustomPrimaryPh: "Primary (mis. 1.1.1.1)",
  dnsCustomSecondaryPh: "Secondary opsional",
  dnsApplyCustom: "Terapkan DNS Kustom",
  dnsDescCloudflare: "Cepat, fokus privasi, dan respons DNS terendah secara global.",
  dnsDescGoogle: "DNS stabil dan andal dengan jaringan anycast luas.",
  dnsDescQuad9: "Pemblokiran domain berbahaya dan perlindungan phishing bawaan.",
  dnsDescAdguard: "Menyaring iklan dan pelacak tingkat jaringan secara langsung.",
  dnsDescOpendns: "DNS Cisco yang matang untuk kestabilan dan keamanan keluarga.",

  // Restore / History
  restoreTitle: "Riwayat Audit & Pemulihan",
  restoreSubtitle:
    "Riwayat SQLite lokal transaksional dengan 1-klik Urungkan dan Windows System Restore Points.",
  restoreRefresh: "Muat Ulang & Rekonsiliasi",
  restoreCreating: "Membuat...",
  restoreCreateBtn: "Buat Restore Point",
  restoreSessionList: "Daftar Sesi Lokal ({count})",
  restoreNoSessions: "Belum ada riwayat sesi tercatat.",
  restoreDetailTitle: "Detail Tindakan & Rollback",
  restoreNoDetail:
    "Pilih sesi di sebelah kiri untuk melihat detail tindakan, log peristiwa, dan opsi Urungkan.",
  restoreStatusBackups: "Status: {status} • Cadangan: {count}",
  restoreGuidedBtn: "Panduan Pemulihan",
  restoreScanSummaryTitle: "Ringkasan Pemindaian",
  restoreScanScore: "Skor Kesehatan: {score}/100 — {status}",
  restoreScanMetrics: "RAM {used}/{total} MB • {startup} startup • {uwp} UWP",
  restoreScanFindings: "Temuan ({count})",
  restoreScanNoFindings: "Tidak ada temuan pada pemindaian ini.",
  restoreScanRecommendations: "Saran Tindakan",
  restoreEventLog: "LOG PERISTIWA",
  restoreNoRestorePoints:
    "Tidak ada Restore Point terdeteksi atau memerlukan hak Administrator untuk membaca daftar.",
  restoreColSeq: "Seq",
  restoreColDesc: "Deskripsi",
  restoreColTime: "Waktu",

  // Settings
  settingsTitle: "Pengaturan & Preferensi",
  settingsSubtitle:
    "Atur bahasa antarmuka, tema visual, dan lihat konfigurasi runtime portabel EntengRS.",
  settingsThemeSection: "Tema Tampilan",
  settingsDarkDesc: "Telemetri gelap kontras tinggi selaras dengan logo EntengRS.",
  settingsLightDesc: "Permukaan terang bersih dengan keterbacaan tajam.",
  settingsActive: "Aktif",
  settingsLangSection: "Bahasa Antarmuka",
  settingsLangIdDesc: "Katalog bahasa Indonesia bawaan.",
  settingsLangEnDesc: "Katalog antarmuka bahasa Inggris penuh.",
  settingsRuntimeTitle: "Informasi Runtime Portabel",
  settingsRuntimeVersion: "Versi: EntengRS v{version} ({arch})",
  settingsRuntimeBuild: "Windows Build: {build} • 64-bit: {is64}",
  settingsRuntimeData: "Data Lokal: {dir}",
  settingsCreditBefore:
    "Ikon penyedia DNS (Cloudflare, Google, Quad9, AdGuard, OpenDNS) oleh vectorlogozone — pack Vector Logo, ",
  settingsCreditAfter: ", lisensi GPL.",
  settingsIconCreditBefore: "Ikon antarmuka oleh Microsoft (Fluent Solid) — pack ",
  settingsIconCreditAfter: ", lisensi MIT.",

  // Preview modal
  previewTitle: "Pratinjau Tindakan (Dry-Run Aman)",
  previewTargetImpact: "Target & Dampak",
  previewRequiresUac: "Memerlukan UAC Administrator",
  previewNoUac: "Tanpa UAC",
  previewPrereqs: "Prasyarat: ",
  previewClose: "Tutup",
  previewConfirmApply: "Konfirmasi & Terapkan",
  previewRecoveryDirect: "Rollback langsung (Urungkan 1-klik dari Riwayat)",
  previewRecoveryGuided: "Panduan pemulihan Windows tervalidasi",
} as const;

type Key = keyof typeof ID;

const EN: Record<Key, string> = {
  dashboard: "Dashboard",
  tweaks: "Tweaks & Presets",
  debloat: "Debloat+",
  cleaner: "System Cleaner",
  utilities: "Utilities & Repair",
  dns: "DNS Manager",
  restore: "History & Restore",
  settings: "Settings",
  menuMain: "Main Menu",
  relaunchTip: "Click to relaunch EntengRS as Administrator",
  themeDarkShort: "Dark",
  themeLightShort: "Light",

  scanPc: "Scan PC",
  scanning: "Scanning System...",
  scanningShort: "Scanning",
  readyToScan: "Ready to Scan",
  readOnlyBadge: "Read-Only • Zero Mutation",
  uacAdmin: "UAC: Administrator",
  uacUser: "UAC: Standard User",
  preview: "Preview",
  apply: "Apply",
  applying: "Applying...",
  rollback: "Undo",
  refresh: "Refresh",
  darkTheme: "Obsidian Forge (Dark)",
  lightTheme: "Alabaster Studio (Light)",

  toastScanDone: "Scan complete — Health Score: {score}/100",
  toastOpeningModule: "Opening module for: {title}",
  toastPresetSummary: "Preset {preset}: {detail}.",
  toastPresetApplied: "{applied}/{total} tweaks applied successfully",
  toastPresetSkippedAdmin: "{count} need Admin",
  toastPresetFailed: "{count} failed",
  toastPresetMetrics: "RAM saved {ram} MB, processes reduced {proc}",
  toastCleanerMoved: "{files} files ({size}) moved to Recycle Bin{skipped}.",
  toastCleanerSkipped: " ({count} files in use/skipped)",
  toastPowerPlanSwitched: "Power Plan switched successfully.",
  toastRestorePointCreated: "Restore Point created: {name}",

  dashTitle: "Dashboard & Diagnostics",
  dashSubtitle:
    "Read-only scan to monitor CPU, RAM, Disk, startup entries, and Windows 10/11 UWP packages.",
  dashStage1: "Collecting CPU, RAM & Disk metrics...",
  dashStage2: "Inspecting HKCU/HKLM Startup entries...",
  dashStage3: "Inventorying built-in UWP packages...",
  dashStage4: "Computing health score & recommendations...",
  dashStage5: "Scan complete!",
  dashHealthTitle: "Windows System Health Status",
  dashScanningPct: "Scanning {pct}%",
  dashMemTitle: "MEMORY (RAM)",
  dashLogicalCores: "{count} logical cores",
  dashDiskFree: "free ({pct}%)",
  dashInventory: "INVENTORY",
  dashStartupCount: "{count} startup",
  dashProcessCount: "{count} processes",
  dashUwpProcessSummary: "{uwp} UWP • {proc} processes",
  dashInventoryHint: "Click Scan PC for startup & UWP",
  dashFeat1Title: "Real-Time Telemetry",
  dashFeat1Desc: "Reads CPU load, RAM usage, disk capacity, and the number of active processes.",
  dashFeat2Title: "Startup & UWP Inventory",
  dashFeat2Desc: "Safely detects HKCU/HKLM startup apps and built-in UWP packages.",
  dashFeat3Title: "Reversible Recommendations",
  dashFeat3Desc: "Every suggestion includes a dry-run preview, mandatory backup, and 1-click rollback.",
  dashFindingsTitle: "Findings & Suggested Actions ({count})",
  dashNoFindings: "No critical findings. Your system is in optimal condition.",
  dashSuggestion: "Suggestion: {title}",

  statusHealthy: "Healthy",
  statusLightOpt: "Needs Light Optimization",
  statusHighLoad: "High Load / Needs Attention",

  tweaksTitle: "Tweaks & Optimization Presets",
  tweaksSubtitle:
    "{count} reversible tweaks across 7 categories (inspired by WinUtil, Win11Debloat & Optimizer) with automatic Registry backups.",
  tweaksRestarting: "Restarting...",
  tweaksRestartExplorer: "Restart Explorer",
  tweaksPresetSafeTitle: "Safe Preset",
  tweaksPresetSafeDesc: "Zero-risk tweaks only, without disrupting Windows features.",
  tweaksPresetBalancedTitle: "Balanced Preset",
  tweaksPresetBalancedDesc: "Stable performance + privacy + light gaming optimizations.",
  tweaksPresetMaxTitle: "Maximum Performance",
  tweaksPresetMaxDesc: "All advanced tweaks for the lowest latency and system load.",
  tweaksApplyAll: "Apply All",
  tweaksApplyingPreset: "Applying {preset} preset ({count} tweaks) with Registry backup...",
  tweaksWin11Only: "Windows 11 Only ({count})",
  tweaksAllOs: "All OS ({count})",
  tweaksSearchPlaceholder: "Search tweaks...",
  tweaksBadgeWin11: "Win 11 Only",
  tweaksBadgeWin10And11: "Win 10 & 11",
  tweaksUnsupported: "Not Supported",
  tweaksCategoryAll: "All",

  debloatTitle: "Debloat+ & Startup Management",
  debloatSubtitle:
    "Review built-in UWP apps and HKCU/HKLM startup programs with verified recovery.",
  debloatRescan: "Rescan Inventory",
  debloatTabUwp: "UWP Apps ({count})",
  debloatTabStartup: "Windows Startup ({count})",
  debloatSearchPlaceholder: "Search packages or startup entries...",
  debloatEmptyBefore: "No inventory data yet. Click ",
  debloatEmptyAfter: " or run a scan from the Dashboard.",
  debloatColName: "Package Name",
  debloatColAction: "Action",
  debloatSafeDebloat: "Safe Debloat",
  debloatProtected: "System Package • Protected",
  debloatNotSafe: "Not in Safe Category",
  debloatFooterNote:
    "EntengRS blocks removal of UWP packages that lack a verified recovery manifest.",
  debloatDisableBackup: "Disable (Backup)",

  cleanerSubtitle:
    "6 cleanup categories (Temp, Prefetch, Recycle Bin, Windows Update, Thumbnails, Error Reports) are moved to the Windows Recycle Bin — not permanently deleted.",
  cleanerScanningPct: "Scanning... {pct}%",
  cleanerScanBtn: "Scan Junk Space",
  cleanerStage1: "Scanning Temp & Prefetch folders...",
  cleanerStage2: "Checking Windows Update & Thumbnail caches...",
  cleanerStage3: "Sizing error logs & Recycle Bin...",
  cleanerStage4: "Finishing junk space scan...",
  cleanerMovingFiles: "Moving junk files to the Windows Recycle Bin...",
  cleanerPotential: "Potential Reclaimable Space",
  cleanerReversibleBadge: "100% Reversible via Recycle Bin",
  cleanerFilesDetected: "{count} files detected",
  cleanerAlreadyInBin: "Already in Recycle Bin",
  cleanerMoving: "Moving...",
  cleanerMoveToBin: "Move to Recycle Bin",
  cleanerCatTempName: "Temporary Files (Temp)",
  cleanerCatTempDesc: "Temporary application and system files in %TEMP% and Windows\\Temp.",
  cleanerCatPrefetchName: "Prefetch Cache",
  cleanerCatPrefetchDesc: "Prefetch data from previously used applications in C:\\Windows\\Prefetch.",
  cleanerCatWuName: "Windows Update Cache",
  cleanerCatWuDesc:
    "Completed Windows Update download installers in SoftwareDistribution\\Download.",
  cleanerCatThumbsName: "Thumbnail & Icon Cache",
  cleanerCatThumbsDesc: "Explorer thumbnail and icon cache databases (iconcache_*.db / thumbcache_*.db).",
  cleanerCatErrName: "Error Reports & Crash Logs",
  cleanerCatErrDesc: "Windows Error Reporting (WER) files and old crash dumps.",
  cleanerCatBinName: "Recycle Bin ($Recycle.Bin)",
  cleanerCatBinDesc: "Deleted files still held in the system Recycle Bin.",

  utilSubtitle:
    "System integrity repair, Windows Update, network, Explorer/Store shell, and Power Plan management.",
  utilSectionIntegrity: "System Integrity (Phase 1)",
  utilBadgeUacRestore: "UAC Required • Restore Point",
  utilSfcDesc: "Scans and repairs corrupted Windows system files.",
  utilSfcBtn: "Run SFC",
  utilDismDesc: "Repairs the Windows component store image in a targeted way.",
  utilDismBtn: "Run DISM",
  utilChkdskTitle: "CHKDSK (Read-Only)",
  utilBadgeReadOnly: "Read-Only • Safe",
  utilChkdskDesc: "Checks the C: drive file system without modifying partitions.",
  utilChkdskBtn: "Check Disk",
  utilRunning: "Running...",
  utilSectionRecovery: "Windows Component Recovery (Phase 3–4)",
  utilWuDesc: "Stops wuauserv/bits, backs up SoftwareDistribution & Catroot2, then restarts them.",
  utilNetTitle: "Network & Winsock Reset",
  utilNetDesc: "Flushes DNS and resets Winsock & TCP/IP with reboot-status tracking.",
  utilShellTitle: "Repair Explorer & Store",
  utilShellDesc:
    "Quarantines icon/thumbnail caches, restarts explorer.exe, and re-registers Microsoft Store.",
  utilRunBtn: "Run",
  utilSectionPower: "Windows Power Plans",
  utilActiveSuffix: "(Active)",
  utilConsoleHeader: "EXECUTION CONSOLE & PROGRESS",
  utilLogReady: "Ready. Choose one of the Windows repair utilities above to begin.",
  utilLogRunningTool: "Running {tool} with backup & parameter validation...",
  utilLogRunningModule: "Running module {id}...",
  utilLogFailed: "Failed: {error}",
  utilLogCancelled: "Cancelled by user.",

  dnsSubtitle:
    "Benchmark DNS latency in real time, switch DNS providers, or flush the Windows DNS cache.",
  dnsMeasuring: "Measuring Latency...",
  dnsFindFastest: "Find Fastest DNS",
  dnsCurrentLabel: "Current Active DNS:",
  dnsAutoDhcp: "Automatic (DHCP) / Not detected",
  dnsBenchTitle: "DNS Latency Benchmark Results (Port 53)",
  dnsActive: "Active",
  dnsRecommended: "Recommended",
  dnsInUse: "In Use",
  dnsUseThis: "Use This DNS",
  dnsCustomTitle: "Custom DNS (IPv4)",
  dnsCustomPrimaryPh: "Primary (e.g. 1.1.1.1)",
  dnsCustomSecondaryPh: "Secondary (optional)",
  dnsApplyCustom: "Apply Custom DNS",
  dnsDescCloudflare: "Fast, privacy-focused, with the lowest DNS response times globally.",
  dnsDescGoogle: "Stable and reliable DNS backed by a vast anycast network.",
  dnsDescQuad9: "Built-in malicious domain blocking and phishing protection.",
  dnsDescAdguard: "Filters ads and trackers directly at the network level.",
  dnsDescOpendns: "Mature Cisco DNS for stability and family protection.",

  restoreTitle: "Audit History & Restore",
  restoreSubtitle:
    "Transactional local SQLite history with 1-click Undo and Windows System Restore Points.",
  restoreRefresh: "Refresh & Reconcile",
  restoreCreating: "Creating...",
  restoreCreateBtn: "Create Restore Point",
  restoreSessionList: "Local Sessions ({count})",
  restoreNoSessions: "No session history recorded yet.",
  restoreDetailTitle: "Action Details & Rollback",
  restoreNoDetail:
    "Select a session on the left to view action details, event logs, and Undo options.",
  restoreStatusBackups: "Status: {status} • Backups: {count}",
  restoreGuidedBtn: "Recovery Guide",
  restoreScanSummaryTitle: "Scan Summary",
  restoreScanScore: "Health Score: {score}/100 — {status}",
  restoreScanMetrics: "RAM {used}/{total} MB • {startup} startup • {uwp} UWP",
  restoreScanFindings: "Findings ({count})",
  restoreScanNoFindings: "No findings in this scan.",
  restoreScanRecommendations: "Recommendations",
  restoreEventLog: "EVENT LOG",
  restoreNoRestorePoints:
    "No Restore Points detected, or Administrator rights are required to read the list.",
  restoreColSeq: "Seq",
  restoreColDesc: "Description",
  restoreColTime: "Time",

  settingsTitle: "Settings & Preferences",
  settingsSubtitle:
    "Configure interface language, visual theme, and view the portable EntengRS runtime configuration.",
  settingsThemeSection: "Display Theme",
  settingsDarkDesc: "High-contrast dark telemetry matching the EntengRS logo.",
  settingsLightDesc: "Clean light surfaces with sharp readability.",
  settingsActive: "Active",
  settingsLangSection: "Interface Language",
  settingsLangIdDesc: "Built-in Bahasa Indonesia catalog.",
  settingsLangEnDesc: "Full English interface catalog.",
  settingsRuntimeTitle: "Portable Runtime Information",
  settingsRuntimeVersion: "Version: EntengRS v{version} ({arch})",
  settingsRuntimeBuild: "Windows Build: {build} • 64-bit: {is64}",
  settingsRuntimeData: "Local Data: {dir}",
  settingsCreditBefore:
    "DNS provider icons (Cloudflare, Google, Quad9, AdGuard, OpenDNS) by vectorlogozone — Vector Logo pack, ",
  settingsCreditAfter: ", GPL license.",
  settingsIconCreditBefore: "Interface icons by Microsoft (Fluent Solid) — pack ",
  settingsIconCreditAfter: ", MIT license.",

  previewTitle: "Action Preview (Safe Dry-Run)",
  previewTargetImpact: "Target & Impact",
  previewRequiresUac: "Requires Administrator UAC",
  previewNoUac: "No UAC Required",
  previewPrereqs: "Prerequisites: ",
  previewClose: "Close",
  previewConfirmApply: "Confirm & Apply",
  previewRecoveryDirect: "Direct rollback (1-click Undo from History)",
  previewRecoveryGuided: "Validated Windows recovery guidance",
};

const STRINGS: Record<Language, Record<Key, string>> = { Id: ID, En: EN };

export type I18nKey = Key;

export function t(lang: Language, key: Key, vars?: Record<string, string | number>): string {
  const template = STRINGS[lang]?.[key] ?? ID[key] ?? key;
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in vars ? String(vars[name]) : match,
  );
}

/* -------------------------------------------------------------------------- */
/*  Backend-sourced text localization (catalog data returned from Rust)        */
/* -------------------------------------------------------------------------- */

const DNS_DESC_KEYS: Record<string, Key> = {
  cloudflare: "dnsDescCloudflare",
  google: "dnsDescGoogle",
  quad9: "dnsDescQuad9",
  adguard: "dnsDescAdguard",
  opendns: "dnsDescOpendns",
};

export function localizeDnsDescription(lang: Language, id: string, fallback: string): string {
  const key = DNS_DESC_KEYS[id];
  return key ? t(lang, key) : fallback;
}

const CLEANER_CATALOG: Record<string, { name: Key; desc: Key }> = {
  temp: { name: "cleanerCatTempName", desc: "cleanerCatTempDesc" },
  prefetch: { name: "cleanerCatPrefetchName", desc: "cleanerCatPrefetchDesc" },
  windows_update: { name: "cleanerCatWuName", desc: "cleanerCatWuDesc" },
  thumbnails: { name: "cleanerCatThumbsName", desc: "cleanerCatThumbsDesc" },
  error_reports: { name: "cleanerCatErrName", desc: "cleanerCatErrDesc" },
  recycle_bin: { name: "cleanerCatBinName", desc: "cleanerCatBinDesc" },
};

export function localizeCleanerCategory(
  lang: Language,
  id: string,
  fallbackName: string,
  fallbackDesc: string,
): { name: string; description: string } {
  const entry = CLEANER_CATALOG[id];
  if (!entry) return { name: fallbackName, description: fallbackDesc };
  return { name: t(lang, entry.name), description: t(lang, entry.desc) };
}

const STATUS_LABEL_KEYS: Record<string, Key> = {
  Sehat: "statusHealthy",
  "Perlu Optimasi Ringan": "statusLightOpt",
  "Beban Tinggi / Perlu Perhatian": "statusHighLoad",
};

export function localizeHealthLabel(lang: Language, label: string): string {
  const key = STATUS_LABEL_KEYS[label];
  return key ? t(lang, key) : label;
}

const RECOVERY_LABEL_KEYS: Record<string, Key> = {
  "Rollback langsung (Urungkan 1-klik dari Riwayat)": "previewRecoveryDirect",
  "Panduan pemulihan Windows tervalidasi": "previewRecoveryGuided",
};

export function localizeRecoveryLabel(lang: Language, label: string): string {
  const key = RECOVERY_LABEL_KEYS[label];
  return key ? t(lang, key) : label;
}
