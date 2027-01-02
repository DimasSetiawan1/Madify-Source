//! Rasterizer perangkat lunak: gambar bentuk ke buffer piksel ARGB tanpa GDI.
//!
//! Ini fondasi backend gambar non-Windows. Semua fungsi di sini murni Rust dan
//! tidak menyentuh OS apa pun, jadi bisa dites di platform mana pun.
//!
//! Warna selalu `0xAARRGGBB`. Buffer `px` disimpan sebagai ARGB per piksel,
//! baris demi baris dari atas, tanpa padding antar-baris.

use crate::plat::{height, width, Rect};

/// Gradien warna, atau satu warna tetap bila `a2` sama dengan `a1`.
#[derive(Clone, Copy)]
pub struct Ink {
    pub a1: u32,
    pub a2: u32,
}

impl Ink {
    pub const fn solid(argb: u32) -> Self {
        Self { a1: argb, a2: argb }
    }

    pub const fn gradient(a1: u32, a2: u32) -> Self {
        Self { a1, a2 }
    }

    /// Warna pada posisi `t` (0 = kiri, 1 = kanan).
    fn at(self, t: f32) -> u32 {
        if self.a1 == self.a2 {
            return self.a1;
        }
        lerp_argb(self.a1, self.a2, t.clamp(0.0, 1.0))
    }
}

/// Campur dua warna ARGB komponen demi komponen.
pub fn lerp_argb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mut out = 0u32;
    for sh in [24, 16, 8, 0] {
        let ca = (a >> sh) & 0xff;
        let cb = (b >> sh) & 0xff;
        let v = ca as f32 + (cb as f32 - ca as f32) * t;
        out |= ((v + 0.5) as u32) << sh;
    }
    out
}

/// Susun `src` (ARGB) di atas `dst` (ARGB atau RGB) dengan bobot `cover` (0..=1).
///
/// Hasilnya selalu opak (`0xff` di byte atas), karena buffer layar tidak pernah
/// transparan: yang digambar adalah hasil akhir yang dilihat pengguna.
pub fn blend(dst: u32, src: u32, cover: f32) -> u32 {
    let sa = ((src >> 24) & 0xff) as f32 / 255.0 * cover.clamp(0.0, 1.0);
    if sa <= 0.0 {
        return dst | 0xff00_0000;
    }
    if sa >= 1.0 {
        return src | 0xff00_0000;
    }
    let mut out = 0u32;
    for sh in [16, 8, 0] {
        let d = (dst >> sh) & 0xff;
        let s = (src >> sh) & 0xff;
        let v = s as f32 * sa + d as f32 * (1.0 - sa);
        out |= ((v + 0.5) as u32) << sh;
    }
    out | 0xff00_0000
}

/// Kanal alfa `argb` sebagai 0..=1.
fn alpha_of(argb: u32) -> f32 {
    ((argb >> 24) & 0xff) as f32 / 255.0
}

/// Buffer piksel ARGB yang bisa digambar langsung.
pub struct Bitmap {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Bitmap {
    pub fn new(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        Self { w, h, px: vec![0; (w * h) as usize] }
    }

    pub fn from_pixels(px: &[u32], w: i32, h: i32) -> Self {
        let mut b = Self::new(w, h);
        let n = b.px.len().min(px.len());
        b.px[..n].copy_from_slice(&px[..n]);
        b
    }

    /// Isi seluruh buffer dengan satu warna RGB (dianggap opak).
    pub fn clear(&mut self, rgb: u32) {
        self.px.fill(rgb | 0xff00_0000);
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        // Buffer selalu opak; pemanggil hanya peduli warna, jadi alfa dibuang.
        self.px[(y * self.w + x) as usize] & 0x00ff_ffff
    }

    fn put(&mut self, x: i32, y: i32, src: u32, cover: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = (y * self.w + x) as usize;
        self.px[i] = blend(self.px[i], src, cover);
    }

    /// Campur satu piksel dengan cakupan tertentu (`0..=1`). Dipakai saat menggambar
    /// gambar yang dipotong bentuk, misalnya sudut bulat.
    pub fn put_cover(&mut self, x: i32, y: i32, src: u32, cover: f32) {
        self.put(x, y, src, cover);
    }

    /// Potong `r` ke batas buffer.
    fn clip(&self, r: &Rect) -> Rect {
        Rect {
            left: r.left.max(0),
            top: r.top.max(0),
            right: r.right.min(self.w),
            bottom: r.bottom.min(self.h),
        }
    }

    /// Persegi penuh, tanpa anti-alias (dipakai untuk latar).
    /// Warna diperlakukan sebagai RGB opak, sesuai kebiasaan pemanggil.
    pub fn fill_rect(&mut self, r: &Rect, rgb: u32) {
        let r = self.clip(r);
        let opaque = rgb | 0xff00_0000;
        for y in r.top..r.bottom {
            let row = (y * self.w) as usize;
            for x in r.left..r.right {
                let i = row + x as usize;
                self.px[i] = blend(self.px[i], opaque, 1.0);
            }
        }
    }

