//! Madify: browser ringan untuk Windows. Jendela, tab, dan semua halaman bawaan
//! digambar langsung oleh Rust; WebView2 hanya dinyalakan saat ada situs yang dibuka.
//!
//! Berkas ini adalah lapisan jendela Windows. Modul lain dideklarasikan di
//! `src/main.rs` (akar crate), jadi di sini hanya diimpor — bukan dideklarasikan
//! ulang, supaya tidak terbentuk `crate::win::app` yang terpisah.
use crate::{app, gfx, ipc, lang, services};

use app::{dispatch, drain, key_to_cmd, App, Ev, APP, MAIN, SETTING_TEXT, WM_DRAIN};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use windows::core::{w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("MadifyJendela");
const POPUP: PCWSTR = w!("MadifySaran");
const MENU: PCWSTR = w!("MadifyMenu");
pub const EXTWIN: PCWSTR = w!("MadifyEkstensi");
const COPY_ID: usize = 0x4d414459;

thread_local! {
    /// WndProc asli kotak alamat (EDIT bawaan), digantikan `edit_proc`.
    static EDIT_OLD: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn main() {
    let mut private = false;
    let mut url = None;
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Kendali CLI: proses ini hanya mengirim perintah, tidak membuka jendela.
    if let Some(code) = ipc::run(&argv) {
        std::process::exit(code);
    }
    // Jembatan IPC mati secara bawaan; hanya hidup bila diminta lewat `--ipc`.
    if argv.iter().any(|a| a == "--ipc") {
        std::env::set_var("MADIFY_IPC", "1");
    }
    for a in argv {
        if a == "--private" {
            private = true;
        } else if !a.starts_with("--") {
            url = Some(a);
        }
    }
    let dir = services::store::data_dir();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            fatal(&format!("Folder data tidak bisa dibuat:\n{}\n\n{e}", dir.display()));
            return;
        }
        // Satu jendela biasa per folder data, supaya riwayat tidak saling menimpa.
        let mut h = DefaultHasher::new();
        dir.hash(&mut h);
        let tag = HSTRING::from(format!("Madify-{:016x}", h.finish()));
        if !private {
            let _mutex = CreateMutexW(None, false, &tag); // sengaja dibiarkan hidup sampai proses selesai
            if GetLastError() == ERROR_ALREADY_EXISTS {
                hand_over(&tag, url);
                return;
            }
        }
        if let Err(e) = run(dir, private, url, &tag) {
            fatal(&format!("Madify gagal dibuka.\n\n{e}"));
        }
    }
}

fn fatal(t: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(t), w!("Madify"), MB_OK | MB_ICONERROR) };
}

/// Serahkan alamat ke jendela yang sudah terbuka.
unsafe fn hand_over(tag: &HSTRING, url: Option<String>) {
    let mut after = None;
    while let Ok(hwnd) = FindWindowExW(None, after, CLASS, PCWSTR::null()) {
        after = Some(hwnd);
        if GetPropW(hwnd, tag).is_invalid() {
            continue;
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
        if let Some(u) = &url {
            let c = COPYDATASTRUCT { dwData: COPY_ID, cbData: u.len() as u32, lpData: u.as_ptr() as *mut _ };
            SendMessageW(hwnd, WM_COPYDATA, None, Some(LPARAM(&c as *const _ as isize)));
        }
        return;
    }
}

/// Benar bila Windows memakai mode gelap untuk aplikasi.
pub fn system_dark() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    let _ = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut _ as *mut _),
            Some(&mut n),
        )
    };
    v == 0
}

/// Samakan bingkai jendela dengan tema aplikasi (warna judul: Windows 11 saja).
pub unsafe fn frame_mode(hwnd: HWND, dark: bool, bar: u32) {
    let (on, cap) = (BOOL::from(dark), gfx::cr(bar));
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as *const _, 4);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &cap as *const _ as *const _, 4);
}

