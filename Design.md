# Design.md: Antarmuka Browser Madify (identitas baru: Kunang)

Acuan desain untuk **UI browser saja**. Isi halaman web dirender WebView2 dan tidak diatur di sini. Fitur agent pada screenshot referensi (chat, task, git, pemilih model) tidak dipakai; yang diambil hanya gaya visualnya.

- Ukuran ditulis dalam px pada DPI 100%. Di kode, semua ukuran lewat `s()`.
- Tata letak berasal dari screenshot referensi lama; **warna, logo, dan istilah sekarang mengikuti identitas Kunang** (bagian 2 dan 12).
- **Status: dokumen ini adalah target.** Kode masih memakai palet biru dan logo api. Langkah penerapannya ada di `KUNANG.md`.
- Gambar acuan: `screenshot/kunang/*.png`. Berkas logo: `assets/kunang/`.
- Ukuran adalah perkiraan dari screenshot, bukan spesifikasi asli software tersebut.
- Kolom "Kode" di bagian 2 adalah nama field `Palette` di `src/ui/tokens.rs`.

---

## 1. Prinsip

1. **Konten nomor satu.** Chrome browser tenang, netral, hampir tanpa warna.
2. **Lapisan lewat terang-gelap**, bukan bayangan tebal. Makin dekat ke pengguna, makin terang.
3. **Panel di dalam bingkai.** Sidebar menyatu dengan latar jendela; area halaman adalah panel membulat di atasnya.
4. **Warna punya arti.** Pendar (kuning-hijau) = aksi/aktif, hijau = aman/selesai, jingga = peringatan, merah = bahaya, ungu = Tab Redup.
5. **Garis tipis, sudut lembut, ruang lega.**
6. **Kontrol sekunder muncul saat dibutuhkan** (hover atau fokus).
7. **Cahaya = memori.** Yang aktif menyala, yang dimuat redup, yang tidur padam. Jangan memakai pendar sebagai hiasan tanpa arti.

---

## 2. Warna

### 2.1 Permukaan

| Token | Kode | Gelap | Terang | Pemakaian |
|---|---|---|---|---|
| `bg.window` | `frame` | `#0F1A15` | `#E3ECDF` | Latar jendela, sidebar, strip tab |
| `bg.panel` | `content`, `page` | `#16231D` | `#FBFDF8` | Panel utama, toolbar, latar halaman |
| `bg.raised` | `raised` | `#1E2F27` | `#F2F7EF` | Kartu, popup, menu, kotak cari tab baru |
| `bg.control` | `field` | `#23352C` | `#EAF1E6` | Pill, kotak alamat |
| `bg.hover` | `hover` | `#1D2D25` | `#D8E4D4` | Hover di atas `bg.window` / `bg.panel` |
| `bg.hover.raised` | `hover_raised` | `#294036` | `#E2EBDD` | Hover di atas `bg.raised` / `bg.control` |
| `bg.selected` | `selected` | `#294036` | `#FFFFFF` | Tab aktif, item navigasi aktif |
| `bg.pressed` | `press` | `#31493D` | `#C6D6C1` | Saat diklik |

### 2.2 Garis

| Token | Kode | Gelap | Terang | Pemakaian |
|---|---|---|---|---|
| `line.subtle` | `line`, `border` | `#2C4237` | `#D3DFCF` | Tepi panel, pemisah toolbar |
| `line.strong` | `line_strong` | `#3C5749` | `#B9CAB5` | Tepi kartu, popup, input, divider dalam kartu |

### 2.3 Teks dan ikon

| Token | Kode | Gelap | Terang | Pemakaian |
|---|---|---|---|---|
| `text.primary` | `text` | `#EAF2EC` | `#14201A` | Judul, URL, item menu |
| `text.secondary` | `dim` | `#A9BBB0` | `#43564B` | Ikon toolbar, keterangan |
| `text.tertiary` | `tertiary` | `#8FA398` | `#56695D` | Label grup, waktu, shortcut, placeholder |
| `text.disabled` | `faint` | `#5C7166` | `#96A69B` | Hanya untuk kontrol nonaktif |

