use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Page { Web, Home, History, Bookmarks, Settings, Memory, Downloads, Extensions }

impl Page {
    pub(crate) const INTERNAL: [(Page, &'static str, &'static str); 7] = [
        (Page::Home, "madify://home", "Tab baru"),
        (Page::History, "madify://history", "Riwayat"),
        (Page::Bookmarks, "madify://bookmarks", "Bookmark"),
        (Page::Settings, "madify://settings", "Pengaturan"),
        (Page::Memory, "madify://memory", "Pemakaian memori"),
        (Page::Downloads, "madify://downloads", "Unduhan"),
        (Page::Extensions, "madify://extensions", "Ekstensi"),
    ];
    pub(crate) fn from_url(u: &str) -> Page {
        let u = u.trim_end_matches('/').to_ascii_lowercase();
        // Nama lama dari versi pra-rilis, supaya tab tersimpan tetap terbuka.
        let u = match u.as_str() {
            "madify://riwayat" => "madify://history",
            "madify://bookmark" => "madify://bookmarks",
            "madify://pengaturan" => "madify://settings",
            "madify://memori" => "madify://memory",
            "madify://unduhan" => "madify://downloads",
            u => u,
        };
        Self::INTERNAL.iter().find(|p| p.1 == u).map_or(Page::Home, |p| p.0)
    }
    pub(crate) fn info(self) -> Option<&'static (Page, &'static str, &'static str)> {
        Self::INTERNAL.iter().find(|p| p.0 == self)
    }
}

pub(crate) struct Tab {
    pub(crate) id: u64,
    pub(crate) page: Page,
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) icon: Option<Rc<Image>>,
    pub(crate) view: Option<View>,
    pub(crate) creating: bool,
    pub(crate) shown: bool,
    /// Halaman gagal dibuka: judul dan keterangannya.
    pub(crate) err: Option<(&'static str, &'static str)>,
    pub(crate) loading: bool,
    pub(crate) back: bool,
    pub(crate) fwd: bool,
    pub(crate) audio: bool,
    pub(crate) muted: bool,
    /// Jumlah unduhan berjalan; diisi ulang dari daftar unduhan (lihat `sync_dls`).
    pub(crate) downloads: i32,
    pub(crate) seen: Instant,
    /// Videonya sedang tampil di jendela kecil, jadi tab ini tidak ditidurkan.
    pub(crate) pip: bool,
    /// Tab Bara: saat tab ini hangus.
    pub(crate) burn: Option<Instant>,
    /// Tab disematkan: tampil ringkas di kiri dan tidak pernah ditidurkan.
    pub(crate) pinned: bool,
    /// Grup warna, 0 = tanpa grup, 1..=6 = warna.
    pub(crate) group: u8,
}

impl Tab {
    pub(crate) fn can_sleep(&self) -> bool {
        !self.shown && !self.pinned && !self.audio && !self.pip && !self.loading && self.downloads == 0 && self.view.as_ref().is_some_and(|v| !v.suspended)
    }
    pub(crate) fn address(&self) -> &str {
        match self.page.info() {
            Some((Page::Home, ..)) => "",
            Some(p) => p.1,
            None if self.url == "about:blank" => "",
            None => &self.url,
        }
    }
    pub(crate) fn label(&self) -> &str {
        match self.page.info() {
            Some(p) => tr(p.2),
            None if self.title.is_empty() => &self.url,
            None => &self.title,
        }
    }
}

