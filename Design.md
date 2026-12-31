# Design.md: Antarmuka Browser Madify

Acuan desain untuk **UI browser saja**. Isi halaman web dirender WebView2 dan tidak diatur di sini. Fitur agent pada screenshot referensi (chat, task, git, pemilih model) tidak dipakai; yang diambil hanya gaya visualnya.

- Ukuran ditulis dalam px pada DPI 100%. Di kode, semua ukuran lewat `s()`.
- Warna gelap diambil dari screenshot (ditandai ●) atau diturunkan darinya. Tema terang adalah usulan, karena referensi tidak memilikinya.
- Ukuran adalah perkiraan dari screenshot, bukan spesifikasi asli software tersebut.
- Nama token adalah usulan. Petakan ke token tema yang sudah ada di kode.

---

## 1. Prinsip

1. **Konten nomor satu.** Chrome browser tenang, netral, hampir tanpa warna.
2. **Lapisan lewat terang-gelap**, bukan bayangan tebal. Makin dekat ke pengguna, makin terang.
3. **Panel di dalam bingkai.** Sidebar menyatu dengan latar jendela; area halaman adalah panel membulat di atasnya.
4. **Warna punya arti.** Biru = aksi/aktif, hijau = aman/selesai, kuning = peringatan, merah = bahaya.
5. **Garis tipis, sudut lembut, ruang lega.**
6. **Kontrol sekunder muncul saat dibutuhkan** (hover atau fokus).

---

## 2. Warna

### 2.1 Permukaan

| Token | Gelap | Terang | Pemakaian |
|---|---|---|---|
| `bg.window` | `#1A1A1A` ● | `#EFEFEF` | Latar jendela, sidebar, strip tab |
| `bg.panel` | `#171717` ● | `#FFFFFF` | Panel utama, toolbar |
| `bg.raised` | `#262626` ● | `#F7F7F7` | Kartu, popup, menu, kotak cari tab baru |
| `bg.control` | `#2B2B2B` ● | `#EDEDED` | Pill, kotak alamat |
| `bg.hover` | `#272727` | `#E4E4E4` | Hover di atas `bg.window` / `bg.panel` |
| `bg.hover.raised` | `#313131` | `#EBEBEB` | Hover di atas `bg.raised` / `bg.control` |
| `bg.selected` | `#313031` ● | `#FFFFFF` | Tab aktif |
| `bg.pressed` | `#3A3A3A` | `#DADADA` | Saat diklik |

### 2.2 Garis

| Token | Gelap | Terang | Pemakaian |
|---|---|---|---|
| `line.subtle` | `#2E2E2E` ● | `#E3E3E3` | Tepi panel, pemisah toolbar |
| `line.strong` | `#3B3B3B` ● | `#D2D2D2` | Tepi kartu, popup, input, divider dalam kartu |

### 2.3 Teks dan ikon

| Token | Gelap | Terang | Pemakaian |
|---|---|---|---|
| `text.primary` | `#E5E5E5` ● | `#1A1A1A` | Judul, URL, item menu |
| `text.secondary` | `#AAAAAA` ● | `#555555` | Ikon toolbar, keterangan |
| `text.tertiary` | `#939393` ● | `#636363` | Label grup, waktu, shortcut, placeholder |
| `text.disabled` | `#626262` ● | `#A8A8A8` | Hanya untuk kontrol nonaktif |

### 2.4 Status dan aksen

| Token | Gelap | Terang | Pemakaian |
|---|---|---|---|
| `accent` | `#0099F6` ● | `#0067B8` | Titik tab aktif, ring fokus, progres |
| `accent.button` | `#13608E` ● | `#0067B8` | Tombol utama (teks putih) |
| `success` | `#00DC52` ● | `#0F7A34` | Unduhan selesai |
| `warning` | `#FFC31F` ● | `#8A5A00` | Situs tidak aman, izin |
| `danger` | `#FF5266` | `#C4152F` | Unduhan gagal, situs berbahaya, hapus |

Mode Privat: ganti `accent` menjadi `#A78BFA` (terang: `#6D45D9`) dan tampilkan pill "Privat". Jangan hanya mengandalkan warna.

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
| Aktif | `bg.selected` + titik `accent` 6 px di tepi kiri |
| Tidur | favicon dan judul `text.tertiary`, ikon bulan kecil |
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
| Halaman internal | ikon Madify | tidak ada |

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

### 6.10 Keadaan kosong dan error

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
- Di atas `bg.selected` gelap, pakai `text.secondary` untuk teks kecil (`text.tertiary` hanya 4,3:1).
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
