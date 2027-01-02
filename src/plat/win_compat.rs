//! Pengganti tipe, konstanta, dan fungsi Win32 untuk OS selain Windows.
//!
//! Tujuannya satu: kode `app`, `ui`, dan `services` yang ditulis untuk Win32 tetap
//! bisa **dikompilasi** di Linux tanpa `cfg` di setiap pemakaian. Semua fungsi di
//! sini tidak melakukan apa pun — lapisan jendela Linux yang sesungguhnya baru
//! dibuat pada fase berikutnya (`AGENTS.md` tugas L9).
//!
//! Yang ditiru hanya **bentuk**, bukan perilaku:
//! - `HWND(0x..)` dan kawan-kawan: tuple struct dengan field `.0`.
//! - `WS_CHILD | WS_VISIBLE`: operator `|` pada tipe pembungkus.
//! - `VK_ESCAPE` di posisi pola `match`: konstanta bertipe `VIRTUAL_KEY`.
//!
//! Semua item di sini ditandai `allow(dead_code)` karena tidak semuanya dipakai di
//! setiap build; di Windows modul ini tidak dikompilasi sama sekali.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]

// Nama tipe sengaja meniru Win32 (`VIRTUAL_KEY`, `WINDOW_STYLE`) supaya kode
// pemanggil tidak perlu `cfg` per pemakaian. Pemeriksaan FFI tidak relevan:
// tidak ada pemanggilan ke luar proses di modul tiruan ini.
#![allow(non_camel_case_types, improper_ctypes, improper_ctypes_definitions)]

use std::ffi::c_void;

use crate::plat::Result;

/// Buat tipe pegangan yang bentuknya meniru Win32: `HWND(0x..)`.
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

pegangan!(HWND, HBRUSH, HFONT, HICON, HMENU, HBITMAP, HMODULE, HANDLE, HINSTANCE, HRGN, HMONITOR, HGDIOBJ);

impl HANDLE {
    /// Pegangan dari bilangan bulat (dipakai saat menyalin isi memori global).
    pub fn from_bulat(v: isize) -> Self {
        Self(v as *mut c_void)
    }
}

// `DeleteObject` menerima `HGDIOBJ`, jadi pegangan lain perlu bisa naik ke sana —
// sama seperti di Windows, di mana pemanggil menulis `DeleteObject(brush.into())`.
macro_rules! bisa_jadi_gdiobj {
    ($($nama:ident),+ $(,)?) => {$(
        impl From<$nama> for HGDIOBJ {
            fn from(h: $nama) -> Self {
                HGDIOBJ(h.0)
            }
        }
    )+};
}

bisa_jadi_gdiobj!(HBRUSH, HFONT, HBITMAP, HRGN, HICON, HMENU);

/// Konteks gambar. Di OS ini gambar ditangani backend perangkat lunak di `gfx`,
/// jadi tipenya **dipinjam dari sana** supaya tidak ada dua `HDC` berbeda yang
/// membuat nama itu ambigu saat di-glob.
pub use crate::gfx::HDC;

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

/// Nilai balik fungsi jendela.
pub type LRESULT = isize;

/// Kode tombol virtual. Konstanta `VK_*` di bawah bertipe ini supaya bisa dipakai
/// di posisi pola `match`, sama seperti di Windows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct VIRTUAL_KEY(pub u16);

/// Gaya jendela (`WS_*`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct WINDOW_STYLE(pub u32);

impl std::ops::BitOr for WINDOW_STYLE {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

/// Gaya jendela lanjutan (`WS_EX_*`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct WINDOW_EX_STYLE(pub u32);

impl std::ops::BitOr for WINDOW_EX_STYLE {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

/// Perintah tampil jendela (`SW_*`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct SHOW_WINDOW_CMD(pub i32);

/// Waktu sistem pecah per komponen, seperti `SYSTEMTIME`.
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
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}

/// Kotak monitor yang bisa dipakai jendela, seperti `MONITORINFO`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MONITORINFO {
    pub cbSize: u32,
    pub rcMonitor: crate::plat::Rect,
    pub rcWork: crate::plat::Rect,
    pub dwFlags: u32,
}

/// Penanda posisi jendela sebelumnya (`WINDOWPLACEMENT::flags`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct WINDOWPLACEMENT_FLAGS(pub u32);

impl WINDOWPLACEMENT_FLAGS {
    /// Benar bila semua bit di `o` juga menyala di sini.
    pub fn contains(&self, o: Self) -> bool {
        self.0 & o.0 == o.0
    }
}

impl std::ops::BitOr for WINDOWPLACEMENT_FLAGS {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

/// Posisi jendela saat terakhir normal, seperti `WINDOWPLACEMENT`.
#[derive(Clone, Copy, Debug, Default)]
pub struct WINDOWPLACEMENT {
    pub length: u32,
    pub flags: WINDOWPLACEMENT_FLAGS,
    pub showCmd: u32,
    pub ptMinPosition: crate::plat::Point,
    pub ptMaxPosition: crate::plat::Point,
    pub rcNormalPosition: crate::plat::Rect,
}

/// Batas ukuran jendela, seperti `MINMAXINFO`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MINMAXINFO {
    pub ptReserved: crate::plat::Point,
    pub ptMaxSize: crate::plat::Point,
    pub ptMaxPosition: crate::plat::Point,
    pub ptMinTrackSize: crate::plat::Point,
    pub ptMaxTrackSize: crate::plat::Point,
}

/// Data kotak lukis, seperti `PAINTSTRUCT`.
///
/// `Default` ditulis tangan: `HDC` adalah penunjuk mentah, dan penunjuk mentah
/// tidak punya `Default` bawaan.
#[derive(Clone, Copy, Debug)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: i32,
    pub rcPaint: crate::plat::Rect,
    pub fRestore: i32,
    pub fIncUpdate: i32,
    pub rgbReserved: [u8; 32],
}

impl Default for PAINTSTRUCT {
    fn default() -> Self {
        Self {
            hdc: std::ptr::null_mut(),
            fErase: 0,
            rcPaint: crate::plat::Rect::default(),
            fRestore: 0,
            fIncUpdate: 0,
            rgbReserved: [0; 32],
        }
    }
}

/// Pesan jendela, seperti `MSG`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: crate::plat::Point,
}

/// Data yang dikirim antar jendela, seperti `COPYDATASTRUCT`.
#[derive(Clone, Copy, Debug, Default)]
pub struct COPYDATASTRUCT {
    pub dwData: usize,
    pub cbData: u32,
    pub lpData: *mut c_void,
}

