//! Beranda: wallpaper, jam, kotak pencarian, pintasan, dan pilihan tema sampul.
use super::*;

impl App {
    /// Kunci wallpaper; Kawah Hidup ikut berubah bersama memori dan jam.
    fn wall_key(&self) -> String {
        if self.set.wallpaper == "tema:0" && self.set.live_wall {
            let hour = unsafe { GetLocalTime() }.wHour;
            return format!("tema:0|{}|{}", self.lava, scene::phase(hour));
        }
        self.set.wallpaper.clone()
    }

    /// Siapkan bitmap wallpaper. Tema bawaan dilukis di thread lain supaya antarmuka tidak tersendat.
    pub(in super::super) fn prepare_wall(&mut self, dc: HDC, w: i32, h: i32) {
        let key = self.wall_key();
        if self
            .wall
            .as_ref()
            .is_some_and(|(k, s)| *k == key && s.w == w && s.h == h)
        {
            return;
        }
        if let Some(i) = key
            .strip_prefix("file:")
            .and_then(|n| Image::from_file(&self.dir.join(n)))
        {
            let sf = Surface::new(dc, w, h);
            let c = Canvas::new(sf.dc);
            c.cover(&i, w, h);
            c.round(&rect(-9, -9, w + 18, h + 18), 1, 0x4d000000); // gelapkan supaya teks terbaca
            drop(c);
            self.wall = Some((key, sf));
        } else if self.painting.is_none() {
            let mut p = key
                .strip_prefix("tema:")
                .unwrap_or("0")
                .split('|')
                .map(|n| n.parse::<usize>().unwrap_or(0));
            let (n, heat, phase) = (
                p.next().unwrap_or(0),
                p.next().unwrap_or(2),
                p.next().unwrap_or(3),
            );
            if self.wall.is_none() {
                // Versi seperdelapan ukuran, siap dalam sekejap, supaya tidak ada layar kosong.
                let (sw, sh) = ((w / 8).max(1), (h / 8).max(1));
                let px = scene::render(n, heat as f32 / 4.0, phase, sw as usize, sh as usize);
                self.wall = Some(("kecil".into(), Surface::from_pixels(dc, &px, sw, sh)));
            }
            let (tx, rx) = std::sync::mpsc::channel();
            self.painting = Some(rx);
            let hwnd = self.hwnd.0 as isize;
            std::thread::spawn(move || {
                let px = scene::render(n, heat as f32 / 4.0, phase, w as usize, h as usize);
                let _ = tx.send((key, w, h, px));
                let _ =
                    unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_SCENE, WPARAM(0), LPARAM(0)) };
            });
        }
    }

    pub(in super::super) fn paint_home(&mut self, buf: &Surface) {
        let (w, h) = (
            self.content.right.max(1),
            (self.content.bottom - self.content.top).max(1),
        );
        let top = self.content.top;
        self.prepare_wall(buf.dc, w, h);
        let c = Canvas::new(buf.dc);
        match &self.wall {
            Some((_, sf)) if sf.w == w && sf.h == h => sf.copy_to(buf.dc, 0, top),
            Some((_, sf)) => sf.stretch_to(buf.dc, 0, top, w, h),
            None => c.fill(&self.content, 0x120a1c),
        }
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        // Teks dengan bayangan supaya terbaca di atas wallpaper apa pun.
        let shadow = |t: &str, r: RECT, f: &Font| {
            let d = s(1);
            c.text(
                t,
                &RECT {
                    top: r.top + d,
                    bottom: r.bottom + d,
                    ..r
                },
                f,
                0x140a18,
                CENTER,
            );
            c.text(t, &r, f, 0xffffff, CENTER);
        };
        let t = unsafe { GetLocalTime() };
        let y = top + (h / 2 - s(232)).max(s(4));
        let burn = self.tabs[self.active].burn;
        let line = match burn {
            Some(end) => {
                let left = end.saturating_duration_since(Instant::now()).as_secs();
                trf(
                    "Tab Bara  ·  hangus dalam {} menit  ·  tanpa riwayat",
                    &[&left.div_ceil(60)],
                )
            }
            None => {
                let hello = match t.wHour {
                    4..=10 => tr("Selamat pagi"),
                    11..=14 => tr("Selamat siang"),
                    15..=17 => tr("Selamat sore"),
                    _ => tr("Selamat malam"),
                };
                match self.first_name() {
                    Some(n) => format!("{hello}, {n}  ·  {}", date(&t, false)),
                    None => format!("{hello}  ·  {}", date(&t, false)),
                }
            }
        };
        shadow(
            &format!("{:02}:{:02}", t.wHour, t.wMinute),
            rect(0, y, w, s(112)),
            &self.fonts.clock,
        );
        shadow(&line, rect(0, y + s(112), w, s(26)), &self.fonts.bold);

        let bw = s(600).min(w - s(40));
        let b = rect((w - bw) / 2, y + s(164), bw, s(56));
        let v = self.glow(Hit::Omni);
        let al = |lo: f32, hi: f32| ((lo + (hi - lo) * v) as u32) << 24;
        c.round2(
            &inset(&b, -s(6)),
            s(34),
            al(0.0, 70.0) | ga & 0xffffff,
            al(0.0, 70.0) | gb & 0xffffff,
        );
        c.round(
            &rect(b.left - s(3), b.top + s(3), bw + s(6), s(59)),
            s(30),
            0x40000000,
        );
        c.round2(&inset(&b, -s(2)), s(30), op(ga), op(gb));
        c.round(&b, s(28), 0xf21a1522);
        c.logo(b.left + s(17), b.top + s(14), s(27));
        c.text(
            tr("Cari di web atau ketik alamat"),
            &rect(b.left + s(58), b.top, bw - s(120), s(56)),
            &self.fonts.bold,
            lerp(0xb9b1c8, 0xffffff, v),
            LEFT,
        );
        let go = rect(b.right - s(48), b.top + s(8), s(40), s(40));
        c.round2(&go, s(20), ga, gb);
        c.text("\u{E721}", &go, &self.fonts.icon, 0xffffff, CENTER);
        self.hits.push((b, Hit::Omni));

        let n = self.marks.len().min(12);
        let per = ((w - s(20)) / s(108)).clamp(1, 6) as usize;
        for i in 0..n {
            let row = i / per;
            let cols = per.min(n - row * per) as i32;
            let x = (w - cols * s(108)) / 2 + (i % per) as i32 * s(108);
            let r = rect(
                x + s(4),
                b.bottom + s(28) + row as i32 * s(108),
                s(100),
                s(100),
            );
            if r.bottom > top + h {
                break;
            }
            let v = self.glow(Hit::Mark(i));
            let lift = (s(4) as f32 * v) as i32;
            let tile = rect(x + s(22), r.top + s(6) - lift, s(64), s(64));
            c.round(
                &rect(tile.left, tile.top + s(4) + lift, s(64), s(64)),
                s(20),
                0x40000000,
            );
            c.round(&inset(&tile, -1), s(21), 0x40ffffff);
            if v > 0.0 {
                let a = ((v * 255.0) as u32) << 24;
                c.round2(
                    &inset(&tile, -s(2)),
                    s(22),
                    a | ga & 0xffffff,
                    a | gb & 0xffffff,
                );
            }
            c.round(&tile, s(20), 0xe61a1522);
            let m = &self.marks[i];
            self.badge(
                &c,
                &m.url,
                &m.title,
                tile.left + s(17),
                tile.top + s(17),
                s(30),
                self.icons.get(host_of(&m.url)),
            );
            shadow(
                &m.title,
                rect(x + s(4), r.top + s(74), s(100), s(22)),
                &self.fonts.small,
            );
            self.hits.push((r, Hit::Mark(i)));
        }

        // baris tombol bawah
        let by = top + h - s(52);
        let mut x = s(16);
        let count = engine::BLOCK_COUNT.get();
        let mut chips: Vec<(&str, String, Hit)> =
            vec![("\u{ECAD}", tr("Tab Bara").into(), Hit::Burn)];
        if count > 0 {
            chips.push((
                "\u{EA18}",
                trf("{} iklan dan pelacak diblokir", &[&count]),
                Hit::Shield,
            ));
        }
        chips.push(("\u{E790}", tr("Wallpaper").into(), Hit::Wall));
        for (g, text, hit) in chips {
            let tw = c.text_width(&text, &self.fonts.semi);
            let cw = tw + s(54);
            if hit == Hit::Wall {
                x = w - cw - s(16);
            }
            let r = rect(x, by, cw, s(38));
            let v = self.glow(hit);
            c.round(&inset(&r, -1), s(20), 0x38ffffff);
            if v > 0.0 {
                let a = ((v * 255.0) as u32) << 24;
                c.round2(
                    &inset(&r, -s(2)),
                    s(21),
                    a | ga & 0xffffff,
                    a | gb & 0xffffff,
                );
            }
            c.round(&r, self.rs(R_BTN), 0xd9140f1c);
            c.text(
                g,
                &rect(r.left + s(14), r.top, s(20), s(38)),
                &self.fonts.icon,
                gb & 0xffffff,
                CENTER,
            );
            c.text(
                &text,
                &rect(r.left + s(40), r.top, tw + s(6), s(38)),
                &self.fonts.semi,
                0xffffff,
                LEFT,
            );
            self.hits.push((r, hit));
            x += cw + s(10);
        }
    }

    /// Gambar kecil semua tema, dibuat ulang bila ukurannya berubah.
    pub(in super::super) fn make_thumbs(&mut self, dc: HDC, w: i32, h: i32) {
        if self.thumbs.first().is_none_or(|t| t.w != w || t.h != h) {
            self.thumbs = (0..scene::NAMES.len())
                .map(|i| {
                    Surface::from_pixels(
                        dc,
                        &scene::render(i, 0.5, 3, w as usize, h as usize),
                        w,
                        h,
                    )
                })
                .collect();
        }
    }

    /// Satu kotak wallpaper; indeks setelah tema terakhir berarti gambar sendiri. `bg` = warna di belakangnya.
    pub(in super::super) fn wall_tile(
        &mut self,
        c: &Canvas,
        buf: &Surface,
        r: RECT,
        i: usize,
        bg: u32,
    ) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        let ac = self.ac();
        let hit = Hit::Set(WALL, i as u8);
        let last = i == scene::NAMES.len();
        let own = self.set.wallpaper.starts_with("file:");
        let on = if last {
            own
        } else {
            self.set.wallpaper == format!("tema:{i}")
        };
        let g = self.glow(hit);
        if last && !own {
            c.fill(&r, k.page);
            c.text("\u{E710}", &r, &self.fonts.big, lerp(k.dim, ac, g), CENTER);
        } else if last {
            if let Some((_, t)) = &self.own_thumb {
                t.copy_to(buf.dc, r.left, r.top);
            }
        } else {
            self.thumbs[i].copy_to(buf.dc, r.left, r.top);
        }
        c.corners(&r, s(14), op(bg));
        if on {
            c.ring(&inset(&r, -s(3)), s(17), s(3), ga, gb);
            let b = rect(r.right - s(32), r.top + s(8), s(24), s(24));
            c.round2(&b, s(12), ga, gb);
            c.text("\u{E73E}", &b, &self.fonts.tiny, 0xffffff, CENTER);
        } else if g > 0.0 {
            let a = ((g * 255.0) as u32) << 24;
            c.ring(
                &inset(&r, -s(2)),
                s(16),
                s(2),
                a | ga & 0xffffff,
                a | gb & 0xffffff,
            );
        }
        let name = if last {
            "Gambar sendiri"
        } else {
            scene::NAMES[i]
        };
        c.text(
            tr(name),
            &rect(
                r.left + s(4),
                r.bottom + s(5),
                r.right - r.left - s(8),
                s(24),
            ),
            &self.fonts.semi,
            if on { ac } else { lerp(k.dim, k.text, g) },
            LEFT,
        );
        self.hits.push((
            RECT {
                bottom: r.bottom + s(28),
                ..r
            },
            hit,
        ));
    }
}
