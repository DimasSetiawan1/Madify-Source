//! Pembungkus tipis GDI/GDI+ untuk menggambar antarmuka tanpa HTML.
use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::System::Com::IStream;

// Berkas ini khusus Windows (GDI/GDI+). Dipilih oleh `src/gfx.rs`.
#[path = "win32_paint.rs"]
mod canvas_paint;

// Geometri tinggal di lapisan platform supaya tidak ada dua definisi kembar.
// Nama tetap diekspor ulang dari sini agar pemanggil lama tidak berubah.
pub use crate::plat::{hit, rect};
/// Warna `0xRRGGBB` dengan opasitas `a` menjadi `0xAARRGGBB` (dipakai untuk lapisan
/// transparan di atas token tema).
pub fn alpha(rgb: u32, a: u8) -> u32 {
    (a as u32) << 24 | (rgb & 0x00ff_ffff)
}

/// 0xRRGGBB menjadi COLORREF (0xBBGGRR).
pub fn cr(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16 & 0xff)
}

pub fn startup() {
    let mut token = 0usize;
    let input = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
}

pub struct Image(*mut GpBitmap);

impl Image {
    pub fn from_stream(s: &IStream) -> Option<Self> {
        let mut b = null_mut();
        unsafe { GdipCreateBitmapFromStream(s, &mut b) };
        (!b.is_null()).then_some(Self(b))
    }
    pub fn from_file(path: &std::path::Path) -> Option<Self> {
        let mut b = null_mut();
        unsafe { GdipCreateBitmapFromFile(&HSTRING::from(path), &mut b) };
        (!b.is_null()).then_some(Self(b))
    }
    fn size(&self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        unsafe {
            GdipGetImageWidth(self.0 as _, &mut w);
            GdipGetImageHeight(self.0 as _, &mut h);
        }
        (w.max(1) as i32, h.max(1) as i32)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.0 as _) };
    }
}

/// Bitmap layar di memori, dipakai untuk double-buffer dan cache wallpaper.
pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub w: i32,
    pub h: i32,
}

