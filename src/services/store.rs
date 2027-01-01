//! Data tersimpan (pengaturan, bookmark, riwayat, sesi), pengurai alamat, dan daftar blokir.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const HISTORY_MAX: usize = 5000;

pub const ENGINES: [(&str, &str); 5] = [
    ("Google", "https://www.google.com/search?q="),
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("Bing", "https://www.bing.com/search?q="),
    ("Brave", "https://search.brave.com/search?q="),
    ("Ecosia", "https://www.ecosia.org/search?q="),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub engine: usize,
    pub adblock: bool,
    /// Detik sebelum tab yang tidak aktif ditidurkan.
    pub sleep_secs: u64,
    /// Menit sebelum tab tidur dilepas total dari memori. 0 = tidak pernah.
    pub discard_min: u64,
    pub restore: bool,
    pub bookmark_bar: bool,
    /// "tema:N" atau "file:nama-berkas" di folder data.
    pub wallpaper: String,
    pub accent: usize,
    /// 0 = ikut Windows, 1 = gelap, 2 = terang.
    pub mode: u8,
    /// Wallpaper Kawah mengikuti memori dan jam.
    pub live_wall: bool,
    /// MB; di atas ini tab lain langsung ditidurkan. 0 = tanpa batas.
    pub mem_limit: u64,
    /// Menit sampai Tab Bara hangus.
    pub burn_min: u64,
    /// Urutan di `lang::LANGS`; 0 = Inggris.
    pub lang: usize,
    /// Urutan di `ui::DNS`, dan alamat DoH ketikan sendiri.
    pub dns: usize,
    pub dns_own: String,
    /// Tanya GitHub apakah ada versi baru.
    pub updates: bool,
    /// Sambutan pertama kali sudah dilewati.
    pub welcomed: bool,
    /// Tab berjajar ke bawah di sisi kiri.
    pub side_tabs: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: 0,
            adblock: true,
            sleep_secs: 30,
            discard_min: 0,
            restore: true,
            bookmark_bar: true,
            wallpaper: "tema:0".into(),
            accent: 0,
            mode: 0,
            live_wall: true,
            mem_limit: 800,
            burn_min: 10,
            lang: 0,
            dns: 0,
            dns_own: String::new(),
            updates: true,
            welcomed: false,
            side_tabs: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub time: u64,
}

/// Satu tab yang disimpan untuk sesi: alamat, judul, dan apakah disematkan atau ikut grup warna.
#[derive(Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub group: u8,
}

/// Grup tab: warna (1..=6), nama, dan apakah sedang dilipat.
#[derive(Clone, Serialize, Deserialize)]
pub struct Group {
    pub color: u8,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<SavedTab>,
    pub active: usize,
    #[serde(default)]
    pub groups: Vec<Group>,
}

/// Letak jendela terakhir: kiri, atas, kanan, bawah, dan apakah diperbesar.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place(pub i32, pub i32, pub i32, pub i32, pub bool);

/// Nama keluarga paket bila Madify dipasang dari Microsoft Store (MSIX), selain itu None.
#[cfg(windows)]
pub fn package() -> Option<String> {
    let (mut b, mut n) = ([0u16; 128], 128u32);
    let r = unsafe {
        windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName(&mut n, Some(windows::core::PWSTR(b.as_mut_ptr())))
    };
    (r.0 == 0 && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
}

/// Di luar Windows tidak ada paket MSIX, jadi tidak pernah ada nama paket.
#[cfg(not(windows))]
pub fn package() -> Option<String> {
    None
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("MADIFY_DATA") {
        return d.into();
    }
    #[cfg(windows)]
    {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()));
        // Urutan ini sengaja sama dengan versi Windows sebelumnya: paket Store
        // lebih dahulu, lalu mode portabel, baru folder default.
        if let Some(p) = package() {
            return local.join("Packages").join(p).join("LocalState");
        }
        if let Some(d) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("data"))) {
            if d.is_dir() {
                return d;
            }
        }
        local.join("Madify")
    }
    #[cfg(not(windows))]
    {
        // Mode portabel: folder "data" di samping binary.
        if let Some(d) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("data"))) {
            if d.is_dir() {
                return d;
            }
        }
        // Linux: ikuti XDG Base Directory, dengan cadangan $HOME/.local/share.
        if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(x).join("madify");
        }
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()));
        home.join(".local").join("share").join("madify")
    }
}

