# Updater Android 0.8.9 — APK arm64 otomatis + unduhan tahan pindah aplikasi

Dua keluhan yang ditutup rilis ini (2 Jan 2027):

1. Update dari dalam aplikasi selalu mengunduh APK universal ~278 MB,
   padahal HP 64-bit cukup APK split arm64 ~72 MB.
2. Unduhan update error saat pengguna pindah tab/aplikasi
   ("error sending request for url ...universal-release.apk").

## Pemilihan APK per arsitektur

Jalur update yang benar-benar dipakai build rilis adalah GitHub API
(`LATEST_MANIFEST_URL` kosong, tidak ada env override di workflow),
jadi pemilihan asset terjadi di `select_android_asset`
(`src-tauri/src/updater.rs`) dari daftar asset release.

Kuncinya `std::env::consts::ARCH`: arsitektur biner native yang dimuat
Android untuk proses ini. APK universal memuat library arm64-v8a,
sehingga di HP 64-bit proses berjalan sebagai `aarch64` dan aman
menerima split arm64. Di HP 32-bit proses berjalan sebagai `arm`, di
emulator/Chromebook `x86`/`x86_64` — semuanya tetap universal.
Arsitektur tak dikenal dan release lama tanpa split arm64 juga jatuh
ke universal. SHA-256 dan ukuran diambil dari asset terpilih, jadi
verifikasi dan tampilan ukuran otomatis benar. `latest.json` tidak
berubah (tetap menunjuk universal) dan workflow tidak diubah.

Batas bootstrap yang jujur: aplikasi yang sudah terpasang versi
0.8.8 ke bawah belum punya logika ini, jadi update KE 0.8.9 masih
mengunduh universal ~278 MB. Unduhan kecil ~72 MB berlaku mulai
update SESUDAH 0.8.9 (0.8.9 -> versi berikutnya) di HP 64-bit.
Jalan pintas manual tetap ada: unduh APK arm64 dari halaman release
dan pasang menimpa, data akun tetap.

## Unduhan tahan pindah aplikasi

Akar masalahnya: unduhan berjalan di proses aplikasi tanpa foreground
service, jadi Android boleh membekukan/membunuh proses saat aplikasi
ke latar atau layar mati; retry lama (4x, backoff 2/5/10 detik) habis
selagi di latar lalu error tampil ke pengguna.

Perbaikan 0.8.9, tiga lapis:

- **Foreground service** `UpdateDownloadService` (plugin
  account-session): tipe `dataSync`, izin `FOREGROUND_SERVICE`,
  `FOREGROUND_SERVICE_DATA_SYNC`, `POST_NOTIFICATIONS`, `WAKE_LOCK`.
  Dimulai Rust sebelum unduhan (saat aplikasi masih di depan, sesuai
  batas Android 12+), notifikasi Bahasa Indonesia dengan persen
  progres, WakeLock parsial maks 30 menit, dihentikan sesudah unduhan
  selesai/gagal. Best effort: gagal naik foreground tidak
  menggagalkan unduhan.
- **Jendela retry panjang**: 10 percobaan, backoff 2/5/10/20/30 detik
  (~3 menit), resume HTTP Range dari posisi terakhir di setiap
  percobaan. Gangguan sesaat tidak lagi langsung jadi error.
- **Tanpa timeout total**: klien unduhan memakai `read_timeout`
  60 detik antar-chunk, bukan timeout total 600 detik yang bisa
  membunuh unduhan besar di jaringan lambat. Pesan
  "error sending request" kini dipetakan ke Bahasa Indonesia.

Yang hanya bisa dibuktikan di perangkat nyata: notifikasi muncul,
unduhan lanjut saat pindah aplikasi dan layar mati, dan pemasang
terbuka sesudahnya. OEM dengan pembunuh latar agresif masih bisa
mengganggu; resume Range membuat ketukan berikutnya melanjutkan,
bukan mengulang dari awal.
