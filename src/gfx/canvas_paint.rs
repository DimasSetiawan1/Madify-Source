//! Penggambaran khusus Canvas: tombol jendela, logo, gambar, teks, dan garis tepi.
use super::*;

impl Canvas {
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
    /// Siluet tab aktif + panel konten sebagai SATU path (bubble). `r` = persegi tab aktif
    /// (atas di `r.top`, bawah menyentuh `f.top`); `f` = kotak panel konten; `rad` = radius
    /// sudut atas tab; `sec` = radius lengkung terbalik di kedua sisi tab; `pr` = radius sudut
    /// panel. `fill` = isi bubble; `border` = garis 1px mengelilingi seluruh path (0 = tanpa
    /// garis). Titik masuk path: tepi atas panel kiri, naik ke sisi kiri tab, memutar tab,
    /// turun lagi, lalu mengelilingi panel sampai bawah dan kembali.
    pub fn bubble(&self, r: &RECT, f: &RECT, rad: i32, sec: i32, pr: i32, fill: u32, border: u32) {
        if f.right <= f.left || f.bottom <= f.top {
            return;
        }
        let build = |p: *mut GpPath| unsafe {
            let (xl, xr) = (r.left as f32, r.right as f32);
            let (yt, _yb) = (r.top as f32, r.bottom as f32);
            let (fl, fr, ft, fb) = (f.left as f32, f.right as f32, f.top as f32, f.bottom as f32);
            let a = rad.max(0) as f32;
            let c = sec.max(0) as f32;
            let q = pr.max(0) as f32;
            GdipStartPathFigure(p);
            // tepi atas panel, dari kiri ke bawah sisi kiri tab (lengkung terbalik)
            GdipAddPathLine(p, fl + q, ft, xl - c, ft);
            GdipAddPathArc(p, xl - c, ft - c * 2.0, c * 2.0, c * 2.0, 90.0, 90.0);
            // sisi kiri tab naik ke sudut atas
            GdipAddPathLine(p, xl, ft - c, xl, yt + a);
            GdipAddPathArc(p, xl, yt, a * 2.0, a * 2.0, 180.0, 90.0);
            GdipAddPathLine(p, xl + a, yt, xr - a, yt);
            GdipAddPathArc(p, xr - a * 2.0, yt, a * 2.0, a * 2.0, 270.0, 90.0);
            // sisi kanan tab turun lalu lengkung terbalik ke tepi atas panel
            GdipAddPathLine(p, xr, yt + a, xr, ft - c);
            GdipAddPathArc(p, xr, ft - c * 2.0, c * 2.0, c * 2.0, 180.0, 90.0);
            GdipAddPathLine(p, xr + c, ft, fr - q, ft);
            // sudut kanan atas panel, sisi kanan, bawah, sisi kiri, lalu tutup ke awal
            GdipAddPathArc(p, fr - q * 2.0, ft, q * 2.0, q * 2.0, 270.0, 90.0);
            GdipAddPathLine(p, fr, ft + q, fr, fb - q);
            GdipAddPathArc(p, fr - q * 2.0, fb - q * 2.0, q * 2.0, q * 2.0, 0.0, 90.0);
            GdipAddPathLine(p, fr - q, fb, fl + q, fb);
            GdipAddPathArc(p, fl, fb - q * 2.0, q * 2.0, q * 2.0, 90.0, 90.0);
            GdipAddPathLine(p, fl, fb - q, fl, ft + q);
            GdipAddPathArc(p, fl, ft, q * 2.0, q * 2.0, 180.0, 90.0);
            GdipClosePathFigure(p);
        };
        if fill != 0 {
            self.shape(&RECT { left: r.left, top: r.top, right: r.right, bottom: f.bottom }, fill, fill, |p| build(p));
        }
        if border != 0 {
            let mut path: *mut GpPath = null_mut();
            unsafe {
                GdipCreatePath(FillModeAlternate, &mut path);
                build(path);
                let mut pen = null_mut();
                GdipCreatePen1(border, 1.0, UnitPixel, &mut pen);
                GdipSetPenLineJoin(pen, LineJoinRound);
                GdipDrawPath(self.g, pen, path);
                GdipDeletePen(pen);
                GdipDeletePath(path);
            }
        }
    }

    /// Garis tepi 1px di bagian bawah `r` yang kedua ujungnya melengkung ke atas (`radius`).
    #[allow(dead_code)]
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

