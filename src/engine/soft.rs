//! Mesin web untuk OS selain Windows: kerangka kosong.
//!
//! Lapisan jendela Linux dan mesin webnya (WebKitGTK) belum ada, jadi semua
//! fungsi di sini hanya mengembalikan nilai default atau galat yang jelas.
//! Bentuk API publiknya sengaja sama persis dengan `win.rs`, sehingga modul
//! `app`, `ui`, dan `services` tidak perlu tahu OS apa yang sedang dipakai.
// Nama method sengaja meniru COM WebView2 (`Close`, `Pause`, `Resume`, `Cancel`).
#![allow(non_snake_case)]

use crate::plat::Result;
use std::cell::Cell;
use std::path::{Path, PathBuf};

thread_local! {
    /// Sama dengan Windows: saklar pemblokir iklan.
    pub static ADBLOCK: Cell<bool> = const { Cell::new(true) };
    /// Tema gelap, dan warna latar sebelum halaman pertama tampil.
    pub static LOOK: Cell<(bool, u32)> = const { Cell::new((true, 0)) };
    /// Jumlah iklan yang diblokir; di OS ini selalu nol.
    pub static BLOCK_COUNT: Cell<u64> = const { Cell::new(0) };
}

/// Nomor tab untuk jendela kecil ekstensi, yang bukan tab.
pub const POP_ID: u64 = u64::MAX;

/// Lingkungan mesin web. Placeholder sampai mesin webnya ada.
#[derive(Clone, Default)]
pub struct Env;

/// Pengendali tampilan mesin web. Placeholder sampai mesin webnya ada.
#[derive(Clone, Default)]
pub struct Controller;

impl Controller {
    /// Lepas pengendali. Di OS ini tidak ada yang dilepas.
    pub unsafe fn Close(&self) {}
}

/// Operasi unduhan dari mesin web. Placeholder sampai mesin webnya ada.
#[derive(Clone, Default)]
pub struct DownloadOp;

impl DownloadOp {
    /// Jeda unduhan. Di OS ini tidak ada unduhan dari mesin.
    pub unsafe fn Pause(&self) {}
    /// Lanjutkan unduhan. Di OS ini tidak ada unduhan dari mesin.
    pub unsafe fn Resume(&self) {}
    /// Batalkan unduhan. Di OS ini tidak ada unduhan dari mesin.
    pub unsafe fn Cancel(&self) {}
}

/// Pesan galat standar untuk semua fungsi mesin yang belum ada di OS ini.
fn belum_ada() -> crate::plat::Error {
    crate::plat::Error("Mesin web belum tersedia di sistem ini.".into())
}

/// Alamat DoH yang dipakai mesin yang sedang menyala; kosong di OS ini.
pub fn dns_active() -> String {
    String::new()
}

/// Alasan kegagalan mesin web; tidak ada mesinnya di OS ini.
pub fn why_failed(_code: i32) -> Option<(&'static str, &'static str)> {
    None
}

/// Siapkan mesin web. Selalu gagal di OS ini sampai mesin webnya ditambahkan.
pub fn create_env(_dir: &Path, _dns: &str) -> Result<()> {
    Err(belum_ada())
}

/// Buat tampilan web baru. Selalu gagal di OS ini sampai mesin webnya ditambahkan.
pub fn create_view(_env: &Env, _hwnd: crate::plat::win::HWND, _id: u64, _private: bool) -> Result<()> {
    Err(belum_ada())
}

/// Satu tampilan web. Semua operasinya no-op di OS ini.
pub struct View {
    pub suspended: bool,
}

impl View {
    /// Buat tampilan dari pengendali. Selalu gagal di OS ini.
    pub fn new(_ctl: Controller, _env: &Env, _id: u64) -> Result<Self> {
        Err(belum_ada())
    }

    /// Ikuti tema gelap/terang aplikasi.
    pub fn scheme(&self) {}
    /// Warna latar sebelum halaman tergambar.
    pub fn paper(&self, _rgb: u32) {}
    /// Alamat halaman saat ini.
    pub fn source(&self) -> String {
        String::new()
    }
    /// Buka alamat.
    pub fn go(&self, _url: &str) -> bool {
        false
    }
    /// Kembali ke halaman sebelumnya.
    pub fn back(&self) {}
    /// Maju ke halaman berikutnya.
    pub fn forward(&self) {}
    /// Muat ulang halaman.
    pub fn reload(&self) {}
    /// Hentikan pemuatan.
    pub fn stop(&self) {}
    /// Atur posisi dan ukuran tampilan.
    pub fn bounds(&self, _r: crate::plat::Rect) {}
    /// Tampilan ikut jendela dipindah.
    pub fn moved(&self) {}
    /// Beri fokus ke halaman.
    pub fn focus(&self) {}
    /// Tampilkan atau sembunyikan tampilan.
    pub fn show(&mut self, _on: bool) {}
    /// Tidurkan tampilan untuk menghemat memori.
    pub fn suspend(&mut self) {}
    /// Bisukan atau nyalakan suara halaman.
    pub fn mute(&self, _on: bool) {}
    /// Buka panel unduhan mesin web.
    pub fn downloads(&self) {}
    /// Hapus data situs.
    pub fn clear_data(&self) {}
    /// Cetak halaman.
    pub fn print(&self) {}
    /// Samakan ekstensi yang dimuat mesin dengan daftar keinginan.
    pub fn sync_exts(&self, _want: Vec<(String, PathBuf, bool, bool)>) {}
    /// Ukur tinggi isi halaman.
    pub fn measure(&self, _wait: u32) {}
    /// Masuk atau keluar mode picture-in-picture.
    pub fn pip(&self, _id: u64) {}
    /// Mode baca.
    pub fn reader(&self, _dark: bool) {}
    /// Tingkat pembesaran saat ini; nol berarti belum diatur.
    pub fn zoom_now(&self) -> f64 {
        0.0
    }
    /// Jalankan JavaScript di halaman.
    pub fn eval(&self, _js: &str) {}
    /// Ubah pembesaran halaman.
    pub fn zoom(&self, _step: f64) {}
}

/// Pesan unduhan yang ditahan pemeriksaan keamanan.
pub const DL_HELD: &str = "Ditahan pemeriksaan keamanan";

/// Akhir unduhan: selesai, dijeda, atau berhenti dengan alasan.
pub enum DlEnd {
    Done,
    Paused,
    Stopped(&'static str),
}

/// Keadaan unduhan yang dibaca dari mesin.
pub struct DlRead {
    pub path: std::path::PathBuf,
    pub got: i64,
    pub total: i64,
    pub end: Option<DlEnd>,
}

/// Keadaan unduhan saat ini. Tidak ada unduhan dari mesin di OS ini.
pub fn dl_read(_op: &DownloadOp) -> DlRead {
    DlRead { path: PathBuf::new(), got: 0, total: 0, end: None }
}

/// Alamat awal unduhan.
pub fn dl_url(_op: &DownloadOp) -> String {
    String::new()
}

/// Apakah unduhan bisa dilanjutkan.
pub fn dl_can_resume(_op: &DownloadOp) -> bool {
    false
}

/// Versi mesin web; kosong di OS ini.
pub fn version() -> &'static str {
    ""
}

/// Laporan pemakaian memori mesin web; kosong di OS ini.
pub fn memory_report(_env: Option<&Env>) -> Vec<(String, u64)> {
    Vec::new()
}
