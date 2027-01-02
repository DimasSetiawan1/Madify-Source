use super::*;

pub(crate) fn inline_completion(input: &str, marks: &[Bookmark], history: &[Visit]) -> (String, String) {
    store::host_completion(input, marks, history)
}

/// Teks yang boleh tampil di kotak alamat: `typed` + `suffix`, atau None bila
/// saran sedang ditolak, kosong, atau `typed` memuat spasi di ujung.
pub(crate) fn completion_visible(typed: &str, suffix: &str, off: bool) -> Option<String> {
    if off || typed.is_empty() || suffix.is_empty() || typed != typed.trim() {
        return None;
    }
    Some(format!("{typed}{suffix}"))
}

/// Apakah perubahan teks berarti pengguna mengetik (jumlah huruf bertambah)?
pub(crate) fn key_counts_as_typing(prev: &str, next: &str) -> bool {
    next.chars().count() > prev.chars().count()
}

/// Apakah saran harus ditolak setelah perubahan teks ini?
/// `typed` adalah teks yang diketik (awalan sebelum akhiran terseleksi),
/// `all` adalah isi kotak alamat apa adanya. Mengetik huruf baru (teks diketik
/// bertambah) menghapus penolakan; Backspace/Delete menyusutkan `all` dan
/// menolak saran sampai ada huruf baru.
pub(crate) fn decide_completion_off(last_typed: &str, typed: &str, all: &str, prev_all: &str, off: bool) -> bool {
    if key_counts_as_typing(last_typed, typed) {
        return false;
    }
    if all.chars().count() < prev_all.chars().count() {
        return true;
    }
    off
}

/// Apa yang dibuka Enter: alamat saran yang disorot, atau teks yang terlihat di
/// kotak alamat apa adanya (termasuk akhiran saran yang terseleksi).
/// `selected` adalah URL saran yang sedang disorot panah, bila ada.
pub(crate) fn enter_target(visible: &str, selected: Option<&str>) -> String {
    match selected {
        Some(u) if !u.is_empty() => u.to_string(),
        _ => visible.to_string(),
    }
}

/// Apakah akhiran saran masih terseleksi di kotak alamat? Hanya bila ya saran
/// bisa diterima (panah kanan / Tab). `all` adalah teks kotak alamat apa adanya,
/// `sel` rentang terseleksi (awal, akhir) dalam satuan UTF-16, dan `target` teks
/// saran lengkap. Akhiran dianggap masih terseleksi bila seleksi menutup dari
/// akhir teks ketikan sampai ujung teks saran.
pub(crate) fn suffix_still_selected(all: &str, sel: Option<(u32, u32)>, target: &str) -> bool {
    if target.is_empty() {
        return false;
    }
    if all != target {
        return false;
    }
    let len = all.encode_utf16().count() as u32;
    match sel {
        Some((start, end)) => start < end && end == len,
        None => false,
    }
}

/// Keputusan menampilkan saran: (teks terlihat, akhiran terseleksi).
pub(crate) fn completion_decision(typed: &str, marks: &[Bookmark], history: &[Visit], off: bool) -> Option<(String, String)> {
    if off {
        return None;
    }
    let (_, suffix) = inline_completion(typed, marks, history);
    if suffix.is_empty() {
        return None;
    }
    let full = completion_visible(typed, &suffix, off)?;
    let typed_len = typed.chars().count();
    if full.chars().count() <= typed_len {
        return None;
    }
    Some((full.clone(), full.chars().skip(typed_len).collect()))
}

impl App {
    pub(crate) fn ensure_view(&mut self, i: usize) {
        if self.tabs[i].view.is_some() || self.tabs[i].creating {
            return;
        }
        self.tabs[i].creating = true;
        self.tabs[i].loading = true;
        if let Some(env) = &self.env {
            if let Err(e) = engine::create_view(env, self.hwnd, self.tabs[i].id, self.private || self.tabs[i].burn.is_some()) {
                self.view_failed(i, &e);
            }
        } else if !self.env_creating {
            self.env_creating = true;
            if let Err(e) = engine::create_env(&self.dir, &self.dns_url()) {
                self.env_failed(&e);
            }
        }
    }

    /// Tutup mesin web lalu nyalakan lagi, supaya pilihan DNS dipakai. Tab lain dimuat saat dibuka.
    pub(crate) fn restart_engine(&mut self) {
        if self.dl_running() {
            self.modals.push(Modal::Msg(tr("Tunggu unduhan selesai dulu, lalu coba lagi.").into()));
            return;
        }
        for t in &mut self.tabs {
            t.view = None;
            t.creating = false;
            t.shown = false;
            t.loading = false;
            t.audio = false;
        }
        self.extension.pop = None;
        self.extension.synced = false;
        self.page_full = false;
        self.env = None;
        self.env_creating = true;
        if let Err(e) = engine::create_env(&self.dir, &self.dns_url()) {
            self.env_failed(&e);
        }
    }

