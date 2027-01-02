# KUNANG.md: Konteks pergantian identitas Madify ke Kunang

Serah terima untuk melanjutkan di CLI. Aturan yang mengikat tetap `AGENTS.md`; spesifikasi desain di `Design.md`
(bagian 2 warna, 6.10 memori, 6.11 pengaturan, 12 identitas).

## 1. Status

| Hal | Status |
| --- | --- |
| Arah desain: Kunang (dipilih dari Layang, Kunang, Lontar) | Selesai |
| `Design.md` diperbarui | Selesai |
| Paket logo `assets/kunang/` | Selesai |
| Gambar acuan `screenshot/kunang/` | Selesai |
| Kode (warna, logo, tema, wallpaper, istilah) | **Belum disentuh** |
| Ganti nama Madify menjadi Kunang | **Belum**, menunggu keputusan di bagian 4 |

Kanvas desain (privat milik pengguna): https://claude.ai/artifact/UdsgGKKV2VWKVq48JixEH5#page-kunang

## 2. Yang harus diketahui sebelum mengubah kode

1. **Logo aplikasi bukan PNG.** `Canvas::logo` menggambar kurva Bezier di dua backend: `src/gfx/win32_paint.rs` dan
   `src/gfx/soft/mod.rs`. Keduanya harus diganti bersama. Larik siap pakai ada di `Design.md` 12.3.
   Tanda tangan sekarang `logo(x, y, size)` tanpa warna; logo baru butuh tahu mode gelap/terang, privat, dan warna pendar.
2. **Tombol utama berubah dari teks putih ke teks gelap** di mode gelap. `on_accent` juga dipakai di tempat yang latarnya
   bukan `accent_button`, jadi periksa satu per satu:
   - `src/ui/chrome.rs`: hover tombol tutup jendela harus tetap putih (di atas `#C42B1C`).
   - `src/ui/chrome.rs` dan `src/ui/list.rs`: ikon tutup tab dan hapus saat disorot.
   - `src/ui/widgets.rs`: inisial favicon, `hero`, `accent_row`.
   - `src/ui/menu_paint.rs`: pita judul menu dan dialog.
3. **Pilihan tema tersimpan sebagai angka** (`Settings::accent`, 0 sampai 11) dan format penyimpanan tidak boleh berubah.
   Kalau `THEMES` langsung dipotong menjadi 6, angka lama berubah arti (1 dulu Ungu, nanti Madu).
   Usulan: simpan pilihan baru sebagai 12 sampai 17, dan petakan 0 sampai 11 saat dibaca:

   | Lama | Baru |
   | --- | --- |
   | Api, Hutan, Matcha | Pendar (12) |
   | Emas, Kopi | Madu (13) |
   | Mawar, Senja | Senja (14) |
   | Ungu, Neon | Anggrek (15) |
   | Laut, Es | Telaga (16) |
   | Grafit | Bulan (17) |

   `THEMES` juga dipakai untuk warna favicon acak (`widgets.rs`) dan ubin menu (`menu_paint.rs`).
4. **Wallpaper juga tersimpan sebagai angka** (`"tema:N"`, 6 pemandangan di `src/services/scene.rs`). Indeks lama harus tetap
   sah. `tema:0` (Kawah) adalah bawaan dan ikut memori; ganti isinya menjadi Sawah malam. Sisanya belum diputuskan.
5. **Warna yang tertanam di luar token**, mudah terlewat: cahaya ungu di `src/ui/home.rs`, layar sambutan
   `src/services/intro.rs`, installer `setup/src/main.rs` (gunung dan lava), merah unduhan di `src/services/dl.rs`.
6. **Ikon**: `build.rs` dan `setup/build.rs` membaca `assets/madify.ico`; `build-msix.ps1` membaca `assets/icon.png`;
   test di `src/app/tests.rs` dan `src/gfx/soft_png.rs` membaca `logo.png` dan `icon.png`.
   `assets/make-icon.ps1` akan menimpa ikon dengan logo api bila dijalankan lagi.
7. **Teks UI** berubah lewat kunci bahasa Indonesia di `assets/lang.txt` beserta pemanggil `tr()`; keempat bahasa harus ikut.

## 3. Urutan kerja

Satu langkah = satu commit. Setelah tiap langkah jalankan verifikasi `AGENTS.md` bagian 7.

- [ ] **A. Token.** Isi `DARK` dan `LIGHT` di `src/ui/tokens.rs` dari `Design.md` 2.1 sampai 2.6. Bereskan pemakaian `on_accent` (butir 2).
- [ ] **B. Logo.** `Canvas::logo` di kedua backend, glif di bawah 32 px, lalu ikon `.ico` dan `.png`.
- [ ] **C. Warna pendar.** Enam warna, pemetaan tema lama beserta test, kartu pilihan di Pengaturan, hapus gradasi dan pita judul.
- [ ] **D. Lampu status.** Nyala, Redup, Tidur di tab dan halaman memori.
- [ ] **E. Beranda dan wallpaper.** Hapus cahaya ungu, buat Sawah malam, lalu wallpaper lain.
- [ ] **F. Tab Redup dan istilah.** Warna privat, teks, terjemahan.
- [ ] **G. Layar sambutan dan installer.**
- [ ] **H. Ganti nama.** Hanya setelah bagian 4 diputuskan.

Selesai bila tampilan cocok dengan `screenshot/kunang/`, mode gelap dan terang sama-sama rapi, dan semua test lulus.
Angka memori, nama tab, dan situs pada gambar hanyalah contoh. Mockup memakai ukuran lebih besar dari aplikasi;
untuk ukuran komponen, ikuti `Design.md`.

## 4. Keputusan pengguna yang masih terbuka

1. Nama "Kunang" final atau tidak. Merek dagang (DJKI), domain, dan GitHub belum dicek; baru ada pencarian web singkat.
2. Repo rilis untuk pembaruan otomatis. `Cargo.toml` masih menunjuk `madriztra/Madify`, dan `src/services/update.rs`
   mencari `Madify-Setup.exe` di sana. Kalau nama diganti tanpa mengubah ini, pengguna Kunang bisa ditawari installer Madify.
3. Cara memindahkan data dari folder `%LOCALAPPDATA%\Madify` (Linux: `~/.local/share/madify`).
4. Alamat `madify://` tersimpan di sesi lama. Usulan: terima `madify://` selamanya dan tampilkan `kunang://`.
5. Nasib lima wallpaper lama selain Kawah.

Hak cipta `madriztra` di `LICENSE` wajib tetap ada apa pun namanya.

## 5. Perintah pembuka untuk CLI

```text
Baca AGENTS.md, KUNANG.md, dan Design.md (bagian 2, 6, 12), lalu lihat screenshot/kunang/.
Kerjakan langkah A di KUNANG.md saja: token warna Kunang dan pemakaian on_accent.
Jalankan verifikasi AGENTS.md, centang langkahnya di KUNANG.md, commit lokal, lalu laporkan. Jangan push.
```
