# Catatan fork Suprlogs

Dokumen ini mencatat asal-usul, perubahan, dan batasan fork Suprlogs agar
atribusi dan keputusan kompatibilitasnya jelas sebelum repo diunggah.

## Asal-usul dan atribusi

- Creator asli: **ldjx7**
- Proyek asal: <https://github.com/ldjx7/multi-agent-account-manager>
- Commit dasar fork: `86049d670bdad731fc23c75c91815340e1fcc2c0`
- Lisensi: Apache License 2.0, lihat `LICENSE`
- Pemberitahuan atribusi: lihat `NOTICE`

Suprlogs adalah fork independen dan lokalisasi Bahasa Indonesia. Suprlogs
tidak berafiliasi dengan, disponsori oleh, atau didukung oleh ldjx7 maupun
platform AI mana pun yang didukung aplikasi ini.

README upstream dipertahankan sebagai `README.en.md` dan `README.zh-CN.md`
untuk referensi historis. Komunitas, sponsor, situs, unduhan, dan relay yang
disebut di README lama adalah milik proyek asal, bukan Suprlogs.

## Lokalisasi Bahasa Indonesia

- Locale utama: `src/locales/id.ts`
- Integrasi bahasa: `src/i18n.ts` dengan kode bahasa `id`
- Pilihan UI: **Bahasa Indonesia**, English, dan Mandarin Sederhana
- Pengguna baru: Bahasa Indonesia menjadi bawaan, kecuali browser jelas
  berbahasa Inggris (`en`) atau Mandarin (`zh`)
- Pesan backend/status/error yang dipetakan di `src/i18n.ts` memiliki padanan
  Bahasa Indonesia, termasuk aturan pola dinamis
- Ekstensi browser memiliki locale `browser-extension/_locales/id/` dan
  antarmuka Bahasa Indonesia sebagai bawaan untuk pengguna baru/non-`en`/`zh`

Nama produk/platform, placeholder seperti `{0}`, URL, kode, dan istilah
teknis yang lazim dipertahankan.

Batasan yang diketahui: sebagian string native Android/iOS/Rust dari upstream
hanya memiliki varian Mandarin/Inggris. Untuk bahasa `id`, jalur native
tersebut memakai fallback Inggris agar tidak menampilkan Mandarin, sedangkan
antarmuka utama, tray desktop, dan pesan backend yang dipetakan tampil dalam
Bahasa Indonesia. Refactor enum bahasa native penuh adalah pekerjaan lanjutan
tersendiri.

## Rebrand dan identifier

Yang diganti menjadi Suprlogs:

- Judul aplikasi dan dokumen
- `package.json`, konfigurasi Tauri, deskripsi aplikasi
- Identifier aplikasi: `id.supr.suprlogs`
- Nama paket/lib Rust: `suprlogs` / `suprlogs_lib`
- Artefak workflow release dan judul release
- Nama/deskripsi ekstensi browser
- Direktori instalasi NSIS
- Nama layanan MCP yang terlihat klien

Konsekuensi identifier baru: Suprlogs terpasang sebagai aplikasi terpisah.
Data, sesi, dan pengaturan aplikasi upstream tidak otomatis berpindah.
Migrasi data, bila diinginkan, harus dirancang dan diuji terpisah; jangan
menyalin cookie/token secara manual ke pihak atau lokasi yang tidak dipercaya.

## Layanan upstream yang dinonaktifkan

Agar Suprlogs tidak diam-diam mengarah ke layanan creator asli:

- Situs pemasaran `website/` upstream dihapus
- QR komunitas dan QR sponsor upstream dihapus
- UI sponsor dan komunitas upstream dihapus/diganti halaman Tentang Suprlogs
- `community.json` hanya berisi atribusi dan tautan repo asal
- Relay sinkronisasi bawaan upstream dikosongkan
- Auto-update ke release upstream dinonaktifkan
- Konfigurasi komunitas jarak jauh bawaan dikosongkan
- Route custom domain relay upstream dihapus dari `relay-worker/wrangler.toml`
- Image Docker sync-server diarahkan ke namespace repo fork yang menjalankan
  workflow

Konfigurasi opsional milik Suprlogs/pengguna:

- `SUPRLOGS_RELAY_URL` — relay HTTPS milik sendiri saat build
  (`MAAM_RELAY_URL` masih diterima sebagai fallback kompatibilitas)
- `SUPRLOGS_UPDATE_MANIFEST_URL` — manifest update milik Suprlogs
- `SUPRLOGS_UPDATE_API_URL` — API release milik Suprlogs
- `SUPRLOGS_RELEASES_PAGE_URL` — halaman release milik Suprlogs
- `SUPRLOGS_COMMUNITY_CONFIG_URL` — konfigurasi Tentang/komunitas milik
  Suprlogs, bila nanti memang dibuat

Tanpa konfigurasi tersebut, pemeriksaan update melaporkan sumber update
belum dikonfigurasi dan tidak mengambil release upstream.

## Identifier internal yang sengaja dipertahankan

Beberapa nama lama dipertahankan demi kompatibilitas data/protokol dan tidak
dimaksudkan sebagai branding publik, antara lain:

- Kunci penyimpanan bahasa `maam_language`
- Kunci storage ekstensi seperti `diehao_bridge_config` dan
  `diehao_panel_lang`
- Global bridge ekstensi `__diehaoBridge`, `__diehaoOverlay`, dan
  `DiehaoCdpEngine`
- Protokol blok desktop `diehao-desktop` / `diehao_desktop`
- Nama handler native `diehaoDesktop` dan `__diehaoDesktop`
- Nama library/simbol sing-box `libdiehao_sing_box` dan
  `DiehaoSingBoxStart` / `DiehaoSingBoxStop`
- Scope event sinkronisasi lama `diehao-self-hosted-v1`
- Nama perintah/izin Tauri lama seperti `get_community_qr`
- Pembersihan aplikasi relay lama `DiehaoRelay.app`
- Paket/plugin native upstream, misalnya `com.ldjx.accountmanager`

Mengubah nama-nama ini memerlukan migrasi terkoordinasi di frontend, Rust,
Android, iOS, ekstensi, dan data tersimpan. Jangan mengubahnya hanya untuk
rebrand kosmetik.

## Keamanan dan pengujian

- Jangan commit cookie, token, kata sandi, keystore, sertifikat, file `.env`,
  data sinkronisasi, atau backup `.maam`
- `.gitignore` mencakup artefak build umum, keystore, `.env`, data
  sync-server, dan backup `.maam`
- Pengujian fork ini tidak memakai akun/cookie pengguna dan tidak login ke
  layanan apa pun
- Fitur proxy, impor cookie, dan auto-approve tidak diuji dengan akun nyata

## Langkah upload setelah GitHub terhubung

Repo lokal disiapkan pada branch `suprlogs-id`. Setelah konektor GitHub
terhubung dan repo tujuan dibuat/disetujui pemilik:

1. Periksa ulang `git status` dan diff final.
2. Tambahkan remote repo Suprlogs milik pemilik.
3. Push branch `suprlogs-id`.
4. Buat pull request atau jadikan branch tersebut branch utama sesuai
   keputusan pemilik.
5. Atur deskripsi repo agar menyebut fork/lokalisasi dari proyek ldjx7 dan
   tautan repo asal.
6. Konfigurasikan variabel update/relay hanya bila layanan Suprlogs sendiri
   sudah tersedia.
