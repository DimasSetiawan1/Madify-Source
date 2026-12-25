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
pub(crate) use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Controller, ICoreWebView2DownloadOperation};
pub(crate) use windows::core::{w, HSTRING};
pub(crate) use windows::Win32::Foundation::*;
pub(crate) use windows::Win32::Graphics::Gdi::*;
pub(crate) use windows::Win32::System::SystemInformation::GetLocalTime;
pub(crate) use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
pub(crate) use windows::Win32::UI::Controls::SetWindowTheme;
pub(crate) use windows::Win32::UI::Input::KeyboardAndMouse::*;
pub(crate) use windows::Win32::UI::WindowsAndMessaging::*;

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
    NewTab, CloseTab, Reopen, NextTab, PrevTab, TabN(usize), FocusUrl, Reload, Back, Forward, Home,
    Star, History, Bookmarks, Downloads, Settings, Memory, Private, ToggleBar, Fullscreen, Print,
    ZoomIn, ZoomOut, ZoomReset, Quit, Burn, Unfull,
    Pip, SideTabs, Extensions, Reader,
}

pub enum ExtEv {
    /// Pengguna setuju memasang ekstensi yang sudah disiapkan.
    Install(String),
    /// Mesin selesai memuatnya, atau menolaknya.
    Added(String, windows::core::Result<bool>),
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
    EnvReady(windows::core::Result<Env>),
    ViewReady(u64, windows::core::Result<ICoreWebView2Controller>),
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Hit {
    Tab(u64), TabClose(u64), TabAudio(u64), NewTab, Back, Forward, Reload, Home, Star, Menu, Omni,
    Mark(usize), Wall, Row(usize), RowDel(usize), ClearHistory, AddMark,
    Close, Max, Min, Meter, Burn, Shield, Nav(usize), Set(u8, u8), Group(u8),
    Downloads, PickDns, Upgrade, NoNews, Dl(usize, u8), Ext(usize, u8), Intro(u8), Login, Logout,
}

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
    pub(crate) private: u32,
}

/// Warna antarmuka untuk satu mode. Semua nilai berasal dari token di `ui_tokens.rs`,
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
        private: p.private,
    }
}
/// Tinggi kartu pemberitahuan di bawah toolbar.
pub(crate) const NOTICE: i32 = 66;

pub(crate) struct Fonts { pub(crate) ui: Font, pub(crate) semi: Font, pub(crate) title: Font, pub(crate) hello: Font, pub(crate) big: Font, pub(crate) bold: Font, pub(crate) small: Font, pub(crate) icon: Font, pub(crate) clock: Font, pub(crate) head: Font, pub(crate) tiny: Font, pub(crate) tab: TextGp }

impl Fonts {
    pub(crate) fn new(d: i32) -> Self {
        let s = |v: i32| v * d / 96;
        // Tab aktif digambar dengan GDI+ supaya latar dan teksnya ikut bentuk lengkung.
        let semibold = w!("Segoe UI Semibold");
        let bold = TextGp::exists(semibold);
        Self {
            ui: Font::new(s(13), 400, false),
            semi: Font::new(s(13), 400, false),
            title: Font::new(s(18), 400, false),
            hello: Font::new(s(42), 300, false),
            big: Font::new(s(30), 400, true),
            bold: Font::new(s(14), 400, false),
            small: Font::new(s(12), 400, false),
            icon: Font::new(s(14), 400, true),
            clock: Font::new(s(96), 300, false),
            tiny: Font::new(s(10), 400, true),
            head: Font::new(s(26), 350, false),
            tab: TextGp::new(if bold { semibold } else { w!("Segoe UI") }, s(13) as f32, !bold),
        }
    }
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

pub fn key_to_cmd(vk: u16) -> Option<Cmd> {
    if VIRTUAL_KEY(vk) == VK_ESCAPE && FULL.get() {
        return Some(Cmd::Unfull);
    }
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    map_key(vk, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU))
}

