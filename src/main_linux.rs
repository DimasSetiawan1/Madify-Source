//! Lapisan jendela Linux (L9) di atas GTK 3 milik sistem.
//!
//! Alurnya sama dengan `main_win.rs`: kejadian jendela diterjemahkan ke `Ev` (sebagian lewat
//! `linux_win`), antrean diproses `app::drain`, lalu `App::paint` menggambar ke `Surface` yang
//! disalin ke kanvas. Fungsi bernama Win32 yang dipanggil kode bersama ada di `plat/jendela.rs`.
//!
//! Satu jendela tanpa bilah judul berisi satu `GtkOverlay`. Anak paling bawah adalah kanvas,
//! di atasnya halaman web, kotak alamat, daftar saran, dan menu.
use crate::app::{self, dispatch, drain, post, App, Ev, APP, MAIN, SETTING_TEXT};
use crate::gfx::Surface;
use crate::lang::{tr, trf};
use crate::linux_win::{ke_ev, vk_dari_keyval, Jendela};
use crate::plat::gtk::{self, Isi, Kotak, P};
use crate::plat::jendela::{self, Utama};
use crate::plat::win::*;
use crate::plat::Rect;
use crate::services::store;
use crate::ui::tokens::R_XL;
use std::cell::{Cell, RefCell};
use std::ffi::{c_int, CStr};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::ptr::null_mut;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const GDK_2BUTTON_PRESS: c_int = 5;
const GDK_3BUTTON_PRESS: c_int = 6;
/// Gerak tetikus, tombol tekan/lepas, keluar-masuk, dan roda (biasa dan halus).
const KEJADIAN: c_int = 1 << 2 | 1 << 8 | 1 << 9 | 1 << 12 | 1 << 13 | 1 << 21 | 1 << 23;

#[path = "linux_cari.rs"]
mod cari;

thread_local! {
    static EDIT: Cell<HWND> = const { Cell::new(HWND(null_mut())) };
    static POPUP: Cell<HWND> = const { Cell::new(HWND(null_mut())) };
    static MENU: Cell<HWND> = const { Cell::new(HWND(null_mut())) };
    static BINGKAI: RefCell<Option<Surface>> = const { RefCell::new(None) };
    static GAYA_CSS: Cell<P> = const { Cell::new(null_mut()) };
    /// Tekanan di bilah kosong yang bisa menjadi geser jendela: titik layar dan tombolnya.
    static GESER: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    /// Sisa gulir halus yang belum genap satu piksel.
    static GULIR: Cell<f64> = const { Cell::new(0.0) };
    static KECIL: Cell<bool> = const { Cell::new(false) };
}

/// Alamat dan perintah dari proses Madify lain, menunggu dibaca thread UI.
static KIRIMAN: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Ada kiriman di `KIRIMAN`.
const WM_KIRIMAN: u32 = WM_APP + 40;

// ---- pesan ----

/// Setara `main_proc`: pesan dari pewaktu, thread latar, dan kode bersama.
fn proses(pesan: u32, wp: usize) {
    match pesan {
        app::WM_DRAIN => drain(),
        app::WM_SCENE => dispatch(Ev::SceneReady),
        app::WM_LOGIN => dispatch(Ev::LoginDone),
        app::WM_EXT => dispatch(Ev::ExtMsg),
        app::WM_UPDATE => dispatch(Ev::Update),
        WM_KIRIMAN => terima_kiriman(),
        WM_TIMER => kirim(Jendela::Timer { id: wp }),
        WM_SETFOCUS => dispatch(Ev::Focus),
        WM_KILLFOCUS if wp == EDIT.get().0 as usize => post(Ev::UrlBlur),
        WM_DESTROY => {
            // Dilepas dulu: halaman web harus tertutup selagi jendelanya masih ada.
            let app = APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.take()));
            drop(app);
            unsafe {
                gtk::gtk_clipboard_store(papan_klip());
                gtk::gtk_main_quit();
            }
        }
        _ => {}
    }
}

fn kirim(j: Jendela) {
    if let Some(ev) = ke_ev(j) {
        dispatch(ev);
    }
}

fn dengan_app<T>(f: impl FnOnce(&App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(f)))
}

fn terima_kiriman() {
    for s in std::mem::take(&mut *KIRIMAN.lock().unwrap_or_else(|e| e.into_inner())) {
        match s.split_at_checked(1) {
            Some(("C", isi)) if app::ipc::allowed() => app::ipc::handle(isi),
            Some(("G", url)) => {
                unsafe { gtk::gtk_window_present(MAIN.get().0) };
                if !url.is_empty() {
                    dispatch(Ev::Go(url.into()));
                }
            }
            _ => {}
        }
    }
}