unsafe fn run(dir: PathBuf, private: bool, url: Option<String>, tag: &HSTRING) -> windows::core::Result<()> {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    gfx::startup();
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    let base = WNDCLASSW {
        hInstance: inst,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(),
        lpszClassName: CLASS,
        lpfnWndProc: Some(main_proc),
        style: CS_DBLCLKS,
        ..Default::default()
    };
    RegisterClassW(&base);
    RegisterClassW(&WNDCLASSW { lpszClassName: POPUP, lpfnWndProc: Some(popup_proc), style: CS_DROPSHADOW, ..base });
    RegisterClassW(&WNDCLASSW { lpszClassName: MENU, lpfnWndProc: Some(menu_proc), style: CS_DROPSHADOW, ..base });
    RegisterClassW(&WNDCLASSW { lpszClassName: EXTWIN, lpfnWndProc: Some(ext_proc), style: CS_DROPSHADOW, ..base });

    let dpi = GetDpiForSystem() as i32;
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE(0), CLASS, w!("Madify"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT, CW_USEDEFAULT, 1200 * dpi / 96, 780 * dpi / 96, None, None, Some(inst), None,
    )?;
    MAIN.set(hwnd);
    if !private {
        let _ = SetPropW(hwnd, tag, Some(HANDLE(1 as _)));
    }
    let edit = CreateWindowExW(
        WINDOW_EX_STYLE(0), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        0, 0, 10, 10, Some(hwnd), Some(HMENU(1 as _)), Some(inst), None,
    )?;
    // Kotak alamat dilukis di atas gambar jendela sendiri, bukan di atas latarnya sendiri
    // (`WM_CTLCOLOREDIT` + `WM_ERASEBKGND` di `edit_proc`): di beranda tembus, di halaman lain
    // tetap kotak berwarna `field`.
    EDIT_OLD.set(SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as isize));
    let popup = CreateWindowExW(
        WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, POPUP, None, WS_POPUP, 0, 0, 10, 10, Some(hwnd), None, Some(inst), None,
    )?;
    let menu = CreateWindowExW(
        WS_EX_TOOLWINDOW, MENU, None, WS_POPUP, 0, 0, 10, 10, Some(hwnd), None, Some(inst), None,
    )?;
    let round = DWMWCP_ROUND;
    for w in [popup, menu] {
        let _ = DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
    }
    let app = App::new(hwnd, edit, popup, menu, dir, private, GetDpiForWindow(hwnd));
    APP.set(Some(app));
    // Tab harus ada lebih dulu: ShowWindow langsung memicu WM_SIZE.
    APP.with_borrow_mut(|a| a.as_mut().unwrap().start(url));
    let big = APP.with_borrow_mut(|a| a.as_mut().unwrap().saved_place()).is_some_and(|p| {
        let r = RECT { left: p.0, top: p.1, right: p.2, bottom: p.3 };
        // Monitornya bisa saja sudah dicabut: bilah atas harus tetap terjangkau.
        let bar = RECT { bottom: r.top + 40, ..r };
        if r.right - r.left < 200 || r.bottom - r.top < 200 || MonitorFromRect(&bar, MONITOR_DEFAULTTONULL).is_invalid() {
            return false;
        }
        let wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, showCmd: SW_HIDE.0 as u32, rcNormalPosition: r, ..Default::default() };
        let _ = SetWindowPlacement(hwnd, &wp);
        p.4
    });
    // Terapkan WM_NCCALCSIZE: bar judul bawaan hilang, bar tab naik ke atas.
    let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    let _ = ShowWindow(hwnd, if big { SW_SHOWMAXIMIZED } else { SW_SHOWDEFAULT });
    drain();
    SetTimer(Some(hwnd), 1, 5000, None);

    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        if !pre_translate(&m, hwnd, edit) {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    Ok(())
}

