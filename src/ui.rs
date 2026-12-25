//! Semua yang terlihat: toolbar, home page, pengaturan, daftar, menu, dan dialog.
//! Tidak ada widget bawaan Windows di sini kecuali kotak ketik alamat.
use crate::app::*;

mod menu;
mod home;
mod settings;
mod list;
mod chrome;
pub mod tokens;

/// Token desain (warna, radius, jarak) ada di `ui/tokens.rs`, tersedia lewat `super::*`.

/// Warna aksen polos (satu warna) untuk teks dan ikon aktif.
pub fn accent_of(dark: bool, theme: usize) -> u32 {
    let a = THEMES[theme.min(THEMES.len() - 1)];
    lerp(a.1, a.2, if dark { 0.7 } else { 0.15 })
}

/// Tema: nama, dua ujung gradasi, dan warna khas untuk bar, kartu, serta latar.
pub const THEMES: [(&str, u32, u32, u32); 12] = [
    ("Api", 0xe02a55, 0xffa63a, 0x7a55b0),
    ("Ungu", 0x7b3cff, 0xff6ac8, 0x7b3cff),
    ("Laut", 0x2468ff, 0x2ee6d0, 0x2468d0),
    ("Hutan", 0x12996a, 0xb6e34a, 0x1a9a62),
    ("Emas", 0xb4631a, 0xffdc80, 0xb88020),
    ("Mawar", 0xff2f74, 0xffa9a0, 0xe03a78),
    ("Es", 0x1c8fd6, 0x9be8ff, 0x4aa8d8),
    ("Neon", 0xff2bd6, 0x22e0ff, 0x9a2be8),
    ("Senja", 0xf0562a, 0x9a4dff, 0xc84a60),
    ("Matcha", 0x5a8f3c, 0xd9e8a0, 0x7a9a4a),
    ("Kopi", 0x7a4a2c, 0xe0b083, 0x9a5f38),
    ("Grafit", 0x5a6472, 0xb9c2cf, 0x78828f),
];

/// Server DNS terenkripsi (DoH): nama, keterangan, alamat. Yang pertama bawaan sistem, terakhir alamat sendiri.
pub const DNS: [(&str, &str, &str); 8] = [
    ("Sistem", "Ikut pengaturan Windows", ""),
    ("Google", "8.8.8.8", "https://dns.google/dns-query"),
    ("Cloudflare", "1.1.1.1", "https://cloudflare-dns.com/dns-query"),
    ("Quad9", "Blokir situs berbahaya", "https://dns.quad9.net/dns-query"),
    ("AdGuard", "Blokir iklan", "https://dns.adguard-dns.com/dns-query"),
    ("OpenDNS", "208.67.222.222", "https://doh.opendns.com/dns-query"),
    ("CleanBrowsing", "Aman untuk keluarga", "https://doh.cleanbrowsing.org/doh/family-filter/"),
    ("Alamat sendiri", "", ""),
];

pub(crate) const SECTIONS: [(&str, &str, &str); 9] = [
    ("Tampilan", "Wallpaper, warna, dan tema", "\u{E790}"),
    ("Khas Madify", "Fitur yang lahir di Madify", "\u{ECAD}"),
    ("Performa", "Memori dan tab yang tidur", "\u{EC4A}"),
    ("Privasi", "Iklan, pelacak, dan jejak", "\u{EA18}"),
    ("Umum", "Bahasa, pencarian, dan penyimpanan", "\u{E713}"),
    ("Pintasan", "Semua tombol cepat", "\u{E765}"),
    ("Akun", "Profil kamu di Madify", "\u{E77B}"),
    ("DNS", "Server alamat yang dipakai Madify", "\u{E774}"),
    ("Tentang", "Versi dan mesin", "\u{E946}"),
];

