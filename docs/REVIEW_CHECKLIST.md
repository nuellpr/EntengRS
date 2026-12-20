# Checklist Review EntengRS

**Cara memakai dokumen ini**

1. Jalankan gate otomatis di §0 terlebih dahulu. Gate yang merah memblokir review.
2. Telusuri §1 untuk setiap perubahan, lalu checklist khusus yang sesuai dengan area yang disentuh.
3. Laporkan temuan dengan severity (§Severity) dan referensi file:line. Setujui hanya jika tidak ada item Blocker/Major yang tersisa.

**Severity**

| Severity | Arti | Contoh |
|---|---|---|
| **Blocker** | Melanggar invariant PRD, bisa merusak sistem, membocorkan data, atau memalsukan hasil. Wajib diperbaiki sebelum merge. | Backup dibuat setelah mutasi; rollback melaporkan sukses tanpa memulihkan; aksi tertinggal `running` saat error; interpolasi string shell; CSP dilonggarkan ke `unsafe-eval`; elevasi dianggap sukses tanpa cek exit code. |
| **Major** | Bug fungsional atau celah kontrak yang akan dirasakan pengguna. | Status salah saat gagal sebagian; alur UI tanpa pratinjau/konfirmasi; key lokalisasi hilang di salah satu bahasa; command berat sinkron di main thread; regression test hilang untuk perbaikan bug. |
| **Minor** | Masalah kebenaran/ketahanan/maintainability dengan dampak terbatas. | Kode mati, dependensi tak terpakai, teks log menyesatkan, `aria-label` hilang di tombol ikon, promise rejection tak tertangani di aksi sekunder. |
| **Nit** | Preferensi gaya atau pilihan kata. | Penamaan, kalimat komentar, format baris yang disentuh. |

---

## 0. Gate otomatis

Jalankan dari root repositori (`D:/EntengRS`):

- **Semua gate sekaligus:** `pwsh -File scripts/gates.ps1` (Windows PowerShell) atau `bash scripts/gates.sh` (Git Bash/CI). Tambahkan `-Release` / `--release` untuk ikut `cargo build --release`; `-Quick` / `--quick` hanya fmt + typecheck UI.
- **Pre-commit (cepat):** `git config core.hooksPath .githooks` sekali per clone; hook menjalankan `cargo fmt --check` + `npm --prefix ui run typecheck`.
- **CI:** `.github/workflows/ci.yml` (windows-latest) menjalankan gate yang sama di setiap push/PR.

| Gate | Perintah | Ekspektasi |
|---|---|---|
| Typecheck UI | `npm --prefix ui run typecheck` (`tsc --noEmit`) | Exit 0 |
| Build produksi UI | `npm --prefix ui run build` | `tsc` + `vite build` sukses; `ui/dist/assets/index-<hash>.js` baru dihasilkan (wajib ada sebelum build Rust) |
| Format | `cargo fmt --check` | Bersih (baseline 2026-12-20: bersih) |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Nol warning (baseline 2026-12-20: bersih) |
| Test Rust | `cargo test` | Semua lulus (baseline: 65 lib + 5 integrasi) |
| Kompilasi Rust (lib + bin + test) | `cargo check --tests` | Tanpa error, tanpa warning |
| Exe release (perubahan yang memengaruhi rilis) | `cargo build --release` (atau `scripts/gates.* -Release`) | Sukses; exe meng-embed hash bundle baru dan nama event/command baru |
| Paritas katalog | dicakup `cargo test` | `id.json` dan `en.json` punya key/placeholder identik; `Record<Key,string>` TS mencakup ID/EN |

Catatan:
- Gate UI berjalan lebih dulu karena `ui/dist` harus ada sebelum `cargo check`/`clippy`/`test`/`build` (`tauri::generate_context!` meng-embed `ui/dist` saat kompilasi). Jika `ui/node_modules` belum ada: `npm --prefix ui ci`.
- Perubahan UI baru terlihat di aplikasi desktop setelah `npm --prefix ui run build` **lalu** `cargo build --release`.
- Jika `vite build` gagal di `prepareOutDir` dengan timeout sandbox/`rmSync` (umum terjadi saat `ui/dist` sudah ada di lingkungan sandbox), hapus `ui/dist` lalu build ulang; skrip gate sudah menghapus `ui/dist` lebih dulu.
- Jangan menjalankan aplikasi sebagai Administrator di mesin produksi untuk review; gunakan mock/unit test untuk logika mutasi dan sisakan smoke test manual untuk VM atau profil sekali pakai.

