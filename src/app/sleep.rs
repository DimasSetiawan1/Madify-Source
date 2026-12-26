use super::*;

/// Keputusan murni untuk `tick()`: kapan tab ditidurkan (1) dan kapan view-nya dilepas (2).
/// Tanpa menyentuh mesin, supaya bisa diuji di luar WebView2.
pub(crate) struct SleepPolicy {
    pub(crate) sleep: Duration,
    pub(crate) drop_after: Duration,
    pub(crate) discard: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SleepAction { ResetAge, Suspend, DropView }

impl SleepPolicy {
    /// `over` = memakai memori di atas batas, jadi tab lain ditidurkan lebih cepat.
    pub(crate) fn new(set: &Settings, total: u64) -> Self {
        let over = set.mem_limit > 0 && total > set.mem_limit;
        let sleep_secs = if over { set.sleep_secs.min(5) } else { set.sleep_secs };
        Self { sleep: Duration::from_secs(sleep_secs), drop_after: Duration::from_secs(set.discard_min * 60), discard: set.discard_min > 0 }
    }

    /// `view` = (punya view, sedang tidur); dipisah dari `Tab` supaya bisa diuji tanpa mesin.
    /// Tab tanpa view dilewati, kecuali tab yang sedang tampil/bersuara/mengunduh/memuat:
    /// umur `seen`-nya tetap di-reset seperti kode lama.
    pub(crate) fn act(&self, t: &Tab, view: (bool, bool), active: bool, idle: Duration) -> Vec<SleepAction> {
        if t.shown || t.audio || t.pip || t.downloads > 0 || t.loading {
            return vec![SleepAction::ResetAge];
        }
        let (has_view, suspended) = view;
        if !has_view {
            return Vec::new();
        }
        let mut actions = Vec::new();
        if !suspended && idle >= self.sleep {
            actions.push(SleepAction::Suspend);
        }
        if self.discard && idle >= self.drop_after && !active {
            actions.push(SleepAction::DropView);
        }
        actions
    }
}

/// Indeks Tab Bara yang waktunya habis dan tidak sedang mengunduh, untuk ditutup.
pub(crate) fn burn_due(tabs: &[Tab], now: Instant) -> Option<usize> {
    tabs.iter().position(|t| t.downloads == 0 && t.burn.is_some_and(|b| b <= now))
}

pub(crate) fn keep_wallpaper(minimized: bool, intro_showing: bool, page: Page) -> bool {
    !minimized && (intro_showing || page == Page::Home)
}

/// Kotak alamat native (EDIT) harus tampil saat pengguna mengeditnya — di halaman mana pun,
/// termasuk beranda, karena di sana kotak itu yang menampilkan teks pil tengah.
pub(crate) fn edit_want(editing: bool, bar_hidden: bool, side_tabs: bool) -> bool {
    editing && !bar_hidden && !side_tabs
}

impl App {
    /// Memori seluruh proses, dalam MB.
    pub(crate) fn mem_total(&self) -> u64 {
        self.mem.iter().map(|m| m.1).sum::<u64>() / 1_048_576
    }
    /// Pemakaian memori terhadap batas, 0 sampai 1.
    pub(crate) fn heat(&self) -> f32 {
        let limit = if self.set.mem_limit == 0 { 800 } else { self.set.mem_limit };
        (self.mem_total() as f32 / limit as f32).clamp(0.0, 1.0)
    }
    pub(crate) fn sleepable(&self) -> usize {
        self.tabs.iter().filter(|t| t.can_sleep()).count()
    }

    pub(crate) fn drive(&mut self) {
        self.side_timers();
        let ms = match self.moving() {
            false => 0,
            true if self.easing() => 15,
            true => 33, // hanya lingkaran muat: cukup 30 gambar per detik
        };
        if ms != self.anim_ms {
            self.anim_ms = ms;
            unsafe {
                if ms == 0 {
                    let _ = KillTimer(Some(self.hwnd), 2);
                } else {
                    SetTimer(Some(self.hwnd), 2, ms, None);
                }
            }
        }
    }

