# Standar Coding EntengRS

**Berlaku untuk:** seluruh kode di `D:/EntengRS` — backend Rust (`src/`), lapisan command Tauri (`src/tauri_commands.rs`), UI React/TypeScript (`ui/src/`), test (`tests/`), migrasi (`migrations/`), dan katalog lokalisasi (`locales/backend/`).

**Sumber kebenaran perilaku:** `entengrs-prd.md`. Jika standar di dokumen ini bertentangan dengan PRD, PRD yang menang dan dokumen ini harus diperbarui.

---

## 1. Prinsip rekayasa inti

Ini adalah invariant yang tidak bisa ditawar, diturunkan dari PRD. Setiap perubahan wajib mempertahankannya.

1. **Pratinjau sebelum mutasi.** Pengguna harus melihat target, dampak, kebutuhan UAC, kebutuhan reboot, dan metode pemulihan sebelum ada yang berubah.
2. **Cadangan sebelum mutasi.** Setiap artefak cadangan wajib harus dibuat dan diverifikasi *sebelum* penulisan sistem pertama. Cadangan yang gagal memblokir eksekusi.
3. **Jangan pernah berbohong tentang hasil.** Aksi baru ditandai `succeeded` setelah mutasi benar-benar diterapkan. Rollback baru ditandai `rolled_back` setelah target benar-benar dipulihkan.
4. **Setiap aksi dapat diaudit dan dipulihkan.** Setiap aksi mutasi mencatat sesi, baris aksi, event, dan cadangan. Setiap action key harus bisa di-rollback langsung atau secara eksplisit `WindowsRecoveryGuided`.
5. **Tidak ada kegagalan senyap.** Error dikembalikan ke pemanggil, dicatat pada aksi (`status = failed` + event error), dan ditampilkan di UI.
6. **Hak akses minimum.** Fitur baca-saja berjalan sebagai pengguna biasa. Elevasi hanya untuk aksi yang membutuhkannya, lewat `--elevated-worker` yang masuk allowlist.
7. **Lokal dan privat.** Tanpa telemetri, tanpa panggilan jaringan dari aplikasi, tanpa penghapusan permanen file pengguna (pembersihan lewat Recycle Bin atau karantina), log disaring sebelum disimpan.
8. **Reversible secara default.** Utamakan cadangan registry/file dan karantina daripada penghapusan. Perbaikan Windows yang ireversibel hanya `WindowsRecoveryGuided`.

---

## 2. Peta repositori

| Path | Tanggung jawab | Catatan |
|---|---|---|
| `src/actions/` | Katalog aksi, validasi kapabilitas, mesin pratinjau, fingerprint | `ActionSpec` adalah kontrak setiap action key |
| `src/db/` | Akses SQLite (`rusqlite`, bundled), bootstrap skema, sanitasi log | Satu `Arc<Mutex<Connection>>`; semua penulisan lewat `Database` |
| `src/diagnostics/` | Kolektor snapshot sistem dan skor kesehatan | `WindowsDiagnosticsCollector` (scan penuh) dan `SystemMetricsCollector` (metrik before/after cepat) |
| `src/history/` | Rekonsiliasi sesi/aksi yang terputus | Jalan saat startup dan dari `reconcile_history` |
| `src/lightener/` | Katalog tweak, settings, startup, debloat Appx, cleanup/karantina, preset | `settings.rs`, `startup.rs`, `appx.rs`, `cleanup.rs`, `tweaks.rs` |
| `src/recovery/` | Artefak cadangan dan manajer rollback | `BackupManager`, `RollbackManager`, `RestorePointProvider` |
| `src/repair/` | Alat integritas, Windows Update, jaringan, shell, DNS, utilitas | `integrity.rs`, `network.rs`, `windows_update.rs`, `shell.rs`, `dns.rs`, `utilities.rs` |
| `src/windows/` | Elevasi, `CommandRunner`, `ParameterValidator`, elevated worker | Satu-satunya modul yang boleh berisi blok FFI `unsafe` Windows untuk elevasi |
| `src/tauri_commands.rs` | Semua command Tauri dan DTO | Lapisan orkestrasi tipis; logika bisnis ada di modul domain |
| `src/cli.rs` + `src/bin/enteng-cli.rs` | CLI untuk PowerShell/CMD (wajib Administrator) | Memakai modul domain yang sama; validasi path/startup dan dispatch rollback dipakai bersama |
| `src/i18n.rs` + `locales/backend/*.json` | Katalog teks backend (ID/EN) | `tr`, `tr_args`, `try_tr` |
| `src/ui/preferences.rs` | Persistensi `Language`, `ThemeMode`, `Preferences` | Tidak ada rendering UI di sini |
| `ui/src/App.tsx` | Shell aplikasi, alur pratinjau/konfirmasi, toast, polling telemetri | Pemilik `showPreview` / `handlePreview` |
| `ui/src/pages/` | Satu file per halaman fitur | Menerima `lang` dan callback bertipe |
| `ui/src/components/` | Komponen presentasional bersama | `PreviewModal`, `Sidebar`, `HealthGauge`, ikon |
| `ui/src/lib/tauri.ts` | Pembungkus `invoke` bertipe dan semua interface DTO | Tambahkan setiap DTO baru di sini |
| `ui/src/lib/i18n.ts` | Katalog teks UI (ID + EN) | `Record<Key, string>` menegakkan paritas |
| `migrations/` | Migrasi SQL append-only | `001_initial.sql` di-embed dengan `include_str!` |
| `tests/windows_release.rs` | Test integrasi untuk kontrak rilis | Mock diperbolehkan; tanpa mutasi sistem nyata |

