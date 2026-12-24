//! Halaman daftar: riwayat, bookmark, dan memori.
//!
//! Method di sini dipanggil dari `paint` di ui.rs; semuanya bagian dari `impl App`.

use super::*;

impl App {
    pub(in super::super) fn paint_list(&mut self, buf: &Surface) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let area = self.content;
        let (ga, gb) = self.grad();
        c.fill(&area, k.page);
        let page = self.tabs[self.active].page;
        let w = s(860).min(area.right - s(40));
        let x = (area.right - w) / 2;
        let rh = s(64);
        let n = self.row_count();
        self.scroll_max = (s(150) + n as i32 * rh + s(20) - (area.bottom - area.top)).max(0);
        let y0 = area.top + s(20) - self.scroll;
        let hero = rect(x, y0, w, s(104));
        let (glyph, sub) = match page {
            Page::History => (
                "\u{E81C}",
                trf("{} kunjungan tersimpan di komputer ini", &[&n]),
            ),
            Page::Bookmarks => ("\u{E735}", trf("{} situs tersimpan", &[&n])),
            Page::Logs => ("\u{E756}", trf("{} pesan pada tab ini", &[&n])),
            _ => (
                "\u{E950}",
                trf("Total {} MB  ·  diperbarui otomatis", &[&self.mem_total()]),
            ),
        };
        self.hero(&c, hero, tr(page.info().map_or("", |p| p.2)), &sub, glyph);
        if page == Page::Logs && n > 0 {
            let bw = c.text_width(tr("Hapus semua"), &self.fonts.semi) + s(62);
            self.pill(
                &c,
                rect(hero.right - s(28) - bw, y0 + s(33), bw, s(38)),
                "\u{E74D}",
                "Hapus semua",
                Hit::ClearLogs,
                false,
            );
        } else if page == Page::History && n > 0 {
            let bw = c.text_width(tr("Hapus semua"), &self.fonts.semi) + s(62);
            self.pill(
                &c,
                rect(hero.right - s(168) - bw, y0 + s(33), bw, s(38)),
                "\u{E74D}",
                "Hapus semua",
                Hit::ClearHistory,
                false,
            );
        } else if page == Page::Bookmarks {
            let bw = c.text_width(tr("Tambah"), &self.fonts.semi) + s(62);
            self.pill(
                &c,
                rect(hero.right - s(28) - bw, y0 + s(33), bw, s(38)),
                "\u{E710}",
                "Tambah",
                Hit::AddMark,
                true,
            );
        }
        let y1 = y0 + s(120);
        if n == 0 {
            let m = if page == Page::History {
                tr("Belum ada riwayat")
            } else if page == Page::Logs {
                tr("Belum ada pesan konsol pada tab ini.")
            } else {
                tr("Belum ada bookmark. Klik bintang di kotak alamat untuk menambah.")
            };
            self.empty(&c, rect(x, y1, w, s(160)), glyph, m);
        }
        let first = ((area.top - y1) / rh).max(0) as usize;
        for i in first..n {
            let y = y1 + i as i32 * rh;
            if y > area.bottom {
                break;
            }
            let (title, sub, right, del) = self.row(i);
            let r = rect(x, y, w, rh - s(8));
            let g = self.glow(Hit::Row(i)).max(self.glow(Hit::RowDel(i)));
            self.card(&c, &r, if page == Page::Memory { 0.0 } else { g });
            if page != Page::Memory {
                self.hits.push((r, Hit::Row(i)));
            }
            let cy = (r.top + r.bottom) / 2;
            let mut end = r.right - s(16);
            let mut l = x + s(18);
            if page == Page::Memory {
                self.chip(
                    &c,
                    l,
                    cy,
                    s(34),
                    if i == 0 { "\u{ECAD}" } else { "\u{E950}" },
                );
                l += s(48);
                let max = self.mem.iter().map(|m| m.1).max().unwrap_or(1).max(1);
                let full = s(240).min(w / 3);
                let bar = rect(end - s(84) - full, cy - s(4), full, s(8));
                c.round(&bar, s(4), op(k.hover));
                let bw = (full as u64 * self.mem[i].1 / max) as i32;
                c.round2(&rect(bar.left, bar.top, bw.max(s(8)), s(8)), s(4), ga, gb);
                c.text(
                    &right,
                    &rect(end - s(78), r.top, s(78), r.bottom - r.top),
                    &self.fonts.semi,
                    k.text,
                    RIGHT,
                );
                end = bar.left - s(12);
            } else {
                self.badge(
                    &c,
                    &sub,
                    &title,
                    l,
                    cy - s(13),
                    s(26),
                    self.icons.get(host_of(&sub)),
                );
                l += s(42);
                if del {
                    let d = rect(end - s(32), cy - s(16), s(32), s(32));
                    let v = self.glow(Hit::RowDel(i));
                    if v > 0.0 {
                        c.round(&d, s(10), ((v * 255.0) as u32) << 24 | 0xe0263c);
                    }
                    if g > 0.0 {
                        c.text(
                            "\u{E74D}",
                            &d,
                            &self.fonts.icon,
                            lerp(k.dim, 0xffffff, v),
                            CENTER,
                        );
                    }
                    self.hits.push((d, Hit::RowDel(i)));
                    end -= s(42);
                }
                if !right.is_empty() {
                    let tw = c.text_width(&right, &self.fonts.small) + s(4);
                    c.text(
                        &right,
                        &rect(end - tw, r.top, tw, r.bottom - r.top),
                        &self.fonts.small,
                        k.dim,
                        RIGHT,
                    );
                    end -= tw + s(12);
                }
            }
            let title = if title.is_empty() { &sub } else { &title };
            if sub.is_empty() {
                c.text(
                    title,
                    &RECT {
                        left: l,
                        top: r.top,
                        right: end,
                        bottom: r.bottom,
                    },
                    &self.fonts.bold,
                    k.text,
                    LEFT,
                );
            } else {
                c.text(
                    title,
                    &RECT {
                        left: l,
                        top: cy - s(21),
                        right: end,
                        bottom: cy + s(1),
                    },
                    &self.fonts.bold,
                    k.text,
                    LEFT,
                );
                c.text(
                    &sub,
                    &RECT {
                        left: l,
                        top: cy,
                        right: end,
                        bottom: cy + s(20),
                    },
                    &self.fonts.small,
                    k.dim,
                    LEFT,
                );
            }
        }
    }
}
