use super::*;

impl App {
    // ---- pembaruan ----

    /// Jalankan pekerjaan pembaruan di thread lain; hasilnya datang lewat WM_UPDATE.
    pub(crate) fn update_job(&mut self, f: impl FnOnce() -> Option<update::Msg> + Send + 'static) {
        let hwnd = self.hwnd.0 as isize;
        self.update.update_job(hwnd, f);
    }

    /// Tanya versi baru sesaat setelah dibuka, lalu tiap enam jam.
    pub(crate) fn ask_update(&mut self) {
        // Versi Store diperbarui oleh Microsoft Store.
        if !self.update.ask(self.private, self.set.updates) {
            return;
        }
        if let Some((api, trusted)) = update::source() {
            self.update_job(move || update::check(&api, &trusted).map(update::Msg::News));
        }
    }

    pub(crate) fn upgrade(&mut self) {
        let (Some(n), false) = (self.update.news.clone(), self.update.fetching) else { return };
        if self.dl_running() {
            self.modals.push(Modal::Msg(tr("Tunggu unduhan selesai dulu, lalu coba lagi.").into()));
            return;
        }
        // Installernya khusus Windows; di OS lain halaman rilisnya dibuka.
        if !cfg!(windows) {
            return self.open_new(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest"));
        }
        self.update.fetching = true;
        let dir = std::env::temp_dir().join("Madify-Update");
        self.update_job(move || {
            Some(match update::fetch(&n, &dir) {
                Ok(f) => update::Msg::Ready(f),
                Err(e) => update::Msg::Failed(e),
            })
        });
    }

    pub(crate) fn update_msg(&mut self) {
        let Some(m) = self.update.take_message() else { return };
        let fail = |e: String| Modal::Msg(format!("{}\n\n{e}", tr("Pembaruan gagal. Coba lagi nanti.")));
        match m {
            update::Msg::News(n) => self.update.news = Some(n),
            update::Msg::Ready(setup) => {
                // Installer menunggu Madify tertutup, mengganti exe ini, lalu membukanya lagi.
                self.update.fetching = false;
                let r = std::env::current_exe().and_then(|e| std::process::Command::new(setup).arg("--update").arg(e).spawn());
                match r {
                    Ok(_) => self.handle(Ev::ForceQuit),
                    Err(e) => self.modals.push(fail(e.to_string())),
                }
            }
            update::Msg::Failed(e) => {
                self.update.fetching = false;
                self.modals.push(fail(e));
            }
        }
    }

    pub(crate) fn on_tick(&mut self) -> bool {
        self.ask_update();
        self.refresh_exts();
        self.tick()
    }
}
