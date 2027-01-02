//! Mesin web untuk Linux: WebKitGTK 4.1 milik sistem, dibuka saat situs pertama dibuka.
//! Callback di sini tidak pernah menyentuh state aplikasi langsung; semuanya lewat `post`.
//!
//! Bentuk API publiknya sama dengan `win.rs`, jadi `app`, `ui`, dan `services` tidak perlu
//! tahu OS apa yang dipakai. Yang tidak disediakan WebKitGTK dinyatakan lewat konstanta
//! `CAN_*`, supaya antarmuka menyembunyikannya alih-alih menampilkan tombol mati.
// Nama method sengaja meniru COM WebView2 (`Close`, `Pause`, `Resume`, `Cancel`).
#![allow(non_snake_case)]

use crate::app::{post, Ev};
use crate::gfx::Image;
use crate::lang::{tr, trf};
use crate::plat::gtk::{self, Isi, Kotak, Rgba, P};
use crate::plat::jendela;
use crate::plat::win::{SetFocus, HWND};
use crate::plat::{Error, Result};
use crate::store::{host_of, BLOCKED};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};

#[path = "scripts.rs"]
#[allow(dead_code)]
mod scripts;
use scripts::*;

thread_local! {
    /// Sama dengan Windows: saklar pemblokir iklan.
    pub static ADBLOCK: Cell<bool> = const { Cell::new(true) };
    /// Tema gelap, dan warna latar sebelum halaman pertama tampil.
    pub static LOOK: Cell<(bool, u32)> = const { Cell::new((true, 0)) };
    /// Jumlah iklan yang diblokir; WebKitGTK tidak melaporkannya (lihat `CAN_COUNT`).
    pub static BLOCK_COUNT: Cell<u64> = const { Cell::new(0) };
    /// Widget halaman ke nomor tab, untuk unduhan.
    static HALAMAN: RefCell<HashMap<usize, u64>> = RefCell::new(HashMap::new());
}

/// Nomor tab untuk jendela kecil ekstensi, yang bukan tab.
pub const POP_ID: u64 = u64::MAX;

/// Nama mesin untuk halaman Tentang.
pub const NAME: &str = "WebKitGTK";
/// WebKitGTK tidak menjalankan ekstensi Chrome.
pub const CAN_EXT: bool = false;
/// Unduhan WebKitGTK tidak bisa dijeda.
pub const CAN_PAUSE: bool = false;
/// WebKitGTK memakai DNS sistem; tidak ada pilihan DoH per aplikasi.
pub const CAN_DOH: bool = false;
/// Permintaan yang diblokir tidak dilaporkan, jadi tidak ada yang bisa dihitung.
pub const CAN_COUNT: bool = false;
/// WebKitGTK tidak punya jendela video kecil.
pub const CAN_PIP: bool = false;

/// Kode gagal muat milik Madify, dibaca `why_failed`.
const DIBATALKAN: i32 = 0;
const TAK_DITEMUKAN: i32 = 1;
const TERLALU_LAMA: i32 = 2;
const TIDAK_AMAN: i32 = 3;
const TAK_TERHUBUNG: i32 = 4;
const BERHENTI: i32 = 5;

// ---- lingkungan ----

/// Kumpulan cookie, cache, dan proses milik bersama.
struct Konteks(P);

impl Drop for Konteks {
    fn drop(&mut self) {
        unsafe { gtk::g_object_unref(self.0) };
    }
}

struct Isian {
    biasa: Rc<Konteks>,
    /// Dipakai jendela privat dan Tab Bara; datanya hilang saat tab terakhirnya ditutup.
    privat: RefCell<Weak<Konteks>>,
    folder: PathBuf,
    saring: Cell<P>,
}

impl Drop for Isian {
    fn drop(&mut self) {
        if !self.saring.get().is_null() {
            unsafe { gtk::webkit_user_content_filter_unref(self.saring.get()) };
        }
    }
}

/// Lingkungan mesin web.
#[derive(Clone)]
pub struct Env(Rc<Isian>);

/// Sandbox WebKitGTK membutuhkan `bwrap` dan izin ruang nama pengguna. Tanpa keduanya proses
/// halaman gagal dibuat, jadi dicoba sekali lebih dulu.
fn bisa_sandbox() -> bool {
    let diam = || std::process::Stdio::null();
    std::process::Command::new("bwrap").args(["--unshare-user", "--unshare-pid", "--ro-bind", "/", "/", "true"])
        .stdout(diam()).stderr(diam()).status().is_ok_and(|s| s.success())
}

unsafe fn konteks(folder: &Path, privat: bool) -> Konteks {
    let teks = |d: &str| folder.join(d).to_string_lossy().into_owned();
    let c = if privat {
        gtk::webkit_web_context_new_ephemeral()
    } else {
        let m = gtk::buat(gtk::webkit_website_data_manager_get_type(), &[
            (c"base-data-directory", Isi::Teks(&teks("data"))),
            (c"base-cache-directory", Isi::Teks(&teks("cache"))),
        ]);
        let c = gtk::webkit_web_context_new_with_website_data_manager(m);
        gtk::g_object_unref(m);
        gtk::webkit_cookie_manager_set_persistent_storage(
            gtk::webkit_web_context_get_cookie_manager(c), gtk::cstr(&teks("cookies.sqlite")).as_ptr(), 1,
        );
        c
    };
    thread_local!(static SANDBOX: bool = bisa_sandbox());
    gtk::webkit_web_context_set_sandbox_enabled(c, SANDBOX.with(|s| *s) as c_int);
    // Konteks privat menyimpan logo di memori; foldernya hanya dipakai konteks biasa.
    gtk::webkit_web_context_set_favicon_database_directory(c, gtk::cstr(&teks("ikon")).as_ptr());
    let bahasa = gtk::cstr(crate::lang::code());
    gtk::webkit_web_context_set_preferred_languages(c, [bahasa.as_ptr(), c"en-US".as_ptr(), null()].as_ptr());
    gtk::sambung(c, c"download-started", unduhan_mulai as P, null_mut());
    Konteks(c)
}

