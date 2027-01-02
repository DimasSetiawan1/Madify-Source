//! Hubungan dengan Windows dan browser lain: browser default, dan bookmark yang bisa diimpor.
use crate::store::Bookmark;
use std::path::{Path, PathBuf};

const PROG: &str = "MadifyHTML";
const CLIENT: &str = "Software\\Clients\\StartMenuInternet\\Madify";

#[cfg(windows)]
use windows::core::{w, HSTRING, PCWSTR};
#[cfg(windows)]
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
#[cfg(windows)]
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
#[cfg(windows)]
use windows::Win32::UI::Shell::*;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Madify sudah menjadi browser default untuk alamat https.
#[cfg(windows)]
pub fn is_default() -> bool {
    unsafe {
        let Ok(r) = CoCreateInstance::<_, IApplicationAssociationRegistration>(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER) else {
            return false;
        };
        let Ok(p) = r.QueryCurrentDefault(w!("https"), AT_URLPROTOCOL, AL_EFFECTIVE) else { return false };
        let id = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        id == PROG
    }
}

/// Linux/OS lain: tebak dari `xdg-mime`, benar bila handler default memuat "madify".
#[cfg(not(windows))]
pub fn is_default() -> bool {
    let out = std::process::Command::new("xdg-mime").args(["query", "default", "x-scheme-handler/https"]).output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_lowercase().contains("madify"),
        _ => false,
    }
}

/// Daftarkan Madify sebagai browser, khusus pengguna ini. Uninstaller menghapus kunci yang sama.
#[cfg(windows)]
fn register(exe: &Path) -> crate::plat::Result<()> {
    let exe = exe.display();
    let (icon, open) = (format!("\"{exe}\",0"), format!("\"{exe}\" \"%1\""));
    let prog = format!("Software\\Classes\\{PROG}");
    let caps = format!("{CLIENT}\\Capabilities");
    let mut all: Vec<(String, &str, String)> = vec![
        (prog.clone(), "", "Madify Document".into()),
        (format!("{prog}\\DefaultIcon"), "", icon.clone()),
        (format!("{prog}\\shell\\open\\command"), "", open),
        (format!("{prog}\\Application"), "ApplicationName", "Madify".into()),
        (format!("{prog}\\Application"), "ApplicationIcon", icon.clone()),
        (CLIENT.into(), "", "Madify".into()),
        (format!("{CLIENT}\\DefaultIcon"), "", icon.clone()),
        (format!("{CLIENT}\\shell\\open\\command"), "", format!("\"{exe}\"")),
        (caps.clone(), "ApplicationName", "Madify".into()),
        (caps.clone(), "ApplicationDescription", "Lightweight web browser written in Rust".into()),
        (caps.clone(), "ApplicationIcon", icon),
        (format!("{caps}\\StartMenu"), "StartMenuInternet", "Madify".into()),
        ("Software\\RegisteredApplications".into(), "Madify", caps.clone()),
    ];
    all.extend(["http", "https"].map(|p| (format!("{caps}\\URLAssociations"), p, PROG.into())));
    all.extend([".htm", ".html", ".xhtml"].map(|p| (format!("{caps}\\FileAssociations"), p, PROG.into())));
    for (key, name, value) in all {
        let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2) }.ok()?;
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

/// Windows hanya mengizinkan pengguna sendiri yang memilih, jadi halaman pengaturannya dibuka.
#[cfg(windows)]
pub fn ask_default() -> crate::plat::Result<()> {
    register(&std::env::current_exe()?)?;
    unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:defaultapps?registeredAppUser=Madify"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    Ok(())
}

/// Isi `madify.desktop`. Tanda khusus di path dilindungi menurut aturan `Exec` desktop entry.
#[cfg(not(windows))]
fn desktop_entry(exe: &Path) -> String {
    let mut q = String::new();
    for c in exe.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' | '\\' => q.extend(["\\\\", &c.to_string()]),
            '%' => q.push_str("%%"),
            c => q.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Madify\nGenericName=Web Browser\nExec=\"{q}\" %u\nIcon=madify\n\
         Terminal=false\nStartupWMClass=madify\nCategories=Network;WebBrowser;\n\
         MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;\n"
    )
}

/// Daftarkan Madify untuk pengguna ini: entri menu dan ikonnya.
#[cfg(not(windows))]
fn register() -> std::io::Result<()> {
    let share = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let (apps, icons) = (share.join("applications"), share.join("icons/hicolor/256x256/apps"));
    std::fs::create_dir_all(&apps)?;
    std::fs::create_dir_all(&icons)?;
    std::fs::write(icons.join("madify.png"), include_bytes!("../../assets/icon.png"))?;
    std::fs::write(apps.join("madify.desktop"), desktop_entry(&std::env::current_exe()?))?;
    // Daftar jenis berkas dibangun ulang; beberapa desktop melakukannya sendiri.
    let _ = std::process::Command::new("update-desktop-database").arg(&apps).status();
    Ok(())
}

/// Linux/OS lain: setel lewat `xdg-settings`; gagal bila perintahnya tidak ada atau menolak.
#[cfg(not(windows))]
pub fn ask_default() -> crate::plat::Result<()> {
    register().map_err(|e| crate::plat::Error(e.to_string()))?;
    match std::process::Command::new("xdg-settings").args(["set", "default-web-browser", "madify.desktop"]).status() {
        Ok(st) if st.success() => Ok(()),
        _ => Err(crate::plat::Error("Browser default belum bisa diatur di sistem ini.".into())),
    }
}

/// Buka berkas, folder, atau alamat dengan aplikasi bawaan sistem. Prosesnya dipungut
/// di thread lain supaya tidak menjadi zombi.
#[cfg(not(windows))]
pub fn open(what: impl AsRef<std::ffi::OsStr>) {
    if let Ok(mut c) = std::process::Command::new("xdg-open").arg(what).spawn() {
        std::thread::spawn(move || c.wait());
    }
}

/// Berkas bookmark dari browser Chromium di komputer ini: nama browser dan profilnya.
#[cfg(windows)]
pub fn sources() -> Vec<(String, PathBuf)> {
    let env = |n: &str| PathBuf::from(std::env::var_os(n).unwrap_or_default());
    let (local, roam) = (env("LOCALAPPDATA"), env("APPDATA"));
    let mut out = vec![];
    for (name, root) in [
        ("Chrome", local.join("Google\\Chrome\\User Data")),
        ("Edge", local.join("Microsoft\\Edge\\User Data")),
        ("Brave", local.join("BraveSoftware\\Brave-Browser\\User Data")),
        ("Vivaldi", local.join("Vivaldi\\User Data")),
        ("Chromium", local.join("Chromium\\User Data")),
        ("Opera", roam.join("Opera Software\\Opera Stable")),
    ] {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).collect();
        dirs.push(root);
        dirs.sort();
        let found: Vec<PathBuf> = dirs.into_iter().map(|d| d.join("Bookmarks")).filter(|f| f.is_file()).collect();
        for f in &found {
            let profile = f.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
            out.push((if found.len() > 1 { format!("{name} ({profile})") } else { name.into() }, f.clone()));
        }
    }
    out
}

/// Linux/OS lain: Chromium/Chrome/Edge/Brave/Vivaldi/Opera menyimpan bookmark di bawah
/// `$HOME/.config/<vendor>/<browser>`; profil bisa berada di subfolder atau langsung root.
#[cfg(not(windows))]
pub fn sources() -> Vec<(String, PathBuf)> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let cfg = home.join(".config");
    let mut out = vec![];
    for (name, root) in [
        ("Chrome", cfg.join("google-chrome")),
        ("Chromium", cfg.join("chromium")),
        ("Edge", cfg.join("microsoft-edge")),
        ("Brave", cfg.join("BraveSoftware").join("Brave-Browser")),
        ("Vivaldi", cfg.join("vivaldi")),
        ("Opera", cfg.join("opera").join("Opera Stable")),
    ] {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).collect();
        dirs.push(root);
        dirs.sort();
        let found: Vec<PathBuf> = dirs.into_iter().map(|d| d.join("Bookmarks")).filter(|f| f.is_file()).collect();
        for f in &found {
            let profile = f.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
            out.push((if found.len() > 1 { format!("{name} ({profile})") } else { name.into() }, f.clone()));
        }
    }
    out
}

/// Isi berkas bookmark, bar bookmark lebih dulu. Folder diratakan karena Madify tidak memakainya.
pub fn read(raw: &[u8]) -> Option<Vec<Bookmark>> {
    fn walk(v: &serde_json::Value, out: &mut Vec<Bookmark>, depth: u32) {
        let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default();
        let url = text("url");
        if url.starts_with("http://") || url.starts_with("https://") {
            let title = if text("name").is_empty() { crate::store::host_of(url) } else { text("name") };
            out.push(Bookmark { url: url.into(), title: title.into() });
        }
        for c in v.get("children").and_then(|c| c.as_array()).into_iter().flatten().filter(|_| depth < 64) {
            walk(c, out, depth + 1);
        }
    }
    let v: serde_json::Value = serde_json::from_slice(raw).ok()?;
    let roots = v.get("roots")?;
    let mut out = vec![];
    for k in ["bookmark_bar", "other", "synced"] {
        if let Some(r) = roots.get(k) {
            walk(r, &mut out, 0);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn bookmark_chrome() {
        let raw = br#"{"roots":{"other":{"children":[{"name":"C","url":"https://c.id/"}]},
            "bookmark_bar":{"children":[{"name":"A","url":"https://a.id/"},{"name":"F","children":[{"name":"","url":"http://b.id/x"},
            {"name":"js","url":"javascript:alert(1)"}]}]}}}"#;
        let b = super::read(raw).unwrap();
        assert_eq!(b.iter().map(|b| b.title.as_str()).collect::<Vec<_>>(), ["A", "b.id", "C"]);
        assert!(super::read(b"{}").is_none() && super::read(b"rusak").is_none());
    }

    #[cfg(not(windows))]
    #[test]
    fn entri_desktop_melindungi_path() {
        let e = super::desktop_entry(std::path::Path::new("/home/a b/50%/$x/madify"));
        assert!(e.contains("Exec=\"/home/a b/50%%/\\\\$x/madify\" %u\n"), "{e}");
        assert!(e.contains("x-scheme-handler/https;"));
    }

    /// Di Linux/OS lain bookmark Chromium ada di `$HOME/.config/<vendor>/...`,
    /// entah langsung di folder itu maupun di subfolder profil. `sources()` harus
    /// menemukan keduanya, mengurutkan nama profil, dan menyebut nama browser
    /// saja bila profilnya cuma satu.
    #[cfg(not(windows))]
    #[test]
    fn sumber_bookmark_dari_profil_linux() {
        // Folder HOME sendiri supaya tidak mengubah milik pengguna.
        let id = format!("madify-uji-shell-{}", std::process::id());
        let home = std::env::temp_dir().join(&id);
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let cfg = home.join(".config");

        // Chrome: dua profil (Default dan Profile 1) -> namanya harus "Chrome (Default)"
        // dan "Chrome (Profile 1)".
        for prof in ["Default", "Profile 1"] {
            let d = cfg.join("google-chrome").join(prof);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("Bookmarks"), b"{}").unwrap();
        }
        // Chromium: satu profil yang Bookmark-nya langsung di root folder vendor.
        let d = cfg.join("chromium");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Bookmarks"), b"{}").unwrap();

        // Simpan HOME asli lalu ganti sementara.
        let asli = std::env::var_os("HOME");
        std::env::set_var("HOME", &home);
        let hasil = super::sources();
        match asli {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }

        let nama: Vec<&str> = hasil.iter().map(|(n, _)| n.as_str()).collect();
        assert!(nama.contains(&"Chrome (Default)"), "dapat: {nama:?}");
        assert!(nama.contains(&"Chrome (Profile 1)"), "dapat: {nama:?}");
        assert!(nama.contains(&"Chromium"), "profil tunggal harus polos: {nama:?}");
        // Browser yang folder-nya tidak ada tidak boleh muncul.
        assert!(!nama.iter().any(|n| n.starts_with("Brave")), "dapat: {nama:?}");
        // Berkas yang dikembalikan harus benar-benar berkas Bookmarks.
        assert!(hasil.iter().all(|(_, p)| p.ends_with("Bookmarks") && p.is_file()));

        let _ = std::fs::remove_dir_all(&home);
    }
}