    /// Lapisan transparan di atas satu area.
    pub fn shade(&mut self, r: &Rect, argb: u32) {
        self.fill_rounded_ink(r, 0.0, Ink::solid(argb));
    }

    /// Kotak bersudut bulat dengan warna/gradien.
    pub fn fill_rounded(&mut self, r: &Rect, radius: i32, ink: Ink) {
        self.fill_rounded_ink(r, radius.max(0) as f32, ink);
    }

    /// Inti penggambaran kotak bersudut bulat.
    ///
    /// Anti-alias dilakukan di dua tempat: tepi kiri/kanan tiap baris memakai
    /// cakupan pecahan, sedangkan tepi atas/bawah melengkung ikut halus karena
    /// inset tiap baris dihitung dari lingkaran sudut.
    fn fill_rounded_ink(&mut self, r: &Rect, radius: f32, ink: Ink) {
        let c = self.clip(r);
        if width(&c) <= 0 || height(&c) <= 0 {
            return;
        }
        let rad = radius.min(width(&c) as f32 / 2.0).min(height(&c) as f32 / 2.0);
        let (x0, x1) = (r.left as f32, r.right as f32);
        let (y0, y1) = (r.top as f32, r.bottom as f32);
        let denom = (x1 - x0).max(1.0);
        for y in c.top..c.bottom {
            let cy = y as f32 + 0.5;
            let inset = corner_inset(cy, y0, y1, rad);
            let (l, rr) = (x0 + inset, x1 - inset);
            let l = l.max(c.left as f32);
            let rr = rr.min(c.right as f32);
            if rr <= l {
                continue;
            }
            let first = l.floor() as i32;
            let last = rr.ceil() as i32 - 1;
            for x in first..=last {
                let lc = l.max(x as f32);
                let rc = rr.min(x as f32 + 1.0);
                let cover = rc - lc;
                if cover <= 0.0 {
                    continue;
                }
                let t = ((x as f32 + 0.5 - x0) / denom).clamp(0.0, 1.0);
                self.put(x, y, ink.at(t), cover);
            }
        }
    }

    /// Bingkai bersudut bulat setebal `t`, di dalam `r`.
    pub fn ring(&mut self, r: &Rect, radius: i32, t: i32, ink: Ink) {
        let t = t.max(1);
        let inner = Rect {
            left: r.left + t,
            top: r.top + t,
            right: r.right - t,
            bottom: r.bottom - t,
        };
        let c = self.clip(r);
        if width(&c) <= 0 || height(&c) <= 0 {
            return;
        }
        let denom = width(r).max(1) as f32;
        for y in c.top..c.bottom {
            // Bagian tengah baris berlubang penuh, jadi cukup dua tepinya yang dihitung.
            let (mut lubang0, mut lubang1) = (c.right, c.right);
            if y >= inner.top && y < inner.bottom {
                let dalam = corner_inset(y as f32 + 0.5, inner.top as f32, inner.bottom as f32, ((radius - t).max(0) as f32).min(width(&inner) as f32 / 2.0).min(height(&inner) as f32 / 2.0)).ceil() as i32;
                lubang0 = (inner.left + dalam).clamp(c.left, c.right);
                lubang1 = (inner.right - dalam).clamp(lubang0, c.right);
            }
            for x in (c.left..lubang0).chain(lubang1..c.right) {
                // Cakupan bingkai = cakupan luar dikurangi cakupan lubang dalam.
                let outer = coverage_at(r, radius as f32, x, y);
                let hole = coverage_at(&inner, (radius - t).max(0) as f32, x, y);
                let cover = (outer - hole).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let tx = ((x - r.left) as f32 + 0.5) / denom;
                self.put(x, y, ink.at(tx), cover);
            }
        }
    }

    /// Tutup keempat sudut `r` dengan warna latar (kebalikan dari sudut bulat).
    pub fn corners(&mut self, r: &Rect, radius: i32, argb: u32) {
        let c = self.clip(r);
        if width(&c) <= 0 || height(&c) <= 0 {
            return;
        }
        let rad = (radius.max(0) as f32).min(width(&c) as f32 / 2.0).min(height(&c) as f32 / 2.0);
        let (y0, y1) = (r.top as f32, r.bottom as f32);
        for y in c.top..c.bottom {
            let inset = corner_inset(y as f32 + 0.5, y0, y1, rad);
            if inset <= 0.0 {
                continue;
            }
            let (l, rr) = (r.left as f32 + inset, r.right as f32 - inset);
            let mut x = r.left - 1;
            while (x as f32) < l {
                self.put(x, y, argb, 1.0);
                x += 1;
            }
            let mut x = rr.ceil() as i32;
            while x < r.right + 1 {
                self.put(x, y, argb, 1.0);
                x += 1;
            }
        }
    }

