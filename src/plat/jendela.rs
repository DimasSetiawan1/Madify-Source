//! Fungsi jendela bernama Win32 untuk Linux, dikerjakan oleh GTK 3.
//!
//! Kode `app`, `ui`, dan `services` memanggil nama Win32 yang sama di semua OS. Di sini
//! `HWND` adalah penunjuk widget GTK: jendela utama, kotak alamat, daftar saran, menu, dan
//! kotak isian dialog. Semuanya hidup di satu `GtkOverlay`, jadi urutan tumpukan dan fokus
//! diurus satu toolkit dan berlaku sama di X11 maupun Wayland.
//!
//! Koordinat "layar" yang dilihat kode bersama adalah koordinat isi jendela utama: menu dan
//! dialog memang digambar di dalamnya, dan Wayland tidak memberi tahu letak jendela di layar.
//!
//! Tanpa jendela (test, CLI) semua fungsi tidak melakukan apa-apa.
use super::gtk::{self, Kotak, P};
use super::win_compat::*;
use crate::plat::{Point, Rect, Result};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_int;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

/// Widget pokok jendela utama.
#[derive(Clone, Copy)]
pub struct Utama {
    pub jendela: P,
    /// `GtkOverlay` tempat semua anak diletakkan.
    pub papan: P,
    /// Kanvas tempat `App::paint` menggambar.
    pub kanvas: P,
}

/// Anak yang diletakkan di atas kanvas: letaknya dalam piksel, relatif terhadap `induk` bila ada.
#[derive(Clone, Copy, Default)]
struct Anak { r: Rect, induk: usize, isian: bool }

/// Penangan pesan, setara `WndProc`: (pesan, wParam).
type Penangan = fn(u32, usize);

thread_local! {
    static UTAMA: Cell<Option<Utama>> = const { Cell::new(None) };
    static PENANGAN: Cell<Option<Penangan>> = const { Cell::new(None) };
    static ANAK: RefCell<HashMap<usize, Anak>> = RefCell::new(HashMap::new());
    static PEWAKTU: RefCell<HashMap<usize, u32>> = RefCell::new(HashMap::new());
    static TEKAN: Cell<(bool, bool, bool)> = const { Cell::new((false, false, false)) };
    static FOKUS: Cell<HWND> = const { Cell::new(HWND(null_mut())) };
    static DEPAN: Cell<HWND> = const { Cell::new(HWND(null_mut())) };
    static DIPERBESAR: Cell<bool> = const { Cell::new(false) };
    static GAYA: Cell<isize> = const { Cell::new(WS_OVERLAPPEDWINDOW.0 as isize) };
    /// Letak jendela saat tidak diperbesar: (x, y, lebar, tinggi) dalam satuan GTK.
    static BIASA: Cell<Kotak> = const { Cell::new(Kotak { x: 0, y: 0, w: 0, h: 0 }) };
    /// Kanvas harus dilukis ulang oleh `App::paint`, bukan hanya disalin lagi.
    static KOTOR: Cell<bool> = const { Cell::new(true) };
}

/// Ada jendela yang bisa dikabari, dibaca juga dari thread latar.
static ADA: AtomicBool = AtomicBool::new(false);
/// `WM_DRAIN` sudah dijadwalkan; antrean cukup diproses sekali.
static DIJADWAL: AtomicBool = AtomicBool::new(false);
/// Ukuran isi jendela utama (lebar << 32 | tinggi), dalam piksel.
static CLIENT_SIZE: AtomicI64 = AtomicI64::new(0);

/// Di bawah tata letak GTK (110) tetapi di atas lukis ulang (120): kejadian diproses dulu,
/// baru hasilnya digambar.
const PRIORITAS_PESAN: c_int = 112;
/// Di bawah lukis ulang, supaya animasi 15 ms tidak membuat gambar tidak pernah tampil.
const PRIORITAS_PEWAKTU: c_int = 125;

// ---- dipakai lapisan jendela (`main_linux.rs`) dan mesin web ----

pub fn pasang(u: Utama, f: Penangan) {
    UTAMA.set(Some(u));
    PENANGAN.set(Some(f));
    ADA.store(true, Ordering::SeqCst);
}

pub fn utama() -> Option<Utama> {
    UTAMA.get()
}

/// Kirim pesan langsung ke penangan jendela.
pub fn kabari(pesan: u32, wp: usize) {
    if let Some(f) = PENANGAN.get() {
        f(pesan, wp);
    }
}

