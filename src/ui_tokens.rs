//! Token desain: satu tempat untuk warna, radius, jarak, dan ukuran bingkai.
//!
//! Semua nilai dalam px pada DPI 96; kalikan dengan `dpi / 96` (lewat `App::s` atau
//! `App::rs`). Permukaan gelap memakai satu dasar netral dengan satu warna aksen;
//! mode terang memakai abu-abu lembut supaya tidak menyilaukan.

/// Warna permukaan dan teks untuk satu mode (gelap atau terang).
#[derive(Clone, Copy)]
pub struct Palette {
    /// Bingkai jendela: bilah tab dan sisi di luar bingkai konten.
    pub frame: u32,
    /// Bingkai konten: area toolbar, halaman internal, dan latar tab yang menyatu dengannya.
    pub content: u32,
    /// Latar halaman web yang belum tampil dan area di balik kartu.
    pub page: u32,
    /// Kotak isian (alamat, pencarian) dan permukaan terangkat.
    pub field: u32,
    /// Garis tepi tipis 1px.
    pub line: u32,
    /// Latar saat disorot.
    pub hover: u32,
    /// Latar saat ditekan.
    pub press: u32,
    /// Teks utama.
    pub text: u32,
    /// Teks sekunder.
    pub dim: u32,
    /// Teks dan ikon yang tidak tersedia.
    pub faint: u32,
    /// Tab privat: bingkai bernuansa ungu.
    pub private: u32,
}

pub const DARK: Palette = Palette {
    frame: 0x0f0f12,
    content: 0x17171a,
    page: 0x121215,
    field: 0x1f1f23,
    line: 0x2a2a2f,
    hover: 0x26262b,
    press: 0x2f2f35,
    text: 0xf2f2f4,
    dim: 0x9c9ca6,
    faint: 0x5d5d66,
    private: 0x18141f,
};

pub const LIGHT: Palette = Palette {
    frame: 0xdcdcdf,
    content: 0xf4f4f5,
    page: 0xffffff,
    field: 0xffffff,
    line: 0xd6d6da,
    hover: 0xe6e6e9,
    press: 0xdadadd,
    text: 0x1d1d20,
    dim: 0x62626b,
    faint: 0xa2a2aa,
    private: 0xece8f2,
};

// ---- radius sudut (px, DPI 96) ----

/// Sudut bingkai konten (dan kaki tab aktif).
pub const R_FRAME: i32 = 8;
/// Sudut tombol jendela saat disorot.
pub const R_WIN: i32 = 4;
/// Sudut tombol dan kotak isian.
pub const R_BTN: i32 = 19;
/// Sudut kartu dan panel.
pub const R_CARD: i32 = 16;
/// Sudut baris pengaturan.
pub const R_ROW: i32 = 14;
/// Sudut chip dan tab.
pub const R_CHIP: i32 = 11;
/// Sudut ikon favicon di dalam tab.
pub const R_FAV: i32 = 4;

// ---- ukuran bingkai (px, DPI 96) ----

/// Tinggi bilah tab (area tab dan tombol jendela). Tab mengisi tinggi ini sampai ke garis atas
/// bingkai konten; kaki tab aktif (lihat `Canvas::seam`) turun melewati garis itu.
pub const TAB_H: i32 = 40;
/// Tinggi bilah toolbar di dalam bingkai konten.
pub const TOOL_H: i32 = 40;
/// Tinggi bar bookmark di bawah toolbar.
pub const BOOK_H: i32 = 32;
/// Lebar tombol jendela (minimize, maximize, close).
pub const WIN_W: i32 = 46;
/// Tinggi tombol jendela.
pub const WIN_H: i32 = 32;
/// Lebar ikon tab yang disematkan.
pub const PIN_W: i32 = 40;
/// Lebar tab paling lebar.
pub const TAB_MAX: i32 = 216;

// ---- jarak (px, DPI 96) ----

/// Garis tepi.
pub const EDGE: i32 = 1;
/// Jarak tepi bingkai ke isinya.
pub const GAP: i32 = 8;
/// Jarak antar tombol berkelompok.
pub const GAP_BTN: i32 = 2;
/// Inset ikon tab dari tepi tab.
pub const TAB_PAD: i32 = 10;
/// Ukuran favicon di tab.
pub const FAV: i32 = 16;
/// Ukuran tombol ikon di toolbar.
pub const TOOL_BTN: i32 = 32;
/// Ukuran ikon (glyph) tombol aksi kanan dan navigasi.
pub const ICON: i32 = 16;
/// Lebar tombol aksi kanan (bookmark, unduhan, tab baru, menu).
pub const ACTION_W: i32 = 36;
/// Jumlah tombol aksi kanan yang selalu ada.
pub const ACTIONS: i32 = 4;
/// Jarak antara tombol jendela dan pemisahnya dari avatar.
pub const WIN_GAP: i32 = 2;

/// Ikon tombol jendela digambar sendiri dengan GDI+ (garis 1px), bukan glyph font,
/// supaya bentuknya sama di Windows 10 dan 11.
#[derive(Clone, Copy, PartialEq)]
pub enum WinGlyph {
    Min,
    Max,
    Restore,
    Close,
}