    pub(crate) fn view_failed(&mut self, i: usize, e: &crate::plat::Error) {
        self.tabs[i].creating = false;
        self.tabs[i].loading = false;
        self.modals.push(Modal::Msg(format!("{}\n\n{e}", tr("Halaman tidak bisa dibuka."))));
    }

    pub(crate) fn env_failed(&mut self, e: &crate::plat::Error) {
        self.env_creating = false;
        for t in &mut self.tabs {
            t.creating = false;
            t.loading = false;
        }
        self.modals.push(Modal::Msg(format!(
            "{}\n\n{e}",
            trf("Mesin web ({}) tidak bisa dijalankan. Pastikan sudah terpasang dan disk tidak penuh.", &[&engine::NAME])
        )));
    }

    pub(crate) fn open_new(&mut self, url: &str) {
        self.open_with(url, None);
    }

    pub(crate) fn open_with(&mut self, url: &str, burn: Option<Instant>) {
        let i = self.add_tab(url, "");
        self.tabs[i].burn = burn;
        // Letakkan di sebelah tab aktif, seperti browser lain.
        let t = self.tabs.remove(i);
        let at = if self.tabs.is_empty() { 0 } else { self.active + 1 };
        self.tabs.insert(at, t);
        self.activate(at);
    }

    pub(crate) fn navigate(&mut self, url: &str) {
        self.typed = false;
        self.hide_suggest();
        self.scroll = 0;
        if url.to_ascii_lowercase().starts_with("madify://") {
            self.cur().page = Page::from_url(url);
            self.entered_page();
        } else {
            let icon = self.icons.get(host_of(url)).cloned();
            let t = self.cur();
            t.page = Page::Web;
            t.url = url.into();
            t.title = host_of(url).into();
            t.icon = icon;
            t.loading = true;
            t.err = None;
            match &t.view {
                Some(v) => {
                    if !v.go(url) {
                        t.loading = false;
                        self.modals.push(Modal::Msg(format!("{}\n{url}", tr("Alamat tidak valid:"))));
                    }
                }
                None => self.ensure_view(self.active),
            }
        }
        self.focus_content();
    }

    pub(crate) fn open_page(&mut self, p: Page) {
        let url = p.info().map_or("madify://home", |x| x.1);
        if let Some(i) = self.tabs.iter().position(|t| t.page == p) {
            self.activate(i);
        } else if self.cur().page == Page::Home && self.cur().view.is_none() && self.cur().burn.is_none() {
            self.navigate(url);
        } else {
            self.open_new(url);
        }
    }

    pub(crate) fn view_ready(&mut self, id: u64, r: crate::plat::Result<ICoreWebView2Controller>) {
        let i = self.index(id);
        let ctl = match r {
            Ok(c) if id == engine::POP_ID => return self.ext_view(c),
            Ok(c) => c,
            Err(e) => {
                if let Some(i) = i {
                    self.view_failed(i, &e);
                }
                return;
            }
        };
        let (Some(i), Some(env)) = (i, &self.env) else {
            let _ = unsafe { ctl.Close() }; // tab sudah ditutup saat mesin masih disiapkan
            return;
        };
        match View::new(ctl, env, id) {
            Ok(mut v) => {
                v.bounds(self.content);
                v.show(false);
                let t = &mut self.tabs[i];
                v.mute(t.muted);
                let normal = t.burn.is_none();
                let url = t.url.clone();
                t.creating = false;
                t.shown = false;
                t.view = Some(v);
                // Ekstensi disiapkan sebelum halaman pertama dimuat.
                if normal && !std::mem::replace(&mut self.extension.synced, true) {
                    self.sync_exts();
                }
                let t = &mut self.tabs[i];
                if let Some(v) = &t.view {
                    v.go(&url);
                }
                if i == self.active && t.page == Page::Web && unsafe { GetFocus() } != self.edit {
                    self.focus_content();
                }
            }
            Err(e) => self.view_failed(i, &e),
        }
    }

    pub(crate) fn edit_text(&self) -> String {
        unsafe {
            let n = GetWindowTextLengthW(self.edit).max(0) as usize;
            let mut b = vec![0u16; n + 1];
            let n = GetWindowTextW(self.edit, &mut b) as usize;
            String::from_utf16_lossy(&b[..n])
        }
    }

    pub(crate) fn set_edit(&self, s: &str) {
        SETTING_TEXT.set(true);
        let _ = unsafe { SetWindowTextW(self.edit, &HSTRING::from(s)) };
        SETTING_TEXT.set(false);
    }

    pub(crate) fn select_edit_range(&self, start: usize, end: usize) {
        unsafe {
            SendMessageW(self.edit, 0x00B1 /* EM_SETSEL */, Some(WPARAM(start)), Some(LPARAM(end as isize)));
        }
    }

