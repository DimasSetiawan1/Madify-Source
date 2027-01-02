//! Bingkai jendela: bilah tab, toolbar, bar bookmark, tab vertikal.
//!
//! Method di sini dipanggil dari `paint`, `paint_chrome`, dan `paint_side` di ui.rs.

use crate::ui::*;

impl App {

    /// Bingkai jendela: bilah tab, toolbar, bar bookmark, dan tombol jendela.
    /// Dipanggil dari `paint` untuk area setinggi `chrome_h()`.
    pub(in super::super) fn paint_chrome(&mut self, buf: &Surface, w: i32) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let h = self.chrome_h();
        let (ga, gb) = self.grad();
        let ac = self.ac();
        let base = self.frame_col(k);
        let f = self.frame_box(w, buf.h);
        if buf.h <= h {
            c.fill(&rect(0, 0, w, h), base);
            // Sudut bingkai jendela: buang piksel di luar busur agar jendela bergaya kaca.
            c.corners(&rect(0, 0, w, buf.h), self.rs(R_WINDOW), 0x00000000);
        }

        // kartu pemberitahuan versi baru
        if let Some(v) = self.update.news.as_ref().map(|n| n.version.clone()) {
            let r = rect(f.left + s(GAP), h - s(NOTICE) + s(4), f.right - f.left - s(GAP * 2), s(NOTICE - 12));
            c.round2(&r, self.rs(R_CARD), ga, gb);
            c.round(&inset(&r, s(1)), s(15), op(lerp(k.field, ga & 0xffffff, 0.10)));
            c.logo(r.left + s(16), r.top + s(11), s(32));
            let close = rect(r.right - s(42), r.top + s(11), s(32), s(32));
            self.button(&c, close, "\u{E8BB}", Hit::NoNews, true, Some(k.dim));
            let label = if self.update.fetching { "Mengunduh…" } else { "Perbarui" };
            let bw = c.text_width(tr(label), &self.fonts.semi) + s(62);
            let b = rect(close.left - s(8) - bw, r.top + s(9), bw, s(36));
            self.pill(&c, b, "\u{E896}", label, Hit::Upgrade, !self.update.fetching);
            let l = r.left + s(62);
            c.text(&trf("Madify {} sudah tersedia", &[&v]), &RECT { left: l, top: r.top + s(8), right: b.left - s(10), bottom: r.top + s(29) }, &self.fonts.bold, k.text, LEFT);
            let sub = if cfg!(windows) {
                tr("Madify dibuka ulang setelah diperbarui, tab kamu tetap ada")
            } else {
                tr("Halaman unduhannya dibuka di tab baru")
            };
            c.text(sub, &RECT { left: l, top: r.top + s(28), right: b.left - s(10), bottom: r.top + s(47) }, &self.fonts.small, k.dim, LEFT);
        }

        // pojok kanan atas: tombol jendela gaya Windows (ikon garis di kanan atas).
        let zoomed = unsafe { IsZoomed(self.hwnd).as_bool() };
        let (bw, bh) = (s(WIN_W), s(WIN_H));
        let by = (s(TAB_H) - bh) / 2;
        let mut win_x = w - bw * 3;
        for (hit, glyph) in [
            (Hit::Min, 1u32),
            (Hit::Max, if zoomed || self.full() { 3 } else { 2 }),
            (Hit::Close, 0),
        ] {
            let r = rect(win_x, by, bw, bh);
            let g = self.glow(hit);
            let bg = if hit == Hit::Close { k.danger } else { k.hover };
            let fg = if hit == Hit::Close { lerp(k.dim, k.on_accent, g) } else { lerp(k.dim, k.text, g) };
            c.winglyph(&r, glyph, g, fg, bg, self.rs(R_WIN));
            self.hits.push((r, hit));
            win_x += bw;
        }
        let win_left = w - bw * 3 - s(GAP);