### 2.4 Status dan aksen

| Token | Kode | Gelap | Terang | Pemakaian |
|---|---|---|---|---|
| `accent` | `accent` | `#E6F272` | `#2A6B4A` | Ikon aktif, ring fokus, progres |
| `accent.button` | `accent_button` | `#E6F272` | `#24523B` | Tombol utama, toggle aktif |
| `on.accent` | `on_accent` | `#14201A` | `#FFFFFF` | Teks dan ikon di atas `accent.button` |
| `success` | `success` | `#5AD598` | `#0D7040` | Unduhan selesai |
| `warning` | `warning` | `#FFB84D` | `#8A5600` | Situs tidak aman, izin |
| `danger` | `danger` | `#FF7A70` | `#BC2F2A` | Unduhan gagal, situs berbahaya, hapus |

- **Teks tombol utama mode gelap sekarang gelap, bukan putih.** Putih di atas pendar tidak terbaca.
- Hover tombol tutup jendela tetap merah `#C42B1C` dengan ikon **putih tetap**, bukan `on.accent` (di mode gelap hanya 3:1).
- Mode terang memakai hijau tua untuk aksen karena pendar terlalu pucat di atas putih.

### 2.5 Lampu status (token baru)

Titik 10 px di tab dan daftar memori. Bentuknya berbeda, jadi tidak bergantung pada warna saja.

| Status | Arti | Bentuk | Gelap | Terang |
|---|---|---|---|---|
| Nyala | tab aktif | penuh, lingkar cahaya 4 px (alfa 20%) | `#E6F272` | `#748200` |
| Redup | dimuat, tidak dibuka | penuh, tanpa lingkar cahaya | `#98A24F` | `#748200` |
| Tidur | tidak memakai memori | cincin 2 px, kosong | `#8FA398` | `#56695D` |

### 2.6 Tab Redup (mode privat)

`private` = `#211C36` gelap / `#E9E3F8` terang; `private_accent` = `#C3ADFF` gelap / `#6440C4` terang. Selalu sertakan judul "Tab Redup"; jangan hanya mengandalkan warna.

Palet lengkap pada mockup gelap: bingkai `#171327`, panel `#211C36`, kartu `#2A2447`, kontrol `#2F2950`, garis `#3A3260` / `#51478A`, teks `#F0ECFB` / `#BBB1DA` / `#9F95C4`, tombol `#C3ADFF` dengan teks `#1B1530`.

---

## 3. Tipografi

Font: **Segoe UI Variable Text**, cadangan **Segoe UI**. Tidak perlu membawa font tambahan. Ikuti fallback sistem untuk aksara Mandarin.

| Gaya | Ukuran / tinggi baris | Bobot | Pemakaian |
|---|---|---|---|
| `title.page` | 24 / 32 | 600 | Sapaan halaman tab baru |
| `title` | 14 / 20 | 600 | Judul popup dan kartu |
| `body` | 14 / 20 | 400 | Tab, menu, URL |
| `label` | 13 / 18 | 400 | Label grup, tombol kecil |
| `caption` | 12 / 16 | 400 | Waktu, ukuran file, tooltip |
| `mono` | Cascadia Mono 12 | 400 | Detail teknis saja |

Tulisan "Kunang" pada logo memakai Figtree Bold (lisensi SIL OFL) yang sudah diubah menjadi garis di berkas SVG. Aplikasi **tidak** membawa font Figtree.

Teks terlalu panjang dipotong dengan elipsis di ujung. URL: domain `text.primary`, sisanya `text.tertiary`; domain tidak boleh terpotong dari kiri sehingga menyesatkan.

---

## 4. Ukuran, jarak, sudut

**Grid jarak:** 4, 8, 12, 16, 24, 32.

| Token sudut | Nilai | Pemakaian |
|---|---|---|
| `r.sm` | 6 | Badge, tombol tutup tab |
| `r.md` | 8 | Tombol ikon, item menu |
| `r.lg` | 10 | Baris tab, pill, kotak alamat |
| `r.xl` | 12 | Panel utama, popup, kartu |
| `r.2xl` | 16 | Kotak cari tab baru |