/// Hapus satu kata di kiri caret pada kotak EDIT. Bila ada seleksi, hapus seleksinya dulu.
unsafe fn delete_word_left(edit: HWND) {
    let (mut start, mut end) = (0u32, 0u32);
    SendMessageW(
        edit,
        0x00B0 /* EM_GETSEL */,
        Some(WPARAM(&mut start as *mut u32 as usize)),
        Some(LPARAM(&mut end as *mut u32 as isize)),
    );
    let (a, b) = delete_range(start as usize, end as usize);
    let (a, b) = if a == b {
        let len = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let copied = GetWindowTextW(edit, &mut buf) as usize;
        let text = &buf[..copied.min(len)];
        let caret = start.min(end) as usize;
        (word_start(text, caret), caret)
    } else {
        (a, b)
    };
    SendMessageW(edit, 0x00B1 /* EM_SETSEL */, Some(WPARAM(a)), Some(LPARAM(b as isize)));
    // Hapus seleksi dengan pesan standar EDIT; WM_CHAR 0x7F justru tersisip
    // sebagai karakter DELETE dan EM_REPLACESEL membuat kontrol tak bisa diketik.
    SendMessageW(edit, 0x0303 /* WM_CLEAR */, Some(WPARAM(0)), Some(LPARAM(0)));
    // Seleksi dijadikan titik sisip di posisi awal kata yang dihapus, sehingga
    // ketikan berikutnya tidak menimpa teks yang tersisa.
    SendMessageW(edit, 0x00B1 /* EM_SETSEL */, Some(WPARAM(a)), Some(LPARAM(a as isize)));
}

fn delete_range(start: usize, end: usize) -> (usize, usize) {
    (start.min(end), start.max(end))
}

fn is_space(c: u16) -> bool {
    c == 0x20 || (0x09..=0x0d).contains(&c) || c == 0x00a0 || c == 0x3000
}

fn is_word_boundary(c: u16) -> bool {
    is_space(c) || c == b'/' as u16 || c == b'.' as u16
}

fn word_start(text: &[u16], caret: usize) -> usize {
    let mut start = caret.min(text.len());
    // Pemisah di kiri caret ikut dihapus, kalau tidak Ctrl+Backspace macet setelah `/`.
    while start > 0 && is_word_boundary(text[start - 1]) {
        start -= 1;
    }
    while start > 0 && !is_word_boundary(text[start - 1]) {
        start -= 1;
    }
    start
}

#[cfg(test)]
fn word_start_str(text: &str, caret: usize) -> usize {
    word_start(&text.encode_utf16().collect::<Vec<_>>(), caret)
}

/// Pesan EDIT bawaan untuk Ctrl+A/C/V/X/Z: (message, wParam, lParam).
/// `None` bila tombolnya bukan salah satu pintasan kotak alamat.
fn edit_ctrl_msg(vk: u16) -> Option<(u32, WPARAM, LPARAM)> {
    match VIRTUAL_KEY(vk) {
        VK_A => Some((0x00B1 /* EM_SETSEL */, WPARAM(0), LPARAM(-1))),
        VK_C => Some((0x0301 /* WM_COPY */, WPARAM(0), LPARAM(0))),
        VK_V => Some((0x0302 /* WM_PASTE */, WPARAM(0), LPARAM(0))),
        VK_X => Some((0x0300 /* WM_CUT */, WPARAM(0), LPARAM(0))),
        VK_Z => Some((0x0304 /* WM_UNDO */, WPARAM(0), LPARAM(0))),
        _ => None,
    }
}

