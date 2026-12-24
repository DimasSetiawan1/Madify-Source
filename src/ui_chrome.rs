//! Bingkai jendela: bilah judul, tab, grup tab, dan tab vertikal.
//!
//! Method di sini dipanggil dari `paint` dan `paint_chrome` di ui.rs.

use super::*;

impl App {
    pub(in super::super) fn paint_chrome(&mut self, buf: &Surface, w: i32) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let h = self.chrome_h();
        let (ga, gb) = self.grad();
        let ac = self.ac();
        let base = if self.private {
            lerp(k.bar, 0x4a2a86, 0.45)
        } else {
            k.bar
        };
        c.fill(&rect(0, 0, w, h), base);

        // kartu pemberitahuan versi baru
        if let Some(v) = self.update.news.as_ref().map(|n| n.version.clone()) {
            let r = rect(s(10), h - s(NOTICE) + s(4), w - s(20), s(NOTICE - 12));
            c.round2(&r, self.rs(R_CARD), ga, gb);
            c.round(
                &inset(&r, s(1)),
                s(15),
                op(lerp(k.field, ga & 0xffffff, 0.10)),
            );
            c.logo(r.left + s(16), r.top + s(11), s(32));
            let close = rect(r.right - s(42), r.top + s(11), s(32), s(32));
            self.button(&c, close, "\u{E8BB}", Hit::NoNews, true, Some(k.dim));
            let label = if self.update.fetching {
                "Mengunduh…"
            } else {
                "Perbarui"
            };
            let bw = c.text_width(tr(label), &self.fonts.semi) + s(62);
            let b = rect(close.left - s(8) - bw, r.top + s(9), bw, s(36));
            self.pill(
                &c,
                b,
                "\u{E896}",
                label,
                Hit::Upgrade,
                !self.update.fetching,
            );
            let l = r.left + s(62);
            c.text(
                &trf("Madify {} sudah tersedia", &[&v]),
                &RECT {
                    left: l,
                    top: r.top + s(8),
                    right: b.left - s(10),
                    bottom: r.top + s(29),
                },
                &self.fonts.bold,
                k.text,
                LEFT,
            );
            let sub = tr("Madify dibuka ulang setelah diperbarui, tab kamu tetap ada");
            c.text(
                sub,
                &RECT {
                    left: l,
                    top: r.top + s(28),
                    right: b.left - s(10),
                    bottom: r.top + s(47),
                },
                &self.fonts.small,
                k.dim,
                LEFT,
            );
        }

        // tombol jendela
        let zoomed = unsafe { IsZoomed(self.hwnd) }.as_bool();
        for (i, (g, hit)) in [
            ("\u{E8BB}", Hit::Close),
            (
                if zoomed || self.full() {
                    "\u{E923}"
                } else {
                    "\u{E922}"
                },
                Hit::Max,
            ),
            ("\u{E921}", Hit::Min),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(w - s(46) * (i as i32 + 1), 0, s(46), s(36));
            let v = self.glow(hit);
            if v > 0.0 {
                c.fill(
                    &r,
                    lerp(base, if hit == Hit::Close { 0xe0263c } else { k.hover }, v),
                );
            }
            c.text(g, &r, &self.fonts.tiny, k.text, CENTER);
            self.hits.push((r, hit));
        }

