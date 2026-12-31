//! Komponen UI mandiri: menerima data, menggambar ke kanvas, dan mengembalikan
//! area kejadian tanpa menyentuh `App`.

use super::*;

/// Data tampilan yang dibutuhkan komponen untuk menggambar.
pub(crate) struct Style<'a> {
    pub(crate) k: Colors,
    pub(crate) fonts: &'a Fonts,
    pub(crate) dpi: i32,
    pub(crate) accent: u32,
    pub(crate) grad: (u32, u32),
    pub(crate) pressed: Option<Hit>,
    pub(crate) anim: &'a std::collections::HashMap<Hit, f32>,
}

impl Style<'_> {
    fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn rs(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn glow(&self, h: Hit) -> f32 {
        self.anim.get(&h).copied().unwrap_or(0.0)
    }
}

pub(crate) fn button(
    st: &Style,
    c: &Canvas,
    r: RECT,
    glyph: &str,
    h: Hit,
    enabled: bool,
    color: Option<u32>,
) -> Option<(RECT, Hit)> {
    let k = st.k;
    let d = st.s(ICON);
    let gr = rect(r.left + (r.right - r.left - d) / 2, r.top + (r.bottom - r.top - d) / 2, d, d);
    let mut hit = None;
    if enabled {
        let g = st.glow(h);
        let down = st.pressed == Some(h);
        if g > 0.0 || down {
            let press = if down { st.s(2) } else { 0 };
            let bg = if down { k.press } else { k.hover };
            c.round(&inset(&r, press), st.rs(R_MD), alpha(bg, (g.max(if down { 1.0 } else { 0.0 }) * 255.0) as u8));
        }
        hit = Some((r, h));
    }
    let fg = if enabled { lerp(color.unwrap_or(k.text), st.accent, st.glow(h) * 0.55) } else { k.faint };
    c.text(glyph, &gr, &st.fonts.icon, fg, CENTER);
    hit
}

/// Tombol navigasi (Back, Forward, Share, Reload): ikon outline dengan latar hover lembut.
pub(crate) fn nav(st: &Style, c: &Canvas, r: RECT, glyph: &str, h: Hit, enabled: bool) {
    let k = st.k;
    let g = if enabled { st.glow(h) } else { 0.0 };
    if g > 0.0 {
        let down = st.pressed == Some(h);
        let bg = if down { k.press } else { k.hover };
        c.round(&inset(&r, if down { st.s(1) } else { 0 }), st.rs(R_MD), alpha(bg, (g * 255.0) as u8));
    }
    let d = st.s(ICON + 4);
    let gr = rect(r.left + (r.right - r.left - st.s(ICON)) / 2, r.top + (r.bottom - r.top - st.s(ICON)) / 2, d, d);
    let fg = if enabled { lerp(k.dim, k.text, g) } else { k.faint };
    c.text(glyph, &gr, &st.fonts.icon, fg, CENTER);
}

/// Tombol aksi cepat (bookmark, unduhan, tab baru, menu): persegi membulat tanpa latar,
/// latar `hover` saat disorot, ikon garis di tengah.
pub(crate) fn action(st: &Style, c: &Canvas, r: RECT, glyph: &str, h: Hit) -> (RECT, Hit) {
    let k = st.k;
    let g = st.glow(h);
    if g > 0.0 {
        let press = if st.pressed == Some(h) { st.s(2) } else { 0 };
        c.round(&inset(&r, press), st.rs(R_MD), alpha(k.hover, (g * 255.0) as u8));
    }
    let d = st.s(ICON);
    let gr = rect(r.left + (r.right - r.left - d) / 2, r.top + (r.bottom - r.top - d) / 2, d, d);
    let fg = lerp(k.dim, k.text, g);
    c.text(glyph, &gr, &st.fonts.icon, fg, CENTER);
    (r, h)
}

pub(crate) fn ext_pin(
    st: &Style,
    c: &Canvas,
    r: RECT,
    icon: Option<&Image>,
    on: bool,
    hit: Hit,
) -> (RECT, Hit) {
    let k = st.k;
    let g = st.glow(hit);
    if g > 0.0 {
        let press = if st.pressed == Some(hit) { st.s(2) } else { 0 };
        c.round(&inset(&r, press), st.rs(R_MD), alpha(k.hover, (g * 255.0) as u8));
    }
    let cy = (r.top + r.bottom) / 2;
    let d = st.s(20);
    let ir = rect(r.left + (r.right - r.left - d) / 2, cy - d / 2, d, d);
    match icon {
        Some(m) => c.image_round(m, &ir, st.s(5)),
        None => c.text("\u{EA86}", &r, &st.fonts.icon, if on { k.text } else { k.dim }, CENTER),
    }
    if !on {
        c.round(&ir, st.s(5), alpha(k.bar, 0x9e));
    }
    (r, hit)
}