    /// Busur cincin setebal `t` di dalam `r`; sudut derajat, 0 = kanan, searah jarum jam.
    pub fn arc(&mut self, r: &Rect, t: i32, argb: u32, start: f32, sweep: f32) {
        let c = self.clip(r);
        if width(&c) <= 0 || height(&c) <= 0 {
            return;
        }
        let cx = (r.left + r.right) as f32 / 2.0;
        let cy = (r.top + r.bottom) as f32 / 2.0;
        let rx = (width(r) as f32 - t as f32) / 2.0;
        let ry = (height(r) as f32 - t as f32) / 2.0;
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let half = t as f32 / 2.0;
        let full = sweep.abs() >= 359.9;
        for y in c.top..c.bottom {
            for x in c.left..c.right {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                // Jarak ternormalisasi ke elips (perkiraan memakai radius rata-rata).
                let ang = dy.atan2(dx).to_degrees();
                let norm = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
                let dist = (norm - 1.0).abs() * ((rx + ry) / 2.0);
                let cover = (half + 0.5 - dist).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                if !full && !in_sweep(ang, start, sweep) {
                    continue;
                }
                self.put(x, y, argb, cover * alpha_of(argb));
            }
        }
    }

    /// Poligaris 2 segmen (chevron ">") dengan ujung membulat.
    pub fn chevron(&mut self, x: f32, y: f32, h: f32, t: i32, argb: u32) {
        let pts = [(x, y), (x + h * 0.5, y + h * 0.5), (x, y + h)];
        self.polyline(&pts, t.max(1) as f32, argb);
    }