// ---- gambar ----

/// Gambar bitmap ke konteks Cairo widget, dengan skala layar.
unsafe fn tampilkan(c: P, s: &Surface) {
    let g = gtk::cairo_image_surface_create_for_data(s.pixels().as_ptr() as *mut u8, 1 /* RGB24 */, s.w, s.h, s.w * 4);
    let k = jendela::skala() as f64;
    gtk::cairo_surface_set_device_scale(g, k, k);
    gtk::cairo_set_source_surface(c, g, 0.0, 0.0);
    gtk::cairo_paint(c);
    gtk::cairo_surface_destroy(g);
}

unsafe extern "C" fn lukis_kanvas(_: P, c: P, _: P) -> c_int {
    let mut r = Rect::default();
    GetClientRect(MAIN.get(), &mut r);
    if r.right <= 0 || r.bottom <= 0 {
        return 1;
    }
    BINGKAI.with_borrow_mut(|b| {
        let ganti = b.as_ref().is_none_or(|s| s.w != r.right || s.h != r.bottom);
        if ganti {
            *b = Some(Surface::new(null_mut(), r.right, r.bottom));
        }
        let Some(s) = b else { return };
        // Kursor ketik yang berkedip ikut meminta gambar ulang; isinya cukup disalin lagi.
        if jendela::ambil_kotor() || ganti {
            APP.with(|a| {
                if let Some(a) = a.try_borrow_mut().ok().as_mut().and_then(|a| a.as_mut()) {
                    a.paint(s.dc);
                }
            });
        }
        tampilkan(c, s);
    });
    1
}

/// Daftar saran dan menu: permukaan kecil bersudut bulat di atas halaman.
unsafe extern "C" fn lukis_anak(w: P, c: P, _: P) -> c_int {
    let h = HWND(w);
    let mut r = Rect::default();
    GetClientRect(h, &mut r);
    dengan_app(|a| {
        let s = Surface::new(null_mut(), r.right, r.bottom);
        if h == MENU.get() { a.paint_pop(s.dc) } else { a.paint_suggest(s.dc) }
        let k = jendela::skala() as f64;
        let (w, t, q) = (s.w as f64 / k, s.h as f64 / k, a.s(R_XL) as f64 / k);
        let seperempat = std::f64::consts::FRAC_PI_2;
        for (i, (x, y)) in [(w - q, q), (w - q, t - q), (q, t - q), (q, q)].into_iter().enumerate() {
            gtk::cairo_arc(c, x, y, q, (i as f64 - 1.0) * seperempat, i as f64 * seperempat);
        }
        gtk::cairo_clip(c);
        tampilkan(c, &s);
    });
    1
}

// ---- jendela ----

unsafe extern "C" fn ukuran_berubah(_: P, r: *const Kotak, _: P) {
    let s = jendela::skala();
    let (w, h) = ((*r).w * s, (*r).h * s);
    let mut lama = Rect::default();
    GetClientRect(MAIN.get(), &mut lama);
    if (w, h) != (lama.right, lama.bottom) {
        set_client_size(w, h);
        // Ditunda: mengubah letak anak di tengah penataan GTK akan diabaikan.
        if let Some(ev) = ke_ev(Jendela::Ukuran { lebar: w, tinggi: h, min: KECIL.get() }) {
            post(ev);
        }
    }
}

unsafe extern "C" fn letak_berubah(w: P, _: P, _: P) -> c_int {
    const BUKAN_BIASA: u32 = 1 << 1 | 1 << 2 | 1 << 4; // diperkecil, diperbesar, layar penuh
    let g = gtk::gtk_widget_get_window(w);
    if !g.is_null() && gtk::gdk_window_get_state(g) & BUKAN_BIASA == 0 {
        let mut k = Kotak::default();
        gtk::gtk_window_get_position(w, &mut k.x, &mut k.y);
        gtk::gtk_window_get_size(w, &mut k.w, &mut k.h);
        jendela::atur_letak_biasa(k);
    }
    0
}

unsafe extern "C" fn keadaan_berubah(w: P, _: P, _: P) -> c_int {
    let n = gtk::gdk_window_get_state(gtk::gtk_widget_get_window(w));
    jendela::atur_diperbesar(n & 1 << 2 != 0);
    let kecil = n & 1 << 1 != 0;
    if KECIL.replace(kecil) != kecil {
        post(Ev::Size(kecil));
    }
    InvalidateRect(Some(MAIN.get()), None, false);
    0
}

unsafe extern "C" fn diminta_tutup(_: P, _: P, _: P) -> c_int {
    kirim(Jendela::Tutup);
    1
}

