//! Backend gambar untuk OS non-Windows: rasterizer perangkat lunak.
//!
//! Kontraknya sama dengan `gfx/win32.rs`, jadi `src/ui` tidak perlu tahu bedanya.
//! Satu perbedaan penting: di sini `HDC` adalah penunjuk ke `Bitmap` milik
//! `Surface`, bukan handle GDI. `Surface` menyimpan bitmap di `Box`, jadi
//! alamatnya tetap sah walau `Surface` dipindah; `Canvas` hanya meminjamnya.
//!
//! Teks dan ikon digambar Pango/Cairo milik sistem (`gfx/soft/teks.rs`). Di sistem
//! tanpa pustaka itu dipakai font bitmap 5x7 (`gfx/soft_font.rs`).

mod teks;

use crate::gfx::soft_font;
use crate::gfx::soft_raster::{Bitmap, Ink};
use crate::plat::{height, width, Rect};

pub use crate::plat::{hit, rect};

/// Penunjuk ke bitmap tujuan. Setara `HDC` di Windows: tipe ringan dan `Copy`.
pub type HDC = *mut Bitmap;

/// Warna `0xRRGGBB` dengan opasitas `a`.
pub fn alpha(rgb: u32, a: u8) -> u32 {
    (a as u32) << 24 | (rgb & 0x00ff_ffff)
}

/// Di GDI, `COLORREF` menukar urutan kanal. Di sini warna sudah ARGB/RGB biasa,
/// jadi fungsi ini hanya meneruskan nilainya supaya pemanggil tidak perlu `cfg`.
pub fn cr(rgb: u32) -> crate::plat::win::COLORREF {
    crate::plat::win::COLORREF(rgb)
}

/// Campur dua warna RGB (`0x00RRGGBB`) dengan bobot `t` (0 = `a`, 1 = `b`).
///
/// Meniru `mix` di backend GDI+ (`win32_paint.rs`) yang dipakai ikon tombol jendela:
/// ikon close memutih saat hover. Tanpa helper ini warna hover akan berbeda
/// antara Windows dan OS lain.
fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let f = |sh: u32| ((a >> sh & 0xff) as f32 + ((b >> sh & 0xff) as f32 - (a >> sh & 0xff) as f32) * t) as u32;
    f(16) << 16 | f(8) << 8 | f(0)
}

/// Tidak ada inisialisasi global yang dibutuhkan (GDI+ butuh ini, kita tidak).
pub fn startup() {}

/// Perataan teks. Nilainya sengaja sama seperti `DT_*` Windows.
pub type DrawTextFormat = u32;
pub const LEFT: DrawTextFormat = 0;
pub const CENTER: DrawTextFormat = 1;
pub const RIGHT: DrawTextFormat = 2;

/// Bitmap di memori, dipakai untuk double-buffer dan cache wallpaper.
pub struct Surface {
    pub dc: HDC,
    bmp: Box<Bitmap>,
    pub w: i32,
    pub h: i32,
}

impl Surface {
    pub fn new(_reference: HDC, w: i32, h: i32) -> Self {
        let mut bmp = Box::new(Bitmap::new(w.max(1), h.max(1)));
        // Alamat heap stabil selama Box hidup, termasuk saat Surface dipindah.
        let dc: HDC = &mut *bmp as *mut Bitmap;
        let (w, h) = (bmp.w, bmp.h);
        Self { dc, bmp, w, h }
    }

    pub fn from_pixels(_reference: HDC, px: &[u32], w: i32, h: i32) -> Self {
        let mut bmp = Box::new(Bitmap::from_pixels(px, w, h));
        let dc: HDC = &mut *bmp as *mut Bitmap;
        let (w, h) = (bmp.w, bmp.h);
        Self { dc, bmp, w, h }
    }

    /// Tampilkan memenuhi ukuran lain (dipakai sebentar saat jendela diubah ukurannya).
    pub fn stretch_to(&self, dc: HDC, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let mut tmp = Bitmap::new(w, h);
        for ty in 0..h {
            let sy = ((ty as f32 + 0.5) / h as f32 * self.h as f32) as i32;
            for tx in 0..w {
                let sx = ((tx as f32 + 0.5) / w as f32 * self.w as f32) as i32;
                tmp.px[(ty * w + tx) as usize] = self.bmp.px[(sy.min(self.h - 1) * self.w + sx.min(self.w - 1)) as usize];
            }
        }
        if !dc.is_null() {
            unsafe { (*dc).blit(&tmp, x, y) };
        }
    }

    pub fn copy_to(&self, dc: HDC, x: i32, y: i32) {
        if !dc.is_null() {
            unsafe { (*dc).blit(&self.bmp, x, y) }
        }
    }

    /// Piksel surface, baris demi baris (ARGB `0xAARRGGBB`).
    ///
    /// Dipakai lapisan jendela Linux: Cairo membaca buffer dengan urutan yang sama,
    /// jadi hasil `App::paint` bisa langsung digambar ke jendela.
    pub fn pixels(&self) -> &[u32] {
        &self.bmp.px
    }

