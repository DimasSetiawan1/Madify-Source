//! Pemetaan kejadian jendela untuk lapisan jendela Linux.
//!
//! Modul ini sengaja **tidak** menyentuh `winit` maupun Wayland/X11: isinya
//! hanya padanan nilai dan penerjemahan kejadian menjadi `Ev`, sehingga bisa
//! diuji di mesin tanpa display. Lapisan jendela sungguhan memakai modul ini.
//!
//! Prinsipnya sama dengan backend gambar: bentuk API mengikuti yang dipakai
//! `src/app` (yang aslinya untuk Win32), jadi modul `app`/`ui` tidak perlu tahu
//! OS apa yang sedang dipakai.

use crate::app::{Cmd, Ev};

/// Tombol jendela yang bisa diklik di bilah tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TombolJendela {
    Perkecil,
    Perbesar,
    Tutup,
}

/// Perilaku yang dipilih untuk satu klik pada tombol jendela.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AksiTombol {
    Perkecil,
    Perbesar,
    Tutup,
}

/// Terjemahkan klik tombol jendela menjadi perintah aplikasi.
///
/// Acuan Windows (`main_win.rs`): tombol `Hit::Min`, `Hit::Max`, `Hit::Close`
/// mengirim `Ev::Cmd(Cmd::...)`. Di sini diterjemahkan ke enum yang sama supaya
/// lapisan jendela Linux tidak mengarang perilaku sendiri.
pub fn aksi_tombol(t: TombolJendela) -> AksiTombol {
    match t {
        TombolJendela::Perkecil => AksiTombol::Perkecil,
        TombolJendela::Perbesar => AksiTombol::Perbesar,
        TombolJendela::Tutup => AksiTombol::Tutup,
    }
}

/// Kejadian jendela yang diterjemahkan menjadi `Ev` aplikasi.
///
/// Ini versi OS-netral: lapisan jendela Linux mengisi nilai ini dari
/// `winit::event::WindowEvent`, lalu `ke_ev` menerjemahkannya. Dengan begitu
/// penerjemahan bisa diuji tanpa membuka jendela.
#[derive(Clone, Debug, PartialEq)]
pub enum Jendela {
    /// Jendela diubah ukurannya; `min` benar bila sedang diperkecil (minimize).
    Ukuran { lebar: i32, tinggi: i32, min: bool },
    /// Jendela dipindah.
    Pindah,
    /// Fokus masuk ke jendela.
    Fokus,
    /// Kursor bergerak; `tekan` benar bila ada tombol yang sedang ditekan.
    Kursor { x: i32, y: i32, tekan: bool },
    /// Kursor keluar dari jendela.
    KursorKeluar,
    /// Tombol kiri ditekan (`tombol`: 0 kiri, 1 tengah, 2 kanan).
    Klik { x: i32, y: i32, tombol: u8 },
    /// Tombol kiri dilepas.
    Lepas { x: i32, y: i32 },
    /// Roda bergulir; `delta` positif berarti ke atas.
    Roda { delta: i32 },
    /// Tombol keyboard ditekan, dalam bentuk virtual-key Windows supaya
    /// `app::key_to_cmd` bisa langsung memakainya.
    Tombol { vk: u16 },
    /// Teks diketik (hasil IME). Karakter `\r` / `\n` / `\t` / ESC diterjemahkan
    /// ke ev alamat yang sama dengan kotak EDIT di Windows.
    Ketik { ch: char },
    /// Timer aplikasi: 1 = detik, 2 = animasi, 3 = unduhan, 4 = intip layar.
    Timer { id: usize },
    /// Tema sistem berubah.
    Tema,
    /// Pengguna menutup jendela (tombol X jendela OS).
    Tutup,
    /// Perubahan DPI.
    Dpi { dpi: u32 },
}