**Bayangan:** hanya popup dan menu (offset 0/8, blur 24, hitam 35% gelap, 14% terang). GDI+ tidak punya blur bawaan: tiru dengan beberapa persegi membulat transparan bertumpuk, atau cukup garis `line.strong`.

---

## 5. Tata letak jendela

### 5.1 Mode tab vertikal (paling mirip referensi)

```
+--------------------------------------------------------------------+
| [Sidebar] [<-][->]           (area seret)              [ _ ][ □ ][ X ]|
|                        +-----------------------------------------+ |
|  + Tab baru     Ctrl+T | [<][>][R]  [ alamat ]       [unduh][...]| |
|  Riwayat               |-----------------------------------------| |
|  Ekstensi              |                                         | |
|                        |          Halaman web (WebView2)         | |
|  Tab                   |                                         | |
|   > Grup               |                                         | |
|     o Tab aktif        |                                         | |
|       Tab lain         |                                         | |
|  (profil)        [set] +-----------------------------------------+ |
+--------------------------------------------------------------------+
```

| Bagian | Ukuran |
|---|---|
| Sidebar | 264 default, bisa ditarik 220 sampai 360 |
| Sidebar terlipat | 52 (favicon saja) |
| Baris atas sidebar | tinggi 48 |
| Baris judul (area seret + tombol jendela) | tinggi 32, di atas panel |
| Celah panel ke tepi jendela | 8 (kanan, bawah) |
| Toolbar | tinggi 48, garis bawah 1 `line.subtle` |
| Panel | `bg.panel`, tepi 1 `line.subtle`, `r.xl` |
| Jendela minimum | 640 x 480 |

Di bawah lebar 900, sidebar otomatis terlipat.

**Sudut bawah panel:** WebView2 berbentuk persegi. Beri sisipan 1 px dari tepi panel dan jarak bawah setinggi radius, atau potong dengan window region. Uji hasilnya; jangan sampai halaman menutupi lengkungan.

### 5.2 Mode tab horizontal

- Strip tab tinggi 40 di `bg.window`, lalu toolbar 48 di dalam panel.
- Lebar tab 56 sampai 220. Di bawah 90, sembunyikan judul; tombol tutup hanya pada tab aktif.
- Tombol jendela berada di ujung kanan strip tab.

### 5.3 Tombol jendela (bawaan Windows)

Minimize, maximize, dan close **mengikuti bawaan OS**: tampil dan berperilaku seperti jendela Windows biasa. Tidak ada bulatan warna ala macOS dan tidak diberi gaya khusus.

- Posisi: pojok kanan atas jendela, menempel ke tepi, tanpa celah dan tanpa sudut membulat sendiri.
- Ukuran standar 46 x 32. Ikon dari font sistem Segoe Fluent Icons (Windows 11), cadangan Segoe MDL2 Assets (Windows 10): minimize `U+E921`, maximize `U+E922`, restore `U+E923`, close `U+E8BB`.
- Hover minimize/maximize: sorotan netral tipis. Hover close: merah `#C42B1C` dengan ikon putih.
- `WM_NCHITTEST` mengembalikan `HTMINBUTTON`, `HTMAXBUTTON`, `HTCLOSE` agar Snap Layouts Windows 11 muncul. Hover dan klik di area itu ditangani lewat pesan non-client.
- Klik ganda area seret = maximize/restore. Klik kanan = menu sistem. Alt+F4 tetap berfungsi.
- Saat jendela tidak aktif, ikon diredupkan.

### 5.4 Maximize dan layar penuh

- Maximize: celah 8 menjadi 4; tombol jendela tetap menempel di pojok sehingga mudah diklik.
- F11 / video: semua chrome hilang, halaman memenuhi layar, tampilkan petunjuk "Tekan Esc untuk keluar".

---

## 6. Komponen

### 6.1 Sidebar

**Aksi utama** (Tab baru, Riwayat, Ekstensi)
- Tinggi 36, padding kiri 12, ikon 16, jarak ikon-teks 8.
- Shortcut rata kanan, `caption`, `text.tertiary`.