---

## 3. Standar Rust

### 3.1 Toolchain, format, lint

- Edition 2021, toolchain MSVC stable, target `x86_64-pc-windows-msvc` dan `aarch64-pc-windows-msvc` (alias `cargo build-x64` / `cargo build-arm64`).
- Format: `rustfmt.toml` (`max_width = 100`). Kode sudah diformat penuh dengan `cargo fmt`; jalankan `cargo fmt` pada file yang disentuh agar `cargo fmt --check` tetap bersih.
- Lint: `cargo clippy --all-targets -- -D warnings` adalah gate wajib. Baseline per 2026-12-20 bersih (nol warning); warning clippy baru memblokir merge.
- Encoding: UTF-8, line ending LF, newline di akhir file (`.editorconfig`).
- Semua gate dijalankan sekaligus oleh `scripts/gates.ps1` (Windows PowerShell) atau `scripts/gates.sh` (Git Bash/CI); lihat `docs/REVIEW_CHECKLIST.md` §0.

### 3.2 Penamaan dan modul

- Modul dinamai berdasarkan domain (`lightener`, `recovery`, `repair`), file berdasarkan concern (`cleanup.rs`, `rollback.rs`).
- Tipe: `UpperCamelCase`. Fungsi/field: `snake_case`. Konstanta: `SCREAMING_SNAKE_CASE`.
- Trait mendeskripsikan kemampuan dengan kata benda/kerja: `CommandRunner`, `SettingsAdapter`, `StartupAdapter`, `AppxAdapter`, `RestorePointProvider`, `DiagnosticsCollector`, `RollbackApplier`.
- DTO yang melewati batas Tauri berakhiran `Dto` (`ScanResultDto`, `ActionExecutionDto`) atau berupa struct domain yang eksplisit `Serialize`.
- Action key berbentuk dotted, lowercase, string stabil: `repair.sfc`, `lightener.settings`, `repair.windows_update`. Jangan pernah mengganti nama key yang sudah dirilis; baris riwayat mereferensikannya.
- String status adalah kosakata tertutup: `running`, `succeeded`, `failed`, `partial_failed`, `waiting_reboot`, `unverified`, `rolled_back`, `partial`. Gunakan string persis ini — UI dan `reconcile_interrupted_sessions` bergantung padanya.

### 3.3 Penanganan error dan pencatatan status