pub(crate) fn map_key(vk: u16, ctrl: bool, shift: bool, alt: bool) -> Option<Cmd> {
    use Cmd::*;
    let v = VIRTUAL_KEY(vk);
    Some(match (ctrl, shift, alt) {
        (true, false, false) => match v {
            VK_T | VK_N => NewTab,
            VK_W => CloseTab,
            VK_F4 => CloseTab,
            VK_L | VK_K => FocusUrl,
            VK_R => Reload,
            VK_D => Star,
            VK_H => History,
            VK_J => Downloads,
            VK_TAB | VK_NEXT => NextTab,
            VK_PRIOR => PrevTab,
            VK_OEM_PLUS | VK_ADD => ZoomIn,
            VK_OEM_MINUS | VK_SUBTRACT => ZoomOut,
            VK_0 => ZoomReset,
            _ if (0x31..=0x39).contains(&vk) => TabN((vk - 0x31) as usize),
            _ => return None,
        },
        (true, true, false) => match v {
            VK_T => Reopen,
            VK_W => Quit,
            VK_R => Reload,
            VK_N => Private,
            VK_B => ToggleBar,
            VK_O => Bookmarks,
            VK_E => Burn,
            VK_OEM_COMMA => SideTabs,
            VK_TAB | VK_PRIOR => PrevTab,
            VK_NEXT => NextTab,
            _ => return None,
        },
        (false, false, true) => match v {
            VK_LEFT => Back,
            VK_RIGHT => Forward,
            VK_HOME => Home,
            VK_D => FocusUrl,
            VK_P => Pip,
            _ => return None,
        },
        (false, false, false) => match v {
            VK_F5 => Reload,
            VK_F6 => FocusUrl,
            VK_F11 => Fullscreen,
            _ => return None,
        },
        _ => return None,
    })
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
        }
    }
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
    /// Isi bar tab pada satu titik: 0 = bukan bar tab, 1 = kosong (untuk menggeser jendela),
    /// 2 = tombol perbesar, 3 = tombol lain.
    pub fn strip_at(&self, x: i32, y: i32) -> u8 {
        // Di layar penuh jendela tidak digeser atau diubah ukurannya; semua klik milik aplikasi.
        if self.full() || y >= self.s(TAB_H) {
            return 0;
        }
        match self.find(x, y) {
            None => 1,
            Some(Hit::Max) => 2,
            Some(_) => 3,
        }
    }
    pub(crate) fn set_edit_font(&self) {
        unsafe {
            SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(self.fonts.bold.0 .0 as usize)), Some(LPARAM(1)));
        }
    }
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
            self.s(TAB_H + EDGE * 2 + TOOL_H + EDGE) + if self.set.bookmark_bar && !self.marks.is_empty() { self.s(BOOK_H) } else { 0 } + if self.update.news.is_some() { self.s(NOTICE) } else { 0 }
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

    // ---- tab ----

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

    // ---- pembaruan ----

    /// Jalankan pekerjaan pembaruan di thread lain; hasilnya datang lewat WM_UPDATE.
    pub(crate) fn update_job(&mut self, f: impl FnOnce() -> Option<update::Msg> + Send + 'static) {
        let hwnd = self.hwnd.0 as isize;
        self.update.update_job(hwnd, f);
    }

    /// Tanya versi baru sesaat setelah dibuka, lalu tiap enam jam.
    pub(crate) fn ask_update(&mut self) {
        // Versi Store diperbarui oleh Microsoft Store.
        if !self.update.ask(self.private, self.set.updates) {
            return;
        }
        if let Some((api, trusted)) = update::source() {
            self.update_job(move || update::check(&api, &trusted).map(update::Msg::News));
        }
    }

    pub(crate) fn upgrade(&mut self) {
        let (Some(n), false) = (self.update.news.clone(), self.update.fetching) else { return };
        if self.dl_running() {
            self.modals.push(Modal::Msg(tr("Tunggu unduhan selesai dulu, lalu coba lagi.").into()));
            return;
        }
        self.update.fetching = true;
        let dir = std::env::temp_dir().join("Madify-Update");
        self.update_job(move || {
            Some(match update::fetch(&n, &dir) {
                Ok(f) => update::Msg::Ready(f),
                Err(e) => update::Msg::Failed(e),
            })
        });
    }

    pub(crate) fn update_msg(&mut self) {
        let Some(m) = self.update.take_message() else { return };
        let fail = |e: String| Modal::Msg(format!("{}\n\n{e}", tr("Pembaruan gagal. Coba lagi nanti.")));
        match m {
            update::Msg::News(n) => self.update.news = Some(n),
            update::Msg::Ready(setup) => {
                // Installer menunggu Madify tertutup, mengganti exe ini, lalu membukanya lagi.
                self.update.fetching = false;
                let r = std::env::current_exe().and_then(|e| std::process::Command::new(setup).arg("--update").arg(e).spawn());
                match r {
                    Ok(_) => self.handle(Ev::ForceQuit),
                    Err(e) => self.modals.push(fail(e.to_string())),
                }
            }
            update::Msg::Failed(e) => {
                self.update.fetching = false;
                self.modals.push(fail(e));
            }
        }
    }

    pub(crate) fn view_failed(&mut self, i: usize, e: &windows::core::Error) {
        self.tabs[i].creating = false;
        self.tabs[i].loading = false;
        self.modals.push(Modal::Msg(format!("{}\n\n{e}", tr("Halaman tidak bisa dibuka."))));
    }

    pub(crate) fn env_failed(&mut self, e: &windows::core::Error) {
        self.env_creating = false;
        for t in &mut self.tabs {
            t.creating = false;
            t.loading = false;
        }
        self.modals.push(Modal::Msg(format!(
            "{}\n\n{e}",
            tr("Mesin web (WebView2 Runtime) tidak bisa dijalankan. Pastikan sudah terpasang dan disk tidak penuh.")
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

    // ---- kejadian ----

    pub(crate) fn handle(&mut self, ev: Ev) {
        let mut paint = true;
        match ev {
            Ev::EnvReady(Ok(env)) => {
                self.env_creating = false;
                self.env = Some(env);
                for i in 0..self.tabs.len() {
                    if std::mem::take(&mut self.tabs[i].creating) {
                        self.ensure_view(i);
                    }
                }
            }
            Ev::EnvReady(Err(e)) => self.env_failed(&e),
            Ev::ViewReady(id, r) => self.view_ready(id, r),
            Ev::EngineDied => {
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
            }
            Ev::Title(id, t) => {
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
            Ev::Source(id, url, new_doc) => {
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
            Ev::Loading(id) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].loading = true;
                    self.tabs[i].err = None;
                    self.tabs[i].pip = false;
                }
            }
            Ev::Loaded(engine::POP_ID, ..) => self.ext_loaded(),
            Ev::Loaded(id, ok, code) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].loading = false;
                    self.tabs[i].err = if ok { None } else { engine::why_failed(code) };
                    if ok {
                        self.visit(i);
                    }
                }
            }
            Ev::Nav(id, b, f) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].back = b;
                    self.tabs[i].fwd = f;
                }
            }
            Ev::Favicon(id, img, bytes) => {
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
            Ev::Audio(id, on) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].audio = on;
                    self.tabs[i].seen = Instant::now();
                }
            }
            Ev::Download(_id, _d) => {
                // Penghitung tab diturunkan dari daftar unduhan (lihat `sync_dls`), jadi
                // kejadian ini hanya memicu pembaruan.
                self.dl_poll();
                self.sync_dls();
            }
            Ev::PageFullscreen(id, on) => {
                if self.tabs[self.active].id == id {
                    self.page_full = on;
                }
            }
            Ev::OpenTab(id, u) => {
                // Tautan dari Tab Bara tetap di Tab Bara, dengan sisa waktu yang sama.
                let burn = self.index(id).and_then(|i| self.tabs[i].burn);
                self.open_with(&u, burn);
            }
            Ev::CloseTab(engine::POP_ID) => self.extension.pop = None,
            Ev::CloseTab(id) => {
                if let Some(i) = self.index(id) {
                    self.close(i, false);
                }
            }
            Ev::ForceClose(id) => {
                if let Some(i) = self.index(id) {
                    self.close(i, true);
                }
            }
            Ev::CloseOthers(id) => {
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
            Ev::Duplicate(id) => {
                if let Some(i) = self.index(id) {
                    let t = &self.tabs[i];
                    let u = t.page.info().map_or(t.url.clone(), |p| p.1.into());
                    let burn = t.burn;
                    self.open_with(&u, burn);
                }
            }
            Ev::Mute(id) => {
                if let Some(i) = self.index(id) {
                    let t = &mut self.tabs[i];
                    t.muted = !t.muted;
                    if let Some(v) = &t.view {
                        v.mute(t.muted);
                    }
                }
            }
            Ev::GroupMenu(id) => {
                if self.index(id).is_some() {
                    self.modals.push(Modal::GroupMenu(id));
                }
            }
            Ev::Pin(id) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].pinned = !self.tabs[i].pinned;
                    if self.tabs[i].pinned {
                        self.tabs[i].group = 0;
                    }
                    self.reorder();
                    self.save_all();
                }
            }
            Ev::Group(id, g) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].group = if self.tabs[i].group == g { 0 } else { g };
                    if self.tabs[i].group != 0 {
                        self.tabs[i].pinned = false;
                    }
                    self.reorder();
                    self.save_all();
                }
            }
            Ev::NewGroup(id) => {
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
            Ev::Recolor(g, c) => {
                if let Some(info) = self.groups.get_mut(g as usize - 1) {
                    info.color = c;
                    self.save_all();
                }
            }
            Ev::Collapse(g) => {
                let collapsing = self.groups.get(g as usize - 1).is_some_and(|i| !i.collapsed);
                if collapsing && self.tabs[self.active].group == g {
                    match (0..self.tabs.len()).find(|&j| self.tabs[j].group != g) {
                        Some(j) => self.activate(j),
                        None => return,
                    }
                }
                if let Some(info) = self.groups.get_mut(g as usize - 1) {
                    info.collapsed = collapsing;
                    self.save_all();
                }
            }
            Ev::RenameGroup(g) => self.open_rename(g),
            Ev::DelBookmark(i) => {
                if i < self.marks.len() {
                    self.marks.remove(i);
                    self.save_marks();
                }
            }
            Ev::DelHistory(i) => {
                let n = self.history.len();
                if i < n {
                    self.history.remove(n - 1 - i);
                    self.history_dirty = true;
                    self.save_all();
                }
            }
            Ev::Wallpaper(w) => {
                self.set.wallpaper = w;
                self.wall = None;
                self.save_settings();
            }
            Ev::PickedImage(p) => self.use_image(p),
            Ev::ClearHistory => {
                self.history.clear();
                self.history_dirty = true;
                self.closed.clear();
                self.scroll = 0;
                self.save_all();
            }
            Ev::ClearData => match self.tabs.iter().filter(|t| t.burn.is_none()).find_map(|t| t.view.as_ref()) {
                Some(v) => {
                    v.clear_data();
                    self.modals.push(Modal::Msg(tr("Cookie, cache, dan data situs dihapus.").into()));
                }
                None => self.modals.push(Modal::Msg(tr("Buka satu situs dulu, lalu coba lagi. Mesin web sedang tidak menyala.").into())),
            },
            Ev::Cmd(c) => self.command(c),
            Ev::Go(t) => {
                let u = store::resolve(&t, self.set.engine);
                self.open_new(&u);
            }
            Ev::Size(min) => {
                self.minimized = min;
                self.cur().seen = Instant::now();
                self.hide_suggest();
            }
            Ev::Moved => {
                self.hide_suggest();
                if let Some(v) = &self.cur().view {
                    v.moved();
                }
                paint = false;
            }
            Ev::Dpi(d) => {
                self.dpi = d as i32;
                self.fonts = Fonts::new(self.dpi);
                self.set_edit_font();
            }
            Ev::Focus => {
                // Pengguna mungkin baru kembali dari pengaturan Windows.
                self.is_default = crate::shell::is_default();
                if self.cur().page == Page::Web && !self.minimized {
                    if let Some(v) = &self.cur().view {
                        v.focus();
                    }
                }
                paint = false;
            }
            Ev::Save => {
                // Windows akan dimatikan: tulis semuanya tanpa menunggu thread latar.
                self.save_all();
                self.flush_history();
            }
            Ev::Tick => {
                self.ask_update();
                self.refresh_exts();
                paint = self.tick();
            }
            Ev::Update => self.update_msg(),
            Ev::SceneReady => {
                if let Some((key, w, h, px)) = self.painting.take().and_then(|r| r.try_recv().ok()) {
                    let dc = unsafe { GetDC(Some(self.hwnd)) };
                    self.wall = Some((key, Surface::from_pixels(dc, &px, w, h)));
                    unsafe { ReleaseDC(Some(self.hwnd), dc) };
                }
            }
            Ev::MouseDown(x, y, b) => self.mouse_down(x, y, b),
            Ev::MouseUp(x, y) => self.mouse_up(x, y),
            Ev::MouseMove(x, y, left) => paint = self.mouse_move(x, y, left),
            Ev::MouseLeave => paint = self.hover.take().is_some(),
            Ev::Pip(id, on, off) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].pip = on;
                }
                if !on && !off {
                    self.modals.push(Modal::Msg(tr("Tidak ada video yang bisa dipindah di halaman ini. Putar videonya dulu, lalu coba lagi.").into()));
                }
            }
            Ev::Import(f) => self.import(&f),
            Ev::Ext(e) => self.ext_event(e),
            Ev::ExtMsg => self.ext_msg(),
            Ev::Wheel(d) if self.over_side() => self.side_scroll -= d * self.s(74) / 120,
            Ev::Wheel(d) => self.scroll = (self.scroll - d * self.s(90) / 120).clamp(0, self.scroll_max),
            Ev::UrlTyped => {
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
                paint = false;
            }
            Ev::UrlEnter => {
                let selected = (self.sugg_sel >= 0 && (self.sugg_sel as usize) < self.sugg.len())
                    .then(|| self.sugg[self.sugg_sel as usize].url.clone());
                let target = enter_target(&self.visible_edit_text(), selected.as_deref());
                if !target.trim().is_empty() && !self.typed_dns(&target) {
                    let u = store::resolve(&target, self.set.engine);
                    self.navigate(&u);
                }
            }
            Ev::UrlTab => {
                self.accept_completion();
                paint = false;
            }
            Ev::UrlAccept => {
                self.accept_completion();
                paint = false;
            }
            Ev::UrlEsc => {
                if self.sugg.is_empty() {
                    self.typed = false;
                    self.shown_url.1 = "\0".into();
                    self.sync();
                    if self.cur().page != Page::Home {
                        self.focus_content();
                    }
                }
                self.hide_suggest();
            }
            Ev::UrlArrow(d) => {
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
                paint = false;
            }
            Ev::UrlBlur => self.hide_suggest(),
            Ev::SuggestClick(y) => {
                let i = (y / self.s(40)).max(0) as usize;
                if let Some(b) = self.sugg.get(i) {
                    let u = b.url.clone();
                    self.navigate(&u);
                }
            }
            Ev::DlNew(id, op) => {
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
            Ev::DlTick => {
                self.dl_poll();
                paint = !self.minimized;
            }
            Ev::CrxDownload(id) => self.crx_download(id),
            Ev::LoginDone => self.login_done(),
            Ev::Dom(id) => {
                if let Some(v) = self.index(id).and_then(|i| self.tabs[i].view.as_ref()) {
                    v.paper(0xffffff);
                }
                paint = false;
            }
            Ev::Peek => {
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
                paint = want != self.peek;
                self.peek = want;
            }
            Ev::Key(k) => match VIRTUAL_KEY(k) {
                VK_RETURN | VK_RIGHT => self.intro_go(0),
                VK_LEFT => self.intro_go(1),
                _ => paint = false,
            },
            Ev::Anim => self.step(),
            Ev::Theme => {
                paint = self.set.mode == 0 && crate::system_dark() != self.dark;
                if paint {
                    self.apply_mode();
                }
            }
            Ev::Douse => {
                let mut n = 0;
                for t in self.tabs.iter_mut().filter(|t| t.can_sleep()) {
                    if let Some(v) = &mut t.view {
                        v.suspend();
                        n += 1;
                    }
                }
                self.doused = Some((self.mem_total(), if n == 0 { Some(0) } else { None }, Instant::now()));
            }
            Ev::Section(i) => {
                self.section = i;
                self.open_page(Page::Settings);
            }
            Ev::Refuel(id) => {
                let end = self.fuse();
                if let Some(i) = self.index(id) {
                    self.tabs[i].burn = Some(end);
                }
            }
            Ev::PickImage => self.modals.push(Modal::PickImage),
            Ev::ForceQuit => {
                self.save_all();
                self.flush_history();
                self.modals.push(Modal::Destroy);
            }
            Ev::PopMove(x, y) => {
                self.pop_move(x, y);
                paint = false;
            }
            Ev::PopClick(x, y) => self.pop_click(x, y),
            Ev::PopKey(k) => {
                self.pop_key(k);
                paint = false;
            }
            Ev::PopBlur => {
                // Abaikan kabar basi bila menu lain sudah terbuka lagi.
                if unsafe { GetForegroundWindow() } != self.menu {
                    self.close_pop();
                }
                paint = false;
            }
        }
        self.sync();
        self.drive();
        if paint {
            let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        }
    }

    /// Nyalakan atau matikan timer animasi sesuai kebutuhan.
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

    pub(crate) fn view_ready(&mut self, id: u64, r: windows::core::Result<ICoreWebView2Controller>) {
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

    pub(crate) fn command(&mut self, c: Cmd) {
        if c == Cmd::Reload && self.cur().err.is_some() {
            let u = self.cur().url.clone();
            self.navigate(&u);
            return;
        }
        if self.intro.is_some() && !matches!(c, Cmd::Quit | Cmd::Fullscreen | Cmd::Unfull) {
            return;
        }
        let n = self.tabs.len();
        match c {
            Cmd::NewTab => {
                let i = self.add_tab("madify://home", "");
                self.activate(i);
            }
            Cmd::Burn => {
                let i = self.add_tab("madify://home", "");
                self.tabs[i].burn = Some(self.fuse());
                self.activate(i);
            }
            Cmd::CloseTab => self.close(self.active, false),
            Cmd::Reopen => {
                if let Some((u, _)) = self.closed.pop() {
                    self.open_new(&u);
                }
            }
            Cmd::NextTab => self.activate((self.active + 1) % n),
            Cmd::PrevTab => self.activate((self.active + n - 1) % n),
            Cmd::TabN(8) => self.activate(n - 1),
            Cmd::TabN(i) => {
                if i < n {
                    self.activate(i);
                }
            }
            Cmd::FocusUrl => {
                if self.user_full {
                    self.user_full = false;
                    self.sync();
                }
                self.focus_url();
            }
            Cmd::Reload => {
                let t = self.cur();
                match (t.page, &t.view) {
                    (Page::Web, Some(v)) if t.loading => v.stop(),
                    (Page::Web, Some(v)) => v.reload(),
                    _ => self.entered_page(),
                }
            }
            Cmd::Back => {
                let t = self.cur();
                if t.page == Page::Web {
                    match &t.view {
                        Some(v) if t.back => v.back(),
                        _ => {
                            t.page = Page::Home;
                            self.focus_content();
                        }
                    }
                } else if t.page != Page::Home {
                    t.page = Page::Home;
                    self.focus_content();
                }
            }
            Cmd::Forward => {
                let t = self.cur();
                if t.page != Page::Web && !t.url.is_empty() {
                    t.page = Page::Web;
                    self.entered_page();
                    self.focus_content();
                } else if let Some(v) = &t.view {
                    v.forward();
                }
            }
            Cmd::Home => {
                self.cur().page = Page::Home;
                self.typed = false;
                self.focus_content();
            }
            Cmd::Star => {
                let t = &self.tabs[self.active];
                if t.page == Page::Web && !self.private {
                    let b = Bookmark { url: t.url.clone(), title: t.label().into() };
                    match self.marks.iter().position(|m| m.url == b.url) {
                        Some(i) => {
                            self.marks.remove(i);
                        }
                        None => {
                            if let Some(bytes) = self.fav_bytes.get(host_of(&b.url)) {
                                let _ = std::fs::write(store::icon_file(&self.dir, host_of(&b.url)), bytes);
                            }
                            self.marks.push(b);
                        }
                    }
                    self.save_marks();
                }
            }
            Cmd::History => self.open_page(Page::History),
            Cmd::Bookmarks => self.open_page(Page::Bookmarks),
            Cmd::Settings => self.open_page(Page::Settings),
            Cmd::Memory => self.open_page(Page::Memory),
            Cmd::Downloads => self.open_page(Page::Downloads),
            Cmd::Extensions => self.open_page(Page::Extensions),
            Cmd::SideTabs => {
                self.set.side_tabs = !self.set.side_tabs;
                self.save_settings();
            }
            Cmd::Pip | Cmd::Reader | Cmd::Print | Cmd::ZoomIn | Cmd::ZoomOut | Cmd::ZoomReset => {
                let dark = self.dark;
                let t = self.cur();
                match (t.page, &t.view) {
                    (Page::Web, Some(v)) => match c {
                        Cmd::Pip => v.pip(t.id),
                        Cmd::Reader => v.reader(dark),
                        Cmd::Print => v.print(),
                        Cmd::ZoomIn => v.zoom(0.1),
                        Cmd::ZoomOut => v.zoom(-0.1),
                        _ => v.zoom(0.0),
                    },
                    _ => self.modals.push(Modal::Msg(tr("Buka halaman web dulu untuk memakai fitur ini.").into())),
                }
            }
            Cmd::Private => self.modals.push(Modal::Private),
            Cmd::ToggleBar => {
                self.set.bookmark_bar = !self.set.bookmark_bar;
                self.save_settings();
            }
            Cmd::Fullscreen => {
                if self.page_full {
                    return;
                }
                self.set_full(!self.user_full);
            }
            Cmd::Unfull => self.set_full(false),
            Cmd::Quit => self.quit(),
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

    /// Penghemat memori: tidurkan tab yang tidak dilihat dan tidak bersuara.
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

    /// Kursor sedang di atas bar tab samping.
    pub(crate) fn over_side(&self) -> bool {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(self.hwnd, &mut p);
        }
        p.x >= 0 && p.x < self.content.left && p.y >= self.content.top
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

    // ---- tata letak ----

    /// Samakan jendela anak (kotak alamat, halaman web) dengan state.
    pub(crate) fn sync(&mut self) {
        self.apply_fullscreen();
        FULL.set(self.user_full);
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        let top = self.chrome_h();
        let side = self.side_w(r.right);
        let content = rect(side, top, r.right - side, (r.bottom - top).max(0));
        // Area WebView2: di dalam bingkai konten (`frame_box`), di bawah toolbar dan bar bookmark,
        // lalu diberi napas `GAP` dari garis tepi kiri, kanan, dan bawah bingkai. Sisi atasnya
        // mulai persis di bawah chrome (`chrome_h`) supaya toolbar tidak tertutup WebView2 —
        // chrome digambar di atas bitmap yang hanya setinggi `chrome_h`.
        let f = self.frame_box(r.right, r.bottom);
        let inset = self.s(EDGE + GAP);
        let web_area = RECT {
            left: f.left + inset,
            top: (top + self.s(GAP)).max(f.top + inset),
            right: f.right - inset,
            bottom: f.bottom - inset,
        };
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
        let o = self.omni_rect(r.right);
        let h = self.s(19);
        let (x, w) = (o.left + self.s(34), o.right - o.left - self.s(72) - self.offer_w);
        unsafe {
            let _ = SetWindowPos(self.edit, None, x, o.top + (o.bottom - o.top - h) / 2, w.max(0), h, SWP_NOZORDER | SWP_NOACTIVATE);
            let want = !self.bar_hidden() && !self.set.side_tabs;
            if IsWindowVisible(self.edit).as_bool() != want && !min {
                let _ = ShowWindow(self.edit, if want { SW_SHOWNA } else { SW_HIDE });
            }
        }
        let t = &self.tabs[active];
        let now = (t.id, t.address().to_string());
        if now != self.shown_url && !(self.typed && now.0 == self.shown_url.0) {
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
            let o = self.omni_rect(r.right);
            let mut p = POINT { x: o.left, y: o.bottom + self.s(2) };
            let _ = ClientToScreen(self.hwnd, &mut p);
            let h = self.s(40) * self.sugg.len() as i32;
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

    // ---- tetikus ----

    pub(crate) fn find(&self, x: i32, y: i32) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| hit(r, x, y)).map(|h| h.1)
    }

    pub(crate) fn mouse_down(&mut self, x: i32, y: i32, button: u8) {
        let h = self.find(x, y);
        match (button, h) {
            (0, Some(Hit::Tab(id))) => {
                if let Some(i) = self.index(id) {
                    if i != self.active {
                        self.activate(i);
                    }
                }
            }
            (0, Some(Hit::Omni)) => self.focus_url(),
            (0, _) => {
                if self.cur().page != Page::Web {
                    let _ = unsafe { SetFocus(Some(self.hwnd)) };
                }
            }
            (1, Some(Hit::Tab(id) | Hit::TabClose(id) | Hit::TabAudio(id))) => {
                if let Some(i) = self.index(id) {
                    self.close(i, false);
                }
            }
            (1, Some(Hit::Mark(i))) => {
                if let Some(b) = self.marks.get(i) {
                    let u = b.url.clone();
                    self.open_new(&u);
                }
            }
            (2, Some(Hit::Tab(id) | Hit::TabClose(id) | Hit::TabAudio(id))) => {
                let m = self.index(id).is_some_and(|i| self.tabs[i].muted);
                self.modals.push(Modal::TabMenu(id, m));
            }
            (2, Some(Hit::Mark(i))) => {
                if i < self.marks.len() {
                    self.modals.push(Modal::MarkMenu(i));
                }
            }
            (2, Some(Hit::Row(i) | Hit::RowDel(i))) => self.modals.push(Modal::RowMenu(i)),
            (2, Some(Hit::Ext(i, ext::OPEN))) => self.modals.push(Modal::ExtOne(i)),
            _ => {}
        }
        if button == 0 {
            self.pressed = h;
        }
    }

    pub(crate) fn mouse_up(&mut self, x: i32, y: i32) {
        let p = self.pressed.take();
        let h = self.find(x, y);
        if p != h {
            return;
        }
        let Some(h) = h else { return };
        match h {
            Hit::Tab(_) | Hit::Omni => {}
            Hit::TabClose(id) => {
                if let Some(i) = self.index(id) {
                    self.close(i, false);
                }
            }
            Hit::TabAudio(id) => self.handle(Ev::Mute(id)),
            Hit::NewTab => self.command(Cmd::NewTab),
            Hit::Back => self.command(Cmd::Back),
            Hit::Forward => self.command(Cmd::Forward),
            Hit::Reload => self.command(Cmd::Reload),
            Hit::Home => self.command(Cmd::Home),
            Hit::Star => self.command(Cmd::Star),
            Hit::Menu => self.modals.push(Modal::MainMenu),
            Hit::Wall => self.modals.push(Modal::WallMenu),
            Hit::ClearHistory => self.modals.push(Modal::ConfirmClearHistory),
            Hit::AddMark => self.open_add_mark(),
            Hit::Group(g) => self.handle(Ev::Collapse(g)),
            Hit::Close => self.command(Cmd::Quit),
            Hit::Max if self.user_full => self.set_full(false),
            Hit::Max | Hit::Min => unsafe {
                let how = match h {
                    Hit::Min => SW_MINIMIZE,
                    _ if IsZoomed(self.hwnd).as_bool() => SW_RESTORE,
                    _ => SW_MAXIMIZE,
                };
                let _ = ShowWindow(self.hwnd, how);
            },
            Hit::Meter => self.modals.push(Modal::Meter),
            Hit::Burn => self.command(Cmd::Burn),
            Hit::Shield => self.handle(Ev::Section(3)),
            Hit::Nav(i) => {
                self.section = i;
                self.scroll = 0;
            }
            Hit::Set(key, v) => self.set_option(key, v),
            Hit::Downloads => self.open_page(Page::Downloads),
            Hit::Upgrade => self.upgrade(),
            Hit::NoNews => self.update.news = None,
            Hit::PickDns => self.handle(Ev::Section(7)),
            Hit::Dl(i, what) => self.dl_act(i, what),
            Hit::Ext(i, what) => self.ext_act(i, what),
            Hit::Intro(how) => self.intro_go(how),
            Hit::Login => self.login(),
            Hit::Logout => {
                self.login = None;
                self.logout();
            }
            Hit::Mark(i) => {
                if let Some(b) = self.marks.get(i) {
                    let u = b.url.clone();
                    self.navigate(&u);
                }
            }
            Hit::Row(i) => self.row_click(i),
            Hit::RowDel(i) => match self.cur().page {
                Page::History => {
                    let n = self.history.len();
                    if i < n {
                        self.history.remove(n - 1 - i);
                        self.history_dirty = true;
                    }
                }
                Page::Bookmarks => self.handle(Ev::DelBookmark(i)),
                _ => {}
            },
        }
    }

    pub(crate) fn mouse_move(&mut self, x: i32, y: i32, left: bool) -> bool {
        if let (true, Some(Hit::Tab(id))) = (left, self.pressed) {
            let at = if self.set.side_tabs { (y - self.content.top - self.s(46) + self.side_scroll).max(0) / self.s(37) } else { (x - self.s(10)) / self.tab_w.max(1) };
            let to = at.clamp(0, self.tabs.len() as i32 - 1) as usize;
            if let Some(from) = self.index(id).filter(|f| *f != to) {
                let active = self.tabs.get(self.active).map(|t| t.id);
                let t = self.tabs.remove(from);
                self.tabs.insert(to, t);
                self.active = active.and_then(|a| self.index(a)).unwrap_or(to);
                return true;
            }
        }
        let h = self.find(x, y);
        let changed = h != self.hover;
        self.hover = h;
        changed
    }

    // ---- halaman daftar ----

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

/// Tanggal menurut bahasa yang dipilih. `short` memakai pola ringkas.
pub(crate) fn date(t: &SYSTEMTIME, short: bool) -> String {
    use windows::Win32::Globalization::{GetDateFormatEx, DATE_LONGDATE, ENUM_DATE_FORMATS_FLAGS};
    let mut b = [0u16; 128];
    let loc = HSTRING::from(lang::code());
    let n = unsafe {
        if short {
            GetDateFormatEx(&loc, ENUM_DATE_FORMATS_FLAGS(0), Some(t), w!("d MMM"), Some(&mut b), None)
        } else {
            GetDateFormatEx(&loc, DATE_LONGDATE, Some(t), None, Some(&mut b), None)
        }
    };
    String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
}

/// Teks sebuah kontrol jendela.
pub(crate) fn win_text(h: HWND) -> String {
    let mut buf = [0u16; 2048];
    let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

pub(crate) fn when(unix: u64) -> String {
    let ticks = (unix + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut loc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&ft, &mut utc);
        let _ = SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc);
    }
    format!("{} {:02}:{:02}", date(&loc, true), loc.wHour, loc.wMinute)
}

/// Hanya yang butuh dialog Windows atau menutup jendela; sisanya digambar sendiri di `ui`.
pub(crate) fn run_modal(m: Modal) {
    match m {
        Modal::PickImage => {
            if let Some(p) = crate::pick_image(MAIN.get()) {
                dispatch(Ev::PickedImage(p));
            }
        }
        Modal::Msg(t) => unsafe {
            MessageBoxW(Some(MAIN.get()), &HSTRING::from(t), w!("Madify"), MB_OK | MB_ICONINFORMATION);
        },
        Modal::Private => {
            let r = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--private").spawn());
            if let Err(e) = r {
                run_modal(Modal::Msg(format!("{}\n\n{e}", tr("Jendela privat gagal dibuka."))));
            }
        }
        Modal::Destroy => {
            let _ = unsafe { DestroyWindow(MAIN.get()) };
        }
        _ => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// App kosong untuk pengujian logika murni: tanpa jendela, tanpa mesin.
    pub(crate) fn app() -> App {
        App {
            hwnd: HWND::default(), edit: HWND::default(), popup: HWND::default(), menu: HWND::default(),
            dir: std::env::temp_dir(), private: true, set: Settings::default(), marks: vec![], history: vec![],
            history_dirty: false, history_writer: None, saved_session: String::new(), save_warned: false, env: None, env_creating: false,
            last_death: None, tabs: vec![], active: 0, next_id: 1, closed: vec![], icons: HashMap::new(),
            fav_bytes: HashMap::new(), groups: vec![], modals: vec![], dpi: 96, fonts: Fonts::new(96), dark: true,
            accent: ui::accent_of(true, 0),
            edit_brush: HBRUSH::default(), hits: vec![], hover: None, pressed: None, tab_w: 1, scroll: 0,
            typed: false, shown_url: (0, "\0".into()), sugg: vec![], sugg_sel: -1, completion: String::new(), completion_target: String::new(), completion_off: false, last_typed: String::new(), last_all: String::new(), minimized: false,
            page_full: false, user_full: false, windowed: None, wall: None, frame: None, side_frame: None, bar_frame: None, painting: None, mem: vec![],
            minute: 99, content: RECT::default(), panel: RECT::default(), web: RECT::default(), pop: None, pop_closed: None, anim: HashMap::new(),
            tog: [0.0; 6], side_scroll: 0, offer_w: 0, side_seen: 0, place: None, is_default: false, spin: 0.0,
            anim_ms: 0, section: 0, scroll_max: 0, thumbs: vec![], own_thumb: None, doused: None, lava: 0,
            peek: false, timers: (false, false), dls: dl::Dls::new(), intro: None, account: None, photo: None,
            login: None, update: update::State::new(), extension: ext::State::new(),
        }
    }

    pub(crate) fn tab(id: u64, url: &str) -> Tab {
        Tab {
            id, page: Page::Web, url: url.into(), title: url.into(), icon: None, view: None, creating: false,
            shown: false, err: None, loading: false, back: false, fwd: false, audio: false, muted: false,
            downloads: 0, seen: Instant::now(), pip: false, burn: None, pinned: false, group: 0,
        }
    }

    #[test]
    pub(crate) fn pintasan() {
        assert_eq!(map_key(VK_T.0, true, false, false), Some(Cmd::NewTab));
        assert_eq!(map_key(VK_T.0, true, true, false), Some(Cmd::Reopen));
        assert_eq!(map_key(VK_W.0, true, true, false), Some(Cmd::Quit));
        assert_eq!(map_key(VK_BACK.0, true, false, false), None);
        assert_eq!(map_key(VK_E.0, true, true, false), Some(Cmd::Burn));
        assert_eq!(map_key(VK_P.0, false, false, true), Some(Cmd::Pip));
        assert_eq!(map_key(0x39, true, false, false), Some(Cmd::TabN(8)));
        assert_eq!(map_key(VK_T.0, false, false, false), None);
        // AltGr (Ctrl+Alt) dipakai untuk mengetik, bukan pintasan.
        assert_eq!(map_key(VK_D.0, true, false, true), None);
    }

    #[test]
    pub(crate) fn saran_hanya_diterima_bila_akhiran_masih_terseleksi() {
        let target = "speedtest.net";
        let n = target.encode_utf16().count() as u32;
        // Akhiran ".net" terseleksi dari panjang "speedtest" sampai ujung.
        let typed = "speedtest".encode_utf16().count() as u32;
        assert!(suffix_still_selected(target, Some((typed, n)), target));
        // Tanpa seleksi (kursor di ujung): tidak bisa diterima.
        assert!(!suffix_still_selected(target, Some((n, n)), target));
        // Seleksi tidak sampai ujung: tidak bisa diterima.
        assert!(!suffix_still_selected(target, Some((typed, n - 1)), target));
        // Teks kotak alamat berbeda dari saran: tidak bisa diterima.
        assert!(!suffix_still_selected("speedtes", Some((typed, n - 1)), target));
        // Tanpa saran: tidak bisa diterima.
        assert!(!suffix_still_selected(target, Some((typed, n)), ""));
    }

    #[test]
    pub(crate) fn inline_completion_uses_visited_url_host() {
        let marks = vec![Bookmark { url: "https://speedtest.net/result".into(), title: "Speedtest".into() }];
        let history = vec![Visit { url: "http://www.speedtest.net/".into(), title: "Speedtest".into(), time: 1 }];
        assert_eq!(inline_completion("speedtest", &marks, &history), ("https://speedtest.net/result".into(), ".net".into()));
        assert_eq!(inline_completion("SPEED", &marks, &history), ("https://speedtest.net/result".into(), "test.net".into()));
        assert_eq!(inline_completion("other", &marks, &history), (String::new(), String::new()));
    }

    #[test]
    pub(crate) fn saran_host_tampil_dan_ditolak_dengan_backspace() {
        let marks: Vec<Bookmark> = vec![];
        let history = vec![Visit { url: "http://www.speedtest.net/".into(), title: "Speedtest".into(), time: 1 }];
        // Mengetik "speedtest": saran tampil dan akhiran ".net" terseleksi.
        let (full, suffix) = completion_decision("speedtest", &marks, &history, false).unwrap();
        assert_eq!(full, "speedtest.net");
        assert_eq!(suffix, ".net");
        // Hanya nama host, bukan path.
        let (full, _) = completion_decision("speedte", &marks, &history, false).unwrap();
        assert_eq!(full, "speedtest.net");
        // Spasi di ujung tidak boleh menghasilkan saran aneh.
        assert!(completion_decision("speedtest ", &marks, &history, false).is_none());
        // Tidak cocok -> tidak ada saran.
        assert!(completion_decision("other", &marks, &history, false).is_none());
        // Penolakan mematikan saran.
        assert!(completion_decision("speedtest", &marks, &history, true).is_none());
        // Mengetik huruf baru mematikan penolakan; menghapus mempertahankannya.
        assert!(key_counts_as_typing("speed", "speede"));
        assert!(!key_counts_as_typing("speedt", "speed"));
        assert!(!decide_completion_off("speedte", "speedtest", "speedtest.net", "speedte", false));
        assert!(decide_completion_off("speedtest", "speedtes", "speedtes", "speedtest.net", true));
        assert!(!decide_completion_off("speedtes", "speedtest", "speedtest", "speedtes", true));
        // Siklus ketik -> saran -> Backspace -> hapus semua -> ketik lagi, berulang.
        let mut off = false;
        let mut last = String::new();
        let mut all = String::new();
        for _ in 0..2 {
            for typed in ["s", "sp", "spe", "spee", "speed", "speedt", "speedte", "speedtest"] {
                off = decide_completion_off(&last, typed, typed, &all, off);
                last = typed.to_string();
                all = typed.to_string();
                assert!(!off, "mengetik {typed} harus menghapus penolakan");
                assert_eq!(
                    completion_decision(typed, &marks, &history, off).map(|(f, _)| f),
                    Some("speedtest.net".into())
                );
            }
            // Saran tampil: isi kotak alamat menjadi "speedtest.net" dengan akhiran terseleksi.
            all = "speedtest.net".into();
            // Backspace menghapus akhiran: teks menyusut, saran tidak muncul lagi saat itu.
            off = decide_completion_off(&last, "speedtest", "speedtest", &all, off);
            assert!(off, "Backspace harus menolak saran");
            all = "speedtest".into();
            assert!(completion_decision("speedtest", &marks, &history, off).is_none());
            // Kosongkan kotak alamat lalu ketik ulang: saran harus muncul lagi.
            off = decide_completion_off(&last, "", "", &all, off);
            last.clear();
            all.clear();
            assert!(off, "menghapus semua tetap menolak saran");
        }
    }

    #[test]
    pub(crate) fn enter_membuka_teks_terlihat_dan_saran_terpilih() {
        // Tanpa saran disorot: Enter membuka teks yang tampak di kotak alamat.
        assert_eq!(enter_target("speedtest.net", None), "speedtest.net");
        // Ctrl+L: seluruh alamat terseleksi, Enter membuka alamat itu lagi.
        assert_eq!(enter_target("https://contoh.test/a", None), "https://contoh.test/a");
        // Setelah mengetik lalu Backspace: hanya teks yang tersisa yang dibuka.
        assert_eq!(enter_target("contoh", None), "contoh");
        // Saran yang disorot dengan panah menang selama ada.
        assert_eq!(enter_target("speedtest.net", Some("https://contoh.test/")), "https://contoh.test/");
        // Alamat saran kosong berarti kembali ke teks terlihat.
        assert_eq!(enter_target("speedtest.net", Some("")), "speedtest.net");
    }

    #[test]
    pub(crate) fn halaman_internal() {
        assert!(Page::from_url("madify://HISTORY/") == Page::History);
        assert!(Page::from_url("madify://pengaturan") == Page::Settings);
        assert!(Page::from_url("madify://ngawur") == Page::Home);
        // Fitur Log konsol sudah dihapus: sesi tersimpan berisi madify://logs dibuka sebagai beranda.
        assert!(Page::from_url("madify://logs") == Page::Home);
        assert_eq!(cr(0x112233).0, 0x332211);
    }

    /// A3: klik bookmark yang indeksnya sudah basi (daftar menyusut) tidak boleh panik.
    #[test]
    pub(crate) fn bookmark_basi_tidak_panik() {
        let mut a = app();
        a.marks.push(store::Bookmark { url: "https://a.test/".into(), title: "A".into() });
        a.tabs.push(tab(1, "https://a.test/"));
        a.active = 0;
        // Satu kotak klik berisi Hit::Mark(5), padahal bookmark hanya satu.
        let r = RECT { left: 0, top: 0, right: 10, bottom: 10 };
        a.hits.push((r, Hit::Mark(5)));
        a.mouse_down(5, 5, 1);
        a.mouse_down(5, 5, 2);
        assert_eq!(a.tabs.len(), 1);
        assert!(a.modals.is_empty());
        // Indeks sah tetap bekerja.
        a.hits.clear();
        a.hits.push((r, Hit::Mark(0)));
        a.mouse_down(5, 5, 2);
        assert!(matches!(a.modals.last(), Some(Modal::MarkMenu(0))));
    }

    /// A4: penghitung unduhan tab diturunkan dari daftar unduhan, bukan dari kejadian.
    #[test]
    pub(crate) fn penghitung_unduhan_turunan() {
        let mut a = app();
        a.tabs.push(tab(1, "https://a.test/"));
        a.tabs.push(tab(2, "https://b.test/"));
        a.tabs[0].downloads = 7;
        a.sync_dls();
        assert_eq!(a.tabs[0].downloads, 0);
        assert_eq!(a.tabs[1].downloads, 0);
        assert_eq!(a.dl_count(a.tabs[0].id), 0);
        a.dls.items.push(dl::Dl::running_for_test(a.tabs[0].id));
        a.sync_dls();
        assert_eq!(a.tabs[0].downloads, 1);
        assert!(!a.tabs[0].can_sleep());
        assert_eq!(a.tabs[1].downloads, 0);
    }

    /// B6: "Tutup tab lain" menumpuk tab yang ditutup supaya yang paling kanan dibuka lebih dulu,
    /// dan tumpukan dibatasi 25 entri.
    #[test]
    pub(crate) fn tutup_tab_lain_menumpuk() {
        let mut a = app();
        for i in 1..=4u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        // Tab aktif ditandai `creating` supaya `activate` tidak mencoba membuat mesin WebView2.
        a.tabs[1].creating = true;
        a.active = 1;
        a.handle(Ev::CloseOthers(2));
        assert_eq!(a.tabs.len(), 1);
        assert_eq!(a.tabs[0].id, 2);
        assert_eq!(a.active, 0);
        // Tumpukan terbalik: 4, 3, 1 (kiri ke kanan jadi kanan ke kiri).
        assert_eq!(a.closed.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
            vec!["https://4.test/", "https://3.test/", "https://1.test/"]);
    }

    #[test]
    pub(crate) fn tumpukan_tutup_dibatasi_25() {
        let mut a = app();
        a.closed = (0..25).map(|i| (format!("https://lama{i}.test/"), String::new())).collect();
        for i in 1..=3u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.tabs[0].creating = true;
        a.active = 0;
        a.handle(Ev::CloseOthers(1));
        assert_eq!(a.closed.len(), 25);
        // Entri paling lama terbuang, yang baru masuk di akhir.
        assert_eq!(a.closed.last().unwrap().0, "https://2.test/");
        assert!(!a.closed.iter().any(|c| c.0 == "https://lama0.test/"));
    }

    #[test]
    pub(crate) fn tutup_tab_lain_menyimpan_unduhan() {
        let mut a = app();
        for i in 1..=3u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.tabs[0].creating = true;
        a.tabs[2].downloads = 1;
        a.active = 0;
        a.handle(Ev::CloseOthers(1));
        // Tab yang masih mengunduh tidak ikut ditutup.
        let ids: Vec<u64> = a.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![1, 3]);
        assert_eq!(a.closed.len(), 1);
        assert_eq!(a.closed[0].0, "https://2.test/");
    }

    /// B5: prioritas `||` dan `&&` di `tick()` tidak boleh membuat wallpaper/thumbnail
    /// dihapus saat intro masih tampil.
    #[test]
    pub(crate) fn wallpaper_tidak_dihapus_saat_intro() {
        let mut a = app();
        a.tabs.push(tab(1, "https://a.test/"));
        a.tabs[0].page = Page::Home;
        // Intro masih tampil, tab Home: wallpaper harus bertahan.
        a.intro_start();
        assert!(keep_wallpaper(a.minimized, a.intro.is_some(), a.tabs[a.active].page));
        a.intro = None;
        // Tanpa intro dan tab Home: bertahan.
        assert!(keep_wallpaper(a.minimized, a.intro.is_some(), a.tabs[a.active].page));
        // Tanpa intro dan tab Web: dihapus.
        a.tabs[0].page = Page::Web;
        assert!(!keep_wallpaper(a.minimized, a.intro.is_some(), a.tabs[a.active].page));
        assert!(!keep_wallpaper(false, false, Page::Settings));
    }

    #[test]
    pub(crate) fn wallpaper_keputusan_mencakup_minimized_intro_dan_page() {
        assert!(keep_wallpaper(false, true, Page::Web));
        assert!(keep_wallpaper(false, false, Page::Home));
        assert!(!keep_wallpaper(false, false, Page::Web));
        assert!(!keep_wallpaper(true, true, Page::Home));
    }

    /// B8: menggeser tab tidak boleh mengubah tab aktif ke tab yang salah.
    #[test]
    pub(crate) fn geser_tab_mempertahankan_tab_aktif() {
        let mut a = app();
        for i in 1..=4u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.active = 0;
        a.pressed = Some(Hit::Tab(1));
        // Geser tab pertama ke posisi ketiga: tab aktif (id 1) ikut pindah.
        a.mouse_move(10 + 2 * 1, 0, true);
        let ids: Vec<u64> = a.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![2, 3, 1, 4]);
        assert_eq!(a.tabs[a.active].id, 1);
        assert_eq!(a.active, 2);
    }

    #[test]
    pub(crate) fn geser_tab_lain_tetap_aktif() {
        let mut a = app();
        for i in 1..=3u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.active = 2; // tab id 3
        a.pressed = Some(Hit::Tab(1));
        a.mouse_move(10 + 1, 0, true);
        let ids: Vec<u64> = a.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![2, 1, 3]);
        assert_eq!(a.tabs[a.active].id, 3);
        assert_eq!(a.active, 2);
    }

    /// Keputusan tidur murni: tab aktif (tampil) tidak ditidurkan, tab lain tidur setelah `sleep_secs`.
    #[test]
    pub(crate) fn tidur_jadwal_dasar() {
        let set = Settings { sleep_secs: 30, discard_min: 0, mem_limit: 0, ..Settings::default() };
        let p = SleepPolicy::new(&set, 200);
        let mut t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        let awake = (true, false);
        let asleep = (true, true);
        // Tab aktif sedang tampil: reset umur, tidak tidur.
        t.shown = true;
        assert_eq!(p.act(&t, awake, true, d(31_000)), vec![SleepAction::ResetAge]);
        // Tab lain yang baru dibuka: belum diputuskan.
        t.shown = false;
        assert_eq!(p.act(&t, awake, false, d(5_000)), Vec::<SleepAction>::new());
        // Tab lain yang lewat batas: ditidurkan.
        assert_eq!(p.act(&t, awake, false, d(30_000)), vec![SleepAction::Suspend]);
        // Sudah tidur: tidak ditidurkan dua kali; tanpa `discard_min` view tidak dilepas.
        assert_eq!(p.act(&t, asleep, false, d(30_000)), Vec::<SleepAction>::new());
        // `discard_min` 0 = view tidak pernah dilepas walau lama.
        assert_eq!(p.act(&t, asleep, false, d(9_999_999)), Vec::<SleepAction>::new());
        // Tab tanpa view dilewati (tidak ditidurkan, tidak direset).
        assert_eq!(p.act(&t, (false, false), false, d(30_000)), Vec::<SleepAction>::new());
    }

    /// Tab bersuara, mengunduh, atau memuat tidak ditidurkan; yang menampilkan foto/
    /// video di jendela kecil (PiP) juga tidak.
    #[test]
    pub(crate) fn tab_aktif_bersuara_mengunduh_loading_pip() {
        let set = Settings { sleep_secs: 30, discard_min: 1, mem_limit: 0, ..Settings::default() };
        let p = SleepPolicy::new(&set, 200);
        let mut t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        // Masing-masing penanda menahan tab supaya tidak ditidurkan.
        for (nama, ubah) in [
            ("audio", (|t: &mut Tab| t.audio = true) as fn(&mut Tab)),
            ("downloads", |t: &mut Tab| t.downloads = 1),
            ("loading", |t: &mut Tab| t.loading = true),
            ("pip", |t: &mut Tab| t.pip = true),
        ] {
            let mut x = tab(2, "https://b.test/");
            ubah(&mut x);
            assert_eq!(p.act(&x, (true, false), false, d(60_000)), vec![SleepAction::ResetAge], "{nama}");
            assert!(x.can_sleep() == false, "{nama}");
        }
        // Tab yang sedang ditampilkan punya status sama, tapi tab lain yang sudah tua ditidurkan.
        t.seen = Instant::now();
        assert_eq!(p.act(&t, (true, false), false, d(30_000)), vec![SleepAction::Suspend]);
    }

    /// Batas memori terlampaui: jadwal tidur dipendekkan ke 5 detik.
    #[test]
    pub(crate) fn batas_memori_mempercepat_tidur() {
        let set = Settings { sleep_secs: 30, discard_min: 0, mem_limit: 800, ..Settings::default() };
        let t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        let awake = (true, false);
        // Di bawah batas: 30 detik belum tidur.
        assert_eq!(SleepPolicy::new(&set, 400).act(&t, awake, false, d(10_000)), Vec::<SleepAction>::new());
        // Di atas batas: 5 detik sudah tidur.
        assert_eq!(SleepPolicy::new(&set, 900).act(&t, awake, false, d(5_000)), vec![SleepAction::Suspend]);
        assert_eq!(SleepPolicy::new(&set, 900).act(&t, awake, false, d(4_999)), Vec::<SleepAction>::new());
        // `mem_limit` 0 = tanpa batas.
        let set0 = Settings { mem_limit: 0, ..set.clone() };
        assert_eq!(SleepPolicy::new(&set0, 10_000).act(&t, awake, false, d(10_000)), Vec::<SleepAction>::new());
    }

    /// Tab yang sudah tidur dan lewat `discard_min` dilepas view-nya, kecuali tab aktif.
    #[test]
    pub(crate) fn lepas_dari_memori_setelah_batas() {
        let set = Settings { sleep_secs: 30, discard_min: 1, mem_limit: 0, ..Settings::default() };
        let p = SleepPolicy::new(&set, 200);
        let t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        let asleep = (true, true);
        let awake = (true, false);
        // Lewat 1 menit dan sudah tidur: dilepas.
        assert_eq!(p.act(&t, asleep, false, d(60_000)), vec![SleepAction::DropView]);
        // Tab aktif tidak pernah dilepas view-nya.
        assert_eq!(p.act(&t, asleep, true, d(60_000)), Vec::<SleepAction>::new());
        // Belum cukup lama: tidak dilepas (masih ditidurkan dulu).
        assert_eq!(p.act(&t, asleep, false, d(59_000)), Vec::<SleepAction>::new());
        // Belum tidur: ditidurkan dulu, belum dilepas.
        assert_eq!(p.act(&t, awake, false, d(60_000)), vec![SleepAction::Suspend, SleepAction::DropView]);
    }

    /// Tab Bara: yang waktunya habis ditutup, yang masih mengunduh menunggu, yang belum habis belum.
    #[test]
    pub(crate) fn tab_bara_habis_waktunya() {
        let now = Instant::now();
        let bar = |id: u64, burn: Option<Instant>, downloads: i32| {
            let mut t = tab(id, &format!("https://{id}.test/"));
            t.burn = burn;
            t.downloads = downloads;
            t
        };
        // Yang waktunya sudah lewat ditutup; yang masih mengunduh menunggu; yang belum habis belum.
        let tabs = vec![
            bar(1, Some(now - Duration::from_secs(1)), 0),
            bar(2, Some(now - Duration::from_secs(1)), 1),
            bar(3, Some(now + Duration::from_secs(60)), 0),
            bar(4, None, 0),
        ];
        assert_eq!(burn_due(&tabs, now), Some(0));
        // Yang mengunduh sudah selesai: ikut ditutup.
        let tabs2 = vec![bar(2, Some(now - Duration::from_secs(1)), 0)];
        assert_eq!(burn_due(&tabs2, now), Some(0));
        // Belum ada yang waktunya habis: tidak ada yang ditutup.
        let tabs3 = vec![bar(1, Some(now + Duration::from_secs(30)), 0), bar(2, None, 0)];
        assert_eq!(burn_due(&tabs3, now), None);
    }
}
