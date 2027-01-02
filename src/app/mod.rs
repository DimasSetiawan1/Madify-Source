//! State aplikasi, penanganan kejadian, dan gambar antarmuka.
//!
//! Aturan penting: semua kejadian masuk antrean dan diproses satu per satu di `drain`.
//! Menu dan dialog (yang memutar message loop sendiri) dijalankan sebagai `Modal`
//! setelah pinjaman `APP` dilepas, sehingga tidak ada pinjaman ganda.
pub(crate) use crate::engine::{self, Env, View};
pub(crate) use crate::gfx::*;
pub(crate) use crate::google::Account;
pub(crate) use crate::lang::{self, tr, trf};
pub(crate) use crate::update;
pub(crate) use crate::scene;
pub(crate) use crate::store::{self, *};
pub(crate) use crate::gfx_tokens::*;
pub(crate) use std::cell::{Cell, RefCell};
pub(crate) use std::collections::{HashMap, VecDeque};
pub(crate) use std::path::PathBuf;
pub(crate) use std::rc::Rc;
pub(crate) use std::time::{Duration, Instant};
// Tipe mesin web: di Windows alias asli WebView2, di OS lain placeholder dari `engine`.
pub(crate) use crate::engine::{Controller as ICoreWebView2Controller, DownloadOp as ICoreWebView2DownloadOperation};
// Geometri berasal dari lapisan platform, bukan dari crate `windows`. Di Windows
// `plat::Rect` adalah alias tipe asli Win32, jadi ini nol perubahan perilaku;
// di OS lain tipe yang sama didefinisikan sendiri di `src/plat.rs`.
// Impor eksplisit di bawah menang atas glob-import dari crate `windows`.
pub(crate) use crate::plat::{Point as POINT, Rect as RECT};
#[cfg(windows)]
pub(crate) use windows::core::{w, HSTRING};
#[cfg(windows)]
pub(crate) use windows::Win32::Foundation::*;
#[cfg(windows)]
pub(crate) use windows::Win32::Graphics::Gdi::*;
#[cfg(windows)]
pub(crate) use windows::Win32::System::SystemInformation::GetLocalTime;
#[cfg(windows)]
pub(crate) use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
#[cfg(windows)]
pub(crate) use windows::Win32::UI::Controls::SetWindowTheme;
#[cfg(windows)]
pub(crate) use windows::Win32::UI::Input::KeyboardAndMouse::*;
#[cfg(windows)]
pub(crate) use windows::Win32::UI::WindowsAndMessaging::*;
// Di OS lain: pengganti tipe, konstanta, dan fungsi jendela Win32 dari `plat::win`.
#[cfg(not(windows))]
pub(crate) use crate::plat::win::*;
#[cfg(not(windows))]
pub(crate) use crate::w;

use crate::services::{dl, ext, intro};
use crate::ui;

thread_local! {
    pub static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    pub(crate) static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    pub static MAIN: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// Benar selama teks kotak alamat diubah oleh program, bukan pengguna.
    pub static SETTING_TEXT: Cell<bool> = const { Cell::new(false) };
    /// Layar penuh sedang aktif, jadi Esc berarti keluar darinya.
    pub(crate) static FULL: Cell<bool> = const { Cell::new(false) };
    /// Warna teks, latar, dan kuas kotak alamat. Terpisah dari `APP` karena Windows
    /// memintanya juga saat `APP` sedang dipinjam (kalau gagal, kotaknya jadi putih).
    pub static EDIT_COLORS: Cell<(COLORREF, COLORREF, HBRUSH)> =
        const { Cell::new((COLORREF(0), COLORREF(0), HBRUSH(std::ptr::null_mut()))) };
    /// Kotak alamat sedang duduk di pil beranda: latarnya tembus, digambar dari frame utama
    /// (`App::frame`) supaya menyatu dengan pil. Terpisah dari `APP` karena `WM_CTLCOLOREDIT`
    /// datang saat `APP` sedang dipinjam.
    pub static EDIT_CLEAR: Cell<bool> = const { Cell::new(false) };
}

