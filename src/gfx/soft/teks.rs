//! Teks dan ikon untuk backend non-Windows, digambar Pango dan Cairo milik sistem.
//!
//! Semua fungsi mengembalikan "tidak" bila pustakanya tidak ada, supaya pemanggil
//! memakai font bitmap. Ikon tidak memakai font: di Windows bentuknya dari "Segoe
//! Fluent Icons" yang tidak ada di Linux, jadi garisnya disimpan di `IKON`.
use super::{DrawTextFormat, Font, CENTER, RIGHT};
use crate::gfx::soft_raster::Bitmap;
use crate::plat::gtk::{self, P};
use crate::plat::{height, width, Rect};
use std::ptr::null_mut;

/// Keluarga font berurutan; yang pertama terpasang dipakai. Huruf Han dicari Pango sendiri.
pub const KELUARGA: &str = "Segoe UI,Inter,Noto Sans,Ubuntu,Cantarell,sans-serif";

thread_local! {
    static KONTEKS: P = if gtk::ada_teks() {
        unsafe { gtk::pango_font_map_create_context(gtk::pango_cairo_font_map_get_default()) }
    } else {
        null_mut()
    };
}

/// Susun teks lalu serahkan tata letaknya ke `f`. `lebar` = batas piksel, `baris` = boleh dibungkus.
fn susun<T>(s: &str, font: &Font, lebar: Option<i32>, baris: bool, f: impl FnOnce(P, i32, i32) -> T) -> Option<T> {
    let c = KONTEKS.with(|c| *c);
    if c.is_null() {
        return None;
    }
    unsafe {
        let l = gtk::pango_layout_new(c);
        let d = gtk::pango_font_description_new();
        gtk::pango_font_description_set_family(d, gtk::cstr(KELUARGA).as_ptr());
        gtk::pango_font_description_set_weight(d, font.weight);
        gtk::pango_font_description_set_absolute_size(d, font.px as f64 * 1024.0);
        gtk::pango_layout_set_font_description(l, d);
        gtk::pango_layout_set_text(l, s.as_ptr(), s.len() as i32);
        if let Some(w) = lebar {
            gtk::pango_layout_set_width(l, w.max(0) * 1024);
        }
        if baris {
            gtk::pango_layout_set_wrap(l, 2 /* kata, lalu huruf */);
        } else {
            gtk::pango_layout_set_single_paragraph_mode(l, 1);
            if lebar.is_some() {
                gtk::pango_layout_set_ellipsize(l, 3 /* di ujung */);
            }
        }
        let (mut w, mut h) = (0, 0);
        gtk::pango_layout_get_pixel_size(l, &mut w, &mut h);
        let out = f(l, w, h);
        gtk::pango_font_description_free(d);
        gtk::g_object_unref(l);
        Some(out)
    }
}

/// Gambar ke bitmap lewat Cairo, dipotong ke `r`.
unsafe fn lukis(b: &mut Bitmap, r: &Rect, rgb: u32, f: impl FnOnce(P)) {
    let s = gtk::cairo_image_surface_create_for_data(b.px.as_mut_ptr() as *mut u8, 0 /* ARGB32 */, b.w, b.h, b.w * 4);
    let c = gtk::cairo_create(s);
    for (x, y) in [(r.left, r.top), (r.right, r.top), (r.right, r.bottom), (r.left, r.bottom)] {
        gtk::cairo_line_to(c, x as f64, y as f64);
    }
    gtk::cairo_clip(c);
    let k = |sh: u32| (rgb >> sh & 0xff) as f64 / 255.0;
    gtk::cairo_set_source_rgba(c, k(16), k(8), k(0), 1.0);
    f(c);
    gtk::cairo_destroy(c);
    gtk::cairo_surface_flush(s);
    gtk::cairo_surface_destroy(s);
}

