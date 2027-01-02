//! Login Google (OAuth 2.0 untuk aplikasi desktop, dengan PKCE).
//! Login dibuka di browser bawaan pengguna, karena Google menolak login dari browser tertanam.
//! Token hanya dipakai sekali untuk mengambil profil, lalu dibuang; tidak pernah ditulis ke disk.
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
// WinHTTP, BCrypt, dan helper `windows` hanya ada di Windows; target lain memakai pengganti di bawah.
#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::core::{w, HSTRING, PCWSTR};
#[cfg(windows)]
use windows::Win32::Networking::WinHttp::*;
#[cfg(windows)]
use windows::Win32::Security::Cryptography::*;

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    pub email: String,
}

pub struct Config {
    id: String,
    secret: String,
    auth: String,
    token: String,
    user: String,
}

/// google.json yang ditanam saat build (kosong bila tidak ada), supaya pengguna tidak perlu menyiapkan apa pun.
static BUILT_IN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/google.json"));

/// Baca Client ID dari google.json (berkas dari Google Cloud): di folder data, di samping exe, atau yang ditanam.
pub fn config(dir: &Path) -> Option<Config> {
    let exe = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("google.json")));
    let raw = [Some(dir.join("google.json")), exe].into_iter().flatten().find_map(|p| std::fs::read(p).ok()).unwrap_or_else(|| BUILT_IN.to_vec());
    let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    let v = v.get("installed")?;
    Some(Config {
        id: v.get("client_id")?.as_str()?.into(),
        secret: v.get("client_secret").and_then(|s| s.as_str()).unwrap_or("").into(),
        auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
        token: "https://oauth2.googleapis.com/token".into(),
        user: "https://openidconnect.googleapis.com/v1/userinfo".into(),
    })
}

fn b64url(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[cfg(windows)]
fn random() -> Result<String, String> {
    let mut b = [0u8; 32];
    match unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok() {
        true => Ok(b64url(&b)),
        false => Err("angka acak".into()),
    }
}

/// Di luar Windows tidak ada BCrypt; `/dev/urandom` adalah sumber acak kriptografis dari kernel.
#[cfg(not(windows))]
fn random() -> Result<String, String> {
    use std::io::Read as _;
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|_| "angka acak".to_string())?;
    Ok(b64url(&b))
}

/// SHA-256 dengan BCrypt bawaan Windows. Di sini sengaja memakai implementasi
/// asli proyek supaya perilaku verifikasi integritas di Windows tidak berubah.
#[cfg(windows)]
pub fn sha256(s: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, s, &mut out) };
    out
}

/// SHA-256 menurut FIPS 180-4 dalam Rust murni untuk OS selain Windows.
/// Di Windows modul ini juga dikompilasi saat test supaya hasilnya bisa dibandingkan
/// dengan implementasi BCrypt; build rilis Windows tidak memuatnya.
#[cfg(any(not(windows), test))]
fn sha256_rust(s: &[u8]) -> [u8; 32] {
    /// Konstanta pembulatan akar kubik 64 bilangan prima pertama.
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    // Nilai awal: akar kuadrat pecahan 8 bilangan prima pertama.
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    // Pesan dipadatkan: bit 0x80, sejumlah nol, lalu panjang pesan 64 bit big-endian.
    let mut m = s.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&((s.len() as u64).wrapping_mul(8)).to_be_bytes());
    for blk in m.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, c) in blk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let big1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(big1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let big0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = big0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    let mut out = [0u8; 32];
    for (c, v) in out.chunks_exact_mut(4).zip(h) {
        c.copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// Di luar Windows, SHA-256 diambil dari implementasi Rust murni di atas.
#[cfg(not(windows))]
pub fn sha256(s: &[u8]) -> [u8; 32] {
    sha256_rust(s)
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten();
        match hex.and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(windows)]
struct H(*mut c_void);
#[cfg(windows)]
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

#[cfg(windows)]
pub fn http(method: &str, url: &str, headers: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    http_max(method, url, headers, body, 20_000_000)
}

#[cfg(windows)]
pub fn http_max(method: &str, url: &str, headers: &str, body: &[u8], max: usize) -> Result<Vec<u8>, String> {
    let (scheme, rest) = url.split_once("://").ok_or("alamat")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let tls = scheme == "https";
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| "port")?),
        None => (host, if tls { 443 } else { 80 }),
    };
    let e = |e: windows::core::Error| e.to_string();
    unsafe {
        let s = H(WinHttpOpen(w!("Madify"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        let _ = WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 15_000);
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), port, 0));
        let flags = if tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let r = H(WinHttpOpenRequest(
            c.0, &HSTRING::from(method), &HSTRING::from(if path.is_empty() { "/" } else { path }),
            PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags,
        ));
        if r.0.is_null() {
            return Err("koneksi".into());
        }
        let h: Vec<u16> = headers.encode_utf16().collect();
        let data = (!body.is_empty()).then_some(body.as_ptr() as *const c_void);
        WinHttpSendRequest(r.0, (!h.is_empty()).then_some(&h[..]), data, body.len() as u32, body.len() as u32, 0).map_err(e)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(e)?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(
            r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(),
            Some(&mut code as *mut _ as *mut _), &mut n, std::ptr::null_mut(),
        )
        .map_err(e)?;
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut got = 0;
            WinHttpReadData(r.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut got).map_err(e)?;
            if got == 0 {
                break;
            }
            out.extend_from_slice(&buf[..got as usize]);
            if out.len() > max {
                return Err("jawaban terlalu besar".into());
            }
        }
        if code != 200 {
            return Err(format!("HTTP {code}"));
        }
        Ok(out)
    }
}