        // Aksi cepat (bookmark, unduhan, tab baru, menu) di kanan bilah tab, sebelum tombol jendela.
        let (abw, abh) = (s(ACTION_W), s(ACTION_W));
        let acy = (s(TAB_H) - abh) / 2;
        let icon_left = win_left - abw * ACTIONS;
        let url_now = self.tabs[self.active].url.clone();
        let cluster: [(Hit, &str); 4] = [
            (Hit::Star, if self.marks.iter().any(|m| m.url == url_now) { "\u{E735}" } else { "\u{E734}" }),
            (Hit::Downloads, "\u{E896}"),
            (Hit::NewTab, "\u{E710}"),
            (Hit::Menu, "\u{E712}"),
        ];
        for (i, (hit, glyph)) in cluster.into_iter().enumerate() {
            let r = rect(icon_left + i as i32 * abw, acy, abw, abh);
            widgets::action(&self.ui_style(), &c, r, glyph, hit);
            self.hits.push((r, hit));
        }

        // Bilah tab: tab tersemat dikumpulkan jadi satu kelompok ikon di kiri, lalu tab biasa.
        // Garis keliling tab aktif + panel (bubble) baru digambar setelah chrome, di `paint`.
        if !self.set.side_tabs {
            let strip_left = self.nav_x() + s(TOOL_BTN * NAVS) - s(GAP_BTN) + s(GAP);
            let avail = icon_left - strip_left;
            let pin_w = s(PIN_W);
            enum Slot { Head(u8), Tab(usize) }
            let mut slots: Vec<Slot> = Vec::new();
            let (mut headw, mut prev) = (0, 0u8);
            for i in 0..self.tabs.len() {
                let g = self.tabs[i].group;
                if g != 0 && g != prev {
                    headw += self.head_w(&c, g);
                    slots.push(Slot::Head(g));
                }
                prev = g;
                if g != 0 && self.groups.get(g as usize - 1).is_some_and(|gr| gr.collapsed) {
                    continue;
                }
                slots.push(Slot::Tab(i));
            }
            let n = slots.len() as i32;
            let pins = slots.iter().filter(|sl| matches!(sl, Slot::Tab(i) if self.tabs[*i].pinned)).count() as i32;
            let gap = s(GAP_BTN);
            let room = avail - pins * pin_w - headw - gap * (n - 1).max(0);
            let normal = n - pins;
            // Tab aktif selalu selebar TAB_ACT (supaya judulnya terbaca); tab lain berbagi sisanya.
            let act_normal = slots.iter().any(|sl| matches!(sl, Slot::Tab(i) if *i == self.active && !self.tabs[*i].pinned));
            let act_w = if act_normal { s(TAB_ACT).min(room.max(1)) } else { 0 };
            let others = (normal - i32::from(act_normal)).max(0);
            let other_w = if others > 0 { ((room - act_w).max(0) / others).clamp(1, s(TAB_MAX)) } else { 0 };
            self.tab_w = if act_normal { act_w } else if normal > 0 { (room / normal).clamp(1, s(TAB_MAX)) } else { 0 };
            // Tab mengisi tinggi bilah tab penuh; tepi bawahnya jatuh tepat di garis atas bingkai
            // konten sehingga kaki tab aktif mendarat di garis itu.
            let mut x = strip_left;
            let (ty, th) = (s(2), s(TAB_H - 2));
            // Tab tersemat berurutan dikumpulkan dalam satu pil (hanya ikon, tanpa judul).
            let mut i = 0;
            while i < slots.len() {
                match slots[i] {
                    Slot::Head(g) => {
                        let hw = self.head_w(&c, g).min(avail - (x - strip_left));
                        if hw > s(28) {
                            self.paint_group_head(&c, g, rect(x, ty, hw - gap, th), 0, &base);
                        }
                        x += hw;
                        i += 1;
                    }
                    Slot::Tab(t) if self.tabs[t].pinned => {
                        let mut j = i;
                        while j < slots.len() && matches!(slots[j], Slot::Tab(t) if self.tabs[t].pinned) {
                            j += 1;
                        }
                        let cnt = (j - i) as i32;
                        let group = rect(x, ty, cnt * pin_w - gap, th);
                        c.round(&inset(&group, s(3)), self.rs(R_FRAME), 0x59000000);
                        let mut gx = x;
                        for k in i..j {
                            if let Slot::Tab(t) = slots[k] {
                                let r = rect(gx, ty, pin_w - gap, th);
                                self.paint_pin(&c, t, r, &base, &f);
                                gx += pin_w;
                            }
                        }
                        x += cnt * pin_w;
                        i = j;
                    }
                    Slot::Tab(t) => {
                        let tw = if t == self.active { act_w } else { other_w };
                        let r = rect(x, ty, tw, th);
                        self.paint_tab(&c, t, r, tw, 0, &base, &f);
                        x += tw + gap;
                        i += 1;
                    }
                }
            }
        }

