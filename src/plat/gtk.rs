//! Ikatan langsung ke GTK 3, Pango/Cairo, WebKitGTK, dan libsoup milik sistem.
//!
//! Tidak ada crate tambahan: pustaka dibuka dengan `dlopen` saat dibutuhkan, lalu tiap
//! fungsi dicari sekali dengan `dlsym`. Akibatnya build tidak butuh paket pengembangan
//! GTK, dan program tetap bisa memberi pesan jelas di sistem yang tidak punya pustakanya.
//!
//! Semua penunjuk objek memakai satu tipe `P`; kepemilikan mengikuti dokumentasi GTK.
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::OnceLock;

/// Penunjuk objek apa pun milik GLib/GTK/WebKit.
pub type P = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Kotak { pub x: c_int, pub y: c_int, pub w: c_int, pub h: c_int }

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rgba { pub r: f64, pub g: f64, pub b: f64, pub a: f64 }

#[repr(C)]
pub struct GError { pub domain: u32, pub code: c_int, pub message: *const c_char }

/// `GValue`: 24 byte, tipe lalu isinya.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Nilai { tipe: usize, isi: [u64; 2] }

const G_BOOLEAN: usize = 5 << 2;
const G_UINT: usize = 7 << 2;
const G_STRING: usize = 16 << 2;
const G_OBJECT: usize = 20 << 2;

extern "C" {
    fn dlopen(nama: *const c_char, cara: c_int) -> P;
    fn dlsym(pegangan: P, nama: *const c_char) -> P;
}

/// Buka pustaka sistem ke ruang nama global; benar bila semuanya ada.
fn buka(nama: &[&CStr]) -> bool {
    const RTLD_LAZY_GLOBAL: c_int = 0x101;
    nama.iter().all(|n| !unsafe { dlopen(n.as_ptr(), RTLD_LAZY_GLOBAL) }.is_null())
}

/// Pustaka penggambar teks tersedia.
pub fn ada_teks() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| buka(&[c"libpangocairo-1.0.so.0", c"libpango-1.0.so.0", c"libcairo.so.2", c"libgobject-2.0.so.0", c"libglib-2.0.so.0"]))
}

/// Pembaca gambar sistem (JPG, BMP, dan lain-lain) tersedia.
pub fn ada_gambar() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| buka(&[c"libgdk_pixbuf-2.0.so.0", c"libgobject-2.0.so.0"]))
}

/// GTK 3 tersedia.
pub fn ada_gtk() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| ada_teks() && ada_gambar() && buka(&[c"libgio-2.0.so.0", c"libgdk-3.so.0", c"libgtk-3.so.0"]))
}

/// WebKitGTK 4.1 tersedia. Dibuka hanya saat situs pertama dibuka, karena pustakanya besar.
pub fn ada_web() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| ada_gtk() && buka(&[c"libjavascriptcoregtk-4.1.so.0", c"libwebkit2gtk-4.1.so.0"]) && ada_soup())
}

/// libsoup 3 (HTTP dan TLS) tersedia; selalu ada bersama WebKitGTK 4.1.
pub fn ada_soup() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| buka(&[c"libglib-2.0.so.0", c"libgobject-2.0.so.0", c"libgio-2.0.so.0", c"libsoup-3.0.so.0"]))
}

fn cari(tempat: &AtomicPtr<c_void>, nama: &str) -> P {
    let p = tempat.load(Ordering::Relaxed);
    if !p.is_null() {
        return p;
    }
    let c = CString::new(nama).unwrap_or_default();
    let p = unsafe { dlsym(null_mut(), c.as_ptr()) };
    if p.is_null() {
        // Pustakanya ada tetapi terlalu tua: melanjutkan berarti memanggil alamat nol.
        eprintln!("Madify: fungsi {nama} tidak ada di pustaka sistem ini.");
        std::process::abort();
    }
    tempat.store(p, Ordering::Relaxed);
    p
}