/// Kelas jendela, seperti `WNDCLASSW`.
#[derive(Clone, Copy)]
pub struct WNDCLASSW {
    pub style: u32,
    pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HICON,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: PCWSTR,
    pub lpszClassName: PCWSTR,
}

impl Default for WNDCLASSW {
    fn default() -> Self {
        Self {
            style: 0,
            lpfnWndProc: None,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE::default(),
            hIcon: HICON::default(),
            hCursor: HICON::default(),
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR::null(),
        }
    }
}

/// Data pelacakan kursor keluar-masuk jendela, seperti `TRACKMOUSEEVENT`.
#[derive(Clone, Copy, Debug, Default)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub hwndTrack: HWND,
    pub dwHoverTime: u32,
}

/// Kotak dialog buka berkas, seperti `OPENFILENAMEW`.
#[derive(Clone, Copy, Debug)]
pub struct OPENFILENAMEW {
    pub lStructSize: u32,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: PCWSTR,
    pub lpstrCustomFilter: PWSTR,
    pub nMaxCustFilter: u32,
    pub nFilterIndex: u32,
    pub lpstrFile: PWSTR,
    pub nMaxFile: u32,
    pub lpstrFileTitle: PWSTR,
    pub nMaxFileTitle: u32,
    pub lpstrInitialDir: PCWSTR,
    pub lpstrTitle: PCWSTR,
    pub Flags: u32,
}

impl Default for OPENFILENAMEW {
    fn default() -> Self {
        Self {
            lStructSize: 0,
            hwndOwner: HWND::default(),
            hInstance: HINSTANCE::default(),
            lpstrFilter: PCWSTR::null(),
            lpstrCustomFilter: PWSTR::null(),
            nMaxCustFilter: 0,
            nFilterIndex: 0,
            lpstrFile: PWSTR::null(),
            nMaxFile: 0,
            lpstrFileTitle: PWSTR::null(),
            nMaxFileTitle: 0,
            lpstrInitialDir: PCWSTR::null(),
            lpstrTitle: PCWSTR::null(),
            Flags: 0,
        }
    }
}

/// Teks lebar (UTF-16) yang dipakai API Win32.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct HSTRING(Vec<u16>);

