//! La ficha de serie busca el episodio que toca y lo reproduce (CA-175.7).

use super::*;
use crate::screens::series::SeriesView;
use application::{BrowseCatalog, ProfileStore, SavedTitle};
use domain::TitleKind;

struct SheetPage {
    torrents: Entity<TorrentPanel>,
    series: Entity<SeriesView>,
}

impl Render for SheetPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(playback) = self.series.read(cx).playback(cx) {
            return div().size_full().child(playback.clone());
        }
        input::root(
            div()
                .size_full()
                .flex()
                .flex_col()
                .on_action(cx.listener(|page, _: &GoBack, window, cx| {
                    page.series.update(cx, |series, cx| series.back(window, cx));
                }))
                .child(self.torrents.clone())
                .child(div().flex_1().min_h_0().child(self.series.clone())),
            cx,
        )
    }
}

struct Sheet<'a> {
    series: Entity<SeriesView>,
    cx: &'a mut VisualTestContext,
    player: Arc<FakePlayer>,
    fakes: Arc<Fakes>,
}

impl Sheet<'_> {
    /// El episodio que toca, con sus comprobaciones de enlaces ya terminadas.
    fn next(&mut self) -> Entity<MovieView> {
        for _ in 0..3000 {
            self.cx.run_until_parked();
            let next = self
                .series
                .read_with(self.cx, |view, _| view.next_for_test());
            if let Some(next) =
                next.filter(|next| next.read_with(self.cx, |of, _| of.checks.busy()) == 0)
            {
                self.cx.run_until_parked();
                return next;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no hay episodio que toque");
    }

    fn episode(&mut self) -> u16 {
        let next = self.next();
        next.read_with(self.cx, |view, _| match &view.watch {
            Watch::Episode(_, episode) => episode.number,
            Watch::Movie(_) => 0,
        })
    }

    fn painted(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn loads(&self) -> usize {
        let calls = self.player.calls.lock().unwrap();
        calls.iter().filter(|call| **call == Call::Load).count()
    }
}

/// Abre la serie de prueba, con un addon que da una fuente y el progreso de `saved`.
fn series_sheet<'a>(cx: &'a mut TestAppContext, torrent: bool, saved: Option<u16>) -> Sheet<'a> {
    series_sheet_with_future(cx, torrent, saved, None)
}

fn series_sheet_with_future(
    cx: &mut TestAppContext,
    torrent: bool,
    saved: Option<u16>,
    future: Option<u16>,
) -> Sheet<'_> {
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(crate::player::controls::bindings());
    });
    let player = Arc::new(FakePlayer::default());
    let (fakes, service) = fake_service(&[(0, Some(1))], None, false);
    *fakes.torrents.lock().unwrap() = torrent;
    *fakes.future_episode.lock().unwrap() = future;
    let progress = saved.map(|number| {
        let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
        let store = Arc::new(store);
        let ana = store.insert("Ana").unwrap().id;
        let progress = ManageProgress::new(store);
        let entry = ProgressEntry {
            title: SavedTitle {
                kind: TitleKind::Series,
                id: 1,
                name: "Serie de prueba".into(),
                poster: None,
            },
            season: Some(1),
            episode: Some(number),
            position_secs: 10.,
            duration_secs: Some(100.),
            updated_at_ms: 1,
            watched: false,
            source: None,
        };
        progress.save(ana, &entry).unwrap();
        (progress, ana)
    });
    let catalog = BrowseCatalog::new(fakes.clone());
    let shared = player.clone();
    let (page, cx) = cx.add_window_view(|_, cx| {
        let torrents = Torrents::new(Arc::new(TestEngine::default()));
        let torrents = cx.new(|_| TorrentPanel::new(Ok(torrents)));
        let title = Title {
            original_language: None,
            id: 1,
            kind: TitleKind::Series,
            name: "Serie de prueba".into(),
            year: None,
            synopsis: String::new(),
            poster: None,
        };
        let series = cx.new(|cx| {
            let mut series = SeriesView::new(
                title,
                catalog,
                Ok(service),
                Ok(shared),
                torrents.clone(),
                cx,
            );
            series.track_progress(progress);
            series
        });
        SheetPage { torrents, series }
    });
    let series = page.read_with(cx, |page, _| page.series.clone());
    Sheet {
        series,
        cx,
        player,
        fakes,
    }
}

