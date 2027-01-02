//! Lapisan jendela Linux (L9) di atas `winit` + `softbuffer`.
//!
//! Alur besarnya sama dengan `main_win.rs`:
//! 1. siapkan folder data,
//! 2. buat jendela dan event loop,
//! 3. setiap kejadian jendela diterjemahkan ke `Ev` lewat modul `linux_win`,
//! 4. setelah antrean diproses, `App::paint` menggambar ke `Surface`, lalu
//!    pikselnya disalin ke jendela.
//!
//! Hubungan bolak-balik dengan kode `app`/`ui` lewat jembatan di `plat::win`
//! (`JendelaHook`): kode bersama tetap memanggil nama Win32 seperti biasa,
//! lapisan ini yang mengerjakannya.
//!
//! Yang **belum** ada di sini: mesin web. `engine::create_view` masih stub,
//! jadi halaman `madify://` (beranda, pengaturan, riwayat) jalan penuh,
//! sedangkan situs web menampilkan panel kosong — sama seperti jendela Windows
//! tanpa WebView2.
//!
//! Semua `cfg(not(windows))` ada di file ini; Windows tidak tersentuh.

use crate::app::{self, App, Ev, APP, MAIN};
use crate::plat::win::{self, atur_depan, atur_diperbesar, atur_fokus, atur_jendela_utama, atur_seleksi, HWND};
use crate::services::store;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// Ukuran awal jendela (px logis, sama dengan Windows 1200x780 pada DPI 96).
const AWAL_W: u32 = 1200;
const AWAL_H: u32 = 780;

/// Jendela + buffer tampilan, hidup selama event loop.
struct Tampilan {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

/// Status aplikasi yang hidup selama event loop berjalan.
struct Status {
    tampilan: Option<Tampilan>,
    buf: Option<crate::gfx::Surface>,
    /// Pewaktu aplikasi yang menyala: (id `SetTimer`, jeda ms, jatuh tempo).
    timer: Vec<(usize, u32, Instant)>,
    /// Kapan jendela harus digambar ulang (diisi `InvalidateRect`).
    perlu_gambar: bool,
    /// Kapan jendela dimusnahkan (dari `Modal::Destroy`/`DestroyWindow`).
    keluar: bool,
    /// Kotak alamat tiruan: pegangan `EDIT` milik lapisan ini.
    edit: HWND,
    /// Fokus keyboard: 0 = jendela utama, selain itu pegangan kotak isian.
    fokus: usize,
    /// Posisi kursor terakhir (koordinat jendela).
    kursor: (i32, i32),
    /// Apakah tombol kiri sedang ditekan.
    kiri: bool,
    /// Teks kotak alamat tiruan.
    ketik: String,
    /// Posisi sisip (satuan UTF-16) di teks kotak alamat.
    sisip: usize,
    /// Rentang terseleksi di teks kotak alamat (awal, akhir).
    pilih: (usize, usize),
    /// Virtual-key yang sedang ditekan.
    tekan: Vec<u16>,
    /// Posisi jendela di layar (untuk `ClientToScreen`/`GetWindowRect`).
    posisi: (i32, i32),
    /// Perintah jembatan yang butuh kerja nyata (dikerjakan di luar pinjaman `APP`).
    antre: Vec<win::JendelaHook>,
    /// Apakah jendela utama sedang diperbesar.
    besar: bool,
}

impl Status {
    fn baru() -> Self {
        Self {
            tampilan: None,
            buf: None,
            timer: Vec::new(),
            perlu_gambar: false,
            keluar: false,
            edit: HWND(std::ptr::null_mut()),
            fokus: 0,
            kursor: (0, 0),
            kiri: false,
            ketik: String::new(),
            sisip: 0,
            pilih: (0, 0),
            tekan: Vec::new(),
            posisi: (0, 0),
            antre: Vec::new(),
            besar: false,
        }
    }