---

## 1. Checklist PR umum (setiap perubahan)

- [ ] Perubahan terfokus; file tak terkait tidak diformat ulang atau direfaktor.
- [ ] Deskripsi PR menyatakan: apa yang berubah, mengapa, kriteria penerimaan PRD yang terdampak, dan bagaimana diverifikasi.
- [ ] Perilaku sesuai `entengrs-prd.md`; tidak ada invariant dari `docs/CODING_STANDARDS.md` §1 yang dilemahkan.
- [ ] Fungsi/command/DTO publik baru punya doc comment atau nama yang jelas; komentar menjelaskan urutan/keanehan Windows yang tidak obvious.
- [ ] Tidak ada `unwrap()` / `expect()` / `panic!()` baru di kode non-test.
- [ ] Tidak ada kode mati, import tak terpakai, atau dependensi tak terpakai baru.
- [ ] Jalur error mengembalikan error (atau memberi tahu pengguna); tidak ada yang gagal senyap.
- [ ] Test ditambah/diperbarui untuk logika yang berubah; perbaikan bug menyertakan regression test yang gagal tanpa perbaikan.
- [ ] `locales/backend/id.json` dan `en.json` diperbarui bersamaan jika ada teks backend baru/berubah.
- [ ] `ui/src/lib/i18n.ts` `ID` dan `EN` diperbarui bersamaan jika ada teks UI baru/berubah.
- [ ] DTO di `ui/src/lib/tauri.ts` diperbarui agar cocok dengan setiap perubahan signature/return command.
- [ ] Log memori workspace diperbarui jika perubahan substantif.

---

## 2. Checklist aksi mutasi / fitur

Gunakan untuk perubahan apa pun yang menulis ke registry, filesystem, service, paket Appx, atau pengaturan sistem.

- [ ] Action key ada di `ActionCatalog` dengan `mutates_system`, `requires_uac`, `may_require_reboot`, `recovery_mode`, `required_backups`, `required_tools`, `min_windows_build` yang benar.
- [ ] Validasi kapabilitas (`validate_capability`) menolak build/arsitektur/alat yang tidak didukung sebelum mutasi apa pun.
- [ ] Pratinjau menampilkan target, dampak, kebutuhan UAC, kebutuhan reboot, metode pemulihan, dan cadangan wajib.
- [ ] Jika aksi bisa dicapai dari pratinjau, command eksekusi menerima `expected_fingerprint` dan membandingkan `compute_fingerprint(action_key, target_summary, live_state)` dengan target live sebelum mutasi; drift mengembalikan `err.preview_drifted`.
- [ ] State pratinjau dibaca live (bukan hardcoded `"ready"`): nilai registry via `SettingsAdapter::read_setting`, status startup via `StartupAdapter::is_enabled`, dst.
- [ ] Sesi dan aksi dibuat transaksional (`create_session` → `record_action_start_tx`).
- [ ] **Semua cadangan wajib dibuat dan diverifikasi sebelum mutasi pertama** (`ensure_mandatory_backups`). Jika cadangan gagal, belum ada yang tertulis dan aksi ditandai `failed`.
- [ ] Pemindahan file/karantina: manifest disimpan sebelum memindahkan, di-hash streaming (tanpa membaca seluruh file ke memori), dan ditulis ulang sesuai item yang benar-benar dipindah (`rewrite_artifact_payload`).
- [ ] Mutasi memakai argumen command tervalidasi (`ParameterValidator`) atau method adapter; tanpa string shell; tanpa path dari frontend di luar root tervalidasi.
- [ ] Sukses dicatat hanya setelah mutasi benar-benar diterapkan; JSON hasil memuat outcome (hitungan, exit code, ringkasan, langkah berikutnya).
- [ ] Saat error apa pun: status aksi `failed`, event error ditambahkan, sesi selesai `failed`, error dikembalikan ke UI.
- [ ] Hasil sebagian dilaporkan jujur (`failed`, `waiting_reboot`, atau `partial_failed`); teks ringkasan sesuai hasil aktual.
- [ ] Aksi yang butuh reboot menetapkan `waiting_reboot`, bukan `succeeded`.
- [ ] `reconcile_interrupted_sessions` menangani kosakata status aksi tersebut tanpa salah klasifikasi.

---

## 3. Checklist cadangan dan rollback

