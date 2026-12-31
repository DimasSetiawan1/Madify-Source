#![cfg_attr(not(test), windows_subsystem = "windows")]
// Di luar Windows kode Win32 ditiru oleh `plat::win` (fungsi aman), jadi blok
// `unsafe` yang aslinya untuk API Win32 menjadi tidak perlu. Juga banyak tipe
// dan fungsi tiruan yang belum terpakai sampai lapisan jendela Linux ada.
#![cfg_attr(not(windows), allow(unused_unsafe, dead_code, unused_variables, unused_imports))]
//! Madify: browser ringan. Jendela, tab, dan semua halaman bawaan digambar
//! langsung oleh Rust; mesin web hanya dinyalakan saat ada situs yang dibuka.
//!
//! Berkas ini hanya pintu masuk: modul dideklarasikan sekali di sini, lalu
//! lapisan jendela dipilih sesuai OS.
//! - Windows: `main_win.rs` (Win32 + WebView2) — perilaku asli, tidak berubah.
//! - OS lain: lapisan jendela belum ada, jadi `main` berhenti dengan pesan jelas
//!   (lihat `AGENTS.md` tugas L8/L9). Semua modul tetap dikompilasi supaya sisa
//!   porting bisa dikerjakan bertahap.
mod app;
mod services;
// Alias pendek `crate::google`, `crate::store`, dst. dipakai modul lain.
pub(crate) use services::{crx, google, scene, shell, store, update};
mod ui;
mod engine;
mod gfx_tokens {
    pub use crate::ui::tokens::*;
}
mod gfx;
mod plat;
mod lang;
mod ipc;

#[cfg(windows)]
#[path = "main_win.rs"]
mod win;

/// Nama kelas jendela kecil milik tombol ekstensi.
#[cfg(windows)]
pub use win::EXTWIN;
#[cfg(windows)]
pub use win::{frame_mode, pick_image, system_dark};

/// Tema gelap bawaan sistem. Di OS lain belum ada pembacaan tema, jadi dipakai
/// tema gelap supaya tampilan tetap konsisten dengan bawaan aplikasi.
#[cfg(not(windows))]
pub fn system_dark() -> bool {
    true
}

/// Samakan bingkai jendela dengan tema aplikasi. Belum ada bingkai di OS ini.
#[cfg(not(windows))]
pub fn frame_mode(_hwnd: plat::win::HWND, _dark: bool, _bar: u32) {}

/// Dialog pilih gambar untuk wallpaper. Belum ada dialog di OS ini.
#[cfg(not(windows))]
pub fn pick_image(_owner: plat::win::HWND) -> Option<std::path::PathBuf> {
    None
}

/// Nama kelas jendela kecil ekstensi (tidak dipakai tanpa lapisan jendela).
#[cfg(not(windows))]
pub const EXTWIN: plat::win::PCWSTR = plat::win::PCWSTR(std::ptr::null());

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(not(windows))]
fn main() {
    // Lapisan jendela Linux (winit/GTK) dan mesin webnya belum ditambahkan,
    // jadi lebih jujur berhenti dengan pesan jelas daripada membuka jendela kosong.
    eprintln!(
        "Madify untuk sistem ini belum punya lapisan jendela.\n\
         Kode sudah bisa dikompilasi; GUI-nya menyusul (lihat AGENTS.md tugas L8/L9)."
    );
    std::process::exit(1);
}