#[cfg(not(windows))]
pub fn http(method: &str, url: &str, headers: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    http_max(method, url, headers, body, 20_000_000)
}

/// Permintaan HTTP lewat libsoup milik sistem (TLS dan proxy ikut pengaturan sistem).
#[cfg(not(windows))]
pub fn http_max(method: &str, url: &str, headers: &str, body: &[u8], max: usize) -> Result<Vec<u8>, String> {
    use crate::plat::gtk::{self, P};
    use std::ptr::null_mut;
    /// Objek GLib yang dilepas saat keluar lewat jalur mana pun.
    struct O(P);
    impl Drop for O {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { gtk::g_object_unref(self.0) };
            }
        }
    }
    if !gtk::ada_soup() {
        return Err("libsoup-3.0".into());
    }
    unsafe {
        let s = O(gtk::soup_session_new());
        gtk::soup_session_set_timeout(s.0, 15);
        gtk::soup_session_set_user_agent(s.0, c"Madify".as_ptr());
        let m = O(gtk::soup_message_new(gtk::cstr(method).as_ptr(), gtk::cstr(url).as_ptr()));
        if m.0.is_null() {
            return Err("alamat".into());
        }
        let h = gtk::soup_message_get_request_headers(m.0);
        let mut tipe = gtk::cstr("application/octet-stream");
        for (k, v) in headers.lines().filter_map(|l| l.split_once(':')) {
            if k.eq_ignore_ascii_case("content-type") {
                tipe = gtk::cstr(v.trim());
            } else {
                gtk::soup_message_headers_append(h, gtk::cstr(k.trim()).as_ptr(), gtk::cstr(v.trim()).as_ptr());
            }
        }
        if !body.is_empty() {
            let b = gtk::g_bytes_new(body.as_ptr(), body.len());
            gtk::soup_message_set_request_body_from_bytes(m.0, tipe.as_ptr(), b);
            gtk::g_bytes_unref(b);
        }
        let mut e = null_mut();
        let masuk = O(gtk::soup_session_send(s.0, m.0, null_mut(), &mut e));
        if masuk.0.is_null() {
            return Err(gtk::ambil_galat(e).2);
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = gtk::g_input_stream_read(masuk.0, buf.as_mut_ptr(), buf.len(), null_mut(), &mut e);
            if n < 0 {
                return Err(gtk::ambil_galat(e).2);
            }
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > max {
                return Err("jawaban terlalu besar".into());
            }
        }
        match gtk::soup_message_get_status(m.0) {
            200 => Ok(out),
            code => Err(format!("HTTP {code}")),
        }
    }
}

fn param(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).map(dec)
}

/// Tunggu browser kembali ke alamat lokal membawa kode login.
fn wait_code(l: &TcpListener, state: &str, stop: &AtomicBool) -> Result<String, String> {
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(300);
    while Instant::now() < end && !stop.load(Ordering::Relaxed) {
        let Ok((mut c, _)) = l.accept() else {
            std::thread::sleep(Duration::from_millis(150));
            continue;
        };
        let _ = c.set_nonblocking(false);
        let _ = c.set_read_timeout(Some(Duration::from_secs(3)));
        let (mut req, mut buf) = (Vec::new(), [0u8; 2048]);
        while req.len() < 16_384 && !req.windows(4).any(|w| w == b"\r\n\r\n") {
            match c.read(&mut buf) {
                Ok(n) if n > 0 => req.extend_from_slice(&buf[..n]),
                _ => break,
            }
        }
        let text = String::from_utf8_lossy(&req).into_owned();
        let query = text.split_whitespace().nth(1).and_then(|p| p.split_once('?')).map_or("", |p| p.1);
        // Permintaan tanpa state yang cocok (favicon, situs lain) diabaikan.
        let ours = param(query, "state").as_deref() == Some(state);
        let msg = if ours { "Madify: OK. You can close this tab. / Tab ini boleh ditutup." } else { "Madify" };
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{msg}", msg.len());
        if ours {
            return param(query, "code").ok_or_else(|| "ditolak".into());
        }
    }
    Err("waktu habis".into())
}