/// Satu baris teks; benar bila sudah tergambar.
pub fn gambar(b: &mut Bitmap, s: &str, r: &Rect, font: &Font, rgb: u32, align: DrawTextFormat) -> bool {
    if width(r) <= 0 || height(r) <= 0 {
        return true;
    }
    let mut huruf = s.chars();
    if let (true, Some(c), None) = (font.icon, huruf.next(), huruf.next()) {
        if let (true, Some(jalur)) = (gtk::ada_teks(), ikon(c as u32)) {
            unsafe { gambar_ikon(b, jalur, r, font.px, rgb, align) };
            return true;
        }
    }
    susun(s, font, Some(width(r)), false, |l, w, h| unsafe {
        let x = match align {
            CENTER => r.left + (width(r) - w) / 2,
            RIGHT => r.right - w,
            _ => r.left,
        };
        // Baris yang lebih tinggi dari kotaknya tetap utuh ke atas dan bawah, seperti GDI.
        let y = r.top + (height(r) - h).div_euclid(2);
        let area = Rect { top: r.top.min(y), bottom: r.bottom.max(y + h), ..*r };
        lukis(b, &area, rgb, |c| {
            gtk::cairo_move_to(c, x as f64, y as f64);
            gtk::pango_cairo_show_layout(c, l);
        });
    })
    .is_some()
}

/// Teks berbaris-baris; benar bila sudah tergambar.
pub fn gambar_paragraf(b: &mut Bitmap, s: &str, r: &Rect, font: &Font, rgb: u32) -> bool {
    susun(s, font, Some(width(r)), true, |l, _, _| unsafe {
        lukis(b, r, rgb, |c| {
            gtk::cairo_move_to(c, r.left as f64, r.top as f64);
            gtk::pango_cairo_show_layout(c, l);
        });
    })
    .is_some()
}

/// Ukuran teks (lebar, tinggi); dengan `lebar`, setelah dibungkus.
pub fn ukuran(s: &str, font: &Font, lebar: Option<i32>) -> Option<(i32, i32)> {
    susun(s, font, lebar, lebar.is_some(), |_, w, h| (w, h))
}

unsafe fn gambar_ikon(b: &mut Bitmap, jalur: &str, r: &Rect, px: i32, rgb: u32, align: DrawTextFormat) {
    let k = px as f64 / 16.0;
    let x = match align {
        CENTER => r.left as f64 + (width(r) - px) as f64 / 2.0,
        RIGHT => (r.right - px) as f64,
        _ => r.left as f64,
    };
    let y = r.top as f64 + (height(r) - px) as f64 / 2.0;
    lukis(b, r, rgb, |c| {
        gtk::cairo_translate(c, x, y);
        gtk::cairo_scale(c, k, k);
        gtk::cairo_set_line_width(c, 1.25f64.max(1.0 / k));
        gtk::cairo_set_line_cap(c, 1);
        gtk::cairo_set_line_join(c, 1);
        for (cmd, a) in urai(jalur) {
            match cmd {
                'M' => gtk::cairo_move_to(c, a[0], a[1]),
                'L' => gtk::cairo_line_to(c, a[0], a[1]),
                'C' => gtk::cairo_curve_to(c, a[0], a[1], a[2], a[3], a[4], a[5]),
                'O' => {
                    gtk::cairo_new_sub_path(c);
                    gtk::cairo_arc(c, a[0], a[1], a[2], 0.0, std::f64::consts::TAU);
                }
                _ => gtk::cairo_close_path(c),
            }
        }
        if jalur.starts_with('*') { gtk::cairo_fill(c) } else { gtk::cairo_stroke(c) }
    });
}

/// Urai garis ikon: perintah SVG mutlak `M L H V C Z`, ditambah `O x y r` untuk lingkaran.
/// Awalan `*` berarti diisi penuh. `H` dan `V` dikembalikan sebagai `L`.
fn urai(s: &str) -> Vec<(char, [f64; 6])> {
    let mut out: Vec<(char, [f64; 6])> = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    let mut sisa = s.trim_start_matches('*');
    while let Some(cmd) = sisa.chars().next() {
        let isi = &sisa[1..];
        let n = isi.find(|c: char| c.is_ascii_uppercase()).unwrap_or(isi.len());
        let mut a = [0.0; 6];
        for (d, v) in a.iter_mut().zip(isi[..n].split_ascii_whitespace()) {
            *d = v.parse().unwrap_or(0.0);
        }
        sisa = &isi[n..];
        let cmd = match cmd {
            'H' => { a[1] = y; 'L' }
            'V' => { a = [x, a[0], 0.0, 0.0, 0.0, 0.0]; 'L' }
            c => c,
        };
        match cmd {
            'C' => (x, y) = (a[4], a[5]),
            'M' | 'L' => (x, y) = (a[0], a[1]),
            _ => {}
        }
        out.push((cmd, a));
    }
    out
}

fn ikon(kode: u32) -> Option<&'static str> {
    IKON.iter().find(|i| i.0 == kode).map(|i| i.1)
}