#[gpui::test]
fn the_series_searches_the_next_episode_and_the_button_plays_it(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, false, None);
    assert_eq!(it.episode(), 1);
    assert_eq!(*it.fakes.asked.lock().unwrap(), ["0"]);
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    assert!(!it.painted("badge-ghost") && !it.painted("movie-searching"));
    focus_is("series/play", it.cx);

    it.cx.simulate_keystrokes("enter");
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 1);
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));

    // Al salir del reproductor se vuelve a la ficha de la serie, sin buscar otra vez.
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    focus_is("series/play", it.cx);
    assert_eq!(*it.fakes.asked.lock().unwrap(), ["0"]);
    click("series/play", it.cx);
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 2);
}

#[gpui::test]
fn another_version_opens_the_panel_of_the_next_episode(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, false, Some(3));
    assert_eq!(it.episode(), 3);
    click(sources::TRIGGER, it.cx);
    it.cx.run_until_parked();
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, it.cx);
}

/// CA-175.1: el episodio propuesto se abre sin volver a buscar; otro suelta su búsqueda.
#[gpui::test]
fn the_list_reuses_the_next_episode_and_another_one_drops_its_search(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, false, None);
    let next = it.next();
    click("series/episode/0", it.cx);
    it.cx.run_until_parked();
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    assert_eq!(*it.fakes.asked.lock().unwrap(), ["0"]);
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();

    click("series/episode/1", it.cx);
    it.cx.run_until_parked();
    next.read_with(it.cx, |next, _| {
        assert!(!next.search_live && next.lookup.is_empty());
        assert_eq!(next.checks.busy(), 0);
    });
}

/// CA-175.1: abrir un título de «Más como esta» desde la serie suelta la búsqueda.
#[gpui::test]
fn a_related_title_drops_the_search_of_the_series(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, false, None);
    let next = it.next();
    it.series.update(it.cx, |series, cx| {
        series.set_details_for_test(sample_details(0, 2));
        cx.notify();
    });
    it.cx.run_until_parked();
    click("series/tab/1", it.cx);
    it.cx.run_until_parked();
    it.cx
        .update(|window, cx| input::focus_for_test("movie/more/11", window, cx));
    it.cx.simulate_keystrokes("enter enter");
    it.cx.run_until_parked();
    next.read_with(it.cx, |next, _| assert!(!next.search_live));
}

/// CA-175.2 y CA-181.1 en una serie: lo pulsado mientras busca abre el reproductor.
#[gpui::test]
fn what_is_pressed_on_a_searching_series_plays_when_revealed(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, false, None);
    let next = it.next();
    // Como si aún faltara un addon por responder.
    next.update(it.cx, |next, cx| {
        next.revealed = None;
        next.unanswered.push(0);
        cx.notify();
    });
    it.cx.run_until_parked();
    // Ya hay una del primer nivel: no se espera al que falta.
    click("series/play", it.cx);
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 1);
}

/// Las mismas reglas de consentimiento que en la película (CA-175.5).
#[gpui::test]
fn a_torrent_episode_asks_first_and_a_refusal_stays_on_the_series(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, true, None);
    it.next();
    click("series/play", it.cx);
    it.cx.run_until_parked();
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    click("torrents/reject", it.cx);
    it.cx.run_until_parked();
    focus_is("series/play", it.cx);
    let next = it.next();
    it.cx.update(|_, cx| {
        assert!(input::is_painted_for_test("series/back", cx));
        assert!(next.read(cx).playback().is_none());
    });
}