    /// Kerjakan permintaan jembatan; yang menyentuh jendela ditunda ke `antre`.
    fn layani(&mut self, h: win::JendelaHook) -> win::JendelaBalas {
        let mut b = win::JendelaBalas::default();
        match h {
            win::JendelaHook::Pewaktu { id, ms } => {
                self.timer.retain(|(i, _, _)| *i != id);
                if ms > 0 {
                    self.timer.push((id, ms, Instant::now() + Duration::from_millis(ms as u64)));
                    b.pewaktu_hidup = true;
                }
            }
            win::JendelaHook::GambarUlang => self.perlu_gambar = true,
            win::JendelaHook::Post { pesan } => match pesan {
                app::WM_SCENE => app::post(Ev::SceneReady),
                app::WM_LOGIN => app::post(Ev::LoginDone),
                app::WM_EXT => app::post(Ev::ExtMsg),
                app::WM_UPDATE => app::post(Ev::Update),
                _ => app::post(Ev::Tick),
            },
            win::JendelaHook::Tanya => {
                b.rect = self.rect_jendela();
                b.kursor = self.posisi_kursor();
                b.diperbesar = self.besar;
            }
            win::JendelaHook::Fokus { h } => self.fokus = h,
            win::JendelaHook::PilihTeks { awa, akh } => {
                self.pilih = (awa, akh);
                self.sisip = awa;
            }
            _ => self.antre.push(h),
        }
        b
    }

    /// Persegi jendela utama di layar; dipakai `GetWindowRect`/koordinat kursor.
    fn rect_jendela(&self) -> crate::plat::Rect {
        match &self.tampilan {
            Some(t) => {
                let s = t.window.inner_size();
                crate::plat::Rect {
                    left: self.posisi.0,
                    top: self.posisi.1,
                    right: self.posisi.0 + s.width as i32,
                    bottom: self.posisi.1 + s.height as i32,
                }
            }
            None => crate::plat::Rect::default(),
        }
    }

    /// Posisi kursor di layar (dari posisi kursor terakhir di jendela).
    fn posisi_kursor(&self) -> (i32, i32) {
        (self.posisi.0 + self.kursor.0, self.posisi.1 + self.kursor.1)
    }

    /// Gambar satu frame ke `Surface`, lalu salin ke buffer jendela.
    fn gambar(&mut self) {
        let Some(t) = self.tampilan.as_mut() else { return };
        let size = t.window.inner_size();
        let (w, h) = (size.width as i32, size.height as i32);
        if w <= 0 || h <= 0 {
            return;
        }
        win::set_client_size(w, h);
        // Reuse surface bila ukurannya sama (pola yang sama dengan `App::reuse_surface`).
        let sama = matches!(&self.buf, Some(b) if b.w == w && b.h == h);
        if !sama {
            self.buf = Some(crate::gfx::Surface::new(std::ptr::null_mut(), w, h));
        }
        let buf = self.buf.as_ref().expect("surface baru saja dibuat");
        APP.with(|a| {
            if let Ok(mut a) = a.try_borrow_mut() {
                if let Some(a) = a.as_mut() {
                    a.paint(buf.dc);
                }
            }
        });
        let (Some(nw), Some(nh)) = (NonZeroU32::new(w as u32), NonZeroU32::new(h as u32)) else { return };
        if t.surface.resize(nw, nh).is_err() {
            return;
        }
        let Ok(mut buffer) = t.surface.buffer_mut() else { return };
        buf.pixels_into(&mut buffer);
        let _ = buffer.present();
        self.perlu_gambar = false;
    }

    /// Kerjakan perintah jembatan yang tertunda (di luar pinjaman `APP`).
    fn kerjakan_antre(&mut self) {
        for h in std::mem::take(&mut self.antre) {
            match h {
                win::JendelaHook::Musnah => self.keluar = true,
                win::JendelaHook::Tampilkan { cara } => self.tampilkan(cara),
                win::JendelaHook::Pindah { x, y, w, h } => self.pindah(x, y, w, h),
                win::JendelaHook::Judul { teks } => {
                    if let Some(t) = &self.tampilan {
                        t.window.set_title(&teks);
                    }
                }
                win::JendelaHook::Pesan { teks } => eprintln!("Madify: {teks}"),
                // Dialog berkas belum ada di Linux; tidak ada yang dikembalikan ke aplikasi.
                win::JendelaHook::PilihBerkas => {}
                win::JendelaHook::Tutup
            | win::JendelaHook::Fokus { .. }
            | win::JendelaHook::PilihTeks { .. }
            | win::JendelaHook::Tanya
            | win::JendelaHook::GambarUlang
            | win::JendelaHook::Post { .. }
            | win::JendelaHook::Pewaktu { .. }
            | win::JendelaHook::LayarPenuh { .. } => {}
            }
        }
    }

