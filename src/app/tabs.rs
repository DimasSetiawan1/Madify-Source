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
        unsafe {
            let _ = SetFocus(Some(self.edit));
            SendMessageW(self.edit, 0x00B1 /* EM_SETSEL */, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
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

}