impl HSTRING {
    /// Penunjuk ke data UTF-16, selalu berakhiran nol.
    pub fn as_ptr(&self) -> *const u16 {
        self.0.as_ptr()
    }
    /// Teks kosong.
    pub fn new() -> Self {
        Self(Vec::new())
    }
    /// Teks dari irisan UTF-16 (mis. hasil baca dari API lain).
    pub fn from_wide(w: &[u16]) -> Self {
        let akhir = w.iter().position(|c| *c == 0).unwrap_or(w.len());
        Self(w[..akhir].iter().copied().chain([0]).collect())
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

impl From<&std::path::Path> for HSTRING {
    fn from(p: &std::path::Path) -> Self {
        Self::from(p.to_string_lossy().as_ref())
    }
}

impl From<&std::path::PathBuf> for HSTRING {
    fn from(p: &std::path::PathBuf) -> Self {
        Self::from(p.as_path())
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

impl From<&HSTRING> for PCWSTR {
    fn from(h: &HSTRING) -> Self {
        Self(h.as_ptr())
    }
}

/// Penunjuk teks lebar yang bisa ditulis, seperti `PWSTR`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PWSTR(pub *mut u16);

impl PWSTR {
    /// Penunjuk kosong.
    pub const fn null() -> Self {
        Self(std::ptr::null_mut())
    }
}

/// Baca `PCWSTR` sebagai teks Rust sampai akhir yang bertanda nol.
pub fn baca_lebar(p: PCWSTR) -> String {
    if p.0.is_null() {
        return String::new();
    }
    let mut panjang = 0usize;
    // Penunjuk berasal dari literal statis atau HSTRING buatan sendiri, jadi aman dibaca.
    unsafe {
        while *p.0.add(panjang) != 0 {
            panjang += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p.0, panjang))
    }
}

/// Salinan UTF-16 dari literal `&'static str`, disimpan sekali per teks.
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

// ---------------------------------------------------------------- konstanta ---

pub const VK_BACK: VIRTUAL_KEY = VIRTUAL_KEY(0x08);
pub const VK_TAB: VIRTUAL_KEY = VIRTUAL_KEY(0x09);
pub const VK_RETURN: VIRTUAL_KEY = VIRTUAL_KEY(0x0d);
pub const VK_SHIFT: VIRTUAL_KEY = VIRTUAL_KEY(0x10);
pub const VK_CONTROL: VIRTUAL_KEY = VIRTUAL_KEY(0x11);
pub const VK_MENU: VIRTUAL_KEY = VIRTUAL_KEY(0x12);
pub const VK_ESCAPE: VIRTUAL_KEY = VIRTUAL_KEY(0x1b);
pub const VK_SPACE: VIRTUAL_KEY = VIRTUAL_KEY(0x20);
pub const VK_PRIOR: VIRTUAL_KEY = VIRTUAL_KEY(0x21);
pub const VK_NEXT: VIRTUAL_KEY = VIRTUAL_KEY(0x22);
pub const VK_LEFT: VIRTUAL_KEY = VIRTUAL_KEY(0x25);
pub const VK_UP: VIRTUAL_KEY = VIRTUAL_KEY(0x26);
pub const VK_RIGHT: VIRTUAL_KEY = VIRTUAL_KEY(0x27);
pub const VK_DOWN: VIRTUAL_KEY = VIRTUAL_KEY(0x28);
pub const VK_ADD: VIRTUAL_KEY = VIRTUAL_KEY(0x6b);
pub const VK_SUBTRACT: VIRTUAL_KEY = VIRTUAL_KEY(0x6d);
pub const VK_F4: VIRTUAL_KEY = VIRTUAL_KEY(0x73);
pub const VK_F5: VIRTUAL_KEY = VIRTUAL_KEY(0x74);
pub const VK_F6: VIRTUAL_KEY = VIRTUAL_KEY(0x75);
pub const VK_F11: VIRTUAL_KEY = VIRTUAL_KEY(0x7a);
pub const VK_OEM_COMMA: VIRTUAL_KEY = VIRTUAL_KEY(0xbc);
pub const VK_OEM_MINUS: VIRTUAL_KEY = VIRTUAL_KEY(0xbd);
pub const VK_OEM_PLUS: VIRTUAL_KEY = VIRTUAL_KEY(0xbb);
pub const VK_0: VIRTUAL_KEY = VIRTUAL_KEY(0x30);
pub const VK_A: VIRTUAL_KEY = VIRTUAL_KEY(0x41);
pub const VK_B: VIRTUAL_KEY = VIRTUAL_KEY(0x42);
pub const VK_C: VIRTUAL_KEY = VIRTUAL_KEY(0x43);
pub const VK_D: VIRTUAL_KEY = VIRTUAL_KEY(0x44);
pub const VK_E: VIRTUAL_KEY = VIRTUAL_KEY(0x45);
pub const VK_H: VIRTUAL_KEY = VIRTUAL_KEY(0x48);
pub const VK_J: VIRTUAL_KEY = VIRTUAL_KEY(0x4a);
pub const VK_K: VIRTUAL_KEY = VIRTUAL_KEY(0x4b);
pub const VK_L: VIRTUAL_KEY = VIRTUAL_KEY(0x4c);
pub const VK_N: VIRTUAL_KEY = VIRTUAL_KEY(0x4e);
pub const VK_O: VIRTUAL_KEY = VIRTUAL_KEY(0x4f);
pub const VK_P: VIRTUAL_KEY = VIRTUAL_KEY(0x50);
pub const VK_R: VIRTUAL_KEY = VIRTUAL_KEY(0x52);
pub const VK_S: VIRTUAL_KEY = VIRTUAL_KEY(0x53);
pub const VK_T: VIRTUAL_KEY = VIRTUAL_KEY(0x54);
pub const VK_V: VIRTUAL_KEY = VIRTUAL_KEY(0x56);
pub const VK_W: VIRTUAL_KEY = VIRTUAL_KEY(0x57);
pub const VK_X: VIRTUAL_KEY = VIRTUAL_KEY(0x58);
pub const VK_Z: VIRTUAL_KEY = VIRTUAL_KEY(0x5a);

pub const WM_NULL: u32 = 0x0000;
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_MOVE: u32 = 0x0003;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_PAINT: u32 = 0x000f;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SHOWWINDOW: u32 = 0x0018;
pub const WM_SETTINGCHANGE: u32 = 0x001a;
pub const WM_ENDSESSION: u32 = 0x0016;
pub const WM_SETTEXT: u32 = 0x000c;
pub const WM_GETTEXT: u32 = 0x000d;
pub const WM_GETTEXTLENGTH: u32 = 0x000e;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_GETFONT: u32 = 0x0031;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MOUSEWHEEL: u32 = 0x020a;
pub const WM_XBUTTONUP: u32 = 0x020c;
pub const WM_MOUSELEAVE: u32 = 0x02a3;
pub const WM_NCMOUSEMOVE: u32 = 0x00a0;
pub const WM_NCMOUSELEAVE: u32 = 0x02a2;
pub const WM_NCLBUTTONDOWN: u32 = 0x00a1;
pub const WM_NCLBUTTONUP: u32 = 0x00a2;
pub const WM_NCLBUTTONDBLCLK: u32 = 0x00a3;
pub const WM_NCHITTEST: u32 = 0x0084;
pub const WM_NCCALCSIZE: u32 = 0x0083;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_DPICHANGED: u32 = 0x02e0;
pub const WM_COPYDATA: u32 = 0x004a;
pub const WM_COPY: u32 = 0x0301;
pub const WM_CUT: u32 = 0x0300;
pub const WM_PASTE: u32 = 0x0302;
pub const WM_CLEAR: u32 = 0x0303;
pub const WM_UNDO: u32 = 0x0304;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_PRINTCLIENT: u32 = 0x0318;
pub const WM_APP: u32 = 0x8000;

pub const SW_HIDE: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(0);
pub const SW_SHOWNORMAL: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(1);
pub const SW_SHOWMINIMIZED: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(2);
pub const SW_SHOWMAXIMIZED: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(3);
pub const SW_SHOW: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(5);
pub const SW_MINIMIZE: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(6);
pub const SW_RESTORE: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(9);
pub const SW_SHOWDEFAULT: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(10);
pub const SW_MAXIMIZE: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(3);
pub const SW_SHOWNA: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(8);

pub const WS_OVERLAPPED: WINDOW_STYLE = WINDOW_STYLE(0x0000_0000);
pub const WS_POPUP: WINDOW_STYLE = WINDOW_STYLE(0x8000_0000);
pub const WS_CHILD: WINDOW_STYLE = WINDOW_STYLE(0x4000_0000);
pub const WS_MINIMIZE: WINDOW_STYLE = WINDOW_STYLE(0x2000_0000);
pub const WS_VISIBLE: WINDOW_STYLE = WINDOW_STYLE(0x1000_0000);
pub const WS_CAPTION: WINDOW_STYLE = WINDOW_STYLE(0x00c0_0000);
pub const WS_CLIPCHILDREN: WINDOW_STYLE = WINDOW_STYLE(0x0200_0000);
pub const WS_OVERLAPPEDWINDOW: WINDOW_STYLE = WINDOW_STYLE(0x00cf_0000);

pub const WS_EX_TOOLWINDOW: WINDOW_EX_STYLE = WINDOW_EX_STYLE(0x0000_0080);
pub const WS_EX_NOACTIVATE: WINDOW_EX_STYLE = WINDOW_EX_STYLE(0x0800_0000);

pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

pub const GWL_STYLE: i32 = -16;
pub const GWLP_WNDPROC: i32 = -4;
pub const GWLP_HINSTANCE: i32 = -6;

pub const MB_OK: u32 = 0x0000_0000;
pub const MB_ICONERROR: u32 = 0x0000_0010;
pub const MB_ICONINFORMATION: u32 = 0x0000_0040;

pub const MONITOR_DEFAULTTONULL: u32 = 0;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;

pub const DWMWA_USE_IMMERSIVE_DARK_MODE: i32 = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: i32 = 33;
pub const DWMWCP_ROUND: i32 = 2;

pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const CS_DBLCLKS: u32 = 0x0008;
pub const CS_DROPSHADOW: u32 = 0x0002_0000;
pub const CW_USEDEFAULT: i32 = -0x8000_0000;
pub const IDC_ARROW: PCWSTR = PCWSTR(std::ptr::null());
pub const TME_LEAVE: u32 = 0x0000_0002;
pub const TME_NONCLIENT: u32 = 0x0000_0010;
pub const WPF_RESTORETOMAXIMIZED: WINDOWPLACEMENT_FLAGS = WINDOWPLACEMENT_FLAGS(0x0002);
pub const SIZE_MINIMIZED: usize = 1;

pub const OFN_HIDEREADONLY: u32 = 0x0000_0004;
pub const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
pub const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;

pub const PRF_ERASEBKGND: u32 = 0x0000_0008;
pub const PRF_CLIENT: u32 = 0x0000_0004;
pub const TRANSPARENT: i32 = 1;
pub const NULL_BRUSH: i32 = 5;

pub const HTCLIENT: u32 = 1;
pub const HTCAPTION: u32 = 2;
pub const HTTOP: u32 = 12;
pub const HTTOPLEFT: u32 = 13;
pub const HTTOPRIGHT: u32 = 14;
pub const HTMAXBUTTON: u32 = 9;

pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

/// `HWND_TOP` hanya berarti "paling atas" bagi `SetWindowPos`; di sini kosong.
pub const HWND_TOP: HWND = HWND(std::ptr::null_mut());

// ------------------------------------------------------------------ fungsi ---
// Semuanya penerima yang sama bentuknya dengan versi Win32 dan tidak melakukan
// apa pun. Pemanggil di `app`/`ui`/`services` hanya butuh kompilasi; perilaku
// sesungguhnya datang bersama lapisan jendela Linux (AGENTS.md tugas L9).

/// Ambil kelas jendela dari modul; di sini kosong.
pub fn GetModuleHandleW(_nama: Option<PCWSTR>) -> Result<HINSTANCE> {
    Ok(HINSTANCE::default())
}

/// Daftarkan kelas jendela; di sini tidak ada yang didaftarkan.
pub fn RegisterClassW(_k: &WNDCLASSW) -> u16 {
    0
}

/// Buat jendela; di sini selalu gagal karena belum ada lapisan jendela.
pub fn CreateWindowExW(
    _ex: WINDOW_EX_STYLE, _kelas: PCWSTR, _judul: Option<PCWSTR>, _gaya: WINDOW_STYLE,
    _x: i32, _y: i32, _w: i32, _h: i32, _induk: Option<HWND>, _menu: Option<HMENU>,
    _inst: Option<HINSTANCE>, _param: Option<*mut c_void>,
) -> Result<HWND> {
    Err(gagal())
}

/// Muat kursor; di sini kosong.
pub fn LoadCursorW(_inst: Option<HINSTANCE>, _nama: PCWSTR) -> Result<HICON> {
    Ok(HICON::default())
}

/// Muat ikon; di sini kosong.
pub fn LoadIconW(_inst: Option<HINSTANCE>, _nama: PCWSTR) -> Result<HICON> {
    Ok(HICON::default())
}

/// Tampilkan atau sembunyikan jendela; di Linux diteruskan ke lapisan jendela.
pub fn ShowWindow(_h: HWND, cara: SHOW_WINDOW_CMD) -> BOOL {
    if ada_jendela() {
        kirim_jendela(JendelaHook::Tampilkan { cara: cara.0 });
        BOOL::TRUE
    } else {
        BOOL::FALSE
    }
}

/// Pindahkan dan ubah ukuran jendela; di Linux diteruskan ke lapisan jendela.
pub fn SetWindowPos(h: HWND, _sisip: Option<HWND>, x: i32, y: i32, w: i32, h2: i32, flag: u32) -> BOOL {
    // `SWP_NOMOVE`/`SWP_NOSIZE` menyatakan komponen yang tidak berubah.
    let (nx, ny) = if flag & SWP_NOMOVE != 0 { (0, 0) } else { (x, y) };
    let (nw, nh) = if flag & SWP_NOSIZE != 0 { (0, 0) } else { (w, h2) };
    // Hanya jendela utama yang punya wujud nyata di Linux; popup dan anak digambar
    // di dalam bingkai oleh `App::paint`.
    if !h.is_invalid() && h == MAIN_LINUX.with(|m| m.get()) {
        kirim_jendela(JendelaHook::Pindah { x: nx, y: ny, w: nw, h: nh });
    }
    BOOL::TRUE
}

// Jendela utama Linux; dipakai untuk menyaring `SetWindowPos`/`DestroyWindow`.
thread_local! {
    static MAIN_LINUX: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
}

/// Catat pegangan jendela utama Linux (dipanggil `main_linux.rs`).
pub fn atur_jendela_utama(h: HWND) {
    MAIN_LINUX.with(|m| m.set(h));
}

/// Minta jendela digambar ulang; di Linux diteruskan ke lapisan jendela.
pub fn InvalidateRect(h: Option<HWND>, _r: Option<&crate::plat::Rect>, _hapus: bool) -> BOOL {
    // Kotak EDIT tiruan dan jendela utama sama-sama digambar oleh `App::paint`,
    // jadi satu permintaan gambar ulang sudah cukup.
    let _ = h;
    kirim_jendela(JendelaHook::GambarUlang);
    BOOL::TRUE
}

/// Kirim pesan ke jendela; di Linux hanya pesan EDIT yang dikenali.
pub fn SendMessageW(h: HWND, pesan: u32, wp: Option<WPARAM>, lp: Option<LPARAM>) -> LRESULT {
    if !ada_jendela() {
        return 0;
    }
    match pesan {
        // EM_SETSEL: `wp` = awal, `lp` = akhir (satuan UTF-16). -1 di akhir berarti
        // seleksi sampai ujung teks.
        0x00B1 => {
            let awal = wp.map_or(0, |w| w.0 as isize).max(0) as usize;
            let n = teks_jendela(h).encode_utf16().count();
            let akhir = lp.map_or(0, |l| l.0);
            let akhir = if akhir < 0 { n } else { (akhir as usize).min(n) };
            kirim_jendela(JendelaHook::PilihTeks { awa: awal.min(n), akh: akhir });
            0
        }
        // EM_GETSEL: tulis awal/akhir ke penunjuk di `wp`/`lp`.
        0x00B0 => {
            let (a, b) = seleksi_teks();
            if let Some(p) = wp.map(|w| w.0 as *mut u32) {
                if !p.is_null() {
                    unsafe { *p = a };
                }
            }
            if let Some(p) = lp.map(|l| l.0 as *mut u32) {
                if !p.is_null() {
                    unsafe { *p = b };
                }
            }
            ((a as isize) << 16) | b as isize
        }
        // WM_SETTEXT: `lp` menunjuk string UTF-16 berakhiran nol.
        0x000C => {
            if let Some(p) = lp.map(|l| l.0 as *const u16) {
                if !p.is_null() {
                    let mut n = 0usize;
                    while unsafe { *p.add(n) } != 0 {
                        n += 1;
                    }
                    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
                    set_teks_jendela(h, &s);
                    return 1;
                }
            }
            0
        }
        _ => 0,
    }
}

/// Kirim pesan tanpa menunggu; di Linux pesan aplikasi diteruskan ke antrean.
pub fn PostMessageW(_h: Option<HWND>, pesan: u32, _wp: WPARAM, _lp: LPARAM) -> BOOL {
    // `post()` memanggil ini setiap kali kejadian masuk antrean, sedangkan penangan
    // jembatan bisa memanggil `post()` lagi: pesan `WM_DRAIN` tidak perlu diteruskan
    // (antreannya sudah diisi), cuma pesan dari thread lain (`WM_SCENE`, `WM_UPDATE`, ...)
    // yang berguna. `WM_DRAIN` justru sumber rekursi tak berujung bila diteruskan.
    // `app::WM_DRAIN` = `WM_APP + 1`.
    if pesan != WM_APP + 1 && ada_jendela() {
        kirim_jendela(JendelaHook::Post { pesan });
    }
    BOOL::TRUE
}

/// Tangani pesan yang tidak ditangani sendiri; di sini nol.
pub fn DefWindowProcW(_h: HWND, _pesan: u32, _wp: WPARAM, _lp: LPARAM) -> LRESULT {
    0
}

/// Teruskan pesan ke prosedur jendela sebelumnya; di sini nol.
pub fn CallWindowProcW(
    _lama: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    _h: HWND, _pesan: u32, _wp: WPARAM, _lp: LPARAM,
) -> LRESULT {
    0
}

/// Ukuran klien yang dilaporkan `GetClientRect` di OS ini. Lapisan jendela Linux
/// belum ada, jadi ukurannya diisi sendiri oleh pemanggil (misalnya test yang
/// ingin melukis UI ke bitmap). Bawaannya nol, sama seperti sebelumnya.
///
/// Dipakai atomik, bukan `Cell`: `static` wajib `Sync`. Lebar dan tinggi dipadatkan
/// ke satu `i64` supaya tidak perlu kunci saat dibaca dari beberapa thread.
static CLIENT_SIZE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Isi ukuran klien yang akan dilaporkan `GetClientRect`.
pub fn set_client_size(w: i32, h: i32) {
    CLIENT_SIZE.store(((w as i64) << 32) | (h as u32 as i64), std::sync::atomic::Ordering::Relaxed);
}

/// Ambil persegi klien jendela. Di OS ini ukurannya datang dari `set_client_size`,
/// karena tidak ada jendela sungguhan yang bisa diukur.
pub fn GetClientRect(_h: HWND, r: &mut crate::plat::Rect) -> BOOL {
    let packed = CLIENT_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    let (w, h) = ((packed >> 32) as i32, packed as u32 as i32);
    *r = crate::plat::Rect { left: 0, top: 0, right: w, bottom: h };
    BOOL::TRUE
}

/// Posisi jendela terakhir; di sini kosong.
pub fn GetWindowRect(h: HWND, r: &mut crate::plat::Rect) -> BOOL {
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        let b = kirim_jendela(JendelaHook::Tanya);
        *r = b.rect;
        return BOOL::TRUE;
    }
    *r = crate::plat::Rect::default();
    BOOL::TRUE
}

/// Ubah koordinat layar menjadi klien; di Linux memakai posisi jendela nyata.
pub fn ScreenToClient(h: HWND, p: &mut crate::plat::Point) -> BOOL {
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        let b = kirim_jendela(JendelaHook::Tanya);
        p.x -= b.rect.left;
        p.y -= b.rect.top;
    }
    BOOL::TRUE
}

/// Ubah koordinat klien menjadi layar; di Linux memakai posisi jendela nyata.
pub fn ClientToScreen(h: HWND, p: &mut crate::plat::Point) -> BOOL {
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        let b = kirim_jendela(JendelaHook::Tanya);
        p.x += b.rect.left;
        p.y += b.rect.top;
    }
    BOOL::TRUE
}

