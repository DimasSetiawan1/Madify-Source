//! Backend gambar. Implementasinya dipilih saat kompilasi menurut OS target.
//!
//! Windows memakai GDI/GDI+ (`win32.rs`). OS lain memakai rasterizer sendiri;
//! kontrak yang harus dipenuhi sama, jadi `src/ui` tidak perlu tahu bedanya.
//! Setiap backend wajib mengekspor setidaknya: `Canvas`, `Surface`, `Font`,
//! `TextGp`, `Image`, `alpha`, `rect`, `hit`, dan `startup()`.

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
