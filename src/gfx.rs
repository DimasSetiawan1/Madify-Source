//! Pembungkus tipis GDI/GDI+ untuk menggambar antarmuka tanpa HTML.
use std::cell::Cell;
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::System::Com::IStream;

pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn hit(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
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
    /// Lapisan warna tembus pandang di atas satu area (lewat kanvas sementara).
    pub fn shade(&self, r: &RECT, argb: u32) {
        Canvas::new(self.dc).shade(r, argb);
    }
    /// Tutup sudut `r` (`radius` bulat) dengan warna latar (lewat kanvas sementara).
    pub fn mask(&self, r: &RECT, radius: i32, argb: u32) {
        Canvas::new(self.dc).mask(r, radius, argb);
    }
    /// Garis tepi bawah `r` dengan ujung melengkung (lewat kanvas sementara).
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

impl TextGp {
    /// Font dari nama keluarga dan tinggi em (px).
    pub fn new(face: windows::core::PCWSTR, px: f32, bold: bool) -> Self {
        let mut f = null_mut();
        unsafe {
            let mut fam: *mut GpFontFamily = null_mut();
            if GdipCreateFontFamilyFromName(face, null_mut(), &mut fam).0 == 0 {
                let style = if bold { FontStyleBold.0 } else { FontStyleRegular.0 };
                GdipCreateFont(fam, px, style, UnitPixel, &mut f);
                GdipDeleteFontFamily(fam);
            }
        }
        Self(f)
    }

    /// Nama keluarga yang tersedia di sistem (mis. "Segoe UI" atau "Segoe UI Semibold").
    pub fn exists(face: windows::core::PCWSTR) -> bool {
        unsafe {
            let mut fam: *mut GpFontFamily = null_mut();
            let st = GdipCreateFontFamilyFromName(face, null_mut(), &mut fam);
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

    /// Garis dari `path` selebar 1px, untuk busur dan lengkung yang tidak boleh memotong latar
    /// di luar `r` seperti `round`.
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
    /// Gambar tombol jendela bergaya Windows: garis tipis, hover abu-abu, tutup merah.
    pub fn winglyph(&self, r: &RECT, glyph: u32, hover: f32, fg: u32, hover_bg: u32, radius: i32) {
        use crate::gfx_tokens::WinGlyph;
        let g = match glyph {
            1 => WinGlyph::Min,
            2 => WinGlyph::Max,
            3 => WinGlyph::Restore,
            _ => WinGlyph::Close,
        };
        // `fg` boleh warna RGB (tanpa byte alfa); GDI+ butuh ARGB jadi tambahkan alfa penuh.
        let solid = |c: u32| 0xff00_0000 | c;
        let mix = |a: u32, b: u32, t: f32| {
            let f = |sh: u32| ((a >> sh & 255) as f32 + ((b >> sh & 255) as f32 - (a >> sh & 255) as f32) * t.clamp(0.0, 1.0)) as u32;
            f(16) << 16 | f(8) << 8 | f(0)
        };
        if hover > 0.0 {
            let bg = if g == WinGlyph::Close { 0xe0263c } else { hover_bg };
            self.round(r, radius, ((hover * 255.0) as u32) << 24 | mix(hover_bg, bg, hover));
        }
        let (cx, cy) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
        let color = solid(if g == WinGlyph::Close { mix(fg, 0xffffff, hover) } else { fg });
        let d = (r.bottom - r.top) as f32 * 0.16;
        match g {
            WinGlyph::Min => {
                self.line(&[PointF { X: cx - d, Y: cy }, PointF { X: cx + d, Y: cy }], 1.0, color);
            }
            WinGlyph::Max => {
                self.line(&[PointF { X: cx - d, Y: cy - d }, PointF { X: cx + d, Y: cy - d }, PointF { X: cx + d, Y: cy + d }, PointF { X: cx - d, Y: cy + d }, PointF { X: cx - d, Y: cy - d }], 1.0, color);
            }
            WinGlyph::Restore => {
                // dua kotak bertumpuk: kotak belakang (kiri atas) dan kotak depan (kanan bawah)
                let (o, q) = (d * 0.5, d);
                self.line(&[PointF { X: cx - q + o, Y: cy - q }, PointF { X: cx + q, Y: cy - q }, PointF { X: cx + q, Y: cy + q - o }], 1.0, color);
                self.line(&[PointF { X: cx - q + o, Y: cy - q + o }, PointF { X: cx - q + o, Y: cy + q }, PointF { X: cx + q, Y: cy + q }, PointF { X: cx + q, Y: cy - q + o }, PointF { X: cx - q + o, Y: cy - q + o }], 1.0, color);
            }
            WinGlyph::Close => {
                self.line(&[PointF { X: cx - d, Y: cy - d }, PointF { X: cx + d, Y: cy + d }], 1.0, color);
                self.line(&[PointF { X: cx + d, Y: cy - d }, PointF { X: cx - d, Y: cy + d }], 1.0, color);
            }
        }
    }
    /// Logo Madify: huruf M dari dua lidah api, digambar sebagai vektor.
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
        for (pts, top, bottom, a, b) in [(L, 16.0, 96.0, 0xffff_7a2f, 0xffa3_125e), (R, 3.0, 96.0, 0xffff_d84a, 0xffff_4b2b)] {
            let p: Vec<PointF> = pts.chunks(2).map(|c| PointF { X: x as f32 + c[0] * k, Y: y as f32 + c[1] * k }).collect();
            let (p1, p2) = (PointF { X: 0.0, Y: y as f32 + top * k - 1.0 }, PointF { X: 0.0, Y: y as f32 + bottom * k + 1.0 });
            unsafe {
                let (mut path, mut brush) = (null_mut(), null_mut());
                GdipCreatePath(FillModeAlternate, &mut path);
                GdipAddPathBeziers(path, p.as_ptr(), p.len() as i32);
                GdipClosePathFigure(path);
                GdipCreateLineBrush(&p1, &p2, a, b, WrapModeTileFlipXY, &mut brush);
                GdipFillPath(self.g, brush as _, path);
                GdipDeleteBrush(brush as _);
                GdipDeletePath(path);
            }
        }
    }

    pub fn image(&self, img: &Image, r: &RECT) {
        unsafe {
            GdipDrawImageRectI(self.g, img.0 as _, r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }

    /// Gambar yang dipotong menjadi bersudut bulat.
    pub fn image_round(&self, img: &Image, r: &RECT, radius: i32) {
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            add_round(p, r, radius);
            GdipSetClipPath(self.g, p, CombineModeReplace);
            self.image(img, r);
            GdipResetClip(self.g);
            GdipDeletePath(p);
        }
    }

    /// Gambar memenuhi area tanpa mengubah rasio (seperti "cover").
    pub fn cover(&self, img: &Image, w: i32, h: i32) {
        let (iw, ih) = img.size();
        let k = (w as f64 / iw as f64).max(h as f64 / ih as f64);
        let (dw, dh) = ((iw as f64 * k).ceil() as i32, (ih as f64 * k).ceil() as i32);
        self.image(img, &rect((w - dw) / 2, (h - dh) / 2, dw, dh));
    }

    pub fn text(&self, s: &str, r: &RECT, font: &Font, rgb: u32, align: DRAW_TEXT_FORMAT) {
        let mut buf: Vec<u16> = s.encode_utf16().take(400).collect();
        if buf.is_empty() {
            return;
        }
        let mut r = *r;
        unsafe {
            SelectObject(self.dc, font.0.into());
            SetBkMode(self.dc, TRANSPARENT);
            SetTextColor(self.dc, cr(rgb));
            DrawTextW(self.dc, &mut buf, &mut r, align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
    }

    /// Font GDI+ untuk menggambar teks di dalam bidang (tab aktif).
    fn fmt() -> *mut GpStringFormat {
        static FMT: OnceLock<usize> = OnceLock::new();
        unsafe {
            *FMT.get_or_init(|| {
                let mut f: *mut GpStringFormat = null_mut();
                GdipCreateStringFormat(0, 0x0409, &mut f);
                GdipSetStringFormatTrimming(f, StringTrimmingEllipsisCharacter);
                GdipSetStringFormatFlags(f, StringFormatFlagsNoWrap.0 | StringFormatFlagsLineLimit.0);
                f as usize
            }) as *mut _
        }
    }

    /// Bidang `r` diisi `fill` (atau gradasi `fill`..`fill2`) lalu ditimpa teks `s` warna `fg`.
    /// Dipakai untuk tab aktif supaya latar dan teksnya ikut bentuk bidang yang sama.
    /// `fill == 0` berarti hanya teks: latar di belakangnya (bentuk tab + kaki) dibiarkan.
    pub fn shape_text(&self, r: &RECT, fill: u32, fill2: u32, s: &str, fg: u32, font: &TextGp) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        let layout = RectF { X: r.left as f32, Y: r.top as f32, Width: (r.right - r.left) as f32, Height: (r.bottom - r.top) as f32 };
        unsafe {
            GdipSetClipRectI(self.g, r.left, r.top, r.right - r.left, r.bottom - r.top, CombineModeReplace);
            if fill != 0 {
                let mut b: *mut GpSolidFill = null_mut();
                if fill == fill2 {
                    GdipCreateSolidFill(fill, &mut b);
                } else {
                    let gr = Rect { X: r.left - 1, Y: r.top - 1, Width: r.right - r.left + 2, Height: r.bottom - r.top + 2 };
                    let mut g = null_mut();
                    GdipCreateLineBrushFromRectI(&gr, fill, fill2, LinearGradientModeHorizontal, WrapModeTileFlipXY, &mut g);
                    b = g as _;
                }
                GdipFillRectangleI(self.g, b as _, r.left, r.top, r.right - r.left, r.bottom - r.top);
                GdipDeleteBrush(b as _);
            }
            if !s.is_empty() && !font.0.is_null() {
                let mut t: *mut GpSolidFill = null_mut();
                GdipCreateSolidFill(0xff00_0000 | (fg & 0xffffff), &mut t);
                GdipSetTextRenderingHint(self.g, TextRenderingHintClearTypeGridFit);
                let f = Self::fmt();
                GdipSetStringFormatLineAlign(f, StringAlignmentCenter);
                let wide: Vec<u16> = s.encode_utf16().collect();
                GdipDrawString(self.g, windows::core::PCWSTR(wide.as_ptr()), wide.len() as i32, font.0, &layout, f, t as *const _);
                GdipDeleteBrush(t as _);
            }
            GdipResetClip(self.g);
        }
    }

    /// Teks beberapa baris.
    pub fn para(&self, s: &str, r: &RECT, font: &Font, rgb: u32) {
        let mut buf: Vec<u16> = s.encode_utf16().take(1000).collect();
        let mut r = *r;
        unsafe {
            SelectObject(self.dc, font.0.into());
            SetBkMode(self.dc, TRANSPARENT);
            SetTextColor(self.dc, cr(rgb));
            DrawTextW(self.dc, &mut buf, &mut r, DT_WORDBREAK | DT_NOPREFIX);
        }
    }

    pub fn para_height(&self, s: &str, w: i32, font: &Font) -> i32 {
        let mut buf: Vec<u16> = s.encode_utf16().take(1000).collect();
        let mut r = rect(0, 0, w, 0);
        unsafe {
            SelectObject(self.dc, font.0.into());
            DrawTextW(self.dc, &mut buf, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
        }
        r.bottom
    }

    pub fn text_width(&self, s: &str, font: &Font) -> i32 {
        let mut buf: Vec<u16> = s.encode_utf16().take(200).collect();
        if buf.is_empty() {
            return 0;
        }
        let mut r = RECT::default();
        unsafe {
            SelectObject(self.dc, font.0.into());
            DrawTextW(self.dc, &mut buf, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        }
        r.right
    }
    /// Bentuk tab aktif yang menyatu dengan bingkai konten: kotak tab bersudut bulat `rad` di
    /// atas, turun sampai `bot` (tepi bawah tab), lalu di bawah garis atas bingkai (`gate_y`)
    /// melebar lewat dua kaki cekung selebar `w` yang mendarat di garis itu. `gap` = jarak
    /// tambahan kaki di luar sisi tab, `h` = tinggi kaki (termasuk 1px garis), `argb` = isi.
    /// Satu path supaya tepinya anti-ali dan mulus.
    pub fn seam(&self, r: &RECT, rad: i32, gate_y: i32, w: i32, gap: i32, h: i32, argb: u32) {
        if r.right <= r.left || h <= 0 || w <= 0 {
            return;
        }
        let (xl, xr) = (r.left as f32, r.right as f32);
        let rf = rad.max(0) as f32;
        let (top, bot) = (r.top as f32, r.bottom as f32);
        let hh = (h - 1).max(0) as f32;
        let (wf, gf, y) = (w as f32, gap as f32, gate_y as f32);
        let boxr = RECT { left: r.left - gap - w, top: r.top, right: r.right + gap + w, bottom: r.bottom + 1 };
        self.shape(&boxr, argb, argb, move |p| unsafe {
            GdipStartPathFigure(p);
            // sisi kiri tab, dari sudut atas kiri turun sampai ujung kaki kiri di `y - hh`
            GdipAddPathArc(p, xl, top, rf * 2.0, rf * 2.0, 180.0, 90.0);
            GdipAddPathLine(p, xl, top + rf, xl, y - hh);
            // kaki kiri: cekung, dari sisi tab di `y - hh` melebar ke kiri sampai `y`
            GdipAddPathArc(p, xl - gf - wf, y - hh * 2.0, wf * 2.0, hh * 2.0, 270.0, 90.0);
            // telapak kiri: 1px di bawah garis bingkai, lalu naik ke sisi tab
            GdipAddPathLine(p, xl - gf - wf, y, xl - gf, y);
            // sisi kiri bawah tab: dari `(xl - gf, y)` masuk ke `xl` di `y`
            GdipAddPathLine(p, xl - gf, y, xl, y);
            GdipAddPathLine(p, xl, y, xl, bot);
            GdipAddPathLine(p, xl, bot, xr, bot);
            GdipAddPathLine(p, xr, bot, xr, y);
            // sisi kanan: kebalikan sisi kiri
            GdipAddPathLine(p, xr, y, xr + gf, y);
            GdipAddPathLine(p, xr + gf, y, xr + gf + wf, y);
            GdipAddPathArc(p, xr + gf - wf, y - hh * 2.0, wf * 2.0, hh * 2.0, 180.0, 90.0);
            GdipAddPathLine(p, xr, y - hh, xr, top + rf);
            // sudut atas kanan tab, lalu tutup ke sudut atas kiri
            GdipAddPathArc(p, xr - rf * 2.0, top, rf * 2.0, rf * 2.0, 270.0, 90.0);
            GdipClosePathFigure(p);
        });
    }
    /// Garis tepi 1px di bagian bawah `r` yang kedua ujungnya melengkung ke atas (`radius`).
    pub fn border_bottom(&self, r: &RECT, radius: i32, argb: u32) {
        let r0 = radius.max(0) as f32;
        let (l, rt) = (r.left as f32 + r0, r.right as f32 - r0);
        let (ym, yb) = (r.top as f32 - r0, r.bottom as f32 - r0);
        let mut pts = vec![PointF { X: l - r0, Y: ym }];
        for i in (0..=6).rev() {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
            pts.push(PointF { X: l - r0 * a.sin(), Y: yb + r0 * a.cos() });
        }
        pts.push(PointF { X: l, Y: r.bottom as f32 });
        pts.push(PointF { X: rt, Y: r.bottom as f32 });
        for i in 0..=6 {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
            pts.push(PointF { X: rt + r0 * a.sin(), Y: yb + r0 * a.cos() });
        }
        pts.push(PointF { X: rt + r0, Y: ym });
        self.join(pts, argb);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe { GdipDeleteGraphics(self.g) };
    }
}