pub(crate) fn pill(st: &Style, c: &Canvas, r: RECT, glyph: &str, text: &str, h: Hit, main: bool) -> (RECT, Hit) {
    let text = tr(text);
    let k = st.k;
    let g = st.glow(h);
    let (a, b) = st.grad;
    let rad = st.rs(R_LG);
    let r = if st.pressed == Some(h) { inset(&r, st.s(1)) } else { r };
    if main {
        if g > 0.0 {
            let e = st.s(3);
            c.round2(&inset(&r, -e), rad + e, alpha(a, (g * 70.0) as u8), alpha(b, (g * 70.0) as u8));
        }
        c.round(&r, rad, op(k.accent_button));
    } else {
        c.round(&r, rad, op(lerp(k.hover, st.accent, g * 0.35)));
        c.round(&inset(&r, 1), rad, op(lerp(lerp(k.field, k.hover, 0.5), k.hover, g)));
    }
    let fg = if main { k.on_accent } else { k.text };
    let tw = c.text_width(text, &st.fonts.semi);
    let gw = if glyph.is_empty() { 0 } else { st.s(24) };
    let x = (r.left + r.right - tw - gw) / 2;
    if gw > 0 {
        c.text(glyph, &rect(x, r.top, st.s(16), r.bottom - r.top), &st.fonts.icon, fg, CENTER);
    }
    c.text(text, &rect(x + gw, r.top, tw + st.s(4), r.bottom - r.top), &st.fonts.semi, fg, LEFT);
    (r, h)
}

pub(crate) fn toggle(st: &Style, c: &Canvas, right: i32, cy: i32, v: f32) {
    let k = st.k;
    // Toggle 36x20 (Design §6.9): aktif memakai accent_button.
    let r = rect(right - st.s(36), cy - st.s(10), st.s(36), st.s(20));
    c.round(&r, st.s(10), op(lerp(k.hover, k.dim, 0.35)));
    let al = ((v * 255.0) as u32) << 24;
    c.round(&r, st.s(10), al | k.accent_button & 0xffffff);
    let x = r.left + st.s(2) + (st.s(16) as f32 * v) as i32;
    c.round(&rect(x, r.top + st.s(2), st.s(16), st.s(16)), st.s(8), 0x33000000);
    c.round(&rect(x, r.top + st.s(1), st.s(16), st.s(16)), st.s(8), op(k.on_accent));
}

/// Pilihan bersegmen. Mengembalikan tepi kirinya beserta area kejadian untuk tiap pilihan.
pub(crate) fn segments(
    st: &Style,
    c: &Canvas,
    right: i32,
    cy: i32,
    labels: &[&str],
    sel: usize,
    key: u8,
) -> (i32, Vec<(RECT, Hit)>) {
    let k = st.k;
    let ws: Vec<i32> = labels.iter().map(|l| c.text_width(tr(l), &st.fonts.semi) + st.s(26)).collect();
    let total: i32 = ws.iter().sum::<i32>() + st.s(8);
    let r = rect(right - total, cy - st.s(18), total, st.s(36));
    c.round(&r, st.s(18), op(k.page));
    let mut x = r.left + st.s(4);
    let mut hits = Vec::with_capacity(labels.len());
    for (i, l) in labels.iter().enumerate() {
        let h = Hit::Set(key, i as u8);
        let p = rect(x, r.top + st.s(4), ws[i], st.s(28));
        let g = st.glow(h);
        if i == sel {
            c.round(&p, st.rs(R_MD), op(k.accent_button));
        } else if g > 0.0 {
            c.round(&p, st.rs(R_MD), alpha(k.hover, (g * 255.0) as u8));
        }
        c.text(tr(l), &p, &st.fonts.semi, if i == sel { k.on_accent } else { lerp(k.dim, k.text, g) }, CENTER);
        hits.push((p, h));
        x += ws[i];
    }
    (r.left, hits)
}

pub(crate) fn card(st: &Style, c: &Canvas, r: &RECT, g: f32) {
    let k = st.k;
    c.round(r, st.rs(R_CARD), op(lerp(k.hover, st.accent, g * 0.4)));
    c.round(&inset(r, 1), st.s(15), op(lerp(k.field, k.hover, g * 0.35)));
}