unsafe extern "C" fn jendela_aktif(w: P, _: P, _: P) -> c_int {
    jendela::atur_depan(if dengan_app(|a| a.pop.is_some()) == Some(true) { MENU.get() } else { MAIN.get() });
    let f = gtk::gtk_window_get_focus(w);
    jendela::fokus_berubah(f);
    if !jendela::isian(f) {
        post(Ev::Focus);
    }
    0
}

unsafe extern "C" fn jendela_ditinggal(_: P, _: P, _: P) -> c_int {
    jendela::atur_tekan(false, false, false);
    jendela::atur_depan(HWND::default());
    jendela::fokus_berubah(null_mut());
    post(Ev::PopBlur);
    0
}

unsafe extern "C" fn fokus_pindah(w: P, f: P, _: P) {
    if gtk::gtk_window_is_active(w) != 0 || !f.is_null() {
        jendela::fokus_berubah(f);
    }
}

unsafe extern "C" fn skala_berubah(_: P, _: P, _: P) {
    if let Some(ev) = ke_ev(Jendela::Dpi { dpi: dpi() }) {
        post(ev);
    }
}

/// DPI gabungan: skala layar kali pengaturan ukuran huruf desktop.
fn dpi() -> u32 {
    let huruf = unsafe { gtk::gdk_screen_get_resolution(gtk::gdk_screen_get_default()) };
    let huruf = if huruf > 0.0 { huruf } else { 96.0 };
    (huruf * jendela::skala() as f64).round().clamp(96.0, 480.0) as u32
}

// ---- tetikus ----

/// Titik kejadian dalam piksel kanvas.
unsafe fn titik(e: P) -> (i32, i32) {
    let (mut x, mut y) = (0.0, 0.0);
    gtk::gdk_event_get_coords(e, &mut x, &mut y);
    let s = jendela::skala() as f64;
    ((x * s).floor() as i32, (y * s).floor() as i32)
}

unsafe fn catat_tekan(e: P) -> u32 {
    let mut m = 0;
    gtk::gdk_event_get_state(e, &mut m);
    jendela::atur_tekan(m & 1 << 2 != 0, m & 1 != 0, m & 1 << 3 != 0);
    m
}

unsafe fn tombol(e: P) -> u32 {
    let mut b = 0;
    gtk::gdk_event_get_button(e, &mut b);
    b
}

/// Klik di luar menu menutupnya dan tidak diteruskan, seperti menu asli.
fn tutup_menu() -> bool {
    let buka = dengan_app(|a| a.pop.is_some()) == Some(true);
    if buka {
        dispatch(Ev::PopKey(VK_ESCAPE.0));
    }
    buka
}

