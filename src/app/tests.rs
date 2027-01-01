    use super::*;

    /// App kosong untuk pengujian logika murni: tanpa jendela, tanpa mesin.
    pub(crate) fn app() -> App {
        App {
            hwnd: HWND::default(), edit: HWND::default(), popup: HWND::default(), menu: HWND::default(),
            dir: std::env::temp_dir(), private: true, set: Settings::default(), marks: vec![], history: vec![],
            history_dirty: false, history_writer: None, saved_session: String::new(), save_warned: false, env: None, env_creating: false,
            last_death: None, tabs: vec![], active: 0, next_id: 1, closed: vec![], icons: HashMap::new(),
            fav_bytes: HashMap::new(), groups: vec![], modals: vec![], dpi: 96, fonts: Fonts::new(96), dark: true,
            accent: ui::accent_of(true, 0),
            edit_brush: HBRUSH::default(), hits: vec![], hover: None, pressed: None, tab_w: 1, active_tab: None, scroll: 0,
            typed: false, shown_url: (0, "\0".into()), sugg: vec![], sugg_sel: -1, completion: String::new(), completion_target: String::new(), completion_off: false, last_typed: String::new(), last_all: String::new(), minimized: false,
            page_full: false, user_full: false, windowed: None, wall: None, frame: None, backdrop: None, side_frame: None, bar_frame: None, painting: None, mem: vec![],
            minute: 99, content: RECT::default(), panel: RECT::default(), web: RECT::default(), pop: None, pop_closed: None, anim: HashMap::new(),
            tog: [0.0; 6], side_scroll: 0, offer_w: 0, side_seen: 0, place: None, is_default: false, spin: 0.0,
            anim_ms: 0, section: 0, scroll_max: 0, thumbs: vec![], own_thumb: None, doused: None, lava: 0,
            peek: false, timers: (false, false), dls: dl::Dls::new(), intro: None, account: None, photo: None,
            login: None, update: update::State::new(), extension: ext::State::new(),
        }
    }

    pub(crate) fn tab(id: u64, url: &str) -> Tab {
        Tab {
            id, page: Page::Web, url: url.into(), title: url.into(), icon: None, view: None, creating: false,
            shown: false, err: None, loading: false, back: false, fwd: false, audio: false, muted: false,
            downloads: 0, seen: Instant::now(), pip: false, burn: None, pinned: false, group: 0,
        }
    }

    #[test]
    pub(crate) fn pintasan() {
        assert_eq!(map_key(VK_T.0, true, false, false), Some(Cmd::NewTab));
        assert_eq!(map_key(VK_T.0, true, true, false), Some(Cmd::Reopen));
        assert_eq!(map_key(VK_W.0, true, true, false), Some(Cmd::Quit));
        assert_eq!(map_key(VK_BACK.0, true, false, false), None);
        assert_eq!(map_key(VK_E.0, true, true, false), Some(Cmd::Burn));
        assert_eq!(map_key(VK_P.0, false, false, true), Some(Cmd::Pip));
        assert_eq!(map_key(0x39, true, false, false), Some(Cmd::TabN(8)));
        assert_eq!(map_key(VK_T.0, false, false, false), None);
        // AltGr (Ctrl+Alt) dipakai untuk mengetik, bukan pintasan.
        assert_eq!(map_key(VK_D.0, true, false, true), None);
    }

    #[test]
    pub(crate) fn saran_hanya_diterima_bila_akhiran_masih_terseleksi() {
        let target = "speedtest.net";
        let n = target.encode_utf16().count() as u32;
        // Akhiran ".net" terseleksi dari panjang "speedtest" sampai ujung.
        let typed = "speedtest".encode_utf16().count() as u32;
        assert!(suffix_still_selected(target, Some((typed, n)), target));
        // Tanpa seleksi (kursor di ujung): tidak bisa diterima.
        assert!(!suffix_still_selected(target, Some((n, n)), target));
        // Seleksi tidak sampai ujung: tidak bisa diterima.
        assert!(!suffix_still_selected(target, Some((typed, n - 1)), target));
        // Teks kotak alamat berbeda dari saran: tidak bisa diterima.
        assert!(!suffix_still_selected("speedtes", Some((typed, n - 1)), target));
        // Tanpa saran: tidak bisa diterima.
        assert!(!suffix_still_selected(target, Some((typed, n)), ""));
    }

    #[test]
    pub(crate) fn inline_completion_uses_visited_url_host() {
        let marks = vec![Bookmark { url: "https://speedtest.net/result".into(), title: "Speedtest".into() }];
        let history = vec![Visit { url: "http://www.speedtest.net/".into(), title: "Speedtest".into(), time: 1 }];
        assert_eq!(inline_completion("speedtest", &marks, &history), ("https://speedtest.net/result".into(), ".net".into()));
        assert_eq!(inline_completion("SPEED", &marks, &history), ("https://speedtest.net/result".into(), "test.net".into()));
        assert_eq!(inline_completion("other", &marks, &history), (String::new(), String::new()));
    }

    #[test]
    pub(crate) fn saran_host_tampil_dan_ditolak_dengan_backspace() {
        let marks: Vec<Bookmark> = vec![];
        let history = vec![Visit { url: "http://www.speedtest.net/".into(), title: "Speedtest".into(), time: 1 }];
        // Mengetik "speedtest": saran tampil dan akhiran ".net" terseleksi.
        let (full, suffix) = completion_decision("speedtest", &marks, &history, false).unwrap();
        assert_eq!(full, "speedtest.net");
        assert_eq!(suffix, ".net");
        // Hanya nama host, bukan path.
        let (full, _) = completion_decision("speedte", &marks, &history, false).unwrap();
        assert_eq!(full, "speedtest.net");
        // Spasi di ujung tidak boleh menghasilkan saran aneh.
        assert!(completion_decision("speedtest ", &marks, &history, false).is_none());
        // Tidak cocok -> tidak ada saran.
        assert!(completion_decision("other", &marks, &history, false).is_none());
        // Penolakan mematikan saran.
        assert!(completion_decision("speedtest", &marks, &history, true).is_none());
        // Mengetik huruf baru mematikan penolakan; menghapus mempertahankannya.
        assert!(key_counts_as_typing("speed", "speede"));
        assert!(!key_counts_as_typing("speedt", "speed"));
        assert!(!decide_completion_off("speedte", "speedtest", "speedtest.net", "speedte", false));
        assert!(decide_completion_off("speedtest", "speedtes", "speedtes", "speedtest.net", true));
        assert!(!decide_completion_off("speedtes", "speedtest", "speedtest", "speedtes", true));
        // Siklus ketik -> saran -> Backspace -> hapus semua -> ketik lagi, berulang.
        let mut off = false;
        let mut last = String::new();
        let mut all = String::new();
        for _ in 0..2 {
            for typed in ["s", "sp", "spe", "spee", "speed", "speedt", "speedte", "speedtest"] {
                off = decide_completion_off(&last, typed, typed, &all, off);
                last = typed.to_string();
                all = typed.to_string();
                assert!(!off, "mengetik {typed} harus menghapus penolakan");
                assert_eq!(
                    completion_decision(typed, &marks, &history, off).map(|(f, _)| f),
                    Some("speedtest.net".into())
                );
            }
            // Saran tampil: isi kotak alamat menjadi "speedtest.net" dengan akhiran terseleksi.
            all = "speedtest.net".into();
            // Backspace menghapus akhiran: teks menyusut, saran tidak muncul lagi saat itu.
            off = decide_completion_off(&last, "speedtest", "speedtest", &all, off);
            assert!(off, "Backspace harus menolak saran");
            all = "speedtest".into();
            assert!(completion_decision("speedtest", &marks, &history, off).is_none());
            // Kosongkan kotak alamat lalu ketik ulang: saran harus muncul lagi.
            off = decide_completion_off(&last, "", "", &all, off);
            last.clear();
            all.clear();
            assert!(off, "menghapus semua tetap menolak saran");
        }
    }

    #[test]
    pub(crate) fn enter_membuka_teks_terlihat_dan_saran_terpilih() {
        // Tanpa saran disorot: Enter membuka teks yang tampak di kotak alamat.
        assert_eq!(enter_target("speedtest.net", None), "speedtest.net");
        // Ctrl+L: seluruh alamat terseleksi, Enter membuka alamat itu lagi.
        assert_eq!(enter_target("https://contoh.test/a", None), "https://contoh.test/a");
        // Setelah mengetik lalu Backspace: hanya teks yang tersisa yang dibuka.
        assert_eq!(enter_target("contoh", None), "contoh");
        // Saran yang disorot dengan panah menang selama ada.
        assert_eq!(enter_target("speedtest.net", Some("https://contoh.test/")), "https://contoh.test/");
        // Alamat saran kosong berarti kembali ke teks terlihat.
        assert_eq!(enter_target("speedtest.net", Some("")), "speedtest.net");
    }

    #[test]
    pub(crate) fn halaman_internal() {
        assert!(Page::from_url("madify://HISTORY/") == Page::History);
        assert!(Page::from_url("madify://pengaturan") == Page::Settings);
        assert!(Page::from_url("madify://ngawur") == Page::Home);
        // Fitur Log konsol sudah dihapus: sesi tersimpan berisi madify://logs dibuka sebagai beranda.
        assert!(Page::from_url("madify://logs") == Page::Home);
        // COLORREF Windows menyimpan 0x00BBGGRR, jadi kanal merah/biru ditukar.
        // Backend gambar non-Windows memakai warna RGB biasa, jadi tidak ditukar.
        #[cfg(windows)]
        assert_eq!(cr(0x112233).0, 0x332211);
        #[cfg(not(windows))]
        assert_eq!(cr(0x112233).0, 0x112233);
    }

    /// A3: klik bookmark yang indeksnya sudah basi (daftar menyusut) tidak boleh panik.
    #[test]
    pub(crate) fn bookmark_basi_tidak_panik() {
        let mut a = app();
        a.marks.push(store::Bookmark { url: "https://a.test/".into(), title: "A".into() });
        a.tabs.push(tab(1, "https://a.test/"));
        a.active = 0;
        // Satu kotak klik berisi Hit::Mark(5), padahal bookmark hanya satu.
        let r = RECT { left: 0, top: 0, right: 10, bottom: 10 };
        a.hits.push((r, Hit::Mark(5)));
        a.mouse_down(5, 5, 1);
        a.mouse_down(5, 5, 2);
        assert_eq!(a.tabs.len(), 1);
        assert!(a.modals.is_empty());
        // Indeks sah tetap bekerja.
        a.hits.clear();
        a.hits.push((r, Hit::Mark(0)));
        a.mouse_down(5, 5, 2);
        assert!(matches!(a.modals.last(), Some(Modal::MarkMenu(0))));
    }

    /// A4: penghitung unduhan tab diturunkan dari daftar unduhan, bukan dari kejadian.
    #[test]
    pub(crate) fn penghitung_unduhan_turunan() {
        let mut a = app();
        a.tabs.push(tab(1, "https://a.test/"));
        a.tabs.push(tab(2, "https://b.test/"));
        a.tabs[0].downloads = 7;
        a.sync_dls();
        assert_eq!(a.tabs[0].downloads, 0);
        assert_eq!(a.tabs[1].downloads, 0);
        assert_eq!(a.dl_count(a.tabs[0].id), 0);
        a.dls.items.push(dl::Dl::running_for_test(a.tabs[0].id));
        a.sync_dls();
        assert_eq!(a.tabs[0].downloads, 1);
        assert!(!a.tabs[0].can_sleep());
        assert_eq!(a.tabs[1].downloads, 0);
    }

    /// B6: "Tutup tab lain" menumpuk tab yang ditutup supaya yang paling kanan dibuka lebih dulu,
    /// dan tumpukan dibatasi 25 entri.
    #[test]
    pub(crate) fn tutup_tab_lain_menumpuk() {
        let mut a = app();
        for i in 1..=4u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        // Tab aktif ditandai `creating` supaya `activate` tidak mencoba membuat mesin WebView2.
        a.tabs[1].creating = true;
        a.active = 1;
        a.handle(Ev::CloseOthers(2));
        assert_eq!(a.tabs.len(), 1);
        assert_eq!(a.tabs[0].id, 2);
        assert_eq!(a.active, 0);
        // Tumpukan terbalik: 4, 3, 1 (kiri ke kanan jadi kanan ke kiri).
        assert_eq!(a.closed.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
            vec!["https://4.test/", "https://3.test/", "https://1.test/"]);
    }

    #[test]
    pub(crate) fn tumpukan_tutup_dibatasi_25() {
        let mut a = app();
        a.closed = (0..25).map(|i| (format!("https://lama{i}.test/"), String::new())).collect();
        for i in 1..=3u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.tabs[0].creating = true;
        a.active = 0;
        a.handle(Ev::CloseOthers(1));
        assert_eq!(a.closed.len(), 25);
        // Entri paling lama terbuang, yang baru masuk di akhir.
        assert_eq!(a.closed.last().unwrap().0, "https://2.test/");
        assert!(!a.closed.iter().any(|c| c.0 == "https://lama0.test/"));
    }

    #[test]
    pub(crate) fn tutup_tab_lain_menyimpan_unduhan() {
        let mut a = app();
        for i in 1..=3u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.tabs[0].creating = true;
        a.tabs[2].downloads = 1;
        a.active = 0;
        a.handle(Ev::CloseOthers(1));
        // Tab yang masih mengunduh tidak ikut ditutup.
        let ids: Vec<u64> = a.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![1, 3]);
        assert_eq!(a.closed.len(), 1);
        assert_eq!(a.closed[0].0, "https://2.test/");
    }

    /// B5: prioritas `||` dan `&&` di `tick()` tidak boleh membuat wallpaper/thumbnail
    /// dihapus saat intro masih tampil.
    #[test]
    pub(crate) fn wallpaper_tidak_dihapus_saat_intro() {
        let mut a = app();
        a.tabs.push(tab(1, "https://a.test/"));
        a.tabs[0].page = Page::Home;
        // Intro masih tampil, tab Home: wallpaper harus bertahan.
        a.intro_start();
        assert!(keep_wallpaper(a.minimized, a.intro.is_some(), a.tabs[a.active].page));
        a.intro = None;
        // Tanpa intro dan tab Home: bertahan.
        assert!(keep_wallpaper(a.minimized, a.intro.is_some(), a.tabs[a.active].page));
        // Tanpa intro dan tab Web: dihapus.
        a.tabs[0].page = Page::Web;
        assert!(!keep_wallpaper(a.minimized, a.intro.is_some(), a.tabs[a.active].page));
        assert!(!keep_wallpaper(false, false, Page::Settings));
    }

    #[test]
    pub(crate) fn wallpaper_keputusan_mencakup_minimized_intro_dan_page() {
        assert!(keep_wallpaper(false, true, Page::Web));
        assert!(keep_wallpaper(false, false, Page::Home));
        assert!(!keep_wallpaper(false, false, Page::Web));
        assert!(!keep_wallpaper(true, true, Page::Home));
    }

    /// Kotak alamat native harus tampil di beranda juga (bukan hanya halaman web), supaya
    /// pil tengah beranda bisa diketik — dulu `page != Page::Home` membuatnya selalu hilang.
    #[test]
    pub(crate) fn kotak_alamat_tampil_di_beranda_saat_diedit() {
        assert!(edit_want(true, false, false));
        assert!(!edit_want(false, false, false));
        assert!(!edit_want(true, true, false));
        assert!(!edit_want(true, false, true));
        // Sama di halaman web maupun beranda: aturannya tidak lagi bergantung `page`.
        assert!(edit_want(true, false, false));
    }

    /// B8: menggeser tab tidak boleh mengubah tab aktif ke tab yang salah.
    #[test]
    pub(crate) fn geser_tab_mempertahankan_tab_aktif() {
        let mut a = app();
        for i in 1..=4u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.active = 0;
        a.pressed = Some(Hit::Tab(1));
        // Geser tab pertama ke posisi ketiga: tab aktif (id 1) ikut pindah.
        a.mouse_move(10 + 2 * 1, 0, true);
        let ids: Vec<u64> = a.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![2, 3, 1, 4]);
        assert_eq!(a.tabs[a.active].id, 1);
        assert_eq!(a.active, 2);
    }

    #[test]
    pub(crate) fn geser_tab_lain_tetap_aktif() {
        let mut a = app();
        for i in 1..=3u64 {
            a.tabs.push(tab(i, &format!("https://{i}.test/")));
        }
        a.active = 2; // tab id 3
        a.pressed = Some(Hit::Tab(1));
        a.mouse_move(10 + 1, 0, true);
        let ids: Vec<u64> = a.tabs.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![2, 1, 3]);
        assert_eq!(a.tabs[a.active].id, 3);
        assert_eq!(a.active, 2);
    }

    /// Keputusan tidur murni: tab aktif (tampil) tidak ditidurkan, tab lain tidur setelah `sleep_secs`.
    #[test]
    pub(crate) fn tidur_jadwal_dasar() {
        let set = Settings { sleep_secs: 30, discard_min: 0, mem_limit: 0, ..Settings::default() };
        let p = SleepPolicy::new(&set, 200);
        let mut t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        let awake = (true, false);
        let asleep = (true, true);
        // Tab aktif sedang tampil: reset umur, tidak tidur.
        t.shown = true;
        assert_eq!(p.act(&t, awake, true, d(31_000)), vec![SleepAction::ResetAge]);
        // Tab lain yang baru dibuka: belum diputuskan.
        t.shown = false;
        assert_eq!(p.act(&t, awake, false, d(5_000)), Vec::<SleepAction>::new());
        // Tab lain yang lewat batas: ditidurkan.
        assert_eq!(p.act(&t, awake, false, d(30_000)), vec![SleepAction::Suspend]);
        // Sudah tidur: tidak ditidurkan dua kali; tanpa `discard_min` view tidak dilepas.
        assert_eq!(p.act(&t, asleep, false, d(30_000)), Vec::<SleepAction>::new());
        // `discard_min` 0 = view tidak pernah dilepas walau lama.
        assert_eq!(p.act(&t, asleep, false, d(9_999_999)), Vec::<SleepAction>::new());
        // Tab tanpa view dilewati (tidak ditidurkan, tidak direset).
        assert_eq!(p.act(&t, (false, false), false, d(30_000)), Vec::<SleepAction>::new());
    }

    /// Tab bersuara, mengunduh, atau memuat tidak ditidurkan; yang menampilkan foto/
    /// video di jendela kecil (PiP) juga tidak.
    #[test]
    pub(crate) fn tab_aktif_bersuara_mengunduh_loading_pip() {
        let set = Settings { sleep_secs: 30, discard_min: 1, mem_limit: 0, ..Settings::default() };
        let p = SleepPolicy::new(&set, 200);
        let mut t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        // Masing-masing penanda menahan tab supaya tidak ditidurkan.
        for (nama, ubah) in [
            ("audio", (|t: &mut Tab| t.audio = true) as fn(&mut Tab)),
            ("downloads", |t: &mut Tab| t.downloads = 1),
            ("loading", |t: &mut Tab| t.loading = true),
            ("pip", |t: &mut Tab| t.pip = true),
        ] {
            let mut x = tab(2, "https://b.test/");
            ubah(&mut x);
            assert_eq!(p.act(&x, (true, false), false, d(60_000)), vec![SleepAction::ResetAge], "{nama}");
            assert!(x.can_sleep() == false, "{nama}");
        }
        // Tab yang sedang ditampilkan punya status sama, tapi tab lain yang sudah tua ditidurkan.
        t.seen = Instant::now();
        assert_eq!(p.act(&t, (true, false), false, d(30_000)), vec![SleepAction::Suspend]);
    }

    /// Batas memori terlampaui: jadwal tidur dipendekkan ke 5 detik.
    #[test]
    pub(crate) fn batas_memori_mempercepat_tidur() {
        let set = Settings { sleep_secs: 30, discard_min: 0, mem_limit: 800, ..Settings::default() };
        let t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        let awake = (true, false);
        // Di bawah batas: 30 detik belum tidur.
        assert_eq!(SleepPolicy::new(&set, 400).act(&t, awake, false, d(10_000)), Vec::<SleepAction>::new());
        // Di atas batas: 5 detik sudah tidur.
        assert_eq!(SleepPolicy::new(&set, 900).act(&t, awake, false, d(5_000)), vec![SleepAction::Suspend]);
        assert_eq!(SleepPolicy::new(&set, 900).act(&t, awake, false, d(4_999)), Vec::<SleepAction>::new());
        // `mem_limit` 0 = tanpa batas.
        let set0 = Settings { mem_limit: 0, ..set.clone() };
        assert_eq!(SleepPolicy::new(&set0, 10_000).act(&t, awake, false, d(10_000)), Vec::<SleepAction>::new());
    }

    /// Tab yang sudah tidur dan lewat `discard_min` dilepas view-nya, kecuali tab aktif.
    #[test]
    pub(crate) fn lepas_dari_memori_setelah_batas() {
        let set = Settings { sleep_secs: 30, discard_min: 1, mem_limit: 0, ..Settings::default() };
        let p = SleepPolicy::new(&set, 200);
        let t = tab(1, "https://a.test/");
        let d = |s| Duration::from_millis(s);
        let asleep = (true, true);
        let awake = (true, false);
        // Lewat 1 menit dan sudah tidur: dilepas.
        assert_eq!(p.act(&t, asleep, false, d(60_000)), vec![SleepAction::DropView]);
        // Tab aktif tidak pernah dilepas view-nya.
        assert_eq!(p.act(&t, asleep, true, d(60_000)), Vec::<SleepAction>::new());
        // Belum cukup lama: tidak dilepas (masih ditidurkan dulu).
        assert_eq!(p.act(&t, asleep, false, d(59_000)), Vec::<SleepAction>::new());
        // Belum tidur: ditidurkan dulu, belum dilepas.
        assert_eq!(p.act(&t, awake, false, d(60_000)), vec![SleepAction::Suspend, SleepAction::DropView]);
    }

    /// Tab Bara: yang waktunya habis ditutup, yang masih mengunduh menunggu, yang belum habis belum.
    #[test]
    pub(crate) fn tab_bara_habis_waktunya() {
        let now = Instant::now();
        let bar = |id: u64, burn: Option<Instant>, downloads: i32| {
            let mut t = tab(id, &format!("https://{id}.test/"));
            t.burn = burn;
            t.downloads = downloads;
            t
        };
        // Yang waktunya sudah lewat ditutup; yang masih mengunduh menunggu; yang belum habis belum.
        let tabs = vec![
            bar(1, Some(now - Duration::from_secs(1)), 0),
            bar(2, Some(now - Duration::from_secs(1)), 1),
            bar(3, Some(now + Duration::from_secs(60)), 0),
            bar(4, None, 0),
        ];
        assert_eq!(burn_due(&tabs, now), Some(0));
        // Yang mengunduh sudah selesai: ikut ditutup.
        let tabs2 = vec![bar(2, Some(now - Duration::from_secs(1)), 0)];
        assert_eq!(burn_due(&tabs2, now), Some(0));
        // Belum ada yang waktunya habis: tidak ada yang ditutup.
        let tabs3 = vec![bar(1, Some(now + Duration::from_secs(30)), 0), bar(2, None, 0)];
        assert_eq!(burn_due(&tabs3, now), None);
    }

    /// Halaman internal mulai di bawah chrome, bukan di tepi atas bingkai.
    #[test]
    pub(crate) fn panel_halaman_mulai_di_bawah_chrome() {
        let a = app();
        let f = a.frame_box(1920, 1128);
        let p = a.page_panel(&f, 172);
        assert!(p.top > f.top);
        assert_eq!(p.top, 172 + a.s(GAP));
        assert_eq!(p.left, f.left + a.s(EDGE + GAP));
        assert_eq!(p.right, f.right - a.s(EDGE + GAP));
        // WebView2 mengisi panel sampai garis bubble, tanpa napas di kiri/kanan/bawah.
        let w = a.page_fill(&f, 172);
        assert_eq!(w.top, f.top.max(172));
        assert_eq!(w.left, f.left);
        assert_eq!(w.right, f.right);
        assert_eq!(w.bottom, f.bottom);
    }

    /// Lukis semua halaman internal Madify memakai backend gambar non-Windows.
    /// Tujuannya memastikan lapisan UI yang ditulis untuk GDI benar-benar jalan di
    /// backend kedua, bukan hanya diuji lewat layar tiruan di rasterizer.
    /// Jalankan dengan MADIFY_PRATINJAU=folder untuk menyimpan hasilnya sebagai PNG.
    #[cfg(not(windows))]
    #[test]
    pub(crate) fn ui_asli_terlukis_di_backend_lunak() {
        use crate::gfx::soft_raster::Bitmap;
        use crate::plat::win::set_client_size;
        let (w, h) = (900, 620);
        // Setiap halaman internal harus bisa dilukis tanpa panik dan menghasilkan
        // banyak warna (bukan satu warna polos karena ada bagian yang gagal digambar).
        for (page, url, judul) in Page::INTERNAL {
            let nama = url.trim_start_matches("madify://");
            // Ukuran klien diisi sendiri: di OS ini tidak ada jendela sungguhan.
            set_client_size(w, h);
            let mut a = app();
            a.private = true;
            a.add_tab(url, "");
            a.active = 0;
            // `Page` sengaja tidak `Debug`, jadi dibandingkan dengan `assert!`.
            assert!(a.tabs[0].page == page, "{url} dipetakan ke halaman lain");
            let buf = Surface::new(std::ptr::null_mut(), w, h);
            a.paint(buf.dc);
            let bmp: &Bitmap = unsafe { &*buf.dc };
            assert_eq!((bmp.w, bmp.h), (w, h));
            let unik = bmp.px.iter().collect::<std::collections::HashSet<_>>().len();
            assert!(unik > 8, "{judul} ({url}) hanya punya {unik} warna");
            if let Some(dir) = std::env::var_os("MADIFY_PRATINJAU") {
                // Folder pratinjau dibuat sendiri supaya test tetap jalan di mesin bersih.
                let dir = std::path::Path::new(&dir);
                std::fs::create_dir_all(dir).unwrap();
                let f = dir.join(format!("ui-{nama}.png"));
                bmp.save_png(&f).unwrap();
                println!("{}", f.display());
            }
        }
        set_client_size(0, 0);
    }

    /// Dekoder PNG harus benar-benar dipakai jalur UI, bukan hanya lulus unit test:
    /// wallpaper "file:" dimuat lewat `Image::from_file`, lalu dilukis `cover` ke
    /// surface. Kalau dekoder menolak PNG, `wall` tetap kosong dan beranda memakai
    /// wallpaper tema — jadi test ini memeriksa keduanya sekaligus.
    #[cfg(not(windows))]
    #[test]
    pub(crate) fn wallpaper_png_dari_berkas_terpakai() {
        use crate::gfx::soft_raster::Bitmap;
        let dir = std::env::temp_dir().join(format!("madify-uji-wall-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Logo sungguhan: PNG RGBA 512x512 dengan deflate dinamis, bukan buatan test.
        let src: &[u8] = include_bytes!("../../assets/logo.png");
        std::fs::write(dir.join("wall.png"), src).unwrap();

        let (w, h) = (320, 200);
        let mut a = app();
        a.dir = dir.clone();
        a.set.wallpaper = "file:wall.png".into();
        a.wall = None;
        let buf = Surface::new(std::ptr::null_mut(), w, h);
        a.prepare_wall(buf.dc, w, h);

        let (key, sf) = a.wall.as_ref().expect("wallpaper PNG gagal dimuat");
        assert_eq!(key, "file:wall.png");
        assert_eq!((sf.w, sf.h), (w, h));
        let bmp: &Bitmap = unsafe { &*sf.dc };
        let unik = bmp.px.iter().collect::<std::collections::HashSet<_>>().len();
        assert!(unik > 8, "wallpaper hanya {unik} warna: gambarnya tidak terlukis");
        std::fs::remove_dir_all(&dir).ok();
    }