    /// `ShowWindow` dari kode bersama: perbesar, pulihkan, kecilkan, atau tampilkan.
    fn tampilkan(&mut self, cara: i32) {
        let Some(t) = &self.tampilan else { return };
        // `SW_SHOWMAXIMIZED` dan `SW_MAXIMIZE` bernilai sama (3), jadi cukup satu cabang.
        if cara == win::SW_HIDE.0 {
            return;
        } else if cara == win::SW_MINIMIZE.0 || cara == win::SW_SHOWMINIMIZED.0 {
            t.window.set_minimized(true);
        } else if cara == win::SW_MAXIMIZE.0 {
            t.window.set_minimized(false);
            t.window.set_maximized(true);
            self.besar = true;
            atur_diperbesar(true);
        } else if cara == win::SW_RESTORE.0 {
            t.window.set_minimized(false);
            t.window.set_maximized(false);
            self.besar = false;
            atur_diperbesar(false);
        } else {
            t.window.set_minimized(false);
        }
        self.perlu_gambar = true;
    }

    /// `SetWindowPos` dari kode bersama.
    fn pindah(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let Some(t) = &self.tampilan else { return };
        if w > 0 && h > 0 {
            let _ = t.window.request_inner_size(winit::dpi::LogicalSize::new(w as u32, h as u32));
        }
        if x != 0 || y != 0 {
            t.window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        }
        self.perlu_gambar = true;
    }

    /// `SetWindowPos` layar penuh: hilangkan bingkai dan isi seluruh monitor.
    fn layar_penuh(&mut self, on: bool) {
        let Some(t) = &self.tampilan else { return };
        t.window.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
        self.perlu_gambar = true;
    }

    /// Jendela ditinggalkan: bersihkan fokus.
    fn fokus_hilang(&mut self) {
        atur_fokus(HWND(std::ptr::null_mut()));
        self.fokus = 0;
        app::post(Ev::Focus);
    }

