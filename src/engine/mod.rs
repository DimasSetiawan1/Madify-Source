//! Mesin web: pintu masuk yang memilih backend sesuai OS.
//!
//! - Windows: `win.rs` (WebView2 lewat COM) — perilaku asli, tidak berubah.
//! - OS lain: `soft.rs` (WebKitGTK milik sistem) — API publik sama.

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