// Kunci pengaturan yang dibawa Hit::Set.
pub(crate) const WALL: u8 = 0;
pub(crate) const ACCENT: u8 = 1;
pub(crate) const MODE: u8 = 2;
pub(crate) const SLEEP: u8 = 3;
pub(crate) const DISCARD: u8 = 4;
pub(super) const ENGINE: u8 = 5;
pub(crate) const TOGGLE: u8 = 6;
pub(crate) const BUTTON: u8 = 7;
pub(crate) const LIMIT: u8 = 8;
pub(crate) const BURN: u8 = 9;
pub(super) const LANG: u8 = 10;
pub(crate) const DNSKEY: u8 = 11;

pub(crate) const SLEEPS: [u64; 4] = [15, 30, 60, 300];
pub(crate) const DISCARDS: [u64; 4] = [0, 5, 15, 30];
pub(crate) const LIMITS: [u64; 4] = [0, 500, 800, 1500];
pub(crate) const BURNS: [u64; 4] = [5, 10, 30, 60];

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Look {
    Row,
    /// Pita bergradasi di puncak menu utama.
    Banner,
    /// Ubin cepat; yang berurutan berbagi satu baris.
    Tile,
    /// Tombol zoom; yang berurutan berbagi satu baris dan tidak menutup menu.
    Zoom,
}

pub struct Item {
    pub(crate) look: Look,
    pub(crate) glyph: &'static str,
    pub(crate) text: String,
    pub(crate) key: &'static str,
    pub(crate) on: bool,
    pub(crate) ev: Option<Ev>,
}

pub(crate) enum Kind {
    Menu(Vec<Item>),
    /// Teks, label tombol utama, aksi, dan apakah ada tombol Batal.
    Ask(String, &'static str, Option<Ev>, bool),
    /// Dialog tambah bookmark manual, dengan dua kotak isian.
    AddMark { title: HWND, url: HWND },
    /// Dialog ganti nama grup tab, dengan satu kotak isian.
    Rename { edit: HWND, group: u8 },
}

pub struct Pop {
    pub(crate) kind: Kind,
    pub(crate) sel: i32,
    pub(crate) tag: u8,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) fit: f32,
}

pub fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        ((x + (y - x) * t.clamp(0.0, 1.0)) as u32) << s
    };
    f(16) | f(8) | f(0)
}

pub(super) const fn op(c: u32) -> u32 {
    0xff00_0000 | c
}

// ---- token desain (warna, radius, jarak) ada di ui/tokens.rs; submodul memakainya lewat super::* ----

pub(super) fn inset(r: &RECT, d: i32) -> RECT {
    RECT { left: r.left + d, top: r.top + d, right: r.right - d, bottom: r.bottom - d }
}

