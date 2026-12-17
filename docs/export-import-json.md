# Export / Import Akun & Pengaturan (JSON)

Sejak 0.8.3, di modal **Sinkronisasi → tab File** ada bagian
**Export / import akun & pengaturan (JSON, tanpa Cookie)**.

## Export

Mengunduh `suprlogs-accounts-settings.json` (JSON biasa, bukan terenkripsi):

```json
{
  "app": "suprlogs",
  "kind": "suprlogs-accounts-settings",
  "version": 1,
  "exportedAt": "2026-12-17T00:00:00.000Z",
  "accounts": [
    {
      "providerId": "muse",
      "uuid": "…",
      "alias": "Akun utama",
      "tags": ["Klien A", "Indonesia"],
      "timezone": "Asia/Jakarta",
      "createdAtMs": 1700000000000
    }
  ],
  "settings": { "uiZoomPercent": 100, "providerOrder": ["muse"] },
  "promptTemplates": [],
  "customProviders": []
}
```

Yang **tidak** diexport: Cookie, token, kata sandi, URL proxy (bisa berisi
kredensial), kredensial sinkronisasi, dan API key. Akun hasil import harus
login lagi. Untuk memindahkan status login, pakai backup terenkripsi `.maam`
di tab yang sama.

`settings` hanya berisi pengaturan aman (tray, shortcut, zoom, notifikasi,
urutan layanan, dsb.). `promptTemplates` dan `customProviders` ikut diexport
sebagai referensi; import saat ini menerapkan akun + `settings`.

## Import

Tempel JSON atau pilih berkas, lalu **Import akun & pengaturan**.

- Akun yang UUID-nya sama, atau layanan + nama yang sama, digabung
  (tag digabung, zona waktu diperbarui) — tidak diduplikat.
- Akun baru dibuat sebagai akun menunggu login.
- Maksimal 500 akun per import.
- Selain format Suprlogs di atas, diterima juga JSON generik:
  array akun langsung, atau `{ "accounts": [...] }` / `{ "items": [...] }` /
  `{ "data": { "accounts": [...] } }`, dengan nama field alternatif:
  `provider`/`service`/`platform`/`site`, `name`/`label`/`title`/`email`/
  `username`, `tag`/`category`/`categories`/`group`, `tz`, `proxy`.
  Ini untuk daftar akun dari aplikasi lama; bila format aplikasi lama
  ternyata berbeda, kirim contoh berkasnya agar pemetaannya ditambah.
