//! Lapisan jendela Linux (L9) di atas `winit` + `softbuffer`.
//!
//! Alur besarnya sama dengan `main_win.rs`:
//! 1. siapkan folder data,
//! 2. buat jendela dan event loop,
//! 3. setiap kejadian jendela diterjemahkan ke `Ev` lewat modul `linux_win`,
//! 4. setelah antrean diproses, `App::paint` menggambar ke `Surface`, lalu
//!    pikselnya disalin ke buffer jendela.
//!
//! Yang **belum** ada di sini: mesin web. `engine::create_view` masih stub,
//! jadi halaman `madify://` (beranda, pengaturan, riwayat) jalan penuh,
//! sedangkan situs web menampilkan panel kosong — sama seperti jendela Windows
//! tanpa WebView2.
//!
//! Semua `cfg(not(windows))` ada di file ini; Windows tidak tersentuh.

use crate::app::{self, App, Ev, APP};
use crate::plat::win::{set_client_size, HWND};
use crate::services::store;
use std::num::NonZeroU32;
use std::rc::Rc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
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
}

impl Status {
    /// Gambar satu frame ke `Surface`, lalu salin ke buffer jendela.
    fn gambar(&mut self) {
        let Some(t) = self.tampilan.as_mut() else { return };
        let size = t.window.inner_size();
        let (w, h) = (size.width as i32, size.height as i32);
        if w <= 0 || h <= 0 {
            return;
        }
        set_client_size(w, h);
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
    }
}

impl ApplicationHandler for Status {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.tampilan.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Madify")
            .with_inner_size(winit::dpi::LogicalSize::new(AWAL_W, AWAL_H));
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
        set_client_size(size.width as i32, size.height as i32);

        // Jendela Linux belum punya kotak EDIT milik OS, jadi semua pegangan
        // tiruan dibiarkan kosong; input karakter ditangani lewat `Jendela::Ketik`.
        let kosong = HWND(std::ptr::null_mut());
        let app = App::new(
            kosong,
            kosong,
            kosong,
            kosong,
            store::data_dir(),
            false,
            96,
        );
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
        self.gambar();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                app::dispatch(Ev::Cmd(app::Cmd::Quit));
                // `Cmd::Quit` bisa menunda penutupan (konfirmasi unduhan).
                let kosong = APP.with(|a| a.borrow().is_none());
                if kosong {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                set_client_size(size.width as i32, size.height as i32);
                if let Some(ev) = crate::linux_win::ke_ev(crate::linux_win::Jendela::Ukuran {
                    lebar: size.width as i32,
                    tinggi: size.height as i32,
                    min: size.width == 0 || size.height == 0,
                }) {
                    app::dispatch(ev);
                }
                self.gambar();
            }
            WindowEvent::RedrawRequested => self.gambar(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        app::drain();
        self.gambar();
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
    let mut status = Status { tampilan: None, buf: None };
    if let Err(e) = event_loop.run_app(&mut status) {
        eprintln!("Madify: event loop berhenti dengan galat: {e}");
        std::process::exit(1);
    }
}