    /// Isi poligon dengan warna/gradien. Titik `pts` di koordinat layar.
    ///
    /// Dipakai untuk bentuk yang tidak bisa dinyatakan sebagai kotak bersudut
    /// bulat (mis. logo dan siluet tab). Anti-alias memakai 4 subsampel per piksel.
    pub fn fill_polygon(&mut self, pts: &[(f32, f32)], ink: Ink, smooth: bool) {
        let (l, r) = pts.iter().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.0), r.max(p.0)));
        let span = (r - l).max(1.0);
        self.fill_polygon_where(pts, smooth, |x, _| ink.at((x - l) / span));
    }

    /// Isi poligon dengan gradien vertikal (atas ke bawah).
    pub fn fill_polygon_v(&mut self, pts: &[(f32, f32)], a1: u32, a2: u32, smooth: bool) {
        if pts.len() < 3 {
            return;
        }
        let (mut tp, mut bt) = (f32::MAX, f32::MIN);
        for (_, y) in pts {
            tp = tp.min(*y);
            bt = bt.max(*y);
        }
        self.fill_polygon_v_range(pts, tp, bt, a1, a2, smooth);
    }

    /// Gradien vertikal dengan rentang warna eksplisit `top..bottom` (piksel).
    ///
    /// Dipakai logo: acuan GDI+ (`win32_paint.rs:logo`) memakai gradien lewat
    /// `GdipCreateLineBrush` dari `y + top*k - 1` sampai `y + bottom*k + 1`,
    /// yaitu 16..96 dan 3..96 — bukan batas atas/bawah yang dihitung dari
    /// bounding box path, yang sedikit berbeda.
    pub fn fill_polygon_v_range(
        &mut self,
        pts: &[(f32, f32)],
        top: f32,
        bottom: f32,
        a1: u32,
        a2: u32,
        smooth: bool,
    ) {
        if pts.len() < 3 {
            return;
        }
        let span = (bottom - top).max(1.0);
        self.fill_polygon_where(pts, smooth, |_, y| lerp_argb(a1, a2, ((y - top) / span).clamp(0.0, 1.0)));
    }

    /// Isi poligon dengan warna dari fungsi posisi piksel.
    ///
    /// Tiap subbaris dipotong dengan sisi poligon, lalu cakupan sebaris dijumlahkan lewat
    /// selisih, jadi biayanya sebanding dengan jumlah sisi, bukan sisi kali piksel.
    fn fill_polygon_where(&mut self, pts: &[(f32, f32)], smooth: bool, color: impl Fn(f32, f32) -> u32) {
        if pts.len() < 3 {
            return;
        }
        let (tp, bt) = pts.iter().fold((f32::MAX, f32::MIN), |(t, b), p| (t.min(p.1), b.max(p.1)));
        let subs: &[f32] = if smooth { &[0.25, 0.75] } else { &[0.5] };
        let step = 1.0 / (subs.len() * subs.len()) as f32;
        let lebar = self.w.max(0);
        let mut beda = vec![0i32; lebar as usize + 1];
        let mut potong: Vec<f32> = Vec::new();
        for y in (tp.floor() as i32 - 1).max(0)..(bt.ceil() as i32 + 1).min(self.h) {
            let (mut kiri, mut kanan) = (lebar, 0);
            for oy in subs {
                let py = y as f32 + oy;
                potong.clear();
                let mut a = pts[pts.len() - 1];
                for &b in pts {
                    if (a.1 > py) != (b.1 > py) {
                        potong.push(b.0 + (py - b.1) / (a.1 - b.1) * (a.0 - b.0));
                    }
                    a = b;
                }
                potong.sort_by(f32::total_cmp);
                for ruas in potong.chunks_exact(2) {
                    for ox in subs {
                        let x0 = ((ruas[0] - ox).ceil() as i32).clamp(0, lebar);
                        let x1 = ((ruas[1] - ox).ceil() as i32).clamp(0, lebar);
                        beda[x0 as usize] += 1;
                        beda[x1 as usize] -= 1;
                        (kiri, kanan) = (kiri.min(x0), kanan.max(x1));
                    }
                }
            }
            let mut isi = 0;
            for x in kiri..kanan {
                isi += std::mem::take(&mut beda[x as usize]);
                if isi > 0 {
                    self.put(x, y, color(x as f32 + 0.5, y as f32 + 0.5), isi as f32 * step);
                }
            }
            beda[kanan as usize] = 0;
        }
    }

    /// Garis lurus antar-titik berurutan, tebal `t`, ujung membulat.
    pub fn polyline(&mut self, pts: &[(f32, f32)], t: f32, argb: u32) {
        if pts.len() < 2 {
            return;
        }
        let half = t / 2.0;
        let (mut l, mut r, mut tp, mut bt) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for (px, py) in pts {
            l = l.min(*px);
            r = r.max(*px);
            tp = tp.min(*py);
            bt = bt.max(*py);
        }
        let box_ = self.clip(&Rect {
            left: (l - half - 1.0).floor() as i32,
            top: (tp - half - 1.0).floor() as i32,
            right: (r + half + 2.0).ceil() as i32,
            bottom: (bt + half + 2.0).ceil() as i32,
        });
        // Tiap ruas hanya menyentuh kotaknya sendiri; cakupan terbesar yang dipakai.
        let (bw, bh) = (width(&box_), height(&box_));
        if bw <= 0 || bh <= 0 {
            return;
        }
        let mut cakupan = vec![0f32; (bw * bh) as usize];
        for s in pts.windows(2) {
            let (a, b) = (s[0], s[1]);
            let x0 = ((a.0.min(b.0) - half - 1.0).floor() as i32).max(box_.left);
            let x1 = ((a.0.max(b.0) + half + 2.0).ceil() as i32).min(box_.right);
            let y0 = ((a.1.min(b.1) - half - 1.0).floor() as i32).max(box_.top);
            let y1 = ((a.1.max(b.1) + half + 2.0).ceil() as i32).min(box_.bottom);
            for y in y0..y1 {
                for x in x0..x1 {
                    let c = half + 0.5 - dist_to_segment(x as f32 + 0.5, y as f32 + 0.5, a, b);
                    let lama = &mut cakupan[((y - box_.top) * bw + x - box_.left) as usize];
                    *lama = lama.max(c.min(1.0));
                }
            }
        }
        for (i, c) in cakupan.into_iter().enumerate().filter(|(_, c)| *c > 0.0) {
            self.put(box_.left + i as i32 % bw, box_.top + i as i32 / bw, argb, c * alpha_of(argb));
        }
    }

    /// Glow radial persegi: kotak bersudut bulat yang menyusut, warnanya sama semua.
    ///
    /// Lapisannya bersarang, jadi alfa gabungan tiap ruas baris cukup dihitung sekali dan
    /// tiap piksel dicampur satu kali, bukan sekali untuk setiap lapisan.
    pub fn glowing(&mut self, r: &Rect, rgb: u32, a: f32) {
        let (rx, ry) = (width(r) as f32 / 2.0, height(r) as f32 / 2.0);
        if rx < 2.0 || ry < 2.0 {
            return;
        }
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let steps = 48;
        let mut tembus = 1.0;
        let mut lapis = Vec::with_capacity(steps);
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let k = (1.0 - t) * (1.0 - t);
            let al = (a * k * 255.0 / steps as f32 * 1.6).clamp(0.0, 255.0) as u32;
            let (w, h) = ((rx * (1.0 - t)) as i32, (ry * (1.0 - t)) as i32);
            if al == 0 || w < 1 || h < 1 {
                break;
            }
            tembus *= 1.0 - al as f32 / 255.0;
            lapis.push((w, h, (w.min(h) as f32 * 0.62).floor(), 1.0 - tembus));
        }
        let warna = rgb | 0xff00_0000;
        for y in r.top.max(0)..r.bottom.min(self.h) {
            // Ruas lapisan sebelumnya; lapisan berikutnya selalu berada di dalamnya.
            let mut luar: Option<(i32, i32, f32)> = None;
            for &(w, h, rad, al) in &lapis {
                if y < cy - h || y >= cy + h {
                    break;
                }
                let inset = corner_inset(y as f32 + 0.5, (cy - h) as f32, (cy + h) as f32, rad).round() as i32;
                let (mut kiri, mut kanan) = (cx - w + inset, cx + w - inset);
                if let Some((l, r, al)) = luar {
                    (kiri, kanan) = (kiri.max(l), kanan.min(r));
                    self.ruas(y, l, kiri.min(r), warna, al);
                    self.ruas(y, kanan.max(kiri), r, warna, al);
                }
                if kanan <= kiri {
                    luar = None;
                    break;
                }
                luar = Some((kiri, kanan, al));
            }
            if let Some((l, r, al)) = luar {
                self.ruas(y, l, r, warna, al);
            }
        }
    }

    /// Campur satu ruas mendatar `[x0, x1)` dengan warna dan cakupan yang sama.
    fn ruas(&mut self, y: i32, x0: i32, x1: i32, argb: u32, cover: f32) {
        let (x0, x1) = (x0.max(0), x1.min(self.w));
        if y < 0 || y >= self.h || x1 <= x0 {
            return;
        }
        let b = (y * self.w) as usize;
        for p in &mut self.px[b + x0 as usize..b + x1 as usize] {
            *p = blend(*p, argb, cover);
        }
    }

    /// Salin `src` ke posisi `(x, y)`, melewati piksel berwarna `key`.
    pub fn blit_keyed(&mut self, src: &Bitmap, x: i32, y: i32, key: u32) {
        for sy in 0..src.h {
            for sx in 0..src.w {
                let v = src.px[(sy * src.w + sx) as usize];
                if v & 0x00ff_ffff == key & 0x00ff_ffff {
                    continue;
                }
                self.put(x + sx, y + sy, v | 0xff00_0000, 1.0);
            }
        }
    }

    /// Salin `src` ke posisi `(x, y)` apa adanya (dipakai untuk double-buffer).
    pub fn blit(&mut self, src: &Bitmap, x: i32, y: i32) {
        // Dipakai untuk menyalin bingkai penuh tiap gambar ulang, jadi disalin per baris.
        let (x0, x1) = (x.max(0), (x + src.w).min(self.w));
        if x1 <= x0 {
            return;
        }
        for dy in y.max(0)..(y + src.h).min(self.h) {
            let from = ((dy - y) * src.w + x0 - x) as usize;
            let to = (dy * self.w + x0) as usize;
            let n = (x1 - x0) as usize;
            for (d, s) in self.px[to..to + n].iter_mut().zip(&src.px[from..from + n]) {
                *d = s | 0xff00_0000;
            }
        }
    }

    /// Simpan buffer sebagai PNG RGB (tanpa kanal alfa).
    ///
    /// Ditulis tangan tanpa dependency: deflate dipakai dalam mode "stored"
    /// (tanpa kompresi), jadi berkasnya besar tetapi sah dan bisa dibuka di mana
    /// pun. Tujuannya untuk memeriksa hasil render backend non-Windows.
    pub fn save_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut raw = Vec::with_capacity((self.w as usize * 3 + 1) * self.h as usize);
        for y in 0..self.h {
            raw.push(0); // filter: none
            for x in 0..self.w {
                let v = self.px[(y * self.w + x) as usize];
                raw.push((v >> 16) as u8);
                raw.push((v >> 8) as u8);
                raw.push(v as u8);
            }
        }
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(self.w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(self.h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit, truecolor RGB
        chunk(&mut png, b"IHDR", &ihdr);

        // zlib: header + blok stored + adler32.
        // Blok terakhir wajib bertanda BFINAL=1 (0x01); selain itu stream tidak
        // pernah berakhir dan pembaca PNG melaporkan "truncated stream".
        let mut z = vec![0x78, 0x01];
        let parts: Vec<&[u8]> = raw.chunks(65535).collect();
        let total = parts.len().max(1);
        for (i, part) in parts.iter().enumerate() {
            let last = i + 1 == total;
            z.push(if last { 0x01 } else { 0x00 });
            z.extend_from_slice(&(part.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(part.len() as u16)).to_le_bytes());
            z.extend_from_slice(part);
        }
        z.extend_from_slice(&adler32(&raw).to_be_bytes());
        chunk(&mut png, b"IDAT", &z);
        chunk(&mut png, b"IEND", &[]);
        std::fs::write(path, png)
    }
}