/// Aturan pemblokir dalam format WebKit: hanya isi halaman, bukan halaman yang dibuka sendiri.
fn aturan() -> String {
    let r: Vec<_> = BLOCKED.iter().map(|d| serde_json::json!({
        "trigger": {
            "url-filter": format!("^[a-z]+://([^/]+\\.)?{}[:/]", d.replace('.', "\\.")),
            "resource-type": ["image", "style-sheet", "script", "font", "raw", "svg-document", "media", "ping"],
        },
        "action": { "type": "block" },
    })).collect();
    serde_json::Value::from(r).to_string()
}

pub fn create_env(dir: &Path, _dns: &str) -> Result<()> {
    if !gtk::ada_web() {
        return Err(Error("WebKitGTK 4.1 (paket libwebkit2gtk-4.1-0)".into()));
    }
    let folder = dir.join("mesin");
    std::fs::create_dir_all(&folder).map_err(|e| Error(e.to_string()))?;
    unsafe extern "C" fn jadi(toko: P, hasil: P, data: P) {
        let env = Env(Rc::from_raw(data as *const Isian));
        let mut e = null_mut();
        let f = gtk::webkit_user_content_filter_store_save_finish(toko, hasil, &mut e);
        if f.is_null() {
            // Tanpa aturan itu halaman tetap terbuka; hanya iklannya yang tidak diblokir.
            eprintln!("Madify: pemblokir iklan gagal disiapkan: {}", gtk::ambil_galat(e).2);
        }
        env.0.saring.set(f);
        gtk::g_object_unref(toko);
        post(Ev::EnvReady(Ok(env)));
    }
    unsafe {
        let isi = Isian { biasa: Rc::new(konteks(&folder, false)), privat: RefCell::default(), folder: folder.clone(), saring: Cell::new(null_mut()) };
        let toko = gtk::webkit_user_content_filter_store_new(gtk::cstr(&folder.join("saring").to_string_lossy()).as_ptr());
        let r = aturan();
        let b = gtk::g_bytes_new(r.as_ptr(), r.len());
        gtk::webkit_user_content_filter_store_save(toko, c"madify".as_ptr(), b, null_mut(), jadi as P, Rc::into_raw(Rc::new(isi)) as P);
        gtk::g_bytes_unref(b);
    }
    Ok(())
}

// ---- satu halaman ----

struct Halaman {
    id: u64,
    web: P,
    isi: P,
    env: Env,
    _konteks: Rc<Konteks>,
    /// Navigasi baru berjalan dan alamatnya belum pasti.
    menunggu: Cell<bool>,
    gagal: Cell<bool>,
    dom: Cell<bool>,
    /// Keadaan pemblokir yang terpasang.
    blokir: Cell<Option<bool>>,
}

impl Drop for Halaman {
    fn drop(&mut self) {
        HALAMAN.with_borrow_mut(|h| h.remove(&(self.web as usize)));
        let data = self as *const Self as P;
        unsafe {
            for o in [self.web, gtk::webkit_web_view_get_back_forward_list(self.web)] {
                gtk::g_signal_handlers_disconnect_matched(o, 1 << 4 /* menurut data */, 0, 0, null_mut(), null_mut(), data);
            }
            jendela::buang_anak(self.web);
            gtk::g_object_unref(self.web);
            gtk::g_object_unref(self.isi);
        }
    }
}

impl Halaman {
    /// Pasang atau lepas pemblokir iklan menurut saklar saat ini.
    unsafe fn pasang_blokir(&self) {
        let on = ADBLOCK.get();
        if self.blokir.replace(Some(on)) == Some(on) {
            return;
        }
        gtk::webkit_user_content_manager_remove_all_filters(self.isi);
        gtk::webkit_user_content_manager_remove_all_scripts(self.isi);
        if on {
            if !self.env.0.saring.get().is_null() {
                gtk::webkit_user_content_manager_add_filter(self.isi, self.env.0.saring.get());
            }
            let s = gtk::webkit_user_script_new(gtk::cstr(ADCLEAN).as_ptr(), 0, 0, null(), null());
            gtk::webkit_user_content_manager_add_script(self.isi, s);
            gtk::webkit_user_script_unref(s);
        }
    }

    unsafe fn kabari_navigasi(&self) {
        post(Ev::Nav(self.id, gtk::webkit_web_view_can_go_back(self.web) != 0, gtk::webkit_web_view_can_go_forward(self.web) != 0));
    }
}

/// Pengendali halaman yang baru dibuat.
#[derive(Clone)]
pub struct Controller(Rc<Halaman>);

impl Controller {
    /// Halaman tertutup saat pemegang terakhirnya dilepas.
    pub unsafe fn Close(&self) {}
}