impl App {
    /// Radius `v` px (DPI 96) menurut DPI jendela saat ini.
    pub(super) fn rs(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    pub(super) fn grad(&self) -> (u32, u32) {
        let a = THEMES[self.set.accent.min(THEMES.len() - 1)];
        (op(a.1), op(a.2))
    }
    /// Warna aksen polos untuk teks dan ikon.
    pub(super) fn ac(&self) -> u32 {
        self.accent
    }
    pub(super) fn glow(&self, h: Hit) -> f32 {
        self.anim.get(&h).copied().unwrap_or(0.0)
    }

    // ---- animasi ----

    pub(crate) fn toggles(&self) -> [bool; 6] {
        [self.set.adblock, self.set.bookmark_bar, self.set.restore, self.set.live_wall, self.set.updates, self.set.side_tabs]
    }

    pub(super) fn moving(&self) -> bool {
        !self.minimized && (self.easing() || self.intro.is_some() || self.tabs.iter().any(|t| t.loading))
    }
    /// Ada tombol atau sakelar yang sedang berubah.
    pub(super) fn easing(&self) -> bool {
        self.intro_moving()
            || self.hover.is_some_and(|h| self.glow(h) < 1.0)
            || self.anim.keys().any(|h| Some(*h) != self.hover)
            || self.toggles().iter().zip(self.tog).any(|(t, v)| v != *t as u8 as f32)
    }

    /// Satu langkah animasi. Timer hanya hidup selama ada yang bergerak.
    pub(super) fn step(&mut self) {
        if let Some(h) = self.hover {
            self.anim.entry(h).or_insert(0.0);
        }
        let hover = self.hover;
        self.anim.retain(|h, v| {
            let to = if Some(*h) == hover { 1.0 } else { 0.0 };
            *v += (to - *v) * 0.34;
            if (to - *v).abs() < 0.03 {
                *v = to;
            }
            *v > 0.0
        });
        let on = self.toggles();
        for (v, t) in self.tog.iter_mut().zip(on) {
            let to = t as u8 as f32;
            *v += (to - *v) * 0.30;
            if (to - *v).abs() < 0.03 {
                *v = to;
            }
        }
        self.spin = (self.spin + if self.anim_ms > 20 { 14.0 } else { 7.0 }) % 360.0;
    }

    // ---- komponen ----

    /// X awal isi toolbar: tepi kiri bingkai konten ditambah jarak.
    pub(crate) fn nav_x(&self) -> i32 {
        let s = |v: i32| self.s(v);
        if self.set.side_tabs { s(TAB_H + EDGE + GAP) } else { s(EDGE + EDGE + GAP) }
    }

    /// X awal kelompok tombol aksi kanan (bookmark, unduhan, tab baru, menu).
    /// Kelompoknya menempel ke tepi kanan bingkai konten, jadi posisinya tidak bergantung `bar_w`.
    pub(super) fn action_x(&self, w: i32) -> i32 {
        let s = |v: i32| self.s(v);
        let side = if self.set.side_tabs { self.side_w(w) } else { 0 };
        let frame_right = w - side - s(EDGE);
        frame_right - s(GAP + ACTION_W * ACTIONS)
    }

    /// Kotak alamat: di dalam bingkai konten, di antara tombol navigasi dan kelompok aksi kanan.
    /// Ujung kanannya dikurangi pil unduhan, gugus ekstensi, dan pil meter yang duduk di kiri
    /// kelompok aksi.
    pub(super) fn omni_rect(&self, w: i32) -> RECT {
        let s = |v: i32| self.s(v);
        let x = self.nav_x() + s(TOOL_BTN * 3 + GAP);
        let ax = self.action_x(w);
        let right = ax - s(GAP) - self.dl_pill_w(w) - self.ext_w() - s(96 + GAP);
        rect(x, self.tool_y(), (right - x).max(s(60)), s(TOOL_BTN))
    }

    /// Y bilah toolbar di dalam bingkai konten (di bawah bilah tab, di dalam garis tepi bingkai).
    pub(super) fn tool_y(&self) -> i32 {
        let s = |v: i32| self.s(v);
        let top = s(EDGE + TAB_H + EDGE);
        top + (s(TOOL_H) - s(TOOL_BTN)) / 2
    }

    /// Warna bingkai jendela (bilah tab dan pinggir di luar bingkai konten).
    pub(super) fn frame_col(&self, k: Colors) -> u32 {
        if self.private { lerp(k.bar, k.private, 0.7) } else { k.bar }
    }

    /// Kotak bingkai konten di dalam jendela selebar `w` dan setinggi `h`: di bawah bilah tab
    /// (`TAB_H`), dengan garis tepi `EDGE` di kiri, kanan, dan bawah.
    pub(super) fn frame_box(&self, w: i32, h: i32) -> RECT {
        let s = |v: i32| self.s(v);
        let left = self.content.left + s(EDGE);
        let bottom = h - s(EDGE);
        rect(left, s(TAB_H + EDGE), (w - left - s(EDGE)).max(0), (bottom - s(TAB_H + EDGE)).max(0))
    }

    pub(super) fn button(&mut self, c: &Canvas, r: RECT, glyph: &str, h: Hit, enabled: bool, color: Option<u32>) {
        let k = self.col();
        let d = self.s(ICON);
        let gr = rect(r.left + (r.right - r.left - d) / 2, r.top + (r.bottom - r.top - d) / 2, d, d);
        if enabled {
            let g = self.glow(h);
            let down = self.pressed == Some(h);
            if g > 0.0 || down {
                let press = if down { self.s(2) } else { 0 };
                let bg = if down { k.press } else { k.hover };
                c.round(&inset(&r, press), self.rs(R_CHIP), ((g.max(if down { 1.0 } else { 0.0 }) * 255.0) as u32) << 24 | bg);
            }
            self.hits.push((r, h));
        }
        let fg = if enabled { lerp(color.unwrap_or(k.text), self.ac(), self.glow(h) * 0.55) } else { k.faint };
        c.text(glyph, &gr, &self.fonts.icon, fg, CENTER);
    }

    /// Ikon satu ekstensi tersemat di toolbar: latar saat disorot, lalu ikon aslinya.
    pub(super) fn paint_ext_pin(&mut self, c: &Canvas, r: RECT, i: usize, on: bool) {
        let k = self.col();
        let hit = Hit::Ext(i, crate::services::ext::OPEN);
        let g = self.glow(hit);
        if g > 0.0 {
            let press = if self.pressed == Some(hit) { self.s(2) } else { 0 };
            c.round(&inset(&r, press), self.rs(R_CHIP), ((g * 255.0) as u32) << 24 | k.hover);
        }
        self.hits.push((r, hit));
        let cy = (r.top + r.bottom) / 2;
        let d = self.s(20);
        let ir = rect(r.left + (r.right - r.left - d) / 2, cy - d / 2, d, d);
        match self.ext_icon(i) {
            Some(m) => c.image_round(m, &ir, self.s(5)),
            None => c.text("\u{EA86}", &r, &self.fonts.icon, if on { k.text } else { k.dim }, CENTER),
        }
        // Ekstensi yang dimatikan tampil redup.
        if !on {
            c.round(&ir, self.s(5), 0x9e << 24 | (k.bar & 0xffffff));
        }
    }

    /// Tombol pil. `main` memakai gradasi aksen.
    pub(super) fn pill(&mut self, c: &Canvas, r: RECT, glyph: &str, text: &str, h: Hit, main: bool) {
        let text = tr(text);
        let k = self.col();
        let g = self.glow(h);
        let (a, b) = self.grad();
        let rad = (r.bottom - r.top) / 2;
        let r = if self.pressed == Some(h) { inset(&r, self.s(1)) } else { r };
        if main {
            if g > 0.0 {
                let e = self.s(3);
                c.round2(&inset(&r, -e), rad + e, ((g * 70.0) as u32) << 24 | a & 0xffffff, ((g * 70.0) as u32) << 24 | b & 0xffffff);
            }
            c.round2(&r, rad, a, b);
        } else {
            c.round(&r, rad, op(lerp(k.hover, self.ac(), g * 0.35)));
            c.round(&inset(&r, 1), rad, op(lerp(lerp(k.field, k.hover, 0.5), k.hover, g)));
        }
        let fg = if main { 0xffffff } else { k.text };
        let tw = c.text_width(text, &self.fonts.semi);
        let gw = if glyph.is_empty() { 0 } else { self.s(24) };
        let x = (r.left + r.right - tw - gw) / 2;
        if gw > 0 {
            c.text(glyph, &rect(x, r.top, self.s(16), r.bottom - r.top), &self.fonts.icon, fg, CENTER);
        }
        c.text(text, &rect(x + gw, r.top, tw + self.s(4), r.bottom - r.top), &self.fonts.semi, fg, LEFT);
        self.hits.push((r, h));
    }

    pub(super) fn toggle(&self, c: &Canvas, right: i32, cy: i32, i: usize) {
        let k = self.col();
        let (s, v) = (|n: i32| self.s(n), self.tog[i]);
        let r = rect(right - s(46), cy - s(13), s(46), s(26));
        c.round(&r, s(13), op(lerp(k.hover, k.dim, 0.35)));
        let (a, b) = self.grad();
        let al = ((v * 255.0) as u32) << 24;
        c.round2(&r, s(13), al | a & 0xffffff, al | b & 0xffffff);
        let x = r.left + s(3) + (s(20) as f32 * v) as i32;
        c.round(&rect(x, r.top + s(4), s(20), s(20)), s(10), 0x33000000);
        c.round(&rect(x, r.top + s(3), s(20), s(20)), s(10), 0xffff_ffff);
    }

    /// Pilihan bersegmen. Mengembalikan tepi kirinya.
    pub(super) fn segments(&mut self, c: &Canvas, right: i32, cy: i32, labels: &[&str], sel: usize, key: u8) -> i32 {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let ws: Vec<i32> = labels.iter().map(|l| c.text_width(tr(l), &self.fonts.semi) + s(26)).collect();
        let total: i32 = ws.iter().sum::<i32>() + s(8);
        let r = rect(right - total, cy - s(18), total, s(36));
        c.round(&r, s(18), op(k.page));
        let mut x = r.left + s(4);
        let (a, b) = self.grad();
        for (i, l) in labels.iter().enumerate() {
            let h = Hit::Set(key, i as u8);
            let p = rect(x, r.top + s(4), ws[i], s(28));
            let g = self.glow(h);
            if i == sel {
                c.round2(&p, self.rs(R_ROW), a, b);
            } else if g > 0.0 {
                c.round(&p, self.rs(R_ROW), ((g * 255.0) as u32) << 24 | k.hover);
            }
            c.text(tr(l), &p, &self.fonts.semi, if i == sel { 0xffffff } else { lerp(k.dim, k.text, g) }, CENTER);
            self.hits.push((p, h));
            x += ws[i];
        }
        r.left
    }

    pub(super) fn card(&self, c: &Canvas, r: &RECT, g: f32) {
        let k = self.col();
        c.round(r, self.rs(R_CARD), op(lerp(k.hover, self.ac(), g * 0.4)));
        c.round(&inset(r, 1), self.s(15), op(lerp(k.field, k.hover, g * 0.35)));
    }

    /// Ikon dalam kotak bulat berwarna aksen transparan.
    pub(super) fn chip(&self, c: &Canvas, x: i32, cy: i32, d: i32, glyph: &str) {
        let (a, b) = self.grad();
        let r = rect(x, cy - d / 2, d, d);
        c.round2(&r, d / 3, 0x38 << 24 | a & 0xffffff, 0x38 << 24 | b & 0xffffff);
        c.text(glyph, &r, &self.fonts.icon, self.ac(), CENTER);
    }

    /// Kartu baris pengaturan: ikon, judul, keterangan. `end` = batas kanan teks.
    pub(super) fn row_card(&self, c: &Canvas, r: RECT, glyph: &str, title: &str, sub: &str, end: i32, g: f32) {
        let k = self.col();
        let s = |v: i32| self.s(v);
        self.card(c, &r, g);
        let cy = (r.top + r.bottom) / 2;
        self.chip(c, r.left + s(16), cy, s(38), glyph);
        let l = r.left + s(68);
        c.text(tr(title), &RECT { left: l, top: cy - s(21), right: end - s(12), bottom: cy + s(1) }, &self.fonts.bold, k.text, LEFT);
        c.text(tr(sub), &RECT { left: l, top: cy, right: end - s(12), bottom: cy + s(20) }, &self.fonts.small, k.dim, LEFT);
    }

    pub(super) fn badge(&self, c: &Canvas, url: &str, title: &str, x: i32, y: i32, d: i32, icon: Option<&Rc<Image>>) {
        let r = rect(x, y, d, d);
        if let Some(i) = icon {
            c.image(i, &r);
            return;
        }
        let sum: usize = host_of(url).bytes().map(usize::from).sum();
        let (_, a, b, _) = THEMES[sum % THEMES.len()];
        c.round2(&r, d / 3, op(a), op(lerp(a, b, 0.6)));
        let ch: String = title.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
        c.text(&ch, &r, if d > self.s(24) { &self.fonts.bold } else { &self.fonts.small }, 0xffffff, CENTER);
    }

    // ---- gambar utama ----

    /// Ambil surface dari cache bila ukurannya sama, buat baru bila berbeda.
    /// Menghindari CreateCompatibleBitmap/DeleteObject setiap frame.
    pub(crate) fn reuse_surface(cache: &mut Option<Surface>, dc: HDC, w: i32, h: i32) -> Surface {
        match cache.take() {
            Some(s) if s.w == w && s.h == h => s,
            _ => Surface::new(dc, w, h),
        }
    }

    pub fn paint(&mut self, dc: HDC) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        if r.right <= 0 || r.bottom <= 0 {
            return;
        }
        if self.intro.is_some() {
            let buf = Self::reuse_surface(&mut self.frame, dc, r.right, r.bottom);
            self.hits.clear();
            self.paint_intro(&buf);
            buf.copy_to(dc, 0, 0);
            self.frame = Some(buf);
            return;
        }
        let web = self.tabs[self.active].shown;
        let top = self.chrome_h();
        let h = if web { top } else { r.bottom };
        if h == 0 {
            return;
        }
        let buf = Self::reuse_surface(&mut self.frame, dc, r.right, h);
        self.hits.clear();
        let side = self.content.left;
        if !web {
            self.scroll_max = 0;
            // Halaman selalu digambar mulai dari kiri nol, lalu digeser ke kanan bar tab samping.
            let real = self.content;
            let mut part = (side > 0).then(|| Self::reuse_surface(&mut self.side_frame, dc, real.right - side, h));
            let whole = &buf;
            let buf = part.as_ref().unwrap_or(whole);
            self.content = RECT { left: 0, right: real.right - side, ..real };
            // Bingkai konten jendela untuk halaman selebar ini (dipakai halaman untuk tata letak).
            let f = self.frame_box(real.right, r.bottom);
            self.panel = inset(&f, self.s(EDGE + GAP));
            match self.tabs[self.active].page {
                Page::Home => self.paint_home(buf),
                Page::Settings => self.paint_settings(buf),
                Page::Downloads => self.paint_downloads(buf),
                Page::Extensions => self.paint_exts(buf),
                Page::Web if self.tabs[self.active].err.is_some() => {
                    let (t, u) = self.tabs[self.active].err.unwrap_or_default();
                    self.paint_error(&Canvas::new(buf.dc), t, u);
                }
                Page::Web => {
                    let c = Canvas::new(buf.dc);
                    let a = self.content;
                    c.fill(&a, self.col().page);
                    let (cx, cy, d) = (a.right / 2, (a.top + a.bottom) / 2, self.s(76));
                    c.logo(cx - self.s(19), cy - self.s(20), self.s(38));
                    c.arc(&rect(cx - d / 2, cy - d / 2, d, d), self.s(3), op(self.ac()), self.spin, 100.0);
                }
                _ => self.paint_list(buf),
            }
            self.content = real;
            self.panel = real;
            if let Some(p) = part.take() {
                self.hits.iter_mut().for_each(|(r, _)| (r.left, r.right) = (r.left + side, r.right + side));
                p.copy_to(whole.dc, side, 0);
                self.side_frame = Some(p);
            }
            if side > 0 {
                // Pinggir kiri area kanvas tetap bingkai supaya sudut bingkai konten yang membulat
                // tidak tertutup isi halaman.
                let k = self.col();
                let base = self.frame_col(k);
                let x = self.panel.left;
                whole.shade(&rect(x, 0, r.right - x, h), 0xff00_0000 | base);
            }
        }
        if top > 0 {
            // Bagian halaman yang tergulir ke bawah toolbar tidak boleh menangkap klik.
            self.hits.iter_mut().for_each(|(r, _)| r.top = r.top.max(top));
            self.paint_chrome(&buf, r.right);
        }
        if web {
            // Halaman web: bingkai dan bayangannya digambar chrome di atas WebView2.
            let k = self.col();
            let base = self.frame_col(k);
            let b = self.frame_box(r.right, r.bottom);
            let rad = self.rs(R_FRAME);
            buf.mask(&b, rad, 0xff00_0000 | base);
            buf.border_bottom(&b, self.s(6), 0xff00_0000 | k.line);
            let sh = rect(b.left, b.bottom, b.right - b.left, self.s(10));
            let mut i = 0;
            while i < self.s(10) {
                let a = (20.0 * (1.0 - i as f32 / self.s(10) as f32).powf(1.6)) as u32;
                buf.shade(&rect(sh.left, b.bottom + i, sh.right - sh.left, 1), a << 24);
                i += 1;
            }
        }
        if side > 0 {
            let bar = Self::reuse_surface(&mut self.bar_frame, dc, side, r.bottom - top);
            self.paint_side(&bar, top);
            bar.copy_to(if web { dc } else { buf.dc }, 0, top);
            self.bar_frame = Some(bar);
        }
        buf.copy_to(dc, 0, 0);
        self.frame = Some(buf);
        if self.scroll > self.scroll_max {
            // Isi halaman memendek (baris dihapus, jendela membesar): gambar ulang pada posisi yang sah.
            self.scroll = self.scroll_max;
            post(Ev::Anim);
        }
    }

