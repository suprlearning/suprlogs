# Profil Tim AI (export / import)

Fitur ini terinspirasi konsep profil karyawan portabel dari
[Muse4AI](https://github.com/andrew-babo/muse4ai) (MIT, © 2026 Andrew Babo):
identitas kerja tim tidak hilang hanya karena akun atau perangkat berganti.
Implementasinya ditulis sendiri untuk Suprlogs; tidak ada kode Muse4AI yang
disalin.

## Cara pakai

1. Buka grup chat → **Basis pengetahuan** (konteks & skill bersama).
2. **Export profil tim JSON** mengunduh berkas
   `suprlogs-team-<nama-grup>.json` berisi:
   - konteks bersama grup,
   - skill bersama (nama, deskripsi, isi, aktif/tidak),
   - peran anggota, dicocokkan berdasarkan **nama tampilan + layanan**.
3. Di grup tujuan (akun/perangkat lain), klik **Import profil tim** dan pilih
   berkasnya. Isi profil dimuat ke **draft** modal: peran yang namanya cocok
   dengan anggota grup tujuan terpasang otomatis, yang tidak cocok dilaporkan
   jumlahnya dan dilewati.
4. Periksa draft, lalu klik **Simpan konfigurasi**. Sebelum disimpan, tidak
   ada perubahan yang berlaku.

## Keamanan

Berkas profil **tidak** berisi Cookie, token, kata sandi, UUID akun, URL
sesi/thread, proxy, atau riwayat chat. Isinya hanya teks konteks, skill, dan
peran yang memang ditulis pengguna — tetap perlakukan seperti dokumen kerja
biasa dan jangan bagikan bila isinya sensitif.

Batas impor mengikuti batas UI: konteks maks 8.000 karakter, maks 30 skill
(nama 48, deskripsi 120, isi 2.000 karakter), maks 30 peran (120 karakter).
