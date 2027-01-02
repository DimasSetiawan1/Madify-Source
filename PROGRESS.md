# PROGRESS.md — Catatan kerja Madify

Berkas ini adalah **konteks untuk agen/AI berikutnya** yang melanjutkan pekerjaan di repo ini.
Isinya: apa yang sudah selesai, apa yang belum, dan jebakan yang sudah ditemui.
Aturan yang mengikat tetap `AGENTS.md`; desain UI tetap `Design.md`.

Terakhir diperbarui: 2 Januari 2027 (GUI Linux jalan).

---

## 1. Ringkasan status

Satu repo, dua target. Tidak ada fork.

| Target | Status | Verifikasi |
| --- | --- | --- |
| Windows (`x86_64-pc-windows-msvc`) | **Hijau.** Rilis jalan, UI selaras `Design.md`. | `cargo check --release -p madify` → 0 error, 0 warning |
| Linux GNU (`x86_64-unknown-linux-gnu`) | **GUI jalan** (GTK 3 + WebKitGTK 4.1 sistem). | `./build.sh linux -t` |
| Linux musl (`x86_64-unknown-linux-musl`) | Kompilasi + test dari Windows; ELF statis tidak bisa membuka GUI. | `bash ./build.sh linux -t` |

Angka test terakhir (keduanya lulus semua):

| Target | Test lib | Test bin |
| --- | --- | --- |
| Linux GNU (2 Januari 2027) | 55 | 140 |
| Windows (1 Januari 2027, sebelum GUI Linux) | 40 | 108 |

Artefak di `dist/` (git-ignored, dibuat ulang lewat `build.sh`/`build.ps1`):

- `Madify.exe` — PE32+ Windows
- `Madify-Setup.exe` — installer
- `madify-linux` — ELF 64-bit; dari Linux dinamis (1,5 MB), pustaka GTK dibuka saat jalan

---

## 2. Yang sudah dikerjakan

### 2.1 Overhaul UI sesuai `Design.md`

Selesai lewat `eb8128b`, `a320446`, `869da30`, `a912168`:
token warna netral + radius + ukuran, bingkai jendela, tab, toolbar, sidebar,
widget, menu popup, beranda, pengaturan, dan daftar. Perilaku, shortcut, format
data, unduhan, ekstensi, dan update **tidak berubah**.

### 2.2 Pemisahan lintas-platform

| Commit | Isi |
| --- | --- |
| `717825d` | Dependency Windows di-gate di `[target.'cfg(windows)'.dependencies]`; tambah `build.sh` (pilih `windows`/`linux`, opsi `-t`) |
| `ba1aeb7` | Backend gambar dipisah per OS; geometri `Rect`/`rect`/`inset` pindah ke `src/plat.rs` |
| `189593c` | `AGENTS.md` + lapisan tipe platform netral |
| `0854157` | Dispatcher platform untuk `main`, `engine`, `gfx`; parity kompilasi Linux |
| `c9ca5f1` | Cross-build ELF dari Windows via target musl + `rust-lld` + `crt-static` |
| `fc929cf` | `build.sh -t` menjalankan test cross-build lewat WSL |
| `3d1bcc4` | `build.ps1 -Target linux` memanggil `build.sh` langsung (WSL tak wajib untuk build) |

### 2.3 Backend gambar non-Windows (`src/gfx/soft/*`)

Dibangun bertahap, tanpa dependency crate baru:

- `soft_raster.rs` — rasterizer murni Rust: fill, clip, rounded, polyline,
  polygon, gradien vertikal, blit, PNG encoder (CRC-32 + Adler-32, `BFINAL=1`).
- `soft_font.rs` — font bitmap 5×7 + 64 ikon UI (glyph PUA, bentuk digambar
  sendiri) + fallback kotak berongga untuk glyph yang belum dikenal.
- `soft_png.rs` — decoder PNG murni Rust (8-bit non-interlace, warna 0/2/3/4/6,
  filter 0–4, inflate stored/fixed/dynamic).
- `soft/mod.rs` — `Canvas`/`Surface`/`Image` dengan kontrak yang sama seperti
  backend GDI+ (`src/gfx/win32.rs`, `src/gfx/win32_paint.rs`).

Perbaikan yang sudah dilakukan pada backend ini:

| Commit | Perbaikan |
| --- | --- |
| `ccf01c2` | Pemotongan teks dengan elipsis (`fit`), meniru `DT_END_ELLIPSIS` |
| `27d6025` | Dekoder PNG murni Rust |
| `8b35677` | Test memastikan decoder PNG terpakai jalur wallpaper `file:` |
| `7395e92` | Potong sudut gambar seperti `GdipSetClipPath` |
| `c675e59` | `blit_over` menghormati kotak sumber (seperti `TransparentBlt`) |
| `d3c1653` | Kotak pengganti untuk glyph ikon yang tak ada di font bitmap |
| `9505ba3` | Pisahkan skala horizontal & vertikal font bitmap agar teks tidak melimpah |
| `d8d2a84` | `image` & `cover` menghormati alfa gambar (`put_cover`, bukan `fill_rect`) |
| `92d5723` | Ikon tombol jendela disamakan dengan acuan GDI+ (tebal 1 px, close memutih saat hover, geometri restore) |
| `3c49417` | Bentuk nyata untuk glyph ikon UI pertama (26 ikon) |
| `977c6cb` | Lengkapi bentuk semua 64 glyph ikon yang dipakai UI |
| `e246c4f` | Rentang gradien logo disamakan dengan `win32_paint.rs:logo` |