/// Posisi kursor; di Linux dari posisi tetikus terakhir yang diketahui.
pub fn GetCursorPos(p: &mut crate::plat::Point) -> BOOL {
    if ada_jendela() {
        let b = kirim_jendela(JendelaHook::Tanya);
        *p = crate::plat::Point { x: b.kursor.0, y: b.kursor.1 };
        return BOOL::TRUE;
    }
    *p = crate::plat::Point::default();
    BOOL::TRUE
}

/// Jendela yang sedang fokus; di Linux dari status lapisan jendela.
pub fn GetFocus() -> HWND {
    FOKUS.with(|f| f.get())
}

/// Beri fokus ke jendela; di Linux diteruskan ke lapisan jendela.
pub fn SetFocus(h: Option<HWND>) -> HWND {
    let lama = FOKUS.with(|f| f.replace(h.unwrap_or_default()));
    if let Some(h) = h {
        if !h.is_invalid() {
            kirim_jendela(JendelaHook::Fokus { h: h.0 as usize });
        }
    }
    lama
}

/// Jendela yang sedang aktif; di Linux dari status lapisan jendela.
pub fn GetForegroundWindow() -> HWND {
    DEPAN.with(|d| d.get())
}

/// Aktifkan jendela; di Linux diteruskan ke lapisan jendela.
pub fn SetForegroundWindow(h: HWND) -> BOOL {
    atur_depan(h);
    BOOL::TRUE
}

