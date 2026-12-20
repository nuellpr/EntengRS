# PRD: EntengRS

## Ringkasan Produk

EntengRS adalah aplikasi desktop portabel berbasis Rust untuk mendiagnosis Windows yang lambat, meringankan beban sistem, dan menjalankan perbaikan Windows. Aplikasi dibuka langsung ke dashboard dengan tombol **Pindai PC**. Hasil pemindaian menunjukkan temuan, dampaknya, dan tindakan yang disarankan. Sebelum menerapkan perubahan, pengguna dapat meninjau dampak dan metode pemulihannya. Riwayat menyimpan hasil optimasi dan perbaikan agar pengguna dapat membukanya kembali atau mengurungkan perubahan yang mendukung rollback langsung.

## Latar Belakang & Masalah

- Aplikasi bawaan, program startup, tugas terjadwal, layanan latar belakang, dan cache yang menumpuk dapat membebani PC dengan sumber daya terbatas. Pengguna sulit mengetahui mana yang paling relevan dengan kondisi PC mereka.
- Perbaikan bawaan seperti SFC, DISM, dan reset jaringan sering mengharuskan pengguna menjalankan perintah manual serta menafsirkan hasilnya sendiri.
- Optimizer pihak ketiga dapat menambah beban, menampilkan iklan, atau mengubah pengaturan sistem tanpa menunjukkan detail dan menyediakan cara pemulihan.

## Tujuan

- Memungkinkan pengguna memulai pemindaian dari layar pertama dan memperoleh saran tindakan berdasarkan temuan pada PC mereka.
- Menyediakan pusat perbaikan Windows dengan progres, hasil yang mudah dipahami, dan petunjuk langkah berikutnya.
- Memastikan 100% tindakan yang mengubah sistem memiliki mekanisme cadangan dan pemulihan yang tervalidasi sebelum tersedia untuk eksekusi.
- Mengukur perubahan RAM, jumlah proses latar belakang, atau ruang disk sesuai jenis optimasi. Ambang peningkatan ditetapkan setelah baseline tersedia.
- Mencapai nol kerusakan sistem permanen dalam pengujian rilis untuk skenario yang didukung.

## Target Pengguna

| Pengguna | Kebutuhan utama |
|---|---|
| Pengguna umum Windows 10/11, terutama pemilik PC atau laptop berspesifikasi rendah | Memindai PC, memahami penyebab perlambatan, dan menerapkan optimasi yang mudah dipratinjau dan dipulihkan. |
| Power user dan teknisi IT support | Menjalankan diagnosis serta perbaikan dari satu executable portabel per arsitektur, memantau progres, dan membuka riwayat tindakan untuk penelusuran masalah. |

## Ruang Lingkup (In/Out of Scope)

**Dalam cakupan**

- Windows 10 versi 1903 atau lebih baru dan Windows 11 64-bit, dengan target build x64 dan ARM64. Ketersediaan tindakan mengikuti kemampuan build Windows, arsitektur, dan konfigurasi PC.
- Versi awal mencakup pemindaian PC dan saran tindakan, perbaikan integritas sistem, pratinjau, cadangan, pemulihan, serta riwayat lokal. Optimasi dan kategori perbaikan lainnya dirilis bertahap.
- Antarmuka desktop dengan mode terang dan gelap serta Bahasa Indonesia dan Inggris. Alat perbaikan mengikuti kebutuhan koneksi masing-masing.

**Di luar cakupan**

- Dukungan untuk Windows 32-bit, Windows sebelum versi target, macOS, dan Linux.
- Manajemen PC jarak jauh, sinkronisasi riwayat melalui cloud, iklan, dan eksekusi skrip arbitrer dari antarmuka.
- Penghapusan permanen melalui tindakan optimasi, penonaktifan komponen keamanan inti, dan perubahan otomatis yang melewati pratinjau atau persetujuan pengguna.

## Fitur Utama

