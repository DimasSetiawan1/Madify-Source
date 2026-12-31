use super::*;

#[derive(Clone, Copy)]
pub(crate) struct Colors {
    /// Bilah tab di luar bingkai konten.
    pub(crate) bar: u32,
    /// Bingkai konten: toolbar, halaman internal, dan latar tab aktif.
    pub(crate) content: u32,
    pub(crate) field: u32,
    pub(crate) text: u32,
    pub(crate) dim: u32,
    pub(crate) hover: u32,
    pub(crate) page: u32,
    pub(crate) line: u32,
    pub(crate) press: u32,
    pub(crate) faint: u32,
    /// Teks tersier: label grup, waktu, placeholder.
    pub(crate) tertiary: u32,
    /// Garis keliling bubble (tab aktif + panel).
    pub(crate) border: u32,
    /// Permukaan terangkat: kartu, popup, menu.
    pub(crate) raised: u32,
    /// Sorot di atas permukaan terangkat.
    pub(crate) hover_raised: u32,
    /// Tab aktif.
    pub(crate) selected: u32,
    /// Garis tepi kartu, popup, input.
    pub(crate) line_strong: u32,
    /// Aksen biru untuk aksi dan status aktif.
    pub(crate) accent: u32,
    /// Tombol utama, teks putih di atasnya.
    pub(crate) accent_button: u32,
    pub(crate) success: u32,
    pub(crate) warning: u32,
    pub(crate) danger: u32,
    /// Aksen mode Privat.
    pub(crate) private_accent: u32,
    /// Teks di atas warna aksen penuh.
    pub(crate) on_accent: u32,
}

/// Warna antarmuka untuk satu mode. Semua nilai berasal dari token di `ui/tokens.rs`,
/// sehingga warna aksen (dari tema) tetap dipakai untuk sorotan dan pilihan.
pub(crate) fn colors(_theme: usize, dark: bool) -> Colors {
    let p = if dark { crate::gfx_tokens::DARK } else { crate::gfx_tokens::LIGHT };
    Colors {
        bar: p.frame,
        content: p.content,
        field: p.field,
        text: p.text,
        dim: p.dim,
        hover: p.hover,
        page: p.page,
        line: p.line,
        press: p.press,
        faint: p.faint,
        tertiary: p.tertiary,
        border: p.border,
        raised: p.raised,
        hover_raised: p.hover_raised,
        selected: p.selected,
        line_strong: p.line_strong,
        accent: p.accent,
        accent_button: p.accent_button,
        success: p.success,
        warning: p.warning,
        danger: p.danger,
        private_accent: p.private_accent,
        on_accent: p.on_accent,
    }
}
/// Tinggi kartu pemberitahuan di bawah toolbar.
pub(crate) const NOTICE: i32 = 66;

pub(crate) struct Fonts { pub(crate) ui: Font, pub(crate) semi: Font, pub(crate) title: Font, pub(crate) hello: Font, pub(crate) big: Font, pub(crate) bold: Font, pub(crate) small: Font, pub(crate) icon: Font, pub(crate) head: Font, pub(crate) tiny: Font, pub(crate) tab: TextGp }

impl Fonts {
    pub(crate) fn new(d: i32) -> Self {
        let s = |v: i32| v * d / 96;
        // Tab aktif digambar dengan GDI+ supaya latar dan teksnya ikut bentuk lengkung.
        // Nama keluarga font dikirim sebagai &str; konversi ke wide-string ada di backend.
        let semibold = "Segoe UI Semibold";
        let bold = TextGp::exists(semibold);
        // Segoe UI Variable Text ada di Windows 11; di Windows 10 jatuh ke Segoe UI.
        let variable = "Segoe UI Variable Text";
        let has_variable = TextGp::exists(variable);
        let face = if has_variable { variable } else if bold { semibold } else { "Segoe UI" };
        Self {
            ui: Font::new(s(14), 400, false),
            semi: Font::new(s(14), 400, false),
            title: Font::new(s(18), 400, false),
            hello: Font::new(s(42), 300, false),
            big: Font::new(s(30), 400, true),
            bold: Font::new(s(14), 400, false),
            small: Font::new(s(12), 400, false),
            icon: Font::new(s(14), 400, true),
            tiny: Font::new(s(10), 400, true),
            head: Font::new(s(26), 350, false),
            tab: TextGp::new(face, s(14) as f32, !bold),
        }
    }
}