- [ ] Setiap spec `mutates_system: true` mendeklarasikan minimal satu `required_backups` (test `every_mutating_action_declares_backup_contract`).
- [ ] Payload cadangan memuat semua yang dibutuhkan untuk restore (mis. `{ change, previous_data }` untuk settings; JSON `StartupTarget` untuk startup; locator manifest Appx untuk debloat; pasangan folder yang di-rename untuk Windows Update).
- [ ] `expected_post_state` diisi bila rollback harus mendeteksi perubahan eksternal (tweak registry, item startup); rollback membandingkannya dengan `current_state` dan mengembalikan `ConflictDetected` alih-alih menimpa.
- [ ] Rollback Windows Update menolak menimpa folder yang dibuat ulang Windows setelah perbaikan (`WindowsUpdateError::Conflict`).
- [ ] `rollback_history_action` punya arm eksplisit untuk setiap action key `DirectRollback` yang benar-benar memulihkan target. **Tanpa `RollbackApplier` no-op untuk direct rollback**; key direct-rollback tak dikenal mengembalikan `err.rollback_unsupported`.
- [ ] Aksi `WindowsRecoveryGuided` mengembalikan `WindowsRecoveryGuide` (cakupan, referensi restore point, langkah) dan tidak memutasi apa pun.
- [ ] `get_session_details` hanya menandai `can_direct_rollback = true` bila aksi `succeeded`, spec `DirectRollback`, dan ada cadangan terverifikasi yang bukan restore point/recycle bin.
- [ ] Restore karantina: memeriksa semua konflik tujuan sebelum memindahkan apa pun; toleran terhadap entri manifest yang tidak pernah dipindah; menandai cadangan `used`, aksi `rolled_back`, dan menambah event.
- [ ] Restore Appx memverifikasi checksum artefak config, memasang ulang dari locator manifest tersimpan, dan memperbarui status.
- [ ] Rollback aksi gagal/sebagian tidak berpura-pura sukses; pesan outcome sesuai kenyataan.
- [ ] Test mencakup jalur sukses, jalur konflik, dan jalur cadangan gagal memblokir mutasi.

---

## 4. Checklist elevasi dan keamanan

- [ ] Pekerjaan baca-saja berjalan tanpa elevasi. Hanya aksi dengan `requires_uac: true` yang membutuhkan token elevated.
- [ ] Command yang butuh Administrator memanggil `require_elevated(lang)` dan mengembalikan `err.admin_required`; UI menampilkan error dengan jelas dan mengarahkan ke tombol "UAC" di sidebar.
- [ ] Eksekusi elevated lewat `WindowsElevatedLauncher` / `--elevated-worker`; worker memvalidasi action key, allowlist executable, dan metakarakter terlarang via `ParameterValidator`.
- [ ] Eksekusi elevated sinkron: exit code dibaca via `ShellExecuteExW` + `WaitForSingleObject` + `GetExitCodeProcess`; exit code non-nol dianggap gagal.
- [ ] Argumen elevated di-quote dengan `quote_windows_arg` (aturan CommandLineToArgvW; test mencakup JSON dengan quote, spasi, backslash di akhir).
- [ ] Tidak ada executable/action key baru di allowlist tanpa justifikasi; `chkdsk_readonly` tetap menolak `/f` dan `/r`.
- [ ] Nilai dari frontend divalidasi ulang di backend: path cleaner (`cleaner_allowed_roots` + `is_allowed_cleaner_path`), huruf drive (`[A-Z]:`), lokasi folder startup (`is_startup_folder_location`), IPv4 (`validate_ipv4`), GUID power plan (`is_valid_guid`).
- [ ] Tanpa konstruksi string shell, tanpa `cmd /C` dengan input pengguna, tanpa interpolasi PowerShell dari string tak tervalidasi (stripping single quote tidak cukup untuk kode baru — validasi atau kirim via `-EncodedCommand`/parameter).
- [ ] Penghapusan/pemasangan ulang PowerShell meng-escape atau membuang single quote; nama paket divalidasi terhadap aturan protected/safe sebelum penghapusan.
- [ ] `tauri.conf.json` mempertahankan CSP ketat (tanpa `unsafe-eval`, tanpa origin remote, `object-src 'none'`, `frame-ancestors 'none'`).
- [ ] `capabilities/default.json` tetap minimal; permission baru dijustifikasi dan dibatasi untuk window `main`.
- [ ] Log dan event melewati `sanitize_log_message`; output mentah `ipconfig /all` atau alat lain tidak pernah ditulis ke `action_events` atau log UI.
- [ ] Tidak ada rahasia, token, atau path spesifik mesin yang di-commit.