- **Dashboard dan Diagnostik** — memulai pemindaian dari layar pertama serta menampilkan skor kesehatan berdasarkan temuan yang bisa diperiksa | sub: Ringkasan CPU/RAM/Disk, Inventaris aplikasi bawaan dan dampak startup, Indikasi masalah sistem dan saran tindakan
- **Windows Lightener** — menerapkan optimasi yang dipilih pengguna dengan dampak dan opsi pemulihan yang terlihat sebelum eksekusi | sub: Debloat UWP kategori Aman dan Lanjutan, Manajemen startup dan tugas terjadwal, Pembersihan temp serta cache Windows Update dan browser/shader serta log lama, Penyesuaian layanan latar belakang dan efek visual serta privasi/telemetri Windows, Preset Aman/Seimbang/Performa Maksimal
- **Windows Repair Center** — menjalankan alat perbaikan Windows dan menerjemahkan hasilnya menjadi langkah lanjut yang jelas | sub: SFC `/scannow` dan DISM `/RestoreHealth`, Pemeriksaan disk dengan CHKDSK, Pemulihan Windows Update termasuk SoftwareDistribution dan Catroot2, Perbaikan jaringan melalui Flush DNS dan reset Winsock serta TCP/IP, Perbaikan Explorer/Taskbar/Store serta pembangunan ulang cache ikon dan thumbnail, Log progres dan ringkasan hasil
- **Pratinjau dan Pemulihan** — menampilkan rencana perubahan dan memastikan pemulihan siap sebelum eksekusi | sub: Pratinjau tanpa perubahan target, Pembuatan System Restore Point dan cadangan Registry sesuai cakupan tindakan, Cadangan konfigurasi dan karantina file, Tombol Urungkan untuk rollback langsung serta panduan pemulihan Windows
- **Riwayat dan Audit** — menyimpan hasil pemindaian, optimasi, perbaikan, dan pemulihan secara lokal | sub: Daftar sesi dan hasil, Detail tindakan serta status reboot, Perbandingan metrik sebelum dan sesudah, Akses ke pemulihan dari riwayat

### Urutan Rilis Sesuai Fase

| Fase | Cakupan rilis yang diusulkan |
|---|---|
| Fase 1 | Dashboard dan pemindaian dengan saran tindakan. Repair Center untuk SFC, DISM, dan pemeriksaan disk baca-saja. Pratinjau, pemeriksaan cadangan, riwayat lokal, dan pemulihan. Tindakan yang baru mendukung pemulihan Windows menampilkan panduan sesuai cakupan yang tervalidasi. |
| Fase 2 | Preset Aman, pengelolaan startup dan tugas terjadwal yang lolos validasi, serta pembersihan file terpilih melalui karantina. Tombol Urungkan dan pengukuran sebelum/sesudah tersedia untuk optimasi yang relevan. |
| Fase 3 | Preset Seimbang, debloat kategori Aman dengan pemulihan teruji, serta perluasan pembersihan cache. Tambahkan perbaikan Windows Update dan jaringan, termasuk status konektivitas dan kebutuhan reboot. |
| Fase 4 | Debloat kategori Lanjutan, penyesuaian layanan dan efek visual serta privasi/telemetri, preset Performa Maksimal, serta perbaikan Explorer, Taskbar, Store, dan cache ikon/thumbnail. Setiap tindakan baru mengikuti kriteria pemulihan yang sama. |

## User Flow

**Pengguna umum**

1. Buka EntengRS dan pilih **Pindai PC**.
2. Tinjau temuan dan pilih tindakan yang disarankan atau preset yang tersedia.
3. Periksa target perubahan, dampak, kebutuhan administrator atau reboot, serta cara pemulihan. Konfirmasi penerapan dan setujui UAC jika diperlukan.
4. Pantau progres, lalu baca ringkasan hasil. Buka kembali sesi melalui **Riwayat** dan pilih **Urungkan** jika tersedia.

**Power user dan teknisi IT support**

