//! Tipe platform netral: geometri, DPI, dan nama tipe grafis.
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