        let t = &self.tabs[self.active];
        let (page, loading, burn) = (t.page, t.loading, t.burn.is_some());
        let back = page != Page::Home;
        let fwd = if page == Page::Web { t.fwd } else { !t.url.is_empty() };
        let url = t.url.clone();
        // Toolbar di dalam bingkai: navigasi di kiri, kotak alamat, lalu kelompok aksi kanan.
        let (full_w, y) = (w, self.tool_y());
        let b = s(TOOL_BTN);
        // Navigasi: ikon outline kecil di kiri atas, tanpa latar (hover hanya warna ikon).
        let (nx, ny) = (self.nav_x(), y);
        for (i, glyph, hit, on) in [
            (0, "\u{E72B}", Hit::Back, back),
            (1, "\u{E72A}", Hit::Forward, fwd),
            (2, "\u{E72D}", Hit::Share, true),
            (3, if loading && page == Page::Web { "\u{E711}" } else { "\u{E72C}" }, Hit::Reload, true),
        ] {
            let r = rect(nx + b * i, ny, b, b);
            widgets::nav(&self.ui_style(), &c, r, glyph, hit, on);
            self.hits.push((r, hit));
        }

        // Toolbar Home hanya navigasi; kotak alamat dan pil aksi kanan tidak ditampilkan.


        let ax = self.action_x(full_w);
        let o = self.omni_rect(full_w);
        let focused = unsafe { GetFocus() } == self.edit;
        // Pil alamat tampil ringkas (gembok + domain) selama tidak diedit; kotak EDIT asli
        // (digambar Windows) menutup pil saat fokus atau pengguna mengetik.
        let editing = focused || self.typed;
        let orad = self.rs(R_LG);
        self.offer_w = 0;
        if page != Page::Home {
        self.hits.push((o, Hit::Omni));
        let g = self.glow(Hit::Omni);
        let fill = lerp(k.field, k.hover, g * 0.7);
        if editing {
            c.round(&o, orad, op(k.content));
            c.ring(&inset(&o, -1), orad + 1, 1, ac, ac);
        } else {
            c.round(&inset(&o, -1), orad + 1, op(lerp(k.line, ac, g * 0.6)));
            c.round(&o, orad, op(fill));
        }
        let (g2, fg) = match page {
            Page::Web if burn => ("\u{ECAD}", k.warning),
            Page::Web if url.starts_with("https://") => ("\u{E72E}", k.dim),
            Page::Web => ("\u{E7BA}", k.warning),
            _ => ("\u{E721}", k.dim),
        };
        let iy = o.top + (o.bottom - o.top - s(ICON)) / 2;
        c.text(g2, &rect(o.left + s(10), iy, s(ICON), s(16)), &self.fonts.icon, fg, CENTER);
        if !editing {
            // Teks pil: domain untuk halaman web, alamat internal untuk halaman madify://.
            let shown = match page {
                Page::Web => host_of(&url).to_string(),
                _ => {
                    let a = self.tabs[self.active].address();
                    if a.is_empty() { tr("Cari di web atau ketik alamat").to_string() } else { a.to_string() }
                }
            };
            let dim = if page == Page::Web { k.text } else { k.dim };
            c.text(&shown, &rect(o.left + s(32), o.top, (o.right - o.left - s(44)).max(0), o.bottom - o.top), &self.fonts.ui, dim, LEFT);
        }
        let tail = if page == Page::Web { s(36) } else { s(4) };
        self.offer_w = 0;
        if page == Page::Web {
            if let Some(label) = self.ext_offer() {
                let bw = c.text_width(tr(label), &self.fonts.semi) + s(28);
                // Di jendela sempit alamatnya lebih penting daripada tombolnya.
                if o.right - o.left > bw + s(140) {
                    let r = rect(o.right - tail - bw, o.top + s(4), bw, o.bottom - o.top - s(8));
                    let hit = Hit::Ext(0, crate::services::ext::INSTALL);
                    let main = label != "Terpasang";
                    if main {
                        c.round(&r, self.rs(R_LG), op(k.accent_button));
                    } else {
                        c.round(&r, self.rs(R_LG), op(k.hover));
                    }
                    c.text(tr(label), &r, &self.fonts.semi, if main { k.on_accent } else { k.text }, CENTER);
                    self.hits.push((r, hit));
                    self.offer_w = bw + s(8) + tail;
                }
            }
        }
        }