- Setiap modul mendefinisikan enum error `thiserror` (`SettingsError`, `StartupError`, `CleanupError`, …). Konversi dengan `#[from]` bila mengurangi noise.
- **Dilarang `unwrap()`, `expect()`, `panic!()` atau `unreachable!()` di kode non-test** kecuali invariant terbukti saat kompilasi/startup (mis. parsing katalog `include_str!` yang di-embed boleh panic jika JSON tidak valid; itu dicakup test).
- Gunakan `unwrap_or`, `unwrap_or_default`, `unwrap_or_else` untuk fallback yang bisa dipulihkan, dan catat/lewati kegagalan per item secara eksplisit (mis. file terkunci dihitung di `files_skipped`).
- **Setiap jalur mutasi wajib mencatat kegagalan.** Setelah `record_action_start_tx`, bungkus backup + mutasi dalam closure dan tandai aksi `failed` saat error apa pun:

```rust
let outcome: Result<(), SettingsError> = (|| {
    backup_mgr.ensure_mandatory_backups(db, action_id, &[BackupKind::Registry], /* … */)?;
    adapter.write_setting(&change.reg_key, &change.reg_value, &change.new_data)
        .map_err(SettingsError::Adapter)?;
    Ok(())
})();

match outcome {
    Ok(()) => { db.update_action_status(action_id, "succeeded", Some(r#"{"applied":true}"#))?; Ok(action_id) }
    Err(err) => {
        let error_json = serde_json::json!({ "error": err.to_string() }).to_string();
        let _ = db.update_action_status(action_id, "failed", Some(&error_json));
        let _ = db.append_event(action_id, "error", &err.to_string());
        Err(err)
    }
}
```

- Jangan pernah meninggalkan aksi dalam status `running` setelah error: rekonsiliasi nanti akan mengubahnya menjadi `unverified` dan menyembunyikan kegagalan sebenarnya.
- Pesan untuk pengguna memakai `tr(lang, key)` / `tr_args(lang, key, &[("name", value)])`. Pesan enum error internal boleh tetap berbahasa Indonesia (diagnostik developer), tetapi jika langsung tampil di UI harus jelas dan bisa ditindaklanjuti.
- Jika operasi backend berhasil sebagian, laporkan ringkasan dan status yang jujur (`failed`, `waiting_reboot`, atau `partial_failed`) — jangan mengembalikan `succeeded` hanya karena satu sub-langkah berhasil.

### 3.4 `unsafe` dan FFI Windows

- `unsafe` hanya diizinkan di:
  - `src/windows/elevation.rs` (cek token elevasi, `ShellExecuteExW`/`ShellExecuteW`),
  - `src/lightener/cleanup.rs` (`SHFileOperationW` untuk Recycle Bin).
- Setiap blok `unsafe` wajib punya komentar prasyarat keamanan (pointer valid, buffer UTF-16 NUL-terminated, masa hidup handle, ukuran `cbSize`).
- Selalu tutup handle (`CloseHandle`) dan cek `GetLastError()` saat gagal. Jangan pernah meng-cast hasil `ShellExecuteW` `<= 32` menjadi handle.
- Jangan menambah fitur `windows-sys` tanpa memperbarui `Cargo.toml`; jaga daftar fitur tetap minimal.

### 3.5 Proses eksternal dan elevasi