    /// Salin kotak `r` (koordinat surface) ke `(x, y)` di `dc`; warna `key` tidak ikut tersalin.
    ///
    /// Meniru `TransparentBlt`: hanya region `r` yang disalin, dengan ukuran
    /// `r.right - r.left` x `r.bottom - r.top`. Versi sebelumnya menyalin seluruh
    /// bitmap dan mengabaikan `r`, jadi isi di luar kotak ikut tergambar.
    pub fn blit_over(&self, dc: HDC, r: &Rect, x: i32, y: i32, key: u32) {
        if dc.is_null() {
            return;
        }
        let w = (r.right - r.left).max(0);
        let h = (r.bottom - r.top).max(0);
        if w == 0 || h == 0 {
            return;
        }
        // Potong dulu ke batas surface, lalu salin bagian itu saja.
        let mut part = Bitmap::new(w, h);
        for py in 0..h {
            let sy = r.top + py;
            if sy < 0 || sy >= self.h {
                continue;
            }
            for px in 0..w {
                let sx = r.left + px;
                if sx < 0 || sx >= self.w {
                    continue;
                }
                part.px[(py * w + px) as usize] = self.bmp.px[(sy * self.w + sx) as usize];
            }
        }
        unsafe { (*dc).blit_keyed(&part, x, y, key) }
    }

    /// Lapisan warna tembus pandang di atas satu area.
    #[allow(dead_code)]
    pub fn shade(&self, r: &Rect, argb: u32) {
        Canvas::new(self.dc).shade(r, argb);
    }

    /// Tutup sudut `r` dengan warna latar.
    #[allow(dead_code)]
    pub fn mask(&self, r: &Rect, radius: i32, argb: u32) {
        Canvas::new(self.dc).mask(r, radius, argb);
    }

    /// Garis tepi bawah `r` dengan ujung melengkung.
    #[allow(dead_code)]
    pub fn border_bottom(&self, r: &Rect, radius: i32, argb: u32) {
        Canvas::new(self.dc).border_bottom(r, radius, argb);
    }
}

/// Font: ukuran piksel, ketebalan, dan penanda font ikon.
pub struct Font {
    px: i32,
    weight: i32,
    icon: bool,
}

impl Font {
    pub fn new(px: i32, weight: i32, icon: bool) -> Self {
        Self { px: px.max(1), weight, icon }
    }

    pub fn px(&self) -> i32 {
        self.px
    }

    /// Pegangan font untuk `WM_SETFONT`; di OS ini cukup ukuran pikselnya.
    pub fn handle(&self) -> usize {
        self.px as usize
    }
}

/// Font yang dipakai menggambar di kanvas tanpa dimensi.
pub struct TextGp(Font);

impl TextGp {
    /// `face` diabaikan: keluarga font dipilih `teks.rs`.
    pub fn new(_face: &str, px: f32, bold: bool) -> Self {
        Self(Font::new(px as i32, if bold { 600 } else { 400 }, false))
    }

    /// Nama font Windows tidak dikenal di OS ini, jadi pemanggil meminta huruf setengah tebal.
    pub fn exists(_face: &str) -> bool {
        false
    }

    pub fn px(&self) -> i32 {
        self.0.px
    }
}

/// Gambar yang sudah dibaca ke memori.
pub struct Image {
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Image {
    /// Baca gambar dari berkas.
    ///
    /// PNG dipakai semua aset Madify, jadi dekodernya ada di `gfx::soft_png`. Format
    /// lain (JPG, BMP, WebP) dibaca pustaka gambar sistem. Format mentah `.rgba`
    /// (8 byte pertama lebar/tinggi, sisanya piksel ARGB) tetap didukung karena
    /// dipakai berkas data lama.
    pub fn from_file(path: &std::path::Path) -> Option<Self> {
        let data = std::fs::read(path).ok()?;
        if let Some(i) = Self::from_png(&data) {
            return Some(i);
        }
        if let Some((w, h, px)) = crate::plat::gtk::baca_gambar(path) {
            return Some(Self { w, h, px });
        }
        if path.extension()?.to_str()? != "rgba" || data.len() < 8 {
            return None;
        }
        let w = u32::from_le_bytes(data[0..4].try_into().ok()?) as i32;
        let h = u32::from_le_bytes(data[4..8].try_into().ok()?) as i32;
        if w <= 0 || h <= 0 {
            return None;
        }
        let n = (w * h) as usize;
        let mut px = Vec::with_capacity(n);
        for i in 0..n {
            let at = 8 + i * 4;
            if at + 4 > data.len() {
                break;
            }
            px.push(u32::from_le_bytes(data[at..at + 4].try_into().ok()?));
        }
        if px.len() != n {
            return None;
        }
        Some(Self { w, h, px })
    }

    pub fn from_png(data: &[u8]) -> Option<Self> {
        let p = super::soft_png::decode(data)?;
        Some(Self { w: p.w, h: p.h, px: p.px })
    }

    /// Warna rata-rata petak `(x, y)` selebar `dx` x `dy` piksel sumber. Saat dikecilkan
    /// semua piksel di petak ikut dihitung, supaya logo situs 32 px tidak bergerigi di 16 px;
    /// saat dibesarkan petaknya lebih kecil dari satu piksel, jadi hasilnya piksel terdekat.
    fn sample(&self, x: f32, y: f32, dx: f32, dy: f32) -> u32 {
        let span = |a: f32, d: f32, max: i32| {
            let lo = (a.max(0.0) as i32).min(max - 1);
            (lo, ((a + d).round() as i32).clamp(lo + 1, max))
        };
        let ((x0, x1), (y0, y1)) = (span(x, dx, self.w), span(y, dy, self.h));
        if x1 - x0 == 1 && y1 - y0 == 1 {
            return self.px[(y0 * self.w + x0) as usize];
        }
        let (mut a, mut c) = (0u64, [0u64; 3]);
        for sy in y0..y1 {
            for p in &self.px[(sy * self.w + x0) as usize..(sy * self.w + x1) as usize] {
                let pa = (p >> 24) as u64;
                a += pa;
                for (i, sh) in [16, 8, 0].into_iter().enumerate() {
                    c[i] += (p >> sh & 0xff) as u64 * pa;
                }
            }
        }
        if a == 0 {
            return 0;
        }
        let n = ((x1 - x0) * (y1 - y0)) as u64;
        ((a / n) as u32) << 24 | ((c[0] / a) as u32) << 16 | ((c[1] / a) as u32) << 8 | (c[2] / a) as u32
    }
}

pub struct Canvas {
    dc: HDC,
}

impl Canvas {
    pub fn new(dc: HDC) -> Self {
        Self { dc }
    }