pub fn create_view(env: &Env, _hwnd: HWND, id: u64, private: bool) -> Result<()> {
    unsafe {
        let k = if private {
            let ada = env.0.privat.borrow().upgrade();
            ada.unwrap_or_else(|| {
                let k = Rc::new(konteks(&env.0.folder, true));
                *env.0.privat.borrow_mut() = Rc::downgrade(&k);
                k
            })
        } else {
            env.0.biasa.clone()
        };
        let isi = gtk::webkit_user_content_manager_new();
        let set = gtk::webkit_settings_new();
        for p in [c"enable-developer-extras", c"enable-media-stream", c"enable-webrtc", c"enable-encrypted-media", c"enable-smooth-scrolling"] {
            gtk::setel(set, p, Isi::Ya(true));
        }
        let web = gtk::buat(gtk::webkit_web_view_get_type(), &[
            (c"web-context", Isi::Objek(k.0)),
            (c"user-content-manager", Isi::Objek(isi)),
            (c"settings", Isi::Objek(set)),
        ]);
        gtk::g_object_ref_sink(web);
        gtk::g_object_unref(set);
        jendela::tambah_anak(web, HWND::default(), false);
        HALAMAN.with_borrow_mut(|h| h.insert(web as usize, id));
        let h = Halaman {
            id, web, isi, env: env.clone(), _konteks: k, menunggu: Cell::new(false), gagal: Cell::new(false),
            dom: Cell::new(false), blokir: Cell::new(None),
        };
        post(Ev::ViewReady(id, Ok(Controller(Rc::new(h)))));
    }
    Ok(())
}

// ---- kejadian halaman; `data` adalah `Halaman` yang masih hidup ----

unsafe fn hal<'a>(data: P) -> &'a Halaman {
    &*(data as *const Halaman)
}

unsafe extern "C" fn judul(w: P, _: P, d: P) {
    post(Ev::Title(hal(d).id, gtk::teks(gtk::webkit_web_view_get_title(w))));
}

unsafe extern "C" fn alamat(w: P, _: P, d: P) {
    let (h, u) = (hal(d), gtk::teks(gtk::webkit_web_view_get_uri(w)));
    // Alamat navigasi baru dikabarkan saat isinya datang (`muat`). Yang lewat sini hanya
    // perpindahan di dalam halaman yang sama: jangkar dan `history.pushState`.
    if !u.is_empty() && !h.menunggu.get() && gtk::webkit_web_view_is_loading(w) == 0 {
        post(Ev::Source(h.id, u, false));
    }
}

unsafe extern "C" fn suara(w: P, _: P, d: P) {
    post(Ev::Audio(hal(d).id, gtk::webkit_web_view_is_playing_audio(w) != 0));
}

