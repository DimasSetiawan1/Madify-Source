//! Penggambaran permukaan popup dan daftar saran alamat.
use crate::ui::*;

impl App {
    pub fn paint_suggest(&self, dc: HDC) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.popup, &mut r) };
        let buf = Surface::new(dc, r.right, r.bottom);
        let k = self.col();
        let c = Canvas::new(buf.dc);
        c.fill(&r, k.field);
        let h = self.s(40);
        for (i, b) in self.sugg.iter().enumerate() {
            let y = i as i32 * h;
            if i as i32 == self.sugg_sel {
                c.round(&rect(self.s(4), y + self.s(2), r.right - self.s(8), h - self.s(4)), self.s(8), op(k.hover));
                c.round(&rect(0, y + self.s(4), self.s(4), h - self.s(8)), self.s(2), k.text);
            }
            self.badge(&c, &b.url, &b.title, self.s(12), y + self.s(12), self.s(16), self.icons.get(host_of(&b.url)));
            let x = self.s(38);
            let w = r.right - x - self.s(10);
            let title = if b.title.is_empty() { &b.url } else { &b.title };
            let host = host_of(&b.url);
            let host_w = c.text_width(host, &self.fonts.ui).min(w / 2);
            let gap = self.s(12);
            let host_x = x + w - host_w;
            let title_right = (host_x - gap - self.s(8)).max(x);
            c.text(title, &rect(x, y, title_right - x, h), &self.fonts.ui, k.text, LEFT);
            let dash_x = title_right + self.s(4);
            c.text("-", &rect(dash_x, y, self.s(8), h), &self.fonts.ui, k.dim, LEFT);
            c.text(host, &rect(host_x, y, host_w, h), &self.fonts.ui, k.text, LEFT);
        }
        buf.copy_to(dc, 0, 0);
    }

    // ---- menu dan dialog ----

    /// Ubah permintaan menu/dialog menjadi jendela buatan sendiri; sisanya dikembalikan ke antrean.
    pub fn paint_pop(&self, dc: HDC) {
        let Some(p) = &self.pop else { return };
        let natural_h = if let Kind::Menu(v) = &p.kind {
            self.menu_rects(v, p.w).last().map_or(0, |r| r.bottom) + self.s(6)
        } else {
            p.h
        };
        let buf = Surface::new(dc, p.w, natural_h);
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let s = |v: i32| self.s(v);
        let (ga, gb) = self.grad();
        c.fill(&rect(0, 0, p.w, p.h), lerp(k.field, k.bar, 0.35));
        match &p.kind {
            Kind::Menu(v) => {
                let rs = self.menu_rects(v, p.w);
                let main = p.tag == 1;
                for (i, it) in v.iter().enumerate() {
                    let r = rs[i];
                    let on = p.sel == i as i32;
                    // Menu utama: tiap ikon punya warnanya sendiri.
                    let (_, ta, tb, _) = THEMES[(i + 5) % THEMES.len()];
                    match it.look {
                        Look::Banner => {
                            c.round2(&r, self.rs(R_ROW), ga, gb);
                            c.round(&rect(r.right - s(64), r.top, s(66), s(66)), s(33), 0x1cffffff);
                            c.round(&rect(r.right - s(38), r.top + s(20), s(38), s(38)), self.rs(R_BTN), 0x22ffffff);
                            if self.account.is_some() {
                                self.avatar(&c, &rect(r.left + s(12), r.top + s(11), s(44), s(44)));
                            } else {
                                c.round(&rect(r.left + s(12), r.top + s(11), s(44), s(44)), self.rs(R_ROW), 0xf01a1522);
                                c.logo(r.left + s(19), r.top + s(18), s(30));
                            }
                            let who = self.account.as_ref().map_or("Madify", |a| &a.name);
                            c.text(who, &rect(r.left + s(68), r.top + s(10), s(200), s(26)), &self.fonts.title, 0xffffff, LEFT);
                            c.text(&it.text, &RECT { left: r.left + s(68), top: r.top + s(35), right: r.right - s(8), bottom: r.top + s(55) }, &self.fonts.small, 0xffffff, LEFT);
                            continue;
                        }
                        Look::Tile => {
                            c.round(&r, s(13), op(if on { k.hover } else { lerp(k.field, k.hover, 0.45) }));
                            if on {
                                c.ring(&r, s(13), s(2), ga, gb);
                            }
                            let m = (r.left + r.right) / 2;
                            let d = rect(m - s(16), r.top + s(9), s(32), s(32));
                            c.round2(&d, self.rs(R_CHIP), op(ta), op(tb));
                            c.text(it.glyph, &d, &self.fonts.icon, 0xffffff, CENTER);
                            c.text(&it.text, &rect(r.left, r.top + s(45), r.right - r.left, s(20)), &self.fonts.small, k.text, CENTER);
                            continue;
                        }
                        Look::Zoom => {
                            if !it.text.is_empty() {
                                c.text(tr("Zoom"), &rect(s(18), r.top, s(100), s(30)), &self.fonts.semi, k.text, LEFT);
                            }
                            let live = it.ev.is_some();
                            if it.text.is_empty() || on {
                                c.round(&r, s(15), op(if on { k.hover } else { lerp(k.field, k.hover, 0.45) }));
                            }
                            let fg = if !live { lerp(k.bar, k.dim, 0.5) } else if on { self.ac() } else { k.text };
                            if it.text.is_empty() {
                                c.text(it.glyph, &r, &self.fonts.icon, fg, CENTER);
                            } else {
                                c.text(&it.text, &r, &self.fonts.semi, fg, CENTER);
                            }
                            continue;
                        }
                        Look::Row => {}
                    }
                    if it.text.is_empty() {
                        c.fill(&rect(s(14), r.top + s(5), p.w - s(28), 1), k.hover);
                        continue;
                    }
                    if it.ev.is_none() {
                        // kepala menu: teks dan batang memori
                        c.text(&it.text, &rect(r.left + s(12), r.top, r.right - s(24), s(24)), &self.fonts.semi, k.text, LEFT);
                        let b = rect(r.left + s(12), r.top + s(27), r.right - r.left - s(24), s(5));
                        c.round(&b, s(2), op(k.hover));
                        let w = ((b.right - b.left) as f32 * self.heat()) as i32;
                        c.round2(&RECT { right: b.left + w.max(s(5)), ..b }, s(2), ga, gb);
                        continue;
                    }
                    if on {
                        c.round2(&r, s(10), 0x4c << 24 | ga & 0xffffff, 0x24 << 24 | gb & 0xffffff);
                    }
                    let g = rect(r.left + s(7), r.top + s(5), s(28), s(28));
                    if main {
                        let al = if on { 0xff } else { 0x38 } << 24;
                        c.round2(&g, s(9), al | ta, al | tb);
                    }
                    let tint = lerp(ta, tb, if self.dark { 0.7 } else { 0.15 });
                    let fg = if main { if on { 0xffffff } else { tint } } else if on || it.on { self.ac() } else { k.dim };
                    c.text(it.glyph, &g, &self.fonts.icon, fg, CENTER);
                    let kw = if it.key.is_empty() { s(12) } else { c.text_width(it.key, &self.fonts.small) + s(18) };
                    c.text(&it.text, &RECT { left: r.left + s(44), top: r.top, right: r.right - kw, bottom: r.bottom }, &self.fonts.ui, k.text, LEFT);
                    c.text(it.key, &RECT { right: r.right - s(12), ..r }, &self.fonts.small, k.dim, RIGHT);
                    if it.on {
                        c.text("\u{E73E}", &rect(r.right - s(34), r.top, s(22), s(38)), &self.fonts.icon, self.ac(), CENTER);
                    }
                }
            }
            Kind::Rename { .. } => {
                c.round2(&rect(-s(4), -s(6), p.w + s(8), s(10)), s(2), ga, gb);
                c.text(tr("Ganti nama grup"), &rect(s(20), s(16), p.w - s(40), s(26)), &self.fonts.title, k.text, LEFT);
                c.text(tr("Nama grup"), &rect(s(22), s(34), p.w - s(40), s(16)), &self.fonts.small, k.dim, LEFT);
                let b = self.ask_buttons(p);
                for i in 0..2 {
                    let on = p.sel == i as i32;
                    if on {
                        c.round2(&inset(&b[i], -s(3)), s(22), 0x60 << 24 | ga & 0xffffff, 0x60 << 24 | gb & 0xffffff);
                    }
                    if i == 1 {
                        c.round2(&b[i], self.rs(R_BTN), ga, gb);
                    } else {
                        c.round(&b[i], self.rs(R_BTN), op(k.hover));
                    }
                    c.text(tr(if i == 1 { "Simpan" } else { "Batal" }), &b[i], &self.fonts.semi, if i == 1 { 0xffffff } else { k.text }, CENTER);
                }
            }
            Kind::AddMark { .. } => {
                c.round2(&rect(-s(4), -s(6), p.w + s(8), s(10)), s(2), ga, gb);
                c.text(tr("Tambah bookmark"), &rect(s(20), s(16), p.w - s(40), s(26)), &self.fonts.title, k.text, LEFT);
                c.text(tr("Nama"), &rect(s(22), s(34), p.w - s(40), s(16)), &self.fonts.small, k.dim, LEFT);
                c.text(tr("Alamat"), &rect(s(22), s(104), p.w - s(40), s(16)), &self.fonts.small, k.dim, LEFT);
                let b = self.ask_buttons(p);
                for i in 0..2 {
                    let on = p.sel == i as i32;
                    if on {
                        c.round2(&inset(&b[i], -s(3)), s(22), 0x60 << 24 | ga & 0xffffff, 0x60 << 24 | gb & 0xffffff);
                    }
                    if i == 1 {
                        c.round2(&b[i], self.rs(R_BTN), ga, gb);
                    } else {
                        c.round(&b[i], self.rs(R_BTN), op(k.hover));
                    }
                    c.text(tr(if i == 1 { "Simpan" } else { "Batal" }), &b[i], &self.fonts.semi, if i == 1 { 0xffffff } else { k.text }, CENTER);
                }
            }
            Kind::Ask(text, ok, ev, cancel) => {
                c.round2(&rect(-s(4), -s(6), p.w + s(8), s(10)), s(2), ga, gb);
                self.chip(&c, s(22), s(24) + s(22), s(44), if ev.is_some() { "\u{E7BA}" } else { "\u{E946}" });
                c.para(text, &RECT { left: s(84), top: s(30), right: p.w - s(24), bottom: p.h - s(66) }, &self.fonts.bold, k.text);
                let b = self.ask_buttons(p);
                for i in 0..2 {
                    if i == 0 && !cancel {
                        continue;
                    }
                    let on = p.sel == i as i32;
                    if on {
                        c.round2(&inset(&b[i], -s(3)), s(22), 0x60 << 24 | ga & 0xffffff, 0x60 << 24 | gb & 0xffffff);
                    }
                    if i == 1 {
                        c.round2(&b[i], self.rs(R_BTN), ga, gb);
                    } else {
                        c.round(&b[i], self.rs(R_BTN), op(k.hover));
                    }
                    c.text(tr(if i == 1 { ok } else { "Batal" }), &b[i], &self.fonts.semi, if i == 1 { 0xffffff } else { k.text }, CENTER);
                }
            }
        }
        if p.fit < 1.0 {
            buf.stretch_to(dc, 0, 0, p.w, p.h);
        } else {
            buf.copy_to(dc, 0, 0);
        }
    }
}