unsafe extern "C" fn tekan(_: P, e: P, _: P) -> c_int {
    catat_tekan(e);
    let (x, y) = titik(e);
    let (b, jenis) = (tombol(e), gtk::gdk_event_get_event_type(e));
    if tutup_menu() {
        return 1;
    }
    // GDK mengirim tekanan biasa sebelum kejadian klik ganda, jadi yang ganda hanya untuk bilah.
    let ganda = jenis == GDK_2BUTTON_PRESS || jenis == GDK_3BUTTON_PRESS;
    let bilah = dengan_app(|a| a.strip_at(x, y)) == Some(1);
    match b {
        1 if bilah => {
            if ganda {
                GESER.set(None);
                ShowWindow(MAIN.get(), if IsZoomed(MAIN.get()).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
            } else {
                let (mut rx, mut ry) = (0.0, 0.0);
                gtk::gdk_event_get_root_coords(e, &mut rx, &mut ry);
                GESER.set(Some((rx, ry)));
            }
        }
        _ if ganda => {}
        1 => {
            // Klik pada kanvas mengambil fokus dari halaman web dan kotak isian.
            if jendela::isian(GetFocus().0) {
                SetFocus(Some(MAIN.get()));
            }
            kirim(Jendela::Klik { x, y, tombol: 0 });
        }
        2 => kirim(Jendela::Klik { x, y, tombol: 1 }),
        _ => {}
    }
    1
}

unsafe extern "C" fn lepas(_: P, e: P, _: P) -> c_int {
    catat_tekan(e);
    let (x, y) = titik(e);
    match tombol(e) {
        1 if GESER.take().is_none() => kirim(Jendela::Lepas { x, y }),
        3 => kirim(Jendela::Klik { x, y, tombol: 2 }),
        8 => dispatch(Ev::Cmd(app::Cmd::Back)),
        9 => dispatch(Ev::Cmd(app::Cmd::Forward)),
        _ => {}
    }
    1
}

unsafe extern "C" fn gerak(w: P, e: P, _: P) -> c_int {
    let kiri = catat_tekan(e) & 1 << 8 != 0;
    if let Some((ax, ay)) = GESER.get() {
        let (mut x, mut y) = (0.0, 0.0);
        gtk::gdk_event_get_root_coords(e, &mut x, &mut y);
        if !kiri {
            GESER.set(None);
        } else if (x - ax).abs().max((y - ay).abs()) > 4.0 {
            GESER.set(None);
            gtk::gtk_window_begin_move_drag(gtk::gtk_widget_get_toplevel(w), 1, x as c_int, y as c_int, gtk::gdk_event_get_time(e));
        }
        return 1;
    }
    let (x, y) = titik(e);
    kirim(Jendela::Kursor { x, y, tekan: kiri });
    1
}

unsafe extern "C" fn keluar(_: P, _: P, _: P) -> c_int {
    kirim(Jendela::KursorKeluar);
    1
}

unsafe extern "C" fn roda(_: P, e: P, _: P) -> c_int {
    catat_tekan(e);
    let (mut arah, mut dx, mut dy) = (4, 0.0, 0.0);
    let naik = if gtk::gdk_event_get_scroll_deltas(e, &mut dx, &mut dy) != 0 {
        -dy
    } else {
        gtk::gdk_event_get_scroll_direction(e, &mut arah);
        match arah { 0 => 1.0, 1 => -1.0, _ => 0.0 }
    };
    let n = GULIR.get() + naik * 120.0;
    GULIR.set(n.fract());
    if n.trunc() != 0.0 && dengan_app(|a| a.pop.is_some()) != Some(true) {
        kirim(Jendela::Roda { delta: n.trunc() as i32 });
    }
    1
}

unsafe extern "C" fn tekan_saran(_: P, e: P, _: P) -> c_int {
    if tombol(e) == 1 {
        dispatch(Ev::SuggestClick(titik(e).1));
    }
    1
}

unsafe extern "C" fn gerak_menu(_: P, e: P, _: P) -> c_int {
    let (x, y) = titik(e);
    dispatch(Ev::PopMove(x, y));
    1
}

unsafe extern "C" fn lepas_menu(_: P, e: P, _: P) -> c_int {
    if tombol(e) == 1 {
        let (x, y) = titik(e);
        dispatch(Ev::PopClick(x, y));
    }
    1
}

/// Kejadian yang tidak boleh tembus ke kanvas di bawah menu.
unsafe extern "C" fn telan(_: P, _: P, _: P) -> c_int {
    1
}

/// Tombol tetikus di atas halaman web: tutup menu, atau mundur/maju.
pub unsafe extern "C" fn tekan_halaman(_: P, e: P, _: P) -> c_int {
    catat_tekan(e);
    if tutup_menu() {
        return 1;
    }
    match tombol(e) {
        8 => dispatch(Ev::Cmd(app::Cmd::Back)),
        9 => dispatch(Ev::Cmd(app::Cmd::Forward)),
        _ => return 0,
    }
    1
}

// ---- papan ketik ----

unsafe extern "C" fn tombol_ditekan(w: P, e: P, _: P) -> c_int {
    catat_tekan(e);
    let mut k = 0;
    gtk::gdk_event_get_keyval(e, &mut k);
    let Some(vk) = vk_dari_keyval(k) else { return 0 };
    let kode = VIRTUAL_KEY(vk);
    let fokus = HWND(gtk::gtk_window_get_focus(w));
    if dengan_app(|a| a.pop.is_some()) == Some(true) {
        if jendela::isian(fokus.0) && !matches!(kode, VK_ESCAPE | VK_RETURN) {
            if kode == VK_TAB {
                if let Some(h) = jendela::isian_lain(fokus.0) {
                    SetFocus(Some(h));
                }
                return 1;
            }
            return 0;
        }
        dispatch(Ev::PopKey(vk));
        return 1;
    }
    let edit = fokus == EDIT.get();
    let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
    if edit && ctrl && kode == VK_BACK {
        hapus_kata(fokus.0);
        return 1;
    }
    // Cetak dan cari ditangani WebView2 sendiri di Windows.
    let halaman = dengan_app(|a| {
        let t = &a.tabs[a.active];
        t.view.as_ref().filter(|_| t.page == app::Page::Web).map(|v| v.widget())
    }).flatten();
    if let (Some(w), true, false) = (halaman, ctrl, GetKeyState(VK_MENU.0 as i32) < 0) {
        let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
        match vk {
            0x46 /* F */ if !shift => cari::buka(w),
            0x47 /* G */ => cari::lanjut(shift),
            0x50 /* P */ if !shift => dispatch(Ev::Cmd(app::Cmd::Print)),
            _ => return tombol_umum(fokus, kode, vk, ctrl),
        }
        return 1;
    }
    tombol_umum(fokus, kode, vk, ctrl)
}

/// Pintasan bersama, lalu tombol khusus kotak alamat.
unsafe fn tombol_umum(fokus: HWND, kode: VIRTUAL_KEY, vk: u16, ctrl: bool) -> c_int {
    let edit = fokus == EDIT.get();
    if let Some(c) = app::key_to_cmd(vk) {
        dispatch(Ev::Cmd(c));
        return 1;
    }
    if edit {
        if ctrl {
            return 0;
        }
        // Tab dan panah kanan hanya menerima saran yang akhirannya masih terseleksi.
        let saran = dengan_app(|a| a.has_completion()) == Some(true);
        dispatch(match kode {
            VK_RETURN => Ev::UrlEnter,
            VK_ESCAPE => Ev::UrlEsc,
            VK_DOWN => Ev::UrlArrow(1),
            VK_UP => Ev::UrlArrow(-1),
            VK_TAB if saran => Ev::UrlTab,
            VK_RIGHT if saran => Ev::UrlAccept,
            VK_TAB => return 1,
            _ => return 0,
        });
        return 1;
    }
    if GetFocus() == MAIN.get() {
        kirim(Jendela::Tombol { vk });
        return 1;
    }
    0
}

/// Ctrl+Backspace: hapus seleksi, atau satu kata di kiri kursor.
unsafe fn hapus_kata(e: P) {
    let (mut a, mut b) = (0, 0);
    if gtk::gtk_editable_get_selection_bounds(e, &mut a, &mut b) == 0 {
        b = gtk::gtk_editable_get_position(e);
        let s: Vec<char> = gtk::teks(gtk::gtk_entry_get_text(e)).chars().collect();
        a = crate::linux_win::awal_kata(&s, b as usize) as i32;
    }
    gtk::gtk_editable_delete_text(e, a, b);
}

unsafe extern "C" fn alamat_berubah(_: P, _: P) {
    if !SETTING_TEXT.get() {
        // Ditunda: GTK baru memindahkan kursor setelah kejadian ini selesai.
        post(Ev::UrlTyped);
    }
}

unsafe extern "C" fn tekan_alamat(_: P, _: P, _: P) -> c_int {
    if tutup_menu() {
        return 1;
    }
    if GetFocus() != EDIT.get() {
        dispatch(Ev::Cmd(app::Cmd::FocusUrl));
        return 1;
    }
    0
}

// ---- tema ----

fn cinnamon() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("Cinnamon"))
}

