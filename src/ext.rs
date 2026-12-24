//! Ekstensi di aplikasi: daftar, tombol di toolbar, jendela kecil, dan halaman Ekstensi.
use super::ui::*;
use super::*;
use crate::crx::{self, Info};
use crate::engine::POP_ID;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};

fn yes() -> bool {
    true
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Saved {
    id: String,
    on: bool,
    /// Sudah dihapus pengguna, tetapi mesin web belum sempat melepasnya.
    #[serde(default)]
    gone: bool,
    /// Ikonnya tampil di toolbar atas. Ekstensi lama (tanpa field ini) ikut tampil.
    #[serde(default = "yes")]
    pin: bool,
}

pub struct Ext {
    pub(super) id: String,
    pub(super) on: bool,
    pub(super) gone: bool,
    pub(super) pin: bool,
    pub(super) info: Info,
    icon: Option<Image>,
}

/// Jendela kecil milik tombol ekstensi.
pub struct ExtPop {
    hwnd: HWND,
    url: String,
    view: Option<View>,
    right: i32,
    top: i32,
}

pub(super) struct State {
    pub(super) exts: Vec<Ext>,
    pub(super) pop: Option<ExtPop>,
    pub(super) busy: Option<String>,
    pub(super) synced: bool,
    pub(super) asked: Option<Instant>,
    pub(super) tx: std::sync::mpsc::Sender<crx::Msg>,
    pub(super) rx: std::sync::mpsc::Receiver<crx::Msg>,
}

impl State {
    pub(super) fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            exts: vec![],
            pop: None,
            busy: None,
            synced: false,
            asked: None,
            tx,
            rx,
        }
    }
}

impl Drop for ExtPop {
    fn drop(&mut self) {
        self.view = None;
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

pub(super) const SWITCH: u8 = 1;
pub(super) const REMOVE: u8 = 2;
pub(super) const INSTALL: u8 = 3;
pub(super) const SHOP: u8 = 4;
pub(super) const PUZZLE: u8 = 5;
pub(super) const OPTIONS: u8 = 6;
/// Klik ikon ekstensi di toolbar: buka jendela kecilnya.
pub(super) const OPEN: u8 = 7;
/// Sematkan / lepas ikon ekstensi dari toolbar.
pub(super) const PIN: u8 = 8;

/// Jalankan pekerjaan ekstensi di utas pemanggil; paniknya ditangkap dan diubah menjadi
/// pesan gagal supaya `ext_busy` tidak pernah terkunci selamanya.
fn run_job(f: impl FnOnce() -> Option<crx::Msg>) -> Option<crx::Msg> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Some(crx::Msg::Failed(String::from("terjadi kesalahan"))))
}

impl App {
    pub(super) fn load_exts(&mut self) {
        if self.private {
            return;
        }
        let list: Vec<Saved> = load(&self.dir, "ekstensi.json").unwrap_or_default();
        for s in list {
            // Pembaruan yang sudah diunduh dipasang di sini, selagi mesin web belum menyala.
            if !s.gone {
                let _ = crx::swap(&self.dir, &s.id);
            }
            let info = crx::read(&crx::folder(&self.dir, &s.id));
            let gone = s.gone || info.is_err();
            self.push_ext(s.id, s.on, gone, s.pin, info.unwrap_or_default());
        }
    }

    fn push_ext(&mut self, id: String, on: bool, gone: bool, pin: bool, info: Info) {
        let icon = info.icon.as_deref().and_then(Image::from_file);
        self.extension.exts.retain(|e| e.id != id);
        self.extension.exts.push(Ext {
            id,
            on,
            gone,
            pin,
            info,
            icon,
        });
    }

    fn save_exts(&mut self) {
        let v: Vec<Saved> = self
            .extension
            .exts
            .iter()
            .map(|e| Saved {
                id: e.id.clone(),
                on: e.on,
                gone: e.gone,
                pin: e.pin,
            })
            .collect();
        Self::store(
            &self.dir,
            &mut self.save_warned,
            &mut self.modals,
            "ekstensi.json",
            &v,
        );
    }

