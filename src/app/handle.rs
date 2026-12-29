use super::*;

impl App {
    // ---- kejadian ----

    pub(crate) fn handle(&mut self, ev: Ev) {
        let Some(paint) = self.route(ev) else { return };
        self.sync();
        self.drive();
        // Balasan CLI ditulis setelah `sync` supaya rect yang dilaporkan sudah final.
        ipc::flush(self);
        if paint {
            let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        }
    }

    fn route(&mut self, ev: Ev) -> Option<bool> {
        match ev {
            Ev::EnvReady(r) => { self.on_env_ready(r); Some(true) },
            Ev::ViewReady(id, r) => Some(self.on_view_ready(id, r)),
            Ev::EngineDied => Some(self.on_engine_died()),
            Ev::Title(id, t) => { self.on_title(id, t); Some(true) },
            Ev::Source(id, url, new_doc) => { self.on_source(id, url, new_doc); Some(true) },
            Ev::Loading(id) => { self.on_loading(id); Some(true) },
            Ev::Loaded(engine::POP_ID, ..) => {
                self.ext_loaded();
                Some(true)
            }
            Ev::Loaded(id, ok, code) => { self.on_loaded(id, ok, code); Some(true) },
            Ev::Nav(id, b, f) => { self.on_nav(id, b, f); Some(true) },
            Ev::Favicon(id, img, bytes) => { self.on_favicon(id, img, bytes); Some(true) },
            Ev::Audio(id, on) => { self.on_audio(id, on); Some(true) },
            Ev::Download(_id, _d) => {
                // Penghitung tab diturunkan dari daftar unduhan (lihat `sync_dls`), jadi
                // kejadian ini hanya memicu pembaruan.
                self.dl_poll();
                self.sync_dls();
                Some(true)
            }
            Ev::PageFullscreen(id, on) => { self.on_page_fullscreen(id, on); Some(true) },
            Ev::OpenTab(id, u) => { self.on_open_tab(id, u); Some(true) },
            Ev::CloseTab(engine::POP_ID) => {
                self.extension.pop = None;
                Some(true)
            }
            Ev::CloseTab(id) => { self.on_close_tab(id); Some(true) },
            Ev::ForceClose(id) => { self.on_force_close(id); Some(true) },
            Ev::CloseOthers(id) => { self.on_close_others(id); Some(true) },
            Ev::Duplicate(id) => { self.on_duplicate(id); Some(true) },
            Ev::Mute(id) => { self.on_mute(id); Some(true) },
            Ev::GroupMenu(id) => { self.on_group_menu(id); Some(true) },
            Ev::Pin(id) => { self.on_pin(id); Some(true) },
            Ev::Group(id, g) => { self.on_group(id, g); Some(true) },
            Ev::NewGroup(id) => { self.on_new_group(id); Some(true) },
            Ev::Recolor(g, c) => { self.on_recolor(g, c); Some(true) },
            Ev::RenameGroup(g) => {
                self.open_rename(g);
                Some(true)
            }
            Ev::Collapse(g) => self.on_collapse(g),
            Ev::DelBookmark(i) => { self.on_del_bookmark(i); Some(true) },
            Ev::DelHistory(i) => { self.on_del_history(i); Some(true) },
            Ev::Wallpaper(w) => { self.on_wallpaper(w); Some(true) },
            Ev::PickedImage(p) => {
                self.use_image(p);
                Some(true)
            }
            Ev::ClearHistory => { self.on_clear_history(); Some(true) },
            Ev::ClearData => { self.on_clear_data(); Some(true) },
            Ev::Cmd(c) => {
                self.command(c);
                Some(true)
            }
            Ev::Go(t) => Some(self.on_go(t)),
            Ev::Size(min) => Some(self.on_size(min)),
            Ev::Moved => Some(self.on_moved()),
            Ev::Dpi(d) => Some(self.on_dpi(d)),
            Ev::Focus => Some(self.on_focus()),
            Ev::Save => { self.on_save(); Some(true) },
            Ev::Tick => Some(self.on_tick()),
            Ev::Update => {
                self.update_msg();
                Some(true)
            }
            Ev::SceneReady => Some(self.on_scene_ready()),
            Ev::MouseDown(x, y, b) => {
                self.mouse_down(x, y, b);
                Some(true)
            }
            Ev::MouseUp(x, y) => {
                self.mouse_up(x, y);
                Some(true)
            }
            Ev::MouseMove(x, y, left) => Some(self.mouse_move(x, y, left)),
            Ev::MouseLeave => Some(self.hover.take().is_some()),
            Ev::Pip(id, on, off) => { self.on_pip(id, on, off); Some(true) },
            Ev::Import(f) => { self.on_import(f); Some(true) },
            Ev::Ext(e) => {
                self.ext_event(e);
                Some(true)
            }
            Ev::ExtMsg => {
                self.ext_msg();
                Some(true)
            }
            Ev::Wheel(d) if self.over_side() => {
                self.on_wheel_side(d);
                Some(true)
            }
            Ev::Wheel(d) => {
                self.on_wheel_page(d);
                Some(true)
            }
            Ev::UrlTyped => Some(self.on_url_typed()),
            Ev::UrlEnter => Some(self.on_url_enter()),
            Ev::UrlTab => Some(self.on_url_accept()),
            Ev::UrlAccept => Some(self.on_url_accept()),
            Ev::UrlEsc => Some(self.on_url_esc()),
            Ev::UrlArrow(d) => Some(self.on_url_arrow(d)),
            Ev::UrlBlur => {
                // Edit ditinggalkan (klik di luar): kembali ke pil domain; edit ikut
                // disembunyikan oleh `sync`.
                self.hide_suggest();
                self.typed = false;
                self.shown_url.1 = "\0".into();
                Some(true)
            }
            Ev::SuggestClick(y) => Some(self.on_suggest_click(y)),
            Ev::DlNew(id, op) => { self.on_dl_new(id, op); Some(true) },
            Ev::DlTick => Some(self.on_dl_tick()),
            Ev::CrxDownload(id) => {
                self.crx_download(id);
                Some(true)
            }
            Ev::LoginDone => {
                self.login_done();
                Some(true)
            }
            Ev::Dom(id) => Some(self.on_dom(id)),
            Ev::Peek => Some(self.on_peek()),
            Ev::Key(k) => Some(self.on_key(k)),
            Ev::Anim => {
                self.step();
                Some(true)
            }
            Ev::Theme => Some(self.on_theme()),
            Ev::Douse => Some(self.on_douse()),
            Ev::Section(i) => Some(self.on_section(i)),
            Ev::Refuel(id) => Some(self.on_refuel(id)),
            Ev::PickImage => {
                self.modals.push(Modal::PickImage);
                Some(true)
            }
            Ev::ForceQuit => { self.on_force_quit(); Some(true) },
            Ev::PopMove(x, y) => {
                self.pop_move(x, y);
                Some(false)
            }
            Ev::PopClick(x, y) => {
                self.pop_click(x, y);
                Some(true)
            }
            Ev::PopKey(k) => {
                self.pop_key(k);
                Some(false)
            }
            Ev::PopBlur => Some(self.on_pop_blur()),
            Ev::Ipc(v) => Some(self.on_ipc(v)),
            Ev::IpcResult(v) => Some(self.on_ipc_result(v)),
        }
    }
}
