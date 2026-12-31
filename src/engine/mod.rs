//! Mesin web: pintu masuk yang memilih backend sesuai OS.
//!
//! - Windows: `win.rs` (WebView2 lewat COM) — perilaku asli, tidak berubah.
//! - OS lain: `soft.rs` (stub) — API publik sama, semuanya no-op sampai lapisan
//!   jendela dan mesin web Linux ditambahkan.

#[cfg(windows)]
#[path = "win.rs"]
mod backend;
#[cfg(windows)]
pub use backend::*;

#[cfg(not(windows))]
#[path = "soft.rs"]
mod backend;
#[cfg(not(windows))]
pub use backend::*;
