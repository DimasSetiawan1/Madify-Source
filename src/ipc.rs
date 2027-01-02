//! Sisi klien kendali CLI: kirim satu perintah JSON ke jendela Madify yang sudah
//! berjalan, tunggu berkas balasannya, cetak ke stdout.
//!
//! `madify --cli get`                 → snapshot state
//! `madify --cli cmd fullscreen`      → jalankan perintah
//! `madify --cli go https://a.test`   → buka tab baru
//! `madify --cli type "kucing"`       → isi kotak alamat
//! `madify --cli script uji.json`     → rangkaian langkah + assert
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
#[cfg(windows)]
use windows::core::{w, HSTRING, PCWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM};
#[cfg(windows)]
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::store;

/// Harus sama dengan `app::ipc::COPY_IPC`.
#[cfg(windows)]
const COPY_IPC: usize = 0x4d41445a;
#[cfg(windows)]
const CLASS: PCWSTR = w!("MadifyJendela");
const DEFAULT_WAIT: Duration = Duration::from_secs(15);

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("madify-cli-{}-{name}.json", std::process::id()))
}

/// Tag mutex jendela: harus sama dengan yang dibuat `main`, supaya CLI menemukan
/// jendela dengan folder data yang sama tanpa menebak path proses.
#[cfg(windows)]
fn tag(dir: &std::path::Path) -> HSTRING {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    dir.hash(&mut h);
    HSTRING::from(format!("Madify-{:016x}", h.finish()))
}

#[cfg(windows)]
fn find(dir: &std::path::Path) -> Option<HWND> {
    let tag = tag(dir);
    let mut after: Option<HWND> = None;
    unsafe {
        // Jendela dicari lewat properti tag: aman walau ada beberapa profil data.
        loop {
            let h = FindWindowExW(None, after, CLASS, PCWSTR::null()).unwrap_or_default();
            if h.is_invalid() {
                return None;
            }
            after = Some(h);
            if !GetPropW(h, &tag).is_invalid() {
                return Some(h);
            }
        }
    }
}

/// Soket jendela Madify untuk satu folder data, di folder sesi milik pengguna ini.
#[cfg(not(windows))]
pub fn soket(dir: &std::path::Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.into()).hash(&mut h);
    let nama = format!("madify-{:016x}.sock", h.finish());
    std::env::var_os("XDG_RUNTIME_DIR").map_or_else(|| dir.join("madify.sock"), |d| PathBuf::from(d).join(nama))
}

/// Serahkan perintah ke jendela yang memakai folder data yang sama.
#[cfg(windows)]
fn deliver(raw: &str) -> Result<(), (i32, String)> {
    let Some(hwnd) = find(&store::data_dir()) else {
        return Err((2, "no-window: Madify tidak sedang berjalan".into()));
    };
    let c = COPYDATASTRUCT { dwData: COPY_IPC, cbData: raw.len() as u32, lpData: raw.as_ptr() as *mut _ };
    unsafe {
        SendMessageW(hwnd, WM_COPYDATA, None, Some(LPARAM(&c as *const _ as isize)));
    }
    Ok(())
}

/// Serahkan perintah ke jendela yang memakai folder data yang sama.
#[cfg(not(windows))]
fn deliver(raw: &str) -> Result<(), (i32, String)> {
    use std::io::Write;
    std::os::unix::net::UnixStream::connect(soket(&store::data_dir()))
        .and_then(|mut s| s.write_all(format!("C{raw}").as_bytes()))
        .map_err(|_| (2, "no-window: Madify tidak sedang berjalan".into()))
}

