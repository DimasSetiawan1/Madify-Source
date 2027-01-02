# AGENTS.md — Madify

Panduan wajib untuk agen otomatis (Hermes, Claude Code, Codex, Copilot) yang mengubah repo ini.
Baca file ini **sebelum** menyentuh kode. Aturan di sini menang atas preferensi agen.

Sedang berjalan: pergantian identitas ke **Kunang**. Untuk tugas tampilan, logo, tema, atau nama, baca juga `KUNANG.md`.
`Design.md` sudah berisi target Kunang; kode belum mengikutinya.

---

## 1. Status proyek

| Target | Status | Perintah verifikasi |
| --- | --- | --- |
| Windows (x86_64-pc-windows-msvc) | **Hijau.** Rilis berjalan, UI sudah diselaraskan dengan `Design.md`. | `cargo check --release -p madify` → 0 error, 0 warning |
| Linux (x86_64-unknown-linux-gnu) | **Fase 1 selesai** (parity kompilasi + backend gambar lunak). GUI belum jalan. | `cargo check --target x86_64-unknown-linux-gnu --all-targets` → 0 error, 0 warning |
| Linux musl (x86_64-unknown-linux-musl) | **Hijau untuk build + test.** ELF statis di `dist/madify-linux`. | `./build.sh linux -t` |

Tujuan akhir: satu repo, dua build. Target dipilih lewat argumen (`./build.sh windows|linux`,
`.\build.ps1 -Target windows|linux`), bukan fork repo.

**Fase 1** = seluruh kode bisa dikompilasi untuk Linux tanpa mengubah perilaku Windows.
**Fase 2** = lapisan jendela (winit/GTK) + mesin WebKitGTK supaya GUI Linux benar-benar jalan.
Fase 2 **butuh dependency baru**, jadi wajib izin pengguna lebih dulu — jangan dikerjakan sendiri.

---

## 2. Aturan mutlak

1. **Windows tidak boleh rusak.** Setiap perubahan harus lulus `cargo check --release -p madify`
   dan `cargo test --release -p madify` (0 failed) sebelum dilaporkan selesai.
2. **Tanpa dependency baru** dan tanpa ganti framework. Menambah crate = tanya dulu.
3. **DILARANG `git push`.** Commit lokal boleh per satu perubahan logis; push hanya atas perintah.
4. **Jangan pernah menampilkan, menyalin, atau meng-commit secret**: `google.json`, token, key,
   `.env`, keystore. `google.json` sudah di-`.gitignore` — jangan dihapus dari daftar itu.
5. **Ubah seperlunya.** Tanpa refactor di luar tugas. Kalau melihat masalah lain, laporkan, jangan
   sekalian diperbaiki.
6. **Komentar berbahasa Indonesia**, mengikuti gaya file di sekitarnya. Jangan menulis komentar
   placeholder seperti "// TODO nanti".
7. **Teks UI berbahasa Indonesia** lewat `tr()`/`trf()`, terjemahan di `assets/lang.txt`
   (`id|en|es|zh`). File UI baru wajib didaftarkan di daftar `include_str!` pada `src/lang.rs`.
8. **Warna lewat token tema** (`src/ui/tokens.rs`), ukuran lewat helper `s()`/`st()`. Jangan
   menulis nilai heksadesimal atau piksel langsung di file UI.
9. Gagal dua kali dengan cara yang sama: berhenti, jelaskan, tawarkan jalur lain.

---

## 3. Arsitektur

Alur kejadian (jangan dilanggar):

```
pesan Windows / callback WebView2 / thread latar
        -> Ev -> antrean -> drain() -> App::handle() -> repaint + sync()
```

- Callback dan thread **tidak menyentuh `App` langsung**; semuanya lewat `Ev` dan antrean.
- Menu dan dialog dijalankan sebagai `Modal` setelah pinjaman `APP` dilepas.
- Format penyimpanan (sesi, riwayat, pengaturan) **tidak boleh berubah**.