/// Piksel per satuan GTK (2 pada layar HiDPI).
pub fn skala() -> i32 {
    UTAMA.get().map_or(1, |u| unsafe { gtk::gtk_widget_get_scale_factor(u.jendela) }.max(1))
}

/// Jadikan `w` anak jendela utama, tersembunyi sampai diminta tampil.
pub fn tambah_anak(w: P, induk: HWND, isian: bool) {
    let Some(u) = UTAMA.get() else { return };
    ANAK.with_borrow_mut(|a| a.insert(w as usize, Anak { r: Rect::default(), induk: induk.0 as usize, isian }));
    unsafe {
        gtk::gtk_widget_set_no_show_all(w, 1);
        gtk::gtk_overlay_add_overlay(u.papan, w);
    }
}

pub fn buang_anak(w: P) {
    if ANAK.with_borrow_mut(|a| a.remove(&(w as usize))).is_some() {
        unsafe { gtk::gtk_widget_destroy(w) };
    }
}

pub fn letakkan(w: P, r: Rect) {
    let pindah = ANAK.with_borrow_mut(|a| a.get_mut(&(w as usize)).is_some_and(|a| std::mem::replace(&mut a.r, r) != r));
    if let (true, Some(u)) = (pindah, UTAMA.get()) {
        unsafe { gtk::gtk_widget_queue_resize(u.papan) };
    }
}

/// Ambil dan hapus tanda perlu lukis ulang.
pub fn ambil_kotor() -> bool {
    KOTOR.replace(false)
}

/// Kotak isian (kotak alamat atau isian dialog).
pub fn isian(w: P) -> bool {
    ANAK.with_borrow(|a| a.get(&(w as usize)).is_some_and(|a| a.isian))
}

/// Kotak isian berikutnya di dialog yang sama, untuk tombol Tab.
pub fn isian_lain(w: P) -> Option<HWND> {
    ANAK.with_borrow(|a| {
        let induk = a.get(&(w as usize))?.induk;
        a.iter().find(|(k, v)| **k != w as usize && v.isian && v.induk == induk && induk != 0).map(|(k, _)| HWND(*k as _))
    })
}

pub fn atur_tekan(ctrl: bool, shift: bool, alt: bool) {
    TEKAN.set((ctrl, shift, alt));
}

pub fn atur_depan(h: HWND) {
    DEPAN.set(h);
}

pub fn atur_diperbesar(on: bool) {
    DIPERBESAR.set(on);
}

pub fn atur_letak_biasa(k: Kotak) {
    BIASA.set(k);
}

/// Catat widget yang memegang fokus. Kotak isian yang ditinggalkan dikabari `WM_KILLFOCUS`.
pub fn fokus_berubah(w: P) {
    let baru = match UTAMA.get() {
        Some(u) if w == u.kanvas => HWND(u.jendela),
        _ => HWND(w),
    };
    let lama = FOKUS.replace(baru);
    if lama != baru && isian(lama.0) {
        kabari(WM_KILLFOCUS, lama.0 as usize);
    }
}

/// `get-child-position` milik `GtkOverlay`: letak tiap anak menurut `letakkan`.
pub unsafe extern "C" fn letak_anak(_papan: P, w: P, out: *mut Kotak, _: P) -> c_int {
    let Some((r, isian)) = ANAK.with_borrow(|a| {
        let x = a.get(&(w as usize))?;
        let o = a.get(&x.induk).map_or(Rect::default(), |i| i.r);
        Some((Rect { left: x.r.left + o.left, top: x.r.top + o.top, right: x.r.right + o.left, bottom: x.r.bottom + o.top }, x.isian))
    }) else {
        return 0;
    };
    let (mut min, s) = ([0; 2], skala());
    gtk::gtk_widget_get_preferred_size(w, &mut min, null_mut());
    let mut k = Kotak { x: r.left / s, y: r.top / s, w: ((r.right - r.left) / s).max(1), h: ((r.bottom - r.top) / s).max(1) };
    if isian && k.h < min[1] {
        // Tinggi baris font Linux sedikit berbeda: tetap di tengah pil.
        k.y -= (min[1] - k.h) / 2;
        k.h = min[1];
    }
    *out = k;
    1
}

// ---- pengganti fungsi Win32 ----