**Label "Tab"**: `label`, `text.tertiary`, tombol arsip/tutup massal 24 x 24 di kanan.

**Header grup**: tinggi 32, ikon folder 16, nama grup; klik untuk lipat.

**Baris tab**
- Tinggi 34, `r.lg`, margin samping 8, jarak antarbaris 1.
- Slot kiri 24: favicon 16 (spinner saat memuat).
- Judul `body`, elipsis.
- Slot kanan 24: waktu terakhir dibuka; saat hover berganti tombol tutup.

| State | Tampilan |
|---|---|
| Normal | transparan, `text.primary` |
| Hover | `bg.hover`, muncul tombol tutup |
| Aktif | `bg.selected` + lampu Nyala |
| Dimuat, tidak dibuka | favicon normal + lampu Redup |
| Tidur | favicon dan judul `text.tertiary`, lampu Tidur |
| Memutar suara | ikon speaker di kanan, klik untuk bisukan |
| Diseret | `bg.raised`, garis sisip 2 px `accent` |

**Footer**: avatar bulat 32 + nama profil, tombol pengaturan 32 x 32 di kanan. Footer diam; daftar tab yang menggulir.

**Scrollbar**: lebar 6, thumb `line.strong`, tampil saat hover atau menggulir.

### 6.2 Tombol ikon

- Target klik 32 x 32, ikon 16, `r.md`.
- Normal transparan, ikon `text.secondary`.
- Hover `bg.hover`, ikon `text.primary`. Ditekan `bg.pressed`.
- Nonaktif `text.disabled`, tanpa hover.
- Fokus keyboard: ring 2 px `accent`, offset 1.
- Selalu punya tooltip berisi nama dan shortcut.

### 6.3 Toolbar

Urutan kiri ke kanan: mundur, maju, muat ulang/berhenti, kotak alamat (fleksibel), ekstensi tersemat, unduhan, menu. Padding samping 8, jarak antarkontrol 4.

Garis progres muat: 2 px `accent` di tepi bawah toolbar.

### 6.4 Kotak alamat

- Tinggi 32, `r.lg`, `bg.control`, lebar maksimum 720, di tengah ruang yang tersedia.
- Kiri: ikon status situs. Kanan: bookmark, zoom (hanya jika bukan 100%).
- Fokus: `bg.panel`, tepi 1 `accent`, seluruh URL terseleksi.
- Placeholder: "Cari atau ketik alamat".

| Status situs | Ikon | Teks |
|---|---|---|
| HTTPS | gembok `text.secondary` | tidak ada |
| HTTP | segitiga `warning` | "Tidak aman" |
| Sertifikat bermasalah | perisai `danger` | "Berbahaya" |
| Halaman internal | glif Kunang | tidak ada |

**Daftar saran**: popup selebar kotak alamat, baris 36, maksimal 8. Isi: favicon, judul, URL `text.tertiary`. Panah atas/bawah memilih, Enter membuka, Esc menutup.

### 6.5 Menu

- Lebar 240 sampai 320, `bg.raised`, tepi `line.strong`, `r.xl`, padding 6.
- Item tinggi 32, `r.md`: ikon 16, label, shortcut di kanan.
- Pemisah 1 px `line.strong`, margin vertikal 6.
- Item berbahaya (hapus data) memakai `danger`.
- Dijalankan sebagai `Modal`, setelah pinjaman `APP` dilepas.

### 6.6 Kartu melayang (unduhan, info situs, ekstensi)

Meniru kartu "Git tools" di referensi.

- Lebar 320, `bg.raised`, tepi `line.strong`, `r.xl`, padding 16.
- Menempel di bawah tombol pemicu, rata kanan, jarak 8.
- Susunan: judul `title` `text.tertiary`, baris item 32, divider, bagian berikutnya.
- Tutup dengan Esc atau klik di luar.
- Harus tampil **di atas** WebView2: gunakan jendela popup terpisah, bukan gambar di jendela utama.

**Item unduhan**: ikon file, nama, "12 MB dari 40 MB · 8 dtk lagi", progres 3 px. Selesai: centang `success`, tombol "Buka folder". Gagal: `danger`, tombol "Coba lagi".