    /// Tombol keyboard ditekan/dilepas (dipanggil dari `window_event`).
    fn tombol(&mut self, event: &winit::event::KeyEvent) {
        let vk = vk_dari(&event.logical_key, event.physical_key);
        let turun = event.state == ElementState::Pressed;
        if let Some(vk) = vk {
            if turun && !event.repeat {
                if !self.tekan.contains(&vk) {
                    self.tekan.push(vk);
                }
            } else if !turun {
                self.tekan.retain(|k| *k != vk);
            }
            win::tekan_tombol(vk, turun);
        }
        if !turun {
            return;
        }
        // Pintasan aplikasi (Ctrl+T, F5, F11, Alt+Kiri, ...) lebih dulu, sama seperti
        // `pre_translate` di Windows; saat sambutan tampil, `App::command` yang menyaring.
        if let Some(vk) = vk {
            if let Some(c) = app::key_to_cmd(vk) {
                app::post(Ev::Cmd(c));
                return;
            }
        }
        // Kotak alamat fokus: tombol khusus menyunting teks.
        if self.fokus != 0 {
            let vk = vk.unwrap_or(0);
            if self.ctrl() {
                match win::VIRTUAL_KEY(vk) {
                    win::VK_BACK => {
                        self.hapus_kata();
                        return;
                    }
                    win::VK_A => {
                        let n = self.ketik.encode_utf16().count();
                        self.pilih = (0, n);
                        return;
                    }
                    win::VK_C | win::VK_X | win::VK_V | win::VK_Z => return,
                    _ => {}
                }
            }
            let ev = match win::VIRTUAL_KEY(vk) {
                win::VK_RETURN => Some(Ev::UrlEnter),
                win::VK_TAB => Some(Ev::UrlTab),
                win::VK_ESCAPE => Some(Ev::UrlEsc),
                win::VK_DOWN => Some(Ev::UrlArrow(1)),
                win::VK_UP => Some(Ev::UrlArrow(-1)),
                win::VK_RIGHT if self.akhiran_terseleksi() => Some(Ev::UrlAccept),
                win::VK_BACK => {
                    self.hapus_karakter(false);
                    app::set_teks_kotak_alamat(&self.ketik);
                    Some(Ev::UrlTyped)
                }
                win::VIRTUAL_KEY(0x2e) => {
                    self.hapus_karakter(true);
                    app::set_teks_kotak_alamat(&self.ketik);
                    Some(Ev::UrlTyped)
                }
                win::VK_LEFT if self.sisip > 0 && !self.akhiran_terseleksi() => {
                    self.sisip -= 1;
                    self.pilih = (self.sisip, self.sisip);
                    None
                }
                win::VK_LEFT => {
                    self.sisip = 0;
                    self.pilih = (0, 0);
                    None
                }
                win::VIRTUAL_KEY(0x23) => {
                    let n = self.ketik.encode_utf16().count();
                    self.sisip = n;
                    self.pilih = (n, n);
                    None
                }
                win::VIRTUAL_KEY(0x24) => {
                    self.sisip = 0;
                    self.pilih = (0, 0);
                    None
                }
                _ => None,
            };
            if let Some(ev) = ev {
                app::post(ev);
                return;
            }
        }
        if let Some(vk) = vk {
            app::post(Ev::Key(vk));
        }
    }

    /// Apakah Ctrl sedang ditekan.
    fn ctrl(&self) -> bool {
        self.tekan.iter().any(|k| *k == win::VK_CONTROL.0)
    }

    /// Apakah akhiran saran (teks di kanan titik sisip) sedang terseleksi.
    fn akhiran_terseleksi(&self) -> bool {
        let n = self.ketik.encode_utf16().count();
        let (a, b) = self.pilih;
        a < b && b == n && a == self.sisip
    }

    /// Hapus satu karakter di posisi sisip (atau seleksi); `maju` = Delete.
    fn hapus_karakter(&mut self, maju: bool) {
        let satuan: Vec<u16> = self.ketik.encode_utf16().collect();
        let n = satuan.len();
        let (mut a, mut b) = self.pilih;
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let (a, b) = (a.min(n), b.min(n));
        let (x, y) = if a == b {
            if maju && b < n {
                (b, b + 1)
            } else if !maju && a > 0 {
                (a - 1, a)
            } else {
                return;
            }
        } else {
            (a, b)
        };
        let mut baru: Vec<u16> = Vec::with_capacity(n);
        baru.extend_from_slice(&satuan[..x]);
        baru.extend_from_slice(&satuan[y..]);
        self.ketik = String::from_utf16_lossy(&baru);
        let n = baru.len();
        self.sisip = x.min(n);
        self.pilih = (self.sisip, self.sisip);
    }

    /// Hapus satu kata di kiri posisi sisip (Ctrl+Backspace).
    fn hapus_kata(&mut self) {
        let satuan: Vec<u16> = self.ketik.encode_utf16().collect();
        let n = satuan.len();
        let (a, b) = self.pilih;
        if a != b {
            self.hapus_karakter(true);
            app::set_teks_kotak_alamat(&self.ketik);
            app::post(Ev::UrlTyped);
            return;
        }
        let mut i = a.min(n);
        while i > 0 && satuan[i - 1] == b' ' as u16 {
            i -= 1;
        }
        while i > 0 && satuan[i - 1] != b' ' as u16 && satuan[i - 1] != b'/' as u16 && satuan[i - 1] != b'.' as u16 {
            i -= 1;
        }
        self.pilih = (i, a.min(n));
        self.hapus_karakter(true);
        app::set_teks_kotak_alamat(&self.ketik);
        app::post(Ev::UrlTyped);
    }

