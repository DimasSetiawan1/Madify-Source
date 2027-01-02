//! Token desain: satu tempat untuk warna, radius, jarak, dan ukuran bingkai.
//!
//! Semua nilai dalam px pada DPI 96; kalikan dengan `dpi / 96` (lewat `App::s` atau
//! `App::rs`). Palet mengikuti `Design.md`: permukaan netral, garis tipis, biru sebagai
//! aksen, dan warna status yang punya arti (hijau aman, kuning peringatan, merah bahaya).

/// Warna permukaan dan teks untuk satu mode (gelap atau terang).
#[derive(Clone, Copy)]
pub struct Palette {
    /// Bingkai jendela: bilah tab dan sisi di luar bingkai konten (`bg.window`).
    pub frame: u32,
    /// Bingkai konten: area toolbar, halaman internal, dan latar tab yang menyatu dengannya
    /// (`bg.panel`).
    pub content: u32,
    /// Latar halaman web yang belum tampil dan area di balik kartu.
    pub page: u32,
    /// Kotak isian (alamat, pencarian) dan permukaan terangkat (`bg.control`).
    pub field: u32,
    /// Garis tepi lembut (`line.subtle`).
    pub line: u32,
    /// Latar saat disorot (`bg.hover`).
    pub hover: u32,
    /// Latar saat ditekan (`bg.pressed`).
    pub press: u32,
    /// Teks utama (`text.primary`).
    pub text: u32,
    /// Teks sekunder (`text.secondary`).
    pub dim: u32,
    /// Teks dan ikon yang tidak tersedia (`text.disabled`).
    pub faint: u32,
    /// Teks tersier (`text.tertiary`): label grup, waktu, placeholder.
    pub tertiary: u32,
    /// Tab privat: bingkai bernuansa ungu (dipakai untuk tint frame).
    #[allow(dead_code)]
    pub private: u32,
    /// Garis keliling bubble (tab aktif + panel).
    pub border: u32,
    /// Permukaan terangkat: kartu, popup, menu (`bg.raised`).
    pub raised: u32,
    /// Sorot di atas permukaan terangkat (`bg.hover.raised`).
    pub hover_raised: u32,
    /// Tab aktif (`bg.selected`).
    pub selected: u32,
    /// Garis tepi kartu, popup, input (`line.strong`).
    pub line_strong: u32,
    /// Aksen: biru untuk aksi dan status aktif (`accent`).
    pub accent: u32,
    /// Tombol utama, teks putih di atasnya (`accent.button`).
    pub accent_button: u32,
    /// Aman/selesai (`success`).
    pub success: u32,
    /// Peringatan/izin (`warning`).
    pub warning: u32,
    /// Bahaya/hapus (`danger`).
    pub danger: u32,
    /// Aksen mode Privat (`accent` saat privat).
    pub private_accent: u32,
    /// Teks di atas warna aksen penuh.
    pub on_accent: u32,
}

pub const DARK: Palette = Palette {
    frame: 0x1a1a1a,
    content: 0x171717,
    page: 0x171717,
    field: 0x2b2b2b,
    line: 0x2e2e2e,
    hover: 0x272727,
    press: 0x3a3a3a,
    text: 0xe5e5e5,
    dim: 0xaaaaaa,
    faint: 0x626262,
    tertiary: 0x939393,
    private: 0x2a2540,
    border: 0x2e2e2e,
    raised: 0x262626,
    hover_raised: 0x313131,
    selected: 0x313031,
    line_strong: 0x3b3b3b,
    accent: 0x0099f6,
    accent_button: 0x13608e,
    success: 0x00dc52,
    warning: 0xffc31f,
    danger: 0xff5266,
    private_accent: 0xa78bfa,
    on_accent: 0xffffff,
};

pub const LIGHT: Palette = Palette {
    frame: 0xefefef,
    content: 0xffffff,
    page: 0xffffff,
    field: 0xededed,
    line: 0xe3e3e3,
    hover: 0xe4e4e4,
    press: 0xdadada,
    text: 0x1a1a1a,
    dim: 0x555555,
    faint: 0xa8a8a8,
    tertiary: 0x636363,
    private: 0xece8f2,
    border: 0xe3e3e3,
    raised: 0xf7f7f7,
    hover_raised: 0xebebeb,
    selected: 0xffffff,
    line_strong: 0xd2d2d2,
    accent: 0x0067b8,
    accent_button: 0x0067b8,
    success: 0x0f7a34,
    warning: 0x8a5a00,
    danger: 0xc4152f,
    private_accent: 0x6d45d9,
    on_accent: 0xffffff,
};