| Bagian | File |
| --- | --- |
| Jendela, message loop, pintasan | `src/main.rs` |
| State aplikasi, kejadian, tab | `src/app.rs`, `src/app/*.rs` |
| Gambar UI | `src/ui.rs`, `src/ui/*.rs` |
| Backend gambar | `src/gfx.rs` (dispatcher) → `src/gfx/win32*.rs` / `src/gfx/soft/*` |
| Tipe platform netral | `src/plat.rs` |
| Mesin web (WebView2) | `src/engine/mod.rs`, `src/engine/hook.rs` |
| Unduhan, ekstensi, pembaruan | `src/services/{dl,ext,crx,update}.rs` |
| Login Google | `src/services/google.rs` |
| Papan klip, browser default, impor bookmark | `src/services/{clip,shell}.rs` |
| Kendali CLI | `src/ipc.rs` |

### Pola dispatcher (sudah dipakai, ikuti)

`src/gfx.rs` memilih backend lewat `#[cfg]`:

```rust
#[cfg(windows)]
#[path = "gfx/win32.rs"]
mod backend;
#[cfg(windows)]
pub use backend::*;

#[cfg(not(windows))]
#[path = "gfx/soft/mod.rs"]
mod backend;
#[cfg(not(windows))]
pub use backend::*;
```

Pola yang sama dipakai untuk modul besar lain: `mod.rs` tetap jadi pintu masuk publik, isi asli
dipindah ke `win.rs` / `soft.rs`. Pemanggil (`app`, `ui`) tidak boleh tahu OS apa yang dipakai.

---

## 4. Lapisan platform (`src/plat.rs`)

Aturan: kode di luar `src/gfx/win32*`, `src/main*.rs`, dan `src/plat.rs` **tidak boleh menyebut
`windows::` langsung**. Butuh tipe? Ambil dari `crate::plat`.

Yang sudah tersedia:

- `plat::Rect`, `plat::Point`, `plat::rect()`, `plat::hit()`, `plat::width()`, `plat::height()`,
  `plat::inset()`
- `plat::Result<T>` / `plat::Error` — di Windows alias `windows::core`, di OS lain error teks
- `plat::LRESULT`

Menambah tipe/handle baru ke `plat.rs` **hanya boleh oleh koordinator**, karena file ini dipakai
semua tugas. Ajukan kebutuhan lewat laporan, jangan edit sendiri.

---

## 5. Peta tugas

Satu tugas = satu pemilik file. Dua tugas paralel **tidak boleh** menyentuh file yang sama.

| ID | Tugas | File yang dimiliki | Bergantung pada | Selesai bila |
| --- | --- | --- | --- | --- |
| L0 | Lapisan `plat` (tipe, `Result`, geometri) | `src/plat.rs` | — | `cargo check` dua target lulus |
| L1 | Backend gambar non-Windows | `src/gfx/soft/*`, `soft_raster.rs`, `soft_font.rs` | L0 | **Selesai** — rasterizer, font bitmap (64 ikon), decoder/encoder PNG, `fit`, alfa. 45 test lib + 106 test bin lulus di Linux. |
| L2 | Papan klip + browser default + impor bookmark | `src/services/clip.rs`, `src/services/shell.rs` | L0 | Tidak ada error `windows::` di dua file itu |
| L3 | Ekstensi (CRX3) + jendela ekstensi | `src/services/crx.rs`, `src/services/ext.rs` | L0, L6 (tipe mesin) | idem |
| L4 | Login Google (WinHttp, SHA-256) | `src/services/google.rs` | L0 | idem |
| L5 | Mesin web: dispatcher Windows/lain | `src/engine/mod.rs`, `hook.rs`, `scripts.rs` | L0 | API publik sama di dua OS |
| L6 | App + UI: buang `windows::` langsung | `src/app/mod.rs`, `modal.rs`, `nav.rs`, `layout.rs`, `src/ui/menu.rs` | L0, L5 | idem |
| L7 | Unduhan | `src/services/dl.rs` | L3, L5 | idem |
| L8 | Jendela + message loop Linux | `src/main.rs` (cabang non-Windows) | L5, L6 | `cargo build --target ...linux` menghasilkan ELF |
| L9 | Backend jendela GUI (winit/softbuffer) | `src/main_linux.rs`, `src/linux_win.rs` | **izin dependency** | **Sebagian** — jendela terbuka; mesin web (WebKitGTK) belum |
| L10 | Verifikasi visual Linux (`WSLg`) | — | L8, L9 | screenshot UI Linux |

