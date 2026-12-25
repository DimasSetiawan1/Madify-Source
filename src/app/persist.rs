use super::*;

impl App {
    /// Letak jendela dari pemakaian terakhir.
    pub fn saved_place(&mut self) -> Option<Place> {
        self.place = load(&self.dir, "jendela.json");
        self.place
    }
    pub(crate) fn save_place(&mut self) {
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // Selama layar penuh, yang diingat adalah letak sebelumnya.
        match &self.windowed {
            Some((_, w)) => wp = *w,
            None if unsafe { GetWindowPlacement(self.hwnd, &mut wp) }.is_err() => return,
            None => {}
        }
        let show = SHOW_WINDOW_CMD(wp.showCmd as i32);
        let big = show == SW_SHOWMAXIMIZED || show == SW_SHOWMINIMIZED && wp.flags.contains(WPF_RESTORETOMAXIMIZED);
        let r = wp.rcNormalPosition;
        let p = Some(Place(r.left, r.top, r.right, r.bottom, big));
        if p != self.place && Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "jendela.json", &p) {
            self.place = p;
        }
    }

    /// Pastikan riwayat benar-benar tersimpan sebelum aplikasi/jendela ditutup:
    /// tunggu penulisan latar tuntas, lalu tulis sisa perubahan secara sinkron.
    pub(crate) fn flush_history(&mut self) {
        if let Some(w) = &self.history_writer {
            w.flush();
        }
        if self.history_dirty && !self.private {
            if Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "riwayat.json", &self.history) {
                self.history_dirty = false;
            }
        }
    }

    // ---- penyimpanan ----

    pub(crate) fn store<T: serde::Serialize + ?Sized>(dir: &std::path::Path, warned: &mut bool, modals: &mut Vec<Modal>, name: &str, v: &T) -> bool {
        let ok = store::save(dir, name, v);
        if !ok && !*warned {
            *warned = true;
            modals.push(Modal::Msg(tr("Data Madify gagal disimpan. Periksa ruang kosong di disk.").into()));
        }
        ok
    }
    pub(crate) fn save_settings(&mut self) {
        if !self.private {
            Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "pengaturan.json", &self.set);
        }
    }
    pub(crate) fn save_marks(&mut self) {
        if !self.private {
            Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "bookmark.json", &self.marks);
        }
    }

    pub(crate) fn save_all(&mut self) {
        if self.private {
            return;
        }
        self.save_place();
        if self.history_dirty {
            // Tulis riwayat di thread latar supaya thread UI tidak terblokir.
            let raw = serde_json::to_vec(&self.history).unwrap_or_default();
            if let Some(w) = &self.history_writer {
                w.submit(raw);
                self.history_dirty = false;
            } else {
                self.history_dirty = !Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "riwayat.json", &self.history);
            }
        }
        // Tab Bara tidak pernah ditulis ke disk.
        let s = Session {
            tabs: self
                .tabs
                .iter()
                .filter(|t| t.burn.is_none())
                .map(|t| store::SavedTab {
                    url: t.page.info().map_or(t.url.clone(), |p| p.1.into()),
                    title: t.title.clone(),
                    pinned: t.pinned,
                    group: t.group,
                })
                .collect(),
            active: self.tabs[..self.active].iter().filter(|t| t.burn.is_none()).count(),
            groups: self.groups.clone(),
        };
        let raw = serde_json::to_string(&s).unwrap_or_default();
        if raw != self.saved_session
            && Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "sesi.json", &s)
        {
            self.saved_session = raw;
        }
    }

    pub(crate) fn load_icons(&mut self) {
        if self.private {
            return;
        }
        let hosts: std::collections::HashSet<String> = self.marks.iter().map(|b| host_of(&b.url).to_string()).collect();
        for h in hosts {
            if !self.icons.contains_key(&h) {
                if let Some(img) = Image::from_file(&store::icon_file(&self.dir, &h)) {
                    self.icons.insert(h, Rc::new(img));
                }
            }
        }
    }

    pub(crate) fn visit(&mut self, i: usize) {
        let t = &self.tabs[i];
        if self.private || t.burn.is_some() || !t.url.starts_with("http") {
            return;
        }
        if self.history.last().is_some_and(|v| v.url == t.url) {
            return;
        }
        self.history.push(Visit { url: t.url.clone(), title: t.title.clone(), time: now() });
        if self.history.len() > HISTORY_MAX {
            let n = self.history.len() - HISTORY_MAX;
            self.history.drain(..n);
        }
        self.history_dirty = true;
    }

    pub(crate) fn import(&mut self, file: &std::path::Path) {
        let Some(new) = std::fs::read(file).ok().and_then(|b| crate::shell::read(&b)) else {
            self.modals.push(Modal::Msg(tr("Bookmark di browser itu tidak bisa dibaca.").into()));
            return;
        };
        let mut have: std::collections::HashSet<String> = self.marks.iter().map(|m| m.url.clone()).collect();
        let before = self.marks.len();
        self.marks.extend(new.into_iter().filter(|b| have.insert(b.url.clone())));
        self.save_marks();
        self.modals.push(Modal::Msg(trf("{} bookmark ditambahkan. Yang sudah ada tidak digandakan.", &[&(self.marks.len() - before)])));
    }

    pub(crate) fn use_image(&mut self, src: PathBuf) {
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("jpg").to_ascii_lowercase();
        if Image::from_file(&src).is_none() {
            self.modals.push(Modal::Msg(tr("Gambar itu tidak bisa dibaca. Pakai berkas JPG, PNG, atau BMP.").into()));
            return;
        }
        // Disalin supaya wallpaper tetap ada walau gambar aslinya dipindah.
        let name = format!("wallpaper-{}.{ext}", now());
        match std::fs::copy(&src, self.dir.join(&name)) {
            Ok(_) => {
                let old = self.set.wallpaper.strip_prefix("file:").map(|n| self.dir.join(n));
                self.set.wallpaper = format!("file:{name}");
                self.wall = None;
                self.save_settings();
                if let (Some(old), false) = (old, self.private) {
                    let _ = std::fs::remove_file(old);
                }
            }
            Err(e) => {
                let _ = std::fs::remove_file(self.dir.join(&name));
                self.modals.push(Modal::Msg(format!("{}\n\n{e}", tr("Wallpaper gagal disimpan."))));
            }
        }
    }

    pub(crate) fn on_del_bookmark(&mut self, i: usize) {
        if i < self.marks.len() {
            self.marks.remove(i);
            self.save_marks();
        }
    }

    pub(crate) fn on_del_history(&mut self, i: usize) {
        let n = self.history.len();
        if i < n {
            self.history.remove(n - 1 - i);
            self.history_dirty = true;
            self.save_all();
        }
    }

    pub(crate) fn on_wallpaper(&mut self, w: String) {
        self.set.wallpaper = w;
        self.wall = None;
        self.save_settings();
    }

    pub(crate) fn on_clear_history(&mut self) {
        self.history.clear();
        self.history_dirty = true;
        self.closed.clear();
        self.scroll = 0;
        self.save_all();
    }

    pub(crate) fn on_clear_data(&mut self) {
        match self.tabs.iter().filter(|t| t.burn.is_none()).find_map(|t| t.view.as_ref()) {
            Some(v) => {
                v.clear_data();
                self.modals.push(Modal::Msg(tr("Cookie, cache, dan data situs dihapus.").into()));
            }
            None => self.modals.push(Modal::Msg(tr("Buka satu situs dulu, lalu coba lagi. Mesin web sedang tidak menyala.").into())),
        }
    }

    pub(crate) fn on_save(&mut self) {
        // Windows akan dimatikan: tulis semuanya tanpa menunggu thread latar.
        self.save_all();
        self.flush_history();
    }

    pub(crate) fn on_force_quit(&mut self) {
        self.save_all();
        self.flush_history();
        self.modals.push(Modal::Destroy);
    }

    pub(crate) fn on_import(&mut self, f: PathBuf) {
        self.import(&f);
    }
}