/// Tulis satu chunk PNG: panjang, jenis, data, lalu CRC.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = Crc(!0u32);
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&(!crc.0).to_be_bytes());
}

/// CRC-32 (polinom PNG) untuk chunk.
struct Crc(u32);

impl Crc {
    fn update(&mut self, data: &[u8]) {
        for byte in data {
            self.0 ^= *byte as u32;
            for _ in 0..8 {
                let mask = (self.0 & 1).wrapping_neg();
                self.0 = (self.0 >> 1) ^ (0xedb8_8320 & mask);
            }
        }
    }
}

/// Adler-32 untuk header zlib.
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// Cakupan piksel `(x, y)` oleh kotak bersudut bulat `r`.
///
/// Dipakai untuk menghitung bingkai: cakupan luar dikurangi cakupan lubang.
/// Juga dipakai backend gambar untuk memotong gambar dengan sudut bulat, supaya
/// hasilnya sama dengan `GdipSetClipPath` di Windows.
pub fn round_coverage(r: &Rect, radius: i32, x: i32, y: i32) -> f32 {
    coverage_at(r, radius.max(0) as f32, x, y)
}

fn coverage_at(r: &Rect, radius: f32, x: i32, y: i32) -> f32 {
    let (x0, x1) = (r.left as f32, r.right as f32);
    let (y0, y1) = (r.top as f32, r.bottom as f32);
    let cy = y as f32 + 0.5;
    if cy < y0 || cy > y1 {
        return 0.0;
    }
    let rad = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let inset = corner_inset(cy, y0, y1, rad);
    let (l, rr) = (x0 + inset, x1 - inset);
    let lc = l.max(x as f32);
    let rc = rr.min(x as f32 + 1.0);
    (rc - lc).clamp(0.0, 1.0)
}