    /// Bitmap tujuan. `Canvas` hanya dibuat dari `Surface` yang masih hidup,
    /// jadi penunjuk ini selalu sah selama pemakaian normal.
    fn bm(&self) -> &mut Bitmap {
        unsafe { &mut *self.dc }
    }

    pub fn fill(&self, r: &Rect, rgb: u32) {
        self.bm().fill_rect(r, rgb);
    }

    /// Lapisan warna tembus pandang di atas satu area.
    #[allow(dead_code)]
    pub fn shade(&self, r: &Rect, argb: u32) {
        self.bm().shade(r, argb);
    }

    /// Glow radial persegi, sama seperti backend GDI+.
    pub fn glowing(&self, r: &Rect, rgb: u32, a: f32) {
        self.bm().glowing(r, rgb, a);
    }

    /// Kotak bersudut bulat; warna 0xAARRGGBB.
    pub fn round(&self, r: &Rect, radius: i32, argb: u32) {
        self.bm().fill_rounded(r, radius, Ink::solid(argb));
    }

    /// Kotak bersudut bulat dengan gradasi dari kiri ke kanan.
    pub fn round2(&self, r: &Rect, radius: i32, argb: u32, argb2: u32) {
        self.bm().fill_rounded(r, radius, Ink::gradient(argb, argb2));
    }

    /// Bingkai bersudut bulat setebal `t`, di dalam `r`.
    pub fn ring(&self, r: &Rect, radius: i32, t: i32, argb: u32, argb2: u32) {
        self.bm().ring(r, radius, t, Ink::gradient(argb, argb2));
    }

    /// Tutup keempat sudut `r` dengan warna latar.
    pub fn corners(&self, r: &Rect, radius: i32, argb: u32) {
        self.bm().corners(r, radius, argb);
    }

    #[allow(dead_code)]
    pub fn mask(&self, r: &Rect, radius: i32, argb: u32) {
        self.bm().corners(r, radius, argb);
    }

    /// Garis patah-patah 2 segmen (chevron ">").
    pub fn chevron(&self, x: f32, y: f32, h: f32, t: i32, argb: u32) {
        self.bm().chevron(x, y, h, t, argb);
    }

    /// Busur seperempat/seperdelapan lingkaran selebar 1px.
    #[allow(dead_code)]
    pub fn stroke_arc(&self, x: f32, y: f32, r: f32, a0: f32, argb: u32) {
        let box_ = rect(x as i32, y as i32, (r * 2.0) as i32, (r * 2.0) as i32);
        self.bm().arc(&box_, 1, argb, a0, 90.0);
    }

    /// Busur setebal `t` di dalam `r`; sudut derajat, 0 = kanan.
    pub fn arc(&self, r: &Rect, t: i32, argb: u32, start: f32, sweep: f32) {
        self.bm().arc(r, t, argb, start, sweep);
    }

    /// Satu baris teks di tengah tinggi `r`, dipotong dengan "..." bila tidak muat.
    pub fn text(&self, s: &str, r: &Rect, font: &Font, rgb: u32, align: DrawTextFormat) {
        if s.is_empty() || self.dc.is_null() || teks::gambar(self.bm(), s, r, font, rgb, align) {
            return;
        }
        let (hs, vs) = (soft_font::hscale_for(font.px), soft_font::scale_for(font.px));
        let s = soft_font::fit(s, width(r), hs);
        let (tw, th) = (soft_font::width_of(&s, hs), soft_font::CELL_H * vs);
        let x = match align {
            CENTER => r.left + (width(r) - tw) / 2,
            RIGHT => r.right - tw,
            _ => r.left,
        };
        let y = r.top + (height(r) - th) / 2;
        soft_font::draw_text(self.bm(), &s, x, y, hs, vs, rgb | 0xff00_0000, font.weight >= 600);
    }

    pub fn text_width(&self, s: &str, font: &Font) -> i32 {
        teks::ukuran(s, font, None).map_or_else(|| soft_font::width_of(s, soft_font::hscale_for(font.px)), |u| u.0)
    }