1. Mulai dari dashboard atau buka **Windows Repair Center** untuk memilih tindakan berdasarkan gejala.
2. Periksa prasyarat, target, dan dampak tindakan sebelum mengonfirmasi eksekusi.
3. Pantau log dan periksa status setiap langkah. Gunakan riwayat untuk meninjau hasil setelah reboot atau mengakses pemulihan.

**EntengRS dan Windows**

1. EntengRS memeriksa dukungan tindakan dan membaca kondisi awal untuk menyusun pratinjau.
2. Setelah persetujuan pengguna, Windows meminta elevasi bila diperlukan. EntengRS memeriksa ulang target dan memvalidasi cadangan sebelum perubahan pertama. Perubahan target sejak pratinjau memerlukan pratinjau baru.
3. EntengRS menjalankan tindakan dan mencatat hasil per langkah. Jika proses terhenti, tindakan yang sudah berjalan tetap tampil di riwayat untuk verifikasi atau pemulihan.
4. Saat pengguna meminta pemulihan, EntengRS memeriksa cadangan dan kondisi terkini, lalu menjalankan rollback langsung atau menampilkan alur pemulihan Windows yang sesuai.

### Diagram Alur Utama

```mermaid
sequenceDiagram
    actor U as "Pengguna Windows"
    participant A as "Aplikasi EntengRS"
    participant W as "Sistem Windows"
    participant H as "Riwayat lokal"

    U->>A: Pindai PC
    A->>W: Baca metrik dan kondisi sistem
    W-->>A: Kembalikan hasil pemeriksaan
    A-->>U: Tampilkan temuan dan saran
    U->>A: Pilih tindakan
    A-->>U: Tampilkan pratinjau dan metode pemulihan
    U->>A: Konfirmasi penerapan
    opt Elevasi diperlukan
        A->>W: Minta persetujuan UAC
        W-->>A: Kembalikan hasil persetujuan
    end
    alt Prasyarat dan cadangan yang dibutuhkan tervalidasi
        A->>H: Catat kondisi awal dan status eksekusi
        A->>W: Jalankan tindakan terpilih
        W-->>A: Kembalikan progres dan hasil
        A->>H: Simpan hasil per tindakan
        A-->>U: Tampilkan ringkasan dan langkah lanjut
        opt Pengguna meminta pemulihan
            U->>A: Buka sesi dan pilih pemulihan
            A->>H: Periksa cadangan dan status sesi
            A-->>U: Tampilkan hasil rollback atau panduan pemulihan
        end
    else UAC ditolak atau prasyarat gagal
        A-->>U: Tampilkan alasan tindakan batal
    end
```

## Kebutuhan Non-Fungsional

- **Performa** — startup kurang dari 1 detik dari peluncuran executable hingga tombol **Pindai PC** siap digunakan. RAM idle kurang dari 50 MB untuk proses aplikasi saat dashboard siap dan pemindaian belum berjalan. Protokol pengukuran dan perangkat acuan perlu ditetapkan.
- **Distribusi** — satu executable portabel per arsitektur, tanpa instalasi. Riwayat dan cadangan tersimpan lokal di folder data yang dapat ditulis oleh akun pengguna.
- **Hak akses** — dashboard dan pemeriksaan baca-saja berjalan dengan hak pengguna biasa selama API mengizinkan. Proses yang dielevasi memakai executable yang sama dan hanya menerima tindakan serta parameter yang lolos validasi.
- **Keamanan eksekusi** — pemeriksaan pratinjau tidak menulis ke target sistem. Tindakan perubahan memerlukan konfirmasi, pemeriksaan kondisi terbaru, dan cadangan sesuai jenis tindakan. Tindakan dengan cadangan wajib yang gagal dibuat atau diverifikasi diblokir.
- **Keandalan pemulihan** — pembuatan System Restore Point saja tidak memenuhi kontrak rollback. Tiap tindakan harus memiliki cakupan pemulihan yang teruji. Rollback langsung memverifikasi kondisi akhir dan berhenti jika perubahan lain pada target dapat tertimpa.
- **Ketahanan proses** — dasar pemulihan dan status eksekusi dicatat sebelum penulisan sistem. Setelah aplikasi ditutup paksa atau PC reboot, status yang belum terverifikasi ditampilkan untuk diperiksa sebelum percobaan ulang.
- **Privasi dan aksesibilitas** — penyimpanan lokal, tanpa iklan dan tanpa telemetri aplikasi. Log menyaring data sensitif dari keluaran alat sistem. Antarmuka mendukung navigasi keyboard, mode terang/gelap, dan Bahasa Indonesia/Inggris.