---

## 5. Checklist command Tauri

- [ ] Command `async` dan pekerjaan berat (spawn proses, registry, FS, jaringan, PowerShell) berjalan di dalam `spawn_blocking`.
- [ ] `State<'_, AppState>` tidak dipindahkan ke closure; `Arc::clone(&state.db)` dan `state.backup_manager()` yang ditangkap. Tidak ada `MutexGuard` ditahan melewati `.await`.
- [ ] Command terdaftar di `src/main.rs` `generate_handler!`.
- [ ] Argumen `camelCase` di `ui/src/lib/tauri.ts` dan memetakan ke parameter snake_case Rust; menerima `lang: Option<Language>` untuk teks terlokalisasi.
- [ ] DTO return `Serialize` dan dicerminkan di `ui/src/lib/tauri.ts`.
- [ ] Command berjalan lama memancarkan event progres dengan payload terdokumentasi (mis. `integrity-progress`); nama event kebab-case; listener frontend didaftarkan hanya di runtime Tauri dan dilepas di `finally`.
- [ ] Error berupa `Err(String)` dengan pesan terlokalisasi dan bisa ditindaklanjuti; tanpa panic.
- [ ] Command tidak membocorkan error OS mentah ke UI tanpa konteks.
- [ ] Command baru yang memutasi state mengikuti §2 dan §3.

---

## 6. Checklist frontend dan aksesibilitas

- [ ] Semua panggilan backend lewat `callBackend<T>()`; tanpa `invoke` langsung di halaman.
- [ ] Setiap aksi UI yang memutasi membuka modal pratinjau sebelum eksekusi:
  - tweak memakai `preview_tweak` dan mengirim `expectedFingerprint` ke `apply_tweak_by_id`;
  - item startup memakai `preview_startup_item` dan mengirim `expectedFingerprint` ke `disable_startup_item`;
  - preset, debloat, cleaner, alat integritas, perbaikan Windows Update/network/shell memakai `handlePreview` / `showPreview`.
- [ ] Callback konfirmasi menangani error: toast tampil, modal tertutup, promise resolve `false`; tanpa unhandled rejection (cek setiap `onClick={async () => …}` punya try/catch/finally atau memanggil handler yang menangkap).
- [ ] Indikator progres digerakkan event nyata (`integrity-progress`) atau await nyata; timer kosmetik tidak pernah mengklaim selesai saat error.
- [ ] State loading/busy menonaktifkan tombol pemicu dan direset di `finally`.
- [ ] Key list stabil (`key={item.id}` atau package full name); bentrok nama ganda dihindari pada key busy.
- [ ] Nilai awal `useState` tidak bergantung pada data async yang datang belakangan (mis. `osFilter` diturunkan dari `osBuild` lewat state pilihan `null`, bukan initializer sekali jalan).
- [ ] Label tombol cocok dengan id status running (mis. Utilities memakai `wu`/`net`/`shell` konsisten untuk nilai `running` dan perbandingannya).
- [ ] Semua teks yang terlihat pengguna memakai `t(lang, key, vars)`; key ditambahkan ke `ID` dan `EN`; placeholder sama.
- [ ] Label/deskripsi dari backend dilokalkan lewat peta helper di `i18n.ts` atau dengan mengirim `lang` ke backend.
- [ ] Styling memakai variabel CSS; tema gelap dan terang diverifikasi kontrasnya.
- [ ] Modal: `role="dialog"`, `aria-modal="true"`, label aksesibel, Escape menutup saat tidak sibuk, tombol tutup punya `aria-label`, keyboard bisa menjangkau konfirmasi/batal.
- [ ] Tombol ikon-saja punya nama aksesibel; form punya label/placeholder.
- [ ] Tanpa `any`, tanpa `@ts-ignore`; tipe DTO diimpor dari `lib/tauri.ts`.
- [ ] `ui/dist` dibangun ulang setelah perubahan UI dan exe release dibangun ulang sebelum verifikasi di aplikasi desktop.

---

## 7. Checklist lokalisasi