    /// Rentang terseleksi di EDIT dalam satuan UTF-16 (awal, akhir).
    pub(crate) fn edit_selection(&self) -> Option<(u32, u32)> {
        let mut start = 0u32;
        let mut end = 0u32;
        unsafe {
            SendMessageW(
                self.edit,
                0x00B0 /* EM_GETSEL */,
                Some(WPARAM(&mut start as *mut u32 as usize)),
                Some(LPARAM(&mut end as *mut u32 as isize)),
            );
        }
        Some((start, end))
    }

    /// Seluruh teks yang tampak di kotak alamat, termasuk akhiran saran yang
    /// terseleksi: teks kotak alamat apa adanya.
    pub(crate) fn visible_edit_text(&self) -> String {
        self.edit_text()
    }

    /// Apakah saran bisa diterima sekarang: teks saran ada dan akhirannya masih terseleksi.
    pub(crate) fn can_accept_completion(&self) -> bool {
        if self.completion_target.is_empty() {
            return false;
        }
        suffix_still_selected(&self.edit_text(), self.edit_selection(), &self.completion_target)
    }

    /// Terima saran: jadikan teks kotak alamat, kursor pindah ke ujung.
    pub(crate) fn accept_completion(&mut self) {
        if !self.can_accept_completion() {
            return;
        }
        let target = self.completion_target.clone();
        self.set_edit(&target);
        let end = target.encode_utf16().count();
        self.select_edit_range(end, end);
        self.last_typed = target.clone();
        self.last_all = target;
        self.completion.clear();
        self.completion_target.clear();
        self.completion_off = true;
        unsafe { let _ = SetFocus(Some(self.edit)); }
    }

    /// Tampilkan saran sebagai teks terseleksi di dalam EDIT, bukan teks gambar manual.
    pub(crate) fn show_completion_in_edit(&mut self, typed: &str) {
        if self.completion.is_empty() || self.completion_target.is_empty() {
            return;
        }
        let start = typed.encode_utf16().count();
        // completion_target kini berisi teks terlihat, jadi cukup cocokkan awalan.
        if self.completion_target.get(..typed.len()).is_none_or(|p| !p.eq_ignore_ascii_case(typed))
            || start >= self.completion_target.encode_utf16().count()
        {
            return;
        }
        let full = self.completion_target.clone();
        self.set_edit(&full);
        let end = full.encode_utf16().count();
        self.select_edit_range(start, end);
        // EN_CHANGE yang datang setelah pengisian teks harus mengulang saran,
        // tetapi tidak boleh memanggil completion untuk teks lengkap yang tadi terseleksi.
        let _ = unsafe { InvalidateRect(Some(self.edit), None, false) };
    }