## Tech Stack

| Bagian | Rekomendasi | Alasan |
|---|---|---|
| Bahasa dan build | Rust stable, Cargo, MSVC untuk target `x86_64-pc-windows-msvc` dan `aarch64-pc-windows-msvc` | Menyediakan build portabel per arsitektur dan membatasi kode `unsafe` pada integrasi yang memerlukannya. |
| GUI | `egui` dan `eframe`, dengan backend `glow` sebagai pilihan awal | GUI Rust tanpa dependensi WebView. Kompatibilitas grafis dan penggunaan RAM diuji pada perangkat acuan. |
| Integrasi Windows | `windows-rs`, API Registry, WMI bila diperlukan, dan alat bawaan Windows dengan parameter tervalidasi | Memungkinkan pembacaan kondisi sistem, perubahan terarah, serta integrasi dengan fasilitas pemulihan Windows. |
| Eksekusi dan elevasi | Worker Rust di latar belakang, kanal progres, dan mode proses dengan elevasi UAC dari executable yang sama | Menjaga UI responsif dan membatasi elevasi pada tindakan yang memerlukannya. |
| Penyimpanan | SQLite melalui `rusqlite` dengan SQLite tertanam dan file cadangan lokal | Mendukung pencatatan status per tindakan secara transaksional dan menyimpan cadangan di luar database. |
| Lokalisasi dan pengujian | Fluent untuk katalog bahasa, `cargo test` untuk logika Rust, serta VM dan perangkat fisik Windows untuk uji sistem | Mendukung dua bahasa dan verifikasi tindakan pada matriks OS serta arsitektur target. |

### Arsitektur Sistem

```mermaid
flowchart LR
    U["Pengguna"] --> UI["GUI EntengRS"]
    UI --> D["Diagnostik baca-saja"]
    UI --> P["Perencana tindakan dan pratinjau"]
    D --> OS["API dan alat bawaan Windows"]
    D --> DB["SQLite lokal"]
    P --> E["Pelaksana dengan UAC bila diperlukan"]
    E --> B["Cadangan dan pemulihan"]
    E --> OS
    B --> OS
    B --> F["Folder cadangan lokal"]
    B --> DB
    E --> DB
    UI --> DB
```

### Database Schema

```mermaid
erDiagram
    SESSIONS ||--o{ ACTIONS : "memuat"
    ACTIONS ||--o{ ACTION_EVENTS : "mencatat"
    ACTIONS ||--o{ BACKUPS : "menggunakan"

    SESSIONS {
        integer id PK
        text kind
        text status
        text started_at
        text finished_at
        text summary_json
    }
    ACTIONS {
        integer id PK
        integer session_id FK
        text action_key
        text status
        text preview_json
        text result_json
    }
    ACTION_EVENTS {
        integer id PK
        integer action_id FK
        text created_at
        text level
        text message
    }
    BACKUPS {
        integer id PK
        integer action_id FK
        text kind
        text locator
        text status
    }
```

#### `sessions`