- [ ] Backend: key baru ditambahkan ke `locales/backend/id.json` dan `en.json`, terurut, placeholder identik (ditegakkan test).
- [ ] Backend: command menerima `lang` dan memakai `tr`/`tr_args`; tanpa teks Indonesia hardcoded di respons command baru.
- [ ] Tweak: judul/deskripsi/rollback note akurat mendeskripsikan nilai/perilaku registry sebenarnya (mis. `Start = 4` adalah "Disabled", bukan "Manual"); teks kode, `en.json`, dan `id.json` konsisten.
- [ ] UI: `ID` dan `EN` sama-sama mendefinisikan setiap key; `EN` bertipe `Record<Key, string>` sehingga `tsc` gagal jika ada key hilang.
- [ ] Label status/severity backend yang dipetakan UI (status kesehatan, label pemulihan, kategori cleaner, penyedia DNS) masih cocok dengan tabel pemetaan di `i18n.ts`; jika teks backend berubah, perbarui pemetaannya.
- [ ] Angka, ukuran byte, dan persentase diformat konsisten (`formatBytes`, satu desimal untuk persentase).

---

## 8. Checklist pengujian

- [ ] Unit test mencakup logika murni (parser, fingerprinting, transisi status, penjaga path, round-trip quote).
- [ ] Test integrasi di `tests/windows_release.rs` mencakup kontrak rilis (penolakan kapabilitas, backup gagal memblokir, penolakan drift, guided recovery, rekonsiliasi interupsi, metrik delta nol, paritas katalog).
- [ ] Mock dipakai untuk `CommandRunner`, adapter, `RestorePointProvider`, `DiagnosticsCollector`, `ConnectivityProbe`; tanpa mutasi registry/service/Appx/FS nyata.
- [ ] Test filesystem memakai `tempfile::tempdir()`; test DB memakai `Database::open_in_memory()`.
- [ ] Test streaming meng-override `run_streaming` (atau mengandalkan fallback default) dan memeriksa progres callback maupun event yang tersimpan.
- [ ] Regression test ditambahkan untuk setiap bug yang diperbaiki (lihat tabel jebakan).
- [ ] Nama test mendeskripsikan perilaku, bukan langkah implementasi.
- [ ] Tidak ada test yang bergantung pada bahasa host, output PowerShell host, atau akses jaringan.

---

## 9. Checklist rilis

- [ ] `cargo test` semua hijau; `cargo check --tests` bersih; tanpa warning clippy baru di file yang disentuh.
- [ ] `npx tsc --noEmit` dan `npm --prefix ui run build` lulus; `ui/dist` berisi bundle baru.
- [ ] `cargo build --release` lulus; timestamp `target/release/enteng-rs.exe` diperbarui dan memuat hash bundle baru (`grep -a "index-<hash>.js"`), nama command baru, dan nama event baru.
- [ ] `Cargo.lock` tidak memuat crate yang sudah dihapus/tak terpakai.
- [ ] Smoke test manual di Windows 10 1903+ dan Windows 11 (x64; ARM64 bila tersedia):
  - [ ] Launch → Dashboard siap < 1 dtk; RAM idle < 50 MB (ukur dan catat perangkat/metodenya).
  - [ ] Scan → temuan + saran tampil; sesi scan bisa dibuka ulang dari Riwayat dengan ringkasan.
  - [ ] Tweak: Pratinjau → Konfirmasi → diterapkan; Urungkan dari Riwayat memulihkan nilai sebelumnya; drift setelah pratinjau ditolak dengan pesan pratinjau baru.
  - [ ] Item startup (Registry dan folder Startup) dinonaktifkan → Urungkan memulihkan.
  - [ ] Debloat: paket terlindungi tombolnya disabled; paket aman dihapus → Urungkan memasang ulang.
  - [ ] Cleaner: pratinjau → pindah ke Recycle Bin; file terkunci yang dilewati dilaporkan.
  - [ ] Alat integritas: baris progres live muncul saat SFC/DISM berjalan; ringkasan + langkah berikutnya tampil; eksekusi non-elevated menampilkan pesan butuh admin.
  - [ ] Perbaikan Windows Update / Network / Shell: pratinjau → konfirmasi; rollback sesuai kontrak (Windows Update memulihkan atau melaporkan konflik; network menampilkan guided recovery).
  - [ ] Riwayat: tombol panduan pemulihan muncul untuk SFC/DISM/network; log event terbaca.
  - [ ] Toggle bahasa ID ⇄ EN memperbarui UI, katalog tweak, dan temuan scan; toggle tema berfungsi di kedua mode.
  - [ ] CSP: tanpa error console; IPC dan event (`integrity-progress`) berjalan di bawah CSP yang dikonfigurasi.
- [ ] Tidak ada kerusakan sistem permanen pada skenario yang diuji; restore point ada sebelum aksi SFC/DISM/Appx.

---

## 10. Jebakan regresi umum