/// Terjemahkan kejadian jendela menjadi `Ev` aplikasi.
///
/// `None` berarti kejadian itu tidak menghasilkan `Ev` (mis. ukuran nol).
/// Urutan dan nilainya mengikuti `main_win.rs`:
/// - `WM_SIZE` -> `Ev::Size(min)`
/// - `WM_MOVE` -> `Ev::Moved`
/// - `WM_SETFOCUS` -> `Ev::Focus`
/// - `WM_MOUSEMOVE` -> `Ev::MouseMove(x, y, tekan)`
/// - `WM_MOUSELEAVE` -> `Ev::MouseLeave`
/// - `WM_LBUTTONDOWN`/`WM_MBUTTONDOWN`/`WM_RBUTTONUP` -> `Ev::MouseDown(x, y, tombol)`
/// - `WM_LBUTTONUP` -> `Ev::MouseUp(x, y)`
/// - `WM_MOUSEWHEEL` -> `Ev::Wheel(delta)`
/// - `WM_KEYDOWN` -> `Ev::Key(vk)`
/// - `WM_TIMER` -> `Ev::Tick` / `Ev::Anim` / `Ev::DlTick` / `Ev::Peek`
/// - `WM_SETTINGCHANGE` -> `Ev::Theme`
/// - `WM_CLOSE` -> `Ev::Cmd(Cmd::Quit)`
/// - `WM_DPICHANGED` -> `Ev::Dpi(dpi)`
pub fn ke_ev(j: Jendela) -> Option<Ev> {
    match j {
        Jendela::Ukuran { lebar, tinggi, min } => {
            if lebar <= 0 || tinggi <= 0 {
                return None;
            }
            Some(Ev::Size(min))
        }
        Jendela::Pindah => Some(Ev::Moved),
        Jendela::Fokus => Some(Ev::Focus),
        Jendela::Kursor { x, y, tekan } => Some(Ev::MouseMove(x, y, tekan)),
        Jendela::KursorKeluar => Some(Ev::MouseLeave),
        Jendela::Klik { x, y, tombol } => Some(Ev::MouseDown(x, y, tombol)),
        Jendela::Lepas { x, y } => Some(Ev::MouseUp(x, y)),
        Jendela::Roda { delta } => Some(Ev::Wheel(delta)),
        Jendela::Tombol { vk } => Some(Ev::Key(vk)),
        Jendela::Ketik { ch } => {
            // Sama dengan `pre_translate` untuk kotak EDIT di Windows.
            match ch {
                '\r' | '\n' => Some(Ev::UrlEnter),
                '\t' => Some(Ev::UrlTab),
                '\u{1b}' => Some(Ev::UrlEsc),
                '\u{8}' | '\u{7f}' => Some(Ev::UrlTyped),
                _ => Some(Ev::UrlTyped),
            }
        }
        Jendela::Timer { id } => Some(match id {
            1 => Ev::Tick,
            2 => Ev::Anim,
            3 => Ev::DlTick,
            4 => Ev::Peek,
            _ => Ev::Tick,
        }),
        Jendela::Tema => Some(Ev::Theme),
        Jendela::Tutup => Some(Ev::Cmd(Cmd::Quit)),
        Jendela::Dpi { dpi } => Some(Ev::Dpi(dpi)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tombol_jendela_dipetakan_ke_aksi() {
        assert_eq!(aksi_tombol(TombolJendela::Perkecil), AksiTombol::Perkecil);
        assert_eq!(aksi_tombol(TombolJendela::Perbesar), AksiTombol::Perbesar);
        assert_eq!(aksi_tombol(TombolJendela::Tutup), AksiTombol::Tutup);
    }

    #[test]
    fn ukuran_nol_diabaikan() {
        assert!(ke_ev(Jendela::Ukuran { lebar: 0, tinggi: 100, min: false }).is_none());
        assert!(ke_ev(Jendela::Ukuran { lebar: 100, tinggi: 0, min: false }).is_none());
        assert!(ke_ev(Jendela::Ukuran { lebar: -1, tinggi: 5, min: false }).is_none());
        assert!(ke_ev(Jendela::Ukuran { lebar: 800, tinggi: 600, min: false }).is_some());
    }

    #[test]
    fn timer_dipetakan_ke_nama_yang_sama_dengan_windows() {
        // WM_TIMER di main_win.rs: 2 -> Anim, 3 -> DlTick, 4 -> Peek, lain -> Tick.
        assert!(matches!(ke_ev(Jendela::Timer { id: 1 }), Some(Ev::Tick)));
        assert!(matches!(ke_ev(Jendela::Timer { id: 2 }), Some(Ev::Anim)));
        assert!(matches!(ke_ev(Jendela::Timer { id: 3 }), Some(Ev::DlTick)));
        assert!(matches!(ke_ev(Jendela::Timer { id: 4 }), Some(Ev::Peek)));
        assert!(matches!(ke_ev(Jendela::Timer { id: 9 }), Some(Ev::Tick)));
    }

    #[test]
    fn tombol_tutup_menjadi_perintah_keluar() {
        let ev = ke_ev(Jendela::Tutup);
        assert!(matches!(ev, Some(Ev::Cmd(Cmd::Quit))));
    }

    #[test]
    fn ketik_enter_tab_esc_menjadi_kejadian_alamat() {
        // Sama dengan kotak EDIT Windows: Enter, Tab, ESC punya ev sendiri.
        assert!(matches!(ke_ev(Jendela::Ketik { ch: '\r' }), Some(Ev::UrlEnter)));
        assert!(matches!(ke_ev(Jendela::Ketik { ch: '\n' }), Some(Ev::UrlEnter)));
        assert!(matches!(ke_ev(Jendela::Ketik { ch: '\t' }), Some(Ev::UrlTab)));
        assert!(matches!(ke_ev(Jendela::Ketik { ch: '\u{1b}' }), Some(Ev::UrlEsc)));
        // Huruf biasa -> UrlTyped.
        assert!(matches!(ke_ev(Jendela::Ketik { ch: 'a' }), Some(Ev::UrlTyped)));
    }

    #[test]
    fn kejadian_penunjuk_diteruskan_apa_adanya() {
        assert!(matches!(
            ke_ev(Jendela::Kursor { x: 10, y: 20, tekan: true }),
            Some(Ev::MouseMove(10, 20, true))
        ));
        assert!(matches!(ke_ev(Jendela::KursorKeluar), Some(Ev::MouseLeave)));
        assert!(matches!(ke_ev(Jendela::Klik { x: 1, y: 2, tombol: 1 }), Some(Ev::MouseDown(1, 2, 1))));
        assert!(matches!(ke_ev(Jendela::Lepas { x: 3, y: 4 }), Some(Ev::MouseUp(3, 4))));
        assert!(matches!(ke_ev(Jendela::Roda { delta: -120 }), Some(Ev::Wheel(-120))));
    }

    #[test]
    fn tombol_keyboard_meneruskan_virtual_key() {
        assert!(matches!(ke_ev(Jendela::Tombol { vk: 0x41 }), Some(Ev::Key(0x41))));
    }

    #[test]
    fn dpi_dan_tema_diteruskan() {
        assert!(matches!(ke_ev(Jendela::Dpi { dpi: 144 }), Some(Ev::Dpi(144))));
        assert!(matches!(ke_ev(Jendela::Tema), Some(Ev::Theme)));
    }
}