        if !self.set.side_tabs {
            let avail = w - s(10 + 44 + 138 + 24);
            let pin_w = s(44);
            enum Slot {
                Head(u8),
                Tab(usize),
            }
            let mut slots: Vec<Slot> = Vec::new();
            let (mut headw, mut vis, mut prev) = (0, 0, 0u8);
            for i in 0..self.tabs.len() {
                let g = self.tabs[i].group;
                if g != 0 && g != prev {
                    headw += self.head_w(&c, g);
                    slots.push(Slot::Head(g));
                }
                prev = g;
                if g != 0
                    && self
                        .groups
                        .get(g as usize - 1)
                        .is_some_and(|gr| gr.collapsed)
                {
                    continue;
                }
                if !self.tabs[i].pinned {
                    vis += 1;
                }
                slots.push(Slot::Tab(i));
            }
            let pins = slots
                .iter()
                .filter(|sl| matches!(sl, Slot::Tab(i) if self.tabs[*i].pinned))
                .count() as i32;
            self.tab_w = ((avail - pins * pin_w - headw) / vis.max(1)).clamp(1, s(224));
            let mut x = s(10);
            for sl in &slots {
                match *sl {
                    Slot::Head(g) => {
                        let hw = self.head_w(&c, g);
                        self.paint_group_head(&c, g, rect(x, s(6), hw - s(4), s(33)), 0);
                        x += hw;
                    }
                    Slot::Tab(i) => {
                        let tw = if self.tabs[i].pinned {
                            pin_w
                        } else {
                            self.tab_w
                        };
                        self.paint_tab(&c, i, rect(x, s(6), (tw - s(4)).max(1), s(33)), tw, 0);
                        x += tw;
                    }
                }
            }
            self.button(
                &c,
                rect(x + s(2), s(7), s(32), s(31)),
                "\u{E710}",
                Hit::NewTab,
                true,
                None,
            );
        }

        let t = &self.tabs[self.active];
        let (page, loading, burn) = (t.page, t.loading, t.burn.is_some());
        let back = page != Page::Home;
        let fwd = if page == Page::Web {
            t.fwd
        } else {
            !t.url.is_empty()
        };
        let url = t.url.clone();
        // Dengan tab vertikal toolbar menempati baris paling atas, di kiri tombol jendela.
        let (full_w, w, y) = (w, self.bar_w(w), s(47) - self.lift());
        self.button(
            &c,
            rect(s(10), y, s(34), s(34)),
            "\u{E72B}",
            Hit::Back,
            back,
            None,
        );
        self.button(
            &c,
            rect(s(47), y, s(34), s(34)),
            "\u{E72A}",
            Hit::Forward,
            fwd,
            None,
        );
        let g = if loading && page == Page::Web {
            "\u{E711}"
        } else {
            "\u{E72C}"
        };
        self.button(&c, rect(s(84), y, s(34), s(34)), g, Hit::Reload, true, None);
        self.button(
            &c,
            rect(s(121), y, s(34), s(34)),
            "\u{E80F}",
            Hit::Home,
            true,
            None,
        );

        let o = self.omni_rect(full_w);
        let focused = unsafe { GetFocus() } == self.edit;
        if focused {
            c.round2(
                &inset(&o, -s(5)),
                s(22),
                0x30 << 24 | ga & 0xffffff,
                0x30 << 24 | gb & 0xffffff,
            );
            c.round2(&inset(&o, -s(2)), self.rs(R_BTN), ga, gb);
        } else {
            let g = self.glow(Hit::Omni);
            c.round(&inset(&o, -1), s(18), op(lerp(k.hover, ac, g * 0.6)));
        }
        c.round(&o, s(17), op(k.field));
        self.hits.push((o, Hit::Omni));
        let (g, fg) = match page {
            Page::Web if burn => ("\u{ECAD}", 0xffa63a),
            Page::Web if url.starts_with("https://") => ("\u{E72E}", ac),
            Page::Web => ("\u{E7BA}", 0xffb03a),
            _ => ("\u{E721}", k.dim),
        };
        c.text(
            g,
            &rect(o.left + s(9), o.top, s(22), s(34)),
            &self.fonts.icon,
            fg,
            CENTER,
        );
        if page == Page::Web && !self.private {
            let marked = self.marks.iter().any(|m| m.url == url);
            let (g, col) = if marked {
                ("\u{E735}", ac)
            } else {
                ("\u{E734}", k.dim)
            };
            self.button(
                &c,
                rect(o.right - s(34), o.top + s(3), s(28), s(28)),
                g,
                Hit::Star,
                true,
                Some(col),
            );
        }

