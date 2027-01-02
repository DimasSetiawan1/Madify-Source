//! Jembatan CLI: satu perintah JSON masuk lewat `WM_COPYDATA`, balasannya ditulis
//! ke berkas yang namanya ikut dikirim klien. Dipakai automation test.
use super::*;

/// `dwData` untuk pesan JSON (padanan `COPY_ID` milik URL).
pub const COPY_IPC: usize = 0x4d41445a;

thread_local! {
    /// Balasan siap tulis; ditulis setelah `sync()` supaya rect sudah final.
    static PONG: RefCell<Option<(PathBuf, serde_json::Value)>> = const { RefCell::new(None) };
    /// Berkas balasan yang menunggu hasil asinkron (`eval`).
    static PENDING: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Jembatan ini bisa menggerakkan jendela dari proses lain, jadi mati secara
/// bawaan: baru hidup bila `MADIFY_IPC` diset (`main` menyalakannya untuk `--ipc`).
pub fn allowed() -> bool {
    std::env::var_os("MADIFY_IPC").is_some()
}

fn err(msg: impl Into<String>) -> serde_json::Value {
    serde_json::json!({ "ok": false, "error": msg.into() })
}

fn rect_json(r: RECT) -> serde_json::Value {
    serde_json::json!({ "left": r.left, "top": r.top, "right": r.right, "bottom": r.bottom })
}

fn page_name(p: Page) -> &'static str {
    match p {
        Page::Web => "web",
        Page::Home => "home",
        Page::History => "history",
        Page::Bookmarks => "bookmarks",
        Page::Settings => "settings",
        Page::Memory => "memory",
        Page::Downloads => "downloads",
        Page::Extensions => "extensions",
    }
}

/// Nama CLI untuk tiap perintah. `None` bila perintahnya butuh argumen (`TabN`).
/// `match` di sini sengaja tuntas: varian `Cmd` baru langsung gagal dikompilasi.
pub(crate) fn named(c: Cmd) -> Option<&'static str> {
    Some(match c {
        Cmd::NewTab => "new_tab",
        Cmd::CloseTab => "close_tab",
        Cmd::Reopen => "reopen",
        Cmd::NextTab => "next_tab",
        Cmd::PrevTab => "prev_tab",
        Cmd::TabN(_) => return None,
        Cmd::FocusUrl => "focus_url",
        Cmd::Reload => "reload",
        Cmd::Back => "back",
        Cmd::Forward => "forward",
        Cmd::Star => "star",
        Cmd::History => "history",
        Cmd::Bookmarks => "bookmarks",
        Cmd::Downloads => "downloads",
        Cmd::Settings => "settings",
        Cmd::Memory => "memory",
        Cmd::Private => "private",
        Cmd::ToggleBar => "toggle_bar",
        Cmd::Fullscreen => "fullscreen",
        Cmd::Print => "print",
        Cmd::ZoomIn => "zoom_in",
        Cmd::ZoomOut => "zoom_out",
        Cmd::ZoomReset => "zoom_reset",
        Cmd::Quit => "quit",
        Cmd::Burn => "burn",
        Cmd::Unfull => "unfull",
        Cmd::Share => "share",
        Cmd::Pip => "pip",
        Cmd::SideTabs => "side_tabs",
        Cmd::Extensions => "extensions",
        Cmd::Reader => "reader",
        Cmd::Home => "home",
    })
}

/// Semua perintah, untuk pencarian nama balik dan pengujian kelengkapan.
pub(crate) const ALL: &[Cmd] = &[
    Cmd::NewTab, Cmd::CloseTab, Cmd::Reopen, Cmd::NextTab, Cmd::PrevTab, Cmd::TabN(0),
    Cmd::FocusUrl, Cmd::Reload, Cmd::Back, Cmd::Forward, Cmd::Star, Cmd::History,
    Cmd::Bookmarks, Cmd::Downloads, Cmd::Settings, Cmd::Memory, Cmd::Private, Cmd::ToggleBar,
    Cmd::Fullscreen, Cmd::Print, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::ZoomReset, Cmd::Quit,
    Cmd::Burn, Cmd::Unfull, Cmd::Share, Cmd::Pip, Cmd::SideTabs, Cmd::Extensions, Cmd::Reader,
    Cmd::Home,
];

pub(crate) fn cmd_by_name(name: &str) -> Option<Cmd> {
    ALL.iter().copied().find(|c| named(*c) == Some(name))
}

pub(crate) fn snapshot(a: &App) -> serde_json::Value {
    let t = &a.tabs[a.active];
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(a.hwnd, &mut client) };
    serde_json::json!({
        "ok": true,
        "url": t.address(),
        "title": t.label(),
        "page": page_name(t.page),
        "edit": a.edit_text(),
        "tabs": a.tabs.len(),
        "active": a.active,
        "loading": t.loading,
        "showing": t.shown,
        "user_full": a.user_full,
        "page_full": a.page_full,
        "minimized": a.minimized,
        "dpi": a.dpi,
        "client": rect_json(client),
        "content": rect_json(a.content),
    })
}

/// Jalankan satu perintah JSON. Dimasukkan ke antrean supaya jalan di thread UI.
pub fn handle(payload: &str) {
    match serde_json::from_str::<serde_json::Value>(payload) {
        Ok(v) => post(Ev::Ipc(v)),
        Err(e) => post(Ev::Ipc(serde_json::json!({ "op": "", "error": e.to_string() }))),
    }
}