### 2.4 Verifikasi

- `ae57cd7`, `c9430ce` — test yang melukis UI asli ke PNG di backend lunak
  (`ui_asli_terlukis_di_backend_lunak`), dijalankan lewat WSL untuk hasil render.
- Gate kedua target hijau: 0 error, 0 warning (termasuk profil test).
- Render terakhir diverifikasi: label sidebar (lebar 36–83 px dari batas 152 px),
  judul hero (berakhir x=815 dari batas 873) — tidak ada yang terpotong.

### 2.5 Pengujian jalur layanan non-Windows (TDD, 2027-01-01)

Lima jalur yang sebelumnya tidak punya test, sekarang dijaring (test ditulis
dulu, dijalankan, lalu commit — commit `ddb2905`, `1789d39`, `6b21bd0`,
`c8255bf`):

| File | Test baru | Yang dijaga |
| --- | --- | --- |
| `services/shell.rs` | `sumber_bookmark_dari_profil_linux` | Deteksi profil Chrome/Chromium/Edge/Brave/Vivaldi/Opera di `$HOME/.config/<vendor>`, penamaan profil tunggal vs ganda |
| `services/intro.rs` | `ease_mulai_nol_selesai_satu`, `bounce_melampaui_satu_lalu_kembali` | Kurva animasi sambutan: monoton, dijepit 0..1, puncak pantul 1.0..1.5 |
| `services/clip.rs` | `program_tidak_ada_dianggap_gagal`, `program_sukses_dianggap_berhasil`, `program_gagal_dianggap_gagal`, `teks_kosong_tetap_berhasil` | Rantai `wl-copy \|\| xclip \|\| xsel` lewat `kirim_stdin` — status gagal/sukses tidak tertukar |
| `services/crx.rs` | `buka_zip_menerima_zip_dan_menolak_berkas_rusak` | Ekstraksi zip di non-Windows: berkas rusak ditolak (false, bukan panik); zip valid berhasil bila `unzip`/`bsdtar` tersedia |
| `services/store.rs` | `folder_data_mengikuti_xdg` | Urutan folder data: `MADIFY_DATA` → `XDG_DATA_HOME/madify` → `$HOME/.local/share/madify` |

Total test bertambah dari 107 menjadi **116** di target Linux (Windows tak berubah
karena semua test baru digate `#[cfg(not(windows))]`), dan dari 40 menjadi 46 di lib.

Catatan: kelima jalur itu ternyata **sudah benar** — test-nya hijau pada percobaan
pertama. Jadi ini *characterization test* (jaring pengaman regresi), bukan perbaikan
bug. Jalur sukses `buka_zip` diverifikasi ulang dengan `unzip` tiruan di PATH karena
WSL tidak punya `unzip`/`bsdtar`.

Artefak repo terakhir: 36 commit lokal belum di-push (`origin/main..HEAD`), sesuai
aturan `AGENTS.md` yang melarang `git push`.

---

## 3. Yang belum dikerjakan

### 3.1 GUI Linux (L9/L10)

Selesai; rincian file di `AGENTS.md` bagian L9. Sudah dicoba di X11: tab, menu, dialog, unduhan,
izin lokasi, popup, galat jaringan/sertifikat, cari, cetak, Mode Baca, zoom, layar penuh, jendela privat,
instans kedua, pulihkan sesi, tab vertikal, gelap/terang, empat bahasa, skala 100% dan 150%.

Belum dicoba: Wayland, login Google sungguhan, layar HiDPI dengan skala GTK 2x.

### 3.2 Batas mesin WebKitGTK

Tidak ada: ekstensi Chrome, jeda unduhan, DNS over HTTPS, hitungan iklan terblokir, dan video di
jendela kecil. UI-nya disembunyikan. Tab tidur hanya menyembunyikan halaman; yang benar-benar
mengembalikan memori adalah "Lepas dari memori".

### 3.3 Cacat kode bersama yang dilaporkan, belum diperbaiki

- `src/ui/home.rs:93` — panah tombol kirim beranda tidak tampak: `k.on_accent` tanpa alfa (`op()`).
- `src/gfx/win32_paint.rs` `bubble` — kaki tab aktif melengkung ke arah yang salah (Linux sudah benar).
- Baris saran digambar 36 px, tetapi klik dan tinggi jendelanya memakai 40 px.
- Daftar pintasan: `Ctrl++` tampil sebagai dua tombol kosong; `Alt+Home` tercantum tetapi tidak dipetakan.

### 3.4 Bukan task, tapi belum dicek