/// Kirim perintah, tunggu balasan. `Err` berisi kode keluar yang disarankan.
fn send(payload: &Value, wait: Duration) -> Result<Value, (i32, String)> {
    let path = tmp("r");
    let _ = std::fs::remove_file(&path);
    let mut body = payload.clone();
    body["reply"] = json!(path.to_string_lossy());
    deliver(&body.to_string())?;
    let start = Instant::now();
    while start.elapsed() < wait {
        if let Ok(bytes) = std::fs::read(&path) {
            let _ = std::fs::remove_file(&path);
            return serde_json::from_slice(&bytes).map_err(|e| (1, format!("balasan rusak: {e}")));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err((3, format!("timeout: jendela tidak membalas dalam {}s (jalankan madify dengan --ipc)", wait.as_secs())))
}

/// Satu perintah dari argumen CLI. `None` bila argumen tidak memakai `--cli`.
pub fn run(args: &[String]) -> Option<i32> {
    let at = args.iter().position(|a| a == "--cli")?;
    let rest: Vec<&str> = args[at + 1..].iter().map(String::as_str).collect();
    let mut wait = DEFAULT_WAIT;
    let mut flags = Vec::new();
    let mut pos = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--timeout" => {
                i += 1;
                if let Some(ms) = rest.get(i).and_then(|s| s.parse::<u64>().ok()) {
                    wait = Duration::from_millis(ms);
                }
            }
            f if f.starts_with("--") => flags.push(f.to_string()),
            p => pos.push(p.to_string()),
        }
        i += 1;
    }
    let Some(op) = pos.first().map(String::as_str) else {
        eprintln!("pakai: madify --cli <get|cmd|go|nav|type|enter|key|click|wheel|eval|script> ...");
        return Some(1);
    };
    if op == "script" {
        let Some(file) = pos.get(1) else {
            eprintln!("pakai: madify --cli script <berkas.json>");
            return Some(1);
        };
        return Some(script(file, wait));
    }
    let payload = match step(op, &pos[1..], &flags) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return Some(1);
        }
    };
    match send(&payload, wait) {
        Ok(v) => {
            println!("{v}");
            Some(if v["ok"].as_bool().unwrap_or(false) { 0 } else { 1 })
        }
        Err((code, e)) => {
            eprintln!("{e}");
            Some(code)
        }
    }
}

/// Terjemahkan argumen jadi perintah JSON. Murni: bisa diuji tanpa jendela.
pub(crate) fn step(op: &str, args: &[String], flags: &[String]) -> Result<Value, String> {
    let a0 = args.first().cloned().unwrap_or_default();
    let has = |f: &str| flags.iter().any(|x| x == f);
    Ok(match op {
        "get" => json!({ "op": "get" }),
        "cmd" => {
            if a0.is_empty() {
                return Err("pakai: --cli cmd <nama>".into());
            }
            json!({ "op": "cmd", "name": a0 })
        }
        "go" | "nav" | "url" => {
            if a0.is_empty() {
                return Err(format!("pakai: --cli {op} <alamat>"));
            }
            json!({ "op": op, "url": a0 })
        }
        "type" => {
            if a0.is_empty() {
                return Err("pakai: --cli type <teks>".into());
            }
            json!({ "op": "type", "text": a0 })
        }
        "enter" => json!({ "op": "enter" }),
        "key" => {
            let vk = key_code(&a0).ok_or_else(|| format!("tombol tidak dikenal: {a0}"))?;
            json!({ "op": "key", "vk": vk, "ctrl": has("--ctrl"), "shift": has("--shift"), "alt": has("--alt") })
        }
        "click" => {
            let x = num_at(args, 0, "x")?;
            let y = num_at(args, 1, "y")?;
            json!({ "op": "click", "x": x, "y": y, "button": num_at(args, 2, "button").unwrap_or(0) })
        }
        "wheel" => json!({ "op": "wheel", "delta": num_at(args, 0, "delta")? }),
        "eval" => {
            if a0.is_empty() {
                return Err("pakai: --cli eval <javascript>".into());
            }
            json!({ "op": "eval", "js": a0 })
        }
        other => return Err(format!("op tidak dikenal: {other}")),
    })
}

fn num_at(args: &[String], i: usize, what: &str) -> Result<i64, String> {
    args.get(i)
        .ok_or_else(|| format!("butuh angka \"{what}\""))?
        .parse::<i64>()
        .map_err(|e| format!("\"{what}\" bukan angka: {e}"))
}

/// Nama tombol kecil yang lazim dipakai skrip: huruf/angka dianggap virtual-key
/// ASCII, sisanya tabel nama.
fn key_code(name: &str) -> Option<u64> {
    let u = name.to_ascii_uppercase();
    if u.chars().count() == 1 {
        let c = u.chars().next()?;
        if c.is_ascii_alphanumeric() {
            return Some(c as u64);
        }
    }
    Some(match u.as_str() {
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "TAB" => 0x09,
        "SPACE" => 0x20,
        "BACKSPACE" => 0x08,
        "DELETE" => 0x2E,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "HOME" => 0x24,
        "END" => 0x23,
        "PGUP" => 0x21,
        "PGDN" => 0x22,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        _ => return None,
    })
}

