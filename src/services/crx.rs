//! Ekstensi dari Chrome Web Store: unduh paketnya, cocokkan pemiliknya, bongkar, dan baca manifestnya.
use crate::google::{http_max, sha256};
use crate::lang::{tr, trf};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const STORE: &str = "https://chromewebstore.google.com/category/extensions";
const MAX: usize = 120_000_000;

#[derive(Clone, Default)]
pub struct Info {
    pub name: String,
    pub version: String,
    pub about: String,
    /// Halaman tombol dan halaman pilihan, relatif terhadap folder ekstensi.
    pub popup: String,
    pub options: String,
    pub icon: Option<PathBuf>,
    /// Yang bisa dilakukan ekstensi ini, dalam bahasa pengguna.
    pub access: Vec<String>,
    /// Izin mentah, untuk mengetahui apakah pembaruan meminta lebih.
    wants: Vec<String>,
}

pub enum Msg {
    Ready(String, Info),
    Failed(String),
}

fn valid(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// Alamat ini paket ekstensi (`.crx`) dari host yang memang menyediakan paket ekstensi.
pub fn is_crx(url: &str) -> bool {
    let base = url.split(['?', '#']).next().unwrap_or(url);
    let Some(rest) = base.strip_prefix("https://").or_else(|| base.strip_prefix("http://")) else { return false };
    let Some((host, path)) = rest.split_once('/') else { return false };
    let trusted = matches!(host, "clients2.google.com" | "chromewebstore.googleapis.com" | "clients2.googleusercontent.com");
    if !trusted {
        return false;
    }
    path.to_ascii_lowercase().ends_with(".crx")
        || (host == "clients2.google.com" && path.starts_with("service/update2/crx") && url.contains("id%3D"))
}

/// Id ekstensi di dalam alamat paket: parameter `x` (`id%3D<id>%26uc`) atau
/// nama berkas `<id>.crx`.
pub fn crx_id(url: &str) -> Option<&str> {
    if !is_crx(url) {
        return None;
    }
    // Alamat `<id>.crx`: id-nya nama berkasnya sendiri.
    let base = url.split(['?', '#']).next().unwrap_or(url);
    let file = base.rsplit('/').next().unwrap_or(base);
    if file.len() > 4 && file[file.len() - 4..].eq_ignore_ascii_case(".crx") && valid(&file[..file.len() - 4]) {
        return Some(&file[..file.len() - 4]);
    }
    // Alamat layanan paket: id ada di query, ter-encode (`x=id%3D<id>%26uc`) atau polos (`x=id=<id>`).
    let query = url.split(['?', '#']).nth(1).unwrap_or("");
    let mut rest = query;
    while let Some(at) = rest.find("id%3D").or_else(|| rest.find("id=")) {
        let sep = if rest[at..].starts_with("id%3D") { 5 } else { 3 };
        let value = &rest[at + sep..];
        let n = value.bytes().take_while(|b| (b'a'..=b'p').contains(b)).count();
        if n == 32 {
            return Some(&value[..32]);
        }
        rest = &rest[at + 1..];
    }
    None
}

/// Id ekstensi bila alamat ini halaman ekstensi di Chrome Web Store.
pub fn store_id(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://chromewebstore.google.com/")
        .or_else(|| url.strip_prefix("https://chrome.google.com/webstore/"))?;
    let path = rest.split(['?', '#']).next()?;
    let mut parts = path.split('/');
    while let Some(seg) = parts.next() {
        if seg == "detail" {
            return parts.find(|p| valid(p));
        }
    }
    None
}

pub fn folder(dir: &Path, id: &str) -> PathBuf {
    dir.join("ekstensi").join(id)
}

/// Berkas paket `.crx` yang ditangkap saat mulai diunduh: diunduh ke folder data
/// Madify, bukan ke folder Unduhan pengguna, lalu dibaca sekali oleh alur ekstensi.
pub fn download_path(dir: &Path, id: &str) -> PathBuf {
    dir.join("ekstensi").join(format!("{id}.crx"))
}

fn varint(b: &mut &[u8]) -> Option<u64> {
    let mut v = 0u64;
    for i in 0..10 {
        let (x, rest) = b.split_first()?;
        *b = rest;
        v |= ((x & 0x7f) as u64) << (7 * i);
        if x & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// Isian bertipe byte dari satu pesan protobuf: (nomor, isi).
fn fields(mut b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut out = vec![];
    while !b.is_empty() {
        let tag = varint(&mut b)?;
        if tag & 7 != 2 {
            return None;
        }
        let n = varint(&mut b)? as usize;
        out.push((tag >> 3, b.get(..n)?));
        b = &b[n..];
    }
    Some(out)
}

/// Pisahkan paket CRX3 menjadi kunci publik pemiliknya dan arsip ZIP-nya.
/// Paket yang kuncinya bukan milik `id` ditolak.
fn split<'a>(raw: &'a [u8], id: &str) -> Option<(&'a [u8], &'a [u8])> {
    let num = |at: usize| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?) as usize);
    if !raw.starts_with(b"Cr24") || num(4)? != 3 {
        return None;
    }
    let end = num(8)?.checked_add(12)?;
    let (head, zip) = (raw.get(12..end)?, raw.get(end..)?);
    let key = fields(head)?.into_iter().filter(|f| f.0 == 2 || f.0 == 3).find_map(|(_, proof)| {
        let key = fields(proof)?.into_iter().find(|f| f.0 == 1)?.1;
        let own: String = sha256(key)[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect();
        (own == id).then_some(key)
    })?;
    zip.starts_with(b"PK").then_some((key, zip))
}

fn b64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn json(file: &Path) -> Option<Value> {
    let raw = std::fs::read(file).ok()?;
    serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw)).ok()
}