/// Pintasan keyboard dan tombol khusus kotak alamat. Benar bila pesan sudah ditangani.
unsafe fn pre_translate(m: &MSG, hwnd: HWND, edit: HWND) -> bool {    if m.hwnd != hwnd && m.hwnd != edit {
        return false;
    }
    if m.message == WM_LBUTTONDOWN && m.hwnd == edit && GetFocus() != edit {
        dispatch(Ev::Cmd(app::Cmd::FocusUrl));
        return true;
    }
    if m.message != WM_KEYDOWN && m.message != WM_SYSKEYDOWN {
        return false;
    }
    let vk = m.wParam.0 as u16;
    // Ctrl+Backspace bisa datang saat fokus sudah di kotak alamat, tetapi juga
    // saat pesan keyboard masih diteruskan ke jendela induk. Tangani keduanya
    // agar kebiasaan Ctrl+Backspace tidak meninggalkan seleksi atau fokus.
    if GetKeyState(VK_CONTROL.0 as i32) < 0 && VIRTUAL_KEY(vk) == VK_BACK {
        if m.hwnd == edit || GetFocus() == edit {
            delete_word_left(edit);
            // Fokus tetap di kotak alamat: Ctrl+Backspace tidak boleh memindahkan
            // ketikan berikutnya ke jendela induk atau ke awal teks.
            let _ = SetFocus(Some(edit));
            return true;
        }
    }
    if let Some(c) = key_to_cmd(vk) {
        dispatch(Ev::Cmd(c));
        return true;
    }
    if m.hwnd == edit {
        // EDIT bawaan tidak paham Ctrl+A/C/V/X/Z; teruskan lewat pesan standar.
        if GetKeyState(VK_CONTROL.0 as i32) < 0 {
            let Some((msg, wp, lp)) = edit_ctrl_msg(vk) else { return false };
            SendMessageW(edit, msg, Some(wp), Some(lp));
            return true;
        }
        let ev = match VIRTUAL_KEY(vk) {
            VK_RETURN => Ev::UrlEnter,
            VK_TAB => Ev::UrlTab,
            VK_ESCAPE => Ev::UrlEsc,
            VK_DOWN => Ev::UrlArrow(1),
            VK_UP => Ev::UrlArrow(-1),
            // Panah kanan menerima saran hanya bila akhiran saran masih terseleksi.
            VK_RIGHT => Ev::UrlAccept,
            _ => return false,
        };
        if VIRTUAL_KEY(vk) == VK_RIGHT && crate::app::APP.with(|a| a.borrow().as_ref().map_or(true, |a| !a.has_completion())) {
            return false;
        }
        // Tab hanya ditahan bila ada saran yang bisa diterima; selain itu diteruskan.
        if VIRTUAL_KEY(vk) == VK_TAB && crate::app::APP.with(|a| a.borrow().as_ref().map_or(true, |a| !a.has_completion())) {
            return false;
        }
        dispatch(ev);
        return true;
    }
    false
}

fn xy(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

fn client_xy(hwnd: HWND, l: LPARAM) -> (i32, i32) {
    let (x, y) = xy(l);
    let mut p = POINT { x, y };
    let _ = unsafe { ScreenToClient(hwnd, &mut p) };
    (p.x, p.y)
}

/// Kotak alamat milik Edit bawaan, tetapi di beranda tidak punya latar: latarnya dilukis
/// ulang dari salinan frame utama (`App::backdrop`) supaya pil beranda yang ada di belakangnya
/// terlihat menyatu, lalu teks dan kursor digambar Edit di atasnya.
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let old: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = std::mem::transmute(EDIT_OLD.get());
    if !app::EDIT_CLEAR.get() {
        return CallWindowProcW(Some(old), hwnd, msg, wp, lp);
    }
    match msg {
        // Latar tembus: tidak menghapus apa pun. Pil beranda di belakangnya dibiarkan utuh.
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT | WM_PRINTCLIENT => {
            // Salin potongan frame utama (pil beranda) ke DC kotak ini dulu, baru Edit melukis
            // teks dan kursor di atasnya. Tanpa ini latar kotak jadi hitam/putih polos.
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let mut p = POINT { x: r.left, y: r.top };
            let main = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.hwnd)));
            if let Some(main) = main {
                let _ = ScreenToClient(main, &mut p);
            }
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT { BeginPaint(hwnd, &mut ps) } else { HDC(wp.0 as _) };
            let painted = APP.with(|a| {
                let Ok(a) = a.try_borrow() else { return false };
                let Some(b) = a.as_ref().and_then(|a| a.backdrop.as_ref()) else { return false };
                if p.x < 0 || p.y < 0 || p.x + w > b.w || p.y + h > b.h {
                    return false;
                }
                let src = RECT { left: p.x, top: p.y, right: p.x + w, bottom: p.y + h };
                b.blit_over(dc, &src, 0, 0, 0);
                true
            });
            if msg == WM_PAINT && painted {
                // Jangan teruskan WM_PAINT ke Edit: ia akan BeginPaint lagi dan hanya melukis
                // area yang invalid (sekitar kursor), sisanya teks lama tetap menempel di layar
                // sehingga tampak tertimpa. WM_PRINTCLIENT melukis seluruh kotak ke DC kita.
                let _ = CallWindowProcW(Some(old), hwnd, WM_PRINTCLIENT, WPARAM(dc.0 as _), LPARAM((PRF_CLIENT | PRF_ERASEBKGND) as isize));
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            } else if msg == WM_PAINT {
                let _ = EndPaint(hwnd, &ps);
                CallWindowProcW(Some(old), hwnd, msg, wp, lp)
            } else {
                CallWindowProcW(Some(old), hwnd, msg, wp, lp)
            }
        }
        _ => {
            let r = CallWindowProcW(Some(old), hwnd, msg, wp, lp);
            // Edit bawaan menggambar sendiri perubahannya dengan latar tembus (WM_CTLCOLOREDIT):
            // hanya bagian sekitar kursor yang dilukis ulang, sisa teks lama tidak dihapus
            // sehingga tampak tertimpa saat menyisip di tengah. Minta lukis ulang seluruh kotak
            // supaya `WM_PAINT` di atas menyalin ulang latar pil lalu menggambar semua teks.
            if matches!(msg, WM_CHAR | WM_PASTE | WM_CUT | WM_CLEAR | WM_UNDO | 0x00B1 /* EM_SETSEL */ | 0x00C2 /* EM_REPLACESEL */ | 0x00B7 /* EM_SCROLLCARET */) {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            r
        }
    }
}