pub(crate) fn chip(st: &Style, c: &Canvas, x: i32, cy: i32, d: i32, glyph: &str) {
    let (a, b) = st.grad;
    let r = rect(x, cy - d / 2, d, d);
    c.round2(&r, d / 3, alpha(a, 0x38), alpha(b, 0x38));
    c.text(glyph, &r, &st.fonts.icon, st.accent, CENTER);
}

pub(crate) fn row_card(st: &Style, c: &Canvas, r: RECT, glyph: &str, title: &str, sub: &str, end: i32, g: f32) {
    let k = st.k;
    card(st, c, &r, g);
    let cy = (r.top + r.bottom) / 2;
    chip(st, c, r.left + st.s(16), cy, st.s(38), glyph);
    let l = r.left + st.s(68);
    c.text(tr(title), &RECT { left: l, top: cy - st.s(21), right: end - st.s(12), bottom: cy + st.s(1) }, &st.fonts.bold, k.text, LEFT);
    c.text(tr(sub), &RECT { left: l, top: cy, right: end - st.s(12), bottom: cy + st.s(20) }, &st.fonts.small, k.dim, LEFT);
}

pub(crate) fn badge(st: &Style, c: &Canvas, url: &str, title: &str, x: i32, y: i32, d: i32, icon: Option<&Rc<Image>>) {
    let r = rect(x, y, d, d);
    if let Some(i) = icon {
        c.image(i, &r);
        return;
    }
    let sum: usize = host_of(url).bytes().map(usize::from).sum();
    let (_, a, b, _) = THEMES[sum % THEMES.len()];
    c.round2(&r, d / 3, op(a), op(lerp(a, b, 0.6)));
    let ch: String = title.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
    c.text(&ch, &r, if d > st.s(24) { &st.fonts.bold } else { &st.fonts.small }, st.k.on_accent, CENTER);
}

pub(crate) fn hero(st: &Style, c: &Canvas, r: RECT, title: &str, sub: &str, glyph: &str) {
    let (ga, gb) = st.grad;
    c.round2(&r, st.rs(R_XL), ga, gb);
    c.round(&rect(r.right - st.s(150), r.top, st.s(104), st.s(104)), st.s(52), alpha(st.k.text, 0x1c));
    c.round(&rect(r.right - st.s(96), r.top + st.s(22), st.s(70), st.s(70)), st.s(35), alpha(st.k.text, 0x26));
    c.text(glyph, &rect(r.right - st.s(96), r.top + st.s(22), st.s(70), st.s(70)), &st.fonts.big, st.k.on_accent, CENTER);
    let w = r.right - r.left - st.s(190);
    c.text(title, &rect(r.left + st.s(26), r.top + st.s(18), w, st.s(40)), &st.fonts.head, st.k.on_accent, LEFT);
    c.text(sub, &rect(r.left + st.s(26), r.top + st.s(58), w, st.s(24)), &st.fonts.bold, st.k.on_accent, LEFT);
}

pub(crate) fn empty(st: &Style, c: &Canvas, r: RECT, glyph: &str, text: &str) {
    card(st, c, &r, 0.0);
    chip(st, c, (r.left + r.right) / 2 - st.s(26), r.top + st.s(56), st.s(52), glyph);
    c.text(text, &rect(r.left + st.s(16), r.top + st.s(94), r.right - r.left - st.s(32), st.s(32)), &st.fonts.bold, st.k.dim, CENTER);
}

/// Baris pilihan tema aksen. Mengembalikan area kejadian untuk tiap bulatan warna.
pub(crate) fn accent_row(st: &Style, c: &Canvas, r: RECT, sel: usize) -> Vec<(RECT, Hit)> {
    let s = |v: i32| st.s(v);
    let left = r.right - s(14) - THEMES.len() as i32 * s(37);
    row_card(st, c, r, "\u{E771}", "Tema", THEMES[sel.min(THEMES.len() - 1)].0, left, 0.0);
    let mut hits = Vec::with_capacity(THEMES.len());
    for (i, a) in THEMES.iter().enumerate() {
        let hit = Hit::Set(ACCENT, i as u8);
        let d = rect(left + i as i32 * s(37) + s(5), r.top + s(20), s(28), s(28));
        let g = st.glow(hit);
        if sel == i {
            c.ring(&inset(&d, -s(4)), s(18), s(2), op(a.1), op(a.2));
        }
        let p = inset(&d, s(2) - (g * s(2) as f32) as i32);
        c.round2(&p, (p.right - p.left) / 2, op(a.1), op(a.2));
        if sel == i {
            c.text("\u{E73E}", &d, &st.fonts.icon, st.k.on_accent, CENTER);
        }
        hits.push((d, hit));
    }
    hits
}