/// CA-178.2 en una serie.
#[gpui::test]
fn on_television_the_remote_follows_the_same_order_on_a_series(cx: &mut TestAppContext) {
    let mut it = series_sheet(cx, false, None);
    it.cx.update(|window, _| window.set_rem_size(gpui::px(20.)));
    it.cx
        .simulate_resize(gpui::size(gpui::px(1920.), gpui::px(1080.)));
    // El modo cambia con la ficha ya abierta y llega a la del episodio.
    let next = it.next();
    it.series.update(it.cx, |series, cx| {
        series.set_mode(application::DisplayMode::Television, cx)
    });
    it.cx.run_until_parked();
    assert!(next.read_with(it.cx, |next, _| next.television()));
    focus_is("series/play", it.cx);
    for (key, at) in [
        ("right", "series/download"),
        ("right", sources::TRIGGER),
        ("right", crate::widgets::add_to_panel::TRIGGER),
        ("left", sources::TRIGGER),
        ("left", "series/download"),
        ("left", "series/play"),
    ] {
        it.cx.simulate_keystrokes(key);
        it.cx.run_until_parked();
        focus_is(at, it.cx);
    }
    it.cx.simulate_keystrokes("down");
    it.cx.run_until_parked();
    it.cx.update(|window, cx| {
        assert!(!input::is_focused("series/play", window, cx));
    });
}

/// La serie de prueba con sus descargas de prueba.
fn downloading<'a>(cx: &'a mut TestAppContext) -> (Sheet<'a>, Arc<download::fake::Store>) {
    let (store, downloads) = download::fake::queue(Vec::new());
    cx.update(|cx| cx.set_global(download::Downloads(downloads)));
    let mut it = series_sheet(cx, false, None);
    it.next();
    (it, store)
}

impl Sheet<'_> {
    /// Deja correr los hilos hasta que se cumpla `done`, repintando.
    fn wait(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        for _ in 0..3000 {
            self.series.update(self.cx, |_, cx| cx.notify());
            self.cx.run_until_parked();
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no llegó: {what}");
    }

    fn says(&mut self, name: &str) -> bool {
        let (nodes, _) = self
            .cx
            .update(|window, _| input::accessible_for_test(window));
        nodes.iter().any(|node| node == name)
    }

    /// Para que no quede ningún hilo descargando.
    fn stop(&mut self) {
        self.cx.update(|_, cx| {
            let downloads = download::Downloads::get(cx).unwrap();
            let ids: Vec<_> = downloads.list().iter().map(|of| of.download.id).collect();
            downloads.pause_all(&ids);
        });
    }
}

/// CA-185.1: con la propuesta, «Descargar» empieza sin preguntar y dice su porcentaje.
#[gpui::test]
fn download_starts_at_once_and_the_button_shows_the_progress(cx: &mut TestAppContext) {
    let (mut it, store) = downloading(cx);
    it.cx.simulate_accessibility_activation();
    click("series/download", it.cx);
    it.wait("el porcentaje", |it| it.says("Button Descargando · 34 %"));
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    let added = store.added.lock().unwrap().clone();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].folder, None);
    assert_eq!(added[0].episode.as_ref().unwrap().number, 1);
    it.stop();
}

/// CA-185.2: si no cabe no empieza, y con otra carpeta se vuelve a intentar.
#[gpui::test]
fn without_room_it_says_so_and_another_folder_retries(cx: &mut TestAppContext) {
    let (mut it, store) = downloading(cx);
    store.free.store(0, std::sync::atomic::Ordering::SeqCst);
    click("series/download", it.cx);
    it.wait("el aviso", |it| it.painted("sheet-folder"));
    assert!(it.painted("sheet-download-notice"));
    assert!(store.added.lock().unwrap().is_empty());
    click("series/download", it.cx);
    it.cx
        .simulate_path_prompt_response(|_| Some(vec!["E:/otra".into()]));
    it.wait("la descarga", |_| !store.added.lock().unwrap().is_empty());
    let folder = store.added.lock().unwrap()[0].folder.clone();
    assert_eq!(folder, Some("E:/otra".into()));
    it.wait("el aviso fuera", |it| !it.painted("sheet-download-notice"));
    it.stop();
}

