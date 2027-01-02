use super::*;

/// Tanggal menurut bahasa yang dipilih. `short` memakai pola ringkas.
#[cfg(windows)]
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

/// Versi non-Windows: tanggal dirakit sendiri dari komponen `SYSTEMTIME`
/// (tidak ada `GetDateFormatEx` di luar Windows).
#[cfg(not(windows))]
pub(crate) fn date(t: &SYSTEMTIME, short: bool) -> String {
    let nama = match lang::code() {
        "zh-CN" => return if short { format!("{}月{}日", t.wMonth, t.wDay) } else { format!("{}年{}月{}日", t.wYear, t.wMonth, t.wDay) },
        "id-ID" => "Jan Feb Mar Apr Mei Jun Jul Agu Sep Okt Nov Des",
        "es-ES" => "ene feb mar abr may jun jul ago sep oct nov dic",
        _ => "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec",
    };
    let b = nama.split(' ').nth(t.wMonth.saturating_sub(1) as usize).unwrap_or("");
    if short {
        format!("{} {}", t.wDay, b)
    } else {
        format!("{} {} {}", t.wDay, b, t.wYear)
    }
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
