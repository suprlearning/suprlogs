# Panel Koneksi Muse (Muse Connections)

Muse Connections adalah fitur resmi Muse untuk menghubungkan Muse kamu
dengan Muse orang lain, supaya bisa saling bekerja sama dan berbagi:
<https://muse.ai/connections>

Di Suprlogs, panel **Koneksi Muse** menampilkan semua akun Muse kamu
beserta status loginnya. Klik **Buka Connections** pada akun yang dipilih,
halaman resmi muse.ai/connections akan terbuka di dalam webview akun itu
sendiri, memakai sesi login akun tersebut. Setelah terbuka, ikuti petunjuk
di halaman itu untuk mengundang atau menerima koneksi.

Catatan:

- Suprlogs hanya membuka halaman resmi Muse di akun yang dipilih. Tidak ada
  API Connections yang dikarang, tidak ada data koneksi yang disimpan, dan
  tidak ada undangan atau pesan yang dikirim otomatis.
- Akun yang sedang memakai mode ringan akan dialihkan kembali ke mode web
  saat Connections dibuka, karena mode ringan tidak punya webview.
- Bila akun belum login, halaman akan meminta login dulu di sesi akun itu.
- Menghubungkan WhatsApp bisa berhenti di halaman WhatsApp sendiri
  ("Terhubung dengan agen Anda") dengan tombol **Buka aplikasi**. Halaman
  itu milik WhatsApp, bukan Suprlogs, dan koneksinya biasanya sudah
  terbentuk saat halaman itu muncul. Tombolnya menavigasi ke deep link
  `whatsapp://` yang tidak bisa dibuka webview; Suprlogs meneruskan deep
  link WhatsApp itu ke aplikasi WhatsApp di perangkat (Android dan
  desktop). Kalau aplikasi WhatsApp tidak terpasang atau tombol tetap
  tidak bereaksi, jangan mengulang proses koneksinya: kembali ke panel
  Koneksi Muse dan buka lagi Connections untuk memastikan statusnya.