        // Meter Api: isi pil mengikuti pemakaian memori
        if page != Page::Home {
        let pw = self.dl_pill_w(full_w);
        if self.ext_w() > 0 {
            let px = ax - s(GAP * 2 + 2) - pw - s(34) * 2 - s(GAP_BTN * 2);
            let bar = self.ext_bar();
            let n = bar.len() as i32;
            for (idx, (i, on)) in bar.into_iter().enumerate() {
                let bx = px + (idx as i32) * s(34);
                self.paint_ext_pin(&c, rect(bx, y, s(34), s(34)), i, on);
            }
            self.button(&c, rect(px + n * s(34) + s(GAP_BTN), y, s(34), s(34)), "\u{EA86}", Hit::Ext(0, crate::services::ext::PUZZLE), true, None);
        }
        if pw > 0 {
            self.paint_dl_pill(&c, rect(ax - s(GAP) - pw, y, pw - s(6), b));
        }
        let m = rect(ax - s(GAP) - pw - s(96), y, s(92), b);
        let g = self.glow(Hit::Meter);
        let hr = (m.bottom - m.top) / 2;
        c.round(&m, hr, op(lerp(k.hover, k.line, g)));
        c.round(&inset(&m, 1), hr - 1, op(lerp(k.field, k.hover, g)));
        let heat = self.heat();
        let hot = lerp(k.success, k.warning, heat * 2.0);
        let hot = if heat > 0.5 { lerp(k.warning, k.danger, heat * 2.0 - 1.0) } else { hot };
        let d = rect(m.left + s(7), m.top + (b - s(18)) / 2, s(18), s(18));
        c.arc(&d, s(2), op(k.hover), 0.0, 360.0);
        c.arc(&d, s(2), op(hot), -90.0, (360.0 * heat).max(8.0));
        let label = match &self.doused {
            Some((_, Some(mb), _)) if *mb > 0 => format!("−{mb} MB"),
            Some((_, Some(_), _)) => tr("Sudah hemat").into(),
            Some(_) => tr("Padam…").into(),
            None => format!("{} MB", self.mem_total()),
        };
        c.text(&label, &rect(m.left + s(30), m.top, s(58), b), &self.fonts.small, k.text, LEFT);
        self.hits.push((m, Hit::Meter));
        }