// ---- radius sudut (px, DPI 96) ----

/// r.sm: badge dan tombol tutup tab.
pub const R_SM: i32 = 6;
/// r.md: tombol ikon dan item menu.
pub const R_MD: i32 = 8;
/// r.lg: baris tab, pill, kotak alamat.
pub const R_LG: i32 = 10;
/// r.xl: panel utama, popup, kartu, dialog.
pub const R_XL: i32 = 12;
/// r.2xl: kotak cari tab baru.
pub const R_2XL: i32 = 16;

/// Sudut bingkai konten (dan kaki tab aktif).
pub const R_FRAME: i32 = R_XL;
/// Sudut atas tab aktif yang membungkus halaman.
pub const R_TAB: i32 = R_LG;
/// Radius lengkung terbalik di kedua sisi tab aktif (transisi ke tepi panel).
pub const R_SEC: i32 = R_MD;
/// Lebar tab aktif supaya judulnya terbaca.
pub const TAB_ACT: i32 = 160;
/// Tinggi pil address bar.
pub const OMNI_H: i32 = 32;
/// Lebar maksimum pil address bar.
pub const OMNI_MAX: i32 = 720;
/// Sudut jendela: semua sudut membulat seperti kaca.
pub const R_WINDOW: i32 = R_2XL;
/// Sudut tombol jendela saat disorot.
pub const R_WIN: i32 = 4;
/// Sudut tombol (pil utama) dan kotak isian.
pub const R_BTN: i32 = R_MD;
/// Sudut kartu dan panel.
pub const R_CARD: i32 = R_XL;
/// Sudut baris pengaturan.
pub const R_ROW: i32 = R_LG;
/// Sudut chip, tombol ikon, dan tab.
pub const R_CHIP: i32 = R_LG;
/// Sudut ikon favicon di dalam tab.
pub const R_FAV: i32 = 4;

// ---- ukuran bingkai (px, DPI 96) ----

/// Tinggi bilah tab (area tab dan tombol jendela). Tab mengisi tinggi ini sampai ke garis atas
/// bingkai konten; kaki tab aktif (lihat `Canvas::seam`) turun melewati garis itu.
pub const TAB_H: i32 = 40;
/// Tinggi bilah toolbar di dalam bingkai konten.
pub const TOOL_H: i32 = 48;
/// Tinggi bar bookmark di bawah toolbar.
pub const BOOK_H: i32 = 32;
/// Tinggi satu baris saran alamat.
pub const SUGG_H: i32 = 36;
/// Lebar tombol jendela (minimize, maximize, close).
pub const WIN_W: i32 = 46;
/// Tinggi tombol jendela.
pub const WIN_H: i32 = 32;
/// Lebar ikon tab yang disematkan.
pub const PIN_W: i32 = 38;
/// Lebar tab paling lebar.
pub const TAB_MAX: i32 = 220;

// ---- jarak (px, DPI 96) ----

/// Garis tepi.
pub const EDGE: i32 = 1;
/// Jarak tepi bingkai ke isinya.
pub const GAP: i32 = 8;
/// Jarak antar tombol berkelompok.
pub const GAP_BTN: i32 = 4;
/// Inset ikon tab dari tepi tab.
pub const TAB_PAD: i32 = 12;
/// Ukuran favicon di tab.
pub const FAV: i32 = 16;
/// Ukuran tombol ikon di toolbar.
pub const TOOL_BTN: i32 = 32;
/// Ukuran ikon (glyph) tombol aksi kanan dan navigasi.
pub const ICON: i32 = 16;
/// Lebar tombol aksi kanan (bookmark, unduhan, tab baru, menu).
pub const ACTION_W: i32 = 32;
/// Jumlah tombol navigasi di kiri atas (Back, Forward, Share, Reload).
pub const NAVS: i32 = 4;
/// Jumlah tombol aksi kanan yang selalu ada.
pub const ACTIONS: i32 = 4;

/// Ikon tombol jendela digambar sendiri dengan GDI+ (garis 1px), bukan glyph font,
/// supaya bentuknya sama di Windows 10 dan 11.
#[derive(Clone, Copy, PartialEq)]
pub enum WinGlyph {
    Min,
    Max,
    Restore,
    Close,
}