unsafe extern "C" fn logo(w: P, _: P, d: P) {
    unsafe extern "C" fn tulis(out: P, data: *const u8, n: u32) -> c_int {
        (*(out as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(data, n as usize));
        0
    }
    let s = gtk::webkit_web_view_get_favicon(w);
    if s.is_null() {
        return;
    }
    let mut png: Vec<u8> = Vec::new();
    gtk::cairo_surface_write_to_png_stream(s, tulis as P, &mut png as *mut _ as P);
    post(Ev::Favicon(hal(d).id, Image::from_png(&png), png));
}

unsafe extern "C" fn muat(w: P, tahap: c_int, d: P) {
    let h = hal(d);
    match tahap {
        0 => {
            h.menunggu.set(true);
            h.gagal.set(false);
            post(Ev::Loading(h.id));
        }
        2 => {
            h.menunggu.set(false);
            post(Ev::Source(h.id, gtk::teks(gtk::webkit_web_view_get_uri(w)), true));
            h.kabari_navigasi();
        }
        3 => {
            h.menunggu.set(false);
            if !h.gagal.get() {
                if !h.dom.replace(true) {
                    post(Ev::Dom(h.id));
                }
                // Mundur dan maju memakai halaman tersimpan tanpa mengabarkan judulnya lagi.
                post(Ev::Title(h.id, gtk::teks(gtk::webkit_web_view_get_title(w))));
                post(Ev::Loaded(h.id, true, 0));
            }
        }
        _ => {}
    }
}

fn gagal_muat(h: &Halaman, kode: i32) {
    h.gagal.set(true);
    post(Ev::Loaded(h.id, false, kode));
}

/// Kode gagal Madify untuk galat WebKit: (domain, kode).
fn kode_gagal(domain: &str, kode: i32) -> i32 {
    match (domain, kode) {
        ("g-resolver-error-quark", _) => TAK_DITEMUKAN,
        ("g-tls-error-quark", _) => TIDAK_AMAN,
        ("g-io-error-quark", 24) => TERLALU_LAMA,
        ("g-io-error-quark", 19) | ("WebKitNetworkError", 301 | 302) | ("WebKitPolicyError", _) => DIBATALKAN,
        _ => TAK_TERHUBUNG,
    }
}

unsafe extern "C" fn muat_gagal(_: P, _: c_int, _: *const c_char, e: *const gtk::GError, d: P) -> c_int {
    let (domain, kode, _) = gtk::baca_galat(e);
    gagal_muat(hal(d), kode_gagal(&domain, kode));
    1 // halaman galat Madify yang tampil
}

unsafe extern "C" fn sertifikat_buruk(_: P, _: *const c_char, _: P, _: u32, d: P) -> c_int {
    gagal_muat(hal(d), TIDAK_AMAN);
    1
}

unsafe extern "C" fn proses_mati(_: P, _: c_int, d: P) {
    gagal_muat(hal(d), BERHENTI);
}

unsafe extern "C" fn riwayat_berubah(_: P, _: P, _: P, d: P) {
    hal(d).kabari_navigasi();
}

unsafe extern "C" fn minta_tutup(_: P, d: P) {
    post(Ev::CloseTab(hal(d).id));
}

unsafe extern "C" fn layar_penuh(_: P, d: P) -> c_int {
    post(Ev::PageFullscreen(hal(d).id, true));
    1 // jendelanya diatur Madify sendiri
}

unsafe extern "C" fn layar_biasa(_: P, d: P) -> c_int {
    post(Ev::PageFullscreen(hal(d).id, false));
    1
}

/// Ctrl+roda memperbesar halaman, seperti di Windows.
unsafe extern "C" fn roda(w: P, e: P, _: P) -> c_int {
    let (mut m, mut arah, mut dx, mut dy) = (0, 4, 0.0, 0.0);
    gtk::gdk_event_get_state(e, &mut m);
    if m & 1 << 2 == 0 {
        return 0;
    }
    if gtk::gdk_event_get_scroll_deltas(e, &mut dx, &mut dy) == 0 {
        gtk::gdk_event_get_scroll_direction(e, &mut arah);
        dy = match arah { 0 => -1.0, 1 => 1.0, _ => 0.0 };
    }
    perbesar(w, -dy * 0.1);
    1
}

unsafe fn perbesar(w: P, step: f64) {
    gtk::webkit_web_view_set_zoom_level(w, (gtk::webkit_web_view_get_zoom_level(w) + step).clamp(0.3, 4.0));
}

unsafe extern "C" fn putuskan(_: P, k: P, jenis: c_int, d: P) -> c_int {
    const AKSI: c_int = 0;
    const JAWABAN: c_int = 2;
    let id = hal(d).id;
    match jenis {
        AKSI => {
            hal(d).pasang_blokir();
            let a = gtk::webkit_navigation_policy_decision_get_navigation_action(k);
            let u = gtk::teks(gtk::webkit_uri_request_get_uri(gtk::webkit_navigation_action_get_request(a)));
            let klik = gtk::webkit_navigation_action_is_user_gesture(a) != 0;
            if ["mailto:", "tel:"].iter().any(|s| u.starts_with(s)) {
                // Aplikasi lain hanya dibuka oleh klik, bukan oleh halaman sendiri.
                if klik {
                    crate::shell::open(&u);
                }
                gtk::webkit_policy_decision_ignore(k);
                return 1;
            }
            let tautan = gtk::webkit_navigation_action_get_navigation_type(a) == 0;
            let ctrl = gtk::webkit_navigation_action_get_modifiers(a) & 1 << 2 != 0;
            if tautan && (ctrl || gtk::webkit_navigation_action_get_mouse_button(a) == 2) {
                post(Ev::OpenTab(id, u));
                gtk::webkit_policy_decision_ignore(k);
                return 1;
            }
            0
        }
        JAWABAN => {
            let r = gtk::webkit_response_policy_decision_get_response(k);
            let h = gtk::webkit_uri_response_get_http_headers(r);
            let lampiran = !h.is_null()
                && gtk::teks(gtk::soup_message_headers_get_one(h, c"Content-Disposition".as_ptr())).trim_start().to_ascii_lowercase().starts_with("attachment");
            if lampiran || gtk::webkit_response_policy_decision_is_mime_type_supported(k) == 0 {
                gtk::webkit_policy_decision_download(k);
                return 1;
            }
            0
        }
        _ => 0,
    }
}

unsafe extern "C" fn izin(_: P, r: P, d: P) -> c_int {
    let apa = |t| gtk::g_type_check_instance_is_a(r, t) != 0;
    let tanya = if apa(gtk::webkit_geolocation_permission_request_get_type()) {
        "{} ingin mengetahui lokasimu"
    } else if apa(gtk::webkit_user_media_permission_request_get_type()) {
        "{} ingin memakai kamera atau mikrofon"
    } else if apa(gtk::webkit_notification_permission_request_get_type()) {
        "{} ingin mengirim pemberitahuan"
    } else {
        return 0; // WebKit memakai pilihan bawaannya
    };
    let Some(u) = jendela::utama() else { return 0 };
    let alamat = gtk::teks(gtk::webkit_web_view_get_uri(hal(d).web));
    gtk::g_object_ref(r);
    let q = gtk::dialog_pesan(u.jendela, 2, 0, &trf(tanya, &[&host_of(&alamat)]));
    for (t, n) in [("Tolak", 0), ("Izinkan", 1)] {
        gtk::gtk_dialog_add_button(q, gtk::cstr(tr(t)).as_ptr(), n);
    }
    if gtk::gtk_dialog_run(q) == 1 { gtk::webkit_permission_request_allow(r) } else { gtk::webkit_permission_request_deny(r) }
    gtk::gtk_widget_destroy(q);
    gtk::g_object_unref(r);
    1
}

// ---- jendela baru dari halaman ----

unsafe extern "C" fn buat_jendela(w: P, a: P, d: P) -> P {
    if gtk::webkit_navigation_action_is_user_gesture(a) == 0 {
        return null_mut(); // pop-up tanpa klik: blokir
    }
    let id = hal(d).id;
    let u = gtk::teks(gtk::webkit_uri_request_get_uri(gtk::webkit_navigation_action_get_request(a)));
    if gtk::webkit_navigation_action_get_navigation_type(a) == 0 {
        post(Ev::OpenTab(id, u));
        return null_mut();
    }
    // `window.open`: ukurannya baru diketahui di `ready-to-show`. Jendela berukuran khusus
    // (mis. login Google) butuh `window.opener`, jadi harus halaman yang berkerabat.
    let p = gtk::webkit_web_view_new_with_related_view(w);
    gtk::sambung(p, c"ready-to-show", popup_siap as P, id as usize as P);
    p
}

unsafe extern "C" fn popup_siap(w: P, d: P) {
    let mut k = Kotak::default();
    gtk::webkit_window_properties_get_geometry(gtk::webkit_web_view_get_window_properties(w), &mut k);
    if k.w <= 0 || k.h <= 0 {
        post(Ev::OpenTab(d as u64, gtk::teks(gtk::webkit_web_view_get_uri(w))));
        gtk::g_object_ref_sink(w);
        gtk::gtk_widget_destroy(w);
        gtk::g_object_unref(w);
        return;
    }
    let j = gtk::gtk_window_new(0);
    if let Some(u) = jendela::utama() {
        gtk::gtk_window_set_transient_for(j, u.jendela);
        gtk::gtk_window_set_position(j, 4 /* di tengah jendela utama */);
    }
    gtk::gtk_window_set_default_size(j, k.w.clamp(200, 1600), k.h.clamp(200, 1200));
    gtk::gtk_container_add(j, w);
    gtk::sambung(w, c"notify::title", judul_popup as P, j);
    gtk::sambung(w, c"notify::uri", judul_popup as P, j);
    gtk::sambung(w, c"close", tutup_popup as P, j);
    judul_popup(w, null_mut(), j);
    gtk::gtk_widget_show_all(j);
}

/// Jendela kecil tidak punya kotak alamat, jadi nama situsnya selalu ada di judul.
unsafe extern "C" fn judul_popup(w: P, _: P, j: P) {
    let (t, u) = (gtk::teks(gtk::webkit_web_view_get_title(w)), gtk::teks(gtk::webkit_web_view_get_uri(w)));
    gtk::gtk_window_set_title(j, gtk::cstr(&format!("{}  ·  {t}", host_of(&u))).as_ptr());
}

unsafe extern "C" fn tutup_popup(_: P, j: P) {
    gtk::gtk_widget_destroy(j);
}

// ---- tampilan ----

/// Satu tampilan web.
pub struct View {
    h: Rc<Halaman>,
    pub suspended: bool,
}

impl View {
    pub fn new(ctl: Controller, _env: &Env, _id: u64) -> Result<Self> {
        let h = ctl.0;
        let d = Rc::as_ptr(&h) as P;
        unsafe {
            for (nama, f) in [
                (c"notify::title", judul as P),
                (c"notify::uri", alamat as P),
                (c"notify::is-playing-audio", suara as P),
                (c"notify::favicon", logo as P),
                (c"load-changed", muat as P),
                (c"load-failed", muat_gagal as P),
                (c"load-failed-with-tls-errors", sertifikat_buruk as P),
                (c"web-process-terminated", proses_mati as P),
                (c"decide-policy", putuskan as P),
                (c"permission-request", izin as P),
                (c"create", buat_jendela as P),
                (c"close", minta_tutup as P),
                (c"enter-fullscreen", layar_penuh as P),
                (c"leave-fullscreen", layar_biasa as P),
                (c"scroll-event", roda as P),
                (c"button-press-event", crate::tekan_halaman as P),
            ] {
                gtk::sambung(h.web, nama, f, d);
            }
            gtk::sambung(gtk::webkit_web_view_get_back_forward_list(h.web), c"changed", riwayat_berubah as P, d);
        }
        let v = Self { h, suspended: false };
        v.paper(LOOK.get().1);
        Ok(v)
    }

    /// Tema halaman mengikuti tema GTK proses ini, yang disetel `frame_mode`.
    pub fn scheme(&self) {}
    /// Warna di balik halaman yang belum tergambar.
    pub fn paper(&self, rgb: u32) {
        let k = |sh: u32| (rgb >> sh & 0xff) as f64 / 255.0;
        unsafe { gtk::webkit_web_view_set_background_color(self.h.web, &Rgba { r: k(16), g: k(8), b: k(0), a: 1.0 }) };
    }
    /// Alamat halaman saat ini.
    pub fn source(&self) -> String {
        unsafe { gtk::teks(gtk::webkit_web_view_get_uri(self.h.web)) }
    }
    pub fn go(&self, url: &str) -> bool {
        unsafe { gtk::webkit_web_view_load_uri(self.h.web, gtk::cstr(url).as_ptr()) };
        true
    }
    pub fn back(&self) {
        unsafe { gtk::webkit_web_view_go_back(self.h.web) };
    }
    pub fn forward(&self) {
        unsafe { gtk::webkit_web_view_go_forward(self.h.web) };
    }
    pub fn reload(&self) {
        unsafe { gtk::webkit_web_view_reload(self.h.web) };
    }
    pub fn stop(&self) {
        unsafe { gtk::webkit_web_view_stop_loading(self.h.web) };
    }
    /// Atur posisi dan ukuran tampilan, dalam piksel jendela.
    pub fn bounds(&self, r: crate::plat::Rect) {
        jendela::letakkan(self.h.web, r);
    }
    /// Halaman adalah bagian jendela, jadi ikut pindah sendiri.
    pub fn moved(&self) {}
    /// Widget halaman, untuk bilah cari.
    pub fn widget(&self) -> P {
        self.h.web
    }
    pub fn focus(&self) {
        SetFocus(Some(HWND(self.h.web)));
    }
    pub fn show(&mut self, on: bool) {
        self.suspended &= !on;
        unsafe { gtk::gtk_widget_set_visible(self.h.web, on as c_int) };
    }
    /// Halaman tersembunyi sudah diperlambat WebKit sendiri (gambar berhenti, timer jarang).
    /// Memorinya baru kembali lewat "Lepas dari memori".
    pub fn suspend(&mut self) {
        self.suspended = true;
    }
    pub fn mute(&self, on: bool) {
        unsafe { gtk::webkit_web_view_set_is_muted(self.h.web, on as c_int) };
    }
    /// WebKitGTK tidak punya panel unduhan; halaman Unduhan milik Madify yang dipakai.
    pub fn downloads(&self) {}
    pub fn clear_data(&self) {
        unsafe {
            let m = gtk::webkit_web_context_get_website_data_manager(self.h.env.0.biasa.0);
            gtk::webkit_website_data_manager_clear(m, 16383 /* semua */, 0, null_mut(), null_mut(), null_mut());
        }
    }
    pub fn print(&self) {
        // Dialog cetak menjalankan putaran kejadian sendiri, jadi dibuka setelah `App` dilepas.
        unsafe extern "C" fn buka(w: P) -> c_int {
            let o = gtk::webkit_print_operation_new(w);
            gtk::webkit_print_operation_run_dialog(o, jendela::utama().map_or(null_mut(), |u| u.jendela));
            gtk::g_object_unref(o);
            0
        }
        unsafe { gtk::g_idle_add_full(200, buka as P, gtk::g_object_ref(self.h.web), gtk::g_object_unref as P) };
    }
    /// Tidak ada ekstensi di mesin ini (`CAN_EXT`); yang dihapus cukup dilaporkan hilang.
    pub fn sync_exts(&self, want: Vec<(String, PathBuf, bool, bool)>) {
        for (id, _, _, hapus) in want {
            if hapus {
                post(Ev::Ext(crate::app::ExtEv::Gone(id)));
            }
        }
    }
    /// Hanya dipakai jendela ekstensi (`CAN_EXT`).
    pub fn measure(&self, _wait: u32) {}
    /// Tidak didukung mesin ini (`CAN_PIP`); aplikasi yang memberi tahu pengguna.
    pub fn pip(&self, id: u64) {
        post(Ev::Pip(id, false, false));
    }
    /// Mode Baca: menyederhanakan halaman jadi kolom artikel yang bersih, atau mengembalikannya.
    pub fn reader(&self, dark: bool) {
        let js = gtk::cstr(&READER_JS.replace("__DARK__", if dark { "1" } else { "0" }));
        unsafe { gtk::webkit_web_view_evaluate_javascript(self.h.web, js.as_ptr(), -1, null(), null(), null_mut(), null_mut(), null_mut()) };
    }
    pub fn zoom_now(&self) -> f64 {
        unsafe { gtk::webkit_web_view_get_zoom_level(self.h.web) }
    }
    /// Jalankan JS di halaman lalu kirim hasilnya ke `Ev::IpcResult`. Dipakai CLI.
    pub fn eval(&self, js: &str) {
        unsafe extern "C" fn jadi(w: P, r: P, _: P) {
            let mut e = null_mut();
            let v = gtk::webkit_web_view_evaluate_javascript_finish(w, r, &mut e);
            if v.is_null() {
                post(Ev::IpcResult(serde_json::json!({ "subtype": "error", "description": gtk::ambil_galat(e).2 })));
                return;
            }
            let nilai: serde_json::Value = match gtk::jsc_value_to_json(v, 0) {
                p if p.is_null() => serde_json::Value::Null,
                p => serde_json::from_str(&gtk::ambil_teks(p)).unwrap_or_default(),
            };
            let tipe = match &nilai {
                _ if gtk::jsc_value_is_undefined(v) != 0 => "undefined",
                serde_json::Value::String(_) => "string",
                serde_json::Value::Number(_) => "number",
                serde_json::Value::Bool(_) => "boolean",
                _ => "object",
            };
            gtk::g_object_unref(v);
            post(Ev::IpcResult(serde_json::json!({ "type": tipe, "value": nilai })));
        }
        unsafe { gtk::webkit_web_view_evaluate_javascript(self.h.web, gtk::cstr(js).as_ptr(), -1, null(), null(), null_mut(), jadi as P, null_mut()) };
    }
    pub fn zoom(&self, step: f64) {
        unsafe {
            if step == 0.0 {
                gtk::webkit_web_view_set_zoom_level(self.h.web, 1.0);
            } else {
                perbesar(self.h.web, step);
            }
        }
    }
}

// ---- unduhan ----

/// Pesan unduhan yang ditahan pemeriksaan keamanan; tidak pernah terjadi di mesin ini.
pub const DL_HELD: &str = "Ditahan pemeriksaan keamanan";

/// Akhir unduhan: selesai, dijeda, atau berhenti dengan alasan.
#[derive(Clone, Copy)]
pub enum DlEnd {
    Done,
    Paused,
    Stopped(&'static str),
}

/// Keadaan unduhan yang dibaca dari mesin.
pub struct DlRead {
    pub path: PathBuf,
    pub got: i64,
    pub total: i64,
    pub end: Option<DlEnd>,
}

struct Unduhan {
    d: P,
    tab: u64,
    path: RefCell<PathBuf>,
    akhir: Cell<Option<DlEnd>>,
}

impl Drop for Unduhan {
    fn drop(&mut self) {
        unsafe { gtk::g_object_unref(self.d) };
    }
}

/// Operasi unduhan dari mesin web.
#[derive(Clone)]
pub struct DownloadOp(Rc<Unduhan>);

impl DownloadOp {
    /// Tidak didukung (`CAN_PAUSE`).
    pub unsafe fn Pause(&self) {}
    /// Tidak didukung (`CAN_PAUSE`).
    pub unsafe fn Resume(&self) {}
    pub unsafe fn Cancel(&self) {
        gtk::webkit_download_cancel(self.0.d);
    }
}

unsafe extern "C" fn unduhan_mulai(_: P, d: P, _: P) {
    let web = gtk::webkit_download_get_web_view(d);
    let u = Rc::new(Unduhan {
        d: gtk::g_object_ref(d),
        tab: HALAMAN.with_borrow(|h| h.get(&(web as usize)).copied().unwrap_or(0)),
        path: RefCell::default(),
        akhir: Cell::new(None),
    });
    // Satu pemegang dititipkan ke callback dan diambil kembali di `finished`, kejadian terakhirnya.
    let p = Rc::into_raw(u) as P;
    gtk::sambung(d, c"decide-destination", unduhan_tujuan as P, p);
    gtk::sambung(d, c"failed", unduhan_gagal as P, p);
    gtk::sambung(d, c"finished", unduhan_selesai as P, p);
}

/// Nama berkas yang belum dipakai: "a.zip", "a (1).zip", dan seterusnya.
fn tujuan(folder: &Path, usul: &str) -> PathBuf {
    let bersih: String = usul.rsplit('/').next().unwrap_or("").chars().filter(|c| !c.is_control()).collect();
    let nama = bersih.trim_start_matches('.').trim();
    let nama = Path::new(if nama.is_empty() { "unduhan" } else { nama });
    let (awal, akhir) = (nama.file_stem().unwrap_or_default().to_string_lossy(), nama.extension().map(|e| format!(".{}", e.to_string_lossy())));
    (0..)
        .map(|i| folder.join(if i == 0 { nama.to_string_lossy().into_owned() } else { format!("{awal} ({i}){}", akhir.as_deref().unwrap_or("")) }))
        .find(|p| !p.exists())
        .unwrap_or_default()
}

fn folder_unduhan() -> PathBuf {
    let d = unsafe { gtk::teks(gtk::g_get_user_special_dir(2)) };
    if d.is_empty() { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()) } else { d.into() }
}

unsafe extern "C" fn unduhan_tujuan(d: P, usul: *const c_char, p: P) -> c_int {
    let u = &*(p as *const Unduhan);
    let folder = folder_unduhan();
    let _ = std::fs::create_dir_all(&folder);
    let path = tujuan(&folder, &gtk::teks(usul));
    let mut e = null_mut();
    let uri = gtk::g_filename_to_uri(gtk::cstr(&path.to_string_lossy()).as_ptr(), null(), &mut e);
    gtk::webkit_download_set_destination(d, uri);
    gtk::g_free(uri as P);
    *u.path.borrow_mut() = path;
    Rc::increment_strong_count(p as *const Unduhan);
    post(Ev::DlNew(u.tab, DownloadOp(Rc::from_raw(p as *const Unduhan))));
    post(Ev::Download(u.tab, 1));
    1
}

unsafe extern "C" fn unduhan_gagal(_: P, e: *const gtk::GError, p: P) {
    let (domain, kode, _) = gtk::baca_galat(e);
    (*(p as *const Unduhan)).akhir.set(Some(DlEnd::Stopped(match (domain.as_str(), kode) {
        ("WebKitDownloadError", 400) => "Dibatalkan",
        ("WebKitDownloadError", 401) => "Berkas gagal ditulis",
        ("g-io-error-quark", 12) => "Ruang disk tidak cukup",
        _ => "Koneksi terputus",
    })));
}

unsafe extern "C" fn unduhan_selesai(d: P, p: P) {
    let u = Rc::from_raw(p as *const Unduhan);
    if u.akhir.get().is_none() {
        u.akhir.set(Some(DlEnd::Done));
    }
    gtk::g_signal_handlers_disconnect_matched(d, 1 << 4, 0, 0, null_mut(), null_mut(), p);
    post(Ev::Download(u.tab, -1));
}

/// Keadaan unduhan saat ini, langsung dari mesin.
pub fn dl_read(op: &DownloadOp) -> DlRead {
    let u = &op.0;
    let (got, total) = unsafe {
        let r = gtk::webkit_download_get_response(u.d);
        (gtk::webkit_download_get_received_data_length(u.d), if r.is_null() { 0 } else { gtk::webkit_uri_response_get_content_length(r) })
    };
    DlRead { path: u.path.borrow().clone(), got: got as i64, total: total as i64, end: u.akhir.get() }
}

/// Alamat asal unduhan.
pub fn dl_url(op: &DownloadOp) -> String {
    unsafe { gtk::teks(gtk::webkit_uri_request_get_uri(gtk::webkit_download_get_request(op.0.d))) }
}

/// Tidak didukung (`CAN_PAUSE`).
pub fn dl_can_resume(_op: &DownloadOp) -> bool {
    false
}

// ---- keterangan ----

/// DNS sistem selalu dipakai (`CAN_DOH`).
pub fn dns_active() -> String {
    String::new()
}

/// Judul dan keterangan untuk halaman yang gagal dibuka. None bila navigasinya hanya dibatalkan
/// (misalnya berubah menjadi unduhan).
pub fn why_failed(code: i32) -> Option<(&'static str, &'static str)> {
    match code {
        TAK_DITEMUKAN => Some(("Alamat ini tidak ditemukan", "Periksa ejaannya, koneksi internet, atau pilihan DNS")),
        TERLALU_LAMA => Some(("Situs ini terlalu lama menjawab", "Coba lagi sebentar lagi")),
        TIDAK_AMAN => Some(("Koneksi ke situs ini tidak aman", "Sertifikatnya bermasalah, jadi Madify tidak membukanya")),
        TAK_TERHUBUNG => Some(("Situs ini tidak bisa dihubungi", "Periksa koneksi internet, lalu coba lagi")),
        BERHENTI => Some(("Halaman ini berhenti mendadak", "Muat ulang untuk membukanya lagi")),
        _ => None,
    }
}

/// Versi WebKitGTK yang terpasang; kosong bila tidak ada.
pub fn version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        if !gtk::ada_web() {
            return String::new();
        }
        unsafe { format!("{}.{}.{}", gtk::webkit_get_major_version(), gtk::webkit_get_minor_version(), gtk::webkit_get_micro_version()) }
    })
}

