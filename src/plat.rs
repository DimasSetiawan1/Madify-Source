//! Tipe platform netral: geometri, DPI, nama tipe grafis, dan jembatan Win32.
//!
//! Di Windows, `Rect`/`Point` adalah alias tipe asli Win32 supaya bisa langsung
//! dipakai sebagai argumen GDI/GDI+ tanpa konversi. Di Linux/OS lain, tipe yang
//! sama didefinisikan di sini dengan bentuk yang identik, sehingga lapisan
//! gambar di atasnya (`src/ui`) tidak tahu OS apa yang sedang dipakai.
//!
//! Aturan: kode UI hanya boleh menyebut `plat::Rect`/`plat::Point`, tidak boleh
//! menyebut `windows::Win32::*` secara langsung.

#[cfg(windows)]
pub use windows::Win32::Foundation::{POINT as Point, RECT as Rect};

#[cfg(not(windows))]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg(not(windows))]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Hasil operasi yang di Windows memakai `windows::core::Result`.
/// Di OS lain dipakai error sederhana berbasis teks, supaya pemanggil tidak perlu tahu OS.
#[cfg(windows)]
pub use windows::core::{Error, Result};

#[cfg(not(windows))]
#[derive(Debug, Clone)]
pub struct Error(pub String);

#[cfg(not(windows))]
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(not(windows))]
impl std::error::Error for Error {}

#[cfg(not(windows))]
impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error(s.to_string())
    }
}

#[cfg(not(windows))]
pub type Result<T> = std::result::Result<T, Error>;

/// Nilai balik fungsi jendela di Windows (`LRESULT`). Di OS lain cukup `isize`,
/// karena lapisan jendela di sana tidak memakai pesan Win32.
#[cfg(not(windows))]
pub type LRESULT = isize;

/// Pengganti tipe, konstanta, dan fungsi Win32 untuk OS selain Windows.
///
/// Isi lengkapnya ada di `src/plat/win_compat.rs`. Modul ini sengaja dijaga
/// tetap kecil: yang tinggal di sini hanya yang dipakai backend gambar.
#[cfg(not(windows))]
#[path = "plat/win_compat.rs"]
pub mod win_compat;

/// Ikatan GTK 3 dan WebKitGTK yang dibuka saat program berjalan.
#[cfg(not(windows))]
#[path = "plat/gtk.rs"]
pub mod gtk;

/// Fungsi jendela bernama Win32 yang dikerjakan GTK.
#[cfg(not(windows))]
#[path = "plat/jendela.rs"]
#[allow(non_snake_case)]
pub mod jendela;

#[cfg(not(windows))]
pub use win_compat as win;

/// Tulis literal teks lebar dengan bentuk yang sama seperti makro Win32 `w!`.
///
/// Di Windows makro ini berasal dari `windows::core` dan menghasilkan `PCWSTR` ke
/// literal statis. Di OS lain kita simpan salinan UTF-16 dari literal itu (satu
/// kali per teks) supaya nilainya tetap benar bila ada kode yang membacanya.
#[cfg(not(windows))]
#[macro_export]
macro_rules! w {
    ($s:literal) => {
        $crate::plat::win::kata_lebar($s)
    };
}

/// Persegi dari posisi kiri-atas dan ukuran.
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { left: x, top: y, right: x + w, bottom: y + h }
}

/// Apakah titik jatuh di dalam persegi (batas kanan/bawah eksklusif).
pub fn hit(r: &Rect, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Lebar persegi. Bisa negatif bila `right < left`.
pub fn width(r: &Rect) -> i32 {
    r.right - r.left
}

/// Tinggi persegi. Bisa negatif bila `bottom < top`.
pub fn height(r: &Rect) -> i32 {
    r.bottom - r.top
}

/// Persegi yang menyusut `d` piksel dari setiap sisi. Nilai bisa negatif
/// (melebar) bila pemanggil memang ingin itu.
pub fn inset(r: &Rect, d: i32) -> Rect {
    Rect { left: r.left + d, top: r.top + d, right: r.right - d, bottom: r.bottom - d }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persegi_dari_posisi_dan_ukuran() {
        let r = rect(10, 20, 30, 40);
        assert_eq!((r.left, r.top, r.right, r.bottom), (10, 20, 40, 60));
        assert_eq!((width(&r), height(&r)), (30, 40));
    }

    #[test]
    fn batas_kanan_dan_bawah_tidak_termasuk() {
        let r = rect(0, 0, 10, 10);
        assert!(hit(&r, 0, 0));
        assert!(hit(&r, 9, 9));
        assert!(!hit(&r, 10, 5));
        assert!(!hit(&r, 5, 10));
    }

    #[test]
    fn inset_menyusut_dari_semua_sisi() {
        let r = inset(&rect(0, 0, 100, 50), 5);
        assert_eq!((r.left, r.top, r.right, r.bottom), (5, 5, 95, 45));
    }

    #[test]
    fn lebar_dan_tinggi_mengikuti_sisi() {
        let r = rect(0, 0, 100, 50);
        assert_eq!((width(&r), height(&r)), (100, 50));
    }
}
