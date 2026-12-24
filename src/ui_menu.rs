//! Menu utama, menu konteks, dialog, dan daftar saran alamat.
use super::*;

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
                c.round(
                    &rect(self.s(4), y + self.s(2), r.right - self.s(8), h - self.s(4)),
                    self.s(8),
                    op(k.hover),
                );
                c.round(
                    &rect(0, y + self.s(4), self.s(4), h - self.s(8)),
                    self.s(2),
                    k.text,
                );
            }
            self.badge(
                &c,
                &b.url,
                &b.title,
                self.s(12),
                y + self.s(12),
                self.s(16),
                self.icons.get(host_of(&b.url)),
            );
            let x = self.s(38);
            let w = r.right - x - self.s(10);
            let title = if b.title.is_empty() { &b.url } else { &b.title };
            let host = host_of(&b.url);
            let host_w = c.text_width(host, &self.fonts.ui).min(w / 2);
            let gap = self.s(12);
            let host_x = x + w - host_w;
            let title_right = (host_x - gap - self.s(8)).max(x);
            let mut title_rect = rect(x, y, title_right - x, h);
            let mut title_text: Vec<u16> = title.encode_utf16().collect();
            unsafe {
                DrawTextW(
                    c.dc,
                    &mut title_text,
                    &mut title_rect,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }
            let dash_x = title_right + self.s(4);
            c.text(
                "-",
                &rect(dash_x, y, self.s(8), h),
                &self.fonts.ui,
                k.dim,
                LEFT,
            );
            c.text(
                host,
                &rect(host_x, y, host_w, h),
                &self.fonts.ui,
                k.text,
                LEFT,
            );
        }
        buf.copy_to(dc, 0, 0);
    }

    // ---- menu dan dialog ----

    /// Ubah permintaan menu/dialog menjadi jendela buatan sendiri; sisanya dikembalikan ke antrean.
    pub(in super::super) fn flush_modals(&mut self) {
        for m in std::mem::take(&mut self.modals) {
            let item = |glyph, text: &str, key, ev| Item {
                look: Look::Row,
                glyph,
                text: tr(text).into(),
                key,
                on: false,
                ev,
            };
            let cmd = |glyph, text: &str, key, c| Item {
                look: Look::Row,
                glyph,
                text: tr(text).into(),
                key,
                on: false,
                ev: Some(Ev::Cmd(c)),
            };
            let sep = || Item {
                look: Look::Row,
                glyph: "",
                text: String::new(),
                key: "",
                on: false,
                ev: None,
            };
            match m {
                Modal::MainMenu => {
                    let asleep = self.tabs.iter().filter(|t| t.view.as_ref().is_some_and(|v| v.suspended)).count();
                    let info = trf("{} MB terpakai  ·  {} tab, {} tidur", &[&self.mem_total(), &self.tabs.len(), &asleep]);
                    let t = &self.tabs[self.active];
                    let zoom = t.view.as_ref().filter(|_| t.page == Page::Web).map(|v| v.zoom_now());
                    let tile = |glyph, text: &str, c| Item { look: Look::Tile, ..cmd(glyph, text, "", c) };
                    let step = |glyph, text: &str, c| Item { look: Look::Zoom, ev: zoom.map(|_| Ev::Cmd(c)), ..item(glyph, text, "", None) };
                    let v = vec![
                        Item { look: Look::Banner, ..item("", &info, "", None) },
                        tile("\u{E710}", "Tab baru", Cmd::NewTab),
                        tile("\u{ECAD}", "Tab Bara", Cmd::Burn),
                        tile("\u{E727}", "Privat", Cmd::Private),
                        tile("\u{E740}", "Layar penuh", Cmd::Fullscreen),
                        step("\u{E738}", "", Cmd::ZoomOut),
                        step("", &format!("{:.0}%", zoom.unwrap_or(1.0) * 100.0), Cmd::ZoomReset),
                        step("\u{E710}", "", Cmd::ZoomIn),
                        cmd("\u{E81C}", "Riwayat", "Ctrl+H", Cmd::History),
                        cmd("\u{E734}", "Bookmark", "Ctrl+Shift+O", Cmd::Bookmarks),
                        cmd("\u{E896}", "Unduhan", "Ctrl+J", Cmd::Downloads),
                        cmd("\u{EA86}", "Ekstensi", "", Cmd::Extensions),
                        cmd("\u{E7A7}", "Buka lagi tab tertutup", "Ctrl+Shift+T", Cmd::Reopen),
                        cmd("\u{E8A7}", "Video di jendela kecil", "Alt+P", Cmd::Pip),
                        cmd("\u{E736}", "Mode Baca", "", Cmd::Reader),
                        cmd("\u{E749}", "Cetak", "Ctrl+P", Cmd::Print),
                        sep(),
                        cmd("\u{E950}", "Pemakaian memori", "", Cmd::Memory),
                        cmd("\u{E756}", "Log konsol", "", Cmd::Logs),
                        item("\u{E771}", "Tema", "", Some(Ev::Section(0))),
                        cmd("\u{E713}", "Pengaturan", "", Cmd::Settings),
                        cmd("\u{E7E8}", "Keluar", "", Cmd::Quit),
                    ];
                    self.open_menu(v, 324, 1, Some(Hit::Menu));
                }
                Modal::Meter => {
                    let n = self.sleepable();
                    let limit = if self.set.mem_limit == 0 { tr("tanpa batas").to_string() } else { trf("batas {} MB", &[&self.set.mem_limit]) };
                    let v = vec![
                        item("", &trf("{} MB terpakai, {}", &[&self.mem_total(), &limit]), "", None),
                        sep(),
                        item("\u{E708}", &if n > 0 { trf("Padamkan {} tab lain", &[&n]) } else { "Padamkan tab lain".into() }, "", Some(Ev::Douse)),
                        cmd("\u{E950}", "Rincian memori", "", Cmd::Memory),
                        item("\u{E713}", "Atur batas memori", "", Some(Ev::Section(2))),
                    ];
                    self.open_menu(v, 280, 2, Some(Hit::Meter));
                }
                Modal::TabMenu(id, muted) => {
                    let mut v = vec![
                        item("\u{E8C8}", "Duplikat tab", "", Some(Ev::Duplicate(id))),
                        item(if muted { "\u{E767}" } else { "\u{E74F}" }, if muted { "Bunyikan tab" } else { "Bisukan tab" }, "", Some(Ev::Mute(id))),
                    ];
                    if self.index(id).is_some_and(|i| self.tabs[i].burn.is_some()) {
                        v.push(item("\u{ECAD}", "Isi ulang waktu hangus", "", Some(Ev::Refuel(id))));
                    }
                    let side = if self.set.side_tabs { "Tab mendatar" } else { "Tab vertikal" };
                    v.push(cmd("\u{E8FD}", side, "", Cmd::SideTabs));
                    let pinned = self.index(id).is_some_and(|i| self.tabs[i].pinned);
                    v.push(item(if pinned { "\u{E77A}" } else { "\u{E718}" }, if pinned { "Lepas sematan" } else { "Sematkan tab" }, "", Some(Ev::Pin(id))));
                    v.push(item("\u{E790}", "Grup warna", "", Some(Ev::GroupMenu(id))));
                    v.push(sep());
                    v.push(item("\u{E711}", "Tutup tab", "Ctrl+W", Some(Ev::CloseTab(id))));
                    v.push(item("\u{E8BB}", "Tutup tab lainnya", "", Some(Ev::CloseOthers(id))));
                    self.open_menu(v, 260, 3, None);
                }
                Modal::GroupMenu(id) => {
                    let cur = self.index(id).map_or(0, |i| self.tabs[i].group);
                    let mut v = vec![item("\u{E710}", "Grup baru", "", Some(Ev::NewGroup(id)))];
                    for (gi, grp) in self.groups.iter().enumerate() {
                        let gid = gi as u8 + 1;
                        v.push(Item { look: Look::Row, glyph: "\u{EA3B}", text: grp.name.clone(), key: "", on: cur == gid, ev: Some(Ev::Group(id, gid)) });
                    }
                    if cur != 0 {
                        let collapsed = self.groups.get(cur as usize - 1).is_some_and(|g| g.collapsed);
                        let color = self.groups.get(cur as usize - 1).map_or(0, |g| g.color);
                        v.push(sep());
                        v.push(item("\u{E8AC}", "Ganti nama grup", "", Some(Ev::RenameGroup(cur))));
                        v.push(item(if collapsed { "\u{E710}" } else { "\u{E738}" }, if collapsed { "Buka grup" } else { "Lipat grup" }, "", Some(Ev::Collapse(cur))));
                        for (n, name) in ["Merah", "Oranye", "Kuning", "Hijau", "Biru", "Ungu"].iter().enumerate() {
                            let c = n as u8 + 1;
                            v.push(Item { look: Look::Row, glyph: "\u{EA3B}", text: tr(name).to_string(), key: "", on: color == c, ev: Some(Ev::Recolor(cur, c)) });
                        }
                        v.push(sep());
                        v.push(item("\u{E711}", "Keluarkan dari grup", "", Some(Ev::Group(id, 0))));
                    }
                    self.open_menu(v, 240, 3, None);
                }
                Modal::MarkMenu(i) => {
                    let Some(b) = self.marks.get(i) else { continue };
                    let v = vec![
                        item("\u{E8A7}", "Buka di tab baru", "", Some(Ev::Go(b.url.clone()))),
                        sep(),
                        item("\u{E74D}", "Hapus bookmark", "", Some(Ev::DelBookmark(i))),
                    ];
                    self.open_menu(v, 230, 4, None);
                }
                Modal::WallMenu => {
                    let cur = self.set.wallpaper.clone();
                    let mut v: Vec<Item> = scene::NAMES
                        .iter()
                        .enumerate()
                        .map(|(i, n)| {
                            let w = format!("tema:{i}");
                            Item { look: Look::Row, glyph: "\u{E91B}", text: tr(n).to_string(), key: "", on: cur == w, ev: Some(Ev::Wallpaper(w)) }
                        })
                        .collect();
                    v.push(sep());
                    v.push(Item { look: Look::Row, glyph: "\u{E8B9}", text: tr("Pilih gambar sendiri").into(), key: "", on: cur.starts_with("file:"), ev: Some(Ev::PickImage) });
                    v.push(item("\u{E713}", "Pengaturan tampilan", "", Some(Ev::Section(0))));
                    self.open_menu(v, 250, 5, Some(Hit::Wall));
                }
                Modal::ImportMenu => {
                    let v: Vec<Item> = crate::shell::sources().into_iter().map(|(n, f)| item("\u{E734}", &n, "", Some(Ev::Import(f)))).collect();
                    if v.is_empty() {
                        self.open_ask("Tidak ada bookmark dari browser lain di komputer ini.".into(), "Oke", None, false);
                    } else {
                        self.open_menu(v, 260, 6, Some(Hit::Set(BUTTON, 9)));
                    }
                }
                Modal::RowMenu(i) => {
                    let page = self.tabs[self.active].page;
                    let url = match page {
                        Page::Bookmarks => self.marks.get(i).map(|b| b.url.clone()),
                        Page::History => {
                            let n = self.history.len();
                            n.checked_sub(1 + i).and_then(|k| self.history.get(k)).map(|v| v.url.clone())
                        }
                        _ => None,
                    };
                    let Some(url) = url else { continue };
                    let del = if page == Page::Bookmarks { Ev::DelBookmark(i) } else { Ev::DelHistory(i) };
                    let name = if page == Page::Bookmarks { "Hapus bookmark" } else { "Hapus dari riwayat" };
                    let v = vec![
                        item("\u{E8A7}", "Buka di tab baru", "", Some(Ev::Go(url))),
                        sep(),
                        item("\u{E74D}", name, "", Some(del)),
                    ];
                    self.open_menu(v, 240, 8, None);
                }
                Modal::ExtMenu => {
                    let mut v: Vec<Item> = self.ext_items().into_iter().map(|(id, name, on)| Item { look: Look::Row, glyph: "\u{EA86}", text: name, key: if on { "" } else { "Off" }, on: false, ev: Some(Ev::Ext(ExtEv::Open(id))) }).collect();
                    v.push(sep());
                    v.push(cmd("\u{E713}", "Kelola ekstensi", "", Cmd::Extensions));
                    self.open_menu(v, 280, 7, Some(Hit::Ext(0, super::ext::PUZZLE)));
                }
                Modal::ExtOne(i) => {
                    if let Some((id, name, on, pinned)) = self.ext_at(i) {
                        let mut v = vec![Item { look: Look::Row, glyph: "\u{EA86}", text: name, key: "", on: false, ev: None }];
                        v.push(sep());
                        if on {
                            v.push(item("\u{E8A7}", "Buka", "", Some(Ev::Ext(ExtEv::Open(id.clone())))));
                        }
                        v.push(item("\u{E7E8}", if on { "Matikan" } else { "Nyalakan" }, "", Some(Ev::Ext(ExtEv::Switch(id.clone())))));
                        v.push(item("\u{E718}", if pinned { "Lepas dari toolbar" } else { "Sematkan ke toolbar" }, "", Some(Ev::Ext(ExtEv::Pin(id.clone())))));
                        v.push(sep());
                        v.push(item("\u{E74D}", "Hapus", "", Some(Ev::Ext(ExtEv::Confirm(id)))));
                        self.open_menu(v, 240, 8, Some(Hit::Ext(i, super::ext::OPEN)));
                    }
                }
                Modal::AskExt(id, i) => {
                    let mut t = format!("{}\n\n", trf("Pasang {}?", &[&i.name]));
                    if i.access.is_empty() {
                        t.push_str(tr("Ekstensi ini tidak meminta izin khusus."));
                    } else {
                        t.push_str(tr("Ekstensi ini bisa:"));
                        i.access.iter().for_each(|a| t.push_str(&format!("\n·  {a}")));
                    }
                    self.open_ask(t, "Pasang", Some(Ev::Ext(ExtEv::Install(id))), true)
                }
                Modal::AskExtGone(id) => {
                    let name = self.ext_items().into_iter().find(|e| e.0 == id).map(|e| e.1).unwrap_or_default();
                    self.open_ask(trf("Hapus {}? Pengaturan ekstensi ini ikut terhapus.", &[&name]), "Hapus", Some(Ev::Ext(ExtEv::Remove(id))), true)
                }
                Modal::Msg(t) => self.open_ask(t, "Oke", None, false),
                Modal::ConfirmClose(id) => {
                    self.open_ask("Tab ini masih mengunduh berkas. Tutup dan batalkan unduhannya?".into(), "Tutup tab", Some(Ev::ForceClose(id)), true)
                }
                Modal::ConfirmQuit => {
                    self.open_ask("Masih ada unduhan yang berjalan. Keluar dan batalkan unduhannya?".into(), "Keluar", Some(Ev::ForceQuit), true)
                }
                Modal::ConfirmClearHistory => {
                    self.open_ask("Hapus semua riwayat? Tindakan ini tidak bisa dibatalkan.".into(), "Hapus", Some(Ev::ClearHistory), true)
                }
                Modal::ConfirmClearData => self.open_ask(
                    "Hapus semua cookie, cache, dan data situs? Kamu akan keluar dari semua akun di Madify.".into(),
                    "Hapus",
                    Some(Ev::ClearData),
                    true,
                ),
                other => self.modals.push(other),
            }
        }
    }

    fn open_menu(&mut self, v: Vec<Item>, width: i32, tag: u8, anchor: Option<Hit>) {
        // Klik kedua pada tombol yang sama menutup menu, bukan membukanya lagi.
        if self
            .pop_closed
            .is_some_and(|(t, at)| t == tag && at.elapsed() < Duration::from_millis(250))
        {
            self.pop_closed = None;
            return;
        }
        let w = self.s(width);
        let h = self.menu_rects(&v, w).last().map_or(0, |r| r.bottom) + self.s(6);
        let mut p = POINT::default();
        let a = anchor.and_then(|a| self.hits.iter().rev().find(|x| x.1 == a).map(|x| x.0));
        unsafe {
            match a {
                Some(r) => {
                    p = POINT {
                        x: r.right - w,
                        y: r.bottom + self.s(6),
                    };
                    let _ = ClientToScreen(self.hwnd, &mut p);
                }
                None => {
                    let _ = GetCursorPos(&mut p);
                }
            }
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(
                MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST),
                &mut mi,
            );
            let m = mi.rcWork;
            if p.y + h > m.bottom {
                p.y = match a {
                    Some(r) => p.y - (r.bottom - r.top) - self.s(12) - h,
                    None => p.y - h,
                };
            }
            p.x = p.x.min(m.right - w).max(m.left);
            p.y = p.y.min(m.bottom - h).max(m.top);
        }
        self.show_pop(
            Pop {
                kind: Kind::Menu(v),
                sel: -1,
                tag,
                w,
                h,
            },
            p,
        );
    }

    /// Letak setiap butir menu.
    fn menu_rects(&self, v: &[Item], w: i32) -> Vec<RECT> {
        let s = |n: i32| self.s(n);
        let mut y = s(6);
        let mut out: Vec<RECT> = Vec::with_capacity(v.len());
        for (i, it) in v.iter().enumerate() {
            let same = |j: usize| v[j].look == it.look;
            let first = (0..=i).rev().take_while(|j| same(*j)).last().unwrap_or(i);
            let n = (first..v.len()).take_while(|j| same(*j)).count() as i32;
            let at = (i - first) as i32;
            let (r, h) = match it.look {
                Look::Row if it.text.is_empty() => (rect(s(6), y, w - s(12), s(11)), s(11)),
                Look::Row => (rect(s(6), y, w - s(12), s(38)), s(38)),
                Look::Banner => (rect(s(6), y, w - s(12), s(66)), s(74)),
                Look::Tile => {
                    let cw = (w - s(12) - (n - 1) * s(6)) / n;
                    (rect(s(6) + at * (cw + s(6)), y, cw, s(70)), s(78))
                }
                // tulisan "Zoom" di kiri, tombol-tombol di kanan
                Look::Zoom => (
                    rect(w - s(18) - (n - at) * s(54), y + s(7), s(52), s(30)),
                    s(50),
                ),
            };
            out.push(r);
            if at == n - 1 || it.look == Look::Row {
                y += h;
            }
        }
        out
    }

    /// Dialog tambah bookmark manual: dua kotak EDIT asli di atas jendela menu.
    pub(in super::super) fn open_add_mark(&mut self) {
        let (w, h) = (self.s(430), self.s(226));
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.hwnd, &mut r) };
        let p = POINT {
            x: (r.left + r.right - w) / 2,
            y: (r.top + r.bottom - h) / 2,
        };
        let inst = HINSTANCE(unsafe { GetWindowLongPtrW(self.menu, GWLP_HINSTANCE) } as *mut _);
        let mk = |y: i32| -> HWND {
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("EDIT"),
                    None,
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                    self.s(20),
                    y,
                    w - self.s(40),
                    self.s(30),
                    Some(self.menu),
                    None,
                    Some(inst),
                    None,
                )
                .unwrap_or_default()
            }
        };
        let (title, url) = (mk(self.s(50)), mk(self.s(120)));
        for e in [title, url] {
            unsafe {
                SendMessageW(
                    e,
                    WM_SETFONT,
                    Some(WPARAM(self.fonts.ui.0 .0 as usize)),
                    Some(LPARAM(1)),
                );
            }
        }
        self.show_pop(
            Pop {
                kind: Kind::AddMark { title, url },
                sel: 1,
                tag: 0,
                w,
                h,
            },
            p,
        );
        let _ = unsafe { SetFocus(Some(title)) };
    }

    /// Dialog ganti nama grup tab.
    pub(in super::super) fn open_rename(&mut self, group: u8) {
        let Some(name) = self.groups.get(group as usize - 1).map(|g| g.name.clone()) else {
            return;
        };
        let (w, h) = (self.s(430), self.s(156));
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.hwnd, &mut r) };
        let p = POINT {
            x: (r.left + r.right - w) / 2,
            y: (r.top + r.bottom - h) / 2,
        };
        let inst = HINSTANCE(unsafe { GetWindowLongPtrW(self.menu, GWLP_HINSTANCE) } as *mut _);
        let edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                None,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                self.s(20),
                self.s(50),
                w - self.s(40),
                self.s(30),
                Some(self.menu),
                None,
                Some(inst),
                None,
            )
            .unwrap_or_default()
        };
        let hs = HSTRING::from(name);
        unsafe {
            let _ = SendMessageW(
                edit,
                WM_SETFONT,
                Some(WPARAM(self.fonts.ui.0 .0 as usize)),
                Some(LPARAM(1)),
            );
            let _ = SendMessageW(edit, WM_SETTEXT, None, Some(LPARAM(hs.as_ptr() as isize)));
            let _ = SendMessageW(edit, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        self.show_pop(
            Pop {
                kind: Kind::Rename { edit, group },
                sel: 1,
                tag: 0,
                w,
                h,
            },
            p,
        );
        let _ = unsafe { SetFocus(Some(edit)) };
    }

    fn open_ask(&mut self, text: String, ok: &'static str, ev: Option<Ev>, cancel: bool) {
        let text = tr(&text).to_string();
        let w = self.s(430);
        let body = unsafe {
            let dc = GetDC(Some(self.hwnd));
            let h = Canvas::new(dc).para_height(&text, w - self.s(108), &self.fonts.bold);
            ReleaseDC(Some(self.hwnd), dc);
            h
        };
        let h = self.s(112) + body.max(self.s(44));
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.hwnd, &mut r) };
        let p = POINT {
            x: (r.left + r.right - w) / 2,
            y: (r.top + r.bottom - h) / 2,
        };
        // Tindakan yang menghapus sesuatu: fokus awal ada di Batal.
        let sel = if cancel { 0 } else { 1 };
        self.show_pop(
            Pop {
                kind: Kind::Ask(text, ok, ev, cancel),
                sel,
                tag: 0,
                w,
                h,
            },
            p,
        );
    }

    fn show_pop(&mut self, pop: Pop, p: POINT) {
        let (w, h) = (pop.w, pop.h);
        // Dialog dengan kotak EDIT jangan ditangkap tetikusnya, supaya kotaknya bisa diklik.
        let grab = !matches!(pop.kind, Kind::AddMark { .. } | Kind::Rename { .. });
        self.hide_suggest();
        self.pop = Some(pop);
        unsafe {
            let _ = SetWindowPos(self.menu, Some(HWND_TOP), p.x, p.y, w, h, SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(self.menu);
            let _ = SetFocus(Some(self.menu));
            if grab {
                SetCapture(self.menu);
            }
            let _ = InvalidateRect(Some(self.menu), None, false);
        }
    }

    pub(in super::super) fn close_pop(&mut self) {
        if self.pop.is_some() {
            let _ = unsafe { ReleaseCapture() };
        }
        if let Some(p) = self.pop.take() {
            match &p.kind {
                Kind::AddMark { title, url } => unsafe {
                    let _ = DestroyWindow(*title);
                    let _ = DestroyWindow(*url);
                },
                Kind::Rename { edit, .. } => unsafe {
                    let _ = DestroyWindow(*edit);
                },
                _ => {}
            }
            self.pop_closed = Some((p.tag, Instant::now()));
            let _ = unsafe { ShowWindow(self.menu, SW_HIDE) };
        }
    }

    fn ask_buttons(&self, p: &Pop) -> [RECT; 2] {
        let s = |v: i32| self.s(v);
        let y = p.h - s(56);
        [
            rect(p.w - s(20) - s(120) - s(10) - s(110), y, s(110), s(38)),
            rect(p.w - s(20) - s(120), y, s(120), s(38)),
        ]
    }

    fn pop_at(&self, x: i32, y: i32) -> i32 {
        let Some(p) = &self.pop else { return -1 };
        match &p.kind {
            Kind::Menu(v) => {
                let rs = self.menu_rects(v, p.w);
                (0..v.len())
                    .find(|i| v[*i].ev.is_some() && hit(&rs[*i], x, y))
                    .map_or(-1, |i| i as i32)
            }
            Kind::Ask(.., cancel) => {
                let b = self.ask_buttons(p);
                (0..2)
                    .find(|i| (*i == 1 || *cancel) && hit(&b[*i as usize], x, y))
                    .unwrap_or(-1)
            }
            Kind::AddMark { .. } | Kind::Rename { .. } => {
                let b = self.ask_buttons(p);
                (0..2).find(|i| hit(&b[*i as usize], x, y)).unwrap_or(-1)
            }
        }
    }

    pub(in super::super) fn pop_move(&mut self, x: i32, y: i32) {
        let at = self.pop_at(x, y);
        if let Some(p) = &mut self.pop {
            if p.sel != at && (at >= 0 || matches!(p.kind, Kind::Menu(_))) {
                p.sel = at;
                let _ = unsafe { InvalidateRect(Some(self.menu), None, false) };
            }
        }
    }

    pub(in super::super) fn pop_click(&mut self, x: i32, y: i32) {
        let at = self.pop_at(x, y);
        if at >= 0 {
            self.pop_choose(at);
        }
    }

    fn pop_choose(&mut self, at: i32) {
        // Tombol zoom boleh diklik berkali-kali: menunya tetap terbuka.
        if let Some(Kind::Menu(v)) = self.pop.as_ref().map(|p| &p.kind) {
            if let Some(Item {
                look: Look::Zoom,
                ev: Some(Ev::Cmd(c)),
                ..
            }) = v.get(at as usize)
            {
                let c = *c;
                self.command(c);
                let t = &self.tabs[self.active];
                let z = t.view.as_ref().map_or(1.0, |v| v.zoom_now());
                if let Some(Kind::Menu(v)) = self.pop.as_mut().map(|p| &mut p.kind) {
                    if let Some(i) = v
                        .iter_mut()
                        .find(|i| i.look == Look::Zoom && !i.text.is_empty())
                    {
                        i.text = format!("{:.0}%", z * 100.0);
                    }
                }
                let _ = unsafe { InvalidateRect(Some(self.menu), None, false) };
                return;
            }
        }
        if let Some(Kind::AddMark { title, url }) = self.pop.as_ref().map(|p| &p.kind) {
            let (te, ue) = (*title, *url);
            if at == 1 {
                let (name, addr) = (win_text(te), win_text(ue));
                if !addr.trim().is_empty() {
                    let u = store::resolve(addr.trim(), self.set.engine);
                    let title = if name.trim().is_empty() {
                        host_of(&u).to_string()
                    } else {
                        name.trim().to_string()
                    };
                    if !self.marks.iter().any(|m| m.url == u) {
                        if let Some(bytes) = self.fav_bytes.get(host_of(&u)) {
                            let _ = std::fs::write(store::icon_file(&self.dir, host_of(&u)), bytes);
                        }
                        self.marks.push(Bookmark { url: u, title });
                        self.save_marks();
                    }
                }
            }
            self.close_pop();
            self.pop_closed = None;
            return;
        }
        if let Some(Kind::Rename { edit, group }) = self.pop.as_ref().map(|p| &p.kind) {
            let (ed, g) = (*edit, *group);
            if at == 1 {
                let name = win_text(ed);
                if !name.trim().is_empty() {
                    if let Some(info) = self.groups.get_mut(g as usize - 1) {
                        info.name = name.trim().to_string();
                        self.save_all();
                    }
                }
            }
            self.close_pop();
            self.pop_closed = None;
            return;
        }
        let ev = match self.pop.as_mut().map(|p| &mut p.kind) {
            Some(Kind::Menu(v)) => v.get_mut(at as usize).and_then(|i| i.ev.take()),
            Some(Kind::Ask(_, _, ev, _)) if at == 1 => ev.take(),
            _ => None,
        };
        self.close_pop();
        self.pop_closed = None;
        if let Some(ev) = ev {
            post(ev);
        }
    }

    pub(in super::super) fn pop_key(&mut self, vk: u16) {
        let Some(p) = &mut self.pop else { return };
        match VIRTUAL_KEY(vk) {
            VK_ESCAPE => return self.close_pop(),
            VK_RETURN | VK_SPACE => {
                let sel = p.sel;
                if sel >= 0 {
                    self.pop_choose(sel);
                }
                return;
            }
            VK_DOWN | VK_UP | VK_LEFT | VK_RIGHT | VK_TAB => match &p.kind {
                Kind::Menu(v) => {
                    let n = v.len() as i32;
                    let d = if VIRTUAL_KEY(vk) == VK_UP { -1 } else { 1 };
                    let mut i = if p.sel < 0 && d < 0 { n } else { p.sel };
                    for _ in 0..n {
                        i = (i + d).rem_euclid(n);
                        if v[i as usize].ev.is_some() {
                            break;
                        }
                    }
                    p.sel = i;
                }
                Kind::Ask(.., cancel) => p.sel = if *cancel { 1 - p.sel.clamp(0, 1) } else { 1 },
                Kind::AddMark { .. } | Kind::Rename { .. } => p.sel = 1 - p.sel.clamp(0, 1),
            },
            _ => return,
        }
        let _ = unsafe { InvalidateRect(Some(self.menu), None, false) };
    }

    pub fn paint_pop(&self, dc: HDC) {
        let Some(p) = &self.pop else { return };
        let buf = Surface::new(dc, p.w, p.h);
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
                            c.round(
                                &rect(r.right - s(64), r.top, s(66), s(66)),
                                s(33),
                                0x1cffffff,
                            );
                            c.round(
                                &rect(r.right - s(38), r.top + s(20), s(38), s(38)),
                                self.rs(R_BTN),
                                0x22ffffff,
                            );
                            if self.account.is_some() {
                                self.avatar(&c, &rect(r.left + s(12), r.top + s(11), s(44), s(44)));
                            } else {
                                c.round(
                                    &rect(r.left + s(12), r.top + s(11), s(44), s(44)),
                                    self.rs(R_ROW),
                                    0xf01a1522,
                                );
                                c.logo(r.left + s(19), r.top + s(18), s(30));
                            }
                            let who = self.account.as_ref().map_or("Madify", |a| &a.name);
                            c.text(
                                who,
                                &rect(r.left + s(68), r.top + s(10), s(200), s(26)),
                                &self.fonts.title,
                                0xffffff,
                                LEFT,
                            );
                            c.text(
                                &it.text,
                                &RECT {
                                    left: r.left + s(68),
                                    top: r.top + s(35),
                                    right: r.right - s(8),
                                    bottom: r.top + s(55),
                                },
                                &self.fonts.small,
                                0xffffff,
                                LEFT,
                            );
                            continue;
                        }
                        Look::Tile => {
                            c.round(
                                &r,
                                s(13),
                                op(if on {
                                    k.hover
                                } else {
                                    lerp(k.field, k.hover, 0.45)
                                }),
                            );
                            if on {
                                c.ring(&r, s(13), s(2), ga, gb);
                            }
                            let m = (r.left + r.right) / 2;
                            let d = rect(m - s(16), r.top + s(9), s(32), s(32));
                            c.round2(&d, self.rs(R_CHIP), op(ta), op(tb));
                            c.text(it.glyph, &d, &self.fonts.icon, 0xffffff, CENTER);
                            c.text(
                                &it.text,
                                &rect(r.left, r.top + s(45), r.right - r.left, s(20)),
                                &self.fonts.small,
                                k.text,
                                CENTER,
                            );
                            continue;
                        }
                        Look::Zoom => {
                            if !it.text.is_empty() {
                                c.text(
                                    tr("Zoom"),
                                    &rect(s(18), r.top, s(100), s(30)),
                                    &self.fonts.semi,
                                    k.text,
                                    LEFT,
                                );
                            }
                            let live = it.ev.is_some();
                            if it.text.is_empty() || on {
                                c.round(
                                    &r,
                                    s(15),
                                    op(if on {
                                        k.hover
                                    } else {
                                        lerp(k.field, k.hover, 0.45)
                                    }),
                                );
                            }
                            let fg = if !live {
                                lerp(k.bar, k.dim, 0.5)
                            } else if on {
                                self.ac()
                            } else {
                                k.text
                            };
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
                        c.text(
                            &it.text,
                            &rect(r.left + s(12), r.top, r.right - s(24), s(24)),
                            &self.fonts.semi,
                            k.text,
                            LEFT,
                        );
                        let b = rect(
                            r.left + s(12),
                            r.top + s(27),
                            r.right - r.left - s(24),
                            s(5),
                        );
                        c.round(&b, s(2), op(k.hover));
                        let w = ((b.right - b.left) as f32 * self.heat()) as i32;
                        c.round2(
                            &RECT {
                                right: b.left + w.max(s(5)),
                                ..b
                            },
                            s(2),
                            ga,
                            gb,
                        );
                        continue;
                    }
                    if on {
                        c.round2(
                            &r,
                            s(10),
                            0x4c << 24 | ga & 0xffffff,
                            0x24 << 24 | gb & 0xffffff,
                        );
                    }
                    let g = rect(r.left + s(7), r.top + s(5), s(28), s(28));
                    if main {
                        let al = if on { 0xff } else { 0x38 } << 24;
                        c.round2(&g, s(9), al | ta, al | tb);
                    }
                    let tint = lerp(ta, tb, if self.dark { 0.7 } else { 0.15 });
                    let fg = if main {
                        if on {
                            0xffffff
                        } else {
                            tint
                        }
                    } else if on || it.on {
                        self.ac()
                    } else {
                        k.dim
                    };
                    c.text(it.glyph, &g, &self.fonts.icon, fg, CENTER);
                    let kw = if it.key.is_empty() {
                        s(12)
                    } else {
                        c.text_width(it.key, &self.fonts.small) + s(18)
                    };
                    c.text(
                        &it.text,
                        &RECT {
                            left: r.left + s(44),
                            top: r.top,
                            right: r.right - kw,
                            bottom: r.bottom,
                        },
                        &self.fonts.ui,
                        k.text,
                        LEFT,
                    );
                    c.text(
                        it.key,
                        &RECT {
                            right: r.right - s(12),
                            ..r
                        },
                        &self.fonts.small,
                        k.dim,
                        RIGHT,
                    );
                    if it.on {
                        c.text(
                            "\u{E73E}",
                            &rect(r.right - s(34), r.top, s(22), s(38)),
                            &self.fonts.icon,
                            self.ac(),
                            CENTER,
                        );
                    }
                }
            }
            Kind::Rename { .. } => {
                c.round2(&rect(-s(4), -s(6), p.w + s(8), s(10)), s(2), ga, gb);
                c.text(
                    tr("Ganti nama grup"),
                    &rect(s(20), s(16), p.w - s(40), s(26)),
                    &self.fonts.title,
                    k.text,
                    LEFT,
                );
                c.text(
                    tr("Nama grup"),
                    &rect(s(22), s(34), p.w - s(40), s(16)),
                    &self.fonts.small,
                    k.dim,
                    LEFT,
                );
                let b = self.ask_buttons(p);
                for i in 0..2 {
                    let on = p.sel == i as i32;
                    if on {
                        c.round2(
                            &inset(&b[i], -s(3)),
                            s(22),
                            0x60 << 24 | ga & 0xffffff,
                            0x60 << 24 | gb & 0xffffff,
                        );
                    }
                    if i == 1 {
                        c.round2(&b[i], self.rs(R_BTN), ga, gb);
                    } else {
                        c.round(&b[i], self.rs(R_BTN), op(k.hover));
                    }
                    c.text(
                        tr(if i == 1 { "Simpan" } else { "Batal" }),
                        &b[i],
                        &self.fonts.semi,
                        if i == 1 { 0xffffff } else { k.text },
                        CENTER,
                    );
                }
            }
            Kind::AddMark { .. } => {
                c.round2(&rect(-s(4), -s(6), p.w + s(8), s(10)), s(2), ga, gb);
                c.text(
                    tr("Tambah bookmark"),
                    &rect(s(20), s(16), p.w - s(40), s(26)),
                    &self.fonts.title,
                    k.text,
                    LEFT,
                );
                c.text(
                    tr("Nama"),
                    &rect(s(22), s(34), p.w - s(40), s(16)),
                    &self.fonts.small,
                    k.dim,
                    LEFT,
                );
                c.text(
                    tr("Alamat"),
                    &rect(s(22), s(104), p.w - s(40), s(16)),
                    &self.fonts.small,
                    k.dim,
                    LEFT,
                );
                let b = self.ask_buttons(p);
                for i in 0..2 {
                    let on = p.sel == i as i32;
                    if on {
                        c.round2(
                            &inset(&b[i], -s(3)),
                            s(22),
                            0x60 << 24 | ga & 0xffffff,
                            0x60 << 24 | gb & 0xffffff,
                        );
                    }
                    if i == 1 {
                        c.round2(&b[i], self.rs(R_BTN), ga, gb);
                    } else {
                        c.round(&b[i], self.rs(R_BTN), op(k.hover));
                    }
                    c.text(
                        tr(if i == 1 { "Simpan" } else { "Batal" }),
                        &b[i],
                        &self.fonts.semi,
                        if i == 1 { 0xffffff } else { k.text },
                        CENTER,
                    );
                }
            }
            Kind::Ask(text, ok, ev, cancel) => {
                c.round2(&rect(-s(4), -s(6), p.w + s(8), s(10)), s(2), ga, gb);
                self.chip(
                    &c,
                    s(22),
                    s(24) + s(22),
                    s(44),
                    if ev.is_some() { "\u{E7BA}" } else { "\u{E946}" },
                );
                c.para(
                    text,
                    &RECT {
                        left: s(84),
                        top: s(30),
                        right: p.w - s(24),
                        bottom: p.h - s(66),
                    },
                    &self.fonts.bold,
                    k.text,
                );
                let b = self.ask_buttons(p);
                for i in 0..2 {
                    if i == 0 && !cancel {
                        continue;
                    }
                    let on = p.sel == i as i32;
                    if on {
                        c.round2(
                            &inset(&b[i], -s(3)),
                            s(22),
                            0x60 << 24 | ga & 0xffffff,
                            0x60 << 24 | gb & 0xffffff,
                        );
                    }
                    if i == 1 {
                        c.round2(&b[i], self.rs(R_BTN), ga, gb);
                    } else {
                        c.round(&b[i], self.rs(R_BTN), op(k.hover));
                    }
                    c.text(
                        tr(if i == 1 { ok } else { "Batal" }),
                        &b[i],
                        &self.fonts.semi,
                        if i == 1 { 0xffffff } else { k.text },
                        CENTER,
                    );
                }
            }
        }
        buf.copy_to(dc, 0, 0);
    }
}