pub fn load<T: DeserializeOwned>(dir: &Path, name: &str) -> Option<T> {
    let path = dir.join(name);
    let raw = std::fs::read(&path).ok()?;
    match serde_json::from_slice(&raw) {
        Ok(v) => Some(v),
        Err(_) => {
            // Jangan sampai berkas rusak tertimpa diam-diam: simpan salinannya.
            let _ = std::fs::rename(&path, dir.join(format!("{name}.rusak")));
            None
        }
    }
}

/// Tulis ke berkas sementara lalu ganti, supaya data lama aman bila gagal di tengah jalan.
pub fn save<T: Serialize + ?Sized>(dir: &Path, name: &str, value: &T) -> bool {
    let tmp = dir.join(format!("{name}.tmp"));
    serde_json::to_vec(value)
        .ok()
        .and_then(|raw| std::fs::write(&tmp, raw).ok())
        .and_then(|_| std::fs::rename(&tmp, dir.join(name)).ok())
        .is_some()
}

/// Tulis riwayat di thread latar supaya thread UI tidak terblokir. Hanya satu
/// penulisan berjalan; permintaan baru menimpa yang belum ditulis (coalescing).
pub struct HistoryWriter {
    tx: std::sync::mpsc::Sender<Option<Vec<u8>>>,
    /// Penanda selesai: satu tanda terkirim setiap satu tulisan selesai.
    done: std::sync::mpsc::Receiver<()>,
}

impl HistoryWriter {
    pub fn start(dir: PathBuf) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
        let (dtx, done) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                // None = penanda flush saja, bukan data untuk ditulis.
                let mut raw = match first {
                    Some(raw) => raw,
                    None => {
                        let _ = dtx.send(());
                        continue;
                    }
                };
                // Ambil permintaan terbaru yang menumpuk, lalu tulis sekali.
                while let Ok(next) = rx.try_recv() {
                    if let Some(next) = next {
                        raw = next;
                    }
                }
                let _ = save_raw(&dir, "riwayat.json", &raw);
                let _ = dtx.send(());
            }
        });
        Self { tx, done }
    }

    /// Kirim isi riwayat (sudah diserialisasi) untuk ditulis di latar.
    pub fn submit(&self, raw: Vec<u8>) {
        let _ = self.tx.send(Some(raw));
    }

    /// Tunggu sampai semua tulisan yang dikirim selesai (dipakai saat keluar).
    pub fn flush(&self) {
        while self.done.try_recv().is_ok() {}
        // Kirim penanda flush, lalu tunggu; penanda tidak menulis apa pun.
        let _ = self.tx.send(None);
        let _ = self.done.recv_timeout(std::time::Duration::from_secs(2));
    }
}

/// Tulis byte mentah lewat berkas sementara lalu ganti.
pub fn save_raw(dir: &Path, name: &str, raw: &[u8]) -> bool {
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, raw).ok().and_then(|_| std::fs::rename(&tmp, dir.join(name)).ok()).is_some()
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Ubah ketikan pengguna menjadi URL, atau pencarian bila bukan alamat.
pub fn resolve(input: &str, engine: usize) -> String {
    let text = input.trim();
    let lower = text.to_ascii_lowercase();
    if ["http://", "https://", "file:///", "madify://", "view-source:", "chrome-extension://"].iter().any(|p| lower.starts_with(p))
        || lower == "about:blank"
    {
        return text.to_string();
    }
    let b = text.as_bytes();
    if b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
        let path = text.replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23");
        return format!("file:///{path}");
    }
    if !text.contains(char::is_whitespace) {
        let host_port = text.split(['/', '?', '#']).next().unwrap_or("");
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (host_port, None),
        };
        let port_ok = port.is_none_or(|p| p.parse::<u16>().is_ok());
        let local = host.eq_ignore_ascii_case("localhost");
        let ip = host.parse::<std::net::Ipv4Addr>().is_ok();
        let tld_ok = host.rsplit_once('.').is_some_and(|(name, tld)| {
            (!name.is_empty() && tld.chars().count() >= 2 && tld.chars().all(|c| c.is_alphabetic() || c == '-'))
                || tld.starts_with("xn--")
        });
        let chars_ok = !host.starts_with('.')
            && !host.contains("..")
            && host.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '.' || c == '_');
        if port_ok && (local || ip) {
            return format!("http://{text}");
        }
        if port_ok && chars_ok && tld_ok {
            return format!("https://{text}");
        }
    }
    let base = ENGINES.get(engine).unwrap_or(&ENGINES[0]).1;
    format!("{base}{}", encode_query(text))
}

pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |x| x.1);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = auth.rsplit_once('@').map_or(auth, |x| x.1);
    host.split(':').next().unwrap_or("")
}

/// Domain iklan dan pelacak pihak ketiga. Memblokirnya menghemat memori dan kuota.
pub const BLOCKED: &[&str] = &[
    "doubleclick.net", "googlesyndication.com", "googleadservices.com", "google-analytics.com",
    "adservice.google.com", "amazon-adsystem.com", "adnxs.com", "adsrvr.org", "criteo.com",
    "criteo.net", "taboola.com", "outbrain.com", "rubiconproject.com", "pubmatic.com", "openx.net",
    "casalemedia.com", "scorecardresearch.com", "quantserve.com", "moatads.com", "adform.net",
    "smartadserver.com", "bidswitch.net", "yieldmo.com", "sharethrough.com", "3lift.com",
    "teads.tv", "mgid.com", "revcontent.com", "propellerads.com", "popads.net", "popcash.net",
    "adsterra.com", "exoclick.com", "hotjar.com", "mouseflow.com", "fullstory.com",
    "crazyegg.com", "chartbeat.com", "adcolony.com", "serving-sys.com", "media.net",
    "zedo.com", "adroll.com", "demdex.net", "bluekai.com", "innity.com", "innity.net",
    "googletagservices.com", "googletagmanager.com", "app-measurement.com", "branch.io", "amplitude.com",
    "mixpanel.com", "segment.io", "segment.com", "heapanalytics.com", "kissmetrics.com", "ads-twitter.com",
    "static.ads-twitter.com", "analytics.tiktok.com", "ads.tiktok.com", "pixel.spotify.com",
    "adeventtracker.spotify.com", "analytics.spotify.com", "ads.yahoo.com", "advertising.com",
    // Bursa dan jaringan iklan tambahan (cakupan lebih luas, gaya Brave).
    "2mdn.net", "indexww.com", "contextweb.com", "lijit.com", "sonobi.com", "spotxchange.com",
    "spotx.tv", "adsafeprotected.com", "adsymptotic.com", "agkn.com", "rlcdn.com", "crwdcntrl.net",
    "everesttech.net", "gumgum.com", "districtm.io", "sharethrough.com", "yieldlab.net",
    "improvedigital.com", "onetag.com", "richaudience.com", "adyoulike.com", "connatix.com",
    "vidazoo.com", "aniview.com", "primis.tech", "smaato.net", "inmobi.com", "applovin.com",
    "vungle.com", "chartboost.com", "mopub.com", "tapad.com", "liadm.com", "id5-sync.com",
    "pubnative.net", "adkernel.com", "smartclip.net", "adtelligent.com", "yieldmo.com",
    // Pelacak / analitik tambahan.
    "clarity.ms", "mc.yandex.ru", "matomo.cloud", "stats.wp.com", "quantcast.com",
    "cxense.com", "permutive.com", "tynt.com", "parsely.com", "nr-data.net", "bugsnag.com",
    // Popunder / iklan agresif.
    "juicyads.com", "trafficjunky.com", "hilltopads.net", "clickadu.com", "a-mo.net",
    "admaven.com", "mgid.net", "revcontent.net",
];

/// Berkas logo situs yang disimpan (favicon), supaya bookmark tetap berlogo setelah dibuka ulang.
pub fn icon_file(dir: &Path, host: &str) -> PathBuf {
    let folder = dir.join("ikon");
    let _ = std::fs::create_dir_all(&folder);
    let safe: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    folder.join(format!("{safe}.png"))
}

pub fn is_blocked(url: &str) -> bool {
    let host = host_of(url).to_ascii_lowercase();
    BLOCKED.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|p| p.ends_with('.')))
}

/// Cari saran untuk kotak alamat: bookmark dulu, lalu riwayat terbaru.
pub fn suggest(q: &str, marks: &[Bookmark], history: &[Visit], max: usize) -> Vec<Bookmark> {
    let q = q.trim().to_lowercase();
    let mut out: Vec<Bookmark> = Vec::new();
    if q.is_empty() || max == 0 {
        return out;
    }
    // Satu buffer huruf kecil dipakai ulang supaya tidak mengalokasi tiap entri.
    let mut low = String::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let all = marks.iter().map(|b| (b.url.as_str(), b.title.as_str()))
        .chain(history.iter().rev().map(|v| (v.url.as_str(), v.title.as_str())));
    for (url, title) in all {
        if !seen.insert(url) {
            continue;
        }
        if contains_lower(url, &q, &mut low) || contains_lower(title, &q, &mut low) {
            out.push(Bookmark { url: url.to_string(), title: title.to_string() });
            if out.len() == max {
                break;
            }
        }
    }
    out
}