        self.offer_w = 0;
        if let Some(label) = self.ext_offer() {
            let bw = c.text_width(tr(label), &self.fonts.semi) + s(28);
            // Di jendela sempit alamatnya lebih penting daripada tombolnya.
            if o.right - o.left > bw + s(140) {
                let r = rect(o.right - s(38) - bw, o.top + s(4), bw, s(26));
                let hit = Hit::Ext(0, super::ext::INSTALL);
                let main = label != "Terpasang";
                if main {
                    c.round2(
                        &inset(&r, -(s(2) as f32 * self.glow(hit)) as i32),
                        self.rs(R_ROW),
                        ga,
                        gb,
                    );
                } else {
                    c.round(&r, s(13), op(k.hover));
                }
                c.text(
                    tr(label),
                    &r,
                    &self.fonts.semi,
                    if main { 0xffffff } else { k.text },
                    CENTER,
                );
                self.hits.push((r, hit));
                self.offer_w = bw + s(8);
            }
        }

        // Meter Api: isi pil mengikuti pemakaian memori
        let pw = self.dl_pill_w(w);
        if self.ext_w() > 0 {
            let px = w - s(152) - pw - s(40);
            let bar = self.ext_bar();
            let n = bar.len() as i32;
            for (idx, (i, on)) in bar.into_iter().enumerate() {
                let bx = px - (n - idx as i32) * s(34);
                self.paint_ext_pin(&c, rect(bx, y, s(34), s(34)), i, on);
            }
            self.button(
                &c,
                rect(px, y, s(34), s(34)),
                "\u{EA86}",
                Hit::Ext(0, super::ext::PUZZLE),
                true,
                None,
            );
        }
        if pw > 0 {
            self.paint_dl_pill(&c, rect(w - s(152) - pw, y + s(1), pw - s(8), s(32)));
        }
        let m = rect(w - s(152), y + s(1), s(98), s(32));
        let g = self.glow(Hit::Meter);
        c.round(&m, self.rs(R_CARD), op(lerp(k.hover, ac, g * 0.6)));
        c.round(&inset(&m, 1), s(15), op(lerp(k.field, k.hover, g)));
        let heat = self.heat();
        let hot = lerp(0x3cc98a, 0xffa63a, heat * 2.0);
        let hot = if heat > 0.5 {
            lerp(0xffa63a, 0xff3b4e, heat * 2.0 - 1.0)
        } else {
            hot
        };
        let d = rect(m.left + s(7), m.top + s(6), s(20), s(20));
        c.arc(&d, s(2), op(k.hover), 0.0, 360.0);
        c.arc(&d, s(2), op(hot), -90.0, (360.0 * heat).max(8.0));
        c.text("\u{ECAD}", &d, &self.fonts.tiny, hot, CENTER);
        let label = match &self.doused {
            Some((_, Some(mb), _)) if *mb > 0 => format!("−{mb} MB"),
            Some((_, Some(_), _)) => tr("Sudah hemat").into(),
            Some(_) => tr("Padam…").into(),
            None => format!("{} MB", self.mem_total()),
        };
        c.text(
            &label,
            &rect(m.left + s(32), m.top, s(64), s(32)),
            &self.fonts.small,
            k.text,
            LEFT,
        );
        self.hits.push((m, Hit::Meter));
        self.button(
            &c,
            rect(w - s(44), y, s(34), s(34)),
            "\u{E712}",
            Hit::Menu,
            true,
            None,
        );