/// Ratakan kurva Bezier (derajat 3, titik kontrol berurutan) menjadi poligon.
///
/// Dipakai logo Madify yang memang didefinisikan sebagai rangkaian `GdipAddPathBeziers`.
/// Tiap ruas 4 titik menjadi kurva kubik; sisanya diabaikan bila tidak kelipatan 3.
pub fn flatten_beziers(pts: &[(f32, f32)], steps: usize) -> Vec<(f32, f32)> {
    let steps = steps.clamp(2, 64);
    let mut out = Vec::with_capacity(pts.len() * steps);
    if pts.len() < 4 {
        return pts.to_vec();
    }
    out.push(pts[0]);
    let mut i = 0;
    while i + 3 < pts.len() {
        let (p0, p1, p2, p3) = (pts[i], pts[i + 1], pts[i + 2], pts[i + 3]);
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
            let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
            out.push((x, y));
        }
        i += 3;
    }
    out
}

/// Apakah titik berada di dalam poligon (aturan ganjil-genap).
#[cfg(test)]
fn inside_polygon(px: f32, py: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = pts.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > py) != (yj > py) {
            let t = (py - yi) / (yj - yi);
            if px < xi + t * (xj - xi) {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Jarak titik ke segmen garis.
fn dist_to_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (ax, ay) = a;
    let (bx, by) = b;
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    if len2 <= f32::EPSILON {
        return ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
    let (qx, qy) = (ax + t * dx, ay + t * dy);
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}

/// Apakah sudut `ang` berada di dalam busur mulai `start` sepanjang `sweep`.
fn in_sweep(ang: f32, start: f32, sweep: f32) -> bool {
    let norm = |v: f32| ((v % 360.0) + 360.0) % 360.0;
    let d = norm(if sweep >= 0.0 { ang - start } else { start - ang });
    d <= sweep.abs()
}

/// Inset horizontal tepi kotak bersudut bulat pada baris `cy`.
fn corner_inset(cy: f32, y0: f32, y1: f32, rad: f32) -> f32 {
    if rad <= 0.0 {
        return 0.0;
    }
    let dy = if cy < y0 + rad {
        (y0 + rad) - cy
    } else if cy > y1 - rad {
        cy - (y1 - rad)
    } else {
        0.0
    };
    if dy <= 0.0 {
        return 0.0;
    }
    if dy >= rad {
        return rad;
    }
    rad - (rad * rad - dy * dy).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plat::rect;

    fn bmp() -> Bitmap {
        Bitmap::new(20, 20)
    }

    #[test]
    fn isi_persegi_penuh_sampai_batas() {
        let mut b = bmp();
        b.fill_rect(&rect(2, 2, 4, 4), 0x00ff_0000);
        assert_eq!(b.get(2, 2), 0xff0000);
        assert_eq!(b.get(5, 5), 0xff0000);
        assert_eq!(b.get(6, 5), 0x000000);
    }

    #[test]
    fn potongan_di_luar_buffer_tidak_panic() {
        let mut b = bmp();
        b.fill_rect(&rect(-50, -50, 200, 200), 0x0000_ff00);
        assert_eq!(b.get(0, 0), 0x00ff00);
        b.fill_rounded(&rect(-10, -10, 5, 5), 3, Ink::solid(0xffff_ffff));
        b.arc(&rect(-40, -40, 10, 10), 3, 0xffff_ffff, 0.0, 90.0);
        b.chevron(-30.0, -30.0, 5.0, 2, 0xffff_ffff);
    }

    #[test]
    fn sudut_bulat_memotong_piksel_pojok() {
        let mut b = bmp();
        b.fill_rounded(&rect(0, 0, 20, 20), 8, Ink::solid(0xffff_ffff));
        // Pojok: tidak terisi penuh karena radius.
        assert!(b.get(0, 0) != 0x00ff_ffff);
        // Tengah: terisi penuh.
        assert_eq!(b.get(10, 10), 0x00ff_ffff);
        // Tepi tengah baris atas: cakupan sudah penuh.
        assert_eq!(b.get(10, 0), 0x00ff_ffff);
    }

    #[test]
    fn gradien_berubah_dari_kiri_ke_kanan() {
        let mut b = bmp();
        b.fill_rounded(&rect(0, 0, 20, 20), 0, Ink::gradient(0xff00_0000, 0xffff_ffff));
        let kiri = b.get(0, 10) & 0xff;
        let kanan = b.get(19, 10) & 0xff;
        assert!(kiri < 20, "kiri harus hampir hitam, dapat {kiri}");
        assert!(kanan > 235, "kanan harus hampir putih, dapat {kanan}");
    }

    #[test]
    fn bingkai_berongga_di_tengah() {
        let mut b = bmp();
        b.ring(&rect(0, 0, 20, 20), 6, 3, Ink::solid(0xffff_ffff));
        assert_eq!(b.get(10, 10), 0x000000, "tengah harus kosong");
        assert_eq!(b.get(10, 1), 0x00ff_ffff, "tepi atas harus terisi");
        assert_eq!(b.get(1, 10), 0x00ff_ffff, "tepi kiri harus terisi");
    }

    #[test]
    fn bayangan_transparan_menyatu_dengan_latar() {
        let mut b = bmp();
        b.clear(0x000000);
        b.shade(&rect(0, 0, 20, 20), 0x80ff_ffff);
        let v = b.get(10, 10) & 0xff;
        assert!((120..=136).contains(&v), "abu-abu separuh, dapat {v}");
    }

    #[test]
    fn alfa_nol_tidak_mengubah_apa_pun() {
        let mut b = bmp();
        b.clear(0x0012_3456);
        let before = b.get(5, 5);
        b.fill_rounded(&rect(0, 0, 20, 20), 4, Ink::solid(0x00ff_ffff));
        assert_eq!(b.get(5, 5), before);
    }

    #[test]
    fn busur_setengah_lingkaran_hanya_mengisi_separuh() {
        let mut b = bmp();
        // Busur 0..180 derajat: hanya sisi bawah.
        b.arc(&rect(0, 0, 20, 20), 3, 0xffff_ffff, 0.0, 180.0);
        assert_eq!(b.get(10, 18), 0x00ff_ffff, "bawah terisi");
        assert_eq!(b.get(10, 1), 0x000000, "atas kosong");
    }

    #[test]
    fn poligon_sama_dengan_uji_titik_per_piksel() {
        // Bentuk cekung dengan sisi miring, sebagian di luar buffer.
        let pts = [(-4.0, 3.0), (20.0, 1.5), (34.0, 30.0), (18.0, 12.0), (6.0, 41.0)];
        let mut b = Bitmap::new(30, 36);
        b.fill_polygon(&pts, Ink::solid(0xffff_ffff), true);
        for y in 0..36 {
            for x in 0..30 {
                let n = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                    .iter()
                    .filter(|(ox, oy)| inside_polygon(x as f32 + ox, y as f32 + oy, &pts))
                    .count();
                assert_eq!(b.get(x, y) & 0xff, blend(0, 0xffff_ffff, n as f32 / 4.0) & 0xff, "piksel {x},{y}");
            }
        }
    }

    #[test]
    fn glow_terang_di_tengah_dan_memudar_ke_tepi() {
        let mut b = Bitmap::new(200, 120);
        b.glowing(&Rect { left: 0, top: 0, right: 200, bottom: 120 }, 0xffffff, 0.34);
        let baris: Vec<u32> = (0..=100).map(|x| b.get(x, 60) & 0xff).collect();
        assert!(baris.windows(2).all(|w| w[0] <= w[1]), "harus makin terang ke tengah: {baris:?}");
        assert!(baris[100] > baris[0] + 10);
        assert_eq!(b.get(0, 0) & 0xff, 0, "pojok tetap gelap");
    }

    #[test]
    fn garis_chevron_mengisi_area_tipis() {
        let mut b = bmp();
        b.chevron(4.0, 4.0, 8.0, 2, 0xffff_ffff);
        let terisi = b.px.iter().filter(|v| **v != 0).count();
        assert!(terisi > 6, "chevron harus menggambar sesuatu, dapat {terisi}");
    }

    #[test]
    fn lerp_argb_menjaga_urutan_kanal() {
        assert_eq!(lerp_argb(0xff00_0000, 0xffff_ffff, 0.0), 0xff00_0000);
        assert_eq!(lerp_argb(0xff00_0000, 0xffff_ffff, 1.0), 0xffff_ffff);
        assert_eq!(lerp_argb(0xff00_0000, 0xffff_ffff, 0.5), 0xff80_8080);
    }

    #[test]
    fn inset_sudut_nol_bila_radius_nol() {
        assert_eq!(corner_inset(5.0, 0.0, 20.0, 0.0), 0.0);
        assert_eq!(corner_inset(10.0, 0.0, 20.0, 5.0), 0.0, "baris tengah tanpa inset");
        // Baris paling atas (cy = 0.5) berada 4.5 px dari pusat radius 5 -> inset ~2.8 px.
        let top = corner_inset(0.5, 0.0, 20.0, 5.0);
        assert!(top > 2.0 && top < 4.0, "inset baris teratas wajar, dapat {top}");
    }

    #[test]
    fn crc32_cocok_untuk_data_dikenal() {
        // Nilai acuan CRC-32 dari standar: "123456789" -> 0xCBF43926.
        let mut crc = Crc(!0u32);
        crc.update(b"123456789");
        assert_eq!(!crc.0, 0xcbf4_3926);
    }

    #[test]
    fn adler32_cocok_untuk_data_dikenal() {
        // Nilai acuan Adler-32: "Wikipedia" -> 0x11E60398.
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    }

    /// Render satu layar tiruan Madify dan simpan sebagai PNG.
    ///
    /// Ini bukan test tampilan penuh, melainkan bukti bahwa backend lunak bisa
    /// menghasilkan berkas gambar yang sah: latar, kartu bersudut bulat, aksen,
    /// tombol, dan teks bitmap.
    #[test]
    fn render_layar_tiruan_ke_png() {
        use crate::gfx::soft_font;
        let (w, h) = (520, 300);
        let mut b = Bitmap::new(w, h);
        // Token gelap Design.md
        let (frame, panel, raised, text, dim, accent, accent_btn) =
            (0x1a1a1a, 0x171717, 0x262626, 0xe5e5e5, 0xaaaaaa, 0x0099f6, 0x13608e);

        b.clear(frame);
        // Panel konten
        b.fill_rounded(&rect(12, 12, w - 24, h - 24), 12, Ink::solid(0xff00_0000 | panel));
        // Bilah tab
        b.fill_rounded(&rect(28, 28, 150, 32), 10, Ink::solid(0xff00_0000 | 0x313031));
        b.fill_rounded(&rect(34, 58, 6, 6), 3, Ink::solid(0xff00_0000 | accent));
        // Kotak alamat
        b.fill_rounded(&rect(28, 76, w - 56, 32), 10, Ink::solid(0xff00_0000 | 0x2b2b2b));
        b.ring(&rect(28, 76, w - 56, 32), 10, 1, Ink::solid(0xff00_0000 | 0x3b3b3b));
        // Kartu
        b.fill_rounded(&rect(28, 124, w - 56, 76), 12, Ink::solid(0xff00_0000 | raised));
        b.ring(&rect(28, 124, w - 56, 76), 12, 1, Ink::solid(0xff00_0000 | 0x3b3b3b));
        // Aksen garis progres
        b.fill_rect(&rect(28, 214, (w - 56) / 2, 2), accent);
        // Tombol utama + sekunder
        b.fill_rounded(&rect(28, 228, 108, 32), 10, Ink::solid(0xff00_0000 | accent_btn));
        b.fill_rounded(&rect(146, 228, 108, 32), 10, Ink::solid(0xff00_0000 | 0x2b2b2b));
        // Teks
        soft_font::draw_text(&mut b, "Madify", 44, 34, 2, 2, text | 0xff00_0000, true);
        soft_font::draw_text(&mut b, "example.com", 44, 84, 2, 2, text | 0xff00_0000, false);
        soft_font::draw_text(&mut b, "Judul kartu", 44, 136, 2, 2, text | 0xff00_0000, true);
        soft_font::draw_text(&mut b, "Keterangan kecil", 44, 160, 1, 1, dim | 0xff00_0000, false);
        soft_font::draw_text(&mut b, "Simpan", 54, 238, 2, 2, 0xffff_ffff, false);
        soft_font::draw_text(&mut b, "Batal", 178, 238, 2, 2, text | 0xff00_0000, false);
        // Lingkaran status
        b.arc(&rect(470, 240, 28, 28), 3, accent | 0xff00_0000, 0.0, 300.0);

        // Pastikan benar-benar ada yang tergambar.
        let unik: std::collections::HashSet<u32> = b.px.iter().copied().collect();
        assert!(unik.len() > 10, "harus banyak warna berbeda, dapat {}", unik.len());

        let dir = std::env::var_os("TMPDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let path = dir.join("madify-soft-preview.png");
        b.save_png(&path).expect("gagal menulis PNG");
        let meta = std::fs::metadata(&path).expect("berkas PNG harus ada");
        assert!(meta.len() > 1000, "PNG terlalu kecil: {}", meta.len());
        println!("PRATINJAU={}", path.display());
    }

    /// Gradien vertikal dengan rentang eksplisit harus memakai rentang itu, bukan
    /// bounding box poligon. Dipakai logo: acuan GDI+ menggambar gradien dari
    /// `y + 16*k - 1` sampai `y + 96*k + 1`, sementara poligonnya sendiri mulai
    /// di y + 3*k. Kalau rentang diabaikan, warna logo di backend ini berbeda.
    #[test]
    fn gradien_vertical_memakai_rentang_eksplisit() {
        let mut b = Bitmap::new(20, 20);
        // Persegi penuh, supaya seluruh baris 0..20 tertutup (segitiga tidak,
        // karena sisi miringnya membuat baris tinggi jadi kosong di tengah).
        let sq = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        // Warna gradien memakai alfa (ARGB penuh); alfa 0 dianggap transparan
        // oleh `blend`, jadi jangan pakai 0x000000 polos seperti di tes lain.
        // Rentang 0..10: baris 15 sudah di luar rentang -> harus warna akhir penuh.
        b.fill_polygon_v_range(&sq, 0.0, 10.0, 0xff00_0000, 0xffff_ffff, false);
        let atas = b.get(10, 2);
        assert_ne!(atas, 0x000000, "baris 2 harus sudah bergeser dari warna awal");
        assert_ne!(atas, 0xffffff, "baris 2 belum mencapai warna akhir");
        assert_eq!(b.get(10, 15), 0xffffff, "baris di luar rentang harus warna akhir");
    }
}