| Kolom | Tipe | Kegunaan |
|---|---|---|
| `id` | INTEGER PK | ID sesi lokal. |
| `kind` | TEXT | Pemindaian, optimasi, atau perbaikan. |
| `status` | TEXT | Status sesi, termasuk gagal, selesai sebagian, atau menunggu reboot. |
| `started_at` | TEXT | Waktu mulai dalam UTC. |
| `finished_at` | TEXT, nullable | Waktu akhir dalam UTC jika sesi telah selesai. |
| `summary_json` | TEXT | Temuan pemindaian, ringkasan hasil, atau metrik sebelum dan sesudah. |

#### `actions`

| Kolom | Tipe | Kegunaan |
|---|---|---|
| `id` | INTEGER PK | ID tindakan dalam riwayat. |
| `session_id` | INTEGER FK | Referensi ke `sessions.id`. |
| `action_key` | TEXT | ID tindakan dalam katalog Windows yang didukung. |
| `status` | TEXT | Status per tindakan, termasuk tertunda, gagal, menunggu reboot, atau dipulihkan. |
| `preview_json` | TEXT | Target, kondisi awal, prasyarat, dampak, dan metode pemulihan. |
| `result_json` | TEXT, nullable | Hasil validasi, kode keluar, status pemulihan, dan langkah berikutnya. |

#### `action_events`

| Kolom | Tipe | Kegunaan |
|---|---|---|
| `id` | INTEGER PK | ID peristiwa. |
| `action_id` | INTEGER FK | Referensi ke `actions.id`. |
| `created_at` | TEXT | Waktu peristiwa dalam UTC. |
| `level` | TEXT | Tingkat informasi, peringatan, atau kesalahan. |
| `message` | TEXT | Pesan progres atau kesalahan yang telah disaring. |

#### `backups`

| Kolom | Tipe | Kegunaan |
|---|---|---|
| `id` | INTEGER PK | ID rekaman cadangan. |
| `action_id` | INTEGER FK | Referensi ke `actions.id`. |
| `kind` | TEXT | Jenis cadangan, seperti restore point, Registry, konfigurasi, atau karantina. |
| `locator` | TEXT | ID restore point atau path relatif artefak di folder cadangan. |
| `status` | TEXT | Status validasi, penggunaan, atau kedaluwarsa cadangan. |

## Kriteria Selesai (Acceptance Criteria)

- [ ] **Pemindaian versi awal.** Dari layar pertama, satu klik memulai pemindaian. Setelah selesai, dashboard menampilkan CPU, RAM, disk, temuan aplikasi bawaan dan startup yang tersedia, serta saran yang merujuk pada temuan terkait.
- [ ] **Performa.** Pada setiap perangkat acuan yang disepakati, startup tercatat kurang dari 1 detik sampai tombol **Pindai PC** siap, dan RAM idle tercatat kurang dari 50 MB.
- [ ] **Kompatibilitas.** Executable x64 dan ARM64 lulus uji peluncuran, pemindaian, dan riwayat pada matriks Windows yang disepakati. Tindakan yang tidak didukung menampilkan alasannya sebelum pengguna dapat menerapkan tindakan.
- [ ] **Pratinjau.** Setiap tindakan perubahan menampilkan target, dampak, kebutuhan UAC dan reboot, serta metode pemulihan. Uji dry-run membuktikan target sistem tetap utuh.
- [ ] **Validasi sebelum perubahan.** Uji penolakan UAC, kegagalan cadangan wajib, dan perubahan target setelah pratinjau membuktikan tidak ada mutasi target hingga seluruh prasyarat kembali terpenuhi.
- [ ] **Repair Center versi awal.** SFC, DISM, dan CHKDSK baca-saja menampilkan progres ketika alat menyediakannya, status aktivitas ketika persentase tidak tersedia, serta ringkasan hasil per tindakan yang dapat dibuka kembali.
- [ ] **Pemulihan.** Untuk 100% tindakan perubahan yang dirilis, uji mendokumentasikan metode pemulihan dan kondisi yang berhasil dipulihkan. Tindakan yang mendukung rollback langsung lulus uji **Urungkan** dari riwayat. Tindakan dengan pemulihan Windows menampilkan cakupan dan langkah pemulihan yang tervalidasi.
- [ ] **Interupsi.** Uji gagal sebagian, penutupan paksa, dan reboot membuktikan riwayat tetap bisa membedakan tindakan sukses, gagal, menunggu reboot, dan belum terverifikasi. Tidak ada eksekusi ulang otomatis atas perubahan yang statusnya belum terverifikasi.
- [ ] **Dampak optimasi.** Setiap preset yang dirilis menyimpan metrik sebelum dan sesudah dengan kondisi ukur yang konsisten, termasuk bila hasilnya nihil. Klaim peningkatan hanya ditampilkan jika pengukuran menunjukkan perbaikan.
- [ ] **Cakupan rilis.** Untuk setiap fase, tindakan baru lulus uji deteksi ketersediaan, pratinjau, eksekusi, riwayat, dan pemulihan dengan nol kerusakan permanen pada skenario uji yang didukung.
- [ ] **Antarmuka.** Alur pemindaian, pratinjau, Repair Center, dan riwayat dapat diselesaikan dengan keyboard serta diverifikasi dalam Bahasa Indonesia dan Inggris pada mode terang dan gelap.