    pub(crate) fn show_suggest(&mut self) {
        if self.sugg.is_empty() {
            self.hide_suggest();
            return;
        }
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
            let o = if self.cur().page == Page::Home { self.home_pill() } else { self.omni_rect(r.right) };
            let mut p = POINT { x: o.left, y: o.bottom + self.s(2) };
            let _ = ClientToScreen(self.hwnd, &mut p);
            let h = self.s(SUGG_H) * self.sugg.len() as i32;
            let _ = SetWindowPos(self.popup, Some(HWND_TOP), p.x, p.y, o.right - o.left, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(self.popup), None, false);
        }
    }

    pub(crate) fn hide_suggest(&mut self) {
        self.sugg.clear();
        self.sugg_sel = -1;
        self.completion.clear();
        self.completion_target.clear();
        self.completion_off = false;
        self.last_typed.clear();
        self.last_all.clear();
        let _ = unsafe { ShowWindow(self.popup, SW_HIDE) };
    }

    /// Ada saran lengkap yang bisa diterima sekarang (akhiran masih terseleksi)?
    pub fn has_completion(&self) -> bool {
        self.can_accept_completion()
    }

    pub(crate) fn on_env_ready(&mut self, r: crate::plat::Result<Env>) {
        match r {
            Ok(env) => {
                self.env_creating = false;
                self.env = Some(env);
                for i in 0..self.tabs.len() {
                    if std::mem::take(&mut self.tabs[i].creating) {
                        self.ensure_view(i);
                    }
                }
            }
            Err(e) => self.env_failed(&e),
        }
    }

    pub(crate) fn on_view_ready(&mut self, id: u64, r: crate::plat::Result<ICoreWebView2Controller>) -> bool {
        self.view_ready(id, r);
        true
    }

    pub(crate) fn on_engine_died(&mut self) -> bool {
        if self.env.take().is_some() {
            self.extension.pop = None;
            self.extension.synced = false;
            for t in &mut self.tabs {
                t.view = None;
                t.creating = false;
                t.shown = false;
                t.loading = false;
                t.audio = false;
            }
            self.page_full = false;
            let again = self.last_death.is_some_and(|d| d.elapsed() < Duration::from_secs(20));
            self.last_death = Some(Instant::now());
            if again {
                self.cur().page = Page::Home;
                self.modals.push(Modal::Msg(tr("Mesin web berhenti berulang kali. Tab dikembalikan ke home page.").into()));
            } else {
                self.entered_page();
            }
        }
        true
    }

    /// Bagikan halaman aktif: salin alamatnya ke papan klip lalu tunjukkan pemberitahuan.
    pub(crate) fn share_page(&mut self) {
        let t = &self.tabs[self.active];
        let url = match t.page {
            Page::Web => t.url.clone(),
            _ => String::new(),
        };
        if url.is_empty() {
            self.modals.push(Modal::Msg(tr("Buka halaman web dulu untuk membagikannya.").into()));
            return;
        }
        if !crate::services::clip::copy(&url) {
            self.modals.push(Modal::Msg(tr("Alamat halaman tidak bisa disalin ke papan klip.").into()));
            return;
        }
        self.modals.push(Modal::Msg(format!("{}\n{url}", tr("Alamat halaman sudah disalin, tempel di mana saja."))));
    }

    pub(crate) fn on_go(&mut self, t: String) -> bool {
        let u = store::resolve(&t, self.set.engine);
        self.open_new(&u);
        true
    }

    pub(crate) fn on_url_typed(&mut self) -> bool {
        self.typed = true;
        let all = self.edit_text();
        let sel = self.edit_selection();
        // Teks yang diketik pengguna: awalan sebelum akhiran yang terseleksi.
        let typed = match sel {
            Some((start, end)) if start < end && end as usize <= all.encode_utf16().count() => {
                let units: Vec<u16> = all.encode_utf16().collect();
                String::from_utf16_lossy(&units[..start as usize])
            }
            _ => all.clone(),
        };
        self.completion_off = decide_completion_off(&self.last_typed, &typed, &all, &self.last_all, self.completion_off);
        self.last_typed = typed.clone();
        self.last_all = all;
        self.sugg = suggest(&typed, &self.marks, &self.history, 7);
        self.sugg_sel = -1;
        match completion_decision(&typed, &self.marks, &self.history, self.completion_off) {
            Some((full, suffix)) => {
                self.completion_target = full;
                self.completion = suffix;
                self.show_completion_in_edit(&typed);
            }
            None => {
                self.completion_target.clear();
                self.completion.clear();
            }
        }
        self.show_suggest();
        false
    }

    pub(crate) fn on_url_enter(&mut self) -> bool {
        let selected = (self.sugg_sel >= 0 && (self.sugg_sel as usize) < self.sugg.len())
            .then(|| self.sugg[self.sugg_sel as usize].url.clone());
        let target = enter_target(&self.visible_edit_text(), selected.as_deref());
        if !target.trim().is_empty() && !self.typed_dns(&target) {
            let u = store::resolve(&target, self.set.engine);
            self.navigate(&u);
        }
        true
    }

    pub(crate) fn on_url_accept(&mut self) -> bool {
        self.accept_completion();
        false
    }

    pub(crate) fn on_url_esc(&mut self) -> bool {
        if self.sugg.is_empty() {
            self.typed = false;
            self.shown_url.1 = "\0".into();
            self.sync();
            if self.cur().page != Page::Home {
                self.focus_content();
            }
        }
        self.hide_suggest();
        true
    }

    pub(crate) fn on_url_arrow(&mut self, d: i32) -> bool {
        if !self.sugg.is_empty() {
            let n = self.sugg.len() as i32;
            self.sugg_sel = if self.sugg_sel < 0 && d < 0 { n - 1 } else { (self.sugg_sel + d).rem_euclid(n) };
            let u = self.sugg[self.sugg_sel as usize].url.clone();
            self.set_edit(&u);
            self.completion.clear();
            self.completion_target.clear();
            let end = u.encode_utf16().count();
            self.select_edit_range(end, end);
            unsafe { let _ = InvalidateRect(Some(self.popup), None, false); }
        }
        false
    }

    pub(crate) fn on_suggest_click(&mut self, y: i32) -> bool {
        let i = (y / self.s(SUGG_H)).max(0) as usize;
        if let Some(b) = self.sugg.get(i) {
            let u = b.url.clone();
            self.navigate(&u);
        }
        true
    }

    pub(crate) fn on_dom(&mut self, id: u64) -> bool {
        if let Some(v) = self.index(id).and_then(|i| self.tabs[i].view.as_ref()) {
            v.paper(0xffffff);
        }
        false
    }

    pub(crate) fn on_section(&mut self, i: usize) -> bool {
        self.section = i;
        self.open_page(Page::Settings);
        true
    }
}