/// Teks manifest; `__MSG_nama__` diambil dari folder bahasa ekstensi.
fn text(dir: &Path, m: &Value, s: &str) -> String {
    let Some(key) = s.strip_prefix("__MSG_").and_then(|s| s.strip_suffix("__")) else { return s.into() };
    let code = crate::lang::code().replace('-', "_");
    let own = m["default_locale"].as_str().unwrap_or("en");
    for l in [code.as_str(), code.split('_').next().unwrap_or("en"), own, "en"] {
        let Some(v) = json(&dir.join("_locales").join(l).join("messages.json")) else { continue };
        let hit = v.as_object().and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)));
        if let Some(t) = hit.and_then(|(_, v)| v["message"].as_str()) {
            return t.into();
        }
    }
    key.into()
}

/// Berkas di dalam folder ekstensi; alamat yang keluar dari folder itu tidak dipakai.
fn page(v: &Value) -> String {
    let p = v.as_str().unwrap_or("").trim_start_matches('/');
    if p.contains("..") || p.contains(':') || p.contains('\\') { String::new() } else { p.into() }
}

fn access(wants: &[String]) -> Vec<String> {
    let host = |w: &&String| w.contains("://") || *w == "<all_urls>";
    let every = |w: &String| w == "<all_urls>" || w.split_once("://").is_some_and(|(_, r)| r.starts_with("*/"));
    let mut out = vec![];
    if wants.iter().any(every) {
        out.push(tr("Membaca dan mengubah isi semua situs yang kamu buka").to_string());
    } else {
        let mut sites: Vec<&str> = wants.iter().filter(host).filter_map(|w| w.split("://").nth(1)?.split('/').next()).map(|h| h.trim_start_matches("*.")).collect();
        sites.sort();
        sites.dedup();
        if !sites.is_empty() {
            let more = if sites.len() > 3 { ", …" } else { "" };
            out.push(trf("Membaca dan mengubah isi {}", &[&format!("{}{more}", sites[..sites.len().min(3)].join(", "))]));
        }
    }
    let has = |n: &[&str]| wants.iter().any(|w| n.contains(&w.as_str()));
    for (names, line) in [
        (&["tabs", "webNavigation", "history"][..], "Melihat alamat yang kamu kunjungi"),
        (&["downloads"][..], "Mengatur unduhan"),
        (&["clipboardRead"][..], "Membaca papan klip"),
        (&["proxy", "debugger"][..], "Mengendalikan koneksi atau halaman"),
        (&["nativeMessaging"][..], "Berbicara dengan aplikasi lain di komputer ini"),
        (&["management"][..], "Mengatur ekstensi lain"),
    ] {
        if has(names) {
            out.push(tr(line).into());
        }
    }
    out
}