    // ---- komponen halaman bersama ----

    /// Pita judul bergradasi.
    pub(super) fn hero(&self, c: &Canvas, r: RECT, title: &str, sub: &str, glyph: &str) {
        let s = |v: i32| self.s(v);
        let (ga, gb) = self.grad();
        c.round2(&r, s(22), ga, gb);
        c.round(&rect(r.right - s(150), r.top, s(104), s(104)), s(52), 0x1cffffff);
        c.round(&rect(r.right - s(96), r.top + s(22), s(70), s(70)), s(35), 0x26ffffff);
        c.text(glyph, &rect(r.right - s(96), r.top + s(22), s(70), s(70)), &self.fonts.big, 0xffffff, CENTER);
        let w = r.right - r.left - s(190);
        c.text(title, &rect(r.left + s(26), r.top + s(18), w, s(40)), &self.fonts.head, 0xffffff, LEFT);
        c.text(sub, &rect(r.left + s(26), r.top + s(58), w, s(24)), &self.fonts.bold, 0xffffff, LEFT);
    }

    /// Kartu untuk daftar yang masih kosong.
    pub(super) fn empty(&self, c: &Canvas, r: RECT, glyph: &str, text: &str) {
        let s = |v: i32| self.s(v);
        self.card(c, &r, 0.0);
        self.chip(c, (r.left + r.right) / 2 - s(26), r.top + s(56), s(52), glyph);
        c.text(text, &rect(r.left + s(16), r.top + s(94), r.right - r.left - s(32), s(32)), &self.fonts.bold, self.col().dim, CENTER);
    }