/// Kunci `GSettings` desktop ini, bila skema dan kuncinya ada.
unsafe fn setelan(kunci: &CStr) -> Option<(P, String)> {
    let daftar = [c"org.cinnamon.desktop.interface", c"org.gnome.desktop.interface"];
    for id in &daftar[if cinnamon() { 0 } else { 1 }..] {
        let sumber = gtk::g_settings_schema_source_get_default();
        if sumber.is_null() {
            return None;
        }
        let skema = gtk::g_settings_schema_source_lookup(sumber, id.as_ptr(), 1);
        if skema.is_null() {
            continue;
        }
        let ada = gtk::g_settings_schema_has_key(skema, kunci.as_ptr()) != 0;
        gtk::g_settings_schema_unref(skema);
        if ada {
            let s = gtk::g_settings_new(id.as_ptr());
            let v = gtk::ambil_teks(gtk::g_settings_get_string(s, kunci.as_ptr()));
            return Some((s, v));
        }
    }
    None
}

/// Tema gelap bawaan sistem. Nama tema didahulukan: Cinnamon tidak punya `color-scheme` sendiri.
pub fn system_dark() -> bool {
    if jendela::utama().is_none() {
        return true;
    }
    let gelap = |k: &CStr| unsafe {
        setelan(k).is_some_and(|(s, v)| {
            gtk::g_object_unref(s);
            v.to_ascii_lowercase().contains("dark")
        })
    };
    gelap(c"gtk-theme") || !cinnamon() && gelap(c"color-scheme")
}

unsafe extern "C" fn tema_berubah(_: P, _: P, _: P) {
    post(Ev::Theme);
}