/// Baca manifest ekstensi yang sudah dibongkar.
pub fn read(dir: &Path) -> Result<Info, String> {
    let m = json(&dir.join("manifest.json")).ok_or_else(|| tr("Paket ekstensinya rusak.").to_string())?;
    if m.get("theme").is_some() || m.get("app").is_some() {
        return Err(tr("Ini tema atau aplikasi Chrome, bukan ekstensi.").into());
    }
    if m["manifest_version"].as_u64() != Some(3) {
        return Err(tr("Ekstensi ini memakai format lama (Manifest V2) yang sudah tidak didukung mesin Chromium.").into());
    }
    let list = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(String::from).collect() };
    let mut wants = list(&m["permissions"]);
    wants.extend(list(&m["host_permissions"]));
    wants.extend(m["content_scripts"].as_array().into_iter().flatten().flat_map(|c| list(&c["matches"])));
    wants.sort();
    wants.dedup();
    let icon = m["icons"].as_object().and_then(|o| {
        let mut all: Vec<(i32, &Value)> = o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect();
        all.sort_by_key(|(n, _)| if *n >= 48 { *n } else { 10_000 - n });
        let p = page(all.first()?.1);
        (!p.is_empty()).then(|| dir.join(p))
    });
    let options = page(&m["options_ui"]["page"]);
    Ok(Info {
        name: text(dir, &m, m["name"].as_str().unwrap_or("?")),
        version: m["version"].as_str().unwrap_or("0").into(),
        about: text(dir, &m, m["description"].as_str().unwrap_or("")),
        popup: page(&m["action"]["default_popup"]),
        options: if options.is_empty() { page(&m["options_page"]) } else { options },
        icon,
        access: access(&wants),
        wants,
    })
}

fn address(id: &str, version: &str, response: &str) -> String {
    let engine = crate::engine::version().split(' ').next().unwrap_or("120.0.0.0");
    format!(
        "https://clients2.google.com/service/update2/crx?response={response}&os=win&arch=x64&os_arch=x86_64&prod=chromiumcrx\
         &prodchannel=&prodversion={engine}&lang={}&acceptformat=crx3&x=id%3D{id}{version}%26uc",
        crate::lang::code()
    )
}

/// Unduh ekstensi dan siapkan di `<id>.baru`. Belum dipasang ke mesin.
/// Unduhannya lewat HTTPS dari Google, dan kunci di paketnya harus cocok dengan `id`.
pub fn fetch(dir: &Path, id: &str) -> Result<Info, String> {
    let bad = || tr("Paket ekstensinya rusak.").to_string();
    if !valid(id) {
        return Err(bad());
    }
    let raw = http_max("GET", &address(id, "%26installsource%3Dondemand", "redirect"), "", &[], MAX).map_err(|e| match e.as_str() {
        "HTTP 204" | "HTTP 404" => tr("Chrome Web Store tidak menyediakan ekstensi ini untuk Madify.").into(),
        _ => e,
    })?;
    let (key, zip) = split(&raw, id).ok_or_else(bad)?;
    unpack(dir, id, key, zip)
}

/// Siapkan ekstensi dari paket `.crx` yang sudah diunduh (berkas dari tautan unduhan).
/// Paket tetap harus cocok dengan `id`; isinya tidak diunduh ulang.
pub fn install(dir: &Path, id: &str, raw: &[u8]) -> Result<Info, String> {
    let bad = || tr("Paket ekstensinya rusak.").to_string();
    if !valid(id) {
        return Err(bad());
    }
    let (key, zip) = split(raw, id).ok_or_else(bad)?;
    unpack(dir, id, key, zip)
}

