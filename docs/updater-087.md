# Updater Android 0.8.7 — resume, retry, split APK, dan batas foreground service

Catatan jujur untuk perubahan item 3+4 (dan provider Facebook item 10 ada di
`src-tauri/src/providers.rs`). Ditulis supaya keputusan dan batasnya tidak
hilang; bukan materi promosi.

## Temuan arsitektur (sebelum perubahan)

Unduhan APK Android **tidak** terjadi di `src-tauri/src/updater.rs`.
Alurnya lama:

1. `updater.rs::download_and_install_update` (cfg android) memanggil
   `crate::platform::mobile::download_and_install_apk`.
2. Itu plugin Tauri `tauri-plugin-account-session`
   (`src-tauri/plugins/account-session/src/lib.rs`) yang meneruskan ke
   Kotlin `AccountSessionPlugin.downloadAndInstallApk`.
3. Kotlin mengunduh dengan `HttpURLConnection` ke
   `cacheDir/updates/<nama>.apk.part`, lalu rename dan membuka pemasang
   sistem. Di sinilah masalahnya: file `.part` **dihapus** di awal unduhan
   dan di blok `catch`, tidak ada header `Range`, tidak ada retry, dan pesan
   error mentah (Inggris/Mandarin, mis. `SocketException: Software caused
   connection abort`) diteruskan apa adanya ke UI. Di jaringan lemah,
   unduhan besar yang putus di 90% mengulang dari 0%.

## Yang diubah di 0.8.7 (hanya `updater.rs`, plugin Kotlin tidak disentuh)

Unduhan dipindah ke Rust: `download_apk_resumable` di `updater.rs`.

- **Resume HTTP Range**: file `<nama>.apk.part` di
  `app_cache_dir/updates/` dipertahankan saat gagal. Percobaan berikutnya
  mengirim `Range: bytes=<offset>-` (plus `If-Range` dari ETag tersimpan).
  - Server menjawab `206` dan `Content-Range` mulai tepat di offset →
    lanjut menempel di belakang `.part`; SHA-256 dihitung dari awalan lama
    + chunk baru.
  - Server menjawab `200` (tidak mendukung resume / ETag berubah) →
    `.part` ditimpa dari nol, aman, tidak menempel dobel.
  - Server menjawab `416` → kalau `.part` ternyata sudah utuh dan SHA
    cocok, langsung dipakai; kalau tidak, `.part` dibuang dan unduh ulang.
  - Sidecar `<nama>.apk.part.meta` (URL, SHA yang diharapkan, ETag)
    mencegah resume `.part` basi dari versi lain, karena nama asset sama
    antarversi (`suprlogs-android-universal-release.apk`).
- **Retry**: percobaan awal + 3x retry, backoff 2/5/10 detik, untuk error
  jaringan, timeout, HTTP 429/5xx, dan stream terputus di tengah. Error
  fatal (HTTP 4xx lain, redirect non-HTTPS, SHA tidak cocok, penyimpanan
  penuh) tidak di-retry membabi buta.
- **Pesan error Bahasa Indonesia**: `map_android_download_error` memetakan
  `SocketException`/`connection abort`/`connection reset`/`broken pipe`,
  timeout, DNS (`UnknownHostException`), TLS/SSL, koneksi ditolak, dan
  pesan Mandarin bawaan plugin ke kalimat Indonesia yang menjelaskan
  unduhan akan dilanjutkan, bukan diulang. Error akhir selalu menyertakan
  fallback manual: unduh lewat browser dari halaman Releases atau tautan
  Lynk resmi dari admin.
- **Pemasangan tetap lewat plugin Kotlin**: setelah file utuh dan SHA-256
  terverifikasi, `download_and_install_apk` dipanggil dengan SHA hasil
  unduhan. Plugin punya jalur `canReuse` (file final di
  `cacheDir/updates` dengan SHA sama → lewati unduhan, langsung buka
  pemasang / minta izin install unknown apps). Jadi plugin sekarang
  praktis hanya jadi pembuka pemasang.
- **Desktop tidak berubah**: jalur `download_to_updates_cache` dan
  installer macOS/Windows tidak diubah perilakunya (hanya cfg
  `emit_progress`/`compute_file_sha256_hex` diperlebar ke Android).

### Asumsi yang harus diverifikasi di perangkat