impl Surface {
    pub fn new(reference: HDC, w: i32, h: i32) -> Self {
        unsafe {
            let dc = CreateCompatibleDC(Some(reference));
            let bmp = CreateCompatibleBitmap(reference, w.max(1), h.max(1));
            let old = SelectObject(dc, bmp.into());
            Self { dc, bmp, old, w, h }
        }
    }
    pub fn from_pixels(reference: HDC, px: &[u32], w: i32, h: i32) -> Self {
        let s = Self::new(reference, w, h);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        if px.len() == (w * h) as usize {
            unsafe {
                SetDIBitsToDevice(s.dc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, px.as_ptr() as *const _, &info, DIB_RGB_COLORS);
            }
        }
        s
    }
    /// Tampilkan memenuhi ukuran lain (dipakai sebentar saat jendela diubah ukurannya).
    pub fn stretch_to(&self, dc: HDC, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            SetStretchBltMode(dc, HALFTONE);
            let _ = StretchBlt(dc, x, y, w, h, Some(self.dc), 0, 0, self.w, self.h, SRCCOPY);
        }
    }
    pub fn copy_to(&self, dc: HDC, x: i32, y: i32) {
        unsafe {
            let _ = BitBlt(dc, x, y, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY);
        }
    }
    /// Salin `r` (koordinat surface) ke `(x, y)` di `dc`; warna kunci `key` tidak ikut tersalin.
    pub fn blit_over(&self, dc: HDC, r: &RECT, x: i32, y: i32, key: u32) {
        unsafe {
            let _ = TransparentBlt(dc, x, y, r.right - r.left, r.bottom - r.top, self.dc, r.left, r.top, r.right - r.left, r.bottom - r.top, key);
        }
    }

    /// Lapisan warna tembus pandang di atas satu area (lewat kanvas sementara).
    #[allow(dead_code)]
    pub fn shade(&self, r: &RECT, argb: u32) {
        Canvas::new(self.dc).shade(r, argb);
    }
    /// Tutup sudut `r` (`radius` bulat) dengan warna latar (lewat kanvas sementara).
    #[allow(dead_code)]
    pub fn mask(&self, r: &RECT, radius: i32, argb: u32) {
        Canvas::new(self.dc).mask(r, radius, argb);
    }
    /// Garis tepi bawah `r` dengan ujung melengkung (lewat kanvas sementara).
    #[allow(dead_code)]
    pub fn border_bottom(&self, r: &RECT, radius: i32, argb: u32) {
        Canvas::new(self.dc).border_bottom(r, radius, argb);
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Font(pub HFONT, Cell<*mut GpFont>);

/// Font GDI+ yang bisa digambar di kanvas tanpa dimensi (lihat `Canvas::shape_text`).
pub struct TextGp(*mut GpFont);

/// Ubah `&str` menjadi UTF-16 berakhiran nol, untuk API Windows yang butuh `PCWSTR`.
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl TextGp {
    /// Font dari nama keluarga dan tinggi em (px).
    ///
    /// Nama keluarga diterima sebagai `&str` supaya pemanggil tidak perlu
    /// pointer wide-string Windows; konversi ke UTF-16 dilakukan di sini.
    pub fn new(face: &str, px: f32, bold: bool) -> Self {
        let mut wide = to_wide(face);
        let mut f = null_mut();
        unsafe {
            let mut fam: *mut GpFontFamily = null_mut();
            if GdipCreateFontFamilyFromName(windows::core::PCWSTR(wide.as_mut_ptr()), null_mut(), &mut fam).0 == 0 {
                let style = if bold { FontStyleBold.0 } else { FontStyleRegular.0 };
                GdipCreateFont(fam, px, style, UnitPixel, &mut f);
                GdipDeleteFontFamily(fam);
            }
        }
        Self(f)
    }

    /// Nama keluarga yang tersedia di sistem (mis. "Segoe UI" atau "Segoe UI Semibold").
    pub fn exists(face: &str) -> bool {
        let mut wide = to_wide(face);
        unsafe {
            let mut fam: *mut GpFontFamily = null_mut();
            let st = GdipCreateFontFamilyFromName(windows::core::PCWSTR(wide.as_mut_ptr()), null_mut(), &mut fam);
            if !fam.is_null() {
                GdipDeleteFontFamily(fam);
            }
            st.0 == 0
        }
    }

    pub fn px(&self) -> i32 {
        if self.0.is_null() {
            return 0;
        }
        let mut v = 0f32;
        unsafe { GdipGetFontSize(self.0, &mut v) };
        v.round() as i32
    }
}

impl Drop for TextGp {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { GdipDeleteFont(self.0) };
        }
    }
}

impl Font {
    pub fn new(px: i32, weight: i32, icon: bool) -> Self {
        // Ikon Windows 11 bila ada; di Windows 10 pakai pendahulunya.
        let has = |f: &str| {
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
            std::path::Path::new(&root).join("Fonts").join(f).exists()
        };
        let face = match icon {
            true if has("SegoeIcons.ttf") => w!("Segoe Fluent Icons"),
            true => w!("Segoe MDL2 Assets"),
            _ => w!("Segoe UI"),
        };
        Self(
            unsafe {
                CreateFontW(
                    -px, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face,
                )
            },
            Cell::new(null_mut()),
        )
    }

    /// Font GDI+ yang memakai HFONT yang sama (dibuat sekali saat dibutuhkan).
    #[allow(dead_code)]
    fn gp(&self) -> *mut GpFont {
        let mut f = self.1.get();
        if f.is_null() {
            // LOGFONTW diambil dari HFONT supaya ukurannya sama persis dengan versi GDI.
            let mut lf = LOGFONTW::default();
            let n = unsafe { GetObjectW(self.0.into(), size_of::<LOGFONTW>() as i32, Some(&mut lf as *mut _ as *mut _)) };
            if n > 0 {
                unsafe { GdipCreateFontFromLogfontW(HDC(null_mut()), &lf, &mut f) };
            }
            self.1.set(f);
        }
        f
    }

    /// Pegangan font GDI (`HFONT`) sebagai bilangan, dipakai `WM_SETFONT`.
    /// Bentuknya sama dengan versi non-Windows supaya pemanggil tidak perlu `cfg`.
    pub fn handle(&self) -> usize {
        self.0 .0 as usize
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            let g = self.1.get();
            if !g.is_null() {
                GdipDeleteFont(g);
            }
            let _ = DeleteObject(self.0.into());
        }
    }
}

