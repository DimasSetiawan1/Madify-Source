//! Modul bersama yang dipakai aplikasi utama dan installer.

pub mod gfx;
pub mod plat;
mod gfx_tokens {
    // Dipakai `gfx/win32_paint.rs` (WinGlyph) dan `app/layout.rs`. Pada build lib
    // untuk non-Windows tidak ada yang memakainya, jadi peringatan ditekan.
    #[allow(unused_imports)]
    pub use crate::ui::tokens::*;
}
pub mod lang;
pub mod services {
    pub mod scene;
}
pub mod ui {
    pub mod tokens;
}