/// Nama proses, memori privatnya dalam byte, dan anak-anaknya.
fn proses(pid: u32) -> Option<(String, u64, Vec<u32>)> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let isi = |k: &str| status.lines().find_map(|l| l.strip_prefix(k)).map(str::trim).unwrap_or("");
    let kb: u64 = isi("RssAnon:").split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let anak = std::fs::read_dir(format!("/proc/{pid}/task")).into_iter().flatten().flatten()
        .filter_map(|t| std::fs::read_to_string(t.path().join("children")).ok())
        .flat_map(|s| s.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<u32>>())
        .collect();
    Some((isi("Name:").into(), kb * 1024, anak))
}

/// Memori tiap proses mesin web: semua keturunan proses ini.
pub fn memory_report(_env: Option<&Env>) -> Vec<(String, u64)> {
    let (_, b, mut antre) = proses(std::process::id()).unwrap_or_default();
    let mut out = vec![("Aplikasi Madify (Rust)".to_string(), b)];
    while let Some(pid) = antre.pop() {
        let Some((nama, b, anak)) = proses(pid) else { continue };
        // Nama proses di Linux dipotong 15 huruf. Aplikasi lain yang dibuka Madify
        // (pembuka berkas, misalnya) juga anaknya, tetapi bukan bagian mesin web.
        let nama = match nama.as_str() {
            "WebKitWebProces" => "Mesin web: halaman",
            "WebKitNetworkPr" => "Mesin web: jaringan/audio/penyimpanan",
            "WebKitGPUProces" => "Mesin web: grafis (GPU)",
            n if n.starts_with("WebKit") || n == "bwrap" || n == "xdg-dbus-proxy" => "Mesin web: lainnya",
            _ => continue,
        };
        antre.extend(anak);
        out.push((nama.into(), b));
    }
    out[1..].sort_by_key(|x| std::cmp::Reverse(x.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nama_unduhan_aman_dan_tidak_menimpa() {
        let d = std::env::temp_dir().join(format!("madify-uji-unduh-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(tujuan(&d, "a.zip"), d.join("a.zip"));
        std::fs::write(d.join("a.zip"), b"").unwrap();
        std::fs::write(d.join("a (1).zip"), b"").unwrap();
        assert_eq!(tujuan(&d, "a.zip"), d.join("a (2).zip"));
        // Nama dari server tidak boleh keluar folder atau menjadi berkas tersembunyi.
        assert_eq!(tujuan(&d, "../../.bashrc"), d.join("bashrc"));
        assert_eq!(tujuan(&d, ".."), d.join("unduhan"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn galat_webkit_dibedakan() {
        assert!(why_failed(kode_gagal("WebKitNetworkError", 302)).is_none());
        assert!(why_failed(kode_gagal("WebKitPolicyError", 102)).is_none());
        assert_eq!(kode_gagal("g-resolver-error-quark", 0), TAK_DITEMUKAN);
        assert_eq!(kode_gagal("g-tls-error-quark", 2), TIDAK_AMAN);
        assert_eq!(kode_gagal("g-io-error-quark", 39), TAK_TERHUBUNG);
    }

    #[test]
    fn aturan_blokir_mencakup_semua_domain() {
        let v: serde_json::Value = serde_json::from_str(&aturan()).unwrap();
        assert_eq!(v.as_array().unwrap().len(), BLOCKED.len());
        assert!(v[0]["trigger"]["url-filter"].as_str().unwrap().contains("doubleclick\\.net"));
    }
}