        // Bar bookmark di dalam bingkai, di bawah toolbar.
        let book = self.book_h();
        if book > 0 {
            // Bar bookmark: tepat di bawah toolbar, di dalam bingkai konten.
            let by = s(TAB_H + EDGE + TOOL_H);
            c.fill(&rect(f.left + 1, by, f.right - f.left - 2, 1), k.line);
            let mut x = f.left + s(TAB_PAD);
            for i in 0..self.marks.len() {
                let m = &self.marks[i];
                let bw = (c.text_width(&m.title, &self.fonts.small) + s(40)).min(s(180));
                if x + bw > f.right - s(TAB_PAD) {
                    break;
                }
                let r = rect(x, by + (book - s(26)) / 2, bw, s(26));
                let g = self.glow(Hit::Mark(i));
                if g > 0.0 {
                    c.round(&r, self.rs(R_ROW), ((g * 255.0) as u32) << 24 | k.hover);
                }
                self.badge(&c, &m.url, &m.title, x + s(8), r.top + s(5), s(16), self.icons.get(host_of(&m.url)));
                c.text(&m.title, &rect(x + s(30), r.top, bw - s(36), s(26)), &self.fonts.small, lerp(k.dim, k.text, 0.5 + g * 0.5), LEFT);
                self.hits.push((r, Hit::Mark(i)));
                x += bw + s(4);
            }
        }
        if loading && page == Page::Web {
            // garis muat 2px accent di tepi bawah toolbar
            let seg = (f.right - f.left) / 3;
            let x = f.left + ((self.spin / 360.0) * ((f.right - f.left) + seg) as f32) as i32 - seg;
            let left = x.max(f.left);
            let right = (x + seg).min(f.right);
            if right > left {
                c.fill(&rect(left, h - s(2), right - left, s(2)), k.accent);
            }
        } else if page == Page::Web && self.tabs[self.active].err.is_none() && self.set.bookmark_bar && !self.marks.is_empty() {
            // bar bookmark: tepi bawah bingkai
            c.fill(&rect(f.left, h - 1, f.right - f.left, 1), k.line);
        }
    }
    /// Garis tepi atas bingkai konten dan sudut atasnya. (Bukan lagi dipakai: tab aktif kini
    /// menyatu dengan bingkai lewat `bubble`.)
    #[allow(dead_code)]
    pub(crate) fn paint_frame_top(&self, c: &Canvas, f: &RECT) {
        let k = self.col();
        let y = f.top;
        let rad = self.rs(R_FRAME);
        c.fill(&rect(f.left + rad, y, (f.right - f.left - rad * 2).max(0), 1), k.line);
        // Sudut atas bingkai: busur seperempat lingkaran di kiri atas dan kanan atas, digambar
        // sebagai path (bukan kotak) supaya latar di luar bingkai tidak ikut terpotong.
        let r = rad.max(0) as f32;
        for a0 in [180.0f32, 270.0f32] {
            let x = if a0 > 200.0 { (f.right - rad) as f32 } else { f.left as f32 };
            c.stroke_arc(x, y as f32, r, a0, op(k.line));
        }
    }

    /// Isi bingkai di belakang tab aktif: latar `content` di dalam tab dan kaki-kakinya.
    /// Dipanggil sebelum tab digambar; koordinat kanvas = koordinat jendela.
    ///
    /// Bentuknya satu path: sisi kiri turun lalu melengkung cekung ke garis atas bingkai (`f.top`),
    /// sepanjang garis atas ke kaki kanan, lalu naik ke sisi kanan tab. Latar tab di atas garis
    /// tetap memakai sudut bulat `rad`; `GdipFillPath` anti-ali di tepi sehingga perpotongan
    /// dengan garis lurus tidak bergerigi.
    pub(crate) fn fill_frame(&self, c: &Canvas, r: &RECT, f: &RECT, rad: i32, col: u32) {
        let s = |v: i32| self.s(v);
        // Kaki tab aktif: cekung, selebar `R_FRAME`, tingginya dari garis atas bingkai ke tepi
        // bawah tab + 1px garis. `gap` = jarak tambahan di luar sisi tab supaya kaki menempel.
        c.seam(r, rad, f.top, s(R_FRAME), s(GAP_BTN), r.bottom - f.top + 1, op(col));
    }

    pub(crate) fn group_label(&self, g: u8) -> String {
        match self.groups.get(g as usize - 1) {
            Some(info) if info.collapsed => {
                let n = self.tabs.iter().filter(|t| t.group == g).count();
                format!("{} {}", info.name, n)
            }
            Some(info) => info.name.clone(),
            None => String::new(),
        }
    }

    pub(crate) fn head_w(&self, c: &Canvas, g: u8) -> i32 {
        self.s(34) + c.text_width(&self.group_label(g), &self.fonts.ui)
    }

    /// Kepala grup di bar tab: titik warna + nama, klik untuk lipat/buka.
    /// `base` = warna bingkai di belakangnya, `dy` = jarak kanvas dari atas jendela.
    pub(crate) fn paint_group_head(&mut self, c: &Canvas, g: u8, r: RECT, dy: i32, base: &u32) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let k = self.col();
        let Some(col) = self.groups.get(g as usize - 1).map(|g| Self::GROUP_COLS[(g.color as usize - 1) % 6]) else { return };
        let label = self.group_label(g);
        let on = self.tabs.get(self.active).is_some_and(|t| t.group == g);
        let v = self.glow(Hit::Group(g));
        let fg = lerp(k.dim, k.text, 0.6 + v * 0.4);
        let pill = inset(&r, s(2));
        if on {
            // Grup yang memuat tab aktif: pil berwarna aksen lembut, sama seperti latar tab.
            c.round(&pill, self.rs(R_CHIP), op(lerp(*base, col, 0.22)));
        } else if v > 0.0 {
            c.round(&pill, self.rs(R_CHIP), ((v * 255.0) as u32) << 24 | k.field);
        }
        let d = s(8);
        let dot = rect(pill.left + s(8), pill.top + (pill.bottom - pill.top - d) / 2, d, d);
        c.round(&dot, d / 2, 0xff00_0000 | col);
        if pill.right - pill.left > s(26) {
            c.text(&label, &RECT { left: dot.right + s(6), top: pill.top, right: pill.right - s(4), bottom: pill.bottom }, &self.fonts.ui, fg, LEFT);
        }
        self.hits.push((RECT { top: r.top + dy, bottom: r.bottom + dy, ..r }, Hit::Group(g)));
    }

    /// Warna strip untuk grup tab 1..=6.
    pub(crate) const GROUP_COLS: [u32; 6] = [0x00e0_263c, 0x00ff_8a2a, 0x00f2_c230, 0x003e_c46d, 0x003a_88ff, 0x009b_6bff];

    /// Satu tab di `r` (koordinat kanvas). `tw` = lebar jatahnya; `dy` = jarak kanvas dari atas
    /// jendela (nol untuk bar tab atas); `base` = warna bingkai di belakang tab; `f` = bingkai
    /// konten di kanvas yang sama.
    /// Tab aktif digambar menyatu dengan bingkai konten: lengkung di kedua kakinya turun ke
    /// garis atas bingkai, lalu latarnya diisi warna `content` sampai lewat tepi atas bingkai.
    pub(crate) fn paint_tab(&mut self, c: &Canvas, i: usize, r: RECT, tw: i32, dy: i32, base: &u32, f: &RECT) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        let ac = self.ac();
        let down = |r: RECT| RECT { top: r.top + dy, bottom: r.bottom + dy, ..r };
        let t = &self.tabs[i];
        let (id, on) = (t.id, i == self.active);
        let v = self.glow(Hit::Tab(id)).max(self.glow(Hit::TabClose(id))).max(self.glow(Hit::TabAudio(id)));
        let side = dy > 0;
        let _ = f;
        if on {
            if side {
                // Tab vertikal: latar tab aktif + titik accent 6px di tepi kiri.
                c.round(&r, self.rs(R_LG), op(k.selected));
                let dot = rect(r.left + s(2), r.top + (height(&r) - s(6)) / 2, s(6), s(6));
                c.round(&dot, s(3), op(ac));
            } else {
                // Tab aktif bagian dari satu bubble: tidak ada latar sendiri, hanya dicatat
                // kotaknya supaya garis kelilingnya digambar setelah chrome.
                self.active_tab = Some(r);
            }
        }
        if let Some(end) = t.burn {
            // sumbu Tab Bara: memendek sampai tab hangus
            let total = (self.set.burn_min * 60).max(1) as f32;
            let left = (end.saturating_duration_since(Instant::now()).as_secs_f32() / total).clamp(0.0, 1.0);
            let full = width(&r) - s(20);
            let len = ((full as f32 * left) as i32).max(s(4));
            c.round(&rect(r.left + s(10), r.bottom - s(3), full, s(2)), s(1), op(k.field));
            c.round2(&rect(r.left + s(10), r.bottom - s(3), len, s(2)), s(1), op(k.warning), op(lerp(k.warning, k.danger, 0.35)));
            c.round(&rect(r.left + s(8) + len, r.bottom - s(5), s(6), s(6)), s(3), op(k.warning));
        } else if on && t.loading && t.page == Page::Web {
            let track = (width(&r) - s(20)).max(1);
            let len = (track / 3).max(s(8));
            let phase = (self.spin / 360.0 * (track + len) as f32) as i32;
            let x = r.left + s(10) + phase - len;
            let left = x.max(r.left + s(10));
            let right = (x + len).min(r.right - s(10));
            if right > left {
                c.round2(&rect(left, r.bottom - s(3), right - left, s(3)), s(2), ga, gb);
            }
        }
        if t.group != 0 {
            if let Some(col) = self.groups.get(t.group as usize - 1).map(|g| g.color) {
                let gc = 0xff00_0000 | Self::GROUP_COLS[(col as usize - 1) % 6];
                c.round(&rect(r.left + s(7), r.top + s(2), (r.right - r.left - s(14)).max(s(4)), s(3)), s(2), gc);
            }
        }
        self.hits.push((down(r), Hit::Tab(id)));
        let mut x = r.left + s(11);
        let mut right = r.right - s(6);
        if tw >= s(40) {
            let iy = r.top + (height(&r) - s(FAV)) / 2;
            let ir = rect(x, iy, s(FAV), s(FAV));
            if t.loading {
                c.arc(&ir, self.rs(R_FAV), op(ac), self.spin, 260.0);
            } else if t.burn.is_some() && t.page != Page::Web {
                c.text("\u{ECAD}", &ir, &self.fonts.icon, k.warning, CENTER);
            } else if t.page == Page::Web {
                self.badge(c, &t.url, t.label(), x, iy, s(FAV), t.icon.as_ref());
            } else {
                let g = match t.page {
                    Page::History => "\u{E81C}",
                    Page::Bookmarks => "\u{E734}",
                    Page::Settings => "\u{E713}",
                    Page::Memory => "\u{E950}",
                    Page::Downloads => "\u{E896}",
                    Page::Extensions => "\u{EA86}",
                    _ => "",
                };
                if g.is_empty() {
                    c.logo(x - s(1), iy - s(1), s(18));
                } else {
                    c.text(g, &ir, &self.fonts.icon, ac, CENTER);
                }
            }
            x += s(FAV + 8);
        }
        let close = tw >= s(90) || (on && tw >= s(64));
        let sleeping = t.page == Page::Web && t.view.as_ref().is_none_or(|v| v.suspended) && !t.creating;
        let audio = (t.audio || t.muted).then_some(t.muted);
        if close {
            let cr = rect(right - s(24), r.top + (r.bottom - r.top - s(24)) / 2, s(24), s(24));
            if on || v > 0.0 {
                let g = self.glow(Hit::TabClose(id));
                if g > 0.0 {
                    c.round(&cr, self.rs(R_SM), alpha(k.danger, (g * 255.0) as u8));
                }
                c.text("\u{E8BB}", &cr, &self.fonts.tiny, lerp(k.dim, k.on_accent, g), CENTER);
            }
            self.hits.push((down(cr), Hit::TabClose(id)));
            right -= s(28);
        }
        if let (Some(m), true) = (audio, tw >= s(110)) {
            let ar = rect(right - s(20), r.top + (r.bottom - r.top - s(21)) / 2, s(20), s(21));
            c.text(if m { "\u{E74F}" } else { "\u{E767}" }, &ar, &self.fonts.icon, ac, CENTER);
            self.hits.push((down(ar), Hit::TabAudio(id)));
            right -= s(24);
        }
        if right > x + s(8) {
            let fg = if on { k.text } else if sleeping { lerp(*base, k.dim, 0.6) } else { lerp(k.dim, k.text, v) };
            let label = t.label();
            if on && !side && self.fonts.tab.px() > 0 {
                // Teks tab aktif digambar di atas bentuk tab + kaki yang sudah diisi `fill_frame`,
                // jadi latarnya tidak ditimpa lagi (fill = 0).
                let tr = RECT { left: x, top: r.top, right, bottom: r.bottom };
                c.shape_text(&tr, 0, 0, label, fg, &self.fonts.tab);
            } else {
                c.text(label, &RECT { left: x, top: r.top, right, bottom: r.bottom }, &self.fonts.ui, fg, LEFT);
            }
        }
    }

    /// Tab yang disematkan: hanya ikon di dalam kotak kecil, tanpa judul.
    pub(crate) fn paint_pin(&mut self, c: &Canvas, i: usize, r: RECT, base: &u32, f: &RECT) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let ac = self.ac();
        let t = &self.tabs[i];
        let (id, on) = (t.id, i == self.active);
        let v = self.glow(Hit::Tab(id));
        let rad = self.rs(R_FRAME);
        if on {
            self.fill_frame(c, &r, f, rad, k.content);
        } else if v > 0.0 {
            c.round(&r, self.rs(R_CHIP), ((v * 255.0) as u32) << 24 | k.hover);
        }
        self.hits.push((r, Hit::Tab(id)));
        let d = s(FAV);
        let ir = rect(r.left + (width(&r) - d) / 2, r.top + (height(&r) - d) / 2, d, d);
        if t.loading {
            c.arc(&ir, self.rs(R_FAV), op(ac), self.spin, 260.0);
        } else if t.page == Page::Web {
            self.badge(c, &t.url, t.label(), ir.left, ir.top, d, t.icon.as_ref());
        } else {
            let g = match t.page {
                Page::History => "\u{E81C}",
                Page::Bookmarks => "\u{E734}",
                Page::Settings => "\u{E713}",
                Page::Memory => "\u{E950}",
                Page::Downloads => "\u{E896}",
                Page::Extensions => "\u{EA86}",
                _ => "",
            };
            if g.is_empty() {
                c.logo(ir.left - s(1), ir.top - s(1), s(18));
            } else {
                c.text(g, &ir, &self.fonts.icon, ac, CENTER);
            }
        }
        if t.audio || t.muted {
            let ar = rect(ir.right - s(7), ir.top - s(5), s(12), s(12));
            c.round(&ar, s(6), op(k.content));
            c.text(if t.muted { "\u{E74F}" } else { "\u{E767}" }, &ar, &self.fonts.tiny, ac, CENTER);
        }
        if t.burn.is_some() {
            c.round(&rect(r.left + s(9), r.bottom - s(4), r.right - r.left - s(18), s(2)), s(1), op(k.warning));
        }
        let _ = base;
    }
    /// Bar tab samping, digambar di kanvasnya sendiri yang mulai di `dy`.
    pub(in super::super) fn paint_side(&mut self, buf: &Surface, dy: i32) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let base = if self.private { lerp(k.bar, k.private_accent, 0.28) } else { k.bar };
        c.fill(&rect(0, 0, buf.w, buf.h), base);
        let (w, step, top) = (buf.w - s(16), s(34), s(48));
        enum Slot { Head(u8), Tab(usize) }
        let mut slots: Vec<Slot> = Vec::new();
        let mut prev = 0u8;
        for i in 0..self.tabs.len() {
            let g = self.tabs[i].group;
            if g != 0 && g != prev {
                slots.push(Slot::Head(g));
            }
            prev = g;
            if g != 0 && self.groups.get(g as usize - 1).is_some_and(|gr| gr.collapsed) {
                continue;
            }
            slots.push(Slot::Tab(i));
        }
        let n = slots.len() as i32;
        let act = slots.iter().position(|sl| matches!(sl, Slot::Tab(i) if *i == self.active)).unwrap_or(0) as i32;
        let view = (buf.h - top - s(6)).max(step);
        let id = self.tabs[self.active].id;
        if id != self.side_seen {
            self.side_seen = id;
            let y = act * step;
            self.side_scroll = self.side_scroll.min(y).max(y + step - view);
        }
        self.side_scroll = self.side_scroll.clamp(0, (n * step - view).max(0));
        for (si, sl) in slots.iter().enumerate() {
            let y = top + si as i32 * step - self.side_scroll;
            if y + step > top && y < buf.h {
                match *sl {
                    Slot::Head(g) => self.paint_group_head(&c, g, rect(s(8), y, w, s(33)), dy, &base),
                    Slot::Tab(i) => self.paint_tab(&c, i, rect(s(8), y, w, s(33)), w + s(4), dy, &base, &rect(0, 0, buf.w, buf.h)),
                }
            }
        }
        // Kepala digambar terakhir supaya tab yang tergulir tidak menembusnya.
        c.fill(&rect(0, 0, buf.w, top), base);
        let r = rect(s(8), s(6), w, s(33));
        let real = RECT { top: r.top + dy, bottom: r.bottom + dy, ..r };
        self.hits.iter_mut().filter(|(_, h)| matches!(h, Hit::Tab(_) | Hit::TabClose(_) | Hit::TabAudio(_) | Hit::Group(_))).for_each(|(r, _)| r.top = r.top.max(dy + top));
        let g = self.glow(Hit::NewTab);
        c.round(&r, self.rs(R_CHIP), op(lerp(lerp(k.field, base, 0.35), k.hover, g)));
        let wide = w > s(100);
        c.text("\u{E710}", &rect(r.left + if wide { s(9) } else { (w - s(20)) / 2 }, r.top, s(20), s(33)), &self.fonts.icon, self.ac(), CENTER);
        if wide {
            c.text(tr("Tab baru"), &RECT { left: r.left + s(36), right: r.right - s(8), ..r }, &self.fonts.semi, k.text, LEFT);
        }
        self.hits.push((real, Hit::NewTab));
        c.fill(&rect(buf.w - 1, 0, 1, buf.h), k.field);
    }
}