| Jebakan | Yang dicek | Referensi |
|---|---|---|
| Rollback mengklaim sukses tanpa memulihkan | Arm `rollback_history_action` ada dan memanggil restore nyata; fallback `_` menolak direct rollback tak dikenal | `src/tauri_commands.rs` |
| Aksi tertinggal `running` setelah error | Jalur error memperbarui status ke `failed` + event error | `settings.rs`, `startup.rs`, `appx.rs`, `cleanup.rs`, `integrity.rs`, `network.rs`, `windows_update.rs` |
| Backup ditulis setelah mutasi | Manifest/artefak dibuat sebelum penulisan pertama; ditulis ulang setelahnya bila perlu | `cleanup_via_quarantine`, `repair_windows_update` |
| Elevasi fire-and-forget | `launch_elevated` menunggu dan mengembalikan exit code; pemanggil cek `exit_code == 0` | `windows/elevation.rs`, `settings.rs`, `startup.rs` |
| `explorer.exe` memblokir selamanya | Pakai `spawn_detached`, bukan `run()`/`output()` | `repair/shell.rs` |
| Command Tauri sinkron berat membekukan UI | `async` + `spawn_blocking`; tanpa `State` dipindah ke closure | `src/tauri_commands.rs` |
| UI menampilkan state awal yang basi | `osFilter` memakai pilihan `null` yang diturunkan dari `osBuild`; id running cocok | `pages/Tweaks.tsx`, `pages/Utilities.tsx` |
| Hasil SFC salah lapor di Windows berbahasa Indonesia | Deteksi output bersih mencakup frasa EN dan ID | `repair/integrity.rs` |
| Progres SFC/DISM baru muncul setelah selesai | `run_streaming` + listener `integrity-progress` aktif | `windows/elevation.rs`, `pages/Utilities.tsx` |
| Fingerprint pratinjau tidak pernah diverifikasi | `expectedFingerprint` dikirim dan dibandingkan dengan state live | `apply_tweak_by_id`, `disable_startup_item` |
| Path/target arbitrer dari webview | Whitelist root cleaner, cek huruf drive, cek folder startup | `src/tauri_commands.rs` |
| Paket sistem UWP bisa dihapus | `is_protected_package` + `is_safe_debloat_package` di backend dan tombol disabled yang dicerminkan di UI | `lightener/appx.rs`, `pages/Debloat.tsx` |
| Label/nilai tweak tidak cocok | Judul/desc sesuai `new_data` sebenarnya; path registry benar (mis. QoS di bawah `...\Windows\Psched`) | `lightener/tweaks.rs`, locale JSON |
| Redaksi log memotong atau melewatkan token | `sanitize_log_message` meredaksi per token, semua kemunculan | `db/mod.rs` |
| Preset mengklaim peningkatan tanpa pengukuran | Metrik before/after direkam via `SystemMetricsCollector`; flag improvement hanya jika delta > 0 | `apply_preset_tweaks`, `presets.rs` |
| Teks UI hilang di salah satu bahasa | Key `ID`/`EN` lengkap; test paritas JSON backend lulus | `ui/src/lib/i18n.ts`, `locales/backend/*.json` |
| UI yang ter-embed basi setelah perubahan | `npm --prefix ui run build` sebelum `cargo build --release`; verifikasi hash bundle di exe | `tauri.conf.json`, `target/release` |

---

## 11. Template sign-off review

```markdown
### Ringkasan review
- Cakupan: <file/fitur yang direview>
- Kriteria PRD / kontrak: <tautan atau kutipan>
- Gate otomatis: cargo check [ ], cargo test [ ], clippy (tanpa warning baru) [ ], tsc [ ], vite build [ ], release build [ ]

### Temuan
| Severity | Lokasi | Temuan | Tindakan yang diminta |
|---|---|---|---|
| Blocker/Major/Minor/Nit | path:line | … | … |

### Cakupan checklist
- §1 Umum [ ]
- §2 Aksi mutasi [ ] (jika relevan)
- §3 Cadangan & rollback [ ] (jika relevan)
- §4 Elevasi & keamanan [ ] (jika relevan)
- §5 Command Tauri [ ] (jika relevan)
- §6 Frontend & aksesibilitas [ ] (jika relevan)
- §7 Lokalisasi [ ]
- §8 Pengujian [ ]
- §9 Rilis [ ] (jika relevan)

### Keputusan
- [ ] Disetujui
- [ ] Disetujui dengan tindak lanjut minor
- [ ] Perlu perubahan (Blocker/Major tercantum di atas)
```