/// Langkah skrip: `{"do":"...", ...}` atau `{"wait":ms}`, `{"wait_url":"..."}`,
/// `{"assert":"user_full","is":true}`.
pub(crate) fn script_steps(raw: &str) -> Result<Vec<Value>, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("JSON rusak: {e}"))?;
    let list = match v {
        Value::Array(a) => a,
        Value::Object(o) => vec![Value::Object(o)],
        _ => return Err("skrip harus array langkah".into()),
    };
    for s in &list {
        if !s.is_object() {
            return Err("tiap langkah harus objek".into());
        }
    }
    Ok(list)
}

/// Jalankan skrip langkah; berhenti di kegagalan pertama.
fn script(file: &str, wait: Duration) -> i32 {
    let raw = match std::fs::read_to_string(file) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("skrip tidak terbaca: {e}");
            return 1;
        }
    };
    let steps = match script_steps(&raw) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    for (i, s) in steps.iter().enumerate() {
        let n = i + 1;
        let idle = s.get("do").is_none() && s.get("op").is_none();
        // Tunggu URL: tanpa aksi, tunggu dulu; dengan aksi, tunggu sesudahnya.
        if idle && s.get("wait_url").is_some() {
            if let Err(e) = wait_url(s, n, wait) {
                eprintln!("{e}");
                return 1;
            }
            continue;
        }
        if idle && s.get("assert").is_none() {
            let ms = s.get("wait").and_then(Value::as_u64).unwrap_or(0);
            std::thread::sleep(Duration::from_millis(ms));
            continue;
        }
        let payload = match script_payload(s) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("langkah {n}: {e}");
                return 1;
            }
        };
        let out = match send(&payload, wait) {
            Ok(v) => v,
            Err((_, e)) => {
                eprintln!("langkah {n}: {e}");
                return 1;
            }
        };
        if s.get("assert").is_some() {
            let mut out = out;
            if s.get("wait_url").is_some() {
                if let Err(e) = wait_url(s, n, wait) {
                    eprintln!("{e}");
                    return 1;
                }
                out = match send(&json!({ "op": "get" }), wait) {
                    Ok(v) => v,
                    Err((_, e)) => {
                        eprintln!("langkah {n}: {e}");
                        return 1;
                    }
                };
            }
            if let Err(e) = check(&out, s) {
                eprintln!("langkah {n}: {e}");
                return 1;
            }
            if let Some(ms) = s.get("wait").and_then(Value::as_u64) {
                std::thread::sleep(Duration::from_millis(ms));
            }
            println!("langkah {n}: ok");
            continue;
        }
        if !out["ok"].as_bool().unwrap_or(false) {
            eprintln!("langkah {n}: {out}");
            return 1;
        }
        if s.get("wait_url").is_some() {
            if let Err(e) = wait_url(s, n, wait) {
                eprintln!("{e}");
                return 1;
            }
        }
        // `wait` pada langkah beraksi = jeda sesudah aksi.
        if let Some(ms) = s.get("wait").and_then(Value::as_u64) {
            std::thread::sleep(Duration::from_millis(ms));
        }
        println!("langkah {n}: ok");
    }
    println!("selesai: {} langkah", steps.len());
    0
}

/// Periksa satu langkah `assert` terhadap balasan. `is` nilai harfiah,
/// `eq` nama kunci lain yang nilainya harus sama.
fn check(out: &Value, s: &Value) -> Result<(), String> {
    if out["ok"].as_bool() != Some(true) {
        return Err(out.to_string());
    }
    let Some(key) = s.get("assert").and_then(Value::as_str) else { return Ok(()) };
    let (want, label) = match s.get("eq").and_then(Value::as_str) {
        Some(other) => (out.get(other).cloned(), other.to_string()),
        None => (s.get("is").cloned(), String::new()),
    };
    let want = want.unwrap_or(Value::Bool(true));
    if out.get(key) != Some(&want) {
        let label = if label.is_empty() { want.to_string() } else { label };
        let got = out.get(key).map(Value::to_string).unwrap_or_else(|| "tidak ada".into());
        return Err(format!("assert {key} = {got}, harusnya {label}"));
    }
    Ok(())
}

/// Tunggu sampai URL memuat potongan yang diminta di `wait_url`.
fn wait_url(s: &Value, n: usize, wait: Duration) -> Result<(), String> {
    let Some(sp) = s.get("wait_url").and_then(Value::as_str) else { return Ok(()) };
    let start = Instant::now();
    loop {
        match send(&json!({ "op": "get" }), wait) {
            Ok(v) if v["url"].as_str().unwrap_or_default().contains(sp) => return Ok(()),
            Ok(_) | Err(_) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(100)),
            _ => return Err(format!("langkah {n}: url tidak pernah memuat \"{sp}\"")),
        }
    }
}