/// Kirim pesan ke jendela utama. Boleh dipanggil dari thread mana pun.
pub fn PostMessageW(_h: Option<HWND>, pesan: u32, _wp: WPARAM, _lp: LPARAM) -> BOOL {
    unsafe extern "C" fn sampai(p: P) -> c_int {
        let pesan = p as usize as u32;
        if pesan == WM_APP + 1 {
            DIJADWAL.store(false, Ordering::SeqCst);
        }
        kabari(pesan, 0);
        0
    }
    // `WM_APP + 1` adalah `app::WM_DRAIN`.
    if ADA.load(Ordering::SeqCst) && !(pesan == WM_APP + 1 && DIJADWAL.swap(true, Ordering::SeqCst)) {
        unsafe { gtk::g_idle_add_full(PRIORITAS_PESAN, sampai as P, pesan as usize as P, null_mut()) };
    }
    BOOL::TRUE
}

pub fn SetTimer(_h: Option<HWND>, id: usize, ms: u32, _proc: Option<*const std::ffi::c_void>) -> usize {
    unsafe extern "C" fn detak(id: P) -> c_int {
        kabari(WM_TIMER, id as usize);
        1
    }
    if UTAMA.get().is_some() {
        KillTimer(None, id);
        let n = unsafe { gtk::g_timeout_add_full(PRIORITAS_PEWAKTU, ms, detak as P, id as P, null_mut()) };
        PEWAKTU.with_borrow_mut(|p| p.insert(id, n));
    }
    id
}

pub fn KillTimer(_h: Option<HWND>, id: usize) -> BOOL {
    if let Some(n) = PEWAKTU.with_borrow_mut(|p| p.remove(&id)) {
        unsafe { gtk::g_source_remove(n) };
    }
    BOOL::TRUE
}

/// Buat jendela anak. Di Linux hanya kotak isian (`EDIT`) yang pernah dibuat kode bersama.
pub fn CreateWindowExW(
    _ex: WINDOW_EX_STYLE, _kelas: PCWSTR, _judul: Option<PCWSTR>, _gaya: WINDOW_STYLE,
    x: i32, y: i32, w: i32, h: i32, induk: Option<HWND>, _menu: Option<HMENU>,
    _inst: Option<HINSTANCE>, _param: Option<*mut std::ffi::c_void>,
) -> Result<HWND> {
    if UTAMA.get().is_none() {
        return Err(gagal());
    }
    let e = unsafe {
        let e = gtk::gtk_entry_new();
        gtk::gtk_entry_set_has_frame(e, 0);
        gtk::gtk_entry_set_width_chars(e, 1);
        gtk::gtk_style_context_add_class(gtk::gtk_widget_get_style_context(e), c"madify".as_ptr());
        e
    };
    tambah_anak(e, induk.unwrap_or_default(), true);
    letakkan(e, Rect { left: x, top: y, right: x + w, bottom: y + h });
    unsafe { gtk::gtk_widget_show(e) };
    Ok(HWND(e))
}

pub fn DestroyWindow(h: HWND) -> BOOL {
    match UTAMA.get() {
        Some(u) if h.0 == u.jendela => kabari(WM_DESTROY, 0),
        Some(_) => buang_anak(h.0),
        None => {}
    }
    BOOL::TRUE
}

pub fn ShowWindow(h: HWND, cara: SHOW_WINDOW_CMD) -> BOOL {
    let Some(u) = UTAMA.get().filter(|_| !h.is_invalid()) else { return BOOL::FALSE };
    unsafe {
        if h.0 != u.jendela {
            let tampak = gtk::gtk_widget_get_visible(h.0) != 0;
            let fokus = FOKUS.get();
            gtk::gtk_widget_set_visible(h.0, (cara != SW_HIDE) as c_int);
            // Menu yang ditutup mengembalikan keaktifan ke jendela utama, seperti di Windows.
            if cara == SW_HIDE && tampak && (DEPAN.get() == h || fokus == h) {
                DEPAN.set(HWND(u.jendela));
                SetFocus(Some(HWND(u.jendela)));
                PostMessageW(None, WM_SETFOCUS, WPARAM(0), LPARAM(0));
            }
            return BOOL::TRUE;
        }
        match cara {
            SW_MINIMIZE | SW_SHOWMINIMIZED => gtk::gtk_window_iconify(h.0),
            SW_SHOWMAXIMIZED => gtk::gtk_window_maximize(h.0),
            SW_RESTORE => gtk::gtk_window_unmaximize(h.0),
            _ => gtk::gtk_window_present(h.0),
        }
    }
    BOOL::TRUE
}