/// Tahan input ke jendela; di Linux diingat saja.
pub fn SetCapture(h: HWND) -> HWND {
    let lama = TANGKAP.with(|t| t.replace(h));
    lama
}

/// Lepas tahanan input; di sini tidak ada yang berubah.
pub fn ReleaseCapture() -> BOOL {
    TANGKAP.with(|t| t.set(HWND::default()));
    BOOL::TRUE
}

/// Musnahkan jendela; di Linux menutup jendela utama.
pub fn DestroyWindow(h: HWND) -> BOOL {
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        kirim_jendela(JendelaHook::Musnah);
        return BOOL::TRUE;
    }
    BOOL::TRUE
}

/// Apakah jendela tampak; di Linux kotak alamat selalu tampak bila bukan jendela utama.
pub fn IsWindowVisible(h: HWND) -> BOOL {
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        return BOOL::TRUE;
    }
    BOOL::TRUE
}

/// Apakah jendela sedang diperbesar; di Linux dari status lapisan jendela.
pub fn IsZoomed(_h: HWND) -> BOOL {
    BOOL::from(DIPERBESAR.with(|d| d.get()))
}

/// Status tombol papan ketik; di Linux dari tombol yang sedang ditekan.
pub fn GetKeyState(vk: i32) -> i16 {
    if ada_jendela() && tombol_ditekan(vk as u16) {
        -1
    } else {
        0
    }
}

/// Nyalakan pewaktu; di Linux diteruskan ke lapisan jendela (kembali id, 0 = gagal).
pub fn SetTimer(_h: Option<HWND>, id: usize, ms: u32, _proc: Option<*const c_void>) -> usize {
    if ada_jendela() {
        let b = kirim_jendela(JendelaHook::Pewaktu { id, ms });
        if b.pewaktu_hidup {
            return id;
        }
    }
    0
}

