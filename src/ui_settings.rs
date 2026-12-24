//! Halaman pengaturan: tampilan, peramban, bahasa, DNS, dan baris setelan yang dipakai halaman lain.
use super::*;

impl App {
    pub(in super::super) fn paint_settings(&mut self, buf: &Surface) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let area = self.content;
        let (ga, gb) = self.grad();
        let ac = self.ac();
        c.fill(&area, k.page);

        let wide = area.right >= s(820);
        let nw = if wide { s(226) } else { s(64) };
        let x = s(16) + nw + s(26);
        let w = (area.right - x - s(26)).clamp(s(200), s(860));
        let sec = self.section.min(SECTIONS.len() - 1);
        let (title, sub, glyph) = SECTIONS[sec];
        let y0 = area.top + s(20) - self.scroll;

        // pita judul bergradasi
        self.hero(&c, rect(x, y0, w, s(104)), tr(title), tr(sub), glyph);
        let mut y = y0 + s(120);
        let rh = s(68);
        let gap = s(10);
        let right = x + w - s(18);
        let row = move |y: i32| rect(x, y, w, rh);

        match sec {
            0 => {
                y += self.theme_card(&c, x, y, w) + gap;
                // galeri wallpaper
                let cols = if w >= s(560) { 3 } else { 2 };
                let tw = (w - s(36) - (cols - 1) * s(14)) / cols;
                let th = tw * 9 / 16;
                let count = scene::NAMES.len() as i32 + 1;
                let rows = (count + cols - 1) / cols;
                let card = rect(x, y, w, s(60) + rows * (th + s(38)));
                self.card(&c, &card, 0.0);
                self.chip(&c, x + s(16), y + s(30), s(34), "\u{E790}");
                c.text(
                    tr("Wallpaper home page"),
                    &rect(x + s(62), y + s(8), w - s(80), s(44)),
                    &self.fonts.bold,
                    k.text,
                    LEFT,
                );
                self.make_thumbs(buf.dc, tw, th);
                let own = self.set.wallpaper.strip_prefix("file:").map(str::to_string);
                if own.is_some()
                    && self
                        .own_thumb
                        .as_ref()
                        .is_none_or(|(n, t)| Some(n) != own.as_ref() || t.w != tw)
                {
                    let sf = Surface::new(buf.dc, tw, th);
                    let name = own.clone().unwrap_or_default();
                    if let Some(i) = Image::from_file(&self.dir.join(&name)) {
                        Canvas::new(sf.dc).cover(&i, tw, th);
                    }
                    self.own_thumb = Some((name, sf));
                }
                for i in 0..count {
                    let tx = x + s(18) + (i % cols) * (tw + s(14));
                    let ty = y + s(56) + (i / cols) * (th + s(38));
                    self.wall_tile(&c, buf, rect(tx, ty, tw, th), i as usize, k.field);
                }
                y = card.bottom + gap;

                self.mode_row(&c, row(y));
                y += rh + gap;
                self.toggle_row(
                    &c,
                    row(y),
                    "\u{E734}",
                    "Bar bookmark",
                    "Deretan bookmark di bawah kotak alamat",
                    1,
                );
                y += rh + gap;
                self.toggle_row(
                    &c,
                    row(y),
                    "\u{E8FD}",
                    "Tab vertikal",
                    "Tab berjajar ke bawah di sisi kiri. Ctrl+Shift+,",
                    5,
                );
                y += rh + gap;
            }
            1 => {
                self.toggle_row(
                    &c,
                    row(y),
                    "\u{ECAD}",
                    "Kawah Hidup",
                    "Lava di wallpaper Kawah membesar saat memori naik, langitnya ikut jam",
                    3,
                );
                y += rh + gap;
                let labels = ["5 menit", "10 menit", "30 menit", "1 jam"];
                let l = self.probe(&c, right, &labels);
                self.row_card(
                    &c,
                    row(y),
                    "\u{E916}",
                    "Tab Bara: waktu hangus",
                    "Tab privat yang menutup dirinya sendiri",
                    l,
                    0.0,
                );
                let sel = BURNS
                    .iter()
                    .position(|v| *v == self.set.burn_min)
                    .unwrap_or(1);
                self.segments(&c, right, y + rh / 2, &labels, sel, BURN);
                y += rh + gap;
                self.button_row(
                    &c,
                    row(y),
                    "\u{E710}",
                    "Buka Tab Bara",
                    "Riwayat dan cookie-nya ikut hangus. Ctrl+Shift+E",
                    "Nyalakan",
                    4,
                    true,
                );
                y += rh + gap;
                self.button_row(
                    &c,
                    row(y),
                    "\u{E708}",
                    "Padamkan",
                    "Tidurkan semua tab lain sekarang, tanpa menutupnya",
                    "Padamkan",
                    5,
                    true,
                );
                y += rh + gap;
            }
            2 => {
                let total = self.mem_total();
                let card = rect(x, y, w, s(132));
                self.card(&c, &card, 0.0);
                let ring = rect(x + s(24), y + s(20), s(92), s(92));
                c.arc(&ring, s(9), op(k.hover), 0.0, 360.0);
                c.arc(&ring, s(9), ga, -90.0, (360.0 * self.heat()).max(4.0));
                c.text(
                    &format!("{:.0}%", self.heat() * 100.0),
                    &ring,
                    &self.fonts.bold,
                    k.text,
                    CENTER,
                );
                c.text(
                    &format!("{total} MB"),
                    &rect(x + s(140), y + s(24), w - s(320), s(40)),
                    &self.fonts.head,
                    k.text,
                    LEFT,
                );
                let asleep = self
                    .tabs
                    .iter()
                    .filter(|t| t.view.as_ref().is_some_and(|v| v.suspended))
                    .count();
                let unloaded = self
                    .tabs
                    .iter()
                    .filter(|t| t.page == Page::Web && t.view.is_none())
                    .count();
                let own = self.mem.first().map_or(0.0, |m| m.1 as f64 / 1048576.0);
                c.text(
                    &trf(
                        "Aplikasi Madify {} MB, sisanya mesin web",
                        &[&format!("{own:.1}")],
                    ),
                    &rect(x + s(140), y + s(64), w - s(320), s(22)),
                    &self.fonts.ui,
                    k.dim,
                    LEFT,
                );
                c.text(
                    &trf(
                        "{} tab tidur  ·  {} tab belum dimuat",
                        &[&asleep, &unloaded],
                    ),
                    &rect(x + s(140), y + s(86), w - s(320), s(22)),
                    &self.fonts.ui,
                    k.dim,
                    LEFT,
                );
                self.pill(
                    &c,
                    rect(right - s(132), y + s(48), s(132), s(38)),
                    "\u{E950}",
                    "Rincian",
                    Hit::Set(BUTTON, 2),
                    false,
                );
                y = card.bottom + gap;
                self.limit_row(&c, row(y));
                y += rh + gap;
                let labels = ["15 dtk", "30 dtk", "1 mnt", "5 mnt"];
                let l = self.probe(&c, right, &labels);
                self.row_card(
                    &c,
                    row(y),
                    "\u{E708}",
                    "Tidurkan tab",
                    "Kecuali yang bersuara atau mengunduh",
                    l,
                    0.0,
                );
                let sel = SLEEPS
                    .iter()
                    .position(|v| *v == self.set.sleep_secs)
                    .unwrap_or(1);
                self.segments(&c, right, y + rh / 2, &labels, sel, SLEEP);
                y += rh + gap;
                let labels = ["Tidak", "5 mnt", "15 mnt", "30 mnt"];
                let l = self.probe(&c, right, &labels);
                self.row_card(
                    &c,
                    row(y),
                    "\u{E74D}",
                    "Lepas dari memori",
                    "Paling hemat, tapi isian formulir hilang",
                    l,
                    0.0,
                );
                let sel = DISCARDS
                    .iter()
                    .position(|v| *v == self.set.discard_min)
                    .unwrap_or(0);
                self.segments(&c, right, y + rh / 2, &labels, sel, DISCARD);
                y += rh + gap;
            }
            3 => {
                let n = engine::BLOCK_COUNT.get();
                self.toggle_row(
                    &c,
                    row(y),
                    "\u{EA18}",
                    "Blokir iklan dan pelacak",
                    &trf("{} permintaan diblokir sejak Madify dibuka", &[&n]),
                    0,
                );
                y += rh + gap;
                self.button_row(
                    &c,
                    row(y),
                    "\u{E81C}",
                    "Riwayat",
                    &trf(
                        "{} halaman tersimpan di komputer ini",
                        &[&self.history.len()],
                    ),
                    "Hapus riwayat",
                    0,
                    false,
                );
                y += rh + gap;
                self.button_row(
                    &c,
                    row(y),
                    "\u{E894}",
                    "Cookie, cache, dan data situs",
                    "Kamu akan keluar dari semua akun di Madify",
                    "Hapus data",
                    1,
                    false,
                );
                y += rh + gap;
            }
            4 => {
                self.pick_row(
                    &c,
                    row(y),
                    "\u{F2B7}",
                    "Bahasa",
                    "Bahasa halaman web ikut berubah setelah Madify dibuka ulang",
                    &lang::LANGS.map(|l| l.0),
                    self.set.lang,
                    LANG,
                );
                y += rh + gap;
                self.pick_row(
                    &c,
                    row(y),
                    "\u{E721}",
                    "Mesin pencari",
                    "Dipakai saat ketikan bukan alamat",
                    &ENGINES.map(|e| e.0),
                    self.set.engine,
                    ENGINE,
                );
                y += rh + gap;
                self.toggle_row(
                    &c,
                    row(y),
                    "\u{E81C}",
                    "Pulihkan tab saat Madify dibuka",
                    "Halaman baru dimuat ketika tabnya diklik",
                    2,
                );
                y += rh + gap;
                if crate::store::package().is_none() {
                    if self.is_default {
                        self.row_card(
                            &c,
                            row(y),
                            "\u{E73E}",
                            "Browser default",
                            "Tautan dari aplikasi lain dibuka di Madify",
                            right,
                            0.0,
                        );
                    } else {
                        self.button_row(
                            &c,
                            row(y),
                            "\u{E774}",
                            "Browser default",
                            "Buka pengaturan Windows, lalu pilih Madify",
                            "Jadikan default",
                            8,
                            false,
                        );
                    }
                    y += rh + gap;
                }
                self.button_row(
                    &c,
                    row(y),
                    "\u{E8B5}",
                    "Impor bookmark",
                    "Dari Chrome, Edge, Brave, Vivaldi, atau Opera di komputer ini",
                    "Impor",
                    9,
                    false,
                );
                y += rh + gap;
                let dir = self.dir.display().to_string();
                self.button_row(
                    &c,
                    row(y),
                    "\u{E8B7}",
                    "Folder data",
                    &dir,
                    "Buka folder",
                    3,
                    false,
                );
                y += rh + gap;
            }
            5 => {
                const KEYS: [(&str, &str); 22] = [
                    ("Tab baru", "Ctrl+T"),
                    ("Tab Bara", "Ctrl+Shift+E"),
                    ("Tutup tab", "Ctrl+W"),
                    ("Buka lagi tab tertutup", "Ctrl+Shift+T"),
                    ("Tutup jendela", "Ctrl+Shift+W"),
                    ("Tab berikutnya", "Ctrl+Tab / PgDn"),
                    ("Tab sebelumnya", "Ctrl+Shift+Tab / PgUp"),
                    ("Pilih tab 1-8 / terakhir", "Ctrl+1-9"),
                    ("Kotak alamat", "Ctrl+L / F6"),
                    ("Bookmark halaman", "Ctrl+D"),
                    ("Riwayat", "Ctrl+H"),
                    ("Unduhan", "Ctrl+J"),
                    ("Cari di halaman", "Ctrl+F"),
                    ("Jendela privat", "Ctrl+Shift+N"),
                    ("Muat ulang", "F5 / Ctrl+R"),
                    ("Perbesar halaman", "Ctrl++"),
                    ("Perkecil halaman", "Ctrl+-"),
                    ("Zoom 100%", "Ctrl+0"),
                    ("Layar penuh", "F11"),
                    ("Home page", "Alt+Home"),
                    ("Video di jendela kecil", "Alt+P"),
                    ("Tab vertikal", "Ctrl+Shift+,"),
                ];
                let cols = if w >= s(620) { 2 } else { 1 };
                let cw = (w - (cols - 1) * gap) / cols;
                for (i, (name, keys)) in KEYS.iter().enumerate() {
                    let r = rect(
                        x + (i as i32 % cols) * (cw + gap),
                        y + (i as i32 / cols) * s(58),
                        cw,
                        s(50),
                    );
                    self.card(&c, &r, 0.0);
                    let mut kx = r.right - s(12);
                    for key in keys.split('+').rev() {
                        let kw = (c.text_width(key, &self.fonts.semi) + s(18)).max(s(30));
                        let kr = rect(kx - kw, r.top + s(11), kw, s(27));
                        c.round(
                            &RECT {
                                bottom: kr.bottom + s(2),
                                ..kr
                            },
                            s(7),
                            op(lerp(k.hover, ac, 0.35)),
                        );
                        c.round(&kr, s(7), op(k.hover));
                        c.text(key, &kr, &self.fonts.semi, k.text, CENTER);
                        kx -= kw + s(6);
                    }
                    c.text(
                        tr(name),
                        &RECT {
                            left: r.left + s(18),
                            top: r.top,
                            right: kx,
                            bottom: r.bottom,
                        },
                        &self.fonts.bold,
                        k.text,
                        LEFT,
                    );
                }
                y += (KEYS.len() as i32 + cols - 1) / cols * s(58);
            }
            6 => {
                self.account_card(&c, rect(x, y, w, s(104)));
                y += s(104) + gap;
                self.row_card(
                    &c,
                    row(y),
                    "\u{EA18}",
                    "Privasi akun",
                    "Hanya nama, email, dan foto yang disimpan, di komputer ini saja",
                    right,
                    0.0,
                );
                y += rh + gap;
            }
            7 => y = self.paint_dns(&c, x, y, w),
            _ => {
                let card = rect(x, y, w, s(250));
                self.card(&c, &card, 0.0);
                let cx = x + w / 2;
                c.logo(cx - s(46), y + s(24), s(92));
                c.text(
                    "Madify",
                    &rect(x, y + s(126), w, s(40)),
                    &self.fonts.head,
                    k.text,
                    CENTER,
                );
                c.text(
                    &trf("Versi {}", &[&env!("CARGO_PKG_VERSION")]),
                    &rect(x, y + s(166), w, s(24)),
                    &self.fonts.bold,
                    ac,
                    CENTER,
                );
                let e = trf(
                    "Aplikasi ditulis dengan Rust  ·  Mesin web: WebView2 {}",
                    &[&engine::version()],
                );
                c.text(
                    &e,
                    &rect(x + s(16), y + s(196), w - s(32), s(24)),
                    &self.fonts.ui,
                    k.dim,
                    CENTER,
                );
                y = card.bottom + gap;
                if crate::store::package().is_none() {
                    self.toggle_row(
                        &c,
                        row(y),
                        "\u{E895}",
                        "Beri tahu versi baru",
                        "Madify menanyakan rilis terbaru ke GitHub",
                        4,
                    );
                    y += rh + gap;
                }
                self.button_row(
                    &c,
                    row(y),
                    "\u{E768}",
                    "Putar ulang sambutan",
                    "Animasi pembuka dan pilihan awal",
                    "Putar",
                    6,
                    false,
                );
                y += rh + gap;
            }
        }
        let max = (y + self.scroll + s(14) - area.bottom).max(0);
        self.scroll_max = max;