/// Jalankan seluruh alur login. `open` membuka alamat di browser pengguna.
/// Hasilnya akun dan isi berkas foto (boleh kosong).
pub fn login(cfg: &Config, stop: &AtomicBool, open: impl FnOnce(&str)) -> Result<(Account, Vec<u8>), String> {
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let back = format!("http://127.0.0.1:{}", l.local_addr().map_err(|e| e.to_string())?.port());
    let (state, verifier) = (random()?, random()?);
    open(&format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&state={state}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        cfg.auth, enc(&cfg.id), enc(&back), b64url(&sha256(verifier.as_bytes())),
    ));
    let code = wait_code(&l, &state, stop)?;
    let form = format!(
        "client_id={}&client_secret={}&code={}&code_verifier={verifier}&grant_type=authorization_code&redirect_uri={}",
        enc(&cfg.id), enc(&cfg.secret), enc(&code), enc(&back),
    );
    let raw = http("POST", &cfg.token, "Content-Type: application/x-www-form-urlencoded", form.as_bytes())?;
    let v: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let token = v.get("access_token").and_then(|t| t.as_str()).ok_or("token")?;
    let raw = http("GET", &cfg.user, &format!("Authorization: Bearer {token}"), &[])?;
    let u: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let get = |k: &str| u.get(k).and_then(|t| t.as_str()).unwrap_or("").to_string();
    let (name, email, pic) = (get("name"), get("email"), get("picture"));
    let name = if name.is_empty() { email.clone() } else { name };
    if name.is_empty() {
        return Err("profil kosong".into());
    }
    let photo = if pic.is_empty() { vec![] } else { http("GET", &pic, "", &[]).unwrap_or_default() };
    Ok((Account { name, email }, photo))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn penyandian() {
        // Contoh resmi PKCE dari RFC 7636 lampiran B.
        assert_eq!(b64url(&sha256(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(dec("4%2F0Ab+c%zz"), "4/0Ab c%zz");
        assert_eq!(enc("a b/ñ"), "a%20b%2F%C3%B1");
    }

    /// Vektor uji resmi FIPS 180-4 untuk SHA-256. Kalau salah satu gagal, verifikasi CRX3/pembaruan
    /// akan menolak paket yang sah.
    #[test]
    fn sha256_vektor_resmi() {
        let hex = |b: [u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hex(sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Pesan satu juta huruf 'a' (FIPS 180-4): banyak blok, memastikan rantai blok benar.
        assert_eq!(
            hex(sha256(&vec![b'a'; 1_000_000])),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    /// Di Windows ada dua implementasi (BCrypt dan Rust murni). Keduanya harus
    /// memberi hasil yang sama, supaya verifikasi CRX3/pembaruan tidak berbeda
    /// hasilnya antar OS. Di OS lain keduanya memang fungsi yang sama.
    #[test]
    fn sha256_dua_implementasi_sama() {
        for data in [b"".as_slice(), b"abc", b"Madify browser", &[b'a'; 1000]] {
            assert_eq!(sha256_rust(data), sha256(data));
        }
    }

    /// Alur penuh memakai server tiruan lokal sebagai pengganti Google.
    #[test]
    fn alur_login_tiruan() {
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", srv.local_addr().unwrap());
        let pic = format!("{base}/foto");
        let server = std::thread::spawn(move || {
            let mut seen = vec![];
            for _ in 0..3 {
                let (mut c, _) = srv.accept().unwrap();
                let (mut req, mut buf) = (String::new(), [0u8; 4096]);
                loop {
                    let n = c.read(&mut buf).unwrap();
                    req.push_str(&String::from_utf8_lossy(&buf[..n]));
                    let done = req.split_once("\r\n\r\n").is_some_and(|(h, b)| {
                        let len = h.lines().find_map(|l| l.strip_prefix("Content-Length: ")).map_or(0, |v| v.trim().parse().unwrap());
                        b.len() >= len
                    });
                    if done || n == 0 {
                        break;
                    }
                }
                let body = if req.starts_with("POST /token") {
                    r#"{"access_token":"rahasia"}"#.to_string()
                } else if req.starts_with("GET /user") {
                    format!(r#"{{"name":"Uji Coba","email":"uji@contoh.test","picture":"{pic}"}}"#)
                } else {
                    "GAMBAR".into()
                };
                write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                seen.push(req);
            }
            seen
        });
        let cfg = Config {
            id: "id-uji".into(), secret: "s".into(), auth: "http://x/auth".into(), token: format!("{base}/token"), user: format!("{base}/user"),
        };
        let r = login(&cfg, &AtomicBool::new(false), |url| {
            let q = url.split_once('?').unwrap().1.to_string();
            std::thread::spawn(move || {
                let (back, state) = (param(&q, "redirect_uri").unwrap(), param(&q, "state").unwrap());
                // state palsu harus diabaikan
                let _ = http("GET", &format!("{back}/?state=palsu&code=jahat"), "", &[]);
                http("GET", &format!("{back}/?state={state}&code=4%2Fkode"), "", &[]).unwrap();
            });
        });
        let (a, photo) = r.unwrap();
        assert_eq!((a.name.as_str(), a.email.as_str(), &photo[..]), ("Uji Coba", "uji@contoh.test", &b"GAMBAR"[..]));
        let seen = server.join().unwrap();
        assert!(seen[0].contains("code=4%2Fkode") && seen[0].contains("code_verifier="));
        assert!(seen[1].contains("Authorization: Bearer rahasia"));
    }
}