/// Matikan pewaktu; di Linux diteruskan ke lapisan jendela.
pub fn KillTimer(_h: Option<HWND>, id: usize) -> BOOL {
    if ada_jendela() {
        kirim_jendela(JendelaHook::Pewaktu { id, ms: 0 });
    }
    BOOL::TRUE
}

/// Waktu lokal sekarang.
pub fn GetLocalTime() -> SYSTEMTIME {
    waktu_lokal()
}

/// Ubah waktu berkas menjadi waktu sistem.
pub fn FileTimeToSystemTime(_ft: &FILETIME, st: &mut SYSTEMTIME) -> BOOL {
    *st = waktu_lokal();
    BOOL::TRUE
}

/// Ubah waktu UTC menjadi waktu lokal; di sini dianggap sama.
pub fn SystemTimeToTzSpecificLocalTime(_zona: Option<*const c_void>, utc: &SYSTEMTIME, lokal: &mut SYSTEMTIME) -> BOOL {
    *lokal = *utc;
    BOOL::TRUE
}

/// Waktu lokal dari jam sistem, tanpa API Windows.
fn waktu_lokal() -> SYSTEMTIME {
    // Hitung sendiri dari UNIX time: cukup untuk menampilkan jam dan tanggal.
    let detik = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (hari, sisa) = (detik.div_euclid(86_400), detik.rem_euclid(86_400));
    // Algoritma tanggal sipil (Howard Hinnant), tanpa tabel bulan.
    let z = hari + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    SYSTEMTIME {
        wYear: y as u16,
        wMonth: m as u16,
        // 1970-01-01 jatuh pada hari Kamis (4), format Win32: Minggu = 0.
        wDayOfWeek: ((hari + 4).rem_euclid(7)) as u16,
        wDay: d as u16,
        wHour: (sisa / 3600) as u16,
        wMinute: (sisa % 3600 / 60) as u16,
        wSecond: (sisa % 60) as u16,
        wMilliseconds: 0,
    }
}

/// Tampilkan kotak pesan; di Linux diteruskan ke lapisan jendela, tanpa jendela ditulis ke stderr.
pub fn MessageBoxW(_h: Option<HWND>, teks: &HSTRING, _judul: PCWSTR, _gaya: u32) -> i32 {
    if ada_jendela() {
        kirim_jendela(JendelaHook::Pesan { teks: teks.to_string() });
        return 1;
    }
    eprintln!("{teks}");
    1
}

/// Monitor terdekat dari jendela; di sini kosong.
pub fn MonitorFromWindow(_h: HWND, _flag: u32) -> HMONITOR {
    HMONITOR::default()
}

/// Monitor terdekat dari persegi; di sini kosong.
pub fn MonitorFromRect(_r: &crate::plat::Rect, _flag: u32) -> HMONITOR {
    HMONITOR::default()
}

/// Info monitor; di Linux seluruh layar dianggap 1920x1080 (pemisah samping tak terlihat).
pub fn GetMonitorInfoW(_m: HMONITOR, mi: &mut MONITORINFO) -> BOOL {
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    mi.rcMonitor = crate::plat::Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    mi.rcWork = mi.rcMonitor;
    BOOL::TRUE
}

/// Nilai atribut jendela; di Linux hanya gaya yang diingat.
pub fn GetWindowLongPtrW(_h: HWND, _idx: i32) -> isize {
    GAYA.with(|g| g.get())
}

/// Setel atribut jendela; di Linux hanya gaya yang diingat.
pub fn SetWindowLongPtrW(_h: HWND, _idx: i32, nilai: isize) -> isize {
    GAYA.with(|g| g.replace(nilai))
}

thread_local! {
    /// Gaya jendela utama tiruan (`GWL_STYLE`); dibaca `apply_fullscreen`.
    static GAYA: std::cell::Cell<isize> = const { std::cell::Cell::new(WS_OVERLAPPEDWINDOW.0 as isize) };
}

/// Posisi jendela terakhir; di Linux dari lapisan jendela.
pub fn GetWindowPlacement(h: HWND, wp: &mut WINDOWPLACEMENT) -> Result<()> {
    wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        let b = kirim_jendela(JendelaHook::Tanya);
        wp.rcNormalPosition = b.rect;
        wp.showCmd = if b.diperbesar { SW_SHOWMAXIMIZED.0 as u32 } else { SW_SHOWNORMAL.0 as u32 };
    }
    Ok(())
}

/// Pasang posisi jendela; di Linux jendela utama dipindah sungguhan.
pub fn SetWindowPlacement(h: HWND, wp: &WINDOWPLACEMENT) -> Result<()> {
    if ada_jendela() && h == MAIN_LINUX.with(|m| m.get()) {
        let r = wp.rcNormalPosition;
        if r.right > r.left + 200 && r.bottom > r.top + 200 {
            kirim_jendela(JendelaHook::Pindah { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top });
        }
    }
    Ok(())
}

/// Teks jendela; di Linux dibaca dari teks tiruan yang diisi `SetWindowTextW`.
pub fn GetWindowTextW(h: HWND, buf: &mut [u16]) -> i32 {
    if ada_jendela() {
        let s: Vec<u16> = teks_jendela(h).encode_utf16().collect();
        let n = s.len().min(buf.len().saturating_sub(1));
        buf[..n].copy_from_slice(&s[..n]);
        if let Some(x) = buf.get_mut(n) {
            *x = 0;
        }
        return n as i32;
    }
    if let Some(sel) = buf.first_mut() {
        *sel = 0;
    }
    0
}

/// Panjang teks jendela; di sini panjang teks tiruan (0 bila tidak ada jendela).
pub fn GetWindowTextLengthW(h: HWND) -> i32 {
    if ada_jendela() {
        return teks_jendela(h).encode_utf16().count() as i32;
    }
    0
}

/// Ganti teks jendela; di Linux disimpan supaya `GetWindowTextW` membacanya.
pub fn SetWindowTextW(h: HWND, teks: impl Into<PCWSTR>) -> BOOL {
    if ada_jendela() {
        let p: PCWSTR = teks.into();
        let s = baca_lebar(p);
        set_teks_jendela(h, &s);
        // Judul jendela utama ikut berubah; jendela lain (EDIT) hanya isi teks tiruan.
        if h == MAIN_LINUX.with(|m| m.get()) {
            kirim_jendela(JendelaHook::Judul { teks: s });
        }
    }
    BOOL::TRUE
}

    /// Properti jendela; di sini kosong.
pub fn GetPropW(_h: HWND, _nama: impl Into<PCWSTR>) -> HANDLE {
    HANDLE::default()
}