Progres terakhir (Fase 1 selesai, L9 mulai): 0 error / 0 warning di target Linux dan Windows.
Backend gambar lunak (`src/gfx/soft/*`) sudah punya rasterizer, font bitmap 5x7 dengan
64 glyph ikon UI, decoder PNG, encoder PNG, pemotongan teks (`fit`), komposisi alfa
pada `image`/`cover`/`blit_over`, dan ikon tombol jendela yang sama dengan acuan GDI+.

### L9 (berjalan)

Dependency baru **sudah diizinkan pengguna**: `winit = "0.30.13"` dan `softbuffer = "0.4.2"`,
keduanya di `[target.'cfg(not(windows))'.dependencies]` — Windows tidak menariknya.

Yang sudah ada:

- `src/linux_win.rs` — pemetaan kejadian jendela OS-netral ke `Ev` (ukuran, fokus, pointer,
  roda, tombol keyboard, teks/IME, timer, DPI, tema, tombol tutup). 8 test.
- `src/main_linux.rs` — lapisan jendela `winit` + `softbuffer`: buat jendela 1200x780,
  sambungkan `App::new` / `App::start` / `App::paint`, salin piksel `Surface` ke buffer
  jendela lewat `pixels_into`, proses `app::drain()` di `about_to_wait`.
- `Surface::pixels()` dan `Surface::pixels_into(&mut [u32])` di `src/gfx/soft/mod.rs` —
  komposisi piksel untuk softbuffer. 2 test.
- `main()` non-Windows sekarang memanggil `linux_win_ui::main()`, tidak lagi berhenti
  dengan pesan "belum punya lapisan jendela".

Hasil uji: `cargo build --release -p madify --target x86_64-unknown-linux-musl` →
ELF static-pie 3.469.936 byte. Dijalankan di WSL Debian: event loop gagal dibuat karena
`libwayland-client.so` tidak terpasang di distro itu (`ls /usr/lib/x86_64-linux-gnu`
hanya 197 pustaka, tanpa wayland/X11/GTK; `sudo` minta kata sandi). Jadi bukti yang ada
baru: kode terkompilasi dan masuk ke pembuatan event loop; jendela belum terbukti tampil.

**Cara build musl dengan winit**: `rust-lld` gagal `unable to find library -ldl`
(sysroot musl tidak punya `libdl`; di musl fungsi dlopen ada di libc). Di mesin ini dibuat
`libdl.a` stub (`rustc --crate-type=staticlib` pada file kosong) lalu ditambah
`-L C:/Users/USER/AppData/Local/hermes/cache/scratch/musl_lib` ke RUSTFLAGS.
Di distro yang punya linker C (`cc`), `build.sh linux` belum otomatis menambahkan ini —
**catat sebagai jebakan yang belum diselesaikan di `build.sh`.

Yang belum: mesin web Linux (WebKitGTK) — `engine::create_view` masih mengembalikan
`Err("Mesin web belum tersedia di sistem ini.")`. Jadi halaman `madify://` (beranda,
pengaturan, riwayat) bisa digambar, situs web menampilkan panel kosong. L10 belum.

Hasil test terakhir:
- Windows: `cargo check --release -p madify` 0 error 0 warning; `cargo test --release -p madify`
  **40 + 108 lulus** (108 = 108/108).
- Linux musl: **48 + 126 lulus** (test `linux_win::` dan `surface_` baru ikut dihitung).
- Linux GNU: `cargo check --target x86_64-unknown-linux-gnu --all-targets` 0 error 0 warning.

---

## 6. Aturan delegasi

- Maksimal **3 subagent paralel**. Subagent **tidak boleh** mendelegasikan lagi.
- Tiap subagent hanya menyentuh file miliknya (kolom ketiga tabel di atas). Menyentuh file lain =
  tugas gagal, walaupun hasil kompilasinya lulus.