fn script_payload(s: &Value) -> Result<Value, String> {

    if s.get("do").is_none() && s.get("op").is_none() && s.get("assert").is_some() {
        return Ok(json!({ "op": "get" }));
    }
    if let Some(d) = s.get("do").and_then(Value::as_str) {
        let mut args = Vec::new();
        if let Some(a) = s.get("args").and_then(Value::as_array) {
            for a in a {
                args.push(match a {
                    Value::String(t) => t.clone(),
                    other => other.to_string(),
                });
            }
        }
        return step(d, &args, &[]);
    }
    let mut o = s.clone();
    if let Some(obj) = o.as_object_mut() {
        obj.remove("assert");
        obj.remove("is");
        obj.remove("eq");
        obj.remove("wait");
    }
    if o.get("op").is_none() {
        // Langkah assert saja: baca keadaan dulu, lalu bandingkan.
        if s.get("assert").is_some() {
            return Ok(json!({ "op": "get" }));
        }
        return Err("langkah tanpa \"do\", \"op\", atau \"assert\"".into());
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn argumen_jadi_perintah() {
        assert_eq!(step("get", &[], &[]).unwrap(), json!({ "op": "get" }));
        assert_eq!(step("cmd", &v("fullscreen"), &[]).unwrap()["name"], "fullscreen");
        assert_eq!(step("go", &v("https://a.test"), &[]).unwrap()["url"], "https://a.test");
        assert_eq!(step("type", &v("kucing"), &[]).unwrap()["text"], "kucing");
        assert_eq!(step("eval", &v("1+1"), &[]).unwrap()["js"], "1+1");
        assert_eq!(step("wheel", &v("-120"), &[]).unwrap()["delta"], -120);
        assert_eq!(step("click", &v("10 20"), &v("--ctrl")).unwrap()["y"], 20);
        assert!(step("cmd", &[], &[]).is_err());
        assert!(step("type", &[], &[]).is_err());
        assert!(step("click", &v("10"), &[]).is_err());
        assert!(step("ngawur", &[], &[]).is_err());
    }

    #[test]
    fn tombol_dikenali() {
        assert_eq!(key_code("f11"), Some(0x7A));
        assert_eq!(key_code("enter"), Some(0x0D));
        assert_eq!(key_code("a"), Some(0x41));
        assert_eq!(key_code("5"), Some(0x35));
        assert_eq!(key_code("apa"), None);
        let k = step("key", &v("F11"), &v("--shift")).unwrap();
        assert_eq!(k["vk"], 0x7A);
        assert_eq!(k["shift"], true);
    }

    #[test]
    fn assert_diperiksa() {
        let out = json!({ "ok": true, "tabs": 2, "content": {"top": 0}, "client": {"top": 0} });
        assert!(check(&out, &json!({ "assert": "tabs", "is": 2 })).is_ok());
        assert!(check(&out, &json!({ "assert": "content", "eq": "client" })).is_ok());
        assert!(check(&out, &json!({ "assert": "tabs", "is": 3 })).is_err());
        assert!(check(&out, &json!({ "assert": "url", "is": "a" })).is_err());
        // Tanpa `assert`, `check` hanya memastikan balasan tidak error.
        assert!(check(&out, &json!({})).is_ok());
        assert!(check(&json!({ "ok": false, "error": "x" }), &json!({})).is_err());
    }
    #[test]
    fn skrip_dibaca_dan_ditolak_dengan_benar() {
        assert_eq!(script_steps(r#"[{"do":"get"},{"wait":10}]"#).unwrap().len(), 2);
        assert_eq!(script_steps(r#"{"do":"get"}"#).unwrap().len(), 1);
        assert!(script_steps("bukan json").is_err());
        assert!(script_steps("42").is_err());
        assert!(script_steps(r#"["teks"]"#).is_err());
        let p = script_payload(&json!({"do":"cmd","args":["reload"]})).unwrap();
        assert_eq!(p["name"], "reload");
        let p = script_payload(&json!({"op":"get","assert":"tabs","is":2})).unwrap();
        assert_eq!(p["op"], "get");
        assert!(p.get("assert").is_none());
        assert_eq!(script_payload(&json!({"assert":"content","eq":"client"})).unwrap()["op"], "get");
        assert!(script_payload(&json!({"wait":10})).is_err());
        assert!(p.get("assert").is_none());
    }
}