`app_cache_dir()` Tauri di Android diasumsikan sama dengan
`activity.cacheDir` yang dipakai plugin, sehingga file final Rust terlihat
oleh `canReuse` Kotlin. Kalau ternyata beda folder, akibatnya bukan rusak:
plugin mengunduh ulang dengan cara lama (tanpa resume) lalu memasang.
Tetap harus diuji di HP asli: update dari versi lama, putuskan jaringan di
tengah unduhan, ketuk lagi, pastikan persen lanjut dari posisi terakhir
dan pemasang terbuka tanpa unduh ulang penuh.

## Foreground service: tidak bisa dari `updater.rs` saja

Unduhan sekarang berjalan di proses aplikasi (task async Rust). Kalau
pengguna menutup aplikasi / Android membunuh proses di latar, unduhan
berhenti — yang menyelamatkan hanya resume `.part` saat aplikasi dibuka
lagi. Foreground service yang benar (notifikasi progres persisten,
`FOREGROUND_SERVICE` + tipe `dataSync`, `startForeground` sebelum batas
waktu Android 12+) adalah komponen Android native: butuh class `Service`
Kotlin, entri `<service>` + permission di `AndroidManifest.xml` plugin,
dan jembatan invoke baru. Semua itu di luar file yang boleh diubah pada
pekerjaan ini (`updater.rs` saja untuk updater), jadi **tidak** diklaim
sudah ada.

Pekerjaan lanjutan bila diinginkan (di plugin Kotlin):

1. `UpdateDownloadService : Service` dengan notifikasi progres
   (channel khusus, aksi batal), `foregroundServiceType="dataSync"`.
2. Permission `FOREGROUND_SERVICE` dan
   `FOREGROUND_SERVICE_DATA_SYNC` di manifest plugin; perhatikan aturan
   Play/policy untuk tipe dataSync dan batas durasi Android 15.
3. Pindahkan loop unduh Kotlin lama ke service itu, atau buat service
   hanya menjaga proses tetap hidup selama Rust mengunduh (lebih kecil
   perubahan, tapi Rust tetap pemilik `.part`/resume).
4. Fallback yang sudah ada sekarang tetap dipertahankan: pesan error
   Indonesia + unduh manual browser/Lynk.

## Split APK per ABI (`release.yml`)

- Job Android sekarang, khusus varian release: bangun + tandatangani
  universal seperti sebelumnya, lalu bangun lagi
  `tauri android build --apk --target aarch64`, tandatangani sebagai
  `suprlogs-android-arm64-release.apk`, verifikasi tanda tangan keduanya,
  dan unggah sebagai artifact yang sama. Job publish menerbitkan keduanya
  sebagai asset Release.
- **`latest.json` sengaja tetap menunjuk universal**, bukan arm64:
  updater versi lama tidak tahu ABI perangkat, dan perangkat 32-bit
  (armv7/x86) akan gagal memasang APK arm64. Arm64 murni untuk unduhan
  manual pengguna HP modern yang mau file lebih kecil. Konsekuensi yang
  diterima: update in-app tetap sebesar universal.
- `select_github_asset` di `updater.rs` ikut diperbaiki: jalur fallback
  GitHub API sekarang memilih `universal-release.apk` secara eksplisit dan
  tidak pernah jatuh ke asset arm64 saja (sebelumnya pola `-release.apk`
  bisa mengambil arm64 tergantung urutan asset dari API). Job publish
  juga memilih universal secara eksplisit dengan alasan yang sama.
- Risiko yang belum terverifikasi tanpa menjalankan CI: nama folder
  flavor hasil `--target aarch64` diasumsikan mengandung `arm64`
  (`outputs/apk/arm64/release/...`); workflow mencari dengan `find`
  longgar dan gagal keras sambil mencetak daftar APK bila tidak ketemu,
  jadi kegagalannya terlihat, bukan diam-diam menerbitkan file salah.
  Build kedua juga menambah waktu job Android.

## Verifikasi yang dilakukan / tidak dilakukan

- YAML `release.yml` di-parse dengan Python `yaml.safe_load`.
- Grep untuk memastikan tidak ada daftar provider lain yang di-hardcode di
  Rust selain `providers.rs`.
- Test unit ditambah (provider Facebook, pemilihan asset Android, pemetaan
  error, parse Content-Range) mengikuti pola `#[cfg(test)]` yang sudah ada.
- **Tidak ada cargo di VM ini, jadi tidak ada klaim compile/test lulus.**
  Kompilasi Android + uji perangkat asli tetap wajib sebelum rilis.