    /// Teks yang dibungkus ke beberapa baris.
    pub fn para(&self, s: &str, r: &Rect, font: &Font, rgb: u32) {
        if self.dc.is_null() || teks::gambar_paragraf(self.bm(), s, r, font, rgb) {
            return;
        }
        let lh = (soft_font::CELL_H + 2) * soft_font::scale_for(font.px);
        for (i, line) in wrap(s, width(r), soft_font::CELL_W * soft_font::hscale_for(font.px)).iter().enumerate() {
            let y = r.top + i as i32 * lh;
            if y + lh > r.bottom {
                break;
            }
            self.text(line, &Rect { left: r.left, top: y, right: r.right, bottom: y + lh }, font, rgb, LEFT);
        }
    }

    /// Tinggi teks setelah dibungkus selebar `w`.
    pub fn para_height(&self, s: &str, w: i32, font: &Font) -> i32 {
        teks::ukuran(s, font, Some(w)).map_or_else(
            || (soft_font::CELL_H + 2) * soft_font::scale_for(font.px) * wrap(s, w, soft_font::CELL_W * soft_font::hscale_for(font.px)).len() as i32,
            |u| u.1,
        )
    }

    /// Gambar penuh di dalam `r` (dipakai untuk wallpaper beranda).
    ///
    /// Alfa gambar ikut dihitung seperti `GdipDrawImageRectI`: piksel transparan
    /// tidak boleh menjadi kotak opak. `put_cover` yang mengomposisikan alfa,
    /// bukan `fill_rect` yang selalu memaksa `0xff`.
    pub fn image(&self, img: &Image, r: &Rect) {
        if self.dc.is_null() {
            return;
        }
        let (dx, dy) = (img.w as f32 / width(r).max(1) as f32, img.h as f32 / height(r).max(1) as f32);
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                self.bm().put_cover(x, y, img.sample((x - r.left) as f32 * dx, (y - r.top) as f32 * dy, dx, dy), 1.0);
            }
        }
    }

    /// Sama seperti `image`, tapi dipotong sudut bulat seperti `GdipSetClipPath` di
    /// Windows. Ikon tab, avatar akun, dan thumbnail memakai ini, jadi tanpa
    /// pemotongan bentuknya terlihat kotak di OS non-Windows.
    pub fn image_round(&self, img: &Image, r: &Rect, radius: i32) {
        if radius <= 0 {
            self.image(img, r);
            return;
        }
        if self.dc.is_null() {
            return;
        }
        let b = self.bm();
        let (dx, dy) = (img.w as f32 / width(r).max(1) as f32, img.h as f32 / height(r).max(1) as f32);
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                let cover = super::soft_raster::round_coverage(r, radius, x, y);
                if cover <= 0.0 {
                    continue;
                }
                b.put_cover(x, y, img.sample((x - r.left) as f32 * dx, (y - r.top) as f32 * dy, dx, dy), cover);
            }
        }
    }

    /// Gambar memenuhi area sambil menjaga rasio (crop tengah).
    pub fn cover(&self, img: &Image, w: i32, h: i32) {
        if self.dc.is_null() {
            return;
        }
        let scale = (w as f32 / img.w as f32).max(h as f32 / img.h as f32);
        let (dw, dh) = (img.w as f32 * scale, img.h as f32 * scale);
        let (ox, oy) = ((w as f32 - dw) / 2.0, (h as f32 - dh) / 2.0);
        for y in 0..h {
            for x in 0..w {
                let v = img.sample((x as f32 - ox) / scale, (y as f32 - oy) / scale, 1.0 / scale, 1.0 / scale);
                self.bm().put_cover(x, y, v, 1.0);
            }
        }
    }

    /// Garis tepi 1px di bagian bawah `r` yang kedua ujungnya melengkung ke atas.
    pub fn border_bottom(&self, r: &Rect, radius: i32, argb: u32) {
        let r0 = radius.max(0) as f32;
        let (l, rt) = (r.left as f32 + r0, r.right as f32 - r0);
        let (ym, yb) = (r.top as f32 - r0, r.bottom as f32 - r0);
        let mut pts = vec![(l - r0, ym)];
        for i in (0..=6).rev() {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
            pts.push((l - r0 * a.sin(), yb + r0 * a.cos()));
        }
        pts.push((l, r.bottom as f32));
        pts.push((rt, r.bottom as f32));
        for i in 0..=6 {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
            pts.push((rt + r0 * a.sin(), yb + r0 * a.cos()));
        }
        pts.push((rt + r0, ym));
        self.bm().polyline(&pts, 1.0, argb);
    }

    /// Siluet tab aktif yang menyatu dengan panel konten (bubble).
    ///
    /// Bentuknya sama dengan backend GDI+: tepi atas panel, naik ke sisi tab,
    /// memutar sudut tab, turun lewat lengkung terbalik, lalu mengelilingi panel.
    pub fn bubble(&self, r: &Rect, f: &Rect, rad: i32, sec: i32, pr: i32, fill: u32, border: u32) {
        if width(f) <= 0 || height(f) <= 0 {
            return;
        }
        let pts = bubble_path(r, f, rad, sec, pr);
        if fill != 0 {
            self.bm().fill_polygon(&pts, Ink::solid(fill), true);
        }
        if border != 0 {
            let mut closed = pts.clone();
            if let Some(first) = closed.first().copied() {
                closed.push(first);
            }
            self.bm().polyline(&closed, 1.0, border);
        }
    }

    /// Bentuk "seam": tab dengan kaki melengkung yang menempel ke garis panel.
    pub fn seam(&self, r: &Rect, rad: i32, gate_y: i32, w: i32, gap: i32, h: i32, argb: u32) {
        if width(r) <= 0 || h <= 0 || w <= 0 {
            return;
        }
        self.bm().fill_polygon(&seam_path(r, rad, gate_y, w, gap, h), Ink::solid(argb), true);
    }

    /// Gambar logo Madify: dua bentuk Bezier dengan gradien vertikal.
    pub fn logo(&self, x: i32, y: i32, size: i32) {
        const L: [f32; 38] = [
            12., 96., 0., 66., 20., 48., 27., 16., 41., 32., 47., 50., 58., 63., 57., 73., 54., 80., 49., 87.,
            42., 80., 37., 72., 34., 63., 27., 73., 26., 84., 31., 96., 25., 96., 18., 96., 12., 96.,
        ];
        const R: [f32; 38] = [
            49., 87., 42., 60., 66., 38., 61., 3., 86., 22., 104., 60., 88., 96., 82., 96., 75., 96., 69., 96.,
            74., 84., 74., 73., 68., 62., 63., 72., 57., 80., 49., 87., 49., 87., 49., 87., 49., 87.,
        ];
        let k = size as f32 / 100.0;
        // Rentang gradien mengikuti `win32_paint.rs:logo`: (top - 1)..(bottom + 1)
        // pada skala yang sama, bukan bounding box path — supaya warna logo sama
        // persis dengan Windows.
        for (pts, top, bottom, a, b) in [
            (L, 16.0, 96.0, 0xffff_7a2f, 0xffa3_125e),
            (R, 3.0, 96.0, 0xffff_d84a, 0xffff_4b2b),
        ] {
            let raw: Vec<(f32, f32)> =
                pts.chunks(2).map(|c| (x as f32 + c[0] * k, y as f32 + c[1] * k)).collect();
            let poly = crate::gfx::soft_raster::flatten_beziers(&raw, 8);
            self.bm().fill_polygon_v_range(
                &poly,
                y as f32 + top * k - 1.0,
                y as f32 + bottom * k + 1.0,
                a,
                b,
                true,
            );
        }
    }

    /// Teks yang digambar di dalam bentuk berwarna (dipakai tab aktif).
    ///
    /// Teksnya digambar dengan metrik yang sama seperti `text`.
    pub fn shape_text(&self, r: &Rect, fill: u32, fill2: u32, s: &str, fg: u32, font: &TextGp) {
        if width(r) <= 0 || height(r) <= 0 {
            return;
        }
        if fill != 0 {
            self.bm().fill_rounded(r, 0, Ink::gradient(fill, fill2));
        }
        if !s.is_empty() {
            self.text(s, r, &font.0, fg, CENTER);
        }
    }

    /// Ikon tombol jendela (minimize, maximize/restore, close).
    ///
    /// Geometri dan warnanya disamakan dengan backend GDI+ (`win32_paint.rs`):
    /// tebal garis 1 px, ikon close memutih saat hover, dan glyph restore memakai
    /// kotak belakang yang digeser `d * 0.5`. Kalau berbeda, tombol jendela di Linux
    /// tidak akan tampak seperti di Windows.
    pub fn winglyph(&self, r: &Rect, glyph: u32, hover: f32, fg: u32, hover_bg: u32, radius: i32) {
        if hover > 0.0 {
            let a = (hover.clamp(0.0, 1.0) * 255.0) as u8;
            self.bm().fill_rounded(r, radius, Ink::solid(alpha(hover_bg, a)));
        }
        let (cx, cy) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
        let d = height(r) as f32 * 0.16;
        // Close memutih saat hover; glyph lain tetap.
        let col = if glyph == 0 { mix_rgb(fg, 0xffffff, hover) } else { fg } | 0xff00_0000;
        match glyph {
            1 => self.bm().polyline(&[(cx - d, cy), (cx + d, cy)], 1.0, col),
            2 => {
                let b = [(cx - d, cy - d), (cx + d, cy - d), (cx + d, cy + d), (cx - d, cy + d), (cx - d, cy - d)];
                self.bm().polyline(&b, 1.0, col);
            }
            3 => {
                // Dua kotak bertumpuk: kotak belakang (kiri atas) dan kotak depan.
                let (o, q) = (d * 0.5, d);
                self.bm().polyline(
                    &[(cx - q + o, cy - q), (cx + q, cy - q), (cx + q, cy + q - o)],
                    1.0,
                    col,
                );
                self.bm().polyline(
                    &[
                        (cx - q + o, cy - q + o),
                        (cx - q + o, cy + q),
                        (cx + q, cy + q),
                        (cx + q, cy - q + o),
                        (cx - q + o, cy - q + o),
                    ],
                    1.0,
                    col,
                );
            }
            _ => {
                self.bm().polyline(&[(cx - d, cy - d), (cx + d, cy + d)], 1.0, col);
                self.bm().polyline(&[(cx + d, cy - d), (cx - d, cy + d)], 1.0, col);
            }
        }
    }
}