    /// Timer yang hidup hanya bila perlu: unduhan (3) dan intipan layar penuh (4).
    pub(crate) fn side_timers(&mut self) {
        let want = (self.dl_running(), self.user_full);
        for (id, ms, on, was) in [(3, 250, want.0, self.timers.0), (4, 120, want.1, self.timers.1)] {
            unsafe {
                if on && !was {
                    SetTimer(Some(self.hwnd), id, ms, None);
                } else if was && !on {
                    let _ = KillTimer(Some(self.hwnd), id);
                }
            }
        }
        self.timers = want;
    }

    pub(crate) fn fuse(&self) -> Instant {
        Instant::now() + Duration::from_secs(self.set.burn_min * 60)
    }

    pub(crate) fn tick(&mut self) -> bool {
        self.save_all();
        self.sync_dls();
        let mut changed = self.burn_out();
        if !self.minimized {
            let before = self.mem_total();
            self.mem = engine::memory_report(self.env.as_ref());
            changed |= before != self.mem_total();
        }
        // Lava berubah hanya bila bergeser jelas, supaya wallpaper tidak dilukis bolak-balik.
        let level = self.heat() * 4.0;
        if (level - self.lava as f32).abs() > 0.65 {
            self.lava = level.round() as i32;
        }
        let total = self.mem_total();
        if let Some((before, saved, at)) = &mut self.doused {
            if saved.is_none() && at.elapsed() > Duration::from_millis(2500) {
                *saved = Some(before.saturating_sub(total));
                changed = true;
            } else if at.elapsed() > Duration::from_secs(12) {
                self.doused = None;
                changed = true;
            }
        }
        let policy = SleepPolicy::new(&self.set, total);
        for (i, t) in self.tabs.iter_mut().enumerate() {
            let idle = t.seen.elapsed();
            let view = (t.view.is_some(), t.view.as_ref().is_some_and(|v| v.suspended));
            for action in policy.act(t, view, i == self.active, idle) {
                match action {
                SleepAction::ResetAge => t.seen = Instant::now(),
                SleepAction::Suspend => {
                    if let Some(v) = &mut t.view {
                        v.suspend();
                    }
                    changed = true;
                }
                SleepAction::DropView => {
                    // Tab tidur yang melewati batas dilepas total dari memori.
                    t.view = None;
                    t.back = false;
                    t.fwd = false;
                    changed = true;
                }
                }
            }
        }
        if !keep_wallpaper(self.minimized, self.intro.is_some(), self.tabs[self.active].page) {
            self.wall = None; // bitmap wallpaper hanya disimpan selama home page dipakai
        }
        if self.minimized || self.intro.is_none() && self.tabs[self.active].page != Page::Settings {
            self.thumbs.clear();
            self.own_thumb = None;
        }
        let m = unsafe { GetLocalTime() }.wMinute;
        if m != std::mem::replace(&mut self.minute, m) && self.tabs[self.active].page == Page::Home {
            changed = true;
        }
        changed
    }

    /// Tutup Tab Bara yang waktunya habis. Tab yang sedang mengunduh menunggu unduhannya selesai.
    pub(crate) fn burn_out(&mut self) -> bool {
        self.sync_dls();
        while let Some(i) = burn_due(&self.tabs, Instant::now()) {
            if self.tabs.len() == 1 {
                self.add_tab("madify://home", "");
            }
            self.close(i, true);
        }
        self.tabs.iter().any(|t| t.burn.is_some()) && !self.minimized
    }

    pub(crate) fn on_douse(&mut self) -> bool {
        let mut n = 0;
        for t in self.tabs.iter_mut().filter(|t| t.can_sleep()) {
            if let Some(v) = &mut t.view {
                v.suspend();
                n += 1;
            }
        }
        self.doused = Some((self.mem_total(), if n == 0 { Some(0) } else { None }, Instant::now()));
        true
    }

    pub(crate) fn on_refuel(&mut self, id: u64) -> bool {
        let end = self.fuse();
        if let Some(i) = self.index(id) {
            self.tabs[i].burn = Some(end);
        }
        true
    }
}
