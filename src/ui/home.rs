//! Beranda: latar gelap berglow, logo, kotak pencarian, dan pilihan tema sampul.
use crate::ui::*;

impl App {
    /// Kunci wallpaper; Kawah Hidup ikut berubah bersama memori dan jam.
    pub(crate) fn wall_key(&self) -> String {
        if self.set.wallpaper == "tema:0" && self.set.live_wall {
            let hour = unsafe { GetLocalTime() }.wHour;
            return format!("tema:0|{}|{}", self.lava, scene::phase(hour));
        }
        self.set.wallpaper.clone()
    }

    /// Siapkan bitmap wallpaper. Tema bawaan dilukis di thread lain supaya antarmuka tidak tersendat.
    pub(in super::super) fn prepare_wall(&mut self, dc: HDC, w: i32, h: i32) {
        let key = self.wall_key();
        if self.wall.as_ref().is_some_and(|(k, s)| *k == key && s.w == w && s.h == h) {
            return;
        }
        if let Some(i) = key.strip_prefix("file:").and_then(|n| Image::from_file(&self.dir.join(n))) {
            let sf = Surface::new(dc, w, h);
            let c = Canvas::new(sf.dc);
            c.cover(&i, w, h);
            c.round(&rect(-9, -9, w + 18, h + 18), 1, 0x4d000000); // gelapkan supaya teks terbaca
            drop(c);
            self.wall = Some((key, sf));
        } else if self.painting.is_none() {
            let mut p = key.strip_prefix("tema:").unwrap_or("0").split('|').map(|n| n.parse::<usize>().unwrap_or(0));
            let (n, heat, phase) = (p.next().unwrap_or(0), p.next().unwrap_or(2), p.next().unwrap_or(3));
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
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_SCENE, WPARAM(0), LPARAM(0)) };
            });
        }
    }

    pub(in super::super) fn paint_home(&mut self, buf: &Surface) {
        let (w, h) = (self.panel.right.max(1), (self.panel.bottom - self.panel.top).max(1));
        let top = self.panel.top;
        let c = Canvas::new(buf.dc);
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        let k = self.col();

        // Latar: dasar warna panel dengan glow lembut ungu-biru dari atas tengah.
        c.fill(&self.panel, op(k.content));
        c.glowing(&rect(w / 2 - s(640), top - s(330), s(1280), s(760)), 0x5b54c9, 0.34);
        c.glowing(&rect(w / 2 - s(420), top - s(200), s(840), s(460)), 0x3b4a8c, 0.26);
        c.glowing(&rect(w / 2 - s(220), top - s(70), s(440), s(240)), 0x6c5ce7, 0.20);

        // Baris teks di tengah, disusun dari tengah panel.
        let cx = w / 2;
        let cy = top + h / 2;
        let logo = s(56);
        let ly = cy - s(126);
        c.glowing(&rect(cx - logo, ly - s(10), logo * 2, logo * 2 + s(20)), 0x8b7cff, 0.34);
        c.logo(cx - logo / 2, ly, logo);
        c.text(&tr("Senang melihatmu lagi"), &rect(0, ly + logo + s(16), w, s(20)), &self.fonts.small, k.tertiary, CENTER);
        let title = tr("Mau cari apa hari ini?");
        c.text(&title, &rect(0, ly + logo + s(36), w, s(52)), &self.fonts.hello, k.text, CENTER);

        // Kotak pencarian: pil semi-transparan, border tipis, tombol kirim bulat di kanan.
        // Pil beranda: tempat ketik alamat. Teks placeholder milik kotak EDIT asli (yang
        // menutupi pil saat beranda hendak diketik), jadi di sini hanya digambar saat kosong.
        let b = self.home_pill();
        let bw = b.right - b.left;
        let v = self.glow(Hit::Omni);
        let editing = self.typed || unsafe { GetFocus() } == self.edit;
        c.round(&inset(&b, -s(2)), s(26), alpha(k.accent, (v * 40.0) as u8));
        c.round(&b, self.rs(R_2XL), alpha(k.field, 0xe6));
        c.ring(&b, self.rs(R_2XL), s(1), alpha(k.line_strong, (72.0 + v * 90.0) as u8), alpha(k.line_strong, (72.0 + v * 90.0) as u8));
        if !editing {
            let placeholder = tr("Cari di web atau ketik alamat");
            c.text(&placeholder, &rect(b.left + s(22), b.top, bw - s(84), b.bottom - b.top), &self.fonts.semi, lerp(k.tertiary, k.text, v), LEFT);
        }
        let go = rect(b.right - s(42), b.top + s(6), s(36), s(36));
        c.round(&go, s(18), op(lerp(k.accent_button, k.accent, v)));
        // panah kanan digambar langsung supaya tidak bergantung pada pemetaan glyph font ikon
        // (busur 2 segmen membentuk chevron ">").
        let (gx, gy) = ((go.left + go.right) as f32 / 2.0, (go.top + go.bottom) as f32 / 2.0);
        let q = s(5) as f32;
        c.chevron(gx - q * 0.35, gy - q, q * 2.0, s(2), op(k.on_accent));
        self.hits.push((b, Hit::Omni));
        let _ = (ga, gb);
    }

    /// Gambar kecil semua tema, dibuat ulang bila ukurannya berubah.
    pub(in super::super) fn make_thumbs(&mut self, dc: HDC, w: i32, h: i32) {
        if self.thumbs.first().is_none_or(|t| t.w != w || t.h != h) {
            self.thumbs = (0..scene::NAMES.len())
                .map(|i| Surface::from_pixels(dc, &scene::render(i, 0.5, 3, w as usize, h as usize), w, h))
                .collect();
        }
    }

    /// Satu kotak wallpaper; indeks setelah tema terakhir berarti gambar sendiri. `bg` = warna di belakangnya.
    pub(in super::super) fn wall_tile(&mut self, c: &Canvas, buf: &Surface, r: RECT, i: usize, bg: u32) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        let ac = self.ac();
        let hit = Hit::Set(WALL, i as u8);
        let last = i == scene::NAMES.len();
        let own = self.set.wallpaper.starts_with("file:");
        let on = if last { own } else { self.set.wallpaper == format!("tema:{i}") };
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
            c.text("\u{E73E}", &b, &self.fonts.tiny, k.on_accent, CENTER);
        } else if g > 0.0 {
            let a = ((g * 255.0) as u32) << 24;
            c.ring(&inset(&r, -s(2)), s(16), s(2), a | ga & 0xffffff, a | gb & 0xffffff);
        }
        let name = if last { "Gambar sendiri" } else { scene::NAMES[i] };
        c.text(tr(name), &rect(r.left + s(4), r.bottom + s(5), r.right - r.left - s(8), s(24)), &self.fonts.semi, if on { ac } else { lerp(k.dim, k.text, g) }, LEFT);
        self.hits.push((RECT { bottom: r.bottom + s(28), ..r }, hit));
    }
}