    pub(super) fn accent_row(&mut self, c: &Canvas, r: RECT) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let left = r.right - s(14) - THEMES.len() as i32 * s(37);
        self.row_card(c, r, "\u{E771}", "Tema", THEMES[self.set.accent.min(THEMES.len() - 1)].0, left, 0.0);
        for (i, a) in THEMES.iter().enumerate() {
            let hit = Hit::Set(ACCENT, i as u8);
            let d = rect(left + i as i32 * s(37) + s(5), r.top + s(20), s(28), s(28));
            let g = self.glow(hit);
            if self.set.accent == i {
                c.ring(&inset(&d, -s(4)), s(18), s(2), op(a.1), op(a.2));
            }
            let p = inset(&d, s(2) - (g * s(2) as f32) as i32);
            c.round2(&p, (p.right - p.left) / 2, op(a.1), op(a.2));
            if self.set.accent == i {
                c.text("\u{E73E}", &d, &self.fonts.icon, 0xffffff, CENTER);
            }
            self.hits.push((d, hit));
        }
    }

    pub(super) fn mode_row(&mut self, c: &Canvas, r: RECT) {
        let sel = self.set.mode.min(2) as usize;
        self.pick_row(c, r, "\u{E706}", "Mode warna", "Otomatis mengikuti Windows", &["Otomatis", "Gelap", "Terang"], sel, MODE);
    }

}

