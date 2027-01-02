#![cfg_attr(not(test), windows_subsystem = "windows")]
// Di luar Windows kode Win32 ditiru oleh `plat::win` (fungsi aman), jadi blok
// `unsafe` yang aslinya untuk API Win32 menjadi tidak perlu. Juga banyak tipe
// dan fungsi tiruan yang tidak terpakai di sana.
#![cfg_attr(not(windows), allow(unused_unsafe, dead_code, unused_variables, unused_imports))]
//! Madify: browser ringan. Jendela, tab, dan semua halaman bawaan digambar
//! langsung oleh Rust; mesin web hanya dinyalakan saat ada situs yang dibuka.
//!
//! Berkas ini hanya pintu masuk: modul dideklarasikan sekali di sini, lalu
//! lapisan jendela dipilih sesuai OS.
//! - Windows: `main_win.rs` (Win32 + WebView2) — perilaku asli, tidak berubah.
//! - OS lain: `main_linux.rs` (GTK 3 + WebKitGTK milik sistem).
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

/// Lapisan jendela Linux (L9). Bagian yang OS-netral — pemetaan kejadian,
/// perintah tombol jendela — bisa diuji tanpa display; lihat `linux_win.rs`.
#[cfg(not(windows))]
mod linux_win;

/// Jendela Linux di atas GTK 3 (L9).
#[cfg(not(windows))]
#[path = "main_linux.rs"]
mod linux_win_ui;

#[cfg(windows)]
#[path = "main_win.rs"]
mod win;

/// Nama kelas jendela kecil milik tombol ekstensi.
#[cfg(windows)]
pub use win::EXTWIN;
#[cfg(windows)]
pub use win::{frame_mode, pick_image, system_dark};

#[cfg(not(windows))]
pub use linux_win_ui::{frame_mode, pick_image, salin, system_dark, tekan_halaman};

/// Nama kelas jendela kecil ekstensi (ekstensi hanya ada di Windows).
#[cfg(not(windows))]
pub const EXTWIN: plat::win::PCWSTR = plat::win::PCWSTR(std::ptr::null());

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(not(windows))]
fn main() {
    linux_win_ui::main();
}
