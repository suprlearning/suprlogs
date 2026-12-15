# Suprlogs

> **Creator asli:** [ldjx7](https://github.com/ldjx7) — Suprlogs adalah fork dan lokalisasi Bahasa Indonesia dari [Multi-Agent Account Manager (叠号)](https://github.com/ldjx7/multi-agent-account-manager). Terima kasih kepada ldjx7 dan para kontributor proyek asal.
>
> Suprlogs adalah fork independen dan tidak berafiliasi dengan, disponsori oleh, atau didukung oleh ldjx7 maupun platform AI mana pun yang didukung aplikasi ini.

**Bahasa Indonesia** | [English](README.en.md) | [简体中文](README.zh-CN.md)

Suprlogs adalah aplikasi berbasis Tauri 2 untuk mengelola beberapa akun asisten AI dengan sesi terpisah, grup chat multi-agen, pemantauan kuota, sinkronisasi terenkripsi, dan alat bantu desktop/browser. Antarmuka Bahasa Indonesia menjadi pilihan bawaan untuk pengguna baru dan pengguna berbahasa Indonesia; Bahasa Inggris dan Mandarin Sederhana tetap tersedia.

Fork ini dimulai dari commit upstream `86049d670bdad731fc23c75c91815340e1fcc2c0`.

## Perubahan pada fork Suprlogs

- Lokalisasi lengkap antarmuka aplikasi utama ke Bahasa Indonesia, termasuk pesan status dan error backend yang dipetakan aplikasi.
- Nama produk, judul aplikasi, artefak release, dan ekstensi browser diganti menjadi **Suprlogs**.
- Locale Bahasa Indonesia untuk ekstensi browser.
- Komunitas, QR sponsor, situs pemasaran, server relay bawaan, dan auto-update upstream dinonaktifkan atau dihapus agar Suprlogs tidak diam-diam mengarah ke layanan creator asli.
- Tautan repo asal dipertahankan khusus untuk atribusi.
- Identifier aplikasi diubah menjadi `id.supr.suprlogs`, sehingga Suprlogs terpasang sebagai aplikasi terpisah dan data aplikasi upstream tidak otomatis berpindah.

Identifier internal, kunci penyimpanan, nama protokol, dan beberapa nama modul lama sengaja dipertahankan bila mengubahnya berisiko memutus kompatibilitas data atau komunikasi antar-komponen. Rinciannya dicatat di [docs/suprlogs-fork.md](docs/suprlogs-fork.md).

## Fitur warisan upstream

Fitur berikut berasal dari proyek asal dan ketersediaannya dapat berbeda menurut platform serta perubahan layanan pihak ketiga:

- Sesi akun terpisah untuk layanan AI yang didukung.
- Grup chat multi-agen dengan beberapa mode kolaborasi.
- Informasi kuota dan status sesi.
- Sinkronisasi terenkripsi antarperangkat melalui metode yang dikonfigurasi pengguna.
- Proxy per akun dan pool proxy.
- Browser companion untuk Chrome/Edge.
- Integrasi API/CLI, MCP, notebook global, dan computer use desktop.

Gunakan aplikasi hanya untuk akun dan layanan yang memang berhak Anda akses, serta patuhi ketentuan masing-masing platform. Jangan membagikan cookie, token, kata sandi, atau file sinkronisasi kepada pihak yang tidak dipercaya.

## Pengembangan lokal

Prasyarat frontend:

- Node.js dan npm
- Toolchain Tauri 2 untuk build aplikasi native platform tujuan

Instal dependensi dan build frontend:

```bash
npm ci
npm run build
```

Jalankan frontend untuk pengembangan:

```bash
npm run dev
```

Jalankan aplikasi Tauri pada platform yang didukung:

```bash
npm run tauri dev
```

Build aplikasi native:

```bash
npm run tauri build
```

Build Android/iOS memerlukan SDK, NDK/Xcode, dan konfigurasi signing masing-masing. Jangan memakai keystore, sertifikat, token, atau kredensial produksi untuk pengujian.

## Konfigurasi layanan fork

Suprlogs tidak memakai server relay, komunitas, sponsor, atau release upstream sebagai layanan bawaan.

- Relay sinkronisasi hanya aktif bila pengguna mengisi alamat Worker/relay miliknya sendiri, atau build dikonfigurasi dengan `SUPRLOGS_RELAY_URL`.
- Pemeriksaan pembaruan hanya aktif bila build dikonfigurasi dengan `SUPRLOGS_UPDATE_MANIFEST_URL`, `SUPRLOGS_UPDATE_API_URL`, dan `SUPRLOGS_RELEASES_PAGE_URL` milik repo Suprlogs.
- Image Docker sync-server diterbitkan ke namespace GitHub Container Registry milik repo fork melalui workflow yang disertakan.

## Atribusi dan lisensi

- Creator asli: **ldjx7**
- Proyek asal: [ldjx7/multi-agent-account-manager](https://github.com/ldjx7/multi-agent-account-manager)
- Lisensi: [Apache License 2.0](LICENSE)
- Pemberitahuan atribusi: [NOTICE](NOTICE)

README upstream dipertahankan sebagai [README.en.md](README.en.md) dan [README.zh-CN.md](README.zh-CN.md) untuk referensi historis. Sebagian tautan, komunitas, sponsor, dan layanan di README lama adalah milik proyek asal, bukan Suprlogs.