/// Apakah `haystack` (tanpa peduli huruf besar) memuat `needle` yang sudah huruf kecil.
/// `low` dipakai ulang sebagai buffer agar tidak mengalokasi `String` baru tiap panggilan.
fn contains_lower(haystack: &str, needle: &str, low: &mut String) -> bool {
    low.clear();
    low.extend(haystack.chars().flat_map(|c| c.to_lowercase()));
    low.contains(needle)
}

/// Alamat lengkap yang cocok dengan awalan nama host, mencari seluruh riwayat dan bookmark.
/// Nilai kedua adalah bagian yang perlu dipilih di kotak alamat.
pub fn host_completion(input: &str, marks: &[Bookmark], history: &[Visit]) -> (String, String) {
    let input = input.trim();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    // Bookmark dulu, lalu riwayat terbaru; duplikat dilewati tanpa pencarian kuadratik.
    let all = marks.iter().map(|b| b.url.as_str()).chain(history.iter().rev().map(|v| v.url.as_str()));
    for url in all {
        if !seen.insert(url) {
            continue;
        }
        if let Some(suffix) = host_prefix(input, url) {
            return (url.to_string(), suffix);
        }
    }
    (String::new(), String::new())
}

/// Cocokkan nama host saja. Skema, `www.`, path, dan query tidak ikut dicocokkan.
pub fn host_prefix(input: &str, url: &str) -> Option<String> {
    let input = input.trim().trim_start_matches("www.");
    if input.is_empty() || input.contains('/') || input.contains('?') || input.contains('#') || input.contains(char::is_whitespace) {
        return None;
    }
    let host = host_of(url).trim_start_matches("www.");
    let suffix = host.get(input.len()..)?;
    host.get(..input.len()).filter(|p| p.eq_ignore_ascii_case(input))?;
    (host.len() > input.len()).then(|| suffix.to_string())
}