/// Balasan yang keadaannya baru final sesudah `sync()`.
fn late() -> serde_json::Value {
    serde_json::json!({ "ok": true, "late": true })
}

/// Tulis balasan yang menunggu. Dipanggil `App::handle` setelah `sync()`, supaya
/// rect dan ukuran yang dilaporkan sudah final.
pub(crate) fn flush(a: &App) {
    let out = PONG.with_borrow_mut(|p| p.take());
    let Some((path, mut v)) = out else { return };
    if let Some(o) = v.as_object_mut() {
        if o.remove("late").is_some() {
            if let Some(s) = snapshot(a).as_object() {
                o.extend(s.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
    }
    let tmp = path.with_extension("tmp");
    // Tulis lalu ganti nama: klien tidak pernah membaca berkas setengah jadi.
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn reply_path(v: &serde_json::Value) -> Option<PathBuf> {
    v.get("reply").and_then(|p| p.as_str()).map(PathBuf::from)
}

fn answer(v: &serde_json::Value, out: serde_json::Value) {
    if let Some(p) = reply_path(v) {
        PONG.with_borrow_mut(|q| *q = Some((p, out)));
    }
}

impl App {
    /// Satu perintah CLI. Hasil sinkron ditulis setelah `sync()`, `eval` menyusul.
    pub(crate) fn on_ipc(&mut self, v: serde_json::Value) -> bool {
        let out = self.run_ipc(&v);
        answer(&v, out);
        true
    }

    fn run_ipc(&mut self, v: &serde_json::Value) -> serde_json::Value {
        let op = v.get("op").and_then(|o| o.as_str()).unwrap_or("");
        let text = |k: &str| v.get(k).and_then(|s| s.as_str()).map(str::to_string);
        let num = |k: &str| v.get(k).and_then(|n| n.as_i64());
        match op {
            "get" => late(),
            "cmd" => {
                let Some(name) = text("name") else { return err("nama perintah kosong") };
                let c = if name == "tab" {
                    match num("index") {
                        Some(i) if i >= 0 => Cmd::TabN(i as usize),
                        _ => return err("tab butuh \"index\""),
                    }
                } else {
                    match cmd_by_name(&name) {
                        Some(c) => c,
                        None => return err(format!("perintah tidak dikenal: {name}")),
                    }
                };
                self.command(c);
                late()
            }
            "go" => match text("url") {
                Some(u) => {
                    self.on_go(u);
                    late()
                }
                None => err("go butuh \"url\""),
            },
            "nav" => match text("url") {
                Some(u) => {
                    let u = store::resolve(&u, self.set.engine);
                    self.navigate(&u);
                    late()
                }
                None => err("nav butuh \"url\""),
            },
            "type" => match text("text") {
                Some(t) => {
                    self.set_edit(&t);
                    let n = t.encode_utf16().count();
                    self.select_edit_range(n, n);
                    self.on_url_typed();
                    late()
                }
                None => err("type butuh \"text\""),
            },
            "enter" => {
                self.on_url_enter();
                late()
            }
            "key" => {
                let Some(vk) = num("vk") else { return err("key butuh \"vk\"") };
                let on = |k: &str| v.get(k).and_then(|b| b.as_bool()).unwrap_or(false);
                match map_key(vk as u16, on("ctrl"), on("shift"), on("alt")) {
                    Some(c) => {
                        self.command(c);
                        late()
                    }
                    None => err(format!("tombol {vk} bukan pintasan")),
                }
            }
            "click" => {
                let (Some(x), Some(y)) = (num("x"), num("y")) else { return err("click butuh \"x\" dan \"y\"") };
                let b = num("button").unwrap_or(0) as u8;
                self.mouse_down(x as i32, y as i32, b);
                if b <= 1 {
                    self.mouse_up(x as i32, y as i32);
                }
                late()
            }
            "wheel" => {
                let d = num("delta").unwrap_or(0) as i32;
                if self.over_side() {
                    self.on_wheel_side(d);
                } else {
                    self.on_wheel_page(d);
                }
                late()
            }
            "eval" => {
                let Some(js) = text("js") else { return err("eval butuh \"js\"") };
                let page = self.cur().page;
                match &self.cur().view {
                    Some(view) if page == Page::Web => {
                        if let Some(p) = reply_path(v) {
                            PENDING.with_borrow_mut(|q| *q = Some(p));
                            view.eval(&js);
                        }
                        serde_json::json!({ "ok": true, "deferred": true })
                    }
                    _ => err("tab aktif bukan halaman web"),
                }
            }
            "" => err("op kosong"),
            other => err(format!("op tidak dikenal: {other}")),
        }
    }

    /// Hasil `Runtime.evaluate` yang ditunggu `eval`.
    pub(crate) fn on_ipc_result(&mut self, v: serde_json::Value) -> bool {
        let Some(p) = PENDING.with_borrow_mut(|q| q.take()) else { return false };
        let out = serde_json::json!({ "ok": v.get("exceptionDetails").is_none(), "result": v });
        PONG.with_borrow_mut(|q| *q = Some((p, out)));
        false
    }
}