- `cargo test` dan pemeriksaan manual Windows setelah GUI Linux dan perbaikan tab vertikal.
- Perilaku Windows belum diuji manual menyeluruh (data_dir, SHA-256, jendela,
  IPC, update) — yang hijau sejauh ini adalah `cargo check`/`cargo test`.
- Perbandingan warna logo Windows vs Linux hanya lewat angka/acuan kode, belum
  ada screenshot Windows untuk dibandingkan piksel demi piksel.

---

## 4. Cara melanjutkan

```bash
# 1. Selalu mulai dari Windows (target utama, jangan sampai rusak)
cargo check --release -p madify          # harus 0 error, 0 warning
cargo test --release -p madify           # harus 0 failed

# 2. Linux: kompilasi + test + build lewat WSL
cargo check --target x86_64-unknown-linux-gnu --all-targets
bash ./build.sh linux -t                 # ELF ke dist/madify-linux

# 3. Render pratinjau UI (khusus Linux musl, lewat WSL)
wsl -d Debian -- env MADIFY_PRATINJAU=/mnt/c/... /mnt/e/project/Madify-Source/target/.../madify-... \
    ui_asli_terlukis --nocapture
```

Aturan singkat (detail di `AGENTS.md`):

- **Dilarang `git push`.** Commit lokal boleh per satu perubahan logis.
- **Tanpa dependency baru.** Menambah crate = tanya dulu.
- Windows tidak boleh rusak: `cargo check` + `cargo test` hijau dulu sebelum lapor selesai.
- Ubah seperlunya; lihat masalah lain → laporkan, jangan sekalian diperbaiki.
- Komentar berbahasa Indonesia.
- `dist/` git-ignored: kalau meminta artefak, **rebuild** lalu bandingkan hash
  dengan `target/<triple>/release/`.

---

## 5. Jebakan yang sudah ditemui

- **`Bitmap::get` mengembalikan RGB**, bukan ARGB. Jangan bandingkan dengan `0xffff_ffff`.
- **Warna tanpa `0xff` di depan dianggap transparan** oleh rasterizer. Test gradien
  dengan `0x000000` hasilnya nol; pakai `0xff00_0000` / `0xffff_ffff`.
- **Font bitmap: skala horizontal ≠ vertikal.** Seragam → teks ~2× lebih lebar dari
  Segoe UI → semua label terpotong. `hscale = px/(CELL_W*2)`, `vscale = px/CELL_H`,
  dan ada test yang menjaga `hscale <= vscale`.
- **Glyph ikon PUA tidak ada di font bitmap.** Tanpa kotak pengganti, seluruh ikon
  hilang tanpa jejak. Sekarang 64 glyph punya bentuk sendiri; sisanya kotak berongga.
- **Patch tool menolak `old_string` dengan banyak escape `\u{...}`** — pecah jadi
  beberapa patch kecil (maks one escape per patch) atau edit baris polos di sebelahnya.
- **Jangan assert warna persis pada stroke 1 px** — anti-aliasing membuat pikselnya
  campuran. Bandingkan kecerahan tertinggi atau inequality antara dua render.
- **Cross-build musl tanpa `cc`:** `RUSTFLAGS="-C linker=rust-lld -C target-feature=+crt-static"`.
- **`cargo test --target ...` tidak bisa dijalankan di Windows** (`%1 is not a valid
  Win32 application`). `build.sh -t` kompilasi dulu (`--no-run`) lalu jalankan lewat WSL.
- **Path MSYS tidak dikenali program native.** Pakai `C:/...` atau `pwd -W`.
- **Zlib/PNG:** blok stored terakhir wajib `BFINAL=1`, atau decoder melapor stream terpotong.

---

## 6. Peta file penting

| File | Isi |
| --- | --- |
| `AGENTS.md` | Aturan wajib + fase porting L0–L10 |
| `Design.md` | Acuan desain UI (token, radius, ukuran) |
| `PROGRESS.md` | Berkas ini — konteks kerja untuk agen berikutnya |
| `src/plat.rs` | Tipe platform netral (`Rect`, `Hit`, `Result`, `w!`) |
| `src/gfx.rs` | Dispatcher backend gambar (`win32` / `soft`) |
| `src/gfx/win32.rs`, `win32_paint.rs` | Backend GDI/GDI+ (acuan perilaku) |
| `src/gfx/soft/` | Backend non-Windows: rasterizer, teks Pango, font cadangan, PNG |
| `src/main_linux.rs`, `src/plat/gtk.rs`, `src/plat/jendela.rs` | Jendela GTK dan FFI-nya |
| `src/gfx/soft_raster.rs`, `soft_font.rs`, `soft_png.rs` | Modul pendukung backend lunak |
| `src/engine/` | Dispatcher mesin web; `win.rs` WebView2, `soft.rs` WebKitGTK |
| `src/app/tests.rs` | Test render UI asli non-Windows (pratinjau PNG) |
| `build.sh`, `build.ps1` | Build satu perintah untuk Windows/Linux |