/// CA-187.1 y CA-187.4: navegación por teclado en Televisión y foco al cerrar «…».
#[gpui::test]
fn the_episode_menu_marks_opens_and_returns_the_focus(cx: &mut TestAppContext) {
    let (mut it, _) = downloading(cx);
    it.series.update(it.cx, |series, cx| {
        series.set_mode(application::DisplayMode::Television, cx);
    });
    it.cx.run_until_parked();
    it.cx
        .update(|window, cx| input::focus_for_test("series/episode/0", window, cx));
    for key in ["down", "enter"] {
        it.cx.simulate_keystrokes(key);
        it.cx.run_until_parked();
    }
    for option in ["menu-download", "menu-open", "menu-watched"] {
        assert!(it.painted(option), "{option}");
    }
    focus_is("series/menu/download", it.cx);
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    assert!(!it.painted("episode-menu"));
    focus_is("series/episode/0/more", it.cx);

    let progress = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let progress = Arc::new(progress);
    let ana = progress.insert("Ana").unwrap().id;
    it.series.update(it.cx, |series, _| {
        series.track_progress(Some((ManageProgress::new(progress.clone()), ana)));
    });
    for watched in [true, false] {
        click("series/episode/0/more", it.cx);
        it.cx.run_until_parked();
        click("series/menu/watched", it.cx);
        it.cx.run_until_parked();
        assert_eq!(it.painted("episode-watched"), watched);
    }

    click("series/episode/0/more", it.cx);
    it.cx.run_until_parked();
    click("series/menu/open", it.cx);
    it.cx.run_until_parked();
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
}

/// CA-187.2: «Descargar» del menú descarga ese episodio con su propuesta, sin panel.
#[gpui::test]
fn an_episode_is_downloaded_from_its_menu(cx: &mut TestAppContext) {
    let (mut it, store) = downloading(cx);
    click("series/episode/1/more", it.cx);
    it.cx.run_until_parked();
    click("series/menu/download", it.cx);
    it.wait("la descarga", |_| !store.added.lock().unwrap().is_empty());
    let added = store.added.lock().unwrap().clone();
    assert_eq!(added[0].episode.as_ref().unwrap().number, 2);
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    it.stop();
}

#[gpui::test]
fn a_torrent_only_episode_waits_for_consent_before_downloading(cx: &mut TestAppContext) {
    let (store, downloads) = download::fake::queue(Vec::new());
    cx.update(|cx| cx.set_global(download::Downloads(downloads)));
    let mut it = series_sheet(cx, true, None);
    it.next();
    for accept in [false, true] {
        click("series/episode/1/more", it.cx);
        it.cx.run_until_parked();
        click("series/menu/download", it.cx);
        it.wait("el consentimiento", |it| {
            it.cx
                .update(|_, cx| input::top_dialog(cx) == Some(crate::torrent_panel::DIALOG))
        });
        assert!(store.added.lock().unwrap().is_empty());
        click(
            if accept {
                "torrents/accept"
            } else {
                "torrents/reject"
            },
            it.cx,
        );
        it.cx.run_until_parked();
    }
    it.wait("el episodio después de aceptar", |_| {
        !store.added.lock().unwrap().is_empty()
    });
    assert_eq!(
        store.added.lock().unwrap()[0]
            .episode
            .as_ref()
            .unwrap()
            .number,
        2
    );
    it.stop();
}

#[gpui::test]
fn a_cached_hls_proposal_does_not_download_from_the_sheet(cx: &mut TestAppContext) {
    let (mut it, store) = downloading(cx);
    let movie = it.next();
    movie.update(it.cx, |view, _| {
        let key = super::checks::LinkKey::from(&view.revealed_stream().unwrap().source);
        view.checks.probes.insert(
            key,
            application::SourceProbe {
                hls: true,
                size: Some(7),
            },
        );
    });
    click("series/download", it.cx);
    it.wait("el rechazo de HLS", |it| it.painted("sheet-other-download"));
    // CA-185.5: la salida mide como los botones de la ficha.
    let other = it
        .cx
        .debug_bounds("sheet-other-download")
        .expect("la salida");
    assert_eq!(other.size.height, gpui::px(44.));
    assert!(store.added.lock().unwrap().is_empty());
}

