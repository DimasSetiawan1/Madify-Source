//! Papan klip Windows: menyalin teks biasa (dipakai tombol bagikan).

/// Salin `text` ke papan klip sebagai teks Unicode.
/// Di Windows pakai API DataExchange. Di Linux pakai papan klip GTK; tanpa jendela coba `wl-copy`, lalu
/// `xclip -selection clipboard`, lalu `xsel --clipboard --input`; benar bila
/// salah satu berhasil menulis stdin dan keluar dengan status sukses.
pub fn copy(text: &str) -> bool {
    #[cfg(windows)]
    {
        copy_windows(text)
    }
    #[cfg(not(windows))]
    {
        copy_unix(text)
    }
}

#[cfg(windows)]
fn copy_windows(text: &str) -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let ok = (|| {
            let _ = EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes).ok()?;
            let p = GlobalLock(h);
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p as *mut u16, wide.len());
            let _ = GlobalUnlock(h);
            if SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0))).is_err() {
                return None;
            }
            Some(())
        })();
        let _ = CloseClipboard();
        ok.is_some()
    }
}

/// Kirim teks lewat stdin ke satu program, lalu tunggu sampai keluar.
/// `true` hanya bila proses berhasil di-spawn, stdin tertulis habis, dan exit sukses.
#[cfg(not(windows))]
fn kirim_stdin(program: &str, args: &[&str], text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let Ok(mut child) = Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let tulis_ok = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(text.as_bytes()).is_ok(),
        None => false,
    };
    if !tulis_ok {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    }
    matches!(child.wait(), Ok(st) if st.success())
}

#[cfg(not(windows))]
fn copy_unix(text: &str) -> bool {
    // Urutan sesuai ketersediaan: Wayland dulu, lalu X11 (xclip), lalu xsel.
    crate::salin(text)
        || kirim_stdin("wl-copy", &[], text)
        || kirim_stdin("xclip", &["-selection", "clipboard"], text)
        || kirim_stdin("xsel", &["--clipboard", "--input"], text)
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::kirim_stdin;

    /// Program yang tidak ada di PATH harus dikembalikan sebagai gagal,
    /// bukan panik — supaya rantai `wl-copy || xclip || xsel` bisa lanjut.
    #[test]
    fn program_tidak_ada_dianggap_gagal() {
        assert!(!kirim_stdin("madify-program-yang-tidak-pernah-ada", &[], "teks"));
    }

    /// Program yang membaca stdin sampai habis lalu keluar sukses -> true.
    /// `cat` dipilih karena ada di mana-mana di Linux dan tidak butuh display.
    #[test]
    fn program_sukses_dianggap_berhasil() {
        assert!(kirim_stdin("cat", &[], "halo papan klip"));
    }

    /// Program yang keluar dengan status gagal -> false, walau stdin tertulis.
    #[test]
    fn program_gagal_dianggap_gagal() {
        assert!(!kirim_stdin("false", &[], "teks"));
    }

    /// Teks kosong tetap dikirim (stdin ditutup) dan `cat` tetap sukses.
    #[test]
    fn teks_kosong_tetap_berhasil() {
        assert!(kirim_stdin("cat", &[], ""));
    }
}