**Info situs**: domain, status koneksi, daftar izin (kamera, mikrofon, lokasi, notifikasi) dengan toggle, "Hapus data situs".

### 6.7 Halaman tab baru

- Latar `bg.panel`, isi di tengah, lebar maksimum 660.
- Judul `title.page`.
- Kotak cari meniru composer: tinggi 96, `bg.raised`, tepi `line.strong`, `r.2xl`. Baris atas untuk input; baris bawah: pemilih mesin cari di kiri, tombol kirim 28 x 28 `accent.button` di kanan.
- Di bawahnya: maksimal 8 pintasan, ubin 88 x 88, `r.xl`.
- Logo 112 di atas judul, tanpa kabut ungu lama. Wallpaper di bagian 12.5.

### 6.8 Dialog

Lebar 420, `bg.raised`, `r.xl`, padding 24, overlay hitam 40%. Tombol di kanan bawah, tinggi 32: sekunder (`bg.control`) lalu utama (`accent.button`, atau `danger` untuk hapus). Untuk aksi merusak, fokus awal di "Batal".

### 6.9 Lainnya

| Komponen | Spesifikasi |
|---|---|
| Pill | tinggi 28, `r.lg`, `bg.control`, padding 10, ikon 14 |
| Toggle | 36 x 20, aktif `accent.button` |
| Tooltip | `bg.raised`, `caption`, `r.sm`, tunda 500 ms |
| Toast | bawah tengah, 4 dtk; aksi "Urungkan" untuk tutup tab massal |
| Cari di halaman | kartu 320 x 44 di kanan atas: input, "2/14", atas, bawah, tutup |
| Pengaturan | kolom navigasi 220 + isi maksimum 680, baris minimal 48 |

### 6.10 Pemakaian memori

Acuan: `screenshot/kunang/memori.png`.

- Kiri: kartu `bg.window` lebar 440 berisi logo besar, total memori, dan jumlah tab. Lingkar cahaya logo membesar mengikuti tingkat memori 0 sampai 4 (pengganti lava).
- Kanan: satu baris 58 per tab: lampu status, judul, batang pemakaian, angka MB. Tab tidur menampilkan lama tidur, bukan angka.
- Tombol utama "Redupkan tab lain", tombol sekunder "Batas memori".

### 6.11 Pengaturan Tampilan

Acuan: `screenshot/kunang/pengaturan.png`.

- Judul polos dengan mode warna (Otomatis, Gelap, Terang) di kanan. Pita judul bergradasi dihapus.
- Enam kartu "Warna pendar" (bagian 12.4); yang terpilih bertepi 2 px warna pendarnya.
- Wallpaper terpilih: ring 2 px dengan jarak 2 px.

### 6.12 Keadaan kosong dan error

Ikon 32 `text.tertiary`, satu kalimat penjelasan, satu tombol aksi. Contoh: "Belum ada unduhan". Halaman gagal dimuat: penyebab dalam bahasa biasa, tombol "Coba lagi", kode error kecil di bawah.

---

## 7. Ikon

Gaya garis seperti Lucide: kanvas 16, tebal 1,5, ujung membulat. Digambar dengan GDI+ (anti-alias aktif), warna mengikuti token teks. Jangan memakai emoji.

---

## 8. Gerak

| Interaksi | Durasi |
|---|---|
| Hover, ditekan | langsung (maks. 80 ms) |
| Popup muncul | 120 ms, fade + naik 4 px |
| Sidebar lipat | 180 ms, ease-out |

Hormati pengaturan "Animation effects" Windows. Hindari animasi yang mengubah ukuran WebView2 di tiap frame; ubah ukuran halaman sekali di akhir.

---

## 9. Shortcut

| Aksi | Tombol |
|---|---|
| Tab baru / tutup / buka lagi | Ctrl+T / Ctrl+W / Ctrl+Shift+T |
| Fokus kotak alamat | Ctrl+L |
| Pindah tab | Ctrl+Tab / Ctrl+Shift+Tab |
| Cari di halaman | Ctrl+F |
| Riwayat / unduhan / bookmark | Ctrl+H / Ctrl+J / Ctrl+D |
| Lipat sidebar | Ctrl+B |
| Jendela privat | Ctrl+Shift+N |