/// Warna kotak isian dan tema halaman web mengikuti tema Madify.
pub fn frame_mode(_hwnd: HWND, dark: bool, bar: u32) {
    if jendela::utama().is_none() {
        return;
    }
    let (fg, bg, _) = app::EDIT_COLORS.get();
    let aksen = app::colors(0, dark).accent;
    let css = format!(
        "window.madify, window.madify > * {{ background-color: #{bar:06x}; }}
         window.madify overlay, window.madify > widget {{ background: none; }}
         window.madify decoration {{ border-radius: 0; background-color: #{bar:06x}; }}
         entry.madify {{ background: none; border: none; box-shadow: none; outline: none; padding: 0; margin: 0;
            min-height: 0; color: #{0:06x}; caret-color: #{0:06x}; font-family: \"Segoe UI\", Inter, \"Noto Sans\", Ubuntu, sans-serif; }}
         entry.madify.dialog {{ background-color: #{1:06x}; border-radius: 6px; padding: 0 8px; }}
         .madify-cari {{ background-color: #{1:06x}; color: #{0:06x}; border: 1px solid alpha(#{0:06x}, 0.25);
            border-radius: 8px; padding: 6px; }}
         .madify-cari label {{ padding: 0 6px; }}
         entry.madify selection {{ background-color: #{aksen:06x}; color: #ffffff; }}",
        fg.0 & 0xff_ffff, bg.0 & 0xff_ffff,
    );
    unsafe {
        if GAYA_CSS.get().is_null() {
            let p = gtk::gtk_css_provider_new();
            gtk::gtk_style_context_add_provider_for_screen(gtk::gdk_screen_get_default(), p, 800);
            GAYA_CSS.set(p);
        }
        let mut e = null_mut();
        gtk::gtk_css_provider_load_from_data(GAYA_CSS.get(), gtk::cstr(&css).as_ptr(), -1, &mut e);
        let (_, _, pesan) = gtk::ambil_galat(e);
        debug_assert!(pesan.is_empty(), "CSS: {pesan}");
        let s = gtk::gtk_settings_get_default();
        // Halaman web membaca gelap/terang dari tema GTK proses ini, jadi tema sistem diganti
        // tema bawaan GTK yang punya kedua warna.
        gtk::setel(s, c"gtk-theme-name", Isi::Teks("Adwaita"));
        gtk::setel(s, c"gtk-application-prefer-dark-theme", Isi::Ya(dark));
    }
}

// ---- papan klip dan berkas ----

fn papan_klip() -> P {
    unsafe { gtk::gtk_clipboard_get(gtk::gdk_atom_intern(c"CLIPBOARD".as_ptr(), 0)) }
}

/// Salin teks ke papan klip; gagal bila belum ada jendela.
pub fn salin(s: &str) -> bool {
    if jendela::utama().is_none() {
        return false;
    }
    unsafe { gtk::gtk_clipboard_set_text(papan_klip(), gtk::cstr(s).as_ptr(), -1) };
    true
}

/// Dialog pilih gambar untuk wallpaper.
pub fn pick_image(owner: HWND) -> Option<std::path::PathBuf> {
    jendela::utama()?;
    let judul = gtk::cstr(crate::lang::tr("Pilih wallpaper"));
    unsafe {
        let d = gtk::gtk_file_chooser_native_new(judul.as_ptr(), owner.0, 0, null_mut(), null_mut());
        let f = gtk::gtk_file_filter_new();
        gtk::gtk_file_filter_set_name(f, c"JPG, PNG, BMP".as_ptr());
        for m in [c"image/jpeg", c"image/png", c"image/bmp"] {
            gtk::gtk_file_filter_add_mime_type(f, m.as_ptr());
        }
        gtk::gtk_file_chooser_add_filter(d, f);
        let terima = gtk::gtk_native_dialog_run(d) == -3;
        let file = if terima { gtk::ambil_teks(gtk::gtk_file_chooser_get_filename(d)) } else { String::new() };
        gtk::g_object_unref(d);
        (!file.is_empty()).then(|| file.into())
    }
}

// ---- mulai ----

fn gagal_buka(s: &str) -> ! {
    eprintln!("Madify: {s}");
    std::process::exit(1);
}

/// Terima alamat dan perintah dari proses Madify lain lewat soket milik pengguna ini.
fn dengarkan(soket: &std::path::Path) -> std::io::Result<()> {
    let _ = std::fs::remove_file(soket); // sisa proses yang mati; kuncinya sudah kita pegang
    let l = UnixListener::bind(soket)?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(soket, std::fs::Permissions::from_mode(0o600))?;
    }
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut isi = String::new();
            if s.take(8192).read_to_string(&mut isi).is_ok() {
                KIRIMAN.lock().unwrap_or_else(|e| e.into_inner()).push(isi);
                PostMessageW(None, WM_KIRIMAN, WPARAM(0), LPARAM(0));
            }
        }
    });
    Ok(())
}

/// Serahkan alamat ke jendela yang sudah terbuka. Jendela itu bisa saja baru mulai, jadi dicoba sebentar.
fn serahkan(soket: &std::path::Path, url: Option<&str>) -> bool {
    let mulai = Instant::now();
    while mulai.elapsed() < Duration::from_secs(5) {
        if let Ok(mut s) = UnixStream::connect(soket) {
            return s.write_all(format!("G{}", url.unwrap_or("")).as_bytes()).is_ok();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Jalankan Madify dengan lapisan jendela Linux.
pub fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = crate::ipc::run(&argv) {
        std::process::exit(code);
    }
    if argv.iter().any(|a| a == "--ipc") {
        std::env::set_var("MADIFY_IPC", "1");
    }
    let private = argv.iter().any(|a| a == "--private");
    let url = argv.iter().rfind(|a| !a.starts_with("--")).cloned();
    let dir = store::data_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        gagal_buka(&format!("folder data tidak bisa dibuat: {}\n{e}", dir.display()));
    }
    // Satu jendela biasa per folder data, supaya riwayat tidak saling menimpa.
    // Kunci berkas lepas sendiri saat proses mati, jadi tidak ada kunci basi.
    let kunci = std::fs::File::create(dir.join("madify.kunci"));
    let soket = crate::ipc::soket(&dir);
    if !private {
        match &kunci {
            Ok(k) if k.try_lock().is_ok() => {
                if let Err(e) = dengarkan(&soket) {
                    eprintln!("Madify: soket {} tidak bisa dibuka: {e}", soket.display());
                }
            }
            _ if serahkan(&soket, url.as_deref()) => return,
            _ => gagal_buka("Madify sudah berjalan tetapi tidak menjawab."),
        }
    }
    if !gtk::ada_gtk() {
        gagal_buka("GTK 3 tidak ditemukan. Pasang paket libgtk-3-0.");
    }
    unsafe {
        gtk::g_set_prgname(c"madify".as_ptr());
        if gtk::gtk_init_check(null_mut(), null_mut()) == 0 {
            gagal_buka("tidak ada layar. Jalankan dari sesi desktop (X11 atau Wayland).");
        }
        jalankan(dir, private, url);
    }
    if !private {
        let _ = std::fs::remove_file(&soket);
    }
    drop(kunci);
}

unsafe fn kanvas_baru(lukis: P) -> P {
    let w = gtk::gtk_drawing_area_new();
    gtk::gtk_widget_add_events(w, KEJADIAN);
    gtk::gtk_widget_set_can_focus(w, 1);
    gtk::sambung(w, c"draw", lukis, null_mut());
    w
}

unsafe fn jalankan(dir: std::path::PathBuf, private: bool, url: Option<String>) {
    let w = gtk::gtk_window_new(0);
    let papan = gtk::gtk_overlay_new();
    let kanvas = kanvas_baru(lukis_kanvas as P);
    jendela::pasang(Utama { jendela: w, papan, kanvas }, proses);
    let hwnd = HWND(w);
    MAIN.set(hwnd);

    gtk::gtk_style_context_add_class(gtk::gtk_widget_get_style_context(w), c"madify".as_ptr());
    // Bilah judul kosong: bar tab naik ke tepi atas, sedangkan bayangan dan tepi untuk
    // mengubah ukuran tetap diurus GTK (berlaku di X11 dan Wayland).
    let judul = gtk::gtk_drawing_area_new();
    gtk::gtk_widget_set_no_show_all(judul, 1);
    gtk::gtk_window_set_titlebar(w, judul);
    gtk::gtk_container_add(papan, kanvas);
    gtk::gtk_container_add(w, papan);

    let mut e = null_mut();
    let muat = gtk::gdk_pixbuf_loader_new();
    let ikon = include_bytes!("../assets/icon.png");
    gtk::gdk_pixbuf_loader_write(muat, ikon.as_ptr(), ikon.len(), &mut e);
    gtk::gdk_pixbuf_loader_close(muat, null_mut());
    gtk::gtk_window_set_default_icon(gtk::gdk_pixbuf_loader_get_pixbuf(muat));

    // Anak jendela: kotak alamat, daftar saran, menu.
    let edit = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(std::ptr::null()), None, WS_CHILD, 0, 0, 10, 10, None, None, None, None)
        .unwrap_or_default();
    gtk::gtk_widget_hide(edit.0);
    EDIT.set(edit);
    let (popup, menu) = (kanvas_baru(lukis_anak as P), kanvas_baru(lukis_anak as P));
    gtk::gtk_widget_set_can_focus(popup, 0);
    for x in [popup, menu] {
        jendela::tambah_anak(x, HWND::default(), false);
    }
    POPUP.set(HWND(popup));
    MENU.set(HWND(menu));

    gtk::sambung(papan, c"get-child-position", jendela::letak_anak as P, null_mut());
    gtk::sambung(kanvas, c"size-allocate", ukuran_berubah as P, null_mut());
    for (o, nama, f) in [
        (kanvas, c"button-press-event", tekan as P),
        (kanvas, c"button-release-event", lepas as P),
        (kanvas, c"motion-notify-event", gerak as P),
        (kanvas, c"leave-notify-event", keluar as P),
        (kanvas, c"scroll-event", roda as P),
        (popup, c"button-press-event", tekan_saran as P),
        (popup, c"scroll-event", telan as P),
        (menu, c"motion-notify-event", gerak_menu as P),
        (menu, c"button-press-event", telan as P),
        (menu, c"button-release-event", lepas_menu as P),
        (menu, c"scroll-event", telan as P),
        (edit.0, c"changed", alamat_berubah as P),
        (edit.0, c"button-press-event", tekan_alamat as P),
        (w, c"key-press-event", tombol_ditekan as P),
        (w, c"delete-event", diminta_tutup as P),
        (w, c"configure-event", letak_berubah as P),
        (w, c"window-state-event", keadaan_berubah as P),
        (w, c"focus-in-event", jendela_aktif as P),
        (w, c"focus-out-event", jendela_ditinggal as P),
        (w, c"set-focus", fokus_pindah as P),
        (w, c"notify::scale-factor", skala_berubah as P),
    ] {
        gtk::sambung(o, nama, f, null_mut());
    }
    let setelan_gtk = gtk::gtk_settings_get_default();
    gtk::sambung(setelan_gtk, c"notify::gtk-xft-dpi", skala_berubah as P, null_mut());
    for k in [c"gtk-theme", c"color-scheme"] {
        if let Some((s, _)) = setelan(k) {
            let nama = gtk::cstr(&format!("changed::{}", k.to_string_lossy()));
            gtk::sambung(s, &nama, tema_berubah as P, null_mut()); // objeknya dibiarkan hidup
        }
    }
    extern "C" fn diakhiri(_: P) -> c_int {
        // Keluar sesi atau `kill`: simpan dulu, seperti `WM_ENDSESSION`.
        dispatch(Ev::Save);
        kirim(Jendela::Tutup);
        1
    }
    for s in [1, 2, 15] {
        gtk::g_unix_signal_add(s, diakhiri as P, null_mut());
    }

    let dpi = dpi();
    gtk::gtk_widget_set_size_request(kanvas, 480 * dpi as i32 / 96 / jendela::skala(), 360 * dpi as i32 / 96 / jendela::skala());
    APP.set(Some(App::new(hwnd, edit, HWND(popup), HWND(menu), dir, private, dpi)));
    let (mut lw, mut lh, mut besar) = (1200 * dpi as i32 / 96 / jendela::skala(), 780 * dpi as i32 / 96 / jendela::skala(), false);
    if let Some(p) = APP.with_borrow_mut(|a| a.as_mut().and_then(|a| a.saved_place())) {
        let (pw, ph) = (p.2 - p.0, p.3 - p.1);
        if pw >= 200 && ph >= 200 {
            (lw, lh, besar) = (pw, ph, p.4);
            // Layarnya bisa saja sudah dicabut: bilah atas harus tetap terjangkau.
            if di_layar(p.0, p.1, pw) {
                gtk::gtk_window_move(w, p.0, p.1);
            }
        }
    }
    gtk::gtk_window_set_default_size(w, lw, lh);
    set_client_size(lw * jendela::skala(), lh * jendela::skala());
    gtk::gtk_widget_show_all(w);
    jendela::atur_depan(hwnd);
    APP.with_borrow_mut(|a| {
        if let Some(a) = a.as_mut() {
            a.start(url);
        }
    });
    if besar {
        gtk::gtk_window_maximize(w);
    }
    drain();
    SetTimer(Some(hwnd), 1, 5000, None);
    gtk::gtk_main();
    gtk::gtk_widget_destroy(w);
}

/// Bilah atas selebar `w` di (x, y) menyentuh salah satu layar.
unsafe fn di_layar(x: i32, y: i32, w: i32) -> bool {
    let d = gtk::gdk_display_get_default();
    (0..gtk::gdk_display_get_n_monitors(d)).any(|i| {
        let mut k = Kotak::default();
        gtk::gdk_monitor_get_geometry(gtk::gdk_display_get_monitor(d, i), &mut k);
        x < k.x + k.w && x + w > k.x && y < k.y + k.h && y + 40 > k.y
    })
}