impl App {
    pub(crate) fn index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }
    /// Segarkan penghitung unduhan tiap tab dari daftar unduhan.
    pub(crate) fn sync_dls(&mut self) {
        let n = self.tabs.len();
        for i in 0..n {
            let id = self.tabs[i].id;
            let c = self.dl_count(id);
            self.tabs[i].downloads = c;
        }
    }
    pub(crate) fn cur(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub(crate) fn add_tab(&mut self, url: &str, title: &str) -> usize {
        let internal = url.starts_with("madify://");
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            page: if internal { Page::from_url(url) } else { Page::Web },
            url: if internal { String::new() } else { url.into() },
            title: if internal { String::new() } else if title.is_empty() { host_of(url).into() } else { title.into() },
            icon: self.icons.get(host_of(url)).cloned(),
            view: None, creating: false, shown: false, err: None, loading: false, back: false, fwd: false,
            audio: false, muted: false, downloads: 0, seen: Instant::now(), pip: false, burn: None, pinned: false, group: 0,
        });
        self.tabs.len() - 1
    }

    pub(crate) fn activate(&mut self, i: usize) {
        let i = i.min(self.tabs.len() - 1);
        self.cur().seen = Instant::now();
        self.active = i;
        if self.tabs[i].group != 0 {
            if let Some(g) = self.groups.get_mut(self.tabs[i].group as usize - 1) {
                g.collapsed = false;
            }
        }
        self.scroll = 0;
        self.typed = false;
        self.page_full = false;
        self.hide_suggest();
        self.cur().seen = Instant::now();
        self.entered_page();
        self.focus_content();
    }

    pub(crate) fn entered_page(&mut self) {
        match self.cur().page {
            Page::Web => self.ensure_view(self.active),
            Page::Memory => self.mem = engine::memory_report(self.env.as_ref()),
            _ => {}
        }
    }

    pub(crate) fn focus_content(&mut self) {
        self.sync();
        match (self.cur().page, &self.tabs[self.active].view) {
            (Page::Web, Some(v)) => v.focus(),
            (Page::Home, _) => self.focus_url(),
            _ => unsafe {
                let _ = SetFocus(Some(self.hwnd));
            },
        }
    }

    pub(crate) fn focus_url(&mut self) {
        let t = &self.tabs[self.active];
        let u = t.address().to_string();
        // Saat diedit, kotak alamat menampilkan URL lengkap (bukan hanya domain).
        self.shown_url = (t.id, u.clone());
        if self.edit_text() != u {
            self.set_edit(&u);
        }
        self.typed = true;
        unsafe {
            let _ = SetFocus(Some(self.edit));
            SendMessageW(self.edit, 0x00B1 /* EM_SETSEL */, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        self.sync();
    }


    pub(crate) fn close(&mut self, i: usize, force: bool) {
        self.sync_dls();
        if !force && self.tabs[i].downloads > 0 {
            self.modals.push(Modal::ConfirmClose(self.tabs[i].id));
            return;
        }
        if self.tabs.len() == 1 {
            self.quit();
            return;
        }
        let t = self.tabs.remove(i);
        if t.page == Page::Web && t.burn.is_none() {
            self.closed.push((t.url.clone(), t.title.clone()));
            if self.closed.len() > 25 {
                self.closed.remove(0);
            }
        }
        drop(t);
        if i == self.active {
            self.active = i.min(self.tabs.len() - 1);
            self.activate(self.active);
        } else if i < self.active {
            self.active -= 1;
        }
    }

    pub(crate) fn quit(&mut self) {
        self.sync_dls();
        if self.tabs.iter().any(|t| t.downloads > 0) {
            self.modals.push(Modal::ConfirmQuit);
        } else {
            self.save_all();
            self.flush_history();
            self.modals.push(Modal::Destroy);
        }
    }

    /// Tata ulang tab: yang disematkan ke kiri, lalu dikelompokkan per warna grup, sisanya mengikuti.
    /// Buang grup kosong dan beri nomor ulang id-nya sesuai urutan kemunculan.
    pub(crate) fn regroup(&mut self) {
        let mut map = [0u8; 256];
        let mut newg: Vec<store::Group> = Vec::new();
        for t in &self.tabs {
            let g = t.group as usize;
            if g != 0 && map[g] == 0 {
                if let Some(info) = self.groups.get(g - 1) {
                    newg.push(info.clone());
                    map[g] = newg.len() as u8;
                }
            }
        }
        for t in &mut self.tabs {
            if t.group != 0 {
                t.group = map[t.group as usize];
            }
        }
        self.groups = newg;
    }

    pub(crate) fn reorder(&mut self) {
        self.regroup();
        let aid = self.tabs[self.active].id;
        let mut order: Vec<usize> = (0..self.tabs.len()).collect();
        order.sort_by_key(|&i| (!self.tabs[i].pinned, self.tabs[i].group));
        if order.iter().enumerate().all(|(n, &i)| n == i) {
            return;
        }
        let mut old: Vec<Option<Tab>> = self.tabs.drain(..).map(Some).collect();
        self.tabs = order.into_iter().map(|i| old[i].take().unwrap()).collect();
        self.active = self.index(aid).unwrap_or(0);
    }

    pub(crate) fn row_count(&self) -> usize {
        match self.tabs[self.active].page {
            Page::History => self.history.len(),
            Page::Bookmarks => self.marks.len(),
            Page::Memory => self.mem.len(),
            _ => 0,
        }
    }

    /// Judul, keterangan, teks kanan, bisa dihapus.
    pub(crate) fn row(&self, i: usize) -> (String, String, String, bool) {
        match self.tabs[self.active].page {
            Page::History => {
                let v = &self.history[self.history.len() - 1 - i];
                (v.title.clone(), v.url.clone(), when(v.time), true)
            }
            Page::Bookmarks => (self.marks[i].title.clone(), self.marks[i].url.clone(), String::new(), true),
            _ => (tr(&self.mem[i].0).to_string(), String::new(), format!("{:.1} MB", self.mem[i].1 as f64 / 1048576.0), false),
        }
    }

    pub(crate) fn row_click(&mut self, i: usize) {
        match self.cur().page {
            Page::History => {
                if i < self.history.len() {
                    let u = self.history[self.history.len() - 1 - i].url.clone();
                    self.open_new(&u);
                }
            }
            Page::Bookmarks => {
                if i < self.marks.len() {
                    let u = self.marks[i].url.clone();
                    self.open_new(&u);
                }
            }
            Page::Memory => self.entered_page(),
            _ => {}
        }
    }

    pub(crate) fn on_title(&mut self, id: u64, t: String) {
        if let Some(i) = self.index(id) {
            let url = self.tabs[i].url.clone();
            let burn = self.tabs[i].burn.is_some();
            if let Some(v) = self.history.iter_mut().rev().take(20).find(|v| !burn && v.url == url) {
                v.title = t.clone();
                self.history_dirty = true;
            }
            self.tabs[i].title = t;
        }
    }

    pub(crate) fn on_source(&mut self, id: u64, url: String, new_doc: bool) {
        if let Some(i) = self.index(id) {
            if host_of(&url) != host_of(&self.tabs[i].url) {
                self.tabs[i].icon = self.icons.get(host_of(&url)).cloned();
            }
            self.tabs[i].url = url;
            if !new_doc {
                self.visit(i);
            }
        }
    }

    pub(crate) fn on_loading(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.tabs[i].loading = true;
            self.tabs[i].err = None;
            self.tabs[i].pip = false;
        }
    }

    pub(crate) fn on_loaded(&mut self, id: u64, ok: bool, code: i32) {
        if let Some(i) = self.index(id) {
            self.tabs[i].loading = false;
            self.tabs[i].err = if ok { None } else { engine::why_failed(code) };
            if ok {
                self.visit(i);
            }
        }
    }

    pub(crate) fn on_nav(&mut self, id: u64, b: bool, f: bool) {
        if let Some(i) = self.index(id) {
            self.tabs[i].back = b;
            self.tabs[i].fwd = f;
        }
    }

    pub(crate) fn on_favicon(&mut self, id: u64, img: Option<Image>, bytes: Vec<u8>) {
        if let Some(i) = self.index(id) {
            let host = host_of(&self.tabs[i].url).to_string();
            let img = img.map(Rc::new);
            if let Some(m) = &img {
                if self.icons.len() > 200 {
                    self.icons.clear();
                }
                self.icons.insert(host.clone(), m.clone());
            }
            // Simpan logo situs agar bookmark tetap berlogo setelah Madify dibuka ulang.
            if !self.private && !bytes.is_empty() {
                if self.marks.iter().any(|b| host_of(&b.url) == host) {
                    let _ = std::fs::write(store::icon_file(&self.dir, &host), &bytes);
                }
                if self.fav_bytes.len() > 60 {
                    self.fav_bytes.clear();
                }
                self.fav_bytes.insert(host, bytes);
            }
            self.tabs[i].icon = img;
        }
    }

    pub(crate) fn on_audio(&mut self, id: u64, on: bool) {
        if let Some(i) = self.index(id) {
            self.tabs[i].audio = on;
            self.tabs[i].seen = Instant::now();
        }
    }

    pub(crate) fn on_page_fullscreen(&mut self, id: u64, on: bool) {
        if self.tabs[self.active].id == id {
            self.page_full = on;
        }
    }

    pub(crate) fn on_open_tab(&mut self, id: u64, u: String) {
        // Tautan dari Tab Bara tetap di Tab Bara, dengan sisa waktu yang sama.
        let burn = self.index(id).and_then(|i| self.tabs[i].burn);
        self.open_with(&u, burn);
    }

    pub(crate) fn on_close_tab(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.close(i, false);
        }
    }

    pub(crate) fn on_force_close(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.close(i, true);
        }
    }

    pub(crate) fn on_close_others(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.activate(i);
            // Tab yang sedang mengunduh tidak ikut ditutup.
            let mut closed: Vec<(String, String)> = self.tabs.iter()
                .filter(|t| t.id != id && t.downloads == 0 && t.page == Page::Web && t.burn.is_none())
                .map(|t| (t.url.clone(), t.title.clone())).collect();
            // Tumpukan: yang paling kanan di daftar tab dibuka kembali lebih dulu.
            closed.reverse();
            for c in closed {
                self.closed.push(c);
                if self.closed.len() > 25 {
                    self.closed.remove(0);
                }
            }
            self.tabs.retain(|t| t.id == id || t.downloads > 0);
            self.active = self.index(id).unwrap_or(0);
        }
    }

    pub(crate) fn on_duplicate(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            let t = &self.tabs[i];
            let u = t.page.info().map_or(t.url.clone(), |p| p.1.into());
            let burn = t.burn;
            self.open_with(&u, burn);
        }
    }

    pub(crate) fn on_mute(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            let t = &mut self.tabs[i];
            t.muted = !t.muted;
            if let Some(v) = &t.view {
                v.mute(t.muted);
            }
        }
    }

    pub(crate) fn on_group_menu(&mut self, id: u64) {
        if self.index(id).is_some() {
            self.modals.push(Modal::GroupMenu(id));
        }
    }

    pub(crate) fn on_pin(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            self.tabs[i].pinned = !self.tabs[i].pinned;
            if self.tabs[i].pinned {
                self.tabs[i].group = 0;
            }
            self.reorder();
            self.save_all();
        }
    }

    pub(crate) fn on_group(&mut self, id: u64, g: u8) {
        if let Some(i) = self.index(id) {
            self.tabs[i].group = if self.tabs[i].group == g { 0 } else { g };
            if self.tabs[i].group != 0 {
                self.tabs[i].pinned = false;
            }
            self.reorder();
            self.save_all();
        }
    }

    pub(crate) fn on_new_group(&mut self, id: u64) {
        if let Some(i) = self.index(id) {
            let color = (self.groups.len() % 6) as u8 + 1;
            let name = trf("Grup {}", &[&(self.groups.len() + 1)]);
            self.groups.push(store::Group { color, name, collapsed: false });
            self.tabs[i].group = self.groups.len() as u8;
            self.tabs[i].pinned = false;
            self.reorder();
            self.save_all();
        }
    }

    pub(crate) fn on_recolor(&mut self, g: u8, c: u8) {
        if let Some(info) = self.groups.get_mut(g as usize - 1) {
            info.color = c;
            self.save_all();
        }
    }

    pub(crate) fn on_collapse(&mut self, g: u8) -> Option<bool> {
        let collapsing = self.groups.get(g as usize - 1).is_some_and(|i| !i.collapsed);
        if collapsing && self.tabs[self.active].group == g {
            match (0..self.tabs.len()).find(|&j| self.tabs[j].group != g) {
                Some(j) => self.activate(j),
                None => return None,
            }
        }
        if let Some(info) = self.groups.get_mut(g as usize - 1) {
            info.collapsed = collapsing;
            self.save_all();
        }
        Some(true)
    }

    pub(crate) fn on_pip(&mut self, id: u64, on: bool, off: bool) {
        if let Some(i) = self.index(id) {
            self.tabs[i].pip = on;
        }
        if !on && !off {
            self.modals.push(Modal::Msg(if engine::CAN_PIP {
                tr("Tidak ada video yang bisa dipindah di halaman ini. Putar videonya dulu, lalu coba lagi.").into()
            } else {
                tr("Mesin web di sistem ini belum mendukung video di jendela kecil.").into()
            }));
        }
    }

    pub(crate) fn on_dl_new(&mut self, id: u64, op: ICoreWebView2DownloadOperation) {
        self.dl_new(id, op);
        // Tautan unduhan bukan halaman: alamat kembali ke halaman yang sedang tampil.
        if let Some(i) = self.index(id) {
            let src = self.tabs[i].view.as_ref().map(|v| v.source()).unwrap_or_default();
            if src.starts_with("http") || src.starts_with("file") {
                self.tabs[i].url = src;
            } else {
                self.tabs[i].page = Page::Downloads;
            }
        }
    }

    pub(crate) fn on_dl_tick(&mut self) -> bool {
        self.dl_poll();
        !self.minimized
    }
}