    /// Sisipkan teks yang diketik (huruf, hasil IME) ke kotak alamat.
    fn sisip_teks(&mut self, s: &str) {
        if self.fokus == 0 {
            return;
        }
        let mut satuan: Vec<u16> = self.ketik.encode_utf16().collect();
        let n = satuan.len();
        let (mut a, mut b) = self.pilih;
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let (a, b) = (a.min(n), b.min(n));
        let baru: Vec<u16> = s.encode_utf16().collect();
        satuan.splice(a..b, baru.iter().copied());
        self.ketik = String::from_utf16_lossy(&satuan);
        self.sisip = a + baru.len();
        self.pilih = (self.sisip, self.sisip);
        app::set_teks_kotak_alamat(&self.ketik);
        app::post(Ev::UrlTyped);
    }

    /// Klik tetikus: laporkan posisi, lalu serahkan ke aplikasi.
    fn klik(&mut self, x: i32, y: i32, button: u8) {
        self.kursor = (x, y);
        if button == 0 {
            self.kiri = true;
            // Klik di mana pun memindahkan fokus ke jendela utama; aplikasi lalu
            // memutuskan apakah `Hit::Omni` yang diklik lewat `focus_url`.
            if self.fokus != 0 {
                self.fokus = 0;
                atur_fokus(HWND(std::ptr::null_mut()));
            }
        }
        app::post(Ev::MouseDown(x, y, button));
    }

    /// Lepas tombol kiri.
    fn lepas(&mut self, x: i32, y: i32) {
        self.kursor = (x, y);
        self.kiri = false;
        app::post(Ev::MouseUp(x, y));
    }
}

/// Virtual-key Windows dari tombol winit; `None` bila tak dikenal.
///
/// Padanan ini dipakai `app::key_to_cmd` dan `App::on_key`, jadi nilainya harus
/// sama dengan konstanta `VK_*` di `plat::win`.
fn vk_dari(k: &Key, fisik: winit::keyboard::PhysicalKey) -> Option<u16> {
    let vk = match k {
        Key::Named(NamedKey::Enter) => Some(0x0d),
        Key::Named(NamedKey::Tab) => Some(0x09),
        Key::Named(NamedKey::Backspace) => Some(0x08),
        Key::Named(NamedKey::Escape) => Some(0x1b),
        Key::Named(NamedKey::Space) => Some(0x20),
        Key::Named(NamedKey::ArrowLeft) => Some(0x25),
        Key::Named(NamedKey::ArrowUp) => Some(0x26),
        Key::Named(NamedKey::ArrowRight) => Some(0x27),
        Key::Named(NamedKey::ArrowDown) => Some(0x28),
        Key::Named(NamedKey::Delete) => Some(0x2e),
        Key::Named(NamedKey::Home) => Some(0x24),
        Key::Named(NamedKey::End) => Some(0x23),
        Key::Named(NamedKey::Shift) => Some(0x10),
        Key::Named(NamedKey::Control) => Some(0x11),
        Key::Named(NamedKey::Alt) => Some(0x12),
        Key::Named(NamedKey::F4) => Some(0x73),
        Key::Named(NamedKey::F5) => Some(0x74),
        Key::Named(NamedKey::F6) => Some(0x75),
        Key::Named(NamedKey::F11) => Some(0x7a),
        Key::Named(NamedKey::PageUp) => Some(0x21),
        Key::Named(NamedKey::PageDown) => Some(0x22),
        Key::Character(s) => {
            let c = s.chars().next()?;
            if c.is_ascii_alphanumeric() {
                Some(c.to_ascii_uppercase() as u16)
            } else {
                match c {
                    ',' => Some(0xbc),
                    '+' | '=' => Some(0xbb),
                    '-' => Some(0xbd),
                    _ => None,
                }
            }
        }
        _ => None,
    };
    // Tombol khusus yang dikenali lewat kode fisik bila nama logisnya tak cocok.
    match vk {
        Some(v) => Some(v),
        None => match fisik {
            winit::keyboard::PhysicalKey::Code(c) => match c {
                winit::keyboard::KeyCode::F4 => Some(0x73),
                winit::keyboard::KeyCode::F5 => Some(0x74),
                winit::keyboard::KeyCode::F6 => Some(0x75),
                winit::keyboard::KeyCode::F11 => Some(0x7a),
                _ => None,
            },
            _ => None,
        },
    }
}

impl ApplicationHandler<()> for Status {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.tampilan.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Madify")
            .with_inner_size(winit::dpi::LogicalSize::new(AWAL_W, AWAL_H))
            .with_min_inner_size(winit::dpi::LogicalSize::new(480, 360));
        let Ok(window) = event_loop.create_window(attrs) else {
            eprintln!("Madify: jendela tidak bisa dibuat.");
            event_loop.exit();
            return;
        };
        let window = Rc::new(window);
        let Ok(context) = softbuffer::Context::new(window.clone()) else {
            eprintln!("Madify: konteks tampilan tidak bisa dibuat.");
            event_loop.exit();
            return;
        };
        let Ok(surface) = softbuffer::Surface::new(&context, window.clone()) else {
            eprintln!("Madify: buffer tampilan tidak bisa dibuat.");
            event_loop.exit();
            return;
        };
        let size = window.inner_size();
        win::set_client_size(size.width as i32, size.height as i32);