- Gunakan `std::process::Command::new(exe).args([...])`. **Jangan pernah membangun string shell** atau meneruskan input pengguna lewat `cmd /C`.
- Setiap executable, action key, dan argumen yang melewati elevasi wajib lolos `ParameterValidator::validate` (allowlist executable dan action key; metakarakter terlarang `; | & \` $( > < \n \r`; CHKDSK menolak `/f` dan `/r`).
- Tambahkan executable/action key baru ke `ALLOWED_EXECUTABLES` / `ALLOWED_ACTION_KEYS` secara sengaja; jangan melebarkan allowlist hanya agar fitur jalan.
- **Proses GUI berumur panjang** (`explorer.exe`) wajib dijalankan dengan `CommandRunner::spawn_detached` (atau `Command::spawn()`), bukan `run()`/`Command::output()` yang memblokir sampai proses keluar.
- **Alat berjalan lama** (SFC, DISM, CHKDSK) wajib memakai `CommandRunner::run_streaming` agar baris bisa diteruskan ke UI lewat event `integrity-progress`. Mock `CommandRunner` baru cukup meng-override method yang dibutuhkan; default `run_streaming` jatuh ke `run` yang buffered.
- **Elevasi bersifat sinkron.** `WindowsElevatedLauncher::launch_elevated` memakai `ShellExecuteExW` + `SEE_MASK_NOCLOSEPROCESS`, menunggu worker, dan mengembalikan exit code-nya. Pemanggil wajib mengecek `out.exit_code == 0`; jangan pernah menganggap "UAC diterima" sebagai "operasi berhasil".
- Command yang membutuhkan Administrator wajib memanggil `require_elevated(lang)` sebelum mulai bekerja dan mengembalikan `err.admin_required` jika tidak.
- Argumen yang diteruskan ke `ShellExecuteExW` hanya boleh di-quote dengan `quote_windows_arg` (aturan CommandLineToArgvW); jangan meng-escape `\"` secara manual.

### 3.6 Persistensi, riwayat, dan format data

- Perubahan skema bersifat append-only: tambahkan `migrations/00N_description.sql` dan embed di `Database::open`; jangan pernah mengedit migrasi yang sudah diterapkan. Aktifkan `PRAGMA foreign_keys = ON`.
- Semua timestamp adalah string UTC RFC 3339 (`Utc::now().to_rfc3339()`).
- Semua pesan event melewati `Database::append_event`, yang menyaring dengan `sanitize_log_message` (meredaksi nilai `Bearer `, `password=`, `token=`, `secret=`, `api_key=` sampai whitespace/delimiter berikutnya). Jangan menulis output alat mentah ke `action_events` dengan melewati `append_event`.
- Kolom JSON (`preview_json`, `result_json`, `summary_json`) adalah bagian dari kontrak persisten. Saat menambah field, baris lama harus tetap terbaca: parser UI wajib toleran terhadap field yang hilang atau format lama (lihat `ScanSummaryCard` yang menangani `findings` berupa angka dari sesi scan lama).
- Artefak cadangan (`BackupArtifact`) menyimpan `payload` beserta SHA-256-nya. Gunakan `BackupManager::rewrite_artifact_payload` hanya untuk mempersempit manifest pra-mutasi ke item yang benar-benar berubah; jangan pernah menulis ulang artefak untuk menyembunyikan kegagalan atau menghapus data rollback.
- Nilai `action_key` yang tersimpan di `actions` adalah identitas stabil. Aksi pembersihan mencatat `lightener.cleanup` / `lightener.clean_*`; dispatcher rollback mencocokkan string persis ini.

### 3.7 Kontrak eksekusi aksi (aksi mutasi)

Setiap aksi mutasi wajib mengikuti urutan ini:

1. **Validasi input dan kapabilitas** (`validate_capability`, `ParameterValidator`, `require_elevated`).
2. **Verifikasi fingerprint pratinjau** bila aksi berasal dari pratinjau (`expected_fingerprint` dibandingkan dengan `compute_fingerprint(action_key, target_summary, live_state)`); tolak drift dengan `err.preview_drifted`.
3. **Buat sesi dan aksi secara transaksional** (`create_session` → `record_action_start_tx`).
4. **Buat dan verifikasi cadangan wajib sebelum mutasi apa pun** (`ensure_mandatory_backups`). Untuk pemindahan file, susun manifest dulu (perencanaan baca-saja), simpan, baru pindahkan file, lalu tulis ulang manifest sesuai himpunan yang benar-benar dipindah.
5. **Mutasi** memakai command/adapter yang tervalidasi.
6. **Verifikasi dan simpan hasil** (`update_action_status` dengan `result_json`), tambahkan event.
7. **Selesaikan sesi** dengan status akurat dan ringkasan berisi hitungan serta, untuk preset, metrik.
8. **Saat error apa pun**, tandai aksi `failed`, tambahkan event error, selesaikan sesi `failed`, dan kembalikan error.

Pedoman per keluarga aksi:

