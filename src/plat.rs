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

/// Hasil operasi yang di Windows memakai `windows::core::Result`.
/// Di OS lain dipakai error sederhana berbasis teks, supaya pemanggil tidak perlu tahu OS.
#[cfg(windows)]
#[allow(unused_imports)] // dipakai lewat `crate::plat::Result` saat modul lain pindah ke lapisan ini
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

/// Tipe pegangan (handle) dan teks ala Win32 untuk OS selain Windows.
///
/// Semua tipe di bawah berbentuk sama dengan versi asli Win32 (tuple struct dengan
/// field `.0`), sehingga kode `app`/`ui` bisa memakai satu bentuk tanpa `cfg` di
/// setiap pemakaian. Isinya hanya pembungkus; tidak ada perilaku sistem di sini.
#[cfg(not(windows))]
pub mod win {
    use std::ffi::c_void;

    /// Buat tipe pegangan yang bentuknya meniru Win32: `Hwnd(0x..)`.
    macro_rules! pegangan {
        ($($nama:ident),+ $(,)?) => {$(
            #[repr(transparent)]
            #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
            pub struct $nama(pub *mut c_void);
            // Pegangan hanya nilai; boleh dipindah antar-thread seperti di Windows.
            unsafe impl Send for $nama {}
            unsafe impl Sync for $nama {}
            impl $nama {
                /// Pegangan kosong, setara `null` di Win32.
                pub const fn kosong() -> Self {
                    Self(std::ptr::null_mut())
                }
                /// Benar bila pegangan ini kosong.
                pub fn is_invalid(&self) -> bool {
                    self.0.is_null()
                }
            }
        )+};
    }

    pegangan!(HWND, HBRUSH, HFONT, HICON, HMENU, HDC, HBITMAP, HMODULE, HANDLE, HINSTANCE, HRGN);

    impl HANDLE {
        /// Pegangan dari bilangan bulat (dipakai saat menyalin isi memori global).
        pub fn from_bulat(v: isize) -> Self {
            Self(v as *mut c_void)
        }
    }

    /// Warna dengan susunan `0x00BBGGRR` seperti `COLORREF` Win32.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
    pub struct COLORREF(pub u32);

    /// Parameter pesan jendela (nilai bilangan bulat).
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
    pub struct WPARAM(pub usize);

    /// Parameter pesan jendela (nilai bilangan bulat bertanda).
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
    pub struct LPARAM(pub isize);

    /// Boolean gaya Win32: nol berarti salah.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
    pub struct BOOL(pub i32);

    impl BOOL {
        /// Nilai benar.
        pub const TRUE: Self = Self(1);
        /// Nilai salah.
        pub const FALSE: Self = Self(0);
        /// Ubah menjadi `bool`.
        pub fn as_bool(&self) -> bool {
            self.0 != 0
        }
    }

    impl From<bool> for BOOL {
        fn from(b: bool) -> Self {
            if b {
                Self::TRUE
            } else {
                Self::FALSE
            }
        }
    }

    /// Waktu sistem pecah per komponen, seperti `SYSTEMTIME`.
    ///
    /// Nama field sengaja meniru Win32 (`wYear`, bukan `w_year`) supaya kode
    /// pemanggil di `app/modal.rs` tidak perlu `cfg` per field.
    #[allow(non_snake_case)]
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
    pub struct SYSTEMTIME {
        pub wYear: u16,
        pub wMonth: u16,
        pub wDayOfWeek: u16,
        pub wDay: u16,
        pub wHour: u16,
        pub wMinute: u16,
        pub wSecond: u16,
        pub wMilliseconds: u16,
    }

    /// Waktu berkas 64-bit, seperti `FILETIME`.
    #[allow(non_snake_case)]
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
    pub struct FILETIME {
        pub dwLowDateTime: u32,
        pub dwHighDateTime: u32,
    }

    /// Teks lebar (UTF-16) yang dipakai API Win32.
    #[derive(Clone, Default, PartialEq, Eq, Debug)]
    pub struct HSTRING(Vec<u16>);

    impl HSTRING {
        /// Penunjuk ke data UTF-16, selalu berakhiran nol.
        pub fn as_ptr(&self) -> *const u16 {
            self.0.as_ptr()
        }
    }

    impl From<&str> for HSTRING {
        fn from(s: &str) -> Self {
            Self(s.encode_utf16().chain([0]).collect())
        }
    }

    impl From<String> for HSTRING {
        fn from(s: String) -> Self {
            Self::from(s.as_str())
        }
    }

    impl std::fmt::Display for HSTRING {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let isi = self.0.split(|c| *c == 0).next().unwrap_or(&[]);
            f.write_str(&String::from_utf16_lossy(isi))
        }
    }

    /// Penunjuk ke teks lebar yang dipinjam, seperti `PCWSTR`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub struct PCWSTR(pub *const u16);

    impl PCWSTR {
        /// Penunjuk kosong.
        pub const fn null() -> Self {
            Self(std::ptr::null())
        }
    }

    /// Baca `PCWSTR` sebagai teks Rust sampai akhir yang bertanda nol.
    ///
    /// Mengembalikan string kosong bila penunjuknya kosong.
    pub fn baca_lebar(p: PCWSTR) -> String {
        if p.0.is_null() {
            return String::new();
        }
        let mut panjang = 0usize;
        // Penunjuk berasal dari literal statis atau HANDLE buatan sendiri, jadi aman dibaca.
        unsafe {
            while *p.0.add(panjang) != 0 {
                panjang += 1;
            }
            let irisan = std::slice::from_raw_parts(p.0, panjang);
            String::from_utf16_lossy(irisan)
        }
    }

    /// Salinan UTF-16 dari literal `&'static str`, disimpan sekali per teks.
    ///
    /// Dipakai makro `w!` di OS non-Windows supaya `w!("Kelas")` tetap membawa teks
    /// aslinya, bukan penunjuk kosong.
    pub fn kata_lebar(s: &'static str) -> PCWSTR {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        static SIMPAN: OnceLock<Mutex<HashMap<&'static str, &'static [u16]>>> = OnceLock::new();
        let peta = SIMPAN.get_or_init(|| Mutex::new(HashMap::new()));
        let mut peta = peta.lock().unwrap_or_else(|e| e.into_inner());
        let data = *peta.entry(s).or_insert_with(|| {
            let v: Vec<u16> = s.encode_utf16().chain([0]).collect();
            &*Box::leak(v.into_boxed_slice())
        });
        PCWSTR(data.as_ptr())
    }
}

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