fn add_round(path: *mut GpPath, r: &RECT, radius: i32) {
    let d = (radius * 2).min(r.right - r.left).min(r.bottom - r.top);
    if d <= 0 {
        return;
    }
    unsafe {
        GdipStartPathFigure(path);
        GdipAddPathArcI(path, r.left, r.top, d, d, 180.0, 90.0);
        GdipAddPathArcI(path, r.right - d, r.top, d, d, 270.0, 90.0);
        GdipAddPathArcI(path, r.right - d, r.bottom - d, d, d, 0.0, 90.0);
        GdipAddPathArcI(path, r.left, r.bottom - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
    }
}

pub const LEFT: DRAW_TEXT_FORMAT = DT_LEFT;
pub const CENTER: DRAW_TEXT_FORMAT = DT_CENTER;
pub const RIGHT: DRAW_TEXT_FORMAT = DT_RIGHT;

pub struct Canvas {
    pub dc: HDC,
    g: *mut GpGraphics,
}

impl Canvas {
    pub fn new(dc: HDC) -> Self {
        let mut g = null_mut();
        unsafe {
            GdipCreateFromHDC(dc, &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        }
        Self { dc, g }
    }

    pub fn fill(&self, r: &RECT, rgb: u32) {
        unsafe {
            let b = CreateSolidBrush(cr(rgb));
            FillRect(self.dc, r, b);
            let _ = DeleteObject(b.into());
        }
    }

    /// Lapisan warna tembus pandang di atas satu area.
    pub fn shade(&self, r: &RECT, argb: u32) {
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(argb, &mut b);
            GdipFillRectangleI(self.g, b as _, r.left, r.top, r.right - r.left, r.bottom - r.top);
            GdipDeleteBrush(b as _);
        }
    }

    /// Glow radial persegi: cincin memakai RoundedRectangle (bukan elips), digambar rapat dan
    /// berangsur sehingga tidak tampak sebagai cincin terpisah.
    pub fn glowing(&self, r: &RECT, rgb: u32, a: f32) {
        let (cx, cy) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
        let (rx, ry) = ((r.right - r.left) as f32 / 2.0, (r.bottom - r.top) as f32 / 2.0);
        if rx < 2.0 || ry < 2.0 {
            return;
        }
        let steps = 48;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let k = (1.0 - t) * (1.0 - t);
            let al = ((a * k * 255.0 / steps as f32 * 1.6).clamp(0.0, 255.0)) as u32;
            if al == 0 {
                continue;
            }
            let (w, h) = ((rx * (1.0 - t)) as i32, (ry * (1.0 - t)) as i32);
            if w < 1 || h < 1 {
                continue;
            }
            let er = RECT { left: cx as i32 - w, top: cy as i32 - h, right: cx as i32 + w, bottom: cy as i32 + h };
            let rad = (w.min(h) as f32 * 0.62) as i32;
            self.round(&er, rad, al << 24 | rgb & 0xffffff);
        }
    }

    /// Kotak bersudut bulat; warna 0xAARRGGBB.
    pub fn round(&self, r: &RECT, radius: i32, argb: u32) {
        self.round2(r, radius, argb, argb);
    }

    /// Kotak bersudut bulat dengan gradasi warna dari kiri ke kanan.
    pub fn round2(&self, r: &RECT, radius: i32, argb: u32, argb2: u32) {
        self.shape(r, argb, argb2, |p| add_round(p, r, radius));
    }

    /// Bingkai bersudut bulat setebal `t`, digambar di dalam `r`.
    pub fn ring(&self, r: &RECT, radius: i32, t: i32, argb: u32, argb2: u32) {
        let inner = RECT { left: r.left + t, top: r.top + t, right: r.right - t, bottom: r.bottom - t };
        self.shape(r, argb, argb2, |p| {
            add_round(p, r, radius);
            add_round(p, &inner, radius - t);
        });
    }

    /// Tutup keempat sudut `r` dengan warna latar, supaya gambar di dalamnya tampak bersudut bulat.
    pub fn corners(&self, r: &RECT, radius: i32, argb: u32) {
        self.shape(r, argb, argb, |p| {
            unsafe { GdipAddPathRectangleI(p, r.left - 1, r.top - 1, r.right - r.left + 2, r.bottom - r.top + 2) };
            add_round(p, r, radius);
        });
    }

    /// Tutup sudut `r` (`radius` bulat) dengan warna `argb`, seperti `corners` tetapi bisa
    /// dijalankan pada area yang lebih tinggi dari `h`.
    #[allow(dead_code)]
    pub fn mask(&self, r: &RECT, radius: i32, argb: u32) {
        self.corners(r, radius, argb);
    }

    fn shape(&self, r: &RECT, argb: u32, argb2: u32, build: impl FnOnce(*mut GpPath)) {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let (mut brush, mut path): (*mut GpSolidFill, _) = (null_mut(), null_mut());
            if argb == argb2 {
                GdipCreateSolidFill(argb, &mut brush);
            } else {
                let gr = Rect { X: r.left - 1, Y: r.top - 1, Width: w + 2, Height: h + 2 };
                let mut grad = null_mut();
                GdipCreateLineBrushFromRectI(&gr, argb, argb2, LinearGradientModeHorizontal, WrapModeTileFlipXY, &mut grad);
                brush = grad as _;
            }
            GdipCreatePath(FillModeAlternate, &mut path);
            build(path);
            GdipFillPath(self.g, brush as _, path);
            GdipDeletePath(path);
            GdipDeleteBrush(brush as _);
        }
    }

    /// Garis patah-patah 2 segmen (chevron ">") bertitik pusat `x+dx, y` ; digambar dengan GDI+
    /// supaya ikon kecil tak bergantung pada glyph font.
    pub fn chevron(&self, x: f32, y: f32, h: f32, t: i32, argb: u32) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(argb, t.max(1) as f32, UnitPixel, &mut pen);
            GdipSetPenLineJoin(pen, LineJoinRound);
            let pts = [
                PointF { X: x, Y: y },
                PointF { X: x + h * 0.5, Y: y + h * 0.5 },
                PointF { X: x, Y: y + h },
            ];
            GdipDrawLines(self.g, pen, pts.as_ptr(), 3);
            GdipDeletePen(pen);
        }
    }

    /// Garis dari `path` selebar 1px, untuk busur dan lengkung yang tidak boleh memotong latar
    /// di luar `r` seperti `round`.
    #[allow(dead_code)]
    pub fn stroke_arc(&self, x: f32, y: f32, r: f32, a0: f32, argb: u32) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(argb, 1.0, UnitPixel, &mut pen);
            GdipDrawArc(self.g, pen, x, y, r * 2.0, r * 2.0, a0, 90.0);
            GdipDeletePen(pen);
        }
    }

    /// Busur setebal `t` di dalam `r`; sudut dalam derajat, 0 = kanan.
    pub fn arc(&self, r: &RECT, t: i32, argb: u32, start: f32, sweep: f32) {
        let i = t / 2;
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(argb, t.max(1) as f32, UnitPixel, &mut pen);
            if sweep < 360.0 {
                GdipSetPenStartCap(pen, LineCapRound);
                GdipSetPenEndCap(pen, LineCapRound);
            }
            GdipDrawArcI(self.g, pen, r.left + i, r.top + i, r.right - r.left - t, r.bottom - r.top - t, start, sweep);
            GdipDeletePen(pen);
        }
    }

    /// Titik-titik busur (derajat, 0 = kanan, kelipatan searah jarum jam di layar).

    #[allow(dead_code)]
    fn line(&self, pts: &[PointF], t: f32, argb: u32) {
        if pts.len() < 2 {
            return;
        }
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(argb, t.max(0.5) as f32, UnitPixel, &mut pen);
            GdipDrawLines(self.g, pen, pts.as_ptr(), pts.len() as i32);
            GdipDeletePen(pen);
        }
    }
    #[allow(dead_code)]
    fn join(&self, pts: Vec<PointF>, argb: u32) {
        if pts.len() < 2 {
            return;
        }
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(argb, 1.1, UnitPixel, &mut pen);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawLines(self.g, pen, pts.as_ptr(), pts.len() as i32);
            GdipDeletePen(pen);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe { GdipDeleteGraphics(self.g) };
    }
}