Cocokkan dengan `map_key` sebelum menambah atau mengubah.

---

## 10. Aksesibilitas

- Kontras teks minimal 4,5:1; ikon dan ring fokus minimal 3:1.
- Di atas `bg.selected` gelap, pakai `text.secondary` untuk teks kecil (`text.tertiary` hanya 4,2:1).
- Semua aksi bisa dengan keyboard; urutan fokus: sidebar, toolbar, halaman (F6 untuk lompat area).
- Target klik minimal 24 x 24.
- Status tidak boleh hanya dibedakan warna.
- UI buatan sendiri tidak otomatis terbaca screen reader; perlu dukungan UI Automation (pekerjaan terpisah).
- Mode High Contrast Windows: pakai warna sistem.

---

## 11. Catatan implementasi

1. Semua warna masuk token tema; tidak ada angka warna di kode gambar.
2. Semua ukuran lewat `s()`.
3. Teks UI berbahasa Indonesia lewat `tr()` / `trf()`, terjemahan di `assets/lang.txt` (`id|en|es|zh`). Sediakan ruang 30% lebih panjang.
4. Gunakan double buffering agar hover tidak berkedip.
5. Gambar persegi membulat dan ikon dengan GDI+.
6. Tanpa dependency atau framework UI baru.

### Urutan pengerjaan

0. Untuk pergantian ke Kunang, ikuti urutan di `KUNANG.md`.
1. Token warna, sudut, jarak.
2. Bingkai jendela, panel, toolbar.
3. Sidebar dan tab (vertikal, lalu horizontal).
4. Kotak alamat dan saran.
5. Menu, kartu, dialog.
6. Halaman tab baru dan keadaan kosong.

### Daftar cek

- [ ] Tab aktif jelas di mode horizontal dan vertikal
- [ ] Tema gelap dan terang
- [ ] Keempat bahasa tidak terpotong
- [ ] DPI 100% dan 150%
- [ ] Popup tidak tertutup WebView2
- [ ] Semua aksi bisa lewat keyboard

---

## 12. Identitas Kunang

Kunang-kunang: kecil, ringan, menyala seperlunya. Tagline: **"Menyala seperlunya saja."** Kesan: tenang, hemat, hangat.

"Kunang" masih **nama kerja**. Merek dagang, domain, dan nama di GitHub belum dicek.

### 12.1 Berkas logo

Semua di `assets/kunang/`. SVG adalah sumber; PNG dan ICO turunannya.

| Berkas | Pemakaian |
|---|---|
| `logo-gelap.svg`, `logo-terang.svg` | Logo di latar gelap / terang |
| `logo-pendar.svg` | Logo di atas latar pendar `#E6F272` |
| `logo-privat.svg` | Tab Redup |
| `logo-hitam.svg`, `logo-putih.svg` | Satu warna (cetak, watermark) |
| `glif-gelap.svg`, `glif-terang.svg` | Ukuran di bawah 32 px: tanpa kepala, bentuk lebih tebal |
| `status-nyala.svg`, `status-redup.svg`, `status-tidur.svg` | Tiga status cahaya |
| `wordmark-*.svg` | Logo dan tulisan: gelap, terang, pendar, hitam, putih |
| `ikon.svg`, `ikon-kecil.svg` | Ikon aplikasi berlatar; versi kecil untuk 32 px ke bawah |
| `kunang.ico` | 16, 20, 24, 32, 40, 48, 64, 128, 256 |
| `png/` | Ikon 16 sampai 512, logo 512, dan wordmark tinggi 400 |

### 12.2 Warna logo

| Bagian | Gelap | Terang | Di atas pendar | Tab Redup |
|---|---|---|---|---|
| Sayap | `#7FB79B` | `#2F5A45` | `#2F5A45` | `#6F60A8` |
| Kepala | `#DDE8E0` | `#14201A` | `#14201A` | `#E6DFFA` |
| Perut | `#E6F272` | `#C3D62B` | `#FFFFFF` | `#C3ADFF` |