pub const WM_DRAIN: u32 = WM_APP + 1;
/// Dikirim thread pelukis saat wallpaper selesai.
pub const WM_SCENE: u32 = WM_APP + 2;
/// Dikirim thread login Google saat selesai.
pub const WM_LOGIN: u32 = WM_APP + 3;
/// Dikirim thread pembaruan saat ada kabar.
pub const WM_UPDATE: u32 = WM_APP + 4;
/// Dikirim thread ekstensi saat unduhannya selesai.
pub const WM_EXT: u32 = WM_APP + 5;
pub(crate) type Painted = (String, i32, i32, Vec<u32>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    NewTab, CloseTab, Reopen, NextTab, PrevTab, TabN(usize), FocusUrl, Reload, Back, Forward,
    Star, History, Bookmarks, Downloads, Settings, Memory, Private, ToggleBar, Fullscreen, Print,
    ZoomIn, ZoomOut, ZoomReset, Quit, Burn, Unfull, Share,
    Pip, SideTabs, Extensions, Reader,
}

pub enum ExtEv {
    /// Pengguna setuju memasang ekstensi yang sudah disiapkan.
    Install(String),
    /// Mesin selesai memuatnya, atau menolaknya.
    Added(String, crate::plat::Result<bool>),
    Remove(String),
    Gone(String),
    Open(String),
    /// Sematkan / lepas ikon ekstensi dari toolbar.
    Pin(String),
    /// Nyalakan atau matikan ekstensi.
    Switch(String),
    /// Minta konfirmasi sebelum menghapus ekstensi.
    Confirm(String),
    /// Jendela kecilnya ditinggalkan.
    Blur(isize),
    Size(i32, i32),
}

pub enum Ev {
    EnvReady(crate::plat::Result<Env>),
    ViewReady(u64, crate::plat::Result<ICoreWebView2Controller>),
    EngineDied,
    Title(u64, String),
    Source(u64, String, bool),
    Loading(u64),
    /// Selesai dimuat: berhasil atau tidak, dan kode galat mesin.
    Loaded(u64, bool, i32),
    Nav(u64, bool, bool),
    Favicon(u64, Option<Image>, Vec<u8>),
    Audio(u64, bool),
    Download(u64, i32),
    PageFullscreen(u64, bool),
    OpenTab(u64, String),
    CloseTab(u64),
    ForceClose(u64),
    CloseOthers(u64),
    Duplicate(u64),
    Mute(u64),
    Pin(u64),
    Group(u64, u8),
    GroupMenu(u64),
    NewGroup(u64),
    Recolor(u8, u8),
    RenameGroup(u8),
    Collapse(u8),
    DelBookmark(usize),
    DelHistory(usize),
    Wallpaper(String),
    PickedImage(PathBuf),
    ClearHistory,
    ClearData,
    Cmd(Cmd),
    Go(String),
    Size(bool),
    Moved,
    Dpi(u32),
    Focus,
    Save,
    Tick,
    SceneReady,
    MouseDown(i32, i32, u8),
    MouseUp(i32, i32),
    MouseMove(i32, i32, bool),
    MouseLeave,
    Wheel(i32),
    UrlTyped,
    UrlEnter,
    UrlTab,
    /// Terima saran dengan panah kanan (kursor pindah ke ujung).
    UrlAccept,
    UrlEsc,
    UrlArrow(i32),
    UrlBlur,
    SuggestClick(i32),
    Anim,
    Theme,
    /// Tidurkan semua tab lain sekarang.
    Douse,
    /// Buka pengaturan pada bagian tertentu.
    Section(usize),
    /// Isi ulang waktu Tab Bara.
    Refuel(u64),
    PickImage,
    ForceQuit,
    PopMove(i32, i32),
    PopClick(i32, i32),
    PopKey(u16),
    PopBlur,
    DlNew(u64, ICoreWebView2DownloadOperation),
    /// Unduhan yang ternyata paket ekstensi (.crx): id-nya, untuk dipasang lewat alur ekstensi.
    CrxDownload(String),
    DlTick,
    LoginDone,
    Update,
    /// Isi halaman pertama sudah ada: latar kembali ke putih bawaan web.
    Dom(u64),
    /// Periksa apakah kursor menyentuh tepi atas saat layar penuh.
    Peek,
    Key(u16),
    /// Hasil picture-in-picture: menyala, atau dimatikan. Keduanya salah berarti gagal.
    Pip(u64, bool, bool),
    /// Impor bookmark dari berkas browser lain.
    Import(PathBuf),
    Ext(ExtEv),
    ExtMsg,
    /// Satu perintah dari CLI (lihat `ipc`).
    Ipc(serde_json::Value),
    /// Hasil `Runtime.evaluate` untuk perintah `eval`.
    IpcResult(serde_json::Value),
}