pub fn IsWindowVisible(h: HWND) -> BOOL {
    BOOL::from(UTAMA.get().is_some() && !h.is_invalid() && unsafe { gtk::gtk_widget_get_visible(h.0) } != 0)
}

/// Letakkan anak. Jendela utama diatur pengelola jendela, jadi permintaan untuknya diabaikan.
pub fn SetWindowPos(h: HWND, _sisip: Option<HWND>, x: i32, y: i32, w: i32, t: i32, flag: u32) -> BOOL {
    let Some(u) = UTAMA.get().filter(|u| !h.is_invalid() && h.0 != u.jendela) else { return BOOL::TRUE };
    letakkan(h.0, Rect { left: x, top: y, right: x + w, bottom: y + t });
    if flag & SWP_SHOWWINDOW != 0 {
        unsafe {
            gtk::gtk_overlay_reorder_overlay(u.papan, h.0, -1);
            gtk::gtk_widget_show(h.0);
            // Kotak isian dialog tetap di atas dialognya.
            let isi: Vec<usize> = ANAK.with_borrow(|a| a.iter().filter(|x| x.1.induk == h.0 as usize).map(|x| *x.0).collect());
            isi.into_iter().for_each(|i| gtk::gtk_overlay_reorder_overlay(u.papan, i as P, -1));
        }
    }
    BOOL::TRUE
}

pub fn InvalidateRect(h: Option<HWND>, _r: Option<&Rect>, _hapus: bool) -> BOOL {
    if let (Some(u), Some(h)) = (UTAMA.get(), h.filter(|h| !h.is_invalid())) {
        let w = if h.0 == u.jendela { u.kanvas } else { h.0 };
        if w == u.kanvas {
            KOTOR.set(true);
        }
        unsafe { gtk::gtk_widget_queue_draw(w) };
    }
    BOOL::TRUE
}

/// Isi ukuran klien yang akan dilaporkan `GetClientRect` untuk jendela utama.
pub fn set_client_size(w: i32, h: i32) {
    CLIENT_SIZE.store(((w as i64) << 32) | (h as u32 as i64), Ordering::Relaxed);
}

pub fn GetClientRect(h: HWND, r: &mut Rect) -> BOOL {
    let anak = ANAK.with_borrow(|a| a.get(&(h.0 as usize)).map(|a| a.r));
    *r = match anak {
        Some(a) => Rect { left: 0, top: 0, right: a.right - a.left, bottom: a.bottom - a.top },
        None => {
            let n = CLIENT_SIZE.load(Ordering::Relaxed);
            Rect { left: 0, top: 0, right: (n >> 32) as i32, bottom: n as u32 as i32 }
        }
    };
    BOOL::TRUE
}

pub fn GetWindowRect(h: HWND, r: &mut Rect) -> BOOL {
    match ANAK.with_borrow(|a| a.get(&(h.0 as usize)).map(|a| a.r)) {
        Some(a) => {
            *r = a;
            BOOL::TRUE
        }
        None => GetClientRect(h, r),
    }
}

pub fn ScreenToClient(_h: HWND, _p: &mut Point) -> BOOL {
    BOOL::TRUE
}

pub fn ClientToScreen(_h: HWND, _p: &mut Point) -> BOOL {
    BOOL::TRUE
}

/// Ruang menu dan dialog: seluruh isi jendela utama.
pub fn GetMonitorInfoW(_m: HMONITOR, mi: &mut MONITORINFO) -> BOOL {
    GetClientRect(HWND::default(), &mut mi.rcMonitor);
    mi.rcWork = mi.rcMonitor;
    BOOL::TRUE
}

pub fn GetCursorPos(p: &mut Point) -> BOOL {
    *p = Point::default();
    if let Some(u) = UTAMA.get() {
        unsafe {
            let w = gtk::gtk_widget_get_window(u.kanvas);
            let d = gtk::gdk_seat_get_pointer(gtk::gdk_display_get_default_seat(gtk::gdk_display_get_default()));
            if !w.is_null() && !d.is_null() {
                gtk::gdk_window_get_device_position(w, d, &mut p.x, &mut p.y, null_mut());
                (p.x, p.y) = (p.x * skala(), p.y * skala());
            }
        }
    }
    BOOL::TRUE
}