/// Garis ikon pada kotak 16 x 16, menurut kode glyph "Segoe Fluent Icons" yang dipakai UI.
const IKON: [(u32, &str); 64] = [
    (0xE706, "O8 8 3M8 1.5V3M8 13V14.5M1.5 8H3M13 8H14.5M3.4 3.4L4.5 4.5M11.5 11.5L12.6 12.6M3.4 12.6L4.5 11.5M11.5 4.5L12.6 3.4"),
    (0xE708, "M13 9.5C12 12.3 9 14 6 12.8C3 11.5 1.8 8 3.3 5.2C4 3.9 5.2 3 6.5 2.6C5.6 5 6.2 7.5 8 9C9.5 10.2 11.3 10.3 13 9.5Z"),
    (0xE70F, "M11 2.5L13.5 5L5.5 13L2.5 13.5L3 10.5ZM9.3 4.2L11.8 6.7"),
    (0xE710, "M8 2.5V13.5M2.5 8H13.5"),
    (0xE711, "M3.5 3.5L12.5 12.5M12.5 3.5L3.5 12.5"),
    (0xE712, "*O3.3 8 1.15O8 8 1.15O12.7 8 1.15"),
    (0xE713, "O8 8 2O8 8 4.8M8 1.4V3.2M8 12.8V14.6M1.4 8H3.2M12.8 8H14.6M3.3 3.3L4.6 4.6M11.4 11.4L12.7 12.7M3.3 12.7L4.6 11.4M11.4 4.6L12.7 3.3"),
    (0xE716, "O6 5.5 2.5M1.5 13C1.5 10.5 3.5 9.5 6 9.5C8.5 9.5 10.5 10.5 10.5 13M10.5 3.2C12 3.4 12.8 4.4 12.8 5.6C12.8 6.8 12 7.7 10.8 8M12 9.6C13.6 10 14.5 11.2 14.5 13"),
    (0xE718, "M6 2H10M6.7 2V6.5L4.5 9H11.5L9.3 6.5V2M8 9V14"),
    (0xE719, "M3 5H13V13.5H3ZM5.5 7V4C5.5 2.6 6.6 1.7 8 1.7C9.4 1.7 10.5 2.6 10.5 4V7"),
    (0xE721, "O7 7 4.3M10.2 10.2L14 14"),
    (0xE727, "M1.5 7H14.5M4 7L5 2.8H11L12 7O4.8 11 2.1O11.2 11 2.1M6.9 10.8H9.1"),
    (0xE72A, "M2.5 8H13.5M9 3.5L13.5 8L9 12.5"),
    (0xE72B, "M13.5 8H2.5M7 3.5L2.5 8L7 12.5"),
    (0xE72C, "M13 8C13 10.8 10.8 13 8 13C5.2 13 3 10.8 3 8C3 5.2 5.2 3 8 3C10 3 11.7 4.1 12.5 5.7M12.8 2.5V5.9H9.4"),
    (0xE72D, "M9.5 2.3L13.7 6L9.5 9.7V7.6C6.5 7.6 4.7 8.6 3.7 10.6C3.9 7.2 6 4.7 9.5 4.5ZM2.3 6V13.7H12.5V11.5"),
    (0xE72E, "M3.5 7H12.5V13.5H3.5ZM5.3 7V5C5.3 3.3 6.5 2.2 8 2.2C9.5 2.2 10.7 3.3 10.7 5V7"),
    (0xE733, "O8 8 5.8M3.9 3.9L12.1 12.1"),
    (0xE734, "M8 1.8L9.9 5.9L14.3 6.4L11 9.4L11.9 13.8L8 11.6L4.1 13.8L5 9.4L1.7 6.4L6.1 5.9Z"),
    (0xE735, "*M8 1.2L10.1 5.6L14.9 6.1L11.3 9.4L12.3 14.2L8 11.8L3.7 14.2L4.7 9.4L1.1 6.1L5.9 5.6Z"),
    (0xE736, "M8 4C6.5 2.8 4 2.6 1.8 3V12.5C4 12.1 6.5 12.3 8 13.5C9.5 12.3 12 12.1 14.2 12.5V3C12 2.6 9.5 2.8 8 4ZM8 4V13.5"),
    (0xE738, "M3 8H13"),
    (0xE73E, "M2.5 8.5L6.3 12.3L13.5 4.5"),
    (0xE740, "M9.5 2.5H13.5V6.5M13.5 2.5L9.3 6.7M6.5 13.5H2.5V9.5M2.5 13.5L6.7 9.3"),
    (0xE749, "M4.5 6V2H11.5V6M4.5 11.5H2V6H14V11.5H11.5M4.5 9.5H11.5V14H4.5Z"),
    (0xE74D, "M2.5 4H13.5M6 4V2.3H10V4M3.8 4L4.6 14H11.4L12.2 4M6.6 6.5V11.5M9.4 6.5V11.5"),
    (0xE74F, "M2 6H4.5L8 3V13L4.5 10H2ZM10.5 6L14 10M14 6L10.5 10"),
    (0xE765, "M1.5 4H14.5V12H1.5ZM5 9.8H11M4 6.7H4.3M6.6 6.7H6.9M9.2 6.7H9.5M11.8 6.7H12.1"),
    (0xE767, "M2 6H4.5L8 3V13L4.5 10H2ZM10.3 5.8C11.5 7 11.5 9 10.3 10.2M12.2 4C14.3 6.2 14.3 9.8 12.2 12"),
    (0xE768, "M4.5 2.5L13 8L4.5 13.5Z"),
    (0xE769, "M5.5 3V13M10.5 3V13"),
    (0xE771, "M13.9 2.1C11.5 3.6 9.2 5.8 7.4 8.4L9.2 10.2C11.5 8 13.2 5 13.9 2.1ZM7.2 8.8C5.5 8.4 4.3 9.4 4.2 11C4.1 12.3 3.3 13 2.2 13.2C4.5 14.5 8.4 13.9 8.9 10.5"),
    (0xE774, "O8 8 6M2 8H14M8 2C5 5 5 11 8 14M8 2C11 5 11 11 8 14"),
    (0xE77A, "M6 2H10M6.7 2V6.5L4.5 9H11.5L9.3 6.5V2M8 9V14M2.5 2.5L13.5 13.5"),
    (0xE77B, "O8 5 2.8M2.8 14C2.8 11 5 9.7 8 9.7C11 9.7 13.2 11 13.2 14"),
    (0xE790, "M8 2C4.5 2 2 4.6 2 8C2 11.4 4.6 14 7.8 14C9.2 14 9.3 12.9 8.8 12C8.2 10.9 8.9 9.8 10.2 9.8H12C13.2 9.8 14 9 14 7.6C14 4.4 11.4 2 8 2ZO5 7.5 0.5O7.3 4.8 0.5O10.5 5.5 0.5"),
    (0xE7A7, "M3 6.5H10C12 6.5 13.5 8 13.5 10C13.5 12 12 13.5 10 13.5H6M6.2 3L2.7 6.5L6.2 10"),
    (0xE7BA, "M8 2L14.5 13.5H1.5ZM8 6.5V9.6M8 11.4V11.6"),
    (0xE7E8, "M8 1.8V8M4.8 3.8C3.2 4.9 2.3 6.4 2.3 8.4C2.3 11.5 4.8 14 8 14C11.2 14 13.7 11.5 13.7 8.4C13.7 6.4 12.8 4.9 11.2 3.8"),
    (0xE7F8, "M3 3H13V10.5H3ZM1.2 13H14.8"),
    (0xE81C, "M3 5C4 3.2 5.9 2 8 2C11.3 2 14 4.7 14 8C14 11.3 11.3 14 8 14C4.7 14 2 11.3 2 8M2.3 2.3V5.3H5.3M8 4.8V8.3L10.5 9.8"),
    (0xE894, "M2.5 10L9 3.5L13 7.5L6.5 14H5ZM5.7 6.8L9.7 10.8M6.5 14H13.5"),
    (0xE895, "M2.5 7C3 4.3 5.2 2.5 8 2.5C10 2.5 11.6 3.4 12.6 5M13 2.3V5.3H10M13.5 9C13 11.7 10.8 13.5 8 13.5C6 13.5 4.4 12.6 3.4 11M3 13.7V10.7H6"),
    (0xE896, "M8 2V10.5M4.3 7L8 10.7L11.7 7M3 13.7H13"),
    (0xE8A7, "M7 3H3V13H13V9M9.5 2.5H13.5V6.5M13.5 2.5L7.5 8.5"),
    (0xE8AC, "M9 4.5H1.8V11.5H9M12 2.8V13.2M10.5 2.8H13.5M10.5 13.2H13.5M4 8H7"),
    (0xE8B5, "M8 2V9.5M5 6.7L8 9.7L11 6.7M2.5 9V13.5H13.5V9"),
    (0xE8B7, "M1.8 3.5H6L7.5 5.2H14.2V13H1.8Z"),
    (0xE8B9, "M2 3H14V13H2ZM2 11L6 7.3L9 10L10.8 8.5L14 11.2O10.7 5.9 0.8"),
    (0xE8BB, "M3.5 3.5L12.5 12.5M12.5 3.5L3.5 12.5"),
    (0xE8C8, "M5.5 5.5H13.5V13.5H5.5ZM10.5 5.5V2.5H2.5V10.5H5.5"),
    (0xE8FD, "M6 4H14M6 8H14M6 12H14M2.5 4H2.8M2.5 8H2.8M2.5 12H2.8"),
    (0xE916, "O8 9 5M8 9V6M6.3 1.8H9.7M8 1.8V4"),
    (0xE91B, "M2 3H14V13H2ZM2 11L6 7.3L9 10L10.8 8.5L14 11.2O10.7 5.9 0.8"),
    (0xE921, "M3 8H13"),
    (0xE922, "M3.5 3.5H12.5V12.5H3.5Z"),
    (0xE946, "O8 8 6M8 7.3V11.3M8 4.7V4.9"),
    (0xE950, "M4 4H12V12H4ZM6.5 6.5H9.5V9.5H6.5ZM6 4V1.8M10 4V1.8M6 14.2V12M10 14.2V12M4 6H1.8M4 10H1.8M14.2 6H12M14.2 10H12"),
    (0xEA18, "M8 1.8C9.7 3 11.5 3.6 13.5 3.7V7.5C13.5 10.8 11.4 13.2 8 14.3C4.6 13.2 2.5 10.8 2.5 7.5V3.7C4.5 3.6 6.3 3 8 1.8Z"),
    (0xEA3B, "*O8 8 5"),
    (0xEA86, "M2.5 5H5.5C5 3.2 5.8 2 7 2C8.2 2 9 3.2 8.5 5H11.5V8C13.3 7.5 14.5 8.3 14.5 9.5C14.5 10.7 13.3 11.5 11.5 11V14H2.5V11C4 11.4 5 10.7 5 9.5C5 8.3 4 7.6 2.5 8Z"),
    (0xEC4A, "M3.5 13C2.4 12 1.8 10.5 1.8 9C1.8 5.5 4.6 2.8 8 2.8C11.4 2.8 14.2 5.5 14.2 9C14.2 10.5 13.6 12 12.5 13M8 9L11 5.8O8 9 0.8"),
    (0xECAD, "M8 1.5C8.5 4 12.5 5.8 12.5 9.7C12.5 12.4 10.5 14.3 8 14.3C5.5 14.3 3.5 12.4 3.5 9.8C3.5 8 4.4 6.8 5.4 5.8C5.5 7 6 7.8 6.8 8C6.3 5.5 6.8 3 8 1.5Z"),
    (0xF2B7, "M2 4H9M5.5 2.5V4M7.8 4C7.2 6.5 5 8.8 2.3 9.8M3.5 4.3C4.2 6.5 6 8.3 8 9.3M8 13.8L11 6.5L14 13.8M9 11.3H13"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Salah ketik di tabel membuat garis lari ke pojok atau keluar kotak ikon.
    #[test]
    fn semua_ikon_terurai_di_dalam_kotaknya() {
        for (kode, jalur) in IKON {
            let v = urai(jalur);
            assert!(matches!(v[0].0, 'M' | 'O'), "{kode:X} tidak diawali titik mulai");
            for (c, a) in v {
                let n = match c { 'M' | 'L' => 2, 'O' => 3, 'C' => 6, 'Z' => 0, _ => panic!("{kode:X}: perintah {c}") };
                assert!(a[..n].iter().all(|v| *v > 0.0 && *v < 16.0), "{kode:X}: {c} {a:?}");
            }
        }
    }

    #[test]
    fn perintah_mendatar_dan_tegak_mempertahankan_sumbu_lain() {
        let v = urai("*M2 3H9V5Z");
        assert_eq!(v.iter().map(|x| x.0).collect::<String>(), "MLLZ");
        assert_eq!(v[1].1[..2], [9.0, 3.0]);
        assert_eq!(v[2].1[..2], [9.0, 5.0]);
    }
}