- **Tweak/settings registry:** payload cadangan berisi `{ change, previous_data }`; `expected_post_state` adalah nilai baru; rollback memulihkan `previous_data` (string kosong berarti "hapus value").
- **Startup:** target `RegistryRun`, `ScheduledTask`, dan `StartupFolder`. `StartupFolder` menonaktifkan dengan rename ke `<file>.enteng-disabled` dan memulihkan dengan rename balik; hanya lokasi yang mengandung `\Start Menu\Programs\Startup` yang diterima.
- **Debloat Appx:** cek `is_protected_package` dan `is_safe_debloat_package` sebelum apa pun; kategori Safe hanya boleh untuk paket di `SAFE_DEBLOAT_PREFIXES`; manifest pemulihan wajib ada sebelum penghapusan.
- **Cleanup/karantina:** hanya path di dalam `cleaner_allowed_roots()` yang diterima; hash file secara streaming (jangan membaca seluruh file ke memori); lewati file terkunci/tak terbaca dan hitung; buat manifest karantina sebelum memindahkan.
- **Perbaikan Windows Update:** catat artefak cadangan kosong sebelum me-rename `SoftwareDistribution`/`catroot2`, lalu tulis ulang dengan folder yang benar-benar di-rename.
- **Alat integritas:** SFC/DISM butuh cadangan restore point; parse progres per baris dan teruskan; terjemahkan hasil untuk output Windows berbahasa Inggris dan Indonesia (SFC "did not find any integrity violations" / "tidak menemukan pelanggaran integritas").

### 3.8 Kontrak rollback

- `rollback_history_action` melakukan dispatch berdasarkan `action_key`. Setiap key dengan `RecoveryMode::DirectRollback` wajib punya arm eksplisit (atau helper bersama yang benar-benar menerapkan restore). **`RollbackApplier` no-op dilarang untuk direct rollback** — fallback `_` harus mengembalikan `err.rollback_unsupported` kecuali spec-nya `WindowsRecoveryGuided`.
- Direct rollback wajib memeriksa kondisi saat ini sebelum menulis (`expected_post_state` vs `current_state`) dan mengembalikan `ConflictDetected` bila target berubah di luar EntengRS. Rollback Windows Update wajib menolak menimpa folder yang dibuat ulang oleh Windows.
- Pemulihan file karantina wajib berhenti saat ada konflik tujuan dan toleran terhadap item manifest yang salinan karantinanya sudah tidak ada sementara file aslinya masih ada (file yang dilewati saat cleanup).
- Aksi `WindowsRecoveryGuided` mengembalikan `WindowsRecoveryGuide` (cakupan + langkah + referensi restore point); tidak boleh memutasi sistem saat rollback.
- Setelah restore berhasil: tandai cadangan `used`, aksi `rolled_back`, dan tambahkan event info.

### 3.9 Lokalisasi backend

- Teks backend ada di `locales/backend/id.json` dan `locales/backend/en.json`. Kedua file wajib punya himpunan key identik dan nama `{placeholder}` identik — ditegakkan oleh test `id_and_en_catalogs_have_identical_keys_and_placeholders`.
- Tambahkan key ke **kedua** file dalam perubahan yang sama. Jaga JSON terurut berdasarkan key agar diff bersih.
- Gunakan `tr(lang, "key")` untuk teks statis dan `tr_args(lang, "key", &[("name", &value)])` untuk interpolasi. Signature command menerima `lang: Option<Language>` dan di-resolve dengan `lang_or_default(lang)`.
- Teks katalog tweak di `src/lightener/tweaks.rs` adalah kanonik berbahasa Indonesia; override bahasa Inggris ada di bawah `tweak.<id>.title|desc|rollback` di `en.json`. Saat mengubah perilaku tweak (mis. value `4` = Disabled), perbarui judul/deskripsi di kode **dan** kedua katalog JSON agar sesuai dengan yang benar-benar dilakukan tweak.
- Katalog Fluent/FTL sudah dihapus; jangan menghidupkan lagi sistem lokalisasi kedua.

### 3.10 Standar pengujian