        // sidebar, digambar terakhir supaya selalu di atas
        let nav = rect(s(16), area.top + s(20), nw, area.bottom - area.top - s(40));
        self.card(&c, &nav, 0.0);
        c.logo(nav.left + s(15), nav.top + s(16), s(34));
        if wide {
            c.text(
                "Madify",
                &rect(nav.left + s(60), nav.top + s(14), nw - s(70), s(38)),
                &self.fonts.title,
                k.text,
                LEFT,
            );
        }
        // Di jendela pendek jaraknya dirapatkan supaya semua menu tetap terlihat.
        let step = ((nav.bottom - nav.top - s(76)) / SECTIONS.len() as i32).clamp(s(20), s(46));
        for (i, (name, _, g)) in SECTIONS.iter().enumerate() {
            let hit = Hit::Nav(i);
            let r = rect(
                nav.left + s(9),
                nav.top + s(66) + i as i32 * step,
                nw - s(18),
                step - s(4).min(step / 8),
            );
            if r.bottom > nav.bottom {
                break;
            }
            let v = self.glow(hit);
            let on = i == sec;
            if on {
                c.round2(
                    &r,
                    s(12),
                    0x40 << 24 | ga & 0xffffff,
                    0x1c << 24 | gb & 0xffffff,
                );
                c.round2(
                    &rect(r.left, (r.top + r.bottom) / 2 - step / 4, s(4), step / 2),
                    s(2),
                    ga,
                    gb,
                );
            } else if v > 0.0 {
                c.round(&r, s(12), ((v * 255.0) as u32) << 24 | k.hover);
            }
            let slide = if on { 0 } else { (v * s(3) as f32) as i32 };
            let fg = if on { k.text } else { lerp(k.dim, k.text, v) };
            c.text(
                g,
                &rect(r.left + s(12) + slide, r.top, s(22), r.bottom - r.top),
                &self.fonts.icon,
                if on { ac } else { fg },
                CENTER,
            );
            if wide {
                c.text(
                    tr(name),
                    &rect(r.left + s(46) + slide, r.top, nw - s(74), r.bottom - r.top),
                    &self.fonts.bold,
                    fg,
                    LEFT,
                );
            }
            self.hits.push((r, hit));
        }
    }

    /// Pilihan tema sebagai jendela mini. Mengembalikan tinggi kartunya.
    fn theme_card(&mut self, c: &Canvas, x: i32, y: i32, w: i32) -> i32 {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let n = THEMES.len() as i32;
        let cols = if w >= s(700) {
            6
        } else if w >= s(460) {
            4
        } else {
            3
        };
        let tw = (w - s(36) - (cols - 1) * s(12)) / cols;
        let th = s(72);
        let h = s(60) + (n + cols - 1) / cols * (th + s(32)) + s(4);
        self.card(c, &rect(x, y, w, h), 0.0);
        self.chip(c, x + s(16), y + s(30), s(34), "\u{E771}");
        c.text(
            tr("Tema"),
            &rect(x + s(62), y + s(8), w - s(80), s(44)),
            &self.fonts.bold,
            k.text,
            LEFT,
        );
        for (i, t) in THEMES.iter().enumerate() {
            let r = rect(
                x + s(18) + (i as i32 % cols) * (tw + s(12)),
                y + s(56) + (i as i32 / cols) * (th + s(32)),
                tw,
                th,
            );
            let hit = Hit::Set(ACCENT, i as u8);
            let on = self.set.accent == i;
            let m = colors(i, self.dark);
            let (a, b) = (op(t.1), op(t.2));
            let g = self.glow(hit);
            if on {
                c.round2(&inset(&r, -s(3)), s(15), a, b);
            } else {
                c.round(&inset(&r, -s(2)), self.rs(R_ROW), op(lerp(k.hover, t.1, g)));
            }
            // jendela mini: bar, kotak alamat, kartu
            c.round(&r, s(12), op(m.page));
            c.round(&rect(r.left, r.top, tw, s(26)), s(12), op(m.bar));
            c.round2(&rect(r.left + s(8), r.top + s(9), s(8), s(8)), s(4), a, b);
            c.round(
                &rect(r.left + s(22), r.top + s(7), tw - s(32), s(12)),
                s(6),
                op(m.field),
            );
            c.round2(
                &rect(r.left + s(8), r.top + s(34), tw - s(16), s(14)),
                s(6),
                a,
                b,
            );
            c.round(
                &rect(r.left + s(8), r.top + s(54), (tw - s(22)) / 2, s(11)),
                s(5),
                op(m.field),
            );
            c.round(
                &rect(
                    r.left + s(14) + (tw - s(22)) / 2,
                    r.top + s(54),
                    (tw - s(22)) / 2,
                    s(11),
                ),
                s(5),
                op(m.hover),
            );
            c.text(
                tr(t.0),
                &rect(r.left, r.bottom + s(5), tw, s(20)),
                &self.fonts.semi,
                if on { self.ac() } else { k.text },
                CENTER,
            );
            self.hits.push((r, hit));
        }
        h
    }

    // ---- DNS ----

    /// Alamat DoH yang dipilih; kosong berarti ikut sistem.
    pub(in super::super) fn dns_url(&self) -> String {
        match self.set.dns {
            0 => String::new(),
            i if i < DNS.len() - 1 => DNS[i].2.into(),
            _ => self.set.dns_own.clone(),
        }
    }

    fn pick_dns(&mut self, i: usize) {
        let own = DNS.len() - 1;
        if i >= own && (self.set.dns_own.is_empty() || self.set.dns == own) {
            // Alamatnya diketik di kotak alamat, satu-satunya kotak ketik di Madify.
            self.set_edit("dns:https://");
            self.typed = true;
            unsafe {
                let _ = SetFocus(Some(self.edit));
                SendMessageW(self.edit, 0x00B1, Some(WPARAM(99)), Some(LPARAM(99)));
                // EM_SETSEL: kursor di ujung
            }
            return;
        }
        self.set.dns = i.min(own);
    }

    /// Tangani ketikan "dns:https://…". Benar bila itu memang perintah DNS.
    pub(in super::super) fn typed_dns(&mut self, t: &str) -> bool {
        let Some(v) = t.trim().strip_prefix("dns:") else {
            return false;
        };
        match store::doh_url(v) {
            Some(u) => {
                self.set.dns_own = u;
                self.set.dns = DNS.len() - 1;
                self.save_settings();
            }
            None => self.modals.push(Modal::Msg(tr("Alamat DNS harus berupa server DoH, contohnya dns:https://dns.google/dns-query").into())),
        }
        self.typed = false;
        self.shown_url.1 = "\0".into();
        self.section = 7;
        self.open_page(Page::Settings);
        true
    }

    fn paint_dns(&mut self, c: &Canvas, x: i32, mut y: i32, w: i32) -> i32 {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let gap = s(12);
        let (ga, gb) = self.grad();
        let cols = if w >= s(640) { 4 } else { 2 };
        let tw = (w - (cols - 1) * gap) / cols;
        for (i, d) in DNS.iter().enumerate() {
            let r = rect(
                x + (i as i32 % cols) * (tw + gap),
                y + (i as i32 / cols) * (s(100) + gap),
                tw,
                s(100),
            );
            let hit = Hit::Set(DNSKEY, i as u8);
            let on = self.set.dns == i;
            let g = self.glow(hit);
            if on {
                c.round2(&inset(&r, -s(2)), s(18), ga, gb);
                c.round(&r, self.rs(R_CARD), op(lerp(k.field, k.hover, g * 0.35)));
            } else {
                self.card(c, &r, g);
            }
            let glyph = match i {
                0 => "\u{E7F8}",
                3 => "\u{EA18}",
                4 => "\u{E733}",
                6 => "\u{E716}",
                7 => "\u{E70F}",
                _ => "\u{E774}",
            };
            self.chip(c, r.left + s(14), r.top + s(30), s(34), glyph);
            if on {
                c.text(
                    "\u{E73E}",
                    &rect(r.right - s(38), r.top + s(16), s(28), s(28)),
                    &self.fonts.icon,
                    self.ac(),
                    CENTER,
                );
            }
            let sub = if i + 1 < DNS.len() {
                tr(d.1)
            } else if self.set.dns_own.is_empty() {
                tr("Server DoH pilihanmu")
            } else {
                host_of(&self.set.dns_own)
            };
            c.text(
                tr(d.0),
                &rect(r.left + s(16), r.top + s(50), tw - s(28), s(24)),
                &self.fonts.bold,
                k.text,
                LEFT,
            );
            c.text(
                sub,
                &rect(r.left + s(16), r.top + s(72), tw - s(28), s(20)),
                &self.fonts.small,
                k.dim,
                LEFT,
            );
            self.hits.push((r, hit));
        }
        y += (DNS.len() as i32 + cols - 1) / cols * (s(100) + gap);
        let r = rect(x, y, w, s(68));
        if self.env.is_some() && engine::dns_active() != self.dns_url() {
            self.button_row(
                c,
                r,
                "\u{E72C}",
                "Terapkan sekarang",
                "Semua halaman yang terbuka akan dimuat ulang",
                "Terapkan",
                7,
                true,
            );
        } else {
            let safe = if self.set.dns == 0 {
                "DNS Windows kamu tidak diubah"
            } else {
                "Terenkripsi, dan hanya berlaku di Madify"
            };
            let t = if self.set.dns == 0 {
                "DNS bawaan sistem dipakai"
            } else {
                "DNS pilihanmu dipakai"
            };
            self.row_card(c, r, "\u{E72E}", t, safe, r.right - s(18), 0.0);
        }
        y + s(68) + s(10)
    }

    // ---- halaman galat ----

    pub(in super::super) fn paint_error(&mut self, c: &Canvas, title: &str, sub: &str) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let a = self.content;
        c.fill(&a, k.page);
        let w = s(620).min(a.right - s(40));
        let x = (a.right - w) / 2;
        let y = ((a.top + a.bottom) / 2 - s(170)).max(a.top + s(16));
        self.card(c, &rect(x, y, w, s(320)), 0.0);
        let (ga, gb) = self.grad();
        c.round2(
            &rect(a.right / 2 - s(40), y + s(30), s(80), s(80)),
            s(26),
            0x38 << 24 | ga & 0xffffff,
            0x38 << 24 | gb & 0xffffff,
        );
        c.logo(a.right / 2 - s(24), y + s(46), s(48));
        c.text(
            tr(title),
            &rect(x + s(16), y + s(126), w - s(32), s(40)),
            &self.fonts.head,
            k.text,
            CENTER,
        );
        let host = host_of(&self.tabs[self.active].url).to_string();
        c.text(
            &host,
            &rect(x + s(16), y + s(166), w - s(32), s(24)),
            &self.fonts.semi,
            self.ac(),
            CENTER,
        );
        c.text(
            tr(sub),
            &rect(x + s(16), y + s(192), w - s(32), s(24)),
            &self.fonts.ui,
            k.dim,
            CENTER,
        );
        let bw = c.text_width(tr("Coba lagi"), &self.fonts.semi) + s(70);
        let dw = c.text_width(tr("Pilih DNS"), &self.fonts.semi) + s(70);
        let l = a.right / 2 - (bw + dw + s(10)) / 2;
        self.pill(
            c,
            rect(l, y + s(242), bw, s(42)),
            "\u{E72C}",
            "Coba lagi",
            Hit::Reload,
            true,
        );
        self.pill(
            c,
            rect(l + bw + s(10), y + s(242), dw, s(42)),
            "\u{E774}",
            "Pilih DNS",
            Hit::PickDns,
            false,
        );
    }

    pub(in super::super) fn limit_row(&mut self, c: &Canvas, r: RECT) {
        let sel = LIMITS
            .iter()
            .position(|v| *v == self.set.mem_limit)
            .unwrap_or(2);
        self.pick_row(
            c,
            r,
            "\u{EC4A}",
            "Batas memori",
            "Lewat batas, tab lain langsung ditidurkan",
            &["Mati", "500 MB", "800 MB", "1.5 GB"],
            sel,
            LIMIT,
        );
    }

    /// Baris dengan pilihan bersegmen di kanan.
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn pick_row(
        &mut self,
        c: &Canvas,
        r: RECT,
        glyph: &str,
        title: &str,
        sub: &str,
        labels: &[&str],
        sel: usize,
        key: u8,
    ) {
        let right = r.right - self.s(18);
        let l = self.probe(c, right, labels);
        self.row_card(c, r, glyph, title, sub, l, 0.0);
        self.segments(c, right, (r.top + r.bottom) / 2, labels, sel, key);
    }

    /// Tepi kiri pilihan bersegmen tanpa menggambarnya.
    pub(super) fn probe(&self, c: &Canvas, right: i32, labels: &[&str]) -> i32 {
        right
            - self.s(8)
            - labels
                .iter()
                .map(|l| c.text_width(tr(l), &self.fonts.semi) + self.s(26))
                .sum::<i32>()
    }

    pub(in super::super) fn toggle_row(
        &mut self,
        c: &Canvas,
        r: RECT,
        glyph: &str,
        title: &str,
        sub: &str,
        i: usize,
    ) {
        let hit = Hit::Set(TOGGLE, i as u8);
        let right = r.right - self.s(18);
        self.row_card(c, r, glyph, title, sub, right - self.s(50), self.glow(hit));
        self.toggle(c, right, (r.top + r.bottom) / 2, i);
        self.hits.push((r, hit));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn button_row(
        &mut self,
        c: &Canvas,
        r: RECT,
        glyph: &str,
        title: &str,
        sub: &str,
        label: &str,
        id: u8,
        main: bool,
    ) {
        let bw = c.text_width(tr(label), &self.fonts.semi) + self.s(40);
        let right = r.right - self.s(18);
        self.row_card(c, r, glyph, title, sub, right - bw, 0.0);
        let cy = (r.top + r.bottom) / 2;
        self.pill(
            c,
            rect(right - bw, cy - self.s(18), bw, self.s(36)),
            "",
            label,
            Hit::Set(BUTTON, id),
            main,
        );
    }

    pub(in super::super) fn set_option(&mut self, key: u8, v: u8) {
        let i = v as usize;
        match key {
            WALL if i < scene::NAMES.len() => self.handle(Ev::Wallpaper(format!("tema:{i}"))),
            WALL => self.modals.push(Modal::PickImage),
            ACCENT => {
                self.set.accent = i.min(THEMES.len() - 1);
                self.apply_mode();
            }
            DNSKEY => self.pick_dns(i),
            MODE => {
                self.set.mode = v;
                self.apply_mode();
            }
            SLEEP => self.set.sleep_secs = SLEEPS[i.min(3)],
            DISCARD => self.set.discard_min = DISCARDS[i.min(3)],
            LIMIT => self.set.mem_limit = LIMITS[i.min(3)],
            BURN => self.set.burn_min = BURNS[i.min(3)],
            LANG => {
                self.set.lang = i.min(lang::LANGS.len() - 1);
                lang::set(self.set.lang);
            }
            ENGINE => self.set.engine = i.min(ENGINES.len() - 1),
            TOGGLE => match i {
                0 => {
                    self.set.adblock = !self.set.adblock;
                    engine::ADBLOCK.set(self.set.adblock);
                }
                1 => self.set.bookmark_bar = !self.set.bookmark_bar,
                2 => self.set.restore = !self.set.restore,
                3 => self.set.live_wall = !self.set.live_wall,
                5 => self.set.side_tabs = !self.set.side_tabs,
                _ => self.set.updates = !self.set.updates,
            },
            _ => match i {
                0 => self.modals.push(Modal::ConfirmClearHistory),
                1 => self.modals.push(Modal::ConfirmClearData),
                2 => self.open_page(Page::Memory),
                3 => {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(&self.dir)
                        .spawn();
                }
                4 => self.command(Cmd::Burn),
                6 => self.intro_start(),
                7 => self.restart_engine(),
                8 => {
                    if let Err(e) = crate::shell::ask_default() {
                        self.modals.push(Modal::Msg(format!(
                            "{}\n\n{e}",
                            tr("Pengaturan Windows tidak bisa dibuka.")
                        )));
                    }
                }
                9 => self.modals.push(Modal::ImportMenu),
                _ => self.handle(Ev::Douse),
            },
        }
        if key != BUTTON {
            self.save_settings();
        }
    }
}