/// Titik-titik pada busur elips, mengikuti konvensi GDI+ (0 = kanan, searah jarum jam).
fn arc_points(r: &Rect, start: f32, sweep: f32, steps: usize) -> Vec<(f32, f32)> {
    let cx = (r.left + r.right) as f32 / 2.0;
    let cy = (r.top + r.bottom) as f32 / 2.0;
    let rx = width(r) as f32 / 2.0;
    let ry = height(r) as f32 / 2.0;
    (0..=steps)
        .map(|i| {
            let a = (start + sweep * i as f32 / steps as f32).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

/// Rangkaian titik untuk siluet tab aktif + panel (bubble).
fn bubble_path(r: &Rect, f: &Rect, rad: i32, sec: i32, pr: i32) -> Vec<(f32, f32)> {
    let (xl, xr) = (r.left as f32, r.right as f32);
    let yt = r.top as f32;
    let (fl, fr, ft, fb) = (f.left as f32, f.right as f32, f.top as f32, f.bottom as f32);
    let (a, c, q) = (rad.max(0) as f32, sec.max(0) as f32, pr.max(0) as f32);
    let mut p = vec![(fl + q, ft), (xl - c, ft)];
    // Kaki kiri cekung: dari garis panel naik ke sisi tab, berpusat di luar tab.
    p.extend(arc_points(&rect((xl - c * 2.0) as i32, (ft - c * 2.0) as i32, (c * 2.0) as i32, (c * 2.0) as i32), 90.0, -90.0, 8));
    p.push((xl, ft - c));
    p.push((xl, yt + a));
    p.extend(arc_points(&rect(xl as i32, yt as i32, (a * 2.0) as i32, (a * 2.0) as i32), 180.0, 90.0, 8));
    p.push((xl + a, yt));
    p.push((xr - a, yt));
    p.extend(arc_points(&rect((xr - a * 2.0) as i32, yt as i32, (a * 2.0) as i32, (a * 2.0) as i32), 270.0, 90.0, 8));
    p.push((xr, yt + a));
    p.push((xr, ft - c));
    p.extend(arc_points(&rect(xr as i32, (ft - c * 2.0) as i32, (c * 2.0) as i32, (c * 2.0) as i32), 180.0, -90.0, 8));
    p.push((xr + c, ft));
    p.push((fr - q, ft));
    p.extend(arc_points(&rect((fr - q * 2.0) as i32, ft as i32, (q * 2.0) as i32, (q * 2.0) as i32), 270.0, 90.0, 8));
    p.push((fr, ft + q));
    p.push((fr, fb - q));
    p.extend(arc_points(&rect((fr - q * 2.0) as i32, (fb - q * 2.0) as i32, (q * 2.0) as i32, (q * 2.0) as i32), 0.0, 90.0, 8));
    p.push((fr - q, fb));
    p.push((fl + q, fb));
    p.extend(arc_points(&rect(fl as i32, (fb - q * 2.0) as i32, (q * 2.0) as i32, (q * 2.0) as i32), 90.0, 90.0, 8));
    p.push((fl, fb - q));
    p.push((fl, ft + q));
    p.extend(arc_points(&rect(fl as i32, ft as i32, (q * 2.0) as i32, (q * 2.0) as i32), 180.0, 90.0, 8));
    p
}

/// Rangkaian titik untuk bentuk "seam".
fn seam_path(r: &Rect, rad: i32, gate_y: i32, w: i32, gap: i32, h: i32) -> Vec<(f32, f32)> {
    let (xl, xr) = (r.left as f32, r.right as f32);
    let (top, bot) = (r.top as f32, r.bottom as f32);
    let rf = rad.max(0) as f32;
    let hh = (h - 1).max(0) as f32;
    let (wf, gf, y) = (w as f32, gap as f32, gate_y as f32);
    let mut p = Vec::new();
    p.extend(arc_points(&rect(xl as i32, top as i32, (rf * 2.0) as i32, (rf * 2.0) as i32), 180.0, 90.0, 6));
    p.push((xl, top + rf));
    p.push((xl, y - hh));
    p.extend(arc_points(&rect((xl - gf - wf) as i32, (y - hh * 2.0) as i32, (wf * 2.0) as i32, (hh * 2.0) as i32), 270.0, 90.0, 6));
    p.push((xl - gf - wf, y));
    p.push((xl - gf, y));
    p.push((xl, y));
    p.push((xl, bot));
    p.push((xr, bot));
    p.push((xr, y));
    p.push((xr + gf, y));
    p.push((xr + gf + wf, y));
    p.extend(arc_points(&rect((xr + gf - wf) as i32, (y - hh * 2.0) as i32, (wf * 2.0) as i32, (hh * 2.0) as i32), 180.0, 90.0, 6));
    p.push((xr, y - hh));
    p.push((xr, top + rf));
    p.extend(arc_points(&rect((xr - rf * 2.0) as i32, top as i32, (rf * 2.0) as i32, (rf * 2.0) as i32), 270.0, 90.0, 6));
    p
}

/// Pecah teks menjadi baris yang muat selebar `w`.
fn wrap(s: &str, w: i32, adv: i32) -> Vec<String> {
    let per_line = (w / adv.max(1)).max(1) as usize;
    let mut out = Vec::new();
    let mut line = String::new();
    let mut n = 0;
    for word in s.split_whitespace() {
        let need = if line.is_empty() { word.chars().count() } else { n + 1 + word.chars().count() };
        if need > per_line && !line.is_empty() {
            out.push(std::mem::take(&mut line));
            n = 0;
        }
        if !line.is_empty() {
            line.push(' ');
            n += 1;
        }
        line.push_str(word);
        n += word.chars().count();
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plat::rect;

    /// Gambar putih polos: memudahkan melihat bentuk potongannya.
    /// Alfanya wajib `0xff` — `blend` memperlakukan alfa 0 sebagai transparan penuh.
    fn putih(w: i32, h: i32) -> Image {
        Image { w, h, px: vec![0xffff_ffff; (w * h) as usize] }
    }

    /// `image_round` harus benar-benar memotong sudut seperti `GdipSetClipPath` di
    /// Windows. Tanpa pemotongan, ikon tab dan avatar akun tampil kotak.
    #[test]
    fn image_round_memotong_sudut() {
        let sf = Surface::new(std::ptr::null_mut(), 40, 40);
        let c = Canvas::new(sf.dc);
        c.fill(&rect(0, 0, 40, 40), 0x101010);
        c.image_round(&putih(8, 8), &rect(0, 0, 40, 40), 12);
        let bmp = unsafe { &*sf.dc };
        // Pojok di luar radius tetap berwarna latar.
        assert_eq!(bmp.get(0, 0), 0x0010_1010, "sudut kiri-atas harus terpotong");
        assert_eq!(bmp.get(39, 0), 0x0010_1010, "sudut kanan-atas harus terpotong");
        assert_eq!(bmp.get(0, 39), 0x0010_1010, "sudut kiri-bawah harus terpotong");
        // Bagian tengah tergambar penuh.
        assert_eq!(bmp.get(20, 20), 0x00ff_ffff, "tengah harus tergambar");
        // Tepi tengah (bukan sudut) juga tergambar: potongan hanya di sudut.
        assert_eq!(bmp.get(20, 0), 0x00ff_ffff, "tepi atas bagian tengah tetap ada");
    }

    /// Radius nol berarti tidak ada pemotongan: sama dengan `image` biasa.
    #[test]
    fn image_round_radius_nol_menggambar_penuh() {
        let sf = Surface::new(std::ptr::null_mut(), 20, 20);
        let c = Canvas::new(sf.dc);
        c.fill(&rect(0, 0, 20, 20), 0x101010);
        c.image_round(&putih(4, 4), &rect(0, 0, 20, 20), 0);
        let bmp = unsafe { &*sf.dc };
        assert_eq!(bmp.get(0, 0), 0x00ff_ffff, "radius nol: pojok tetap tergambar");
    }

    /// `blit_over` meniru `TransparentBlt`: hanya kotak `r` yang disalin, dan warna
    /// kunci tidak ikut. Kalau seluruh bitmap tersalin (perilaku lama), piksel di
    /// luar `r` ikut muncul dan tombol/sudut bergeser.
    #[test]
    fn blit_over_hanya_menyalin_kotak_yang_diminta() {
        // Surface 30x30: seluruhnya merah.
        let src = Surface::new(std::ptr::null_mut(), 30, 30);
        Canvas::new(src.dc).fill(&rect(0, 0, 30, 30), 0xff0000);
        // Tujuan 30x30 berwarna latar.
        let dst = Surface::new(std::ptr::null_mut(), 30, 30);
        Canvas::new(dst.dc).fill(&rect(0, 0, 30, 30), 0x101010);
        // Salin kotak 10x10 dari (5,5) ke (2,2).
        src.blit_over(dst.dc, &rect(5, 5, 10, 10), 2, 2, 0);
        let bmp = unsafe { &*dst.dc };
        assert_eq!(bmp.get(2, 2), 0x00ff_0000, "kotak yang diminta harus tersalin");
        assert_eq!(bmp.get(11, 11), 0x00ff_0000, "batas akhir kotak ikut tersalin");
        // Di luar kotak 10x10 tidak boleh tersalin, walaupun di dalam surface sumber.
        assert_eq!(bmp.get(12, 12), 0x0010_1010, "di luar kotak tidak boleh tersalin");
        assert_eq!(bmp.get(1, 1), 0x0010_1010, "sebelum titik salin tidak tersentuh");
        assert_eq!(bmp.get(20, 20), 0x0010_1010, "jauh di luar kotak tetap latar");
    }

    /// Warna kunci harus tetap tembus: dipakai untuk ikon berlatarbelakang seragam.
    #[test]
    fn blit_over_menghormati_warna_kunci() {
        let src = Surface::new(std::ptr::null_mut(), 4, 4);
        Canvas::new(src.dc).fill(&rect(0, 0, 4, 4), 0x00ff00);
        Canvas::new(src.dc).fill(&rect(0, 0, 2, 2), 0x123456);
        let dst = Surface::new(std::ptr::null_mut(), 4, 4);
        Canvas::new(dst.dc).fill(&rect(0, 0, 4, 4), 0x101010);
        src.blit_over(dst.dc, &rect(0, 0, 4, 4), 0, 0, 0x00ff00);
        let bmp = unsafe { &*dst.dc };
        assert_eq!(bmp.get(0, 0), 0x0012_3456, "isi ikon tersalin");
        assert_eq!(bmp.get(3, 3), 0x0010_1010, "warna kunci tidak menimpa latar");
    }

    /// `image` harus mengomposisikan alfa gambar seperti `GdipDrawImageRectI`.
    /// Versi lama memakai `fill_rect` yang memaksa `0xff`, jadi bagian transparan
    /// (misalnya pinggir logo PNG) menjadi kotak pekat.
    #[test]
    fn image_menghormati_alfa() {
        // 2x1: piksel pertama putih alfa 0x80, kedua transparan penuh.
        let img = Image { w: 2, h: 1, px: vec![0x80ff_ffff, 0x0000_0000] };
        let sf = Surface::new(std::ptr::null_mut(), 2, 1);
        Canvas::new(sf.dc).fill(&rect(0, 0, 2, 1), 0x000000);
        Canvas::new(sf.dc).image(&img, &rect(0, 0, 2, 1));
        let bmp = unsafe { &*sf.dc };
        // Putih alfa 128 di atas hitam = abu-abu 128, bukan putih penuh.
        assert_eq!(bmp.get(0, 0), 0x0080_8080, "alfa harus dicampur dengan latar");
        // Piksel transparan penuh tidak mengubah latar.
        assert_eq!(bmp.get(1, 0), 0x0000_0000, "alfa nol harus tetap latar");
    }

    /// Ikon tombol jendela harus sama dengan backend GDI+: ikon close memutih saat
    /// hover, glyph lain tetap. Kalau berbeda, tombol jendela di Linux tidak
    /// berperilaku seperti di Windows.
    ///
    /// Dibandingkan lewat kecerahan tertinggi, bukan warna persis: garis 1 px
    /// terkena anti-aliasing, jadi pikselnya campuran dan tidak pernah sama persis
    /// dengan warna yang diminta.
    #[test]
    fn winglyph_close_memutih_saat_hover() {
        let gambar = |glyph: u32, hover: f32| {
            let sf = Surface::new(std::ptr::null_mut(), 24, 24);
            Canvas::new(sf.dc).fill(&rect(0, 0, 24, 24), 0x000000);
            Canvas::new(sf.dc).winglyph(&rect(0, 0, 24, 24), glyph, hover, 0x808080, 0x000000, 6);
            let bmp = unsafe { &*sf.dc };
            bmp.px.clone()
        };
        // Kecerahan tertinggi dari piksel yang bukan latar hitam.
        let terang = |px: &[u32]| {
            px.iter()
                .filter(|v| **v & 0x00ff_ffff != 0)
                .map(|v| (*v >> 16 & 0xff).max(*v >> 8 & 0xff).max(*v & 0xff))
                .max()
                .unwrap_or(0)
        };
        let close = terang(&gambar(0, 1.0));
        let min = terang(&gambar(1, 1.0));
        let min_tanpa_hover = terang(&gambar(1, 0.0));
        // Close saat hover harus lebih terang daripada abu-abu 0x80 dasarnya.
        assert!(close > 0x80, "ikon close harus memutih saat hover, dapat {close:#04x}");
        // Glyph lain tidak ikut memutih: tetap di sekitar 0x80.
        assert!(min <= 0x80, "minimize tidak boleh memutih, dapat {min:#04x}");
        // Tanpa hover pun glyph sudah tergambar (ada piksel terang).
        assert!(min_tanpa_hover > 0, "glyph harus tergambar walau tanpa hover");
    }

    /// Jendela Linux menggambar piksel `Surface` lewat Cairo, jadi harus
    /// ada cara membacanya. `pixels()` mengembalikan buffer baris-demi-baris
    /// dalam urutan yang sama dengan `Bitmap::px` (ARGB `0xAARRGGBB`).
    #[test]
    fn surface_menyediakan_piksel_untuk_jendela() {
        let sf = Surface::new(std::ptr::null_mut(), 4, 3);
        Canvas::new(sf.dc).fill(&rect(0, 0, 4, 3), 0x102030);
        let px = sf.pixels();
        assert_eq!(px.len(), 4 * 3, "jumlah piksel harus w*h");
        assert_eq!(px[0] & 0x00ff_ffff, 0x102030, "piksel pertama harus berwarna latar");
        assert_eq!(sf.w, 4);
        assert_eq!(sf.h, 3);
    }

    /// Baris yang berbeda harus terletak berurutan (row-major), bukan terbalik:
    /// Cairo mengharapkan piksel baris ke-0 lebih dulu.
    #[test]
    fn surface_piksel_urutan_baris() {
        let sf = Surface::new(std::ptr::null_mut(), 2, 2);
        Canvas::new(sf.dc).fill(&rect(0, 0, 2, 1), 0xff0000);
        Canvas::new(sf.dc).fill(&rect(0, 1, 2, 1), 0x00ff00);
        let px = sf.pixels();
        assert_eq!(px[0] & 0x00ff_ffff, 0xff0000, "baris atas dulu");
        assert_eq!(px[2] & 0x00ff_ffff, 0x00ff00, "baris bawah kemudian");
    }
}