/// Tebal bingkai yang tidak terlihat di tepi jendela.
unsafe fn frame_px(hwnd: HWND) -> i32 {
    let d = GetDpiForWindow(hwnd).max(96);
    GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
}

unsafe fn hit_test(hwnd: HWND, lp: LPARAM) -> u32 {
    let (x, y) = client_xy(hwnd, lp);
    let at = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.strip_at(x, y)))).unwrap_or(0);
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    let edge = frame_px(hwnd);
    if at != 0 && y < edge * 2 / 3 && !IsZoomed(hwnd).as_bool() {
        return if x < edge * 2 { HTTOPLEFT } else if x > r.right - edge * 2 { HTTOPRIGHT } else { HTTOP };
    }
    match at {
        1 => HTCAPTION,
        2 => HTMAXBUTTON, // membuat Windows 11 menampilkan pilihan Snap
        _ => HTCLIENT,
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DRAIN => drain(),
        app::WM_SCENE => dispatch(Ev::SceneReady),
        app::WM_LOGIN => dispatch(Ev::LoginDone),
        app::WM_EXT => dispatch(Ev::ExtMsg),
        app::WM_UPDATE => dispatch(Ev::Update),
        WM_KEYDOWN => dispatch(Ev::Key(wp.0 as u16)),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut() {
                    if let Some(a) = a.as_mut() {
                        a.paint(dc);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => {
            let (fg, bg, brush) = app::EDIT_COLORS.get();
            if brush.is_invalid() {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, fg);
            SetBkColor(dc, bg);
            if app::EDIT_CLEAR.get() {
                // Beranda: latar kotak alamat tembus, latarnya sudah digambar pil (`paint_home`).
                // Kursor/selection memakai warna teks balik, kuas kosong supaya latar tidak ditimpa.
                SetBkMode(dc, TRANSPARENT);
                return LRESULT(GetStockObject(NULL_BRUSH).0 as isize);
            }
            return LRESULT(brush.0 as isize);
        }
        WM_COMMAND if lp.0 != 0 => match (wp.0 >> 16) as u32 {
            EN_CHANGE if !SETTING_TEXT.get() => dispatch(Ev::UrlTyped),
            EN_KILLFOCUS => dispatch(Ev::UrlBlur),
            _ => {}
        },
        WM_SIZE => dispatch(Ev::Size(wp.0 as u32 == SIZE_MINIMIZED)),
        WM_MOVE => dispatch(Ev::Moved),
        WM_SETFOCUS => dispatch(Ev::Focus),
        WM_TIMER => dispatch(match wp.0 {
            2 => Ev::Anim,
            3 => Ev::DlTick,
            4 => Ev::Peek,
            _ => Ev::Tick,
        }),
        WM_SETTINGCHANGE => dispatch(Ev::Theme),
        WM_NCCALCSIZE if wp.0 != 0 => {
            // Bingkai kiri, kanan, dan bawah tetap milik Windows; bagian atas dipakai bar tab.
            let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
            let top = p.rgrc[0].top;
            let r = DefWindowProcW(hwnd, msg, wp, lp);
            let framed = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
            p.rgrc[0].top = top + if framed && IsZoomed(hwnd).as_bool() { frame_px(hwnd) } else { 0 };
            return r;
        }
        WM_NCHITTEST => {
            let r = DefWindowProcW(hwnd, msg, wp, lp);
            return if r.0 as u32 == HTCLIENT { LRESULT(hit_test(hwnd, lp) as isize) } else { r };
        }
        WM_NCMOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut t);
            let (x, y) = client_xy(hwnd, lp);
            dispatch(Ev::MouseMove(x, y, false));
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_NCMOUSELEAVE => {
            dispatch(Ev::MouseLeave);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wp.0 as u32 == HTMAXBUTTON => {
            let (x, y) = client_xy(hwnd, lp);
            dispatch(Ev::MouseDown(x, y, 0));
        }
        WM_NCLBUTTONUP if wp.0 as u32 == HTMAXBUTTON => {
            let (x, y) = client_xy(hwnd, lp);
            dispatch(Ev::MouseUp(x, y));
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(hwnd);
            let (x, y) = xy(lp);
            dispatch(Ev::MouseDown(x, y, 0));
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let (x, y) = xy(lp);
            dispatch(Ev::MouseUp(x, y));
        }
        WM_MBUTTONDOWN => {
            let (x, y) = xy(lp);
            dispatch(Ev::MouseDown(x, y, 1));
        }
        WM_RBUTTONUP => {
            let (x, y) = xy(lp);
            dispatch(Ev::MouseDown(x, y, 2));
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut t);
            let (x, y) = xy(lp);
            dispatch(Ev::MouseMove(x, y, wp.0 & 1 != 0));
        }
        WM_MOUSELEAVE => dispatch(Ev::MouseLeave),
        WM_MOUSEWHEEL => dispatch(Ev::Wheel((wp.0 >> 16) as i16 as i32)),
        WM_XBUTTONUP => {
            dispatch(Ev::Cmd(if (wp.0 >> 16) & 1 != 0 { app::Cmd::Back } else { app::Cmd::Forward }));
            return LRESULT(1);
        }
        WM_DPICHANGED => {
            let r = *(lp.0 as *const RECT);
            dispatch(Ev::Dpi(wp.0 as u32 & 0xffff));
            let _ = SetWindowPos(
                hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        WM_GETMINMAXINFO => {
            let d = GetDpiForWindow(hwnd).max(96) as i32;
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 480 * d / 96, y: 360 * d / 96 };
        }
        WM_COPYDATA => {
            let c = &*(lp.0 as *const COPYDATASTRUCT);
            if c.dwData == COPY_ID && !c.lpData.is_null() && c.cbData < 8192 {
                let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                app::post(Ev::Go(String::from_utf8_lossy(b).into_owned()));
            } else if c.dwData == app::ipc::COPY_IPC && !c.lpData.is_null() && c.cbData < 8192 {
                if app::ipc::allowed() {
                    let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    app::ipc::handle(&String::from_utf8_lossy(b));
                }
            }
            return LRESULT(1);
        }
        WM_ENDSESSION => dispatch(Ev::Save),
        WM_CLOSE => dispatch(Ev::Cmd(app::Cmd::Quit)),
        WM_DESTROY => {
            let app = APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.take()));
            drop(app);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            APP.with(|a| {
                if let Ok(a) = a.try_borrow() {
                    if let Some(a) = a.as_ref() {
                        a.paint_suggest(dc);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            dispatch(Ev::SuggestClick(xy(lp).1));
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Jendela menu dan dialog buatan sendiri.
unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            APP.with(|a| {
                if let Ok(a) = a.try_borrow() {
                    if let Some(a) = a.as_ref() {
                        a.paint_pop(dc);
                    }
                }
            });
            let _ = EndPaint(hwnd, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            dispatch(Ev::PopMove(x, y));
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            dispatch(Ev::PopClick(x, y));
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            // Dengan tangkapan tetikus, klik di luar menu menutupnya (seperti menu asli Windows).
            let (x, y) = xy(lp);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            if x < 0 || y < 0 || x >= rc.right || y >= rc.bottom {
                dispatch(Ev::PopKey(VK_ESCAPE.0));
            }
        }
        WM_CAPTURECHANGED => dispatch(Ev::PopKey(VK_ESCAPE.0)),
        WM_KEYDOWN => dispatch(Ev::PopKey(wp.0 as u16)),
        WM_ACTIVATE if wp.0 & 0xffff == 0 => dispatch(Ev::PopBlur),
        WM_CLOSE => dispatch(Ev::PopKey(VK_ESCAPE.0)),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Jendela kecil ekstensi: isinya milik mesin web, dan tertutup saat ditinggalkan.
unsafe extern "system" fn ext_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_ACTIVATE && wp.0 & 0xffff == 0 || msg == WM_CLOSE {
        app::post(Ev::Ext(app::ExtEv::Blur(hwnd.0 as isize)));
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Dialog pilih gambar untuk wallpaper.
pub fn pick_image(owner: HWND) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let title = HSTRING::from(lang::tr("Pilih wallpaper"));
    let filter: Vec<u16> = "JPG, PNG, BMP\0*.jpg;*.jpeg;*.png;*.bmp\0\0".encode_utf16().collect();
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut o) }.as_bool() {
        return None;
    }
    let n = buf.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&buf[..n]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awal_kata_ctrl_backspace_dalam_utf16() {
        assert_eq!(delete_range(4, 9), (4, 9));
        assert_eq!(delete_range(9, 4), (4, 9));
        assert_eq!(delete_range(4, 4), (4, 4));
        assert_eq!(word_start_str("", 0), 0);
        assert_eq!(word_start_str("kata   ", 7), 0);

        let url = "https://contoh.test/a.b";
        assert_eq!(word_start_str(url, url.encode_utf16().count()), url.encode_utf16().count() - 1);

        assert_eq!(word_start_str("https://a.test/", 15), 10);

        let text = "awal 🌋é";
        let caret = text.encode_utf16().count();
        let expected = "awal ".encode_utf16().count();
        assert_eq!(word_start_str(text, caret), expected);
    }

    /// C9: pintasan Ctrl di kotak alamat dilanjutkan ke pesan EDIT standar.
    #[test]
    fn pintasan_ctrl_kotak_alamat() {
        assert_eq!(edit_ctrl_msg(VK_A.0), Some((0x00B1, WPARAM(0), LPARAM(-1))));
        assert_eq!(edit_ctrl_msg(VK_C.0), Some((0x0301, WPARAM(0), LPARAM(0))));
        assert_eq!(edit_ctrl_msg(VK_V.0), Some((0x0302, WPARAM(0), LPARAM(0))));
        assert_eq!(edit_ctrl_msg(VK_X.0), Some((0x0300, WPARAM(0), LPARAM(0))));
        assert_eq!(edit_ctrl_msg(VK_Z.0), Some((0x0304, WPARAM(0), LPARAM(0))));
        // Tombol lain tidak ditangani: biarkan EDIT yang mengurus (mengetik, panah, dsb).
        assert!(edit_ctrl_msg(VK_B.0).is_none());
        assert!(edit_ctrl_msg(VK_RETURN.0).is_none());
    }
}
