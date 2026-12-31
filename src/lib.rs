//! Modul bersama yang dipakai aplikasi utama dan installer.

pub mod gfx;
pub mod plat;
mod gfx_tokens {
    pub use crate::ui::tokens::*;
}
pub mod lang;
pub mod services {
    pub mod scene;
}
pub mod ui {
    pub mod tokens;
}