/// Bongkar `zip` ke folder `tujuan`. Benar bila program pembongkar berhasil.
///
/// Di Windows dipakai `tar.exe` bawaan sistem (membaca ZIP, menolak nama berkas
/// yang keluar dari folder tujuan). Di OS lain `unzip`/`bsdtar` dari PATH dipakai
/// dengan urutan yang sama: keduanya juga menolak path yang keluar folder.
#[cfg(windows)]
fn buka_zip(zip: &Path, tujuan: &Path) -> std::io::Result<bool> {
    use std::os::windows::process::CommandExt;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32\\tar.exe");
    // 0x0800_0000 = CREATE_NO_WINDOW: jangan sampai jendela hitam berkedip.
    let run = std::process::Command::new(tar).arg("-xf").arg(zip).arg("-C").arg(tujuan).creation_flags(0x0800_0000).output()?;
    Ok(run.status.success())
}

#[cfg(not(windows))]
fn buka_zip(zip: &Path, tujuan: &Path) -> std::io::Result<bool> {
    let percobaan: [&[&str]; 2] = [&["-o", "-q"], &["-xf"]];
    for (program, awal) in [("unzip", 0usize), ("bsdtar", 1usize)] {
        let mut c = std::process::Command::new(program);
        c.args(percobaan[awal]).arg(zip);
        if awal == 0 {
            c.arg("-d").arg(tujuan);
        } else {
            c.arg("-C").arg(tujuan);
        }
        match c.output() {
            Ok(run) if run.status.success() => return Ok(true),
            Ok(_) => continue,                  // program ada tapi gagal membongkar
            Err(_) => continue,                 // program tidak terpasang, coba yang berikutnya
        }
    }
    Ok(false)
}

fn unpack(dir: &Path, id: &str, key: &[u8], zip: &[u8]) -> Result<Info, String> {
    let e = |e: std::io::Error| e.to_string();
    let new = dir.join("ekstensi").join(format!("{id}.baru"));
    if new.exists() {
        std::fs::remove_dir_all(&new).map_err(e)?;
    }
    std::fs::create_dir_all(&new).map_err(e)?;
    let out = (|| {
        let file = new.join("paket.zip");
        std::fs::write(&file, zip).map_err(e)?;
        // tar bawaan Windows membaca ZIP dan menolak nama berkas yang keluar dari folder tujuan.
        let berhasil = buka_zip(&file, &new).map_err(e)?;
        std::fs::remove_file(&file).map_err(e)?;
        if !berhasil {
            return Err(tr("Paket ekstensinya rusak.").to_string());
        }
        // Folder tanda tangan toko tidak diterima mesin untuk ekstensi yang dimuat dari folder.
        let _ = std::fs::remove_dir_all(new.join("_metadata"));
        let info = read(&new)?;
        // Dengan kunci aslinya, id ekstensi sama seperti di Chrome.
        let file = new.join("manifest.json");
        let mut m = json(&file).unwrap_or_default();
        m["key"] = b64(key).into();
        if let Some(o) = m.as_object_mut() {
            o.remove("update_url");
        }
        std::fs::write(&file, m.to_string()).map_err(e)?;
        Ok(info)
    })();
    if out.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    out
}

/// Pasang folder yang sudah disiapkan. Folder lama baru dihapus setelah penggantinya di tempat.
pub fn swap(dir: &Path, id: &str) -> std::io::Result<()> {
    let base = dir.join("ekstensi");
    let (now, new, old) = (base.join(id), base.join(format!("{id}.baru")), base.join(format!("{id}.lama")));
    if new.join("manifest.json").is_file() {
        if now.exists() {
            if old.exists() {
                std::fs::remove_dir_all(&old)?;
            }
            std::fs::rename(&now, &old)?;
        }
        if let Err(e) = std::fs::rename(&new, &now) {
            let _ = std::fs::rename(&old, &now);
            return Err(e);
        }
    }
    let _ = std::fs::remove_dir_all(old);
    Ok(())
}

pub fn discard(dir: &Path, id: &str) {
    let _ = std::fs::remove_dir_all(dir.join("ekstensi").join(format!("{id}.baru")));
}

fn offered(xml: &str) -> Option<&str> {
    let t = &xml[xml.find("<updatecheck")?..];
    let t = &t[..t.find('>')?];
    let v = t.split(" version=\"").nth(1)?.split('"').next()?;
    (t.contains("status=\"ok\"") && !v.is_empty()).then_some(v)
}

