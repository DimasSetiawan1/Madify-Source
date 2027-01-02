//! Semua yang terlihat: toolbar, home page, pengaturan, daftar, menu, dan dialog.
//! Tidak ada widget bawaan Windows di sini kecuali kotak ketik alamat.
use crate::app::*;
// Helper geometri dari lapisan platform. Diekspor ke submodul lewat glob `crate::ui::*`.
use crate::plat::{height, width};

mod menu;
mod menu_paint;
mod home;
mod settings;
mod list;
mod chrome;
mod widgets;
pub mod tokens;

/// Warna aksen polos (satu warna) untuk teks dan ikon aktif.
/// Mengikuti token `accent` di `ui/tokens.rs` (biru di mode normal, ungu di mode privat).
pub fn accent_of(dark: bool, _theme: usize) -> u32 {
    if dark { tokens::DARK.accent } else { tokens::LIGHT.accent }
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
    crate::plat::inset(r, d)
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
        if self.private { self.col().private_accent } else { self.accent }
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
        frame_right - s(GAP)
    }

    /// Tinggi bar bookmark yang benar-benar digambar (0 bila disembunyikan, kosong, atau di Home).
    pub(crate) fn book_h(&self) -> i32 {
        if self.bar_hidden() || !self.set.bookmark_bar || self.marks.is_empty() || self.tabs[self.active].page == Page::Home {
            0
        } else {
            self.s(BOOK_H)
        }
    }

    /// Pil pencarian di beranda (tempat kotak ketik alamat duduk): satu-satunya kotak
    /// alamat di Home — toolbar atas tidak menggambar pil alamat sendiri di sana.
    pub(super) fn home_pill(&self) -> RECT {
        let s = |v: i32| self.s(v);
        // Saat beranda digambar, bar tab samping belum dihitung (`content.left` = 0).
        let side = self.content.left;
        let (w, h) = ((self.panel.right - side).max(1), (self.panel.bottom - self.panel.top).max(1));
        let (cx, cy) = (side + w / 2, self.panel.top + h / 2);
        let logo = s(56);
        let ly = cy - s(126);
        let bw = s(420).min(w - s(48));
        rect(cx - bw / 2, ly + logo + s(104), bw, s(48))
    }

    /// Kotak alamat: di dalam bingkai konten, di antara tombol navigasi dan kelompok aksi kanan.
    /// Ujung kanannya dikurangi pil unduhan, gugus ekstensi, dan pil meter yang duduk di kiri
    /// kelompok aksi.
    pub(super) fn omni_rect(&self, w: i32) -> RECT {
        let s = |v: i32| self.s(v);
        let x = self.nav_x() + s(TOOL_BTN * NAVS);
        let ax = self.action_x(w);
        let right = ax - s(GAP) - self.dl_pill_w(w) - self.ext_w() - s(96 + GAP);
        // Pil ramping di tengah ruang antara navigasi kiri dan aksi kanan.
        let (space, gap) = ((right - x).max(0), s(GAP * 2));
        let pw = s(OMNI_MAX).min((space - gap).max(s(60)));
        let ph = s(OMNI_H);
        rect(x + (space - pw) / 2, self.tool_y() + (s(TOOL_BTN) - ph) / 2, pw, ph)
    }

    /// Y bilah toolbar di dalam bingkai konten (di bawah bilah tab, di dalam garis tepi bingkai).
    pub(super) fn tool_y(&self) -> i32 {
        let s = |v: i32| self.s(v);
        let top = s(EDGE + TAB_H + EDGE);
        top + (s(TOOL_H) - s(TOOL_BTN)) / 2
    }

    /// Warna bingkai jendela (bilah tab dan pinggir di luar bingkai konten).
    pub(super) fn frame_col(&self, k: Colors) -> u32 {
        if self.private { lerp(k.bar, k.private_accent, 0.28) } else { k.bar }
    }

    /// Kotak bingkai konten di dalam jendela selebar `w` dan setinggi `h`: di bawah bilah tab
    /// (`TAB_H`), dengan garis tepi `EDGE` di kiri, kanan, dan bawah.
    pub(super) fn frame_box(&self, w: i32, h: i32) -> RECT {
        let s = |v: i32| self.s(v);
        let left = self.content.left + s(EDGE);
        let bottom = h - s(EDGE);
        rect(left, s(TAB_H + EDGE), (w - left - s(EDGE)).max(0), (bottom - s(TAB_H + EDGE)).max(0))
    }

    pub(super) fn ui_style(&self) -> widgets::Style<'_> {
        widgets::Style {
            k: self.col(),
            fonts: &self.fonts,
            dpi: self.dpi,
            accent: self.ac(),
            grad: self.grad(),
            pressed: self.pressed,
            anim: &self.anim,
        }
    }

    pub(super) fn button(&mut self, c: &Canvas, r: RECT, glyph: &str, h: Hit, enabled: bool, color: Option<u32>) {
        let ev = { widgets::button(&self.ui_style(), c, r, glyph, h, enabled, color) };
        if let Some(ev) = ev {
            self.hits.push(ev);
        }
    }

    /// Ikon satu ekstensi tersemat di toolbar: latar saat disorot, lalu ikon aslinya.
    pub(super) fn paint_ext_pin(&mut self, c: &Canvas, r: RECT, i: usize, on: bool) {
        let ev = {
            let icon = self.ext_icon(i);
            let hit = Hit::Ext(i, crate::services::ext::OPEN);
            widgets::ext_pin(&self.ui_style(), c, r, icon, on, hit)
        };
        self.hits.push(ev);
    }

    /// Tombol pil. `main` memakai gradasi aksen.
    pub(super) fn pill(&mut self, c: &Canvas, r: RECT, glyph: &str, text: &str, h: Hit, main: bool) {
        let ev = { widgets::pill(&self.ui_style(), c, r, glyph, text, h, main) };
        self.hits.push(ev);
    }

    pub(super) fn toggle(&self, c: &Canvas, right: i32, cy: i32, i: usize) {
        widgets::toggle(&self.ui_style(), c, right, cy, self.tog[i]);
    }

    /// Pilihan bersegmen. Mengembalikan tepi kirinya.
    pub(super) fn segments(&mut self, c: &Canvas, right: i32, cy: i32, labels: &[&str], sel: usize, key: u8) -> i32 {
        let (left, evs) = { widgets::segments(&self.ui_style(), c, right, cy, labels, sel, key) };
        self.hits.extend(evs);
        left
    }

    pub(super) fn card(&self, c: &Canvas, r: &RECT, g: f32) {
        widgets::card(&self.ui_style(), c, r, g);
    }

    /// Ikon dalam kotak bulat berwarna aksen transparan.
    pub(super) fn chip(&self, c: &Canvas, x: i32, cy: i32, d: i32, glyph: &str) {
        widgets::chip(&self.ui_style(), c, x, cy, d, glyph);
    }

    /// Kartu baris pengaturan: ikon, judul, keterangan. `end` = batas kanan teks.
    pub(super) fn row_card(&self, c: &Canvas, r: RECT, glyph: &str, title: &str, sub: &str, end: i32, g: f32) {
        widgets::row_card(&self.ui_style(), c, r, glyph, title, sub, end, g);
    }

    pub(super) fn badge(&self, c: &Canvas, url: &str, title: &str, x: i32, y: i32, d: i32, icon: Option<&Rc<Image>>) {
        widgets::badge(&self.ui_style(), c, url, title, x, y, d, icon);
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
        let h = r.bottom;
        if h == 0 {
            return;
        }
        let buf = Self::reuse_surface(&mut self.frame, dc, r.right, h);
        self.hits.clear();
        self.active_tab = None;
        let side = self.content.left;
        // Latar bilah tab dan bingkai jendela, untuk kedua jenis halaman (web maupun internal).
        // WebView2 punya permukaan sendiri, jadi bingkai di sekelilingnya harus digambar di buffer
        // ini; halaman internal menggambar panelnya sendiri lalu garis bubble menutup tepinya.
        let outer = self.frame_box(r.right, r.bottom);
        {
            let c = Canvas::new(buf.dc);
            c.fill(&rect(0, 0, buf.w, buf.h), self.frame_col(self.col()));
            // Sudut luar bingkai (di luar path bubble) dibuang supaya jendela bergaya kaca.
            c.corners(&outer, self.rs(R_FRAME), 0x00000000);
        }
        if !web {
            self.scroll_max = 0;
            // Halaman selalu digambar mulai dari kiri nol, lalu digeser ke kanan bar tab samping.
            let real = self.content;
            let k = self.col();
            let base = self.frame_col(k);
            let mut part = (side > 0).then(|| Self::reuse_surface(&mut self.side_frame, dc, real.right - side, h));
            let whole = &buf;
            let buf = part.as_ref().unwrap_or(whole);
            self.content = RECT { left: 0, right: real.right - side, ..real };
            // Bingkai konten halaman selebar ini; bagian atas halaman mulai di bawah chrome.
            let f = self.frame_box(buf.w, r.bottom);
            self.panel = self.page_fill(&f, top);
            if side > 0 {
                Canvas::new(buf.dc).fill(&rect(0, 0, buf.w, buf.h), base);
            }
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
                    c.fill(&a, op(self.col().content));
                    let (cx, cy, d) = (a.right / 2, (a.top + a.bottom) / 2, self.s(76));
                    c.logo(cx - self.s(19), cy - self.s(20), self.s(38));
                    c.arc(&rect(cx - d / 2, cy - d / 2, d, d), self.s(3), op(self.ac()), self.spin, 100.0);
                }
                _ => self.paint_list(buf),
            }
            self.content = real;
            self.panel = self.web;
            if let Some(p) = part.take() {
                self.hits.iter_mut().for_each(|(r, _)| (r.left, r.right) = (r.left + side, r.right + side));
                p.copy_to(whole.dc, side, 0);
                self.side_frame = Some(p);
            }
        }
        if top > 0 {
            // Bagian halaman yang tergulir ke bawah toolbar tidak boleh menangkap klik.
            self.hits.iter_mut().for_each(|(r, _)| r.top = r.top.max(top));
            self.paint_chrome(&buf, r.right);
        }
        if web {
            // Halaman web: pinggir bingkai di sekeliling WebView2 (kiri, kanan, bawah) — WebView2
            // punya permukaan sendiri yang menutupi buffer ini, jadi bingkainya harus digambar
            // sebagai lapisan di luar area WebView2 (`web_area` = kotak yang sama dengan bounds).
            let k = self.col();
            let base = self.frame_col(k);
            let b = self.frame_box(r.right, r.bottom);
            let rad = self.rs(R_FRAME);
            // Area yang ditutupi WebView2: dari tepi dalam bingkai sampai garis bubble.
            let wa = self.page_panel(&b, top);
            // Sisa bingkai di sekeliling WebView2 (kiri, kanan, bawah) diwarnai latar bingkai.
            let c = Canvas::new(buf.dc);
            // Dengan bar tab samping, bagian atasnya sudah berisi navigasi dan kotak alamat.
            c.fill(&rect(0, if side > 0 { top } else { 0 }, wa.left, buf.h), base);
            c.fill(&rect(wa.right, 0, buf.w - wa.right, buf.h), base);
            c.fill(&rect(wa.left, wa.bottom, wa.right - wa.left, buf.h - wa.bottom), base);
            // Sudut luar bingkai membulat (kaca).
            c.corners(&b, rad, 0x00000000);
        }
        // Garis keliling bubble (tab aktif + panel), digambar paling akhir di atas chrome dan
        // isi halaman — juga untuk halaman web, supaya border tab aktif + panel terlihat.
        if let Some(tr) = self.active_tab {
            let f = self.frame_box(r.right, r.bottom);
            let k = self.col();
            Canvas::new(buf.dc).bubble(&tr, &f, self.rs(R_TAB), self.rs(R_SEC), self.rs(R_FRAME), 0, op(k.border));
        }
        if side > 0 {
            let bar = Self::reuse_surface(&mut self.bar_frame, dc, side, r.bottom - top);
            self.paint_side(&bar, top);
            bar.copy_to(buf.dc, 0, top);
            self.bar_frame = Some(bar);
        }
        buf.copy_to(dc, 0, 0);
        // Salinan frame untuk kotak alamat beranda (yang latarnya tembus): `backdrop` terpisah
        // dari `frame` karena `paint` masih meminjam `buf` sampai di sini.
        let need = matches!(self.tabs[self.active].page, Page::Home) && !web;
        match (&mut self.backdrop, need) {
            (_, false) => self.backdrop = None,
            (Some(b), true) if b.w == buf.w && b.h == buf.h => buf.copy_to(b.dc, 0, 0),
            _ => {
                let b = Surface::new(dc, buf.w, buf.h);
                buf.copy_to(b.dc, 0, 0);
                self.backdrop = Some(b);
            }
        }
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
        widgets::hero(&self.ui_style(), c, r, title, sub, glyph);
    }

    /// Kartu untuk daftar yang masih kosong.
    pub(super) fn empty(&self, c: &Canvas, r: RECT, glyph: &str, text: &str) {
        widgets::empty(&self.ui_style(), c, r, glyph, text);
    }

    pub(super) fn accent_row(&mut self, c: &Canvas, r: RECT) {
        let sel = self.set.accent.min(THEMES.len() - 1);
        let evs = { widgets::accent_row(&self.ui_style(), c, r, sel) };
        self.hits.extend(evs);
    }

    pub(super) fn mode_row(&mut self, c: &Canvas, r: RECT) {
        let sel = self.set.mode.min(2) as usize;
        self.pick_row(c, r, "\u{E706}", "Mode warna", "Otomatis mengikuti Windows", &["Otomatis", "Gelap", "Terang"], sel, MODE);
    }

}

