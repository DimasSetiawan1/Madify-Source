//! Bilah "Cari di halaman" untuk Linux.
//!
//! Di Windows bilah ini bawaan WebView2; WebKitGTK hanya menyediakan pencarinya, jadi
//! kotaknya dibuat di sini dari widget GTK.

use super::*;

/// Kotak cari, tulisan jumlah, dan bilahnya; dibuat sekali lalu disembunyikan.
#[derive(Clone, Copy)]
struct Bilah {
    wadah: P,
    kotak: P,
    jumlah: P,
}

thread_local! {
    static BILAH: Cell<Option<Bilah>> = const { Cell::new(None) };
    /// Halaman yang sedang dicari.
    static HALAMAN: Cell<P> = const { Cell::new(null_mut()) };
}

/// Cari tanpa membedakan huruf besar, memutar lagi dari atas.
const PILIHAN: u32 = 1 | 1 << 4;

unsafe fn tulis(l: P, s: &str) {
    gtk::gtk_label_set_text(l, gtk::cstr(s).as_ptr());
}

unsafe extern "C" fn ketemu(_: P, n: u32, _: P) {
    if let Some(b) = BILAH.get() {
        tulis(b.jumlah, &trf("{} ditemukan", &[&n]));
    }
}

unsafe extern "C" fn nihil(_: P, _: P) {
    if let Some(b) = BILAH.get() {
        tulis(b.jumlah, tr("Tidak ditemukan"));
    }
}

unsafe extern "C" fn berubah(e: P, _: P) {
    let (w, Some(b)) = (HALAMAN.get(), BILAH.get()) else { return };
    if w.is_null() {
        return;
    }
    let f = gtk::webkit_web_view_get_find_controller(w);
    let t = gtk::gtk_entry_get_text(e);
    if *t == 0 {
        gtk::webkit_find_controller_search_finish(f);
        tulis(b.jumlah, "");
    } else {
        gtk::webkit_find_controller_search(f, t, PILIHAN, 1000);
    }
}

/// Hasil berikutnya, atau sebelumnya.
pub(super) fn lanjut(mundur: bool) {
    let w = HALAMAN.get();
    if !w.is_null() {
        unsafe {
            let f = gtk::webkit_web_view_get_find_controller(w);
            if mundur { gtk::webkit_find_controller_search_previous(f) } else { gtk::webkit_find_controller_search_next(f) }
        }
    }
}

unsafe extern "C" fn tekan_lanjut(_: P, mundur: P) {
    lanjut(!mundur.is_null());
}

unsafe extern "C" fn tombol(_: P, e: P, _: P) -> c_int {
    let (mut k, mut m) = (0, 0);
    gtk::gdk_event_get_keyval(e, &mut k);
    gtk::gdk_event_get_state(e, &mut m);
    match vk_dari_keyval(k).map(VIRTUAL_KEY) {
        Some(VK_ESCAPE) => tutup(),
        Some(VK_RETURN) => lanjut(m & 1 != 0),
        _ => return 0,
    }
    1
}

/// Sembunyikan bilah, hapus sorotan, dan kembalikan fokus ke halaman.
fn tutup() {
    let w = HALAMAN.replace(null_mut());
    let (false, Some(b)) = (w.is_null(), BILAH.get()) else { return };
    unsafe {
        let f = gtk::webkit_web_view_get_find_controller(w);
        gtk::webkit_find_controller_search_finish(f);
        for (o, h) in [(f, ketemu as P), (f, nihil as P), (w, halaman_hilang as P)] {
            gtk::g_signal_handlers_disconnect_matched(o, 8 /* fungsi */, 0, 0, null_mut(), h, null_mut());
        }
        gtk::gtk_widget_hide(b.wadah);
        if gtk::gtk_widget_get_visible(w) != 0 {
            SetFocus(Some(HWND(w)));
        }
    }
}

unsafe extern "C" fn tekan_tutup(_: P, _: P) {
    tutup();
}

/// Tab berganti atau ditutup: bilah milik halaman itu ikut hilang.
unsafe extern "C" fn halaman_hilang(_: P, _: P) {
    tutup();
}

unsafe fn buat() -> Option<Bilah> {
    if let Some(b) = BILAH.get() {
        return Some(b);
    }
    let wadah = gtk::gtk_box_new(0, 4);
    gtk::gtk_style_context_add_class(gtk::gtk_widget_get_style_context(wadah), c"madify-cari".as_ptr());
    gtk::gtk_widget_set_halign(wadah, 2);
    gtk::gtk_widget_set_valign(wadah, 1);
    let kotak = gtk::gtk_entry_new();
    gtk::gtk_entry_set_width_chars(kotak, 24);
    gtk::sambung(kotak, c"changed", berubah as P, null_mut());
    gtk::sambung(kotak, c"key-press-event", tombol as P, null_mut());
    let jumlah = gtk::gtk_label_new(c"".as_ptr());
    gtk::gtk_container_add(wadah, kotak);
    gtk::gtk_container_add(wadah, jumlah);
    for (ikon, ket, f, data) in [
        (c"go-up-symbolic", "Hasil sebelumnya", tekan_lanjut as P, 1 as P),
        (c"go-down-symbolic", "Hasil berikutnya", tekan_lanjut as P, null_mut()),
        (c"window-close-symbolic", "Tutup", tekan_tutup as P, null_mut()),
    ] {
        let t = gtk::gtk_button_new_from_icon_name(ikon.as_ptr(), 1);
        gtk::gtk_widget_set_tooltip_text(t, gtk::cstr(tr(ket)).as_ptr());
        gtk::sambung(t, c"clicked", f, data);
        gtk::gtk_container_add(wadah, t);
    }
    gtk::gtk_overlay_add_overlay(jendela::utama()?.papan, wadah);
    BILAH.set(Some(Bilah { wadah, kotak, jumlah }));
    BILAH.get()
}

/// Buka bilah untuk halaman web `w`, atau kembalikan fokus ke kotaknya.
pub(super) fn buka(w: P) {
    unsafe {
        let (Some(b), Some(papan)) = (buat(), jendela::utama().map(|u| u.papan)) else { return };
        if HALAMAN.get() != w {
            tutup();
            HALAMAN.set(w);
            let f = gtk::webkit_web_view_get_find_controller(w);
            gtk::sambung(f, c"found-text", ketemu as P, null_mut());
            gtk::sambung(f, c"failed-to-find-text", nihil as P, null_mut());
            gtk::sambung(w, c"unmap", halaman_hilang as P, null_mut());
            let (mut x, mut y) = (0, 0);
            gtk::gtk_widget_translate_coordinates(w, papan, 0, 0, &mut x, &mut y);
            gtk::gtk_widget_set_margin_top(b.wadah, y + 8);
            gtk::gtk_widget_set_margin_end(b.wadah, 24);
            gtk::gtk_entry_set_placeholder_text(b.kotak, gtk::cstr(tr("Cari di halaman")).as_ptr());
            tulis(b.jumlah, "");
            gtk::gtk_overlay_reorder_overlay(papan, b.wadah, -1);
            gtk::gtk_widget_show_all(b.wadah);
            berubah(b.kotak, null_mut());
        }
        gtk::gtk_widget_grab_focus(b.kotak);
    }
}