macro_rules! sistem {
    ($(fn $f:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => {$(
        #[allow(clippy::too_many_arguments)]
        pub unsafe fn $f($($a: $t),*) $(-> $r)? {
            static ALAMAT: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
            let f: unsafe extern "C" fn($($t),*) $(-> $r)? = std::mem::transmute(cari(&ALAMAT, stringify!($f)));
            f($($a),*)
        }
    )*};
}

type S = *const c_char;
type I = c_int;
type F = f64;

sistem! {
    // GLib dan GObject
    fn g_free(p: P);
    fn g_object_ref(o: P) -> P;
    fn g_object_ref_sink(o: P) -> P;
    fn g_object_unref(o: P);
    fn g_error_free(e: *mut GError);
    fn g_quark_to_string(q: u32) -> S;
    fn g_idle_add_full(pri: I, f: P, data: P, lepas: P) -> u32;
    fn g_timeout_add_full(pri: I, ms: u32, f: P, data: P, lepas: P) -> u32;
    fn g_source_remove(id: u32) -> I;
    fn g_signal_connect_data(o: P, nama: S, f: P, data: P, lepas: P, cara: I) -> u64;
    fn g_signal_handlers_disconnect_matched(o: P, apa: I, id: u32, q: u32, c: P, f: P, data: P) -> u32;
    fn g_object_set_property(o: P, nama: S, v: *const Nilai);
    fn g_object_new_with_properties(t: usize, n: u32, nama: *const S, v: *const Nilai) -> P;
    fn g_value_init(v: *mut Nilai, t: usize) -> *mut Nilai;
    fn g_value_set_boolean(v: *mut Nilai, on: I);
    fn g_value_set_uint(v: *mut Nilai, n: u32);
    fn g_value_set_string(v: *mut Nilai, s: S);
    fn g_value_set_object(v: *mut Nilai, o: P);
    fn g_value_unset(v: *mut Nilai);
    fn g_type_check_instance_is_a(o: P, t: usize) -> I;
    fn g_unix_signal_add(s: I, f: P, data: P) -> u32;
    fn g_set_prgname(s: S);
    fn g_get_user_special_dir(i: I) -> S;
    fn g_bytes_new(d: *const u8, n: usize) -> P;
    fn g_bytes_unref(b: P);
    fn g_settings_schema_source_get_default() -> P;
    fn g_settings_schema_source_lookup(s: P, id: S, naik: I) -> P;
    fn g_settings_schema_has_key(s: P, k: S) -> I;
    fn g_settings_schema_unref(s: P);
    fn g_settings_new(id: S) -> P;
    fn g_settings_get_string(s: P, k: S) -> *mut c_char;
    fn g_input_stream_read(s: P, buf: *mut u8, n: usize, batal: P, e: *mut *mut GError) -> isize;
    fn g_filename_to_uri(f: S, host: S, e: *mut *mut GError) -> *mut c_char;

    // Cairo
    fn cairo_image_surface_create_for_data(d: *mut u8, fmt: I, w: I, h: I, stride: I) -> P;
    fn cairo_surface_set_device_scale(s: P, x: F, y: F);
    fn cairo_surface_destroy(s: P);
    fn cairo_surface_flush(s: P);
    fn cairo_surface_write_to_png_stream(s: P, f: P, data: P) -> I;
    fn cairo_create(s: P) -> P;
    fn cairo_destroy(c: P);
    fn cairo_set_source_surface(c: P, s: P, x: F, y: F);
    fn cairo_set_source_rgba(c: P, r: F, g: F, b: F, a: F);
    fn cairo_paint(c: P);
    fn cairo_move_to(c: P, x: F, y: F);
    fn cairo_line_to(c: P, x: F, y: F);
    fn cairo_curve_to(c: P, a: F, b: F, d: F, e: F, x: F, y: F);
    fn cairo_arc(c: P, x: F, y: F, r: F, a: F, b: F);
    fn cairo_new_sub_path(c: P);
    fn cairo_close_path(c: P);
    fn cairo_clip(c: P);
    fn cairo_fill(c: P);
    fn cairo_stroke(c: P);
    fn cairo_translate(c: P, x: F, y: F);
    fn cairo_scale(c: P, x: F, y: F);
    fn cairo_set_line_width(c: P, w: F);
    fn cairo_set_line_cap(c: P, v: I);
    fn cairo_set_line_join(c: P, v: I);

    // Pango
    fn pango_cairo_font_map_get_default() -> P;
    fn pango_font_map_create_context(m: P) -> P;
    fn pango_layout_new(c: P) -> P;
    fn pango_layout_set_text(l: P, s: *const u8, n: I);
    fn pango_layout_set_font_description(l: P, d: P);
    fn pango_layout_set_width(l: P, w: I);
    fn pango_layout_set_ellipsize(l: P, m: I);
    fn pango_layout_set_wrap(l: P, m: I);
    fn pango_layout_set_single_paragraph_mode(l: P, on: I);
    fn pango_layout_get_pixel_size(l: P, w: *mut I, h: *mut I);
    fn pango_cairo_show_layout(c: P, l: P);
    fn pango_font_description_new() -> P;
    fn pango_font_description_free(d: P);
    fn pango_font_description_set_family(d: P, s: S);
    fn pango_font_description_set_weight(d: P, w: I);
    fn pango_font_description_set_absolute_size(d: P, v: F);
    fn pango_attr_list_new() -> P;
    fn pango_attr_list_insert(l: P, a: P);
    fn pango_attr_list_unref(l: P);
    fn pango_attr_size_new_absolute(v: I) -> P;

    // GdkPixbuf
    fn gdk_pixbuf_new_from_file(f: S, e: *mut *mut GError) -> P;
    fn gdk_pixbuf_get_width(p: P) -> I;
    fn gdk_pixbuf_get_height(p: P) -> I;
    fn gdk_pixbuf_get_rowstride(p: P) -> I;
    fn gdk_pixbuf_get_n_channels(p: P) -> I;
    fn gdk_pixbuf_get_pixels(p: P) -> *const u8;
    fn gdk_pixbuf_loader_new() -> P;
    fn gdk_pixbuf_loader_write(l: P, d: *const u8, n: usize, e: *mut *mut GError) -> I;
    fn gdk_pixbuf_loader_close(l: P, e: *mut *mut GError) -> I;
    fn gdk_pixbuf_loader_get_pixbuf(l: P) -> P;

    // GDK
    fn gdk_display_get_default() -> P;
    fn gdk_display_get_default_seat(d: P) -> P;
    fn gdk_display_get_n_monitors(d: P) -> I;
    fn gdk_display_get_monitor(d: P, i: I) -> P;
    fn gdk_monitor_get_geometry(m: P, r: *mut Kotak);
    fn gdk_seat_get_pointer(s: P) -> P;
    fn gdk_screen_get_default() -> P;
    fn gdk_screen_get_resolution(s: P) -> F;
    fn gdk_window_get_device_position(w: P, d: P, x: *mut I, y: *mut I, m: *mut u32) -> P;
    fn gdk_window_get_state(w: P) -> u32;
    fn gdk_atom_intern(s: S, ada: I) -> P;
    fn gdk_event_get_coords(e: P, x: *mut F, y: *mut F) -> I;
    fn gdk_event_get_root_coords(e: P, x: *mut F, y: *mut F) -> I;
    fn gdk_event_get_button(e: P, b: *mut u32) -> I;
    fn gdk_event_get_state(e: P, s: *mut u32) -> I;
    fn gdk_event_get_keyval(e: P, k: *mut u32) -> I;
    fn gdk_event_get_scroll_direction(e: P, d: *mut I) -> I;
    fn gdk_event_get_scroll_deltas(e: P, x: *mut F, y: *mut F) -> I;
    fn gdk_event_get_time(e: P) -> u32;
    fn gdk_event_get_event_type(e: P) -> I;

    // GTK
    fn gtk_init_check(n: *mut I, v: *mut P) -> I;
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_window_new(t: I) -> P;
    fn gtk_window_set_title(w: P, s: S);
    fn gtk_window_get_title(w: P) -> S;
    fn gtk_window_set_titlebar(w: P, t: P);
    fn gtk_window_set_default_size(w: P, x: I, y: I);
    fn gtk_window_set_icon(w: P, p: P);
    fn gtk_window_set_default_icon(p: P);
    fn gtk_window_set_transient_for(w: P, i: P);
    fn gtk_window_set_position(w: P, cara: I);
    fn gtk_window_move(w: P, x: I, y: I);
    fn gtk_window_get_position(w: P, x: *mut I, y: *mut I);
    fn gtk_window_get_size(w: P, x: *mut I, y: *mut I);
    fn gtk_window_present(w: P);
    fn gtk_window_iconify(w: P);
    fn gtk_window_maximize(w: P);
    fn gtk_window_unmaximize(w: P);
    fn gtk_window_fullscreen(w: P);
    fn gtk_window_unfullscreen(w: P);
    fn gtk_window_is_active(w: P) -> I;
    fn gtk_window_get_focus(w: P) -> P;
    fn gtk_window_begin_move_drag(w: P, b: I, x: I, y: I, t: u32);
    fn gtk_container_add(c: P, w: P);
    fn gtk_overlay_new() -> P;
    fn gtk_overlay_add_overlay(o: P, w: P);
    fn gtk_overlay_reorder_overlay(o: P, w: P, i: I);
    fn gtk_drawing_area_new() -> P;
    fn gtk_entry_new() -> P;
    fn gtk_entry_get_text(e: P) -> S;
    fn gtk_entry_set_placeholder_text(e: P, s: S);
    fn gtk_box_new(arah: I, sela: I) -> P;
    fn gtk_label_new(s: S) -> P;
    fn gtk_label_set_text(l: P, s: S);
    fn gtk_button_new_from_icon_name(s: S, ukuran: I) -> P;
    fn gtk_widget_set_tooltip_text(w: P, s: S);
    fn gtk_widget_set_halign(w: P, v: I);
    fn gtk_widget_set_valign(w: P, v: I);
    fn gtk_widget_set_margin_top(w: P, v: I);
    fn gtk_widget_set_margin_end(w: P, v: I);
    fn gtk_widget_translate_coordinates(w: P, ke: P, x: I, y: I, kx: *mut I, ky: *mut I) -> I;
    fn gtk_entry_set_text(e: P, s: S);
    fn gtk_entry_set_attributes(e: P, a: P);
    fn gtk_entry_set_has_frame(e: P, on: I);
    fn gtk_entry_set_width_chars(e: P, n: I);
    fn gtk_entry_grab_focus_without_selecting(e: P);
    fn gtk_editable_select_region(e: P, a: I, b: I);
    fn gtk_editable_get_selection_bounds(e: P, a: *mut I, b: *mut I) -> I;
    fn gtk_editable_get_position(e: P) -> I;
    fn gtk_editable_delete_text(e: P, a: I, b: I);
    fn gtk_widget_show(w: P);
    fn gtk_widget_show_all(w: P);
    fn gtk_widget_hide(w: P);
    fn gtk_widget_set_no_show_all(w: P, on: I);
    fn gtk_widget_set_visible(w: P, on: I);
    fn gtk_widget_get_visible(w: P) -> I;
    fn gtk_widget_get_mapped(w: P) -> I;
    fn gtk_widget_destroy(w: P);
    fn gtk_widget_queue_draw(w: P);
    fn gtk_widget_queue_resize(w: P);
    fn gtk_widget_grab_focus(w: P);
    fn gtk_widget_set_can_focus(w: P, on: I);
    fn gtk_widget_set_size_request(w: P, x: I, y: I);
    fn gtk_widget_get_preferred_size(w: P, min: *mut [I; 2], nat: *mut [I; 2]);
    fn gtk_widget_get_scale_factor(w: P) -> I;
    fn gtk_widget_get_window(w: P) -> P;
    fn gtk_widget_get_toplevel(w: P) -> P;
    fn gtk_widget_add_events(w: P, e: I);
    fn gtk_widget_get_style_context(w: P) -> P;
    fn gtk_style_context_add_class(c: P, s: S);
    fn gtk_style_context_add_provider_for_screen(s: P, p: P, pri: u32);
    fn gtk_css_provider_new() -> P;
    fn gtk_css_provider_load_from_data(p: P, s: S, n: isize, e: *mut *mut GError) -> I;
    fn gtk_settings_get_default() -> P;
    fn gtk_clipboard_get(a: P) -> P;
    fn gtk_clipboard_set_text(c: P, s: S, n: I);
    fn gtk_clipboard_store(c: P);
    fn gtk_dialog_run(d: P) -> I;
    fn gtk_dialog_add_button(d: P, s: S, r: I) -> P;
    fn gtk_file_chooser_native_new(t: S, w: P, a: I, ok: S, no: S) -> P;
    fn gtk_native_dialog_run(d: P) -> I;
    fn gtk_file_chooser_get_filename(d: P) -> *mut c_char;
    fn gtk_file_filter_new() -> P;
    fn gtk_file_filter_set_name(f: P, s: S);
    fn gtk_file_filter_add_mime_type(f: P, s: S);
    fn gtk_file_chooser_add_filter(c: P, f: P);

    // libsoup
    fn soup_session_new() -> P;
    fn soup_session_set_timeout(s: P, n: u32);
    fn soup_session_set_user_agent(s: P, a: S);
    fn soup_session_send(s: P, m: P, batal: P, e: *mut *mut GError) -> P;
    fn soup_message_new(cara: S, url: S) -> P;
    fn soup_message_get_request_headers(m: P) -> P;
    fn soup_message_get_status(m: P) -> I;
    fn soup_message_set_request_body_from_bytes(m: P, tipe: S, b: P);
    fn soup_message_headers_append(h: P, k: S, v: S);
    fn soup_message_headers_get_one(h: P, k: S) -> S;

    // JavaScriptCore
    fn jsc_value_is_string(v: P) -> I;
    fn jsc_value_is_undefined(v: P) -> I;
    fn jsc_value_to_string(v: P) -> *mut c_char;
    fn jsc_value_to_json(v: P, spasi: u32) -> *mut c_char;

    // WebKitGTK
    fn webkit_get_major_version() -> u32;
    fn webkit_get_minor_version() -> u32;
    fn webkit_get_micro_version() -> u32;
    fn webkit_web_view_get_type() -> usize;
    fn webkit_web_view_get_find_controller(w: P) -> P;
    fn webkit_find_controller_search(f: P, s: S, pilihan: u32, maks: u32);
    fn webkit_find_controller_search_next(f: P);
    fn webkit_find_controller_search_previous(f: P);
    fn webkit_find_controller_search_finish(f: P);
    fn webkit_website_data_manager_get_type() -> usize;
    fn webkit_website_data_manager_clear(m: P, apa: u32, sejak: i64, batal: P, f: P, data: P);
    fn webkit_web_context_new_with_website_data_manager(m: P) -> P;
    fn webkit_web_context_new_ephemeral() -> P;
    fn webkit_web_context_get_website_data_manager(c: P) -> P;
    fn webkit_web_context_get_cookie_manager(c: P) -> P;
    fn webkit_web_context_set_favicon_database_directory(c: P, d: S);
    fn webkit_web_context_set_preferred_languages(c: P, l: *const S);
    fn webkit_web_context_set_sandbox_enabled(c: P, on: I);
    fn webkit_cookie_manager_set_persistent_storage(m: P, f: S, cara: I);
    fn webkit_user_content_manager_new() -> P;
    fn webkit_user_content_manager_add_script(m: P, s: P);
    fn webkit_user_content_manager_remove_all_scripts(m: P);
    fn webkit_user_content_manager_add_filter(m: P, f: P);
    fn webkit_user_content_manager_remove_all_filters(m: P);
    fn webkit_user_script_new(s: S, bingkai: I, kapan: I, ya: *const S, tidak: *const S) -> P;
    fn webkit_user_script_unref(s: P);
    fn webkit_user_content_filter_ref(f: P) -> P;
    fn webkit_user_content_filter_unref(f: P);
    fn webkit_user_content_filter_store_new(d: S) -> P;
    fn webkit_user_content_filter_store_save(s: P, id: S, isi: P, batal: P, f: P, data: P);
    fn webkit_user_content_filter_store_save_finish(s: P, r: P, e: *mut *mut GError) -> P;
    fn webkit_settings_new() -> P;
    fn webkit_web_view_new_with_related_view(v: P) -> P;
    fn webkit_web_view_load_uri(v: P, u: S);
    fn webkit_web_view_get_uri(v: P) -> S;
    fn webkit_web_view_get_title(v: P) -> S;
    fn webkit_web_view_go_back(v: P);
    fn webkit_web_view_go_forward(v: P);
    fn webkit_web_view_can_go_back(v: P) -> I;
    fn webkit_web_view_can_go_forward(v: P) -> I;
    fn webkit_web_view_reload(v: P);
    fn webkit_web_view_stop_loading(v: P);
    fn webkit_web_view_is_loading(v: P) -> I;
    fn webkit_web_view_is_playing_audio(v: P) -> I;
    fn webkit_web_view_set_is_muted(v: P, on: I);
    fn webkit_web_view_get_favicon(v: P) -> P;
    fn webkit_web_view_get_zoom_level(v: P) -> F;
    fn webkit_web_view_set_zoom_level(v: P, z: F);
    fn webkit_web_view_set_background_color(v: P, c: *const Rgba);
    fn webkit_web_view_get_back_forward_list(v: P) -> P;
    fn webkit_web_view_get_window_properties(v: P) -> P;
    fn webkit_window_properties_get_geometry(p: P, r: *mut Kotak);
    fn webkit_web_view_evaluate_javascript(v: P, s: S, n: isize, dunia: S, asal: S, batal: P, f: P, data: P);
    fn webkit_web_view_evaluate_javascript_finish(v: P, r: P, e: *mut *mut GError) -> P;
    fn webkit_web_view_call_async_javascript_function(v: P, s: S, n: isize, arg: P, dunia: S, asal: S, batal: P, f: P, data: P);
    fn webkit_web_view_call_async_javascript_function_finish(v: P, r: P, e: *mut *mut GError) -> P;
    fn webkit_print_operation_new(v: P) -> P;
    fn webkit_print_operation_run_dialog(o: P, w: P) -> I;
    fn webkit_navigation_action_get_request(a: P) -> P;
    fn webkit_navigation_action_get_navigation_type(a: P) -> I;
    fn webkit_navigation_action_get_mouse_button(a: P) -> u32;
    fn webkit_navigation_action_get_modifiers(a: P) -> u32;
    fn webkit_navigation_action_is_user_gesture(a: P) -> I;
    fn webkit_navigation_policy_decision_get_navigation_action(d: P) -> P;
    fn webkit_response_policy_decision_get_response(d: P) -> P;
    fn webkit_response_policy_decision_is_mime_type_supported(d: P) -> I;
    fn webkit_policy_decision_ignore(d: P);
    fn webkit_policy_decision_download(d: P);
    fn webkit_uri_request_get_uri(r: P) -> S;
    fn webkit_uri_response_get_http_headers(r: P) -> P;
    fn webkit_uri_response_get_content_length(r: P) -> u64;
    fn webkit_permission_request_allow(r: P);
    fn webkit_permission_request_deny(r: P);
    fn webkit_geolocation_permission_request_get_type() -> usize;
    fn webkit_notification_permission_request_get_type() -> usize;
    fn webkit_user_media_permission_request_get_type() -> usize;
    fn webkit_download_get_request(d: P) -> P;
    fn webkit_download_get_response(d: P) -> P;
    fn webkit_download_get_web_view(d: P) -> P;
    fn webkit_download_get_received_data_length(d: P) -> u64;
    fn webkit_download_set_destination(d: P, f: S);
    fn webkit_download_cancel(d: P);
}

/// Kotak pesan GTK. Fungsi aslinya berparameter bebas, jadi dipanggil terpisah dari daftar di atas.
pub unsafe fn dialog_pesan(induk: P, jenis: c_int, tombol: c_int, teks: &str) -> P {
    static ALAMAT: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
    let f: unsafe extern "C" fn(P, c_int, c_int, c_int, *const c_char, ...) -> P =
        std::mem::transmute(cari(&ALAMAT, "gtk_message_dialog_new"));
    let t = cstr(teks);
    f(induk, 3 /* modal, ikut induk */, jenis, tombol, c"%s".as_ptr(), t.as_ptr())
}

/// Teks untuk C. Byte nol di tengah memotong teks, bukan membuat panik.
pub fn cstr(s: &str) -> CString {
    CString::new(s.split('\0').next().unwrap_or("")).unwrap_or_default()
}

/// Teks dari C yang tetap dimiliki pihak sana; penunjuk nol menjadi teks kosong.
pub unsafe fn teks(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

/// Teks dari C yang harus dilepas pemanggil.
pub unsafe fn ambil_teks(p: *mut c_char) -> String {
    let s = teks(p);
    if !p.is_null() {
        g_free(p as P);
    }
    s
}

/// Ambil isi galat lalu lepaskan: (domain, kode, pesan).
pub unsafe fn ambil_galat(e: *mut GError) -> (String, c_int, String) {
    if e.is_null() {
        return (String::new(), 0, String::new());
    }
    let out = baca_galat(e);
    g_error_free(e);
    out
}

/// Isi galat yang tetap dimiliki pihak sana.
pub unsafe fn baca_galat(e: *const GError) -> (String, c_int, String) {
    (teks(g_quark_to_string((*e).domain)), (*e).code, teks((*e).message))
}

/// Nilai properti yang dipakai Madify.
pub enum Isi<'a> { Ya(bool), Angka(u32), Teks(&'a str), Objek(P) }

unsafe fn nilai(i: &Isi) -> Nilai {
    let mut v = Nilai::default();
    match i {
        Isi::Ya(on) => { g_value_init(&mut v, G_BOOLEAN); g_value_set_boolean(&mut v, *on as c_int) }
        Isi::Angka(n) => { g_value_init(&mut v, G_UINT); g_value_set_uint(&mut v, *n) }
        Isi::Teks(s) => { g_value_init(&mut v, G_STRING); g_value_set_string(&mut v, cstr(s).as_ptr()) }
        Isi::Objek(o) => { g_value_init(&mut v, G_OBJECT); g_value_set_object(&mut v, *o) }
    }
    v
}

/// Setel satu properti objek.
pub unsafe fn setel(o: P, nama: &CStr, i: Isi) {
    let mut v = nilai(&i);
    g_object_set_property(o, nama.as_ptr(), &v);
    g_value_unset(&mut v);
}

/// Buat objek dengan properti yang hanya bisa diisi saat dibuat.
pub unsafe fn buat(tipe: usize, isi: &[(&CStr, Isi)]) -> P {
    let nama: Vec<S> = isi.iter().map(|(n, _)| n.as_ptr()).collect();
    let mut v: Vec<Nilai> = isi.iter().map(|(_, i)| nilai(i)).collect();
    let o = g_object_new_with_properties(tipe, v.len() as u32, nama.as_ptr(), v.as_ptr());
    v.iter_mut().for_each(|v| g_value_unset(v));
    o
}

/// Sambungkan kejadian. `f` wajib `extern "C"` dengan bentuk yang sesuai dokumentasinya.
pub unsafe fn sambung(o: P, nama: &CStr, f: P, data: P) {
    g_signal_connect_data(o, nama.as_ptr(), f, data, null_mut(), 0);
}

/// Baca gambar dengan pustaka sistem: (lebar, tinggi, piksel ARGB tanpa pra-kali alfa).
pub fn baca_gambar(path: &std::path::Path) -> Option<(i32, i32, Vec<u32>)> {
    if !ada_gambar() {
        return None;
    }
    unsafe {
        let mut e = null_mut();
        let p = gdk_pixbuf_new_from_file(cstr(path.to_str()?).as_ptr(), &mut e);
        if p.is_null() {
            ambil_galat(e);
            return None;
        }
        let (w, h) = (gdk_pixbuf_get_width(p), gdk_pixbuf_get_height(p));
        let (baris, n) = (gdk_pixbuf_get_rowstride(p) as usize, gdk_pixbuf_get_n_channels(p) as usize);
        let d = gdk_pixbuf_get_pixels(p);
        let mut px = Vec::with_capacity(w as usize * h as usize);
        for y in 0..h as usize {
            for x in 0..w as usize {
                let at = d.add(y * baris + x * n);
                let a = if n == 4 { *at.add(3) } else { 0xff };
                px.push(u32::from_be_bytes([a, *at, *at.add(1), *at.add(2)]));
            }
        }
        g_object_unref(p);
        Some((w, h, px))
    }
}