/// Siapkan versi baru sebuah ekstensi; dipakai saat Madify dibuka berikutnya.
/// Versi yang meminta izin tambahan tidak dipasang diam-diam.
pub fn refresh(dir: &Path, id: &str, now: &Info) {
    let ask = address(id, &format!("%26v%3D{}", now.version), "updatecheck");
    let Ok(raw) = http_max("GET", &ask, "", &[], 1_000_000) else { return };
    let xml = String::from_utf8_lossy(&raw);
    if offered(&xml).is_none_or(|v| v == now.version) {
        return;
    }
    if fetch(dir, id).is_ok_and(|i| i.wants.iter().any(|w| !now.wants.contains(w))) {
        discard(dir, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alamat_toko() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        // Bentuk yang sudah ada: /detail/<nama-atau-id>/<id>.
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/detail/ublock-origin-lite/{id}?hl=en")), Some(id));
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/detail/{id}")), Some(id));
        // Awalan locale/pengguna di depan detail.
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/u/0/detail/ublock-origin-lite/{id}?hl=en")), Some(id));
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/u/1/detail/{id}")), Some(id));
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/u/2/detail/x/{id}")), Some(id));
        // Bentuk lama chrome.google.com/webstore/detail/...
        assert_eq!(store_id(&format!("https://chrome.google.com/webstore/detail/ublock-origin-lite/{id}")), Some(id));
        assert_eq!(store_id(&format!("https://chrome.google.com/webstore/detail/{id}?hl=id")), Some(id));
        // Host lain ditolak.
        assert_eq!(store_id(&format!("https://palsu.com/detail/x/{id}")), None);
        assert_eq!(store_id(&format!("https://chromewebstore.google.com.evil.com/detail/{id}")), None);
        // Bentuk alamat salah.
        assert_eq!(store_id("https://chromewebstore.google.com/category/extensions"), None);
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/detail/x/not-an-id-{id}")), None);
        assert_eq!(store_id(&format!("https://chromewebstore.google.com/detail/{}", "a".repeat(31))), None);
    }

    #[test]
    fn paket_crx() {
        let key = b"kunci-publik";
        let id: String = sha256(key)[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect();
        let mut proof = vec![0x0a, key.len() as u8];
        proof.extend(key);
        let mut head = vec![0x12, proof.len() as u8];
        head.extend(&proof);
        let mut raw = b"Cr24\x03\0\0\0".to_vec();
        raw.extend((head.len() as u32).to_le_bytes());
        raw.extend(&head);
        raw.extend(b"PK isi");
        assert_eq!(split(&raw, &id), Some((&key[..], &b"PK isi"[..])));
        assert_eq!(split(&raw, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), None);
        for n in 0..raw.len() - 6 {
            assert_eq!(split(&raw[..n], &id), None);
        }
        assert_eq!((b64(b"abcd"), b64(b"abc")), ("YWJjZA==".into(), "YWJj".into()));
    }

    #[test]
    fn alamat_paket_crx() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        // Alamat yang dipakai Chrome saat memasang dari toko.
        let a = format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion=120.0&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc");
        assert!(is_crx(&a));
        assert_eq!(crx_id(&a), Some(id), "alamat toko");
        // Alamat `.crx` langsung.
        assert_eq!(crx_id(&format!("https://chromewebstore.googleapis.com/download/crx/{id}.crx")), Some(id), "crx langsung");
        // Host lain ditolak walau berakhiran .crx.
        assert_eq!(crx_id(&format!("https://palsu.com/x/{id}.crx")), None, "host palsu");
        assert!(!is_crx(&format!("https://palsu.com/x/{id}.crx")));
        assert!(!is_crx("https://chromewebstore.google.com.evil.com/x.crx"));
        // Host Google lain tidak boleh dipakai menyelundupkan paket.
        assert!(!is_crx(&format!("https://drive.google.com/x/{id}.crx")));
        // Bukan paket: alamat layanan update tanpa id.
        assert!(!is_crx("https://clients2.google.com/service/update2/crx?response=redirect"));
        assert_eq!(crx_id(&format!("https://clients2.google.com/x.zip?x=id%3D{id}")), None);
        // Id cacat ditolak.
        assert_eq!(crx_id("https://clients2.google.com/x.crx?x=id%3Dabc"), None);
        assert_eq!(crx_id(&format!("https://clients2.google.com/x.crx?x=id%3D{}", "a".repeat(31))), None);
        assert_eq!(crx_id("https://clients2.google.com/x.crx"), None);
    }

    #[test]
    fn izin_dan_versi() {
        let w = |v: &[&str]| access(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).len();
        assert_eq!((w(&["storage"]), w(&["<all_urls>", "*://*/*", "tabs"]), w(&["https://a.com/*"])), (0, 2, 1));
        assert_eq!(offered("<app><updatecheck codebase=\"x\" version=\"1.2\" status=\"ok\"/></app>"), Some("1.2"));
        assert_eq!(offered("<app><updatecheck status=\"noupdate\"/></app>"), None);
        assert_eq!(page(&"../x.html".into()), "");
    }

    /// Di Linux/OS lain ekstrak zip mengandalkan `unzip` atau `bsdtar` di PATH.
    /// Berkas yang bukan zip harus dilaporkan gagal (bukan sukses palsu), dan
    /// tujuan tidak boleh berisi sampah setengah jadi. ZIP buatan sendiri
    /// (metode "stored", tanpa kompresi) dipakai supaya test tidak butuh zip crate.
    #[cfg(not(windows))]
    #[test]
    fn buka_zip_menerima_zip_dan_menolak_berkas_rusak() {
        let dir = std::env::temp_dir().join(format!("madify-uji-crx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Bukan zip: harus false, bukan panik.
        let rusak = dir.join("rusak.crx");
        std::fs::write(&rusak, b"ini bukan zip sama sekali").unwrap();
        let tujuan = dir.join("keluar-rusak");
        std::fs::create_dir_all(&tujuan).unwrap();
        assert!(!super::buka_zip(&rusak, &tujuan).unwrap_or(false), "berkas rusak tidak boleh dianggap berhasil");

        // Zip minimal berisi satu berkas "manifest.json" (metode stored).
        let zip = dir.join("baik.zip");
        std::fs::write(&zip, zip_stored("manifest.json", b"{\"name\":\"Uji\"}")).unwrap();
        let tujuan2 = dir.join("keluar-baik");
        std::fs::create_dir_all(&tujuan2).unwrap();
        let ok = super::buka_zip(&zip, &tujuan2).unwrap_or(false);
        // Bila `unzip`/`bsdtar` tidak terpasang, hasilnya false — tetap sah,
        // jadi jangan gagal di mesin tanpa alat itu.
        if ok {
            assert!(tujuan2.join("manifest.json").is_file(), "zip berhasil tapi isinya tidak ada");
            assert_eq!(std::fs::read(tujuan2.join("manifest.json")).unwrap(), b"{\"name\":\"Uji\"}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bangun ZIP satu berkas dengan metode "stored" (0) + CRC32 sungguhan.
    /// Cukup untuk menguji ekstraktor tanpa menambah dependency.
    #[cfg(not(windows))]
    fn zip_stored(name: &str, data: &[u8]) -> Vec<u8> {
        fn crc32(b: &[u8]) -> u32 {
            let mut crc = 0xffff_ffffu32;
            for byte in b {
                crc ^= *byte as u32;
                for _ in 0..8 {
                    let mask = (crc & 1).wrapping_neg();
                    crc = (crc >> 1) ^ (0xedb8_8320 & mask);
                }
            }
            !crc
        }
        let mut out = Vec::new();
        let crc = crc32(data);
        let n = name.len() as u16;
        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // versi
        out.extend_from_slice(&0u16.to_le_bytes()); // flag
        out.extend_from_slice(&0u16.to_le_bytes()); // metode: stored
        out.extend_from_slice(&0u16.to_le_bytes()); // jam
        out.extend_from_slice(&0u16.to_le_bytes()); // tanggal
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // panjang extra
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        let central = out.len();
        // Central directory
        out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // offset lokal
        out.extend_from_slice(name.as_bytes());
        let cd_len = out.len() - central;
        // End of central directory
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&(cd_len as u32).to_le_bytes());
        out.extend_from_slice(&(central as u32).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}