impl App {
    pub(crate) fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }
    pub(crate) fn col(&self) -> Colors {
        colors(self.set.accent, self.dark)
    }
    /// Pasang tema gelap/terang sesuai pengaturan atau Windows.
    pub(crate) fn apply_mode(&mut self) {
        self.dark = match self.set.mode {
            1 => true,
            2 => false,
            _ => crate::system_dark(),
        };
        self.accent = ui::accent_of(self.dark, self.set.accent);
        unsafe {
            let brush = CreateSolidBrush(cr(self.col().field));
            let old = std::mem::replace(&mut self.edit_brush, brush);
            EDIT_COLORS.set((cr(self.col().text), cr(self.col().field), self.edit_brush));
            let _ = DeleteObject(old.into());
            engine::LOOK.set((self.dark, self.col().page));
            for v in self.tabs.iter().filter_map(|t| t.view.as_ref()) {
                v.scheme();
            }
            crate::frame_mode(self.hwnd, self.dark, self.col().bar);
            let _ = SetWindowTheme(self.edit, if self.dark { w!("DarkMode_Explorer") } else { w!("Explorer") }, None);
            let _ = InvalidateRect(Some(self.edit), None, true);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub(crate) fn set_edit_font(&self) {
        unsafe {
            SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(self.fonts.bold.0 .0 as usize)), Some(LPARAM(1)));
        }
    }

    pub(crate) fn full(&self) -> bool {
        self.page_full || self.user_full
    }
    /// Toolbar disembunyikan: layar penuh tanpa intipan, atau sedang di sambutan.
    pub(crate) fn bar_hidden(&self) -> bool {
        self.intro.is_some() || self.full() && !self.peek
    }
    pub(crate) fn chrome_h(&self) -> i32 {
        if self.bar_hidden() {
            0
        } else {
            // Bilah tab, lalu bingkai konten: garis tepi, toolbar, garis tepi, bar bookmark.
            self.s(TAB_H + EDGE * 2 + TOOL_H + EDGE) + self.book_h() + if self.update.news.is_some() { self.s(NOTICE) } else { 0 }
        }
    }

    /// Lebar bar tab samping. Di jendela sempit hanya ikonnya.
    pub(crate) fn side_w(&self, w: i32) -> i32 {
        match self.set.side_tabs && !self.bar_hidden() {
            false => 0,
            true if w < self.s(760) => self.s(60),
            true => self.s(224),
        }
    }

    /// Masuk atau keluar layar penuh. Fokus dipindah dari kotak alamat yang ikut tersembunyi,
    /// supaya F11 dan Esc tetap terbaca.
    pub(crate) fn set_full(&mut self, on: bool) {
        self.user_full = on;
        self.peek = false;
        self.sync();
        match (&self.tabs[self.active].view, self.tabs[self.active].page) {
            (Some(v), Page::Web) => v.focus(),
            _ => {
                let _ = unsafe { SetFocus(Some(self.hwnd)) };
            }
        }
    }

    /// Kursor sedang di atas bar tab samping.
    pub(crate) fn over_side(&self) -> bool {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(self.hwnd, &mut p);
        }
        p.x >= 0 && p.x < self.content.left && p.y >= self.content.top
    }

    /// Area halaman di dalam bingkai konten, mulai di bawah chrome.
    pub(crate) fn page_panel(&self, f: &RECT, top: i32) -> RECT {
        let inset = self.s(EDGE + GAP);
        RECT {
            left: f.left + inset,
            top: (top + self.s(GAP)).max(f.top + inset),
            right: f.right - inset,
            bottom: f.bottom - inset,
        }
    }

    /// Panel halaman internal untuk digambar: sepanjang bingkai konten, tanpa napas `GAP`
    /// (halaman sendiri yang menyisakan ruang di dalamnya), supaya isi panel sampai ke garis bubble.
    pub(crate) fn page_fill(&self, f: &RECT, top: i32) -> RECT {
        RECT { left: f.left, top: f.top.max(top), right: f.right, bottom: f.bottom }
    }

    pub(crate) fn sync(&mut self) {
        self.apply_fullscreen();
        FULL.set(self.user_full);
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        let top = self.chrome_h();
        let side = self.side_w(r.right);
        let content = rect(side, top, r.right - side, (r.bottom - top).max(0));
        // Area WebView2: di dalam bingkai konten (`frame_box`), di bawah toolbar dan bar bookmark,
        // mengisi panel sampai garis bubble (`page_fill`) supaya tidak ada celah di antara tepi
        // halaman dan border bubble. Sisi atasnya mulai persis di bawah chrome (`chrome_h`)
        // supaya toolbar tidak tertutup WebView2 — chrome digambar di atas bitmap setinggi penuh.
        let f = self.frame_box(r.right, r.bottom);
        let web_area = self.page_fill(&f, top);
        let resized = web_area != self.web || content != self.content && !self.minimized;
        if resized {
            self.content = content;
            self.panel = web_area;
            self.web = web_area;
        }
        let (active, min, intro) = (self.active, self.minimized, self.intro.is_some());
        for (i, t) in self.tabs.iter_mut().enumerate() {
            let on = i == active && t.page == Page::Web && !min && !intro && t.err.is_none();
            let Some(v) = &mut t.view else { continue };
            if on && (resized || !t.shown) {
                v.bounds(web_area);
            }
            if on != t.shown {
                v.show(on);
                t.shown = on;
                t.seen = Instant::now();
            }
        }
        let home = self.tabs[active].page == Page::Home;
        let o = if home { self.home_pill() } else { self.omni_rect(r.right) };
        let h = self.s(19);
        let (x, w) = if home {
            // Kotak ketik alamat di beranda duduk di pil tengah, bukan di pil omni toolbar.
            (o.left + self.s(22), o.right - o.left - self.s(84))
        } else {
            (o.left + self.s(30), o.right - o.left - self.s(38) - self.offer_w)
        };
        // Di beranda kotak alamat tidak punya latar sendiri: pilnya digambar `paint_home`,
        // teks dan kursor EDIT digambar di atasnya (lihat `WM_CTLCOLOREDIT`).
        EDIT_CLEAR.set(home);
        // Kotak alamat hanya tampil (dan berisi URL) saat pengguna mengeditnya: saat fokus
        // atau baru mengetik. Di luar itu pil alamat digambar sendiri oleh `paint_chrome`
        // (di Home: pil tengah oleh `paint_home`).
        unsafe {
            let _ = SetWindowPos(self.edit, None, x, o.top + (o.bottom - o.top - h) / 2, w.max(0), h, SWP_NOZORDER | SWP_NOACTIVATE);
            let editing = self.typed || GetFocus() == self.edit;
            let want = crate::app::edit_want(editing, self.bar_hidden(), self.set.side_tabs);
            if IsWindowVisible(self.edit).as_bool() != want && !min {
                let _ = ShowWindow(self.edit, if want { SW_SHOWNA } else { SW_HIDE });
            }
        }
        let t = &self.tabs[active];
        let now = (t.id, t.address().to_string());
        // Saat pengguna mengedit, teks kotak alamat miliknya; jangan ditimpa URL tab.
        let editing = self.typed || unsafe { GetFocus() } == self.edit;
        if !editing && now != self.shown_url {
            self.set_edit(&now.1);
            self.shown_url = now;
        }
        let title = format!("{} - Madify{}", self.tabs[active].label(), if self.private { " (Privat)" } else { "" });
        unsafe {
            let mut buf = [0u16; 512];
            let n = GetWindowTextW(self.hwnd, &mut buf) as usize;
            let new: Vec<u16> = title.encode_utf16().take(500).collect();
            if buf[..n] != new[..] {
                let _ = SetWindowTextW(self.hwnd, &HSTRING::from_wide(&new));
            }
        }
    }

    pub(crate) fn apply_fullscreen(&mut self) {
        unsafe {
            if self.full() && self.windowed.is_none() {
                let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
                let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut wp);
                self.windowed = Some((style, wp));
                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as isize));
                let m = mi.rcMonitor;
                let _ = SetWindowPos(self.hwnd, None, m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_NOZORDER | SWP_FRAMECHANGED);
            } else if !self.full() {
                if let Some((style, wp)) = self.windowed.take() {
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                    let _ = SetWindowPlacement(self.hwnd, &wp);
                    let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
                }
            }
        }
    }

    pub(crate) fn on_size(&mut self, min: bool) -> bool {
        self.minimized = min;
        self.cur().seen = Instant::now();
        self.hide_suggest();
        true
    }

    pub(crate) fn on_moved(&mut self) -> bool {
        self.hide_suggest();
        if let Some(v) = &self.cur().view {
            v.moved();
        }
        false
    }

    pub(crate) fn on_dpi(&mut self, d: u32) -> bool {
        self.dpi = d as i32;
        self.fonts = Fonts::new(self.dpi);
        self.set_edit_font();
        true
    }

    pub(crate) fn on_focus(&mut self) -> bool {
        // Pengguna mungkin baru kembali dari pengaturan Windows.
        self.is_default = crate::shell::is_default();
        if self.cur().page == Page::Web && !self.minimized {
            if let Some(v) = &self.cur().view {
                v.focus();
            }
        }
        false
    }

    pub(crate) fn on_scene_ready(&mut self) -> bool {
        if let Some((key, w, h, px)) = self.painting.take().and_then(|r| r.try_recv().ok()) {
            let dc = unsafe { GetDC(Some(self.hwnd)) };
            self.wall = Some((key, Surface::from_pixels(dc, &px, w, h)));
            unsafe { ReleaseDC(Some(self.hwnd), dc) };
        }
        true
    }

    pub(crate) fn on_peek(&mut self) -> bool {
        let mut p = POINT::default();
        let mut r = RECT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(self.hwnd, &mut p);
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let typing = unsafe { GetFocus() } == self.edit;
        let inside = p.x >= 0 && p.x < r.right;
        let want = inside && p.y >= 0 && (p.y <= 1 || self.peek && p.y < self.chrome_h() + self.s(24))
            || self.peek && (typing || self.pop.is_some());
        let changed = want != self.peek;
        self.peek = want;
        changed
    }

    pub(crate) fn on_theme(&mut self) -> bool {
        let paint = self.set.mode == 0 && crate::system_dark() != self.dark;
        if paint {
            self.apply_mode();
        }
        paint
    }
}