    /// Yang terpasang, dengan nomor urutnya di daftar.
    fn live_exts(&self) -> impl Iterator<Item = (usize, &Ext)> {
        self.extension
            .exts
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.gone)
    }

    /// Samakan ekstensi di mesin web dengan daftar kita. Butuh satu tab situs yang menyala.
    pub(super) fn sync_exts(&mut self) {
        if self.extension.exts.is_empty() || self.private {
            return;
        }
        let Some(v) = self
            .tabs
            .iter()
            .filter(|t| t.burn.is_none())
            .find_map(|t| t.view.as_ref())
        else {
            return;
        };
        v.sync_exts(
            self.extension
                .exts
                .iter()
                .map(|e| (e.id.clone(), crx::folder(&self.dir, &e.id), e.on, e.gone))
                .collect(),
        );
    }

    fn ext_job(&mut self, f: impl FnOnce() -> Option<crx::Msg> + Send + 'static) {
        let (tx, hwnd) = (self.extension.tx.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            // Panik di utas pekerja tidak boleh membuat `ext_busy` terkunci selamanya:
            // tangkap, lalu tetap kirim pesan gagal agar `ext_msg` membersihkan `ext_busy`.
            let m = run_job(f);
            if let Some(m) = m {
                let _ = tx.send(m);
                let _ =
                    unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_EXT, WPARAM(0), LPARAM(0)) };
            }
        });
    }

    /// Paket ekstensi (`.crx`) yang ditangkap saat mulai diunduh tidak masuk ke halaman
    /// Unduhan: alurnya sama dengan tombol "Pasang di Madify" di Chrome Web Store, hanya
    /// saja paketnya sudah diunduh mesin ke folder data sehingga tidak diunduh dua kali.
    pub(super) fn crx_download(&mut self, id: String) {
        if self.live_exts().any(|(_, e)| e.id == id) {
            return self.open_page(Page::Extensions);
        }
        if self.extension.busy.is_some() {
            return;
        }
        self.extension.busy = Some(id.clone());
        let (dir, path) = (self.dir.clone(), crx::download_path(&self.dir, &id));
        self.ext_job(move || {
            let raw = std::fs::read(&path).map_err(|e| e.to_string());
            // Paket sekali pakai: setelah dibaca, tidak perlu disimpan di folder data.
            let _ = std::fs::remove_file(&path);
            Some(match raw.and_then(|raw| crx::install(&dir, &id, &raw)) {
                Ok(i) => crx::Msg::Ready(id, i),
                Err(e) => crx::Msg::Failed(e),
            })
        });
    }

    /// Cari versi baru ekstensi sekali sehari.
    pub(super) fn refresh_exts(&mut self) {
        let due = self
            .extension
            .asked
            .is_none_or(|t| t.elapsed() > Duration::from_secs(24 * 3600));
        if self.private || !self.set.updates || !due || self.extension.exts.iter().all(|e| e.gone) {
            return;
        }
        self.extension.asked = Some(Instant::now());
        let (dir, list) = (
            self.dir.clone(),
            self.live_exts()
                .map(|(_, e)| (e.id.clone(), e.info.clone()))
                .collect::<Vec<_>>(),
        );
        self.ext_job(move || {
            list.iter().for_each(|(id, i)| crx::refresh(&dir, id, i));
            None
        });
    }

    pub(super) fn ext_msg(&mut self) {
        while let Ok(m) = self.extension.rx.try_recv() {
            self.extension.busy = None;
            match m {
                crx::Msg::Ready(id, info) => self.modals.push(Modal::AskExt(id, info)),
                crx::Msg::Failed(e) => self.modals.push(Modal::Msg(format!(
                    "{}\n\n{e}",
                    tr("Ekstensi tidak bisa dipasang.")
                ))),
            }
        }
    }

    pub(super) fn ext_event(&mut self, ev: ExtEv) {
        match ev {
            ExtEv::Install(id) => {
                let (dir, key) = (self.dir.clone(), id.clone());
                if let Err(e) = crx::swap(&dir, &key) {
                    self.modals.push(Modal::Msg(format!(
                        "{}\n\n{e}",
                        tr("Ekstensi tidak bisa dipasang.")
                    )));
                    return;
                }
                match crx::read(&crx::folder(&dir, &key)) {
                    Ok(info) => self.push_ext(id, true, false, true, info),
                    Err(e) => return self.modals.push(Modal::Msg(e)),
                }
                self.save_exts();
                self.sync_exts();
            }
            ExtEv::Added(id, r) => {
                let name = self
                    .extension
                    .exts
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| e.info.name.clone())
                    .unwrap_or_default();
                match r {
                    Ok(true) => self.modals.push(Modal::Msg(trf("{} sudah terpasang. Muat ulang halaman yang sudah terbuka supaya ikut berjalan di sana.", &[&name]))),
                    Ok(false) => {}
                    Err(e) => {
                        self.extension.exts.retain(|e| e.id != id);
                        self.save_exts();
                        let _ = std::fs::remove_dir_all(crx::folder(&self.dir, &id));
                        self.modals.push(Modal::Msg(format!("{} {name}\n\n{e}", tr("Ekstensi tidak bisa dipasang."))));
                    }
                }
            }
            ExtEv::Gone(id) => {
                self.extension.exts.retain(|e| e.id != id);
                self.save_exts();
                let _ = std::fs::remove_dir_all(crx::folder(&self.dir, &id));
                crx::discard(&self.dir, &id);
            }
            ExtEv::Remove(id) => {
                if let Some(e) = self.extension.exts.iter_mut().find(|e| e.id == id) {
                    e.gone = true;
                    e.icon = None;
                }
                self.save_exts();
                self.sync_exts();
            }
            ExtEv::Open(id) => self.open_ext(&id),
            ExtEv::Pin(id) => {
                if let Some(e) = self.extension.exts.iter_mut().find(|e| e.id == id) {
                    e.pin = !e.pin;
                }
                self.save_exts();
            }
            ExtEv::Switch(id) => {
                if let Some(e) = self
                    .extension
                    .exts
                    .iter_mut()
                    .find(|e| e.id == id && !e.gone)
                {
                    e.on = !e.on;
                }
                self.save_exts();
                self.sync_exts();
            }
            ExtEv::Confirm(id) => self.modals.push(Modal::AskExtGone(id)),
            ExtEv::Blur(h) => {
                if self
                    .extension
                    .pop
                    .as_ref()
                    .is_some_and(|p| p.hwnd.0 as isize == h)
                {
                    self.extension.pop = None;
                }
            }
            ExtEv::Size(w, h) => self.size_ext(w, h),
        }
    }

    pub(super) fn ext_act(&mut self, i: usize, what: u8) {
        match what {
            INSTALL => {
                let Some(id) = crx::store_id(&self.cur().url).map(String::from) else {
                    return;
                };
                if self.live_exts().any(|(_, e)| e.id == id) {
                    return self.open_page(Page::Extensions);
                }
                if self.extension.busy.is_some() {
                    return;
                }
                self.extension.busy = Some(id.clone());
                let dir = self.dir.clone();
                self.ext_job(move || {
                    Some(match crx::fetch(&dir, &id) {
                        Ok(i) => crx::Msg::Ready(id, i),
                        Err(e) => crx::Msg::Failed(e),
                    })
                });
            }
            SHOP => self.open_new(crx::STORE),
            PUZZLE => self.modals.push(Modal::ExtMenu),
            OPEN => {
                if let Some(id) = self
                    .extension
                    .exts
                    .get(i)
                    .filter(|e| !e.gone)
                    .map(|e| e.id.clone())
                {
                    self.open_ext(&id);
                }
            }
            _ => {
                let Some(e) = self.extension.exts.get_mut(i).filter(|e| !e.gone) else {
                    return;
                };
                let id = e.id.clone();
                match what {
                    SWITCH => {
                        e.on = !e.on;
                        self.save_exts();
                        self.sync_exts();
                    }
                    PIN => {
                        e.pin = !e.pin;
                        self.save_exts();
                    }
                    REMOVE => self.modals.push(Modal::AskExtGone(id)),
                    OPTIONS => {
                        let u = format!("chrome-extension://{id}/{}", e.info.options);
                        self.open_new(&u);
                    }
                    _ => {}
                }
            }
        }
    }

    fn open_ext(&mut self, id: &str) {
        let Some(e) = self.extension.exts.iter().find(|e| e.id == id && !e.gone) else {
            return;
        };
        let page = if e.info.popup.is_empty() {
            &e.info.options
        } else {
            &e.info.popup
        };
        if page.is_empty() || !e.on {
            return self.open_page(Page::Extensions);
        }
        let url = format!("chrome-extension://{id}/{page}");
        let env = self.env.clone().filter(|_| !e.info.popup.is_empty());
        let Some(env) = env else {
            return self.open_new(&url);
        };
        let at = self
            .hits
            .iter()
            .rev()
            .find(|h| h.1 == Hit::Ext(0, PUZZLE))
            .or_else(|| self.hits.iter().rev().find(|h| h.1 == Hit::Menu))
            .map_or(RECT::default(), |h| h.0);
        let mut p = POINT {
            x: at.right,
            y: at.bottom + self.s(6),
        };
        let (w, h) = (self.s(360), self.s(420));
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
            let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                crate::EXTWIN,
                None,
                WS_POPUP,
                p.x - w,
                p.y,
                w,
                h,
                Some(self.hwnd),
                None,
                None,
                None,
            ) else {
                return;
            };
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &round as *const _ as *const _,
                4,
            );
            self.extension.pop = Some(ExtPop {
                hwnd,
                url,
                view: None,
                right: p.x,
                top: p.y,
            });
            let _ = ShowWindow(hwnd, SW_SHOW);
            if let Err(e) = engine::create_view(&env, hwnd, POP_ID, false) {
                self.extension.pop = None;
                self.modals.push(Modal::Msg(format!(
                    "{}\n\n{e}",
                    tr("Halaman tidak bisa dibuka.")
                )));
            }
        }
    }

    pub(super) fn ext_view(&mut self, ctl: ICoreWebView2Controller) {
        let (Some(p), Some(env)) = (&mut self.extension.pop, &self.env) else {
            let _ = unsafe { ctl.Close() };
            return;
        };
        if let Ok(mut v) = View::new(ctl, env, POP_ID) {
            let mut r = RECT::default();
            let _ = unsafe { GetClientRect(p.hwnd, &mut r) };
            v.bounds(r);
            v.show(true);
            v.go(&p.url);
            v.focus();
            p.view = Some(v);
        }
    }

    pub(super) fn ext_loaded(&mut self) {
        if let Some(v) = self.extension.pop.as_ref().and_then(|p| p.view.as_ref()) {
            v.measure(120);
            v.measure(900);
        }
    }

    /// Sesuaikan jendela dengan isi halamannya, dengan batas yang sama seperti Chrome.
    fn size_ext(&mut self, w: i32, h: i32) {
        let (w, h) = (self.s(w.clamp(240, 800)), self.s(h.clamp(80, 600)));
        let Some(p) = &self.extension.pop else { return };
        let left = unsafe {
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(
                MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST),
                &mut mi,
            );
            (p.right - w).max(mi.rcWork.left)
        };
        let _ = unsafe {
            SetWindowPos(
                p.hwnd,
                None,
                left,
                p.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        if let Some(v) = &p.view {
            v.bounds(rect(0, 0, w, h));
        }
    }

    // ---- tampilan ----

    /// Lebar gugus ekstensi di toolbar: tombol puzzle + satu ikon per ekstensi tersemat.
    pub(super) fn ext_w(&self) -> i32 {
        if self.live_exts().next().is_some() {
            self.s(38) + self.ext_bar().len() as i32 * self.s(34)
        } else {
            0
        }
    }

    /// Ekstensi yang ikonnya tampil di toolbar (tersemat), dengan nomor urut dan status aktif.
    pub(super) fn ext_bar(&self) -> Vec<(usize, bool)> {
        self.live_exts()
            .filter(|(_, e)| e.pin)
            .map(|(i, e)| (i, e.on))
            .collect()
    }

    /// Ikon asli ekstensi ke-i, bila berhasil dimuat dari manifest.
    pub(super) fn ext_icon(&self, i: usize) -> Option<&Image> {
        self.extension.exts.get(i).and_then(|e| e.icon.as_ref())
    }

    /// Data satu ekstensi untuk menu klik-kanan: (id, nama, aktif, tersemat).
    pub(super) fn ext_at(&self, i: usize) -> Option<(String, String, bool, bool)> {
        self.extension
            .exts
            .get(i)
            .filter(|e| !e.gone)
            .map(|e| (e.id.clone(), e.info.name.clone(), e.on, e.pin))
    }

    /// Tombol pasang di kotak alamat, saat halaman ekstensi di Chrome Web Store terbuka.
    pub(super) fn ext_offer(&self) -> Option<&'static str> {
        let t = &self.tabs[self.active];
        if self.private || t.page != Page::Web {
            return None;
        }
        let id = crx::store_id(&t.url)?;
        Some(if self.live_exts().any(|(_, e)| e.id == id) {
            "Terpasang"
        } else if self.extension.busy.is_some() {
            "Mengunduh…"
        } else {
            "Pasang di Madify"
        })
    }

    pub(super) fn ext_items(&self) -> Vec<(String, String, bool)> {
        self.live_exts()
            .map(|(_, e)| (e.id.clone(), e.info.name.clone(), e.on))
            .collect()
    }

    pub(super) fn paint_exts(&mut self, buf: &Surface) {
        let c = Canvas::new(buf.dc);
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let area = self.content;
        let (ga, gb) = self.grad();
        c.fill(&area, k.page);
        let w = s(860).min(area.right - s(40));
        let x = (area.right - w) / 2;
        let rh = s(82);
        let list: Vec<usize> = self.live_exts().map(|(i, _)| i).collect();
        self.scroll_max = (s(150) + list.len() as i32 * rh - (area.bottom - area.top)).max(0);
        let y0 = area.top + s(20) - self.scroll;
        let hero = rect(x, y0, w, s(104));
        self.hero(
            &c,
            hero,
            tr("Ekstensi"),
            &trf("{} terpasang", &[&list.len()]),
            "\u{EA86}",
        );
        let bw = c.text_width("Chrome Web Store", &self.fonts.semi) + s(62);
        self.pill(
            &c,
            rect(hero.right - s(168) - bw, y0 + s(33), bw, s(38)),
            "\u{E719}",
            "Chrome Web Store",
            Hit::Ext(0, SHOP),
            false,
        );
        let y1 = y0 + s(120);
        if list.is_empty() {
            let m = if self.private {
                "Ekstensi tidak berjalan di jendela privat."
            } else {
                "Belum ada ekstensi. Buka Chrome Web Store, pilih satu, lalu klik Pasang di Madify."
            };
            self.empty(&c, rect(x, y1, w, s(160)), "\u{EA86}", tr(m));
        }
        for (at, i) in list.into_iter().enumerate() {
            let r = rect(x, y1 + at as i32 * rh, w, rh - s(10));
            if r.top > area.bottom {
                break;
            }
            if r.bottom < area.top {
                continue;
            }
            self.card(&c, &r, 0.0);
            let (on, name, about, more) = {
                let e = &self.extension.exts[i];
                (
                    e.on,
                    format!("{}  {}", e.info.name, e.info.version),
                    e.info.about.clone(),
                    !e.info.options.is_empty(),
                )
            };
            let cy = (r.top + r.bottom) / 2;
            match &self.extension.exts[i].icon {
                Some(m) => c.image(m, &rect(x + s(18), cy - s(18), s(36), s(36))),
                None => self.chip(&c, x + s(18), cy, s(36), "\u{EA86}"),
            }
            let mut end = r.right - s(18);
            let t = rect(end - s(46), cy - s(13), s(46), s(26));
            if on {
                c.round2(&t, s(13), ga, gb);
            } else {
                c.round(&t, s(13), op(lerp(k.hover, k.dim, 0.35)));
            }
            c.round(
                &rect(
                    t.left + if on { s(23) } else { s(3) },
                    t.top + s(3),
                    s(20),
                    s(20),
                ),
                s(10),
                0xffff_ffff,
            );
            self.hits.push((inset(&t, -s(6)), Hit::Ext(i, SWITCH)));
            end = t.left - s(12);
            self.button(
                &c,
                rect(end - s(34), cy - s(17), s(34), s(34)),
                "\u{E74D}",
                Hit::Ext(i, REMOVE),
                true,
                Some(k.dim),
            );
            end -= s(38);
            if more && on {
                self.button(
                    &c,
                    rect(end - s(34), cy - s(17), s(34), s(34)),
                    "\u{E713}",
                    Hit::Ext(i, OPTIONS),
                    true,
                    Some(k.dim),
                );
                end -= s(38);
            }
            let pinned = self.extension.exts[i].pin;
            let pc = if pinned { self.ac() } else { k.dim };
            self.button(
                &c,
                rect(end - s(34), cy - s(17), s(34), s(34)),
                "\u{E718}",
                Hit::Ext(i, PIN),
                true,
                Some(pc),
            );
            end -= s(38);
            let l = x + s(70);
            c.text(
                &name,
                &RECT {
                    left: l,
                    top: cy - s(22),
                    right: end - s(8),
                    bottom: cy,
                },
                &self.fonts.bold,
                if on { k.text } else { k.dim },
                LEFT,
            );
            c.text(
                &about,
                &RECT {
                    left: l,
                    top: cy,
                    right: end - s(8),
                    bottom: cy + s(20),
                },
                &self.fonts.small,
                k.dim,
                LEFT,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B7: panik di pekerjaan ekstensi tidak boleh membuat `ext_busy` terkunci;
    /// kegagalannya harus datang sebagai pesan gagal yang membersihkannya.
    #[test]
    fn panik_jadi_pesan_gagal() {
        let m = run_job(|| -> Option<crx::Msg> { panic!("meledak") });
        assert!(matches!(m, Some(crx::Msg::Failed(s)) if s == "terjadi kesalahan"));
    }

    #[test]
    fn pekerjaan_normal_tetap_lewat() {
        assert!(run_job(|| None).is_none());
        let m = run_job(|| Some(crx::Msg::Failed(String::from("x"))));
        assert!(matches!(m, Some(crx::Msg::Failed(s)) if s == "x"));
    }

    /// Paket ekstensi yang ditangkap lewat DownloadStarting: ekstensi yang sudah terpasang
    /// membuka halaman Ekstensi alih-alih memasang ulang, dan paket yang berkasnya belum
    /// ada tidak membuat `ext_busy` terkunci.
    #[test]
    fn tangkap_crx_membuka_halaman_ekstensi() {
        let mut a = super::super::tests::app();
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        a.tabs.push(super::super::tests::tab(1, "https://a.test/"));
        a.extension.exts.push(Ext {
            id: id.into(),
            on: true,
            gone: false,
            pin: false,
            info: Info::default(),
            icon: None,
        });
        a.crx_download(id.into());
        // Tidak diunduh ulang: `ext_busy` tetap kosong dan unduhan tidak hilang ke halaman Unduhan.
        assert!(a.extension.busy.is_none());
        assert!(a.dls.items.is_empty());
        // Alurnya membuka halaman Ekstensi, bukan memasang ulang.
        assert!(a.tabs.iter().any(|t| t.page == Page::Extensions));
    }

    /// Paket yang belum ada berkasnya tidak boleh membuat `ext_busy` terkunci selamanya.
    #[test]
    fn tangkap_crx_berkas_hilang_jadi_pesan_gagal() {
        let mut a = super::super::tests::app();
        a.crx_download("ddkjiahejlhfcafbddmgiahcphecmpfh".into());
        assert!(a.extension.busy.is_some());
        // Pekerjaan di thread lain akan mengirim pesan gagal; `ext_msg` yang membersihkannya.
        let m = a.extension.rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(m, crx::Msg::Failed(_)));
    }
}