/// Pasang properti jendela; di sini tidak ada yang berubah.
pub fn SetPropW(_h: HWND, _nama: PCWSTR, _nilai: Option<HANDLE>) -> BOOL {
    BOOL::TRUE
}

/// Cari jendela berdasarkan kelas; di sini selalu tidak ada.
pub fn FindWindowExW(_induk: Option<HWND>, _setelah: Option<HWND>, _kelas: PCWSTR, _judul: PCWSTR) -> Result<HWND> {
    Err(gagal())
}

/// Konteks gambar jendela; di sini kosong.
pub fn GetDC(_h: Option<HWND>) -> HDC {
    std::ptr::null_mut()
}

/// Kembalikan konteks gambar; di sini tidak ada yang perlu dikembalikan.
pub fn ReleaseDC(_h: Option<HWND>, _dc: HDC) -> i32 {
    1
}

/// Kuas berwarna solid; di sini kosong.
pub fn CreateSolidBrush(_warna: COLORREF) -> HBRUSH {
    HBRUSH::default()
}

/// Hapus objek GDI; di sini tidak ada yang dihapus.
pub fn DeleteObject(_obj: HGDIOBJ) -> BOOL {
    BOOL::TRUE
}

/// Objek GDI bawaan; di sini kosong.
pub fn GetStockObject(_idx: i32) -> HGDIOBJ {
    HGDIOBJ::default()
}

/// Warna teks; di sini tidak ada yang berubah.
pub fn SetTextColor(_dc: HDC, _warna: COLORREF) -> COLORREF {
    COLORREF(0)
}

/// Warna latar teks; di sini tidak ada yang berubah.
pub fn SetBkColor(_dc: HDC, _warna: COLORREF) -> COLORREF {
    COLORREF(0)
}

/// Mode latar teks; di sini tidak ada yang berubah.
pub fn SetBkMode(_dc: HDC, _mode: i32) -> i32 {
    0
}

/// Tema kontrol; di sini tidak ada yang berubah.
pub fn SetWindowTheme(_h: HWND, _tema: PCWSTR, _daftar: Option<PCWSTR>) -> crate::plat::Result<()> {
    Ok(())
}

/// Sudut dan warna bingkai jendela (DWM); di sini tidak ada yang berubah.
pub fn DwmSetWindowAttribute(_h: HWND, _atribut: i32, _nilai: *const c_void, _ukuran: u32) -> crate::plat::Result<()> {
    Ok(())
}

/// Lacak kursor keluar-masuk jendela; di sini tidak ada yang dilacak.
pub fn TrackMouseEvent(_t: &mut TRACKMOUSEEVENT) -> BOOL {
    BOOL::TRUE
}

/// Kotak dialog buka berkas; di sini langsung dibatalkan.
pub fn GetOpenFileNameW(_o: &mut OPENFILENAMEW) -> BOOL {
    BOOL::FALSE
}

/// Pesan berikutnya dari antrean; di sini antrean kosong sehingga langsung keluar.
pub fn GetMessageW(_m: &mut MSG, _h: Option<HWND>, _awal: u32, _akhir: u32) -> BOOL {
    BOOL::FALSE
}

/// Terjemahkan pesan papan ketik; di sini tidak ada yang diterjemahkan.
pub fn TranslateMessage(_m: &MSG) -> BOOL {
    BOOL::FALSE
}

/// Teruskan pesan ke prosedur jendela; di sini tidak ada yang diteruskan.
pub fn DispatchMessageW(_m: &MSG) -> LRESULT {
    0
}

/// Minta putaran pesan berhenti.
pub fn PostQuitMessage(_kode: i32) {}

/// Mulai melukis jendela; di sini konteks gambar kosong.
pub fn BeginPaint(_h: HWND, ps: &mut PAINTSTRUCT) -> HDC {
    ps.rcPaint = crate::plat::Rect::default();
    std::ptr::null_mut()
}

/// Selesai melukis jendela.
pub fn EndPaint(_h: HWND, _ps: &PAINTSTRUCT) -> BOOL {
    BOOL::TRUE
}

/// Tingkat DPI jendela; di sini 96 (100%).
pub fn GetDpiForWindow(_h: HWND) -> u32 {
    96
}

/// Tingkat DPI sistem; di sini 96 (100%).
pub fn GetDpiForSystem() -> u32 {
    96
}

/// Nyatakan aplikasi sadar DPI; di sini tidak ada yang berubah.
pub fn SetProcessDpiAwarenessContext(_ctx: isize) -> BOOL {
    BOOL::TRUE
}

/// Ukuran metrik sistem; di sini nol.
pub fn GetSystemMetricsForDpi(_idx: i32, _dpi: u32) -> i32 {
    0
}

/// Ukuran metrik sistem; di sini nol.
pub fn GetSystemMetrics(_idx: i32) -> i32 {
    0
}

/// Kode galat terakhir; di sini nol.
pub fn GetLastError() -> u32 {
    0
}

/// Galat umum untuk fungsi yang belum ada di OS ini.
pub fn gagal() -> crate::plat::Error {
    crate::plat::Error("Lapisan jendela belum tersedia di sistem ini.".into())
}

// ---- Jembatan ke lapisan jendela Linux (L9) ----
//
// Kode `app`, `ui`, dan `services` memanggil fungsi Win32 seperti `SetTimer`,
// `ShowWindow`, atau `GetKeyState`. Di Linux tidak ada Win32, jadi fungsi tipe
// jendela itu diteruskan ke penangan yang dipasang `main_linux.rs`. Bila tidak
// ada yang memasang (test, CLI), semuanya tetap no-op seperti sebelumnya.
//
// Penangan menerima `JendelaHook` dan membalas `JendelaBalas`; status yang sering
// ditanya (`GetFocus`, `IsZoomed`, teks kotak alamat, posisi kursor) ada di
// variabel thread-local di bawah supaya pembacanya tidak perlu bertukar pesan.

