<p align="center">
  <img src="assets/logo_icon.png" alt="Logo EntengRS" width="120" height="120" />
</p>

<h1 align="center">EntengRS</h1>

<p align="center">
  <strong>Windows Optimizer &amp; Repair Toolkit</strong><br />
  Aplikasi desktop portabel berbasis Rust + Tauri + React untuk mendiagnosis, meringankan,<br />
  dan memperbaiki Windows 10 dan Windows 11 — dengan pratinjau, cadangan, dan rollback.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/versi-0.1.0-blue" alt="Versi 0.1.0" />
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Platform Windows 10 dan 11" />
  <img src="https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" alt="React 19" />
  <img src="https://img.shields.io/badge/TypeScript-5.8-3178C6?logo=typescript&logoColor=white" alt="TypeScript 5.8" />
  <img src="https://img.shields.io/badge/lisensi-MIT-green" alt="Lisensi MIT" />
</p>

---

## Daftar Isi

- [Jalankan Cepat](#jalankan-cepat)
- [Tentang EntengRS](#tentang-entengrs)
- [Fitur](#fitur)
- [Teknologi](#teknologi)
- [Prasyarat](#prasyarat)
- [Instalasi dan Build](#instalasi-dan-build)
- [Cara Penggunaan](#cara-penggunaan)
- [Struktur Proyek](#struktur-proyek)
- [Pengujian dan Gate Otomatis](#pengujian-dan-gate-otomatis)
- [Dokumentasi](#dokumentasi)
- [Kontribusi](#kontribusi)
- [Kredit](#kredit)
- [Lisensi](#lisensi)

---

## Jalankan Cepat

Buka **PowerShell** atau **CMD**, lalu tempel satu perintah berikut. Launcher akan meminta hak Administrator (UAC), mengunduh versi terbaru bila diperlukan, dan langsung membuka aplikasi EntengRS.

**PowerShell**

```powershell
irm https://raw.githubusercontent.com/nuellpr/EntengRS/main/scripts/entengrs.ps1 | iex
```

**CMD**

```cmd
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://raw.githubusercontent.com/nuellpr/EntengRS/main/scripts/entengrs.ps1 | iex"
```

Atau dari salinan lokal repositori:

```powershell
.\scripts\entengrs.ps1
```

```cmd
scripts\entengrs.cmd
```

Cara kerja launcher:

- Jika sesi belum Administrator, launcher membuka ulang dirinya lewat prompt UAC lalu menjalankan aplikasi sebagai Administrator.
- Executable dicari berurutan: `ENTENGRS_EXE` → build lokal `target\release\enteng-rs.exe` → salinan terpasang `%LOCALAPPDATA%\EntengRS\bin\enteng-rs.exe` → unduh langsung `EntengRS-x64.exe` dari URL rilis terbaru (`releases/latest/download/EntengRS-x64.exe`) tanpa memakai API GitHub.
- Executable belum ditandatangani secara digital, sehingga Windows SmartScreen dapat menampilkan peringatan saat pertama kali diunduh — pilih **More info → Run anyway** bila Anda memercayai sumbernya.

---

## Tentang EntengRS

EntengRS adalah utilitas desktop Windows yang menggabungkan diagnostik, optimasi ringan, debloat, pembersihan file, perbaikan sistem, pengaturan DNS, dan riwayat pemulihan dalam satu antarmuka — tersedia sebagai aplikasi desktop (GUI) dan antarmuka command-line untuk PowerShell/CMD.

Setiap tindakan yang mengubah sistem mengikuti alur yang sama: **pratinjau → konfirmasi → cadangan wajib → eksekusi → catat riwayat → dapat diurungkan**. Tidak ada telemetri dan tidak ada panggilan jaringan dari aplikasi; seluruh data tersimpan lokal di komputer pengguna.

Spesifikasi kebutuhan lengkap tersedia di [`entengrs-prd.md`](entengrs-prd.md).

---

## Fitur

### Dashboard dan Diagnostik

- Pemindaian **baca-saja** untuk CPU, RAM, disk, entri startup (Registry Run), dan inventaris paket UWP.
- Skor kesehatan sistem (0–100) beserta status dan temuan yang bisa ditindaklanjuti.
- Rekomendasi tindakan yang terhubung langsung ke modul terkait.
- Ringkasan pemindaian disimpan ke riwayat dan dapat dibuka kembali.

### Tweaks dan Preset

- **73 tweak terkurasi** (General, Privacy, Services, Network, Visual, Explorer/Taskbar) dengan judul, dampak, risiko, dan catatan rollback.
- Setiap tweak melewati pratinjau dan verifikasi *fingerprint* kondisi target sebelum diterapkan.
- Tiga preset aplikasi massal: **Safe**, **Balanced**, dan **Max Performance**, lengkap dengan metrik RAM/proses sebelum dan sesudah.
- Cadangan Registry otomatis untuk setiap perubahan; rollback mengembalikan nilai sebelumnya atau mendeteksi konflik bila target berubah di luar EntengRS.

### Debloat+

- Daftar paket UWP yang terpasang, dengan pencarian dan filter.
- Paket sistem yang dilindungi (Store, Security UI, App Installer, runtime, dll.) tidak dapat dihapus.
- Hanya paket dalam kategori aman yang dapat di-debloat; paket lain ditolak backend dan tombolnya dinonaktifkan.
- Penghapusan memerlukan manifest pemulihan dan restore point; pemulihan tersedia dari riwayat.
- Manajemen item startup (Registry Run dan folder Startup) dengan konfirmasi dan rollback.

### System Cleaner

- Pemindaian enam kategori: file sementara, cache Prefetch, cache Windows Update, cache thumbnail/ikon, laporan error WER, dan Recycle Bin.
- File dipindahkan ke **Recycle Bin** (bukan dihapus permanen) dengan konfirmasi pratinjau.
- File yang sedang digunakan dilewati dan dilaporkan; path divalidasi terhadap daftar root yang diizinkan.

### Utilities dan Repair

- **Integritas sistem:** `sfc /scannow`, `DISM /RestoreHealth`, dan `chkdsk` baca-saja dengan progres live, ringkasan, dan langkah berikutnya.
- **Reset Windows Update:** menghentikan layanan terkait, mencadangkan `SoftwareDistribution` dan `Catroot2`, lalu memulai ulang layanan.
- **Perbaikan jaringan:** flush DNS, reset Winsock, reset TCP/IP, dengan deteksi kebutuhan reboot.
- **Perbaikan shell dan Store:** memulai ulang Explorer dan memindahkan cache bermasalah ke karantina.
- **Power Plan:** melihat dan mengganti skema daya.
- **Restore Point:** membuat titik pemulihan sistem.

### DNS Manager

- Melihat DNS aktif, menguji latensi penyedia, dan menerapkan DNS preset: **Cloudflare**, **Google**, **Quad9**, **AdGuard**, dan **OpenDNS**.
- Mendukung DNS primer/sekunder kustom dan reset kembali ke DHCP.
- Perubahan DNS memerlukan hak Administrator dan tervalidasi di backend.

### Riwayat dan Pemulihan

- Semua sesi dan aksi tercatat di SQLite lokal, termasuk event, cadangan, dan hasil.
- **Urungkan** langsung untuk tweak, startup, debloat, pembersihan, dan Windows Update — dengan deteksi konflik.
- **Panduan Pemulihan** untuk tindakan yang memerlukan intervensi manual (SFC, DISM, reset jaringan, CHKDSK).
- Rekonsiliasi otomatis sesi yang terputus saat aplikasi ditutup paksa.

### Pengaturan

- Bahasa antarmuka: **Bahasa Indonesia** dan **English**.
- Tema: **Obsidian Forge (Gelap)** dan **Alabaster Studio (Terang)**.
- Informasi runtime (versi, arsitektur, direktori data) dan preferensi tersimpan di disk.

### CLI (PowerShell dan CMD)

- Executable konsol **`enteng-cli.exe`** dibangun bersama aplikasi desktop dan dapat dipakai dari **PowerShell** maupun **CMD**.
- **Wajib dijalankan sebagai Administrator.** Tanpa hak Administrator, perintah operasional ditolak dengan pesan jelas dan exit code `2`.
- Opsi `--elevate` memunculkan prompt UAC lalu membuka ulang perintah di jendela Administrator; wrapper CLI `scripts/enteng-cli.ps1` dan `scripts/enteng-cli.cmd` sudah mengaktifkannya otomatis.
- Perintah yang tersedia: `scan`, `tweaks` (`list`, `apply`, `preset`), `startup` (`list`, `disable`), `debloat` (`list`, `remove`), `cleaner` (`scan`, `run`), `repair` (`integrity`, `windows-update`, `network`, `shell`), `dns` (`show`, `ping`, `set`, `reset`, `flush`), `history` (`list`, `show`, `rollback`), `power` (`list`, `set`), dan `restore-point` (`list`, `create`).
- Mendukung keluaran `--json` untuk otomasi, `--yes` untuk melewati konfirmasi, `--lang id|en`, serta mengikuti kontrak yang sama dengan GUI: konfirmasi, cadangan wajib sebelum mutasi, pencatatan riwayat, dan `history rollback`.

### Keamanan dan Prinsip

- **Pratinjau sebelum mutasi** — target, dampak, kebutuhan UAC, kebutuhan reboot, dan metode pemulihan selalu ditampilkan.
- **Cadangan sebelum mutasi** — cadangan wajib dibuat dan diverifikasi lebih dulu; jika gagal, eksekusi diblokir.
- **Elevasi terkendali** — worker Administrator dengan allowlist executable/aksi dan validasi argumen; exit code selalu diperiksa.
- **Tidak ada kegagalan senyap** — aksi yang gagal ditandai `failed` beserta event error.
- **Log tersanitasi** — token/rahasia diredaksi sebelum disimpan.
- **CSP ketat** pada WebView dan kapabilitas Tauri minimal.

---

## Teknologi

| Lapisan | Teknologi |
|---|---|
| Backend | Rust 2021, Tauri 2, `windows-sys` 0.59 |
| Database | SQLite via `rusqlite` (bundled) |
| Diagnostik | `sysinfo` 0.33 |
| Frontend | React 19, TypeScript 5.8, Vite 6, Tailwind CSS 4, `lucide-react` |
| Build | `cargo build --release` (portabel, `crt-static`), `vite build` |
| Kualitas | `rustfmt`, `clippy -D warnings`, unit + integration test, GitHub Actions |

---

## Prasyarat

**Untuk menjalankan aplikasi**

- Windows 10 versi 1903 (build 18362) atau lebih baru, atau Windows 11.
- WebView2 Runtime (sudah tersedia di Windows 11 dan Windows 10 yang terpasang Microsoft Edge).

**Untuk build dari source**

- [Rust](https://rustup.rs/) stable dengan toolchain MSVC (`x86_64-pc-windows-msvc`; tambahkan `aarch64-pc-windows-msvc` untuk ARM64).
- [Node.js](https://nodejs.org/) 20 atau lebih baru (CI menggunakan Node 22) beserta npm.
- Git.

---

## Instalasi dan Build

### 1. Clone repositori

```bash
git clone https://github.com/nuellpr/EntengRS.git
cd EntengRS
```

### 2. Pasang dependensi UI

```bash
npm --prefix ui ci
```

### 3. Build

```bash
npm --prefix ui run build
cargo build --release
```

> `ui/dist` wajib ada sebelum build Rust karena `tauri::generate_context!` meng-embed bundle UI ke dalam executable.

Hasil build berupa **executable portabel** (tanpa installer):

```text
target/release/enteng-rs.exe     # aplikasi desktop (GUI)
target/release/enteng-cli.exe    # antarmuka command-line (PowerShell/CMD)
```

Untuk build dengan target eksplisit (x64/ARM64):

```bash
cargo build-x64      # target/x86_64-pc-windows-msvc/release/enteng-rs.exe
cargo build-arm64    # target/aarch64-pc-windows-msvc/release/enteng-rs.exe
```

### Mode pengembangan (opsional)

```bash
cargo install tauri-cli --version "^2"
cargo tauri dev
```

Tauri akan menjalankan Vite dev server (`http://localhost:5173`) dan membuka jendela aplikasi.

---

## Cara Penggunaan

1. **Jalankan aplikasi** dengan klik ganda `enteng-rs.exe`. Aplikasi berjalan sebagai pengguna standar; tombol **UAC** di sidebar digunakan untuk membuka ulang sebagai Administrator saat diperlukan.
2. **Pindai PC** dari Dashboard untuk melihat skor kesehatan, temuan, dan rekomendasi. Pemindaian bersifat baca-saja.
3. **Pilih modul** di sidebar: Tweaks & Preset, Debloat+, System Cleaner, Utilities & Repair, DNS Manager, atau Riwayat & Pemulihan.
4. **Pratinjau dan konfirmasi** setiap tindakan yang mengubah sistem melalui modal pratinjau. Tweak dan item startup juga diverifikasi ulang terhadap kondisi terbaru sebelum dieksekusi.
5. **Pantau hasil** melalui toast notifikasi dan log progres (misalnya saat SFC/DISM berjalan).
6. **Urungkan bila perlu** dari halaman Riwayat & Pemulihan. Untuk tindakan berpanduan, ikuti langkah pemulihan yang ditampilkan.
7. **Atur bahasa dan tema** di halaman Pengaturan.

### Penggunaan CLI lewat PowerShell dan CMD

Selain launcher GUI (`scripts/entengrs.ps1` / `scripts/entengrs.cmd`), tersedia CLI `enteng-cli.exe` untuk otomasi. CLI **wajib berjalan sebagai Administrator**; wrapper `enteng-cli.ps1` / `enteng-cli.cmd` otomatis meminta elevasi UAC:

```powershell
# PowerShell (dari root proyek)
.\scripts\enteng-cli.ps1 scan
.\scripts\enteng-cli.ps1 tweaks preset balanced
.\scripts\enteng-cli.ps1 cleaner run temp --yes
.\scripts\enteng-cli.ps1 repair integrity sfc
```

```cmd
REM CMD (dari root proyek)
scripts\enteng-cli.cmd scan
scripts\enteng-cli.cmd dns set 1.1.1.1 1.0.0.1 --yes
scripts\enteng-cli.cmd history list
```

Jika jendela PowerShell/CMD sudah dibuka sebagai Administrator, executable CLI dapat dipanggil langsung:

```powershell
.\target\release\enteng-cli.exe scan --json
.\target\release\enteng-cli.exe --help
```

Perilaku penting:

- Tanpa hak Administrator, perintah operasional ditolak dengan exit code `2` dan pesan untuk membuka PowerShell/CMD sebagai Administrator atau menambahkan `--elevate`.
- `--elevate` membuka jendela Administrator baru (UAC) dengan argumen yang sama dan menambahkan `--pause` agar keluaran tetap terlihat.
- Konfirmasi interaktif ditampilkan sebelum mutasi; gunakan `--yes` untuk otomasi non-interaktif.
- Kode keluar: `0` sukses, `1` gagal saat eksekusi, `2` kesalahan penggunaan atau bukan Administrator.

### Lokasi data

| Data | Lokasi default |
|---|---|
| Database riwayat | `%LOCALAPPDATA%\EntengRS\enteng.db` |
| Cadangan (Registry/Config/Karantina) | `%LOCALAPPDATA%\EntengRS\backups\` |
| Karantina file | `%LOCALAPPDATA%\EntengRS\quarantine\` |
| Preferensi | `%LOCALAPPDATA%\EntengRS\preferences.json` |

Direktori data dapat dipindahkan dengan mengatur variabel lingkungan `ENTENGRS_DATA_DIR` sebelum menjalankan aplikasi.

---

## Struktur Proyek

```text
EntengRS/
├─ assets/                  # Logo aplikasi dan aset gambar
├─ docs/                    # Standar coding dan checklist review
├─ locales/backend/         # Katalog teks backend: id.json dan en.json
├─ migrations/              # Migrasi skema SQLite (append-only)
├─ scripts/                 # Launcher GUI (entengrs.*), wrapper CLI (enteng-cli.*), gate (gates.*)
├─ .github/workflows/       # Workflow CI (GitHub Actions)
├─ .githooks/               # Pre-commit hook (fmt + typecheck UI)
├─ src/
│  ├─ bin/enteng-cli.rs     # Entry point executable CLI (konsol)
│  ├─ cli.rs                # Parser argumen dan implementasi perintah CLI
│  ├─ actions/              # Katalog aksi, validasi kapabilitas, preview, fingerprint
│  ├─ db/                   # Akses SQLite dan sanitasi log
│  ├─ diagnostics/          # Kolektor snapshot dan skor kesehatan
│  ├─ history/              # Rekonsiliasi sesi/aksi yang terputus
│  ├─ lightener/            # Tweaks, settings, startup, debloat, cleaner, preset
│  ├─ recovery/             # Artefak cadangan, rollback, dan dispatch pemulihan
│  ├─ repair/               # Integritas, Windows Update, jaringan, shell, DNS, utilitas
│  ├─ ui/                   # Preferensi (bahasa, tema)
│  ├─ windows/              # Elevasi, CommandRunner, validator, worker UAC
│  ├─ i18n.rs               # Penerjemah katalog backend
│  ├─ tauri_commands.rs     # Command Tauri dan DTO
│  └─ main.rs               # Entry point aplikasi desktop dan registrasi command
├─ tests/                   # Test integrasi kontrak rilis
├─ ui/
│  ├─ src/pages/            # Halaman per modul
│  ├─ src/components/       # Komponen bersama (PreviewModal, Sidebar, dll.)
│  ├─ src/lib/              # Wrapper invoke (tauri.ts) dan i18n (i18n.ts)
│  └─ dist/                 # Bundle UI hasil build (di-embed ke executable)
├─ tauri.conf.json          # Konfigurasi jendela, CSP, dan build
├─ Cargo.toml               # Dependensi Rust dan profil rilis
└─ entengrs-prd.md          # Product Requirements Document
```

---

## Pengujian dan Gate Otomatis

Jalankan seluruh gate dari root repositori:

```bash
# Windows PowerShell
pwsh -File scripts/gates.ps1

# Git Bash / CI
bash scripts/gates.sh
```

Opsi tambahan: `-Quick` / `--quick` (hanya format + typecheck UI), `-Release` / `--release` (termasuk `cargo build --release`), dan `-SkipUi` / `SKIP_UI=1`.

Gate yang dijalankan:

| Gate | Perintah |
|---|---|
| Typecheck UI | `npm --prefix ui run typecheck` |
| Build UI | `npm --prefix ui run build` |
| Format Rust | `cargo fmt --check` |
| Clippy ketat | `cargo clippy --all-targets -- -D warnings` |
| Test Rust | `cargo test` (71 unit + 5 integrasi) |

Gate yang sama berjalan otomatis di **GitHub Actions** ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) pada setiap push/PR, serta lewat **pre-commit hook**:

```bash
git config core.hooksPath .githooks
```

---

## Dokumentasi

| Dokumen | Isi |
|---|---|
| [`entengrs-prd.md`](entengrs-prd.md) | Spesifikasi kebutuhan produk, arsitektur, dan kriteria penerimaan |
| [`docs/CODING_STANDARDS.md`](docs/CODING_STANDARDS.md) | Standar penulisan kode Rust, command Tauri, frontend, i18n, dan pengujian |
| [`docs/REVIEW_CHECKLIST.md`](docs/REVIEW_CHECKLIST.md) | Checklist review per area, gate otomatis, jebakan regresi, dan template sign-off |

---

## Kontribusi

1. Baca [`docs/CODING_STANDARDS.md`](docs/CODING_STANDARDS.md) dan [`docs/REVIEW_CHECKLIST.md`](docs/REVIEW_CHECKLIST.md).
2. Aktifkan hook: `git config core.hooksPath .githooks`.
3. Buat perubahan pada branch terpisah, lalu pastikan `scripts/gates.sh` (atau `scripts/gates.ps1`) lulus.
4. Pastikan perubahan yang menyentuh mutasi sistem mematuhi kontrak pratinjau, cadangan, pencatatan status, dan rollback.
5. Buka Pull Request dengan deskripsi perubahan, kriteria PRD yang terdampak, dan hasil verifikasi.

---

## Kredit

- Ikon penyedia DNS (Cloudflare, Google, Quad9, AdGuard, OpenDNS) oleh **vectorlogozone** — pack Vector Logo, lisensi GPL.
- Ikon antarmuka oleh **Microsoft** (Fluent Solid) — lisensi MIT.

---

## Lisensi

Proyek ini dirilis di bawah **Lisensi MIT**. Lihat file [`LICENSE`](LICENSE) untuk teks lengkap.

```text
Copyright (c) 2026 xNuelZ
```

Anda bebas menggunakan, menyalin, mengubah, menggabungkan, menerbitkan, mendistribusikan, mensublisensikan, dan/atau menjual salinan perangkat lunak ini, dengan syarat menyertakan pemberitahuan hak cipta dan izin di atas pada semua salinan atau bagian penting perangkat lunak.