/// Rapikan alamat server DoH. "1.1.1.1" atau nama server saja dilengkapi menjadi alamat penuh.
pub fn doh_url(t: &str) -> Option<String> {
    let t = t.trim().trim_end_matches('/');
    let rest = t.strip_prefix("https://").unwrap_or(t);
    let (host, path) = rest.split_once('/').map_or((rest, "dns-query"), |(h, p)| (h, p));
    let good = host.contains('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
        && path.chars().all(|c| c.is_ascii_graphic());
    good.then(|| format!("https://{host}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alamat_dns() {
        assert_eq!(doh_url(" 1.1.1.1 ").as_deref(), Some("https://1.1.1.1/dns-query"));
        assert_eq!(doh_url("https://dns.nextdns.io/abc12").as_deref(), Some("https://dns.nextdns.io/abc12"));
        assert_eq!(doh_url("http://dns.google/dns-query"), None);
        assert_eq!(doh_url("https://"), None);
        assert_eq!(doh_url("bukan alamat"), None);
    }

    #[test]
    fn alamat_dan_pencarian() {
        assert_eq!(resolve("youtube.com", 0), "https://youtube.com");
        assert_eq!(resolve(" https://a.b/c ", 0), "https://a.b/c");
        assert_eq!(resolve("localhost:3000/x", 0), "http://localhost:3000/x");
        assert_eq!(resolve("192.168.1.1", 0), "http://192.168.1.1");
        assert_eq!(resolve("tokopedia.com/cari?q=a", 0), "https://tokopedia.com/cari?q=a");
        assert_eq!(resolve("C:\\a b\\x.html", 0), "file:///C:/a%20b/x.html");
        assert_eq!(resolve("harga beras", 0), "https://www.google.com/search?q=harga+beras");
        assert_eq!(resolve("1+1=2 & é", 1), "https://duckduckgo.com/?q=1%2B1%3D2+%26+%C3%A9");
        assert!(resolve("javascript:alert(1)", 0).starts_with("https://www.google.com/search"));
        assert!(resolve("3.14", 0).starts_with("https://www.google.com/search"));
        assert!(resolve("node.js:abc", 0).starts_with("https://www.google.com/search"));
        assert!(resolve("x", 99).starts_with("https://www.google.com/"));
    }

    #[test]
    fn blokir_hanya_domain_yang_tepat() {
        assert!(is_blocked("https://ad.doubleclick.net/x"));
        assert!(is_blocked("https://doubleclick.net"));
        assert!(!is_blocked("https://notdoubleclick.net/"));
        assert!(!is_blocked("https://example.com/?u=https://ad.doubleclick.net/"));
        assert!(!is_blocked("https://www.youtube.com/watch?v=1"));
        assert!(!is_blocked("https://doubleclick.net@example.com/"));
    }

    #[test]
    fn akhiran_domain_punycode() {
        // `tld_ok`: akhiran `xn--` diterima apa pun isinya (punycode bisa berangka),
        // akhiran biasa harus minimal dua huruf/tanda hubung.
        assert_eq!(resolve("situs.xn--a", 0), "https://situs.xn--a");
        assert_eq!(resolve("situs.xn--vermgensberater-ctb", 0), "https://situs.xn--vermgensberater-ctb");
        assert_eq!(resolve("a.id", 0), "https://a.id");
        // Satu karakter bukan akhiran yang sah → jadi pencarian.
        assert!(resolve("situs.x", 0).starts_with("https://www.google.com/search"));
        // Tanda hubung sah di akhiran biasa selama minimal dua karakter.
        assert_eq!(resolve("situs.x-", 0), "https://situs.x-");
        // Nama kosong ditolak.
        assert!(resolve("..id", 0).starts_with("https://www.google.com/search"));
        // Akhiran berangka hanya sah lewat punycode.
        assert!(resolve("situs.x1", 0).starts_with("https://www.google.com/search"));
    }

    #[test]
    fn saran_tanpa_duplikat() {
        let m = vec![Bookmark { url: "https://y.com/".into(), title: "YouTube".into() }];
        let h = vec![
            Visit { url: "https://y.com/".into(), title: "YouTube".into(), time: 1 },
            Visit { url: "https://z.com/you".into(), title: "Z".into(), time: 2 },
        ];
        assert_eq!(suggest("YOU", &m, &h, 7).len(), 2);
        assert_eq!(suggest("you", &m, &h, 1).len(), 1);
        assert!(suggest("  ", &m, &h, 7).is_empty());
    }

    #[test]
    fn kecocokan_host_mentah() {
        let m = vec![
            Bookmark { url: "http://www.speedtest.net/result".into(), title: "Speedtest".into() },
            Bookmark { url: "https://open.spotify.com/".into(), title: "Spotify".into() },
        ];
        let h = vec![Visit { url: "https://speedtest.net/x".into(), title: "Speedtest".into(), time: 1 }];
        assert_eq!(host_prefix("speedtest", "https://speedtest.net/result"), Some(".net".into()));
        assert_eq!(host_prefix("SPEEDTEST", "http://www.speedtest.net/result"), Some(".net".into()));
        assert_eq!(host_prefix("www.speedtest", "https://speedtest.net/result"), Some(".net".into()));
        assert_eq!(host_prefix("speedtest.net", "https://speedtest.net/result"), None);
        assert_eq!(host_prefix("notfound", "https://speedtest.net/result"), None);
        assert_eq!(host_prefix("speedtest.net/result", "https://speedtest.net/result"), None);
        assert_eq!(host_completion("speedtest", &m, &h).0, "http://www.speedtest.net/result");
        assert_eq!(host_completion("speedtest", &m, &h).1, ".net");
        assert_eq!(host_completion("open", &m, &h).0, "https://open.spotify.com/");
        assert_eq!(host_completion("open", &m, &h).1, ".spotify.com");
    }

    #[test]
    fn urutan_saran_bookmark_lalu_riwayat_terbaru() {
        // Bookmark dulu (urutan asli), lalu riwayat terbaru lebih dulu; duplikat dilewati.
        let m = vec![
            Bookmark { url: "https://b1.example/".into(), title: "Target satu".into() },
            Bookmark { url: "https://b2.example/".into(), title: "Lain".into() },
            Bookmark { url: "https://b3.example/target".into(), title: "Target dua".into() },
        ];
        let h = vec![
            Visit { url: "https://h1.example/target".into(), title: "Lama".into(), time: 1 },
            Visit { url: "https://b1.example/".into(), title: "Target satu".into(), time: 2 },
            Visit { url: "https://h3.example/target".into(), title: "Baru".into(), time: 3 },
        ];
        let got: Vec<String> = suggest("target", &m, &h, 7).into_iter().map(|b| b.url).collect();
        assert_eq!(got, ["https://b1.example/", "https://b3.example/target", "https://h3.example/target", "https://h1.example/target"]);
        // Pencarian host: bookmark dulu, lalu riwayat terbaru.
        let hc = host_completion("b1", &m, &h);
        assert_eq!(hc.0, "https://b1.example/");
        // Duplikat URL tidak mengubah urutan hasil.
        let dup = vec![
            Visit { url: "https://dup.example/".into(), title: "D".into(), time: 1 },
            Visit { url: "https://dup.example/".into(), title: "D".into(), time: 2 },
        ];
        assert_eq!(host_completion("dup", &[], &dup).0, "https://dup.example/");
    }

    #[test]
    fn penulis_riwayat_latar_dan_flush_menuntaskan() {
        let d = std::env::temp_dir().join(format!("madify-riwayat-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let w = HistoryWriter::start(d.clone());
        // Kirim dua versi: versi terakhir (coalescing) yang harus tersimpan.
        w.submit(b"[{\"url\":\"https://lama.example/\"}]".to_vec());
        w.submit(b"[{\"url\":\"https://baru.example/\"}]".to_vec());
        w.flush();
        let raw = std::fs::read_to_string(d.join("riwayat.json")).unwrap();
        assert!(raw.contains("baru.example"), "data terakhir harus tersimpan: {raw}");
        // Tulisan lewat berkas sementara tidak menyisakan atau merusak data lama.
        assert!(save_raw(&d, "riwayat.json", b"[1]"));
        assert_eq!(std::fs::read_to_string(d.join("riwayat.json")).unwrap(), "[1]");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn simpan_muat_dan_berkas_rusak() {
        let d = std::env::temp_dir().join(format!("madify-uji-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let s = Settings { engine: 2, ..Default::default() };
        assert!(save(&d, "a.json", &s) && save(&d, "a.json", &s));
        assert_eq!(load::<Settings>(&d, "a.json").unwrap().engine, 2);
        std::fs::write(d.join("a.json"), b"{rusak").unwrap();
        assert!(load::<Settings>(&d, "a.json").is_none());
        assert!(d.join("a.json.rusak").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Urutan folder data di Linux/OS lain: env `MADIFY_DATA` menang, lalu
    /// `XDG_DATA_HOME/madify`, lalu `$HOME/.local/share/madify`. Mode portabel
    /// (folder `data` di samping biner) hanya berlaku bila folder itu memang ada —
    /// di test tidak ada, jadi hasilnya harus salah satu dari dua yang di atas.
    #[cfg(not(windows))]
    #[test]
    fn folder_data_mengikuti_xdg() {
        let asli_data = std::env::var_os("MADIFY_DATA");
        let asli_xdg = std::env::var_os("XDG_DATA_HOME");
        let asli_home = std::env::var_os("HOME");

        // 1. MADIFY_DATA menang atas semuanya.
        std::env::set_var("MADIFY_DATA", "/tmp/madify-data-uji");
        std::env::set_var("XDG_DATA_HOME", "/tmp/xdg-uji");
        assert_eq!(data_dir(), std::path::PathBuf::from("/tmp/madify-data-uji"));
        std::env::remove_var("MADIFY_DATA");

        // 2. Tanpa MADIFY_DATA: XDG_DATA_HOME/madify.
        std::env::set_var("XDG_DATA_HOME", "/tmp/xdg-uji");
        assert_eq!(data_dir(), std::path::PathBuf::from("/tmp/xdg-uji/madify"));
        std::env::remove_var("XDG_DATA_HOME");

        // 3. Tanpa XDG: $HOME/.local/share/madify.
        std::env::set_var("HOME", "/tmp/home-uji");
        assert_eq!(
            data_dir(),
            std::path::PathBuf::from("/tmp/home-uji/.local/share/madify"),
            "cadangan harus .local/share/madify"
        );

        // Kembalikan lingkungan semula supaya test lain tidak terpengaruh.
        match asli_home {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
        match asli_xdg {
            Some(v) => std::env::set_var("XDG_DATA_HOME", v),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
        match asli_data {
            Some(v) => std::env::set_var("MADIFY_DATA", v),
            None => std::env::remove_var("MADIFY_DATA"),
        }
    }
}