#[gpui::test]
fn a_cached_hls_proposal_does_not_start_a_season(cx: &mut TestAppContext) {
    let (mut it, store) = downloading(cx);
    *it.fakes.hls.lock().unwrap() = true;
    click("series/season-download", it.cx);
    it.wait("el rechazo de HLS", |it| {
        it.series.read_with(it.cx, |series, cx| {
            series
                .season_note_for_test(cx)
                .is_some_and(|text| text.contains("HLS"))
        })
    });
    assert!(store.added.lock().unwrap().is_empty());
}

#[gpui::test]
fn a_season_that_does_not_fit_retries_after_choosing_a_folder(cx: &mut TestAppContext) {
    let (mut it, store) = downloading(cx);
    *it.fakes.numbered.lock().unwrap() = true;
    store.free.store(0, std::sync::atomic::Ordering::SeqCst);
    click("series/season-download", it.cx);
    it.wait("el aviso de espacio", |it| it.painted("sheet-folder"));
    assert!(store.added.lock().unwrap().is_empty());

    let missing = std::path::PathBuf::from("E:/desconectada");
    store.unavailable.lock().unwrap().push(missing.clone());
    click("series/order", it.cx);
    it.cx.simulate_path_prompt_response(|_| Some(vec![missing]));
    it.wait("el aviso de carpeta", |it| it.painted("sheet-inside"));
    assert!(store.added.lock().unwrap().is_empty());

    click("series/order", it.cx);
    it.cx.simulate_path_prompt_response(|_| None);
    it.cx.run_until_parked();
    assert!(it.painted("sheet-inside"));

    click("series/order/inside", it.cx);
    // Sigue sin caber dentro de la aplicación: se conserva el plan.
    it.wait("otra vez el aviso de espacio", |it| {
        !it.painted("sheet-inside") && it.painted("sheet-folder")
    });
    click("series/order", it.cx);
    let destination = std::path::PathBuf::from("E:/otra");
    it.cx
        .simulate_path_prompt_response(|_| Some(vec![destination.clone()]));
    it.wait("los episodios en la carpeta nueva", |_| {
        !store.added.lock().unwrap().is_empty()
    });
    assert!(
        store
            .added
            .lock()
            .unwrap()
            .iter()
            .all(|of| of.folder.as_ref() == Some(&destination))
    );
    it.stop();
}

/// CA-187.3: «Descargar temporada» añade los emitidos que faltan, sin preguntar.
#[gpui::test]
fn a_season_is_downloaded_with_one_button(cx: &mut TestAppContext) {
    let completed = application::Download {
        id: 1,
        imdb: "tt1".into(),
        title: SavedTitle {
            kind: TitleKind::Series,
            id: 1,
            name: "Serie de prueba".into(),
            poster: None,
        },
        episode: Some(application::DownloadedEpisode {
            season: 1,
            number: 1,
            name: String::new(),
        }),
        detail: None,
        year: None,
        size: Some(100),
        received: 100,
        folder: None,
        file: "episodio-1".into(),
        state: application::DownloadState::Done,
    };
    let (store, downloads) = download::fake::queue(vec![completed]);
    cx.update(|cx| cx.set_global(download::Downloads(downloads)));
    let mut it = series_sheet_with_future(cx, false, None, Some(3));
    it.next();
    *it.fakes.numbered.lock().unwrap() = true;
    let mut first_order = None;
    it.cx.update(|window, cx| {
        it.series.update(cx, |series, cx| {
            first_order = Some(series.repeat_season_order_for_test(window, cx));
        });
    });
    assert_eq!(first_order, Some(true));
    it.wait("la temporada", |_| !store.added.lock().unwrap().is_empty());
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    click("series/season-download", it.cx);
    it.wait("nada nuevo", |it| it.painted("season-nothing"));
    let added = store.added.lock().unwrap();
    assert_eq!(added.len(), 1);
    let episode = added[0].episode.as_ref().unwrap();
    assert_eq!((episode.season, episode.number), (1, 2));
    drop(added);
    it.stop();
}