        // Jendela utama diberi pegangan tiruan supaya `app` bisa membandingkannya dengan
        // `self.hwnd`. Kotak alamat (EDIT) menjadi kotak isian milik lapisan ini.
        let utama = HWND(1 as *mut std::ffi::c_void);
        let edit = HWND(2 as *mut std::ffi::c_void);
        MAIN.set(utama);
        atur_jendela_utama(utama);
        self.edit = edit;
        self.fokus = 0;
        atur_fokus(utama);
        atur_depan(utama);
        atur_seleksi(0, 0);

        let app = App::new(utama, edit, HWND(std::ptr::null_mut()), HWND(std::ptr::null_mut()), store::data_dir(), false, 96);
        APP.set(Some(app));
        APP.with(|a| {
            if let Ok(mut a) = a.try_borrow_mut() {
                if let Some(a) = a.as_mut() {
                    a.start(None);
                }
            }
        });
        app::drain();
        self.tampilan = Some(Tampilan { window, surface });
        self.perlu_gambar = true;
        self.gambar();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                app::post(Ev::Cmd(app::Cmd::Quit));
                app::drain();
                self.kerjakan_antre();
                if self.keluar || APP.with(|a| a.borrow().is_none()) {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                win::set_client_size(size.width as i32, size.height as i32);
                if let Some(ev) = crate::linux_win::ke_ev(crate::linux_win::Jendela::Ukuran {
                    lebar: size.width as i32,
                    tinggi: size.height as i32,
                    min: size.width == 0 || size.height == 0,
                }) {
                    app::post(ev);
                }
                self.perlu_gambar = true;
            }
            WindowEvent::Moved(p) => {
                self.posisi = (p.x, p.y);
                app::post(Ev::Moved);
            }
            WindowEvent::Focused(true) => {
                atur_depan(MAIN.get());
                app::post(Ev::Focus);
            }
            WindowEvent::Focused(false) => self.fokus_hilang(),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let dpi = (scale_factor * 96.0).round().max(96.0) as u32;
                app::post(Ev::Dpi(dpi));
                self.perlu_gambar = true;
            }
            WindowEvent::RedrawRequested => self.gambar(),
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as i32, position.y as i32);
                self.kursor = (x, y);
                app::post(Ev::MouseMove(x, y, self.kiri));
            }
            WindowEvent::CursorLeft { .. } => app::post(Ev::MouseLeave),
            WindowEvent::MouseInput { state, button, .. } => {
                let (x, y) = self.kursor;
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => self.klik(x, y, 0),
                    (MouseButton::Left, ElementState::Released) => self.lepas(x, y),
                    (MouseButton::Middle, ElementState::Pressed) => self.klik(x, y, 1),
                    (MouseButton::Right, ElementState::Released) => self.klik(x, y, 2),
                    (MouseButton::Back, ElementState::Released) => app::post(Ev::Cmd(app::Cmd::Back)),
                    (MouseButton::Forward, ElementState::Released) => app::post(Ev::Cmd(app::Cmd::Forward)),
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y * 120.0) as i32,
                    MouseScrollDelta::PixelDelta(p) => (p.y * 3.0) as i32,
                };
                if d != 0 {
                    app::post(Ev::Wheel(d));
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.tombol(&event),
            WindowEvent::Ime(Ime::Commit(s)) => self.sisip_teks(&s),
            WindowEvent::Ime(Ime::Preedit(..)) => {}
            WindowEvent::ModifiersChanged(m) => {
                let st = m.state();
                for (vk, on) in [(0x11u16, st.control_key()), (0x10, st.shift_key()), (0x12, st.alt_key())] {
                    if on {
                        if !self.tekan.contains(&vk) {
                            self.tekan.push(vk);
                        }
                    } else {
                        self.tekan.retain(|k| *k != vk);
                    }
                    win::tekan_tombol(vk, on);
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: ()) {}

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // 1. Aplikasi memproses antreannya (kejadian + perintah jembatan).
        app::drain();
        // 2. Perintah jembatan yang tertunda (jendela, judul, musnah) dikerjakan.
        self.kerjakan_antre();
        // 3. Pewaktu aplikasi: kirim kejadian yang sudah jatuh tempo.
        let now = Instant::now();
        let jatuh: Vec<(usize, u32)> = self
            .timer
            .iter()
            .filter(|(_, _, t)| *t <= now)
            .map(|(i, ms, _)| (*i, *ms))
            .collect();
        for (id, ms) in &jatuh {
            if let Some(e) = self.timer.iter_mut().find(|(i, _, _)| i == id) {
                e.2 = now + Duration::from_millis((*ms).max(1) as u64);
            }
            if let Some(ev) = crate::linux_win::ke_ev(crate::linux_win::Jendela::Timer { id: *id }) {
                app::post(ev);
            }
        }
        if !jatuh.is_empty() {
            app::drain();
            self.kerjakan_antre();
        }
        // 4. Gambar ulang bila ada yang berubah, lalu tidur sampai kejadian berikutnya.
        if self.perlu_gambar {
            self.gambar();
        }
        if self.keluar || APP.with(|a| a.borrow().is_none()) {
            self.keluar = false;
            event_loop.exit();
            return;
        }
        let mut batas: Option<Instant> = None;
        for (_, _, t) in &self.timer {
            batas = Some(match batas {
                Some(b) => b.min(*t),
                None => *t,
            });
        }
        match batas {
            Some(t) => event_loop.set_control_flow(ControlFlow::WaitUntil(t)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

/// Jalankan Madify dengan lapisan jendela Linux.
pub fn main() {
    // Kendali CLI tetap jalan walau ada atau tidak ada jendela.
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = crate::ipc::run(&argv) {
        std::process::exit(code);
    }
    let event_loop = match EventLoop::new() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Madify: event loop gagal dibuat di sistem ini ({e}).");
            eprintln!("Di lingkungan tanpa display (mis. SSH tanpa X/Wayland), GUI tidak bisa dibuka.");
            std::process::exit(1);
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut status = Status::baru();
    // Pasang jembatan: kode `app`/`ui` memanggil nama Win32, lapisan ini yang mengerjakannya.
    // Penangan hanya dipanggil dari thread event loop ini, jadi penunjuknya sah.
    let p = &mut status as *mut Status;
    win::pasang_jendela(Box::new(move |h: win::JendelaHook| unsafe { (*p).layani(h) }));
    let hasil = event_loop.run_app(&mut status);
    win::lepas_jendela();
    if let Err(e) = hasil {
        eprintln!("Madify: event loop berhenti dengan galat: {e}");
        std::process::exit(1);
    }
}