thread_local! {
    /// Penangan jendela Linux; kosong bila tidak ada jendela (test, CLI).
    static JENDELA_HOOK: std::cell::RefCell<Option<Box<dyn Fn(JendelaHook) -> JendelaBalas>>> =
        const { std::cell::RefCell::new(None) };
    /// Status tombol papan ketik yang sedang ditekan (indeks = virtual-key).
    static TOMBOL_TEKAN: std::cell::RefCell<std::collections::HashSet<u16>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
    /// Jendela yang sedang memegang fokus keyboard (`GetFocus`).
    static FOKUS: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
    /// Jendela yang sedang aktif di lapisan jendela (`GetForegroundWindow`).
    static DEPAN: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
    /// Jendela yang sedang menangkap tetikus (`SetCapture`).
    static TANGKAP: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
    /// Apakah jendela utama sedang diperbesar (`IsZoomed`).
    static DIPERBESAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Teks tiap jendela tiruan: judul utama dan isi kotak EDIT.
    static TEKS: std::cell::RefCell<std::collections::HashMap<HWND, Vec<u16>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Permintaan dari kode `app`/`ui` ke lapisan jendela Linux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JendelaHook {
    /// Tinggikan/lewati jendela utama; `cara` = konstanta `SW_*`.
    Tampilkan { cara: i32 },
    /// Jendela utama diminta ditutup.
    Tutup,
    /// Pasang pewaktu; `ms` nol mematikan pewaktu.
    Pewaktu { id: usize, ms: u32 },
    /// Gambar ulang diminta (`InvalidateRect`).
    GambarUlang,
    /// Jendela pindah/berubah ukuran (`SetWindowPos` dengan posisi atau ukuran).
    Pindah { x: i32, y: i32, w: i32, h: i32 },
    /// Sendirikan jendela utama (layar penuh); benar = penuh.
    LayarPenuh { on: bool },
    /// Pesan ke antrean aplikasi (`PostMessageW`): `pesan` = `WM_*` (mis. `WM_SCENE`).
    Post { pesan: u32 },
    /// Kotak pesan (`MessageBoxW`); `teks` sudah diterjemahkan.
    Pesan { teks: String },
    /// Pilih berkas gambar untuk wallpaper (`GetOpenFileNameW`).
    PilihBerkas,
    /// Tutup jendela utama (`DestroyWindow`).
    Musnah,
    /// Tanya status jendela (posisi, kursor, teks) untuk `GetWindowRect`/`GetCursorPos`.
    Tanya,
    /// Judul jendela utama diganti (`SetWindowTextW`).
    Judul { teks: String },
    /// Fokus keyboard pindah ke jendela tiruan `h` (0 = jendela utama).
    Fokus { h: usize },
    /// Seleksi teks di kotak alamat (awal, akhir; satuan UTF-16).
    PilihTeks { awa: usize, akh: usize },
}

/// Balasan atas permintaan lapisan jendela.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JendelaBalas {
    /// Apakah jendela utama sedang diperbesar (untuk `IsZoomed`).
    pub diperbesar: bool,
    /// Apakah pewaktu dengan id itu sekarang hidup.
    pub pewaktu_hidup: bool,
    /// Persegi jendela utama di layar (`GetWindowRect`).
    pub rect: crate::plat::Rect,
    /// Posisi kursor terakhir di layar.
    pub kursor: (i32, i32),
    /// Teks kotak alamat tiruan (dari `GetWindowTextW`).
    pub teks: String,
}

impl JendelaBalas {
    pub const fn ya() -> Self {
        Self {
            diperbesar: false,
            pewaktu_hidup: true,
            rect: crate::plat::Rect { left: 0, top: 0, right: 0, bottom: 0 },
            kursor: (0, 0),
            teks: String::new(),
        }
    }
}

/// Pasang penangan jendela (dipanggil `main_linux.rs` setelah jendela dibuat).
pub fn pasang_jendela(f: Box<dyn Fn(JendelaHook) -> JendelaBalas>) {
    JENDELA_HOOK.with(|h| *h.borrow_mut() = Some(f));
}

/// Lepas penangan jendela (dipanggil saat jendela ditutup).
pub fn lepas_jendela() {
    JENDELA_HOOK.with(|h| *h.borrow_mut() = None);
}

/// Kirim permintaan ke lapisan jendela; balikannya default bila tidak ada jendela.
pub fn kirim_jendela(p: JendelaHook) -> JendelaBalas {
    JENDELA_HOOK.with(|h| h.borrow().as_ref().map_or(JendelaBalas::default(), |f| f(p)))
}

/// Apakah ada lapisan jendela yang terpasang (bukan test/CLI).
pub fn ada_jendela() -> bool {
    JENDELA_HOOK.with(|h| h.borrow().is_some())
}

/// Catat tombol papan ketik yang ditekan/dilepas (dipanggil `main_linux.rs`).
pub fn tekan_tombol(vk: u16, turun: bool) {
    TOMBOL_TEKAN.with(|t| {
        let mut t = t.borrow_mut();
        if turun {
            t.insert(vk);
        } else {
            t.remove(&vk);
        }
    });
}

/// Apakah tombol papan ketik itu sedang ditekan.
pub fn tombol_ditekan(vk: u16) -> bool {
    TOMBOL_TEKAN.with(|t| t.borrow().contains(&vk))
}

/// Catat jendela yang memegang fokus (`SetFocus`).
pub fn atur_fokus(h: HWND) {
    FOKUS.with(|f| f.set(h));
}

/// Catat jendela yang aktif (`GetForegroundWindow`).
pub fn atur_depan(h: HWND) {
    DEPAN.with(|f| f.set(h));
}

/// Catat jendela yang menangkap tetikus.
pub fn atur_tangkapan(h: HWND) {
    TANGKAP.with(|t| t.set(h));
}

/// Catat status perbesar jendela utama (`IsZoomed`).
pub fn atur_diperbesar(on: bool) {
    DIPERBESAR.with(|d| d.set(on));
}

/// Teks sebuah jendela tiruan; mendukung satu isian pengganti `{}` bila `isi` ada.
///
/// Teks jendela di Windows bisa memuat isian (`%1`), di sini cukup satu nilai
/// yang diletakkan di semua `{}` — dipakai judul jendela dan kotak kecil.
pub fn set_teks_jendela(h: HWND, teks: &str) {
    let v: Vec<u16> = teks.encode_utf16().collect();
    TEKS.with(|t| {
        t.borrow_mut().insert(h, v);
    });
}

/// Ambil teks jendela tiruan; kosong bila jendela itu tidak punya teks.
pub fn teks_jendela(h: HWND) -> String {
    TEKS.with(|t| {
        let t = t.borrow();
        let v = t.get(&h).map_or(&[][..], Vec::as_slice);
        String::from_utf16_lossy(v)
    })
}

thread_local! {
    /// Rentang teks terseleksi di kotak alamat tiruan (awal, akhir; satuan UTF-16).
    static SELEKSI: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// Rentang teks terseleksi di kotak alamat saat ini.
pub fn seleksi_teks() -> (u32, u32) {
    SELEKSI.with(|s| {
        let (a, b) = s.get();
        (a as u32, b as u32)
    })
}

/// Setel rentang teks terseleksi di kotak alamat (dipanggil `main_linux.rs`).
pub fn atur_seleksi(a: usize, b: usize) {
    SELEKSI.with(|s| s.set((a, b)));
}