Warna logo tetap, kecuali perut yang mengikuti "warna pendar" pilihan pengguna di dalam aplikasi. Ikon aplikasi dan wordmark selalu Pendar.

Aturan: ruang kosong di sekeliling minimal setengah lebar kepala; di bawah 32 px pakai glif; jangan diberi gradasi, bayangan, diputar, atau diregangkan.

### 12.3 Geometri logo

Kanvas 100 x 100, tiap bentuk satu warna polos. Format titik sama dengan larik di `Canvas::logo` (titik awal, lalu kelipatan tiga titik Bezier). Urutan gambar: sayap, kepala, perut.

```rust
// logo penuh (32 px ke atas); kepala = lingkaran pusat (50, 31), jari-jari 10
const SAYAP_KIRI: [f32; 14] = [46., 50., 31., 64., 7., 52., 2., 19., 30., 12., 47., 27., 46., 50.];
const SAYAP_KANAN: [f32; 14] = [54., 50., 69., 64., 93., 52., 98., 19., 70., 12., 53., 27., 54., 50.];
const PERUT: [f32; 26] = [50., 45., 66., 45., 71., 58., 68., 72., 65., 86., 57., 94., 50., 98., 43., 94., 35., 86., 32., 72., 29., 58., 34., 45., 50., 45.];

// glif kecil (di bawah 32 px), tanpa kepala
const GLIF_KIRI: [f32; 14] = [48., 60., 22., 68., 0., 48., 0., 10., 34., 6., 52., 28., 48., 60.];
const GLIF_KANAN: [f32; 14] = [52., 60., 78., 68., 100., 48., 100., 10., 66., 6., 48., 28., 52., 60.];
const GLIF_PERUT: [f32; 26] = [50., 36., 71., 36., 78., 53., 74., 70., 70., 87., 59., 95., 50., 100., 41., 95., 30., 87., 26., 70., 22., 53., 29., 36., 50., 36.];
```

Lingkar cahaya: lingkaran pusat (50, 71), jari-jari 38 (alfa 16%) dan 50 (alfa 10%), warna pendar. Di halaman memori tambah jari-jari 62 (alfa 7%).

### 12.4 Warna pendar (pengganti 12 tema gradasi)

Satu warna polos, bukan gradasi. Di mode gelap menggantikan `accent` dan `accent.button`, dengan teks `#14201A`. Di mode terang hanya mengubah perut logo; `accent` tetap hijau tua.

| Nama | Warna |
|---|---|
| Pendar (bawaan) | `#E6F272` |
| Madu | `#FFC45C` |
| Senja | `#FF9C85` |
| Anggrek | `#E9A6E8` |
| Telaga | `#7FDCE0` |
| Bulan | `#DDE6EE` |

### 12.5 Wallpaper

Pemandangan datar berlapis: langit, dua bukit, rumput di kiri dan kanan. Bagian tengah dibiarkan kosong untuk logo dan kotak cari.

| Nama | Langit | Bukit jauh | Bukit dekat | Rumput | Tambahan |
|---|---|---|---|---|---|
| Sawah malam | `#12201A` | `#1C3026` | `#0F1A15` | `#0B130F` | kunang-kunang; jumlahnya mengikuti memori |
| Senja rawa | `#4A3350` | `#33293F` | `#211E2E` | `#15151F` | matahari `#FF9C85` |
| Pagi berkabut | `#CFE0CF` | `#A9C6AE` | `#7BA389` | `#3F6B55` | matahari `#F4F7B8` |
| Beranda terang | `#EDF5E6` | `#D5E6C9` | `#B9D3AE` | `#8DB386` | matahari `#F4F7B8` |

### 12.6 Istilah

| Lama | Baru |
|---|---|
| Tab Bara | Tab Redup |
| Hangus dalam {} menit | Padam dalam {} menit |
| Padamkan tab lain | Redupkan tab lain |
| Kawah Hidup | Sawah Hidup |
| Tema | Warna pendar |
| Khas Madify | Khas Kunang |