pub fn GetFocus() -> HWND {
    FOKUS.get()
}

pub fn SetFocus(h: Option<HWND>) -> HWND {
    let lama = FOKUS.get();
    if let (Some(u), Some(h)) = (UTAMA.get(), h.filter(|h| !h.is_invalid())) {
        unsafe {
            if isian(h.0) {
                gtk::gtk_widget_show(h.0); // kotak yang tersembunyi tidak bisa menerima fokus
                gtk::gtk_entry_grab_focus_without_selecting(h.0);
            } else {
                gtk::gtk_widget_grab_focus(if h.0 == u.jendela { u.kanvas } else { h.0 });
            }
        }
        fokus_berubah(if h.0 == u.jendela { u.kanvas } else { h.0 });
    }
    lama
}

pub fn GetForegroundWindow() -> HWND {
    DEPAN.get()
}

pub fn SetForegroundWindow(h: HWND) -> BOOL {
    DEPAN.set(h);
    BOOL::TRUE
}

/// Tangkapan tetikus tidak diperlukan: klik di luar menu dicegat lapisan jendela.
pub fn SetCapture(_h: HWND) -> HWND {
    HWND::default()
}

pub fn ReleaseCapture() -> BOOL {
    BOOL::TRUE
}

pub fn IsZoomed(_h: HWND) -> BOOL {
    BOOL::from(DIPERBESAR.get())
}

pub fn GetKeyState(vk: i32) -> i16 {
    let (ctrl, shift, alt) = TEKAN.get();
    let on = match VIRTUAL_KEY(vk as u16) {
        VK_CONTROL => ctrl,
        VK_SHIFT => shift,
        VK_MENU => alt,
        _ => false,
    };
    if on { i16::MIN } else { 0 }
}

pub fn GetWindowLongPtrW(_h: HWND, _idx: i32) -> isize {
    GAYA.get()
}

/// Gaya jendela utama. Melepas bingkainya berarti layar penuh.
pub fn SetWindowLongPtrW(h: HWND, _idx: i32, gaya: isize) -> isize {
    let lama = GAYA.replace(gaya);
    let bingkai = |g: isize| g & WS_OVERLAPPEDWINDOW.0 as isize != 0;
    if UTAMA.get().is_some_and(|u| u.jendela == h.0) && bingkai(lama) != bingkai(gaya) {
        unsafe { if bingkai(gaya) { gtk::gtk_window_unfullscreen(h.0) } else { gtk::gtk_window_fullscreen(h.0) } };
    }
    lama
}

/// Letak jendela untuk disimpan, dalam satuan GTK supaya tidak bergantung skala layar.
pub fn GetWindowPlacement(_h: HWND, wp: &mut WINDOWPLACEMENT) -> Result<()> {
    let k = BIASA.get();
    if k.w == 0 {
        return Err(gagal());
    }
    wp.rcNormalPosition = Rect { left: k.x, top: k.y, right: k.x + k.w, bottom: k.y + k.h };
    wp.showCmd = if DIPERBESAR.get() { SW_SHOWMAXIMIZED.0 } else { SW_SHOWNORMAL.0 } as u32;
    Ok(())
}

/// Keluar dari layar penuh sudah mengembalikan letak jendela, jadi tidak ada yang dipasang lagi.
pub fn SetWindowPlacement(_h: HWND, _wp: &WINDOWPLACEMENT) -> Result<()> {
    Ok(())
}

/// Teks jendela: judul jendela utama atau isi kotak isian.
fn teks(h: HWND) -> String {
    match UTAMA.get() {
        Some(u) if h.0 == u.jendela => unsafe { gtk::teks(gtk::gtk_window_get_title(h.0)) },
        Some(_) if isian(h.0) => unsafe { gtk::teks(gtk::gtk_entry_get_text(h.0)) },
        _ => String::new(),
    }
}

pub fn GetWindowTextW(h: HWND, buf: &mut [u16]) -> i32 {
    let s: Vec<u16> = teks(h).encode_utf16().collect();
    let n = s.len().min(buf.len().saturating_sub(1));
    buf[..n].copy_from_slice(&s[..n]);
    if let Some(x) = buf.get_mut(n) {
        *x = 0;
    }
    n as i32
}

pub fn GetWindowTextLengthW(h: HWND) -> i32 {
    teks(h).encode_utf16().count() as i32
}