- File bersama **hanya koordinator** yang edit: `Cargo.toml`, `Cargo.lock`, `build.rs`,
  `build.sh`, `build.ps1`, `src/lib.rs`, `src/plat.rs`, `src/app/mod.rs`, `src/main.rs`,
  `src/lang.rs`, `assets/lang.txt`, `AGENTS.md`, `README.md`, `.github/*`.
- Subagent **tidak commit, tidak push, tidak install apa pun**.
- Brief wajib memuat: file yang dimiliki, larangan file lain, perintah verifikasi, dan bentuk
  laporan akhir. Subagent mulai dari nol dan membaca ulang file, jadi brief harus lengkap.
- Koordinator menunggu **semua** subagent selesai, lalu memverifikasi sendiri. Klaim "selesai"
  dari subagent bukan bukti.
- Laporan subagent yang tidak disertai hasil perintah nyata dianggap belum selesai; koordinator
  memeriksa `git status`/`git diff` untuk memastikan edit benar-benar ada.

---

## 7. Verifikasi

Termurah dulu, dari atas ke bawah:

```bash
# 1. Windows: wajib 0 error, 0 warning (target utama, jangan sampai rusak)
cargo check --release -p madify

# 2. Linux: sisa error harus turun atau nol
cargo check --target x86_64-unknown-linux-gnu --lib
cargo check --target x86_64-unknown-linux-gnu --bin madify --message-format=short

# 3. Test di Windows
cargo test --release -p madify

# 4. Build penuh (lambat, hanya setelah semua hijau)
./build.sh windows -t
```

Build penuh: `.\build.ps1 -Test` (Windows) atau `./build.sh <target> -t`. Hasil masuk `dist/`.

Jangan pernah melaporkan "sudah jalan" tanpa salah satu perintah di atas dijalankan dan
keluarannya dibaca. Screenshot/render hanya pengganti sah bila perintah build tidak mungkin.

---

## 8. Jebakan yang sudah ditemui

- **Build script dikompilasi untuk HOST, bukan target.** Cek target lewat
  `CARGO_CFG_TARGET_MSVC`/`CARGO_CFG_TARGET_OS`; `#[cfg(windows)]` di `build.rs` salah.
- **`#[path = "..."]` relatif terhadap folder modul**, bukan `src/`. Dari `src/gfx.rs`
  tulis `gfx/win32.rs`, bukan `win32.rs`.
- **PowerShell tidak peka huruf besar-kecil.** Variabel lokal `$target` bentrok dengan parameter
  `-Target`; pakai nama lain (`$targetDir`).
- **Di git-bash/MSYS, path gaya Unix tidak dikenali program native** (`git`, `node`, `rustc`).
  Pakai `C:/...` atau `pwd -W`.
- **`std::os::windows::process::CommandExt`** (`creation_flags`, `raw_arg`) hanya ada di Windows.
  Bungkus dengan `#[cfg(windows)]`, dan di OS lain jalankan program apa adanya.
- **WinHttp, Cryptography, Registry, Shell, DataExchange, DWM** = Windows-only. Di OS lain
  fungsinya harus punya pengganti atau dinonaktifkan dengan komentar jelas.
- **`Bitmap::get` mengembalikan RGB**, bukan ARGB. Jangan bandingkan dengan `0xffff_ffff`.
- **Zlib/PNG**: blok stored terakhir wajib bertanda `BFINAL=1`, kalau tidak stream terpotong.
- **`#[cfg]` ganda**: lebih mudah menaruh `#[cfg(not(windows))] fn x()` di samping
  `#[cfg(windows)] fn x()` daripada menyisipkan `cfg` di dalam badan fungsi.
- Rasterizer memakai alfa: warna tanpa `0xff` di depan dianggap transparan.

---

## 9. Definition of done

Sebuah tugas selesai bila **semua** ini benar:

1. `cargo check --release -p madify` → 0 error, 0 warning.
2. `cargo test --release -p madify` → 0 failed.
3. Untuk tugas Linux: jumlah error target Linux turun, dan tidak ada error baru di file lain.
4. Tidak ada dependency baru, tidak ada file bersama yang berubah tanpa izin koordinator.
5. Laporan memuat: file yang diubah, perintah yang dijalankan beserta keluaran aslinya, dan
   hal yang belum dicek.