pub enum Modal {
    MainMenu,
    TabMenu(u64, bool),
    GroupMenu(u64),
    MarkMenu(usize),
    WallMenu,
    ImportMenu,
    RowMenu(usize),
    ExtMenu,
    /// Menu klik-kanan satu ikon ekstensi di toolbar.
    ExtOne(usize),
    AskExt(String, crate::crx::Info),
    AskExtGone(String),
    Meter,
    PickImage,
    Msg(String),
    ConfirmClose(u64),
    ConfirmQuit,
    ConfirmClearHistory,
    ConfirmClearData,
    Private,
    Destroy,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Hit {
    Tab(u64), TabClose(u64), TabAudio(u64), NewTab, Back, Forward, Reload, Star, Menu, Omni,
    Share,
    Mark(usize), Wall, Row(usize), RowDel(usize), ClearHistory, AddMark,
    Close, Max, Min, Meter, Nav(usize), Set(u8, u8), Group(u8),
    Downloads, PickDns, Upgrade, NoNews, Dl(usize, u8), Ext(usize, u8), Intro(u8), Login, Logout,
}

pub struct App {
    pub(crate) hwnd: HWND,
    pub edit: HWND,
    pub(crate) popup: HWND,
    pub(crate) dir: PathBuf,
    pub(crate) private: bool,
    pub(crate) set: Settings,
    pub(crate) marks: Vec<Bookmark>,
    pub(crate) history: Vec<Visit>,
    pub(crate) history_dirty: bool,
    /// Penulis riwayat di thread latar; None pada App uji tanpa jendela.
    pub(crate) history_writer: Option<store::HistoryWriter>,
    pub(crate) saved_session: String,
    pub(crate) save_warned: bool,
    pub(crate) env: Option<Env>,
    pub(crate) env_creating: bool,
    pub(crate) last_death: Option<Instant>,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    pub(crate) next_id: u64,
    pub(crate) closed: Vec<(String, String)>,
    pub(crate) icons: HashMap<String, Rc<Image>>,
    /// Byte PNG favicon terbaru per host, untuk disimpan saat situs di-bookmark.
    pub(crate) fav_bytes: HashMap<String, Vec<u8>>,
    /// Daftar grup tab (indeks = id grup - 1).
    pub(crate) groups: Vec<store::Group>,
    pub(crate) modals: Vec<Modal>,
    pub(crate) dpi: i32,
    pub(crate) fonts: Fonts,
    pub dark: bool,
    /// Warna aksen aktif (0xRRGGBB), diperbarui dari tema di `apply_mode`.
    pub(crate) accent: u32,
    pub(crate) edit_brush: HBRUSH,
    pub(crate) hits: Vec<(RECT, Hit)>,
    pub(crate) hover: Option<Hit>,
    pub(crate) pressed: Option<Hit>,
    pub(crate) tab_w: i32,
    /// Kotak tab aktif (koordinat jendela) dari gambar terakhir; dipakai untuk border bubble.
    pub(crate) active_tab: Option<RECT>,
    pub(crate) scroll: i32,
    pub(crate) typed: bool,
    pub(crate) shown_url: (u64, String),
    pub(crate) sugg: Vec<Bookmark>,
    pub(crate) sugg_sel: i32,
    pub(crate) completion: String,
    pub(crate) completion_target: String,
    /// Saran sedang ditolak (Backspace/Delete) sampai pengguna mengetik huruf baru.
    pub(crate) completion_off: bool,
    /// Teks kotak alamat yang terakhir terlihat, untuk tahu apakah pengguna mengetik.
    pub(crate) last_typed: String,
    /// Isi kotak alamat apa adanya terakhir, termasuk akhiran terseleksi.
    pub(crate) last_all: String,
    pub(crate) minimized: bool,
    pub(crate) page_full: bool,
    pub(crate) user_full: bool,
    pub(crate) windowed: Option<(isize, WINDOWPLACEMENT)>,
    pub(crate) wall: Option<(String, Surface)>,
    /// Surface gambar utama yang dipakai ulang selama ukurannya tidak berubah.
    pub(crate) frame: Option<Surface>,
    /// Salinan frame terakhir, terpisah dari `frame` (yang dipinjam `paint`), untuk
    /// melukis ulang latar kotak alamat beranda saat EDIT meminta hapus latar.
    pub(crate) backdrop: Option<Surface>,
    /// Surface untuk bar tab samping, dipakai ulang dengan cara yang sama.
    pub(crate) side_frame: Option<Surface>,
    /// Surface untuk bar tab samping yang digambar di atas konten.
    pub(crate) bar_frame: Option<Surface>,
    pub(crate) painting: Option<std::sync::mpsc::Receiver<Painted>>,
    pub(crate) mem: Vec<(String, u64)>,
    pub(crate) minute: u16,
    pub(crate) content: RECT,
    /// Area isi halaman di dalam bingkai konten (tanpa garis tepi dan napas `GAP`).
    pub(crate) panel: RECT,
    /// Area halaman web (WebView2) di dalam bingkai konten.
    pub(crate) web: RECT,
    pub(crate) menu: HWND,
    pub(crate) pop: Option<ui::Pop>,
    pub(crate) pop_closed: Option<(u8, Instant)>,
    pub(crate) anim: HashMap<Hit, f32>,
    /// Posisi sakelar 0..1: blokir iklan, bar bookmark, pulihkan tab, Kawah Hidup.
    pub(crate) tog: [f32; 6],
    pub(crate) side_scroll: i32,
    /// Lebar tombol "Pasang di Madify" di kotak alamat.
    pub(crate) offer_w: i32,
    /// Tab yang terakhir dipastikan terlihat di bar samping.
    pub(crate) side_seen: u64,
    pub(crate) place: Option<Place>,
    pub(crate) is_default: bool,
    pub(crate) spin: f32,
    /// Jeda timer animasi yang sedang menyala; 0 = mati.
    pub(crate) anim_ms: u32,
    pub(crate) section: usize,
    pub(crate) scroll_max: i32,
    pub(crate) thumbs: Vec<Surface>,
    pub(crate) own_thumb: Option<(String, Surface)>,
    /// Memori sebelum dipadamkan, MB yang hemat (setelah diukur), waktu mulai.
    pub(crate) doused: Option<(u64, Option<u64>, Instant)>,
    /// Tingkat lava Kawah Hidup, 0 sampai 4.
    pub(crate) lava: i32,
    /// Bar ditampilkan sementara di layar penuh karena kursor menyentuh tepi atas.
    pub(crate) peek: bool,
    pub(crate) timers: (bool, bool),
    /// State fitur unduhan (lihat dl.rs).
    pub(crate) dls: dl::Dls,
    pub(crate) intro: Option<intro::Intro>,
    pub(crate) account: Option<Account>,
    pub(crate) photo: Option<Rc<Image>>,
    pub(crate) login: Option<intro::Login>,
    pub(crate) update: update::State,
    pub(crate) extension: ext::State,
}

pub fn post(ev: Ev) {
    QUEUE.with_borrow_mut(|q| q.push_back(ev));
    let _ = unsafe { PostMessageW(Some(MAIN.get()), WM_DRAIN, WPARAM(0), LPARAM(0)) };
}

pub fn dispatch(ev: Ev) {
    QUEUE.with_borrow_mut(|q| q.push_back(ev));
    drain();
}

pub fn drain() {
    loop {
        let modals = APP.with(|a| {
            let Ok(mut a) = a.try_borrow_mut() else { return None };
            let app = a.as_mut()?;
            let ev = QUEUE.with_borrow_mut(|q| q.pop_front())?;
            app.handle(ev);
            // Saat keluar, pesan ditampilkan sebagai dialog Windows karena jendela segera ditutup.
            if !app.modals.iter().any(|m| matches!(m, Modal::Destroy)) {
                app.flush_modals();
            }
            Some(std::mem::take(&mut app.modals))
        });
        let Some(modals) = modals else { return; };
        for m in modals {
            run_modal(m);
        }
    }
}

impl App {
    pub fn new(hwnd: HWND, edit: HWND, popup: HWND, menu: HWND, dir: PathBuf, private: bool, dpi: u32) -> Self {
        let mut set: Settings = load(&dir, "pengaturan.json").unwrap_or_default();
        set.sleep_secs = set.sleep_secs.clamp(5, 3600);
        set.burn_min = set.burn_min.clamp(1, 240);
        set.engine = set.engine.min(ENGINES.len() - 1);
        engine::ADBLOCK.set(set.adblock);
        let marks = load(&dir, "bookmark.json").unwrap_or_else(|| {
            [("Google", "https://www.google.com/"), ("YouTube", "https://www.youtube.com/"), ("Gmail", "https://mail.google.com/")]
                .map(|(t, u)| Bookmark { url: u.into(), title: t.into() })
                .to_vec()
        });
        let tog = [set.adblock, set.bookmark_bar, set.restore, set.live_wall, set.updates, set.side_tabs].map(|b| b as u8 as f32);
        let mut app = Self {
            hwnd, edit, popup, private, set, marks,
            history: if private { vec![] } else { load(&dir, "riwayat.json").unwrap_or_default() },
            history_writer: (!private).then(|| store::HistoryWriter::start(dir.clone())),
            dir,
            history_dirty: false,
            saved_session: String::new(),
            save_warned: false,
            env: None,
            env_creating: false,
            last_death: None,
            tabs: vec![],
            active: 0,
            next_id: 1,
            closed: vec![],
            icons: HashMap::new(),
            fav_bytes: HashMap::new(),
            groups: Vec::new(),
            modals: vec![],
            dpi: dpi as i32,
            fonts: Fonts::new(dpi as i32),
            dark: true,
            accent: ui::accent_of(true, 0),
            edit_brush: HBRUSH::default(),
            hits: vec![],
            hover: None,
            pressed: None,
            tab_w: 1,
            active_tab: None,
            scroll: 0,
            typed: false,
            shown_url: (0, "\0".into()),
            sugg: vec![],
            sugg_sel: -1,
            completion: String::new(),
            completion_target: String::new(),
            completion_off: false,
            last_typed: String::new(),
            last_all: String::new(),
            minimized: false,
            page_full: false,
            user_full: false,
            windowed: None,
            wall: None,
            frame: None,
            backdrop: None,
            side_frame: None,
            bar_frame: None,
            painting: None,
            mem: vec![],
            minute: 99,
            content: RECT::default(),
            panel: RECT::default(),
            web: RECT::default(),
            menu,
            pop: None,
            pop_closed: None,
            anim: HashMap::new(),
            tog,
            side_scroll: 0,
            offer_w: 0,
            side_seen: 0,
            place: None,
            is_default: false,
            spin: 0.0,
            anim_ms: 0,
            section: 0,
            scroll_max: 0,
            thumbs: vec![],
            own_thumb: None,
            doused: None,
            lava: 0,
            peek: false,
            timers: (false, false),
            dls: dl::Dls::new(),
            intro: None,
            account: None,
            photo: None,
            login: None,
            update: update::State::new(),
            extension: ext::State::new(),
        };
        lang::set(app.set.lang);
        app.load_dls();
        app.load_exts();
        app.load_icons();
        app.load_account();
        app.mem = engine::memory_report(None);
        app.set_edit_font();
        app.apply_mode();
        app
    }