pub fn SetWindowTextW(h: HWND, s: impl Into<PCWSTR>) -> BOOL {
    let s = gtk::cstr(&baca_lebar(s.into()));
    match UTAMA.get() {
        Some(u) if h.0 == u.jendela => unsafe { gtk::gtk_window_set_title(h.0, s.as_ptr()) },
        Some(_) if isian(h.0) => unsafe { gtk::gtk_entry_set_text(h.0, s.as_ptr()) },
        _ => {}
    }
    BOOL::TRUE
}

/// Posisi huruf (satuan GTK) untuk posisi UTF-16 (satuan Win32).
fn ke_huruf(s: &str, n: usize) -> i32 {
    let mut u = 0;
    s.chars().take_while(|c| { u += c.len_utf16(); u <= n }).count() as i32
}

fn ke_utf16(s: &str, huruf: i32) -> u32 {
    s.chars().take(huruf.max(0) as usize).map(|c| c.len_utf16() as u32).sum()
}

/// Pesan kotak isian yang dipakai kode bersama; `wp` pada `WM_SETFONT` adalah ukuran piksel.
pub fn SendMessageW(h: HWND, pesan: u32, wp: Option<WPARAM>, lp: Option<LPARAM>) -> LRESULT {
    if !isian(h.0) {
        return 0;
    }
    let (w, l) = (wp.map_or(0, |w| w.0), lp.map_or(0, |l| l.0));
    unsafe {
        match pesan {
            0x00B1 /* EM_SETSEL */ => {
                let s = teks(h);
                let akhir = if l < 0 { -1 } else { ke_huruf(&s, l as usize) };
                gtk::gtk_editable_select_region(h.0, ke_huruf(&s, w), akhir);
            }
            0x00B0 /* EM_GETSEL */ => {
                let (s, mut a, mut b) = (teks(h), 0, 0);
                gtk::gtk_editable_get_selection_bounds(h.0, &mut a, &mut b);
                for (p, v) in [(w as *mut u32, a), (l as *mut u32, b)] {
                    if !p.is_null() {
                        *p = ke_utf16(&s, v);
                    }
                }
            }
            WM_SETTEXT => {
                SetWindowTextW(h, PCWSTR(l as *const u16));
            }
            WM_SETFONT => {
                let a = gtk::pango_attr_list_new();
                gtk::pango_attr_list_insert(a, gtk::pango_attr_size_new_absolute(w as c_int * 1024 / skala()));
                gtk::gtk_entry_set_attributes(h.0, a);
                gtk::pango_attr_list_unref(a);
            }
            _ => {}
        }
    }
    0
}

/// Kotak pesan sistem; tanpa GTK ditulis ke stderr.
pub fn MessageBoxW(_h: Option<HWND>, s: &HSTRING, _judul: PCWSTR, _gaya: u32) -> i32 {
    let Some(u) = UTAMA.get() else {
        eprintln!("{s}");
        return 1;
    };
    unsafe {
        let d = gtk::dialog_pesan(u.jendela, 0, 1, &s.to_string());
        gtk::gtk_dialog_run(d);
        gtk::gtk_widget_destroy(d);
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Posisi seleksi Win32 memakai UTF-16, GTK memakai huruf: emoji membuatnya berbeda.
    #[test]
    fn posisi_utf16_dan_huruf_bolak_balik() {
        let s = "a🌋é.net";
        assert_eq!(ke_huruf(s, 0), 0);
        assert_eq!(ke_huruf(s, 3), 2);
        assert_eq!(ke_utf16(s, 2), 3);
        assert_eq!(ke_huruf(s, 99), s.chars().count() as i32);
        assert_eq!(ke_utf16(s, 99) as usize, s.encode_utf16().count());
    }

    /// Tanpa jendela (test, CLI) tidak satu pun fungsi boleh menyentuh GTK.
    #[test]
    fn tanpa_jendela_tidak_melakukan_apa_pun() {
        let h = HWND(8 as _);
        PostMessageW(Some(h), WM_APP + 2, WPARAM(0), LPARAM(0));
        SetTimer(Some(h), 1, 10, None);
        SetWindowTextW(h, &HSTRING::from("x"));
        SetFocus(Some(h));
        assert_eq!(GetWindowTextLengthW(h), 0);
        assert_eq!(GetFocus(), HWND::default());
        assert!(!IsWindowVisible(h).as_bool());
        assert!(GetWindowPlacement(h, &mut WINDOWPLACEMENT::default()).is_err());
    }
}
