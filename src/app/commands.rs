use super::*;

pub fn key_to_cmd(vk: u16) -> Option<Cmd> {
    if VIRTUAL_KEY(vk) == VK_ESCAPE && FULL.get() {
        return Some(Cmd::Unfull);
    }
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    map_key(vk, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU))
}

pub(crate) fn map_key(vk: u16, ctrl: bool, shift: bool, alt: bool) -> Option<Cmd> {
    use Cmd::*;
    let v = VIRTUAL_KEY(vk);
    Some(match (ctrl, shift, alt) {
        (true, false, false) => match v {
            VK_T | VK_N => NewTab,
            VK_W => CloseTab,
            VK_F4 => CloseTab,
            VK_L | VK_K => FocusUrl,
            VK_R => Reload,
            VK_D => Star,
            VK_H => History,
            VK_J => Downloads,
            VK_TAB | VK_NEXT => NextTab,
            VK_PRIOR => PrevTab,
            VK_OEM_PLUS | VK_ADD => ZoomIn,
            VK_OEM_MINUS | VK_SUBTRACT => ZoomOut,
            VK_0 => ZoomReset,
            _ if (0x31..=0x39).contains(&vk) => TabN((vk - 0x31) as usize),
            _ => return None,
        },
        (true, true, false) => match v {
            VK_T => Reopen,
            VK_W => Quit,
            VK_R => Reload,
            VK_N => Private,
            VK_B => ToggleBar,
            VK_O => Bookmarks,
            VK_E => Burn,
            VK_OEM_COMMA => SideTabs,
            VK_TAB | VK_PRIOR => PrevTab,
            VK_NEXT => NextTab,
            _ => return None,
        },
        (false, false, true) => match v {
            VK_LEFT => Back,
            VK_RIGHT => Forward,
            VK_D => FocusUrl,
            VK_P => Pip,
            VK_HOME => Home,
            _ => return None,
        },
        (false, false, false) => match v {
            VK_F5 => Reload,
            VK_F6 => FocusUrl,
            VK_F11 => Fullscreen,
            _ => return None,
        },
        _ => return None,
    })
}

impl App {
    pub(crate) fn command(&mut self, c: Cmd) {
        if c == Cmd::Reload && self.cur().err.is_some() {
            let u = self.cur().url.clone();
            self.navigate(&u);
            return;
        }
        if self.intro.is_some() && !matches!(c, Cmd::Quit | Cmd::Fullscreen | Cmd::Unfull) {
            return;
        }
        let n = self.tabs.len();
        match c {
            Cmd::NewTab => {
                let i = self.add_tab("madify://home", "");
                self.activate(i);
            }
            Cmd::Burn => {
                let i = self.add_tab("madify://home", "");
                self.tabs[i].burn = Some(self.fuse());
                self.activate(i);
            }
            Cmd::CloseTab => self.close(self.active, false),
            Cmd::Reopen => {
                if let Some((u, _)) = self.closed.pop() {
                    self.open_new(&u);
                }
            }
            Cmd::NextTab => self.activate((self.active + 1) % n),
            Cmd::PrevTab => self.activate((self.active + n - 1) % n),
            Cmd::TabN(8) => self.activate(n - 1),
            Cmd::TabN(i) => {
                if i < n {
                    self.activate(i);
                }
            }
            Cmd::FocusUrl => {
                if self.user_full {
                    self.user_full = false;
                    self.sync();
                }
                self.focus_url();
            }
            Cmd::Reload => {
                let t = self.cur();
                match (t.page, &t.view) {
                    (Page::Web, Some(v)) if t.loading => v.stop(),
                    (Page::Web, Some(v)) => v.reload(),
                    _ => self.entered_page(),
                }
            }
            Cmd::Back => {
                let t = self.cur();
                if t.page == Page::Web {
                    match &t.view {
                        Some(v) if t.back => v.back(),
                        _ => {
                            t.page = Page::Home;
                            self.focus_content();
                        }
                    }
                } else if t.page != Page::Home {
                    t.page = Page::Home;
                    self.focus_content();
                }
            }
            Cmd::Home => {
                self.cur().page = Page::Home;
                self.focus_content();
            }
            Cmd::Forward => {
                let t = self.cur();
                if t.page != Page::Web && !t.url.is_empty() {
                    t.page = Page::Web;
                    self.entered_page();
                    self.focus_content();
                } else if let Some(v) = &t.view {
                    v.forward();
                }
            }
            Cmd::Star => {
                let t = &self.tabs[self.active];
                if t.page == Page::Web && !self.private {
                    let b = Bookmark { url: t.url.clone(), title: t.label().into() };
                    match self.marks.iter().position(|m| m.url == b.url) {
                        Some(i) => {
                            self.marks.remove(i);
                        }
                        None => {
                            if let Some(bytes) = self.fav_bytes.get(host_of(&b.url)) {
                                let _ = std::fs::write(store::icon_file(&self.dir, host_of(&b.url)), bytes);
                            }
                            self.marks.push(b);
                        }
                    }
                    self.save_marks();
                }
            }
            Cmd::Share => self.share_page(),
            Cmd::History => self.open_page(Page::History),
            Cmd::Bookmarks => self.open_page(Page::Bookmarks),
            Cmd::Settings => self.open_page(Page::Settings),
            Cmd::Memory => self.open_page(Page::Memory),
            Cmd::Downloads => self.open_page(Page::Downloads),
            Cmd::Extensions => self.open_page(Page::Extensions),
            Cmd::SideTabs => {
                self.set.side_tabs = !self.set.side_tabs;
                self.save_settings();
            }
            Cmd::Pip | Cmd::Reader | Cmd::Print | Cmd::ZoomIn | Cmd::ZoomOut | Cmd::ZoomReset => {
                let dark = self.dark;
                let t = self.cur();
                match (t.page, &t.view) {
                    (Page::Web, Some(v)) => match c {
                        Cmd::Pip => v.pip(t.id),
                        Cmd::Reader => v.reader(dark),
                        Cmd::Print => v.print(),
                        Cmd::ZoomIn => v.zoom(0.1),
                        Cmd::ZoomOut => v.zoom(-0.1),
                        _ => v.zoom(0.0),
                    },
                    _ => self.modals.push(Modal::Msg(tr("Buka halaman web dulu untuk memakai fitur ini.").into())),
                }
            }
            Cmd::Private => self.modals.push(Modal::Private),
            Cmd::ToggleBar => {
                self.set.bookmark_bar = !self.set.bookmark_bar;
                self.save_settings();
            }
            Cmd::Fullscreen => {
                if self.page_full {
                    return;
                }
                self.set_full(!self.user_full);
            }
            Cmd::Unfull => self.set_full(false),
            Cmd::Quit => self.quit(),
        }
    }

}