    pub fn start(&mut self, url: Option<String>) {
        let sess = if self.private || !self.set.restore { None } else { load::<Session>(&self.dir, "sesi.json") };
        if let Some(s) = sess {
            for t in &s.tabs {
                let i = self.add_tab(&t.url, &t.title);
                self.tabs[i].pinned = t.pinned;
                self.tabs[i].group = t.group;
            }
            self.groups = s.groups;
            self.active = s.active.min(self.tabs.len().saturating_sub(1));
        }
        if let Some(u) = url {
            self.add_tab(&store::resolve(&u, self.set.engine), "");
            self.active = self.tabs.len() - 1;
        }
        if self.tabs.is_empty() {
            self.add_tab("madify://home", "");
        }
        self.activate(self.active);
        if !self.private && !self.set.welcomed {
            self.intro_start();
        }
        self.sync();
        self.drive();
    }
}

mod commands;
mod handle;
pub(crate) mod ipc;
mod input;
mod layout;
mod modal;
mod nav;
mod persist;
mod sleep;
mod tabs;
mod updates;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use commands::key_to_cmd;
pub(crate) use commands::map_key;
/// Simpan teks kotak alamat tiruan (dipakai lapisan jendela Linux saat pengguna mengetik).
///
/// Di Windows kotak EDIT milik OS yang menyimpan teksnya; di Linux tidak ada EDIT,
/// jadi lapisan jendela memakai fungsi ini supaya `App::edit_text` membacanya.
pub(crate) fn set_teks_kotak_alamat(s: &str) {
    let h = APP.with(|a| a.borrow().as_ref().map(|a| a.edit));
    if let Some(h) = h {
        crate::plat::win::set_teks_jendela(h, s);
    }
}
pub(crate) use layout::{Colors, Fonts, NOTICE, colors};
pub(crate) use modal::{run_modal, when, win_text};
#[cfg(test)]
pub(crate) use nav::{
    completion_decision, decide_completion_off, enter_target, inline_completion,
    key_counts_as_typing, suffix_still_selected,
};
#[cfg(test)]
pub(crate) use sleep::{SleepAction, SleepPolicy, burn_due, keep_wallpaper};
pub(crate) use sleep::edit_want;
pub(crate) use tabs::{Page, Tab};