        let w = full_w;
        if self.set.bookmark_bar {
            let mut x = s(10);
            for i in 0..self.marks.len() {
                let m = &self.marks[i];
                let bw = (c.text_width(&m.title, &self.fonts.small) + s(40)).min(s(180));
                if x + bw > w - s(8) {
                    break;
                }
                let r = rect(x, s(88) - self.lift(), bw, s(27));
                let g = self.glow(Hit::Mark(i));
                if g > 0.0 {
                    c.round(&r, s(9), ((g * 255.0) as u32) << 24 | k.hover);
                }
                self.badge(
                    &c,
                    &m.url,
                    &m.title,
                    x + s(8),
                    r.top + s(5),
                    s(16),
                    self.icons.get(host_of(&m.url)),
                );
                c.text(
                    &m.title,
                    &rect(x + s(30), r.top, bw - s(36), s(27)),
                    &self.fonts.small,
                    lerp(k.dim, k.text, 0.5 + g * 0.5),
                    LEFT,
                );
                self.hits.push((r, Hit::Mark(i)));
                x += bw + s(4);
            }
        }
        if loading && page == Page::Web {
            // garis muat yang berjalan
            let seg = w / 3;
            let x = ((self.spin / 360.0) * (w + seg) as f32) as i32 - seg;
            c.fill(&rect(0, h - s(2), w, s(2)), k.hover);
            c.round2(&rect(x, h - s(2), seg, s(3)), s(1), ga, gb);
        } else if page != Page::Home {
            c.fill(&rect(0, h - 1, w, 1), k.field);
        }
    }

    fn group_label(&self, g: u8) -> String {
        match self.groups.get(g as usize - 1) {
            Some(info) if info.collapsed => {
                let n = self.tabs.iter().filter(|t| t.group == g).count();
                format!("{} {}", info.name, n)
            }
            Some(info) => info.name.clone(),
            None => String::new(),
        }
    }

    fn head_w(&self, c: &Canvas, g: u8) -> i32 {
        self.s(34) + c.text_width(&self.group_label(g), &self.fonts.ui)
    }

    /// Kepala grup di bar tab: titik warna + nama, klik untuk lipat/buka.
    fn paint_group_head(&mut self, c: &Canvas, g: u8, r: RECT, dy: i32) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let k = self.col();
        let Some(col) = self
            .groups
            .get(g as usize - 1)
            .map(|g| Self::GROUP_COLS[(g.color as usize - 1) % 6])
        else {
            return;
        };
        let label = self.group_label(g);
        c.round(&r, s(9), 0x3300_0000 | (col & 0xff_ffff));
        c.round(
            &rect(r.left + s(9), r.top + s(12), s(9), s(9)),
            s(4),
            0xff00_0000 | col,
        );
        c.text(
            &label,
            &RECT {
                left: r.left + s(24),
                top: r.top,
                right: r.right - s(6),
                bottom: r.bottom,
            },
            &self.fonts.ui,
            k.text,
            LEFT,
        );
        self.hits.push((
            RECT {
                top: r.top + dy,
                bottom: r.bottom + dy,
                ..r
            },
            Hit::Group(g),
        ));
    }

    /// Warna strip untuk grup tab 1..=6.
    const GROUP_COLS: [u32; 6] = [
        0x00e0_263c,
        0x00ff_8a2a,
        0x00f2_c230,
        0x003e_c46d,
        0x003a_88ff,
        0x009b_6bff,
    ];

    /// Satu tab di `r`. `tw` = lebar jatahnya; `dy` = jarak kanvas dari atas jendela (nol untuk bar tab atas).
    fn paint_tab(&mut self, c: &Canvas, i: usize, r: RECT, tw: i32, dy: i32) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        let ac = self.ac();
        let down = |r: RECT| RECT {
            top: r.top + dy,
            bottom: r.bottom + dy,
            ..r
        };
        let t = &self.tabs[i];
        let (id, on) = (t.id, i == self.active);
        let v = self
            .glow(Hit::Tab(id))
            .max(self.glow(Hit::TabClose(id)))
            .max(self.glow(Hit::TabAudio(id)));
        if on {
            c.round(&r, self.rs(R_CHIP), op(lerp(k.hover, ac, 0.22)));
            c.round(&inset(&r, 1), s(10), op(k.hover));
        } else if v > 0.0 {
            c.round(&r, self.rs(R_CHIP), ((v * 255.0) as u32) << 24 | k.field);
        } else if dy == 0 && i + 1 < self.tabs.len() && i + 1 != self.active {
            c.fill(&rect(r.right + s(1), r.top + s(10), 1, s(13)), k.hover);
        }
        if let Some(end) = t.burn {
            // sumbu Tab Bara: memendek sampai tab hangus
            let total = (self.set.burn_min * 60).max(1) as f32;
            let left = (end.saturating_duration_since(Instant::now()).as_secs_f32() / total)
                .clamp(0.0, 1.0);
            let full = r.right - r.left - s(20);
            let len = ((full as f32 * left) as i32).max(s(4));
            c.round(
                &rect(r.left + s(10), r.bottom - s(3), full, s(2)),
                s(1),
                op(k.field),
            );
            c.round2(
                &rect(r.left + s(10), r.bottom - s(3), len, s(2)),
                s(1),
                0xffe0_2a55,
                0xffff_a63a,
            );
            c.round(
                &rect(r.left + s(8) + len, r.bottom - s(5), s(6), s(6)),
                s(3),
                0xffff_d070,
            );
        } else if on && t.loading && t.page == Page::Web {
            let track = (r.right - r.left - s(20)).max(1);
            let len = (track / 3).max(s(8));
            let phase = (self.spin / 360.0 * (track + len) as f32) as i32;
            let x = r.left + s(10) + phase - len;
            let left = x.max(r.left + s(10));
            let right = (x + len).min(r.right - s(10));
            if right > left {
                c.round2(
                    &rect(left, r.bottom - s(3), right - left, s(3)),
                    s(2),
                    ga,
                    gb,
                );
            }
        }
        if t.group != 0 {
            if let Some(col) = self.groups.get(t.group as usize - 1).map(|g| g.color) {
                let gc = 0xff00_0000 | Self::GROUP_COLS[(col as usize - 1) % 6];
                c.round(
                    &rect(
                        r.left + s(7),
                        r.top + s(2),
                        (r.right - r.left - s(14)).max(s(4)),
                        s(3),
                    ),
                    s(2),
                    gc,
                );
            }
        }
        self.hits.push((down(r), Hit::Tab(id)));
        let mut x = r.left + s(11);
        let mut right = r.right - s(6);
        if tw >= s(40) {
            let iy = r.top + s(8);
            let ir = rect(x, iy, s(16), s(16));
            if t.loading {
                c.arc(&ir, s(2), op(ac), self.spin, 260.0);
            } else if t.burn.is_some() && t.page != Page::Web {
                c.text("\u{ECAD}", &ir, &self.fonts.icon, 0xffa63a, CENTER);
            } else if t.page == Page::Web {
                self.badge(c, &t.url, t.label(), x, iy, s(16), t.icon.as_ref());
            } else {
                let g = match t.page {
                    Page::History => "\u{E81C}",
                    Page::Bookmarks => "\u{E734}",
                    Page::Settings => "\u{E713}",
                    Page::Memory => "\u{E950}",
                    Page::Logs => "\u{E756}",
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
            x += s(25);
        }
        let close = tw >= s(90) || (on && tw >= s(64));
        let sleeping =
            t.page == Page::Web && t.view.as_ref().is_none_or(|v| v.suspended) && !t.creating;
        let audio = (t.audio || t.muted).then_some(t.muted);
        if close {
            let cr = rect(right - s(21), r.top + s(6), s(21), s(21));
            if on || v > 0.0 {
                let g = self.glow(Hit::TabClose(id));
                if g > 0.0 {
                    c.round(&cr, s(7), ((g * 255.0) as u32) << 24 | 0xe0263c);
                }
                c.text(
                    "\u{E8BB}",
                    &cr,
                    &self.fonts.tiny,
                    lerp(k.dim, 0xffffff, g),
                    CENTER,
                );
            }
            self.hits.push((down(cr), Hit::TabClose(id)));
            right -= s(25);
        }
        if let (Some(m), true) = (audio, tw >= s(110)) {
            let ar = rect(right - s(20), r.top + s(6), s(20), s(21));
            c.text(
                if m { "\u{E74F}" } else { "\u{E767}" },
                &ar,
                &self.fonts.icon,
                ac,
                CENTER,
            );
            self.hits.push((down(ar), Hit::TabAudio(id)));
            right -= s(24);
        }
        if right > x + s(12) {
            let fg = if on {
                k.text
            } else if sleeping {
                lerp(k.bar, k.dim, 0.6)
            } else {
                lerp(k.dim, k.text, v)
            };
            c.text(
                t.label(),
                &RECT {
                    left: x,
                    top: r.top,
                    right,
                    bottom: r.bottom - s(1),
                },
                &self.fonts.ui,
                fg,
                LEFT,
            );
        }
    }

    /// Bar tab samping, digambar di kanvasnya sendiri yang mulai di `dy`.
    pub(in super::super) fn paint_side(&mut self, buf: &Surface, dy: i32) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let base = if self.private {
            lerp(k.bar, 0x4a2a86, 0.45)
        } else {
            k.bar
        };
        c.fill(&rect(0, 0, buf.w, buf.h), base);
        let (w, step, top) = (buf.w - s(16), s(37), s(46));
        enum Slot {
            Head(u8),
            Tab(usize),
        }
        let mut slots: Vec<Slot> = Vec::new();
        let mut prev = 0u8;
        for i in 0..self.tabs.len() {
            let g = self.tabs[i].group;
            if g != 0 && g != prev {
                slots.push(Slot::Head(g));
            }
            prev = g;
            if g != 0
                && self
                    .groups
                    .get(g as usize - 1)
                    .is_some_and(|gr| gr.collapsed)
            {
                continue;
            }
            slots.push(Slot::Tab(i));
        }
        let n = slots.len() as i32;
        let act = slots
            .iter()
            .position(|sl| matches!(sl, Slot::Tab(i) if *i == self.active))
            .unwrap_or(0) as i32;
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
                    Slot::Head(g) => self.paint_group_head(&c, g, rect(s(8), y, w, s(33)), dy),
                    Slot::Tab(i) => self.paint_tab(&c, i, rect(s(8), y, w, s(33)), w + s(4), dy),
                }
            }
        }
        // Kepala digambar terakhir supaya tab yang tergulir tidak menembusnya.
        c.fill(&rect(0, 0, buf.w, top), base);
        let r = rect(s(8), s(6), w, s(33));
        let real = RECT {
            top: r.top + dy,
            bottom: r.bottom + dy,
            ..r
        };
        self.hits
            .iter_mut()
            .filter(|(_, h)| {
                matches!(
                    h,
                    Hit::Tab(_) | Hit::TabClose(_) | Hit::TabAudio(_) | Hit::Group(_)
                )
            })
            .for_each(|(r, _)| r.top = r.top.max(dy + top));
        let g = self.glow(Hit::NewTab);
        c.round(
            &r,
            self.rs(R_CHIP),
            op(lerp(lerp(k.field, base, 0.35), k.hover, g)),
        );
        let wide = w > s(100);
        c.text(
            "\u{E710}",
            &rect(
                r.left + if wide { s(9) } else { (w - s(20)) / 2 },
                r.top,
                s(20),
                s(33),
            ),
            &self.fonts.icon,
            self.ac(),
            CENTER,
        );
        if wide {
            c.text(
                tr("Tab baru"),
                &RECT {
                    left: r.left + s(36),
                    right: r.right - s(8),
                    ..r
                },
                &self.fonts.semi,
                k.text,
                LEFT,
            );
        }
        self.hits.push((real, Hit::NewTab));
        c.fill(&rect(buf.w - 1, 0, 1, buf.h), k.field);
    }
}