- Unit test berada di `#[cfg(test)] mod tests` di samping kode; test integrasi/kontrak rilis di `tests/windows_release.rs`.
- Nama test mendeskripsikan perilaku: `startup_folder_file_disable_and_restore_cycle`, `backup_failure_leaves_files_untouched_and_marks_action_failed`, `quote_windows_arg_roundtrips_json_payload_with_spaces_and_trailing_backslash`.
- Gunakan abstraksi trait untuk mock: `CommandRunner`, `SettingsAdapter`, `StartupAdapter`, `AppxAdapter`, `RestorePointProvider`, `DiagnosticsCollector`, `ConnectivityProbe`. Jangan pernah memutasi registry, service, paket Appx, atau folder sistem nyata di dalam test.
- Gunakan `tempfile::tempdir()` untuk test filesystem dan `Database::open_in_memory()` untuk test DB.
- Setiap perbaikan bug wajib disertai regression test yang gagal sebelum perbaikan (mis. konflik rollback, backup-sebelum-mutasi, sanitasi beberapa token, output SFC berbahasa Indonesia).
- Hindari test yang bergantung pada output PowerShell/registry mesin host bila test parser murni memungkinkan; `live_windows_collector_collects_snapshot_read_only` adalah satu-satunya unit test sistem live dan wajib tetap baca-saja.
- Jalankan sebelum menyerahkan pekerjaan: `cargo test`, `cargo check --tests`, dan untuk perubahan UI `npx tsc --noEmit` + `npm --prefix ui run build`.

---

## 4. Standar command Tauri (`src/tauri_commands.rs`)