## Task Breakdown untuk AI Coding Agent

- [ ] T1 — Buat kerangka aplikasi dan konfigurasi build x64 serta ARM64 | fitur: Dashboard dan Diagnostik | prioritas: utama | file: Cargo.toml | depends: none | kompleksitas: S
- [ ] T2 — Kumpulkan metrik CPU RAM dan disk serta inventaris startup dan UWP | fitur: Dashboard dan Diagnostik | prioritas: utama | file: src/diagnostics/collector.rs | depends: T1 | kompleksitas: L
- [ ] T3 — Petakan temuan ke skor kesehatan dan saran tindakan | fitur: Dashboard dan Diagnostik | prioritas: utama | file: src/diagnostics/recommendations.rs | depends: T2 | kompleksitas: M
- [ ] T4 — Implementasikan dashboard dan alur Pindai PC | fitur: Dashboard dan Diagnostik | prioritas: utama | file: src/ui/dashboard.rs | depends: T3 | kompleksitas: M
- [ ] T5 — Buat skema SQLite dan pencatatan transaksional per tindakan | fitur: Riwayat dan Audit | prioritas: utama | file: migrations/001_initial.sql | depends: T1 | kompleksitas: M
- [ ] T6 — Susun katalog tindakan dan validasi kemampuan Windows per target | fitur: Pratinjau dan Pemulihan | prioritas: utama | file: src/actions/catalog.rs | depends: T1 | kompleksitas: M
- [ ] T7 — Buat pratinjau baca-saja dan pemeriksaan ulang kondisi target | fitur: Pratinjau dan Pemulihan | prioritas: utama | file: src/actions/preview.rs | depends: T6 | kompleksitas: M
- [ ] T8 — Buat pelaksana tindakan dengan UAC dan validasi parameter | fitur: Pratinjau dan Pemulihan | prioritas: utama | file: src/windows/elevation.rs | depends: T7 | kompleksitas: L
- [ ] T9 — Implementasikan restore point serta validasi cadangan Registry dan konfigurasi | fitur: Pratinjau dan Pemulihan | prioritas: utama | file: src/recovery/backup.rs | depends: T5, T8 | kompleksitas: L
- [ ] T10 — Implementasikan rollback per tindakan dan alur pemulihan Windows | fitur: Pratinjau dan Pemulihan | prioritas: utama | file: src/recovery/rollback.rs | depends: T9 | kompleksitas: L
- [ ] T11 — Integrasikan SFC DISM dan pemeriksaan disk baca-saja | fitur: Windows Repair Center | prioritas: utama | file: src/repair/integrity.rs | depends: T9 | kompleksitas: L
- [ ] T12 — Tampilkan progres dan ringkasan hasil perbaikan | fitur: Windows Repair Center | prioritas: utama | file: src/ui/repair.rs | depends: T11 | kompleksitas: M
- [ ] T13 — Rekonsiliasi status tindakan setelah interupsi atau reboot | fitur: Riwayat dan Audit | prioritas: utama | file: src/history/reconcile.rs | depends: T5, T11 | kompleksitas: M
- [ ] T14 — Tampilkan riwayat sesi dan akses ke pemulihan | fitur: Riwayat dan Audit | prioritas: utama | file: src/ui/history.rs | depends: T10, T13 | kompleksitas: M
- [ ] T15 — Terapkan katalog Indonesia dan Inggris serta mode terang dan gelap | fitur: Dashboard dan Diagnostik | prioritas: penting | file: src/ui/preferences.rs | depends: T4, T12, T14 | kompleksitas: M
- [ ] T16 — Implementasikan perubahan startup dan tugas terjadwal beserta pemulihannya | fitur: Windows Lightener | prioritas: penting | file: src/lightener/startup.rs | depends: T10 | kompleksitas: L
- [ ] T17 — Implementasikan pembersihan file melalui karantina dan pemulihan | fitur: Windows Lightener | prioritas: penting | file: src/lightener/cleanup.rs | depends: T10 | kompleksitas: L
- [ ] T18 — Susun preset bertahap dan catat metrik optimasi sebelum dan sesudah | fitur: Windows Lightener | prioritas: penting | file: src/lightener/presets.rs | depends: T2, T16, T17 | kompleksitas: M
- [ ] T19 — Implementasikan debloat UWP dengan verifikasi ketersediaan pemulihan | fitur: Windows Lightener | prioritas: penting | file: src/lightener/appx.rs | depends: T10, T18 | kompleksitas: L
- [ ] T20 — Implementasikan rangkaian perbaikan Windows Update | fitur: Windows Repair Center | prioritas: penting | file: src/repair/windows_update.rs | depends: T10, T12 | kompleksitas: L
- [ ] T21 — Implementasikan perbaikan jaringan dan pelacakan kebutuhan reboot | fitur: Windows Repair Center | prioritas: penting | file: src/repair/network.rs | depends: T10, T12 | kompleksitas: L
- [ ] T22 — Tambahkan pengaturan layanan efek visual serta privasi dan telemetri Windows | fitur: Windows Lightener | prioritas: tambahan | file: src/lightener/settings.rs | depends: T10, T18 | kompleksitas: L
- [ ] T23 — Implementasikan perbaikan Explorer Taskbar Store dan cache shell | fitur: Windows Repair Center | prioritas: tambahan | file: src/repair/shell.rs | depends: T10, T12 | kompleksitas: L
- [ ] T24 — Buat uji rilis Fase 1 untuk kompatibilitas performa interupsi dan pemulihan | fitur: Pratinjau dan Pemulihan | prioritas: utama | file: tests/windows_release.rs | depends: T14, T15 | kompleksitas: L

## Pertanyaan Terbuka

- Build dan edisi Windows mana yang menjadi matriks rilis minimum pada x64 dan ARM64, terutama untuk Windows 10?
- Perangkat spesifikasi rendah mana yang menjadi acuan, bagaimana kondisi startup dan pengukuran RAM ditetapkan, dan berapa batas ukuran executable per arsitektur?
- Beban kerja mana yang digunakan untuk membandingkan RAM serta proses latar belakang, dan berapa ambang peningkatan yang layak dijadikan KPI?
- Tindakan apa saja yang masuk setiap preset dan kategori debloat setelah pemulihan diverifikasi pada matriks Windows?
- Untuk tindakan perbaikan yang tidak memiliki rollback langsung, cakupan pemulihan apa yang harus lulus uji sebelum tindakan diaktifkan?
- Berapa batas ruang disk dan masa simpan untuk riwayat, cadangan, serta karantina, dan bagaimana aplikasi menampilkan tanggal berakhirnya opsi **Urungkan**?