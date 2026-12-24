//! Pembaruan: baca rilis terbaru di GitHub, unduh installernya, dan cocokkan sidik SHA-256.
//! Alamat repo diambil dari `repository` di Cargo.toml.
use crate::google::{http, sha256};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

pub(super) struct State {
    pub(super) news: Option<News>,
    pub(super) fetching: bool,
    upd: Option<Receiver<Msg>>,
    asked: Option<Instant>,
}

impl State {
    pub(super) fn new() -> Self {
        Self {
            news: None,
            fetching: false,
            upd: None,
            asked: None,
        }
    }

    pub(super) fn update_job(
        &mut self,
        hwnd: isize,
        f: impl FnOnce() -> Option<Msg> + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.upd = Some(rx);
        std::thread::spawn(move || {
            if let Some(m) = f() {
                let _ = tx.send(m);
                let _ = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(windows::Win32::Foundation::HWND(hwnd as _)),
                        crate::app::WM_UPDATE,
                        windows::Win32::Foundation::WPARAM(0),
                        windows::Win32::Foundation::LPARAM(0),
                    )
                };
            }
        });
    }

    pub(super) fn ask(&mut self, private: bool, enabled: bool) -> bool {
        let due = self
            .asked
            .is_none_or(|t| t.elapsed() > Duration::from_secs(6 * 3600));
        if private || !enabled || !due || self.fetching || crate::store::package().is_some() {
            return false;
        }
        self.asked = Some(Instant::now());
        true
    }

    pub(super) fn take_message(&mut self) -> Option<Msg> {
        self.upd.as_ref().and_then(|r| r.try_recv().ok())
    }
}

#[derive(Clone)]
pub struct News {
    pub version: String,
    url: String,
    sha: String,
}

pub enum Msg {
    News(News),
    Ready(PathBuf),
    Failed(String),
}

const SETUP: &str = "Madify-Setup.exe";

/// (alamat API rilis, awalan alamat unduhan yang dipercaya)
pub fn source() -> Option<(String, String)> {
    if let Some(t) = option_env!("MADIFY_UJI_UPDATE") {
        return Some((format!("{t}latest"), t.into())); // hanya untuk build uji
    }
    let repo = env!("CARGO_PKG_REPOSITORY").trim_end_matches('/');
    let path = repo.strip_prefix("https://github.com/")?;
    Some((
        format!("https://api.github.com/repos/{path}/releases/latest"),
        format!("{repo}/releases/download/"),
    ))
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut n = [0; 3];
    for (i, p) in v.split('.').enumerate() {
        // Buang akhiran pra-rilis / build ("3-beta" -> "3"); tanpa angka sama sekali -> tak terbaca.
        let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
        *n.get_mut(i)? = digits.parse().ok()?;
    }
    Some(n)
}

/// Benar bila `new` lebih baru dari `now`. Versi yang tidak terbaca dianggap tidak baru.
fn newer(new: &str, now: &str) -> bool {
    matches!((numbers(new), numbers(now)), (Some(a), Some(b)) if a > b)
}

/// Rilis terbaru, bila lebih baru dari versi ini dan installernya punya sidik.
pub fn check(api: &str, trusted: &str) -> Option<News> {
    let raw = http("GET", api, "Accept: application/vnd.github+json", &[]).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    let tag = v.get("tag_name")?.as_str()?;
    if !newer(tag, env!("CARGO_PKG_VERSION")) {
        return None;
    }
    let a = v
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(SETUP))?;
    let url = a.get("browser_download_url")?.as_str()?;
    let sha = a.get("digest")?.as_str()?.strip_prefix("sha256:")?;
    let ok = url
        .to_ascii_lowercase()
        .starts_with(&trusted.to_ascii_lowercase());
    ok.then(|| News {
        version: tag.trim_start_matches(['v', 'V']).into(),
        url: url.into(),
        sha: sha.to_ascii_lowercase(),
    })
}

/// Unduh installer ke `dir`. Berkas yang sidiknya tidak cocok tidak pernah ditulis.
pub fn fetch(n: &News, dir: &Path) -> Result<PathBuf, String> {
    let raw = http("GET", &n.url, "", &[])?;
    let got: String = sha256(&raw).iter().map(|b| format!("{b:02x}")).collect();
    if got != n.sha {
        return Err("SHA-256".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = dir.join(SETUP);
    std::fs::write(&file, raw).map_err(|e| e.to_string())?;
    Ok(file)
}

#[cfg(test)]
#[path = "update_test.rs"]
mod tests;