- Nama command `snake_case`; frontend mengirim argumen `camelCase` (Tauri memetakannya ke parameter snake_case). Nama parameter harus sama dengan nama field DTO di `ui/src/lib/tauri.ts`.
- Command apa pun yang menyentuh filesystem, registry, proses, jaringan, atau PowerShell **wajib `async` dan menjalankan pekerjaannya di dalam `tauri::async_runtime::spawn_blocking`**. Command sinkron berjalan di main thread dan membekukan UI (polling telemetri adalah satu-satunya pengecualian yang ditoleransi karena cepat dan terikat state).
- Clone yang dibutuhkan closure sebelum spawn: `let db = Arc::clone(&state.db); let bm = state.backup_manager();`. Jangan memindahkan `State` ke closure `'static` dan jangan menahan `MutexGuard` melewati `.await`.
- Daftarkan setiap command baru di daftar `tauri::generate_handler![...]` di `src/main.rs`.
- Kembalikan `Result<T, String>` di mana `T: Serialize`. String error yang dikembalikan ke UI harus terlokalisasi (`tr` / `tr_args`) dan bisa ditindaklanjuti.
- Pekerjaan berjalan lama memancarkan event progres dengan payload terdokumentasi (mis. `integrity-progress` → `{ progress: RepairProgress }`). Nama event memakai kebab-case; struct payload `Serialize` dan dicerminkan di `ui/src/lib/tauri.ts`.
- Validasi ulang semua nilai dari frontend di backend: path file terhadap `cleaner_allowed_roots`, huruf drive terhadap `[A-Z]:`, lokasi startup terhadap aturan folder Startup, IPv4 lewat `validate_ipv4`, GUID power plan lewat `is_valid_guid`. Jangan pernah memercayai webview.
- Konfigurasi keamanan:
  - `tauri.conf.json` mempertahankan CSP ketat: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'self'; frame-ancestors 'none'`.
  - Menambahkan `'unsafe-eval'` atau origin remote ke CSP adalah perubahan level blocker dan harus dijustifikasi.
  - Kapabilitas tetap minimal (`capabilities/default.json`: hanya `core:default`; di dalamnya `core:event:default` mengizinkan `listen`/`emit`).

---

## 5. Standar frontend (React 19 + TypeScript 5.8 + Vite 6 + Tailwind 4)

### 5.1 Struktur dan tipe

- `tsconfig.json` memakai `strict: true`; tanpa `any` di kode baru, tanpa `@ts-ignore`. Model payload backend di `ui/src/lib/tauri.ts` dan pakai ulang; jangan mendeklarasikan interface ad-hoc di halaman bila DTO bersama sudah ada.
- Semua panggilan backend lewat `callBackend<T>(cmd, args)` dari `ui/src/lib/tauri.ts`. Fungsi ini melempar error di luar runtime Tauri, jadi setiap pemanggil wajib menangani error.
- Halaman menerima data dan callback lewat props bertipe; halaman tidak memanggil `invoke` langsung. `App.tsx` memiliki alur lintas halaman (pratinjau/konfirmasi, toast, state scan, polling telemetri).
- Komponen: satu komponen diekspor per file, `UpperCamelCase.tsx`. Hook hanya di top level; bersihkan interval/listener di fungsi return `useEffect`.

### 5.2 Pratinjau, konfirmasi, dan penanganan error

- Setiap aksi UI yang memutasi wajib melewati modal pratinjau sebelum memanggil command mutasi:
  - Tweak: `preview_tweak` → `apply_tweak_by_id` dengan `expectedFingerprint`.
  - Item startup: `preview_startup_item` → `disable_startup_item` dengan `expectedFingerprint`.
  - Aksi lain (debloat, cleaner, preset, alat integritas, perbaikan WU/network/shell): `handlePreview(...)` / `showPreview(...)` dengan pratinjau dari `preview_action`.
- `handlePreview` mengembalikan `Promise<boolean>` yang selesai setelah pengguna konfirmasi (dan callback konfirmasi selesai) atau batal. Pemanggil yang menampilkan progres (apply preset, cleaner, utilities) menunggu hasilnya dan menganggap `false` sebagai batal.
- Callback konfirmasi boleh melempar error; handler konfirmasi modal menangkapnya, menampilkan toast (`notify(String(err), false)`), menutup modal, dan me-resolve `false`. Jangan tinggalkan unhandled promise rejection.
- Setiap `try` yang menunggu panggilan backend wajib menangkap dan `notify` atau melempar ke handler yang melakukannya. Blok `finally` mereset flag busy dan melepas listener event.
- Konvensi toast: `notify(message, ok = true)`; sukses memakai default, kegagalan mengirim `false`.

### 5.3 Styling dan tema

- Gunakan variabel CSS dari `ui/src/index.css` (`var(--bg-card)`, `var(--border-color)`, `var(--text-primary)`, `var(--text-secondary)`, `var(--text-muted)`, `var(--accent)`, `var(--bg-elevated)`, `var(--bg-console)`). Hex hardcoded hanya boleh untuk aksen/status semantik (emerald/amber/red/sky) dan visualisasi data.
- Mode terang/gelap dikendalikan oleh `document.documentElement[data-theme]`; jangan bercabang berdasarkan tema di dalam komponen kecuali untuk UI toggle.
- Gunakan utility class Tailwind plus helper yang sudah ada (`card-interactive`, `animate-page-in`, `animate-shimmer`); hindari CSS global baru kecuali perlu.
- Angka/byte yang ditampilkan ke pengguna lewat `formatBytes`; persentase memakai satu angka desimal.

### 5.4 Aksesibilitas

- Dialog: `role="dialog"`, `aria-modal="true"`, label aksesibel, Escape menutup saat tidak sibuk, dan tombol tutup punya `aria-label`. Fokus harus masuk ke dialog (minimal aksi utama bisa dijangkau keyboard).
- Tombol ikon-saja wajib punya nama aksesibel (`aria-label` atau teks terlihat). Input form wajib punya label/placeholder. Semua alur harus bisa diselesaikan dengan keyboard.
- Jangan mengandalkan warna saja untuk menyampaikan status; pasangkan warna dengan teks/badge.

### 5.5 Lokalisasi UI

- Semua string yang terlihat pengguna lewat `t(lang, key, vars?)` dari `ui/src/lib/i18n.ts`. Tambahkan key ke **kedua** objek `ID` dan `EN` — tipe `Record<Key, string>` pada `EN` membuat build gagal jika key hilang.
- Interpolasi memakai placeholder `{name}`; nama placeholder harus identik antara ID dan EN.
- Data tampilan dari backend (deskripsi DNS, kategori cleaner, label kesehatan, label pemulihan) dilokalkan lewat peta helper di `i18n.ts` (`localizeDnsDescription`, `localizeCleanerCategory`, `localizeHealthLabel`, `localizeRecoveryLabel`). Saat menambah enum/label backend baru, tambahkan pemetaan di sana atau kirim `lang` ke backend agar backend mengembalikan teks terlokalisasi.
- Jangan menulis teks Indonesia atau Inggris secara hardcoded langsung di JSX (judul halaman seperti "DNS Manager" yang sama di kedua bahasa boleh hanya jika memang disengaja; utamakan key).

### 5.6 Build dan packaging

- `ui/dist` di-embed ke executable oleh `tauri::generate_context!` saat kompilasi Rust. Perubahan UI memerlukan `npm --prefix ui run build` **sebelum** `cargo build --release`; jika tidak, exe menyajikan bundle lama.
- `npm --prefix ui run build` menjalankan `tsc && vite build`; `npx tsc --noEmit` adalah typecheck cepat.
- Jika `vite build` gagal di `prepareOutDir` dengan timeout sandbox/`rmSync`, hapus `ui/dist` manual lalu build ulang.
- Verifikasi nama bundle yang di-embed setelah release build (`grep -a "index-<hash>.js" target/release/enteng-rs.exe`).

---

## 6. Dokumentasi dan kebersihan perubahan

- Perbarui kriteria penerimaan `entengrs-prd.md` atau dokumen ini saat kontrak berubah; jangan biarkan dokumen basi.
- Komentar kode berfokus pada *mengapa* (invariant keamanan, batasan urutan, keanehan Windows), bukan *apa*. Urutan yang kritis terhadap keselamatan (backup sebelum mutasi, spawn vs output, elevasi sinkron) layak mendapat komentar singkat.
- Tanpa kode mati atau dependensi tak terpakai. Jika fitur diganti, hapus jalur lama, test-nya, dan dependensinya (mis. penghapusan Fluent/FTL).
- Jangan commit artefak build (`target/`), direktori data lokal, atau rahasia. `ui/dist` dihasilkan tetapi sengaja disimpan karena release build meng-embed-nya; build ulang setiap kali `ui/src` berubah.
- Gate otomatis tersedia lewat `scripts/gates.ps1` / `scripts/gates.sh`, CI (`.github/workflows/ci.yml`), dan pre-commit hook (`.githooks/pre-commit`; aktifkan dengan `git config core.hooksPath .githooks`).
- Perbarui memori workspace (`/.workbuddy-ai/memory/YYYY-MM-DD.md`) setelah perubahan substantif: apa yang berubah, keputusan yang diambil, hasil verifikasi.

---

## 7. Definition of Done

Sebuah perubahan selesai hanya jika semua poin berikut terpenuhi:

- [ ] Perilaku sesuai kontrak PRD (pratinjau, backup, mutasi, riwayat, rollback).
- [ ] Semua jalur mutasi mencatat sukses/gagal secara jujur; tidak ada aksi yang tertinggal `running` setelah error.
- [ ] Cadangan dibuat sebelum mutasi dan diverifikasi; jalur rollback eksplisit dan teruji.
- [ ] Input dari frontend divalidasi di backend; tanpa interpolasi shell; tanpa `unsafe` baru di luar modul yang diizinkan.
- [ ] Key backend ada di `locales/backend/id.json` dan `en.json`; key UI ada di `ID` dan `EN`.
- [ ] Logika baru/berubah punya unit atau integration test; perbaikan bug punya regression test.
- [ ] `cargo test` dan `cargo check --tests` lulus; `npx tsc --noEmit` lulus; `npm --prefix ui run build` lulus untuk perubahan UI.
- [ ] Untuk perubahan yang memengaruhi rilis: `cargo build --release` sukses dan bundle baru ter-embed di exe.
- [ ] Tidak ada warning clippy baru di file yang disentuh; tidak ada kode mati atau dependensi tak terpakai baru.
