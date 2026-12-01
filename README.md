# Resource Monitoring (dulu: sazai-speedmonitoring)

Dashboard pemantau desktop **SAZAI Resource Monitor**. Windows memakai WinForms; macOS dan Linux memakai tampilan Tactical Dark v2.0 dengan kolektor masing-masing OS. Bahasa Indonesia (default) dan English tersedia. Riwayat Windows di bawah mencakup nama lama `LaptopDashboard`/`sazai-speedmonitoring`.

## macOS dan Linux

Paket pratinjau desktop di [GitHub Releases](https://github.com/SyaefulAxl/sazai-resmon/releases):

- **macOS 12.3+ · Apple Silicon dan Intel**: buka `SAZAI-ResMon-macOS-universal.dmg` dan tarik aplikasi ke **Applications**. Build pratinjau ditandatangani ad hoc dan belum dinotariskan Apple. macOS mungkin meminta persetujuan untuk aplikasi ini di **System Settings → Privacy & Security** setelah percobaan pertama membuka.
- **Linux x86_64 atau arm64**: `.deb` untuk Ubuntu 22.04+/Debian 12+, atau `.AppImage` untuk distro kompatibel yang mendukung AppImage. Contoh: `sudo apt install ./SAZAI-ResMon-Linux-x86_64.deb`. Untuk AppImage, beri izin eksekusi (`chmod +x SAZAI-ResMon-Linux-x86_64.AppImage`) dan jalankan file tersebut.

Dashboard berisi baterai, cuaca, suhu, trafik jaringan real-time (↑ unggah di atas ↓ unduh), sistem, GPU/NPU/CPU, dan penyimpanan. **Bar** selalu tersedia; **Tray** menampilkan ringkasan, proses teratas dan grafik suhu CPU 60 menit. **Bar menu** macOS menaruh angka live di status bar. Pada Linux, ikon Panel memerlukan desktop yang mendukung StatusNotifier/AppIndicator; gunakan Bar untuk menampilkan angka terus-menerus. **Pengaturan** menyimpan bahasa, tema Tactical Dark/Terminal, autostart, dan kota cuaca. Lokasi perkiraan, IP publik dan ISP melalui `ipwho.is` bersifat opsional; cuaca menggunakan Open-Meteo.

Suhu dibaca tanpa `sudo`: macOS melalui AppleSMC (Intel) atau IOKit/HID (Apple Silicon); Linux dari `hwmon` dan thermal zones. Saat firmware/VM/driver tidak membuka sensor, nilainya `—`. macOS juga menunjukkan status termal OS. Ringkasan dan peringatan panas memakai CPU Package atau sensor CPU terpanas yang tersedia; suhu SSD/GPU dan headroom ke batas termal tidak digunakan untuk peringatan CPU. Watt, RPM, NPU dan metrik baterai terperinci bergantung pada perangkat. Trafik jaringan merupakan laju byte adaptor, termasuk trafik LAN.

Riwayat bulanan dan log peringatan dibuka lewat **Riwayat (CSV)**. Data disimpan di `~/Library/Application Support/com.sazai.resmon` (macOS) atau `${XDG_DATA_HOME:-~/.local/share}/com.sazai.resmon` (Linux). Penjaga zona waktu dan pengendali proses OneDrive adalah fitur dari instalasi Windows.

### Build (macOS/Linux)

Build memerlukan Rust stabil dan Node.js. Pada macOS, instal Xcode Command Line Tools. Pada Debian/Ubuntu, instal paket build `build-essential libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev` (dan `libfuse2` untuk AppImage pada Ubuntu 22.04). Dari `desktop/`:

```sh
npm ci
npm run dev
# Linux: npm run build -- --bundles deb,appimage -- --locked
# Mac: rustup target add aarch64-apple-darwin x86_64-apple-darwin
# Mac: APPLE_SIGNING_IDENTITY=- npm run build -- --target universal-apple-darwin --bundles app -- --locked
```

`sazai-resmon --sample` mencetak satu sampel JSON dari kolektor lokal. Workflow [Build ResMon for macOS and Linux](.github/workflows/desktop.yml) membangun dan memeriksa paket pada runner masing-masing. Untuk menerbitkan pratinjau, buat dan push tag Git ringan (`vX.Y.Z-preview.N`) pada commit build macOS yang lulus, lalu jalankan [Publish ResMon desktop preview](.github/workflows/publish-desktop.yml) dengan tag dan ID build.

## Windows

## Fitur

| Kartu | Isi |
|---|---|
| ⚡ Baterai | %, watt real-time (mW dari WMI `BatteryStatus`), laju, tegangan, energi mWh, kesehatan (design capacity via `powercfg /batteryreport`), estimasi penuh/menyala |
| 🌐 Internet | Pemakaian real-time ↑/↓ dari counter 64-bit per adaptor (`GetIfTable2`), total sesi, total counter adaptor, puncak, dan grafik mini 3 menit. Sampel hilang, pindah adaptor, reset counter, dan sleep/wake membentuk jeda tanpa lonjakan palsu. IP publik + ISP. |
| 🌧 Cuaca | Open-Meteo + **lokasi berprioritas**: `location.txt` (manual) → **GPS/Windows Location perangkat** (dipakai bila wajar, <300 km dari IP) → **geolokasi IP** → default Sukajadi. GPS Windows bisa salah saat VPN aktif (kasus nyata: melapor Dhaka padahal IP Bekasi) — uji plausibilitas Haversine otomatis menolaknya dan memakai IP. Reverse-geocode nama kota via BigDataCloud (id/en). Cache `wx_cache.json`, refresh 5 mnt |
| 💻 Sistem | CPU, RAM tersedia, commit/limit, laju pembacaan dari disk akibat paging, persentase pagefile aktif, uptime, dan ruang drive sistem. Detail PC dan Windows ada di kartu GPU·NPU·CPU. |
| 🌡 SUHU | **CPU Package atau core terpanas yang terbaca** sebagai angka utama, rata-rata/rentang sensor sebagai informasi terpisah. Kipas RPM dan daya CPU W tampil saat tersedia. |
| 💾 Penyimpanan | Semua drive + bar pemakaian berwarna, aktivitas disk real-time (perf counter) |
| 🎮 GPU·NPU·CPU | Win32_VideoController + VRAM registry, NPU via `PNPClass='ComputeAccelerator'`, CPU cores/threads |

## 4 mode tampilan (mode.txt)

- **taskbar** — widget DI DALAM taskbar bawaan (teknik TrafficMonitor: `WS_CHILD`+`SetParent` ke `Shell_TrayWnd`, render `UpdateLayeredWindowIndirect` alpha per-piksel) — menampilkan ↑/↓ internet, % baterai + watt, CPU, dan suhu CPU
- **tray** — ikon area notifikasi (flyout ringkasan)
- **bar** — bar ramping di atas taskbar
- **full** — dashboard jendela (auto-fit)

## Bahasa

- Disimpan di `lang.txt` (`id`/`en`); default `id`.
- Ganti: klik kanan **ikon tray** → "Switch to English" / "Ganti ke Bahasa Indonesia" — UI dibangun ulang seketika.

## Build

```powershell
.\build.ps1   # csc .NET Framework bawaan + embed app.manifest -> ResourceMonitoring.exe
```

**`app.manifest` WAJIB** — tanpa deklarasi `supportedOS` Win8+, Windows menolak layered child window (err 87) → widget taskbar tidak pernah tampil.

Windows v2.0 menambahkan tes regresi untuk contoh `temps.json` lama, jaringan, dan tekanan RAM/disk. Jalankan `.\build.ps1 -Tests` lalu `.\WindowsTelemetryTests.exe`. Buat installer dan ZIP dengan `.\installer\pack.ps1 -Compiler <lokasi-ISCC.exe> -OutputDir <folder-output>`. Gunakan Inno Setup 7.1.1 atau lebih baru agar uninstaller v1.4.0 ikut terganti. Workflow [Verify ResMon Windows](.github/workflows/windows.yml) menguji pemasangan bersih, upgrade dari v1.4.0, dan uninstall setelah upgrade.

## Install

- **EXE installer** (`ResourceMonitoring-Setup.exe`, Inno Setup, per-user tanpa admin, pilihan "Jalankan saat Windows nyala") — lihat GitHub Releases.
- **ZIP portable** — ekstrak, jalankan `ResourceMonitoring.exe`.
- (Tidak ada MSI: pembuat MSI butuh WiX/SDK; installer EXE Inno sudah setara untuk pengguna umum.)

## Cara download & update dari GitHub Releases (panduan singkat)

**GitHub Releases = tempat file siap-pakai diunduh.** Halaman: [sazai-resmon/releases](https://github.com/SyaefulAxl/sazai-resmon/releases).

1. **Cari versi terbaru**: buka halaman Releases → rilis **paling atas** dengan label hijau **Latest** adalah yang disarankan. Judulnya memuat versi + ringkasan perubahan (changelog ada di bawah judul, dua bahasa).
2. **Pilih file (bagian Assets)**:
   - `ResourceMonitoring-Setup.exe` — ⭐ untuk hampir semua orang. Double-klik → wizard (pilih bahasa ID/EN, centang autostart) → Install.
   - `ResourceMonitoring-Portable.zip` — ekstrak ke folder/USB → jalankan `ResourceMonitoring.exe` (tidak menyentuh sistem).
   - `Source code` — abaikan (untuk developer).
3. **SmartScreen**: jika muncul "Windows protected your PC" → **More info → Run anyway** (normal untuk exe tanpa sertifikat digital berbayar; sumbernya repo ini sendiri).
4. **Update**: pilih **Keluar** dari menu tray. Jalankan Setup ke folder instalasi lama agar mode, bahasa, tema, dan riwayat tetap terbawa. Untuk salinan portable, ekstrak ZIP ke folder lama. Jika kolektor v1.x masih mengunci EXE portable, buat file kosong `temps.stop` di folder yang sama dan tunggu kolektor berhenti sebelum menyalin EXE baru. Cek versi di footer dashboard.
5. **Notifikasi versi baru**: tombol **Watch** (kanan atas halaman repo) → **Custom** → centang **Releases**.
6. Istilah: **Repo** = gudang proyek (kode/README) · **Releases** = file unduhan · **Assets** = daftar file dalam satu rilis · **Tag vX.Y.Z** = nomor versi (makin besar = makin baru).

*EN (short): GitHub Releases is this project's download page. Open the repo's Releases page → pick the newest release marked **Latest** → download either `ResourceMonitoring-Setup.exe` (installer; if SmartScreen warns, More info → Run anyway) or `ResourceMonitoring-Portable.zip` (extract & run). To get notified of new versions: Watch → Custom → Releases. Updates: run the newest Setup.exe over the old install; check the installed version in the dashboard footer.*



## Kartu SUHU & kolektor

- WMI standar di kebanyakan laptop modern tidak mengekspos suhu: `MSAcpi_ThermalZoneTemperature` di-tolak (Access denied) untuk proses biasa dan bernilai 0 walau admin; `MSFT_StorageReliabilityCounter` ditolak; `BatteryStatus.Temperature` sering kosong. Solusi: **kolektor Administrator** (exe yang sama, argumen `--tempsvc`) membaca semua sensor via **LibreHardwareMonitorLib** (ring-0, + **PawnIO**; IGCL untuk Intel GPU) lalu menulis `temps.json` tiap 5 detik; dashboard (proses biasa) hanya membaca file itu.
- Kolektor menunggu dashboard dari folder instalasi yang sama hingga 90 detik saat login. Setelah dashboard aktif, kolektor tetap berjalan di mode taskbar/tray dan berhenti saat dashboard **Keluar**. `temps.stop` menjedakannya sampai diaktifkan lagi.
- Bila `temps.json` usang, dashboard mencoba ulang tiap 60 detik melalui task **ResourceMonitoring-TempSvc** yang sudah terdaftar dengan target EXE dan argumen yang sesuai. Pada pemasangan baru tanpa task, gunakan **Aktifkan (UAC)** bila ingin menjalankan kolektor.
- **PawnIO** (https://github.com/namazso/PawnIO.Setup) harus terpasang sekali — tanpa itu suhu CPU/GPU tidak muncul.
- Laptop yang diuji: Lenovo BEE (Core Ultra 9 285H, 16C/16T, Intel Arc 140T 16GB, WD SN7100S NVMe). RPM kipas tidak terekspos (fan via EC) — baris kipas tetap disiapkan untuk mesin lain.

## Peringatan dan riwayat Windows v2.0

- **Suhu:** peringatan berdasarkan sensor CPU aktual ≥85°C pada pembacaan berurutan. `Distance to TjMax` adalah selisih ke batas termal dan dikeluarkan dari ringkasan. Flyout menampilkan puncak dan grafik suhu CPU 60 menit; data hilang ditampilkan sebagai jeda.
- **Tekanan RAM:** peringatan setelah sekitar 15 detik dengan commit ≥95% limit, atau RAM rendah disertai pembacaan paging aktif. Pembacaan paging mencakup berkas yang dipetakan; penggunaan pagefile ditampilkan terpisah. Daftar proses RAM memakai **private commit**.
- **Drive sistem:** peringatan jika bebas ≤15 GiB, atau ≤10% dan ≤50 GiB. Peringatan aktif terlihat di dashboard/flyout, tercatat di `history\alerts.log`, dan dipicu kembali setelah kondisi pulih.
- **OneDrive:** menu **Ingatkan saat CPU OneDrive tinggi** opsional. Gunakan **Pause syncing** / **Resume syncing** pada ikon OneDrive; OneDrive menangani jadwal unpause dan menampilkan status sinkronisasi. Setting `autopause.txt` lama dibiarkan sebagai arsip.
- CSV baru `history\history-v2-YYYY-MM.csv` menyimpan suhu CPU/peak, kondisi memori, disk, dan proses teratas. Berkas CSV lama tetap dapat dibuka dari menu tray.

## Pelajaran penting (riwayat bug, tetap berlaku)

1. **Baterai 0 W**: driver laptop melapor properti legacy `ChargeRate` (mW) — bukan `ChargeRateInMilliwatts`; `BatteryStaticData` gagal → design capacity via powercfg XML.
2. **Bocor handle**: semua query WMI lewat `Util.WmiRows()` (disposal penuh); scope dipakai ulang, disk lewat `PerformanceCounter`.
3. **Err 87 layered**: app.manifest (supportedOS) WAJIB.
4. **Widget "loncat"**: lebar kolom SELALU dari templat tetap; tepi kanan di-cache 10 dtk.
5. **DPI 200%**: font piksel `Util.S(pt)*4/3`; `Form.Scale()` dilarang.
6. **Compiler csc v4 = C# 5**: dilarang `out var` inline, `is X t`, `?.`, string interpolation, tuple.
7. **i18n**: teks hanya lewat `Lang.T("kunci")` — jangan hardcode string UI baru.

## Pembaruan 2026-10-18 (v1.2.0 — Proses Teratas, peringatan, siklus baterai, CPU di widget)

- **PROSES TERATAS** di flyout tray (dan proses #1 CPU di tooltip tray): sampling delta CPU per nama proses + agregat RAM tiap ~3 detik — langsung menjawab "apa yang membuat laptop panas/berat". (Verifikasi log: `OneDrive 22.6% · Code 8.6% · node 5.5% | chrome 5.0 GB · Code 4.1 GB · node 1.9 GB`.)
- **Peringatan balloon tray**: suhu rata-rata ≥85°C (jeda 10 mnt), RAM ≥90% (jeda 10 mnt), baterai ≤15% saat tidak mengisi (jeda 30 mnt) — teks dua bahasa.
- **CPU di widget taskbar**: kolom suhu kini dua baris — suhu (baris 1) + `CPU xx%` (baris 2, warna berubah ≥50% oranye, ≥80% merah).
- **Siklus baterai** dari `powercfg /batteryreport /XML` (CycleCount) digabung ke baris Kesehatan: "Kesehatan: 97.3% (desain 84,000 mWh) · 213 siklus".
- **Flyout diperbesar** (560 px) dan ditata ulang — seksi SUHU + PROSES TERATAS di atas tombol (sebelumnya ada tumpang-tindih LAd/tombol dari seksi lama).
- Versi: exe/installer/manifest → 1.2.0.

## Pembaruan 2026-10-18 (v1.3.0 — Riwayat: grafik suhu 60 menit, CSV per bulan, log alert)

- **Grafik suhu 60 menit terakhir** di flyout (sparkline; sampel tiap 30 detik, buffer 120 titik) — melihat tren panas sekilas.
- **Perekaman CSV otomatis**: `history\history-YYYY-MM.csv` (satu baris per menit): `waktu;temp_avg;temp_min;temp_max;cpu_pct;ram_pct;batt_pct;batt_w;top_cpu` — bisa dibuka kapan saja di Excel/Notepad (pemisah `;`, locale Indonesia).
- **Log peringatan**: `history\alerts.log` mencatat setiap balloon (suhu/RAM/baterai) dengan stempel waktu.
- **Menu tray "Buka riwayat (CSV)"** → membuka folder `history` langsung dari ikon tray.
- Versi 1.3.0 (exe/installer/manifest).

## Pembaruan 2026-10-18 (v1.3.1 — Penjaga zona waktu otomatis di kolektor)

- **Kolektor kini juga penjaga zona waktu**: tiap ~2 menit membaca zona dari registry (fresh — `TimeZoneInfo.Local` di-cache per-proses, pernah bikin tes gagal) dan menjalankan `tzutil /s` bila menyimpang dari target. Target default **SE Asia Standard Time (WIB)**; bisa diubah lewat `tz.txt` (satu baris berisi TimeZoneInfo ID). Kolektor sudah berjalan sebagai Administrator, jadi tidak perlu task/UAC tambahan.
- Terverifikasi dua arah di mesin ini: `TEMP-tz aktif, zona=Bangladesh...` → `TEMP-tz koreksi Bangladesh -> SE Asia` dalam 2 menit, dan sebaliknya saat target diubah.
- Konteks laptop ini: zona pernah ditarik ke Dhaka berulang oleh auto-timezone/lokasi (sisa cache VPN OpenVPN) — `tzautoupdate` + `lfsvc` sudah dimatikan; penjaga ini lapisan terakhir agar kasus serupa self-heal.
- Versi 1.3.1 (exe/installer/manifest).

## Pembaruan 2026-10-18 (v1.4.0 — Auto-pause OneDrive; diganti pada v2.0)

- **Auto-pause OneDrive saat beban berat**: sampler proses memantau `OneDrive.Sync.Service`; bila ≥25% CPU bertahan ~60 detik → OneDrive dijeda otomatis 20 menit (proses dihentikan), lalu dinyalakan kembali otomatis (`OneDrive.exe /background`) dengan jeda dingin 30 menit sebelum boleh menjeda lagi. Ada notifikasi balloon (pause & resume), tercatat di `history\alerts.log`, dan toggle **menu tray "Auto-pause OneDrive (saat beban berat)"** (tersimpan di `autopause.txt`; default ON).
- Terverifikasi langsung: `TEMP-ap dijeda pada 33.3%` + `alerts.log [ONEDRIVE] dijeda otomatis (sync 33% CPU)`.
- Versi 1.4.0 (exe/installer/manifest).

## File

- `Dashboard.cs` — dashboard, kolektor, dan terjemahan.
- `Telemetry.cs` — parser sensor, penghitung jaringan/memori Windows, proses, dan peringatan.
- `app.manifest` — supportedOS + dpiAware (WAJIB)
- `build.ps1`, `screenshot.ps1`, `ResourceMonitoring.exe` (build terakhir)
- `LibreHardwareMonitorLib.dll` + dependensi (`DiskInfoToolkit.dll`, `RAMSPDToolkit-NDD.dll`, `HidSharp.dll`, `BlackSharp.Core.dll`, keluarga `System.*`)
- Runtime (tidak di-commit): `mode.txt`, `lang.txt`, `theme.txt`, `onedrive-alert.txt`, `wx_cache.json`, `dbg.log`, `temps.json`, `temps.stop`, dan `history\`.
