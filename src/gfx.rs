//! Backend gambar. Implementasinya dipilih saat kompilasi menurut OS target.
//!
//! Windows memakai GDI/GDI+ (`win32.rs`). OS lain memakai rasterizer sendiri;
//! kontrak yang harus dipenuhi sama, jadi `src/ui` tidak perlu tahu bedanya.
//! Setiap backend wajib mengekspor setidaknya: `Canvas`, `Surface`, `Font`,
//! `TextGp`, `Image`, `alpha`, `rect`, `hit`, dan `startup()`.

/// Rasterizer perangkat lunak: murni Rust, tanpa GDI. Dipakai backend non-Windows.
/// Di Windows modul ini hanya dikompilasi saat test, supaya build rilis tetap
/// bersih dari kode yang belum terpakai; sisa API yang belum dipakai test
/// di-`allow` supaya profil test di Windows juga bebas warning.
#[cfg(any(not(windows), test))]
#[cfg_attr(windows, allow(dead_code))]
pub mod soft_raster;

/// Font bitmap 5x7 untuk backend non-Windows (belum ada rasterisasi TrueType).
#[cfg(any(not(windows), test))]
#[cfg_attr(windows, allow(dead_code))]
pub mod soft_font;

/// Dekoder PNG minimal untuk backend non-Windows: aset Madify berbentuk PNG,
/// sedangkan di OS lain belum ada pustaka gambar.
#[cfg(any(not(windows), test))]
#[cfg_attr(windows, allow(dead_code))]
pub mod soft_png;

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
