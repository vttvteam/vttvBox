use super::*;
use crate::input::actions::GoBack;
use crate::player::view::tests::{Call, FakePlayer, frame};
use crate::screens::library::LibrarySession;
use crate::theme;
use crate::torrent_panel;
use crate::widgets::button::button;
use application::{
    AddonStreams, Connection, MediaSource, PlaybackState, StreamsReport, TorrentEngine,
    TorrentError,
};
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Cuenta las veces que se arranca el motor: solo el consentimiento puede hacerlo (AD-34).
#[derive(Default)]
struct TestEngine(Arc<AtomicUsize>, bool);

/// Un torrent que además trae programas.
struct TestMedia;

impl MediaSource for TestMedia {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
    fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
        Ok(offset)
    }
    fn size(&self) -> Option<u64> {
        None
    }
    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
}

impl TorrentEngine for TestEngine {
    fn is_on(&self) -> bool {
        self.1
    }

    fn turn_on(&self) -> Result<(), TorrentError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn turn_off(&self) {}

    fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        if self.1 {
            return Ok(Box::new(TestMedia));
        }
        Err(TorrentError::Off)
    }
}

struct MoviePage {
    movie: Entity<MovieView>,
    consent_requested: bool,
    went_back: bool,
}

impl Render for MoviePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let movie = self.movie.read(cx);
        if let Some(playback) = movie.playback() {
            let torrents = movie.torrents.clone();
            return div().size_full().child(playback.clone()).child(torrents);
        }
        let torrents = movie.torrents.clone();
        let activate = input::clickable(
            button("activate", "Activar", theme::surface_2()),
            Spot::new("page/activate"),
            cx,
            |page, _, _, _| page.consent_requested = true,
        );
        input::root(
            div()
                .size_full()
                .flex()
                .flex_col()
                .on_action(cx.listener(|page, _: &GoBack, window, cx| {
                    if input::top_dialog(cx) == Some(torrent_panel::DIALOG) {
                        let torrents = page.movie.read(cx).torrents.clone();
                        torrents.update(cx, TorrentPanel::reject);
                    } else {
                        page.movie.update(cx, |movie, cx| movie.back(window, cx));
                    }
                }))
                .child(activate)
                .child(torrents)
                .child(div().flex_1().min_h_0().child(self.movie.clone())),
            cx,
        )
    }
}

fn movie_page(
    cx: &mut TestAppContext,
) -> (Entity<MoviePage>, &mut VisualTestContext, Arc<FakePlayer>) {
    movie_page_with(cx, TestEngine::default())
}

fn movie_page_with(
    cx: &mut TestAppContext,
    engine: TestEngine,
) -> (Entity<MoviePage>, &mut VisualTestContext, Arc<FakePlayer>) {
    movie_page_on(cx, Torrents::new(Arc::new(engine)))
}

fn movie_page_on(
    cx: &mut TestAppContext,
    torrents: Torrents,
) -> (Entity<MoviePage>, &mut VisualTestContext, Arc<FakePlayer>) {
    let player = Arc::new(FakePlayer::default());
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(crate::player::controls::bindings());
    });
    let (page, cx) = cx.add_window_view(|window, cx| {
        let watch = Watch::Movie(Title {
            original_language: None,
            id: 1,
            kind: domain::TitleKind::Movie,
            name: "Película de prueba".into(),
            year: Some(2026),
            synopsis: String::new(),
            poster: None,
        });
        let torrents = cx.new(|_| TorrentPanel::new(Ok(torrents)));
        let movie = cx.new(|cx| {
            MovieView::new(
                watch,
                Err("sin fuentes".into()),
                Ok(player.clone()),
                torrents,
                window,
                cx,
            )
        });
        cx.subscribe(&movie, |page: &mut MoviePage, _, _: &Back, _| {
            page.went_back = true
        })
        .detach();
        MoviePage {
            movie,
            consent_requested: false,
            went_back: false,
        }
    });
    (page, cx, player)
}

fn update_sources(page: &Entity<MoviePage>, state: StreamsState, cx: &mut VisualTestContext) {
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.streams = state;
        cx.notify();
    });
    cx.run_until_parked();
}

fn focus_is(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "foco esperado en {key}"));
}

fn click(key: &str, cx: &mut VisualTestContext) {
    let at = cx.update(|_, cx| input::center_for_test(key, cx));
    cx.simulate_click(at, Modifiers::default());
}

fn stream(source: StreamSource) -> Stream {
    Stream {
        addon: "Prueba".into(),
        name: "Fuente de prueba".into(),
        description: String::new(),
        size_bytes: None,
        file_name: None,
        binge_group: None,
        source,
        subtitles: vec![],
    }
}

fn http() -> Stream {
    stream(StreamSource::Url("http://127.0.0.1/prueba.mp4".into()))
}

fn report(addons: Vec<AddonStreams>) -> StreamsState {
    let report = StreamsReport {
        installed: addons.len(),
        addons,
        connection: Connection::Stable,
        mbps: None,
    };
    StreamsState::Ready(report.into())
}

fn ready(streams: Vec<Stream>) -> StreamsState {
    report(vec![AddonStreams {
        addon: "Prueba".into(),
        result: Ok(streams),
    }])
}

/// Sin addons no vuelve a llegar nada: el foco va a «Ir a Fuentes» y no a la X.
#[gpui::test]
fn without_addons_the_focus_goes_to_the_way_to_add_one(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    update_sources(&page, report(vec![]), cx);
    assert!(cx.debug_bounds("sources-empty").is_some());
    focus_is("sources/addons", cx);
}

/// CA-151.1 a CA-151.3: cada motivo tiene su pantalla y un botón con el foco.
#[gpui::test]
fn each_failed_search_says_why_and_offers_one_action(cx: &mut TestAppContext) {
    use crate::messages;
    let (page, cx, _) = movie_page(cx);
    for (message, retryable, screen, action) in [
        (messages::NO_KEY, false, "sources-no-key", "sources/key"),
        (messages::TMDB, false, "sources-rejected", "sources/key"),
        (messages::VAULT, false, "sources-vault", "sources/key"),
        (messages::OFFLINE, true, "sources-offline", "sources/retry"),
        (messages::SOURCES, true, "sources-failed", "sources/retry"),
        (messages::STORE, false, "sources-failed", "sources/close"),
        (
            messages::NO_IMDB,
            false,
            "sources-unrecognized",
            "sources/close",
        ),
    ] {
        let message = message.to_owned();
        // Como al descargar o desde la biblioteca: se abre, se busca y el fallo llega.
        let movie = page.read_with(cx, |page, _| page.movie.clone());
        movie.update(cx, MovieView::open_sources);
        cx.run_until_parked();
        update_sources(&page, StreamsState::Loading, cx);
        update_sources(&page, StreamsState::Failed { message, retryable }, cx);
        assert!(cx.debug_bounds(screen).is_some(), "{screen}");
        focus_is(action, cx);
        if action == "sources/close" {
            click("sources/dismiss", cx);
        } else {
            click("sources/close", cx);
        }
        page.read_with(cx, |page, cx| assert!(!page.movie.read(cx).sources_open));
    }
}

#[gpui::test]
fn loading_empty_and_failed_render_inside_the_modal(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    assert!(cx.debug_bounds("sources-loading").is_some());
    focus_is("sources/close", cx);
    click("page/activate", cx);
    page.read_with(cx, |page, cx| {
        assert!(!page.consent_requested);
        assert_eq!(page.movie.read(cx).torrents.read(cx).engine(), &Engine::Off);
    });
    update_sources(&page, ready(vec![]), cx);
    assert!(cx.debug_bounds("sources-unavailable").is_some());
    update_sources(
        &page,
        report(vec![AddonStreams {
            addon: "Prueba".into(),
            result: Err(StreamError::TimedOut),
        }]),
        cx,
    );
    // Un solo mensaje, sin recuadros por addon, y con Reintentar.
    assert!(cx.debug_bounds("sources-error").is_none());
    assert!(cx.debug_bounds("sources-silent").is_some());
    assert!(cx.debug_bounds("sources-unavailable").is_none());
    focus_is("sources/retry", cx);
    // Con una fuente de otro addon, el que falló no aparece.
    update_sources(
        &page,
        report(vec![
            AddonStreams {
                addon: "Caído".into(),
                result: Err(StreamError::Unavailable("estado HTTP 502".into())),
            },
            AddonStreams {
                addon: "Prueba".into(),
                result: Ok(vec![torrent_stream()]),
            },
        ]),
        cx,
    );
    assert!(cx.debug_bounds("sources-error").is_none());
    assert!(cx.debug_bounds("sources-silent").is_none());
    let mut seeded = torrent_stream();
    seeded.description = "👤 45".into();
    update_sources(&page, ready(vec![seeded]), cx);
    update_sources(&page, ready(vec![]), cx);
    click("sources/retry", cx);
    cx.run_until_parked();
    // La página de prueba no tiene servicio de fuentes: reintentar vuelve a pedirlas y lo dice.
    assert!(cx.debug_bounds("sources-failed").is_some());
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, cx);
}

#[gpui::test]
fn enter_while_loading_closes_without_requesting_consent(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    cx.simulate_keystrokes("enter");
    focus_is(sources::TRIGGER, cx);
    assert!(player.calls.lock().unwrap().is_empty());
    page.read_with(cx, |page, cx| {
        assert_eq!(page.movie.read(cx).torrents.read(cx).engine(), &Engine::Off);
    });
}

#[gpui::test]
fn arrows_enter_and_replay_use_the_player_and_escape_restores_the_trigger(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    click(sources::TRIGGER, cx);
    let mut declared = http();
    declared.size_bytes = Some(1000);
    declared.subtitles.push(Subtitle {
        url: "http://127.0.0.1/prueba.srt".into(),
        lang: "spa".into(),
    });
    update_sources(&page, ready(vec![http(), declared]), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-subtitles-0-0").is_none());
    assert!(cx.debug_bounds("source-subtitles-0-1").is_some());
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_some())
    });

    player.info.lock().unwrap().state = PlaybackState::Ended;
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.simulate_keystrokes("left right");
    let replay = cx.debug_bounds("player-pause").unwrap().center();
    cx.simulate_click(replay, Modifiers::default());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load, Call::Load]);
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Load, Call::Load, Call::Stop]
    );
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    cx.simulate_keystrokes("escape");
    focus_is(sources::TRIGGER, cx);
    click("movie/back", cx);
    page.read_with(cx, |page, _| assert!(page.went_back));
}

#[gpui::test]
fn clicking_torrent_requests_consent_and_escape_restores_the_row(cx: &mut TestAppContext) {
    let turned_on = Arc::new(AtomicUsize::new(0));
    let (page, cx, player) = movie_page_with(cx, TestEngine(turned_on.clone(), false));
    click(sources::TRIGGER, cx);
    update_sources(
        &page,
        ready(vec![stream(StreamSource::Torrent(TorrentFile {
            info_hash: "a".repeat(40),
            file_index: None,
            trackers: vec![],
        }))]),
        cx,
    );
    click("sources/row/0-0", cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    focus_is("torrents/reject", cx);
    assert!(cx.debug_bounds("sources-waiting").is_some());
    assert!(player.calls.lock().unwrap().is_empty());
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("sources-waiting").is_none());
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 0, "rechazado");
    click("sources/close", cx);
    focus_is(sources::TRIGGER, cx);
}

#[gpui::test]
fn activating_from_the_card_asks_for_the_consent(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![torrent_stream()]), cx);
    click("sources/row/0-0", cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    focus_is("sources/row/0-0", cx);
}

#[gpui::test]
fn reopening_sources_starts_the_list_at_the_top(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![http(); 30]), cx);
    let scroll = page.read_with(cx, |page, cx| page.movie.read(cx).streams_scroll.clone());
    let offset = point(px(0.), -scroll.max_offset().y);
    assert!(offset.y < px(0.));
    scroll.set_offset(offset);
    cx.simulate_keystrokes("escape");
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![http(); 30]), cx);
    page.read_with(cx, |page, cx| {
        assert_eq!(
            page.movie.read(cx).streams_scroll.offset(),
            point(px(0.), px(0.))
        );
    });
    focus_is("sources/row/0-0", cx);
}

/// Regresión: tras mover la lista y llegar más fuentes, se podía desplazar hasta un hueco vacío.
#[gpui::test]
fn the_list_cannot_be_scrolled_past_its_last_row(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![http(); 20]), cx);
    let list = cx.debug_bounds("sources-list").unwrap();
    // Los fotogramas que la lista pide al pintar: las pruebas no tienen bucle.
    let settle = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
            });
        }
        cx.run_until_parked();
    };
    let scroll = |pixels: f32, cx: &mut VisualTestContext| {
        cx.simulate_event(gpui::ScrollEvent {
            position: list.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(pixels))),
            ..Default::default()
        });
        settle(cx);
    };
    scroll(-200., cx);
    update_sources(&page, ready(vec![http(); 30]), cx);
    settle(cx);
    scroll(-20_000., cx);
    let last = cx.debug_bounds("source-0-29").unwrap();
    assert!(last.bottom() > list.top() && last.top() < list.bottom());
}

/// Fila que lleva el icono de la señalada.
fn lit(cx: &mut VisualTestContext) -> Option<usize> {
    let mark = cx.debug_bounds("sources-lit")?.center();
    (0..9).find(|n| {
        cx.debug_bounds(format!("source-0-{n}").leak())
            .is_some_and(|row| row.contains(&mark))
    })
}

/// CA-161.1 y CA-161.2: con teclado se señala la enfocada; con ratón, la propuesta aunque el foco
/// esté en los filtros.
#[gpui::test]
fn the_lit_row_is_the_one_enter_plays(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(copies(torrent_stream(), 3)), cx);
    focus_is("sources/row/0-0", cx);
    assert_eq!(lit(cx), Some(0));
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", cx);
    assert_eq!(lit(cx), Some(1));
    cx.simulate_keystrokes("up up");
    focus_is(sources::FILTERS, cx);
    assert_eq!(lit(cx), None, "Enter abriría los filtros");
    // El primer movimiento solo dice dónde estaba el ratón.
    for x in [1., 2.] {
        cx.simulate_mouse_move(point(px(x), px(1.)), None, Modifiers::default());
    }
    cx.run_until_parked();
    assert_eq!(lit(cx), Some(0));
}

/// CA-161.5: con el motor apagado se puede activar sin elegir ninguna fuente.
#[gpui::test]
fn the_engine_can_be_turned_on_above_the_table(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    let direct = stream(StreamSource::Url("http://127.0.0.1/a.mkv".into()));
    update_sources(&page, ready(vec![direct]), cx);
    assert!(cx.debug_bounds("sources-engine-off").is_none());
    update_sources(&page, ready(copies(torrent_stream(), 2)), cx);
    assert!(cx.debug_bounds("sources-engine-off").is_some());
    click("sources/engine", cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
}

/// CA-161.8: seis filas sin desplazar.
#[gpui::test]
fn six_rows_fit_at_1280_by_720(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.simulate_resize(gpui::size(px(1280.), px(720.)));
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(copies(torrent_stream(), 30)), cx);
    let list = cx.debug_bounds("sources-list").unwrap();
    for n in 0..6 {
        let row = cx.debug_bounds(format!("source-0-{n}").leak()).unwrap();
        assert!(
            row.top() >= list.top() && row.bottom() <= list.bottom(),
            "{n}: {row:?} {list:?}"
        );
    }
    // Queda lista por debajo: su borde se difumina.
    assert!(cx.debug_bounds("list-more").is_some());
    let panel = cx.debug_bounds("sources-panel").unwrap();
    assert_eq!(panel.size.width, px(520.));
    assert!(cx.debug_bounds("sources-lit").is_some());
}

/// Filas enteras con idioma, en el peor caso: pie del mando y aviso de que ninguna fuente lo
/// dice. `height` es el alto del panel, que en la aplicación ocupa toda la ventana.
fn rows_with_a_language(
    cx: &mut TestAppContext,
    (width, height, rem): (f32, f32, f32),
    engine_on: bool,
) -> usize {
    let engine = TestEngine(Default::default(), engine_on);
    let (page, cx, _) = movie_page_with(cx, engine);
    cx.simulate_resize(gpui::size(px(width), px(height)));
    cx.update(|window, _| window.set_rem_size(px(rem)));
    let television = rem > theme::BASE_REM;
    if television {
        let movie = page.read_with(cx, |page, _| page.movie.clone());
        movie.update(cx, |movie, cx| {
            movie.set_mode(application::DisplayMode::Television, cx);
        });
    }
    speaks(Some(Language::SpanishLatam), cx);
    if engine_on {
        let torrents = page.read_with(cx, |page, cx| page.movie.read(cx).torrents.clone());
        torrents.update(cx, |panel, cx| {
            panel.ask(cx);
            panel.accept(cx);
        });
        cx.run_until_parked();
    }
    // En una ventana tan baja el enlace puede quedar fuera: se abre sin él.
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, MovieView::open_sources);
    cx.run_until_parked();
    update_sources(&page, ready(copies(torrent_stream(), 9)), cx);
    // La tarjeta no pasa del 70 % del alto (CA-179.4); el panel de Televisión es entero.
    let panel = cx.debug_bounds("sources-panel").unwrap();
    let most = if television { 1. } else { 0.7 };
    assert!(panel.size.height <= px(height * most + 40.), "{panel:?}");
    assert!(cx.debug_bounds("sources-no-language").is_some());
    let list = cx.debug_bounds("sources-list").unwrap();
    (0..9)
        .filter_map(|n| cx.debug_bounds(format!("source-0-{n}").leak()))
        .filter(|row| row.top() >= list.top() && row.bottom() <= list.bottom())
        .count()
}

/// CA-64.3 y CA-179.6: tres filas en Televisión, con el motor apagado.
#[gpui::test]
fn three_sources_fit_on_television_with_a_language(cx: &mut TestAppContext) {
    let rows = rows_with_a_language(cx, (1920., 1080., 20.), false);
    assert!(rows >= 3, "{rows}");
}

#[gpui::test]
fn three_sources_fit_on_television_with_the_engine_on(cx: &mut TestAppContext) {
    let rows = rows_with_a_language(cx, (1920., 1080., 20.), true);
    assert!(rows >= 3, "{rows}");
}

/// CA-147.6 en la tarjeta, que no pasa del 70 % del alto (CA-179.4): con idioma, el aviso y el
/// pie del mando caben cuatro.
#[gpui::test]
fn five_sources_fit_on_desktop_with_a_language(cx: &mut TestAppContext) {
    let rows = rows_with_a_language(cx, (1280., 720., 16.), false);
    assert!(rows >= 4, "{rows}");
}

fn torrent_stream() -> Stream {
    stream(StreamSource::Torrent(TorrentFile {
        info_hash: "a".repeat(40),
        file_index: None,
        trackers: vec![],
    }))
}

#[gpui::test]
fn accepting_the_consent_starts_the_chosen_torrent(cx: &mut TestAppContext) {
    let turned_on = Arc::new(AtomicUsize::new(0));
    let (page, cx, _) = movie_page_with(cx, TestEngine(turned_on.clone(), false));
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![torrent_stream()]), cx);
    click("sources/row/0-0", cx);
    focus_is("torrents/reject", cx);
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_none())
    });
    // El doble del motor pasa a On al aceptar; abrir el archivo falla, pero la reproducción empieza.
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 0, "antes de aceptar");
    click("torrents/accept", cx);
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 1, "al aceptar");
    page.read_with(cx, |page, cx| {
        let movie = page.movie.read(cx);
        assert_eq!(movie.torrents.read(cx).engine(), &Engine::On);
        assert!(movie.playback().is_some());
        assert!(movie.waiting.is_none());
    });
    assert!(cx.debug_bounds("player-back").is_some());
}

#[gpui::test]
fn closing_the_panel_keeps_the_lookup_and_leaving_drops_it(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.streams = StreamsState::Loading;
        movie.lookup.push(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            this.update(cx, |movie, _| movie.streams = ready(vec![http()]))
                .ok();
        }));
    });
    cx.simulate_keystrokes("escape");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    movie.read_with(cx, |movie, _| {
        assert!(matches!(movie.streams, StreamsState::Ready(_)));
        assert!(!movie.sources_open);
    });
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    movie.update(cx, |movie, _| {
        movie.stop_search();
        assert!(movie.lookup.is_empty());
    });
}

#[gpui::test]
fn a_double_enter_on_a_source_starts_one_playback(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![http()]), cx);
    cx.simulate_keystrokes("enter enter");
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn gamepad_chooses_a_source_and_backs_out_of_the_player(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (page, cx, player) = movie_page(cx);
    let mut send = connect_for_test(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![http(), http()]), cx);
    focus_is("sources/row/0-0", cx);
    send(Pad::Down, cx);
    focus_is("sources/row/0-1", cx);
    send(Pad::Up, cx);
    send(Pad::Down, cx);
    send(Pad::Activate, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_some())
    });
    send(Pad::Back, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load, Call::Stop]);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    send(Pad::Back, cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, cx);
}

/// Ficha con `cast` personas y `more` recomendaciones.
pub(crate) fn sample_details(cast: usize, more: u64) -> domain::TitleDetails {
    let title = |id: u64| Title {
        original_language: None,
        id,
        kind: domain::TitleKind::Movie,
        name: format!("Recomendada {id}"),
        year: Some(2020),
        synopsis: "Sinopsis".into(),
        poster: None,
    };
    domain::TitleDetails {
        title: title(1),
        backdrop: None,
        genres: vec!["Drama".into()],
        runtime_minutes: Some(112),
        directors: vec!["Ana Directora".into()],
        cast: (0..cast)
            .map(|i| domain::CastMember {
                name: format!("Actor {i}"),
                character: None,
                portrait: None,
            })
            .collect(),
        recommendation_backdrops: Vec::new(),
        recommendations: (10..10 + more).map(title).collect(),
        season_count: None,
        seasons: Vec::new(),
    }
}

fn painted_section(selector: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(selector).is_some()
}

#[gpui::test]
fn optional_sections_are_painted_only_when_they_have_content(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    cx.run_until_parked();
    assert!(!painted_section("movie-cast", cx));
    assert!(!painted_section("movie-more", cx));

    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(2, 0));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(painted_section("movie-cast", cx));
    assert!(!painted_section("movie-more", cx));

    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(0, 2));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!painted_section("movie-cast", cx));
    assert!(painted_section("movie-more", cx));
}

#[gpui::test]
fn play_opens_the_sources_dialog_and_a_recommendation_asks_for_its_own_page(
    cx: &mut TestAppContext,
) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(1, 2));
        cx.notify();
    });
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = asked.clone();
    cx.update(|_, cx| {
        cx.subscribe(&movie, move |_, OpenTitle(title): &OpenTitle, _| {
            log.lock().unwrap().push(title.id);
        })
        .detach();
    });
    cx.run_until_parked();

    // Las filas van bajo la foto: con las flechas la página baja hasta ellas y vuelve.
    cx.simulate_keystrokes("down right enter");
    assert_eq!(*asked.lock().unwrap(), vec![11]);

    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    click(sources::TRIGGER, cx);
    assert!(movie.read_with(cx, |movie, _| movie.sources_open));
}

#[gpui::test]
fn on_television_a_long_synopsis_is_cut_and_read_more_shows_it_whole(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| movie.set_mode(DisplayMode::Television, cx));
    // Alta: entera, la sinopsis no saca «Leer menos» de la ventana.
    cx.simulate_resize(gpui::size(px(1920.), px(3000.)));
    cx.run_until_parked();
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| input::is_painted_for_test("sheet/synopsis-more", cx))
    };
    let height =
        |cx: &mut VisualTestContext| cx.debug_bounds("sheet-synopsis").unwrap().size.height;
    let set = |text: String, cx: &mut VisualTestContext| {
        let movie = page.read_with(cx, |page, _| page.movie.clone());
        movie.update(cx, |movie, cx| {
            let Watch::Movie(title) = &mut movie.watch else {
                unreachable!()
            };
            title.synopsis = text;
            cx.notify();
        });
        cx.run_until_parked();
    };

    set("Una sinopsis corta.".into(), cx);
    assert!(!painted(cx), "si cabe no hay «Leer más»");

    set("palabra ".repeat(200), cx);
    assert!(painted(cx));
    let cut = height(cx);
    // La última línea va dentro de la caja de la sinopsis, con «Leer más» a su lado (CA-16.10).
    assert!(cx.debug_bounds("sheet-synopsis-tail").is_some());
    click("sheet/synopsis-more", cx);
    cx.run_until_parked();
    assert!(height(cx) > cut, "entera");
    click("sheet/synopsis-more", cx);
    cx.run_until_parked();
    assert_eq!(height(cx), cut);

    // CA-16.9: los saltos de línea de la sinopsis no la pasan de cuatro líneas.
    set("palabra\n\n".repeat(200), cx);
    assert_eq!(height(cx), cut);
}

#[path = "movie_view_lookup_tests.rs"]
mod lookup;

#[path = "movie_view_check_tests.rs"]
mod check;

#[path = "movie_view_group_tests.rs"]
mod group;

/// Proveedor de una ficha con tantas personas y con recomendaciones de esas portadas.
struct Sheet(usize, &'static [&'static str]);

impl application::MetadataProvider for Sheet {
    fn list(&self, _: domain::TitleKind) -> Result<Vec<Title>, application::MetadataError> {
        Ok(vec![])
    }
    fn poster(&self, url: &str) -> Result<Vec<u8>, application::MetadataError> {
        Err(match url {
            "no-existe" => application::MetadataError::NotFound,
            _ => application::MetadataError::Unavailable("prueba".into()),
        })
    }
    fn imdb_id(
        &self,
        _: domain::TitleKind,
        _: u64,
    ) -> Result<Option<String>, application::MetadataError> {
        Ok(Some("tt0000001".into()))
    }
    fn details(
        &self,
        _: domain::TitleKind,
        _: u64,
    ) -> Result<domain::TitleDetails, application::MetadataError> {
        let mut details = sample_details(self.0, self.1.len() as u64);
        for (title, poster) in details.recommendations.iter_mut().zip(self.1) {
            title.poster = Some((*poster).into());
        }
        Ok(details)
    }
    fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, application::MetadataError> {
        Ok(vec![])
    }
}

/// Dónde empieza cada parte de la ficha.
fn tops<const N: usize>(selectors: [&'static str; N], cx: &mut VisualTestContext) -> [f32; N] {
    selectors.map(|selector| f32::from(cx.debug_bounds(selector).expect(selector).top()))
}

/// CA-54.5: los bloques ocupan lo mismo que el contenido, se conozca o no la sinopsis al abrir y
/// sean cuales sean el alto de la ventana y lo largo del texto.
#[gpui::test]
fn nothing_moves_when_the_sheet_arrives(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let long = "palabra ".repeat(200);
    let medium = "palabra ".repeat(25);
    let cases = [
        // La primera se abre conociendo la sinopsis; con la vacía, el sitio queda reservado.
        (long.as_str(), long.as_str()),
        (medium.as_str(), medium.as_str()),
        ("", long.as_str()),
        ("", "Corta."),
        ("", ""),
    ];
    for (known, arrived) in cases {
        for height in [500., 1000.] {
            cx.simulate_resize(gpui::size(px(1280.), px(height)));
            let catalog = BrowseCatalog::new(Arc::new(Sheet(6, &["portada"])));
            movie.update(cx, |movie, cx| {
                movie.detail = Detail::new();
                let Watch::Movie(title) = &mut movie.watch else {
                    unreachable!()
                };
                title.synopsis = known.into();
                movie.load_details(catalog, cx);
                cx.notify();
            });
            for _ in 0..2 {
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
            assert!(cx.debug_bounds("skeleton").is_some());
            let before = tops(["sheet-title", "sheet-actions", "related-loading"], cx);

            cx.run_until_parked();
            movie.update(cx, |movie, cx| {
                let mut details = sample_details(6, 1);
                details.title.synopsis = arrived.into();
                if arrived.is_empty() {
                    details.directors.clear();
                }
                movie.set_details_for_test(details);
                cx.notify();
            });
            cx.run_until_parked();
            assert!(cx.debug_bounds("skeleton").is_none());
            let after = tops(["sheet-title", "sheet-actions", "movie-more"], cx);
            for (before, after) in before.iter().zip(after) {
                let sizes = (known.len(), arrived.len(), height);
                assert!(
                    (before - after).abs() < 1.,
                    "{sizes:?}: {before} -> {after}"
                );
            }
        }
    }
}

/// CA-47.2: la que no existe sale de la fila; con un fallo pasajero el título se queda.
#[gpui::test]
fn a_related_title_whose_cover_does_not_exist_leaves_the_row(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let catalog = BrowseCatalog::new(Arc::new(Sheet(0, &["no-existe", "portada"])));
    movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
    cx.run_until_parked();
    let shown = movie.read_with(cx, |movie, _| {
        let details = movie.detail.details().unwrap();
        details
            .recommendations
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(shown, [11]);

    // Con el foco en otro de la fila, se queda en él.
    movie.update(cx, |movie, cx| {
        let mut details = sample_details(0, 3);
        for title in &mut details.recommendations {
            title.poster = Some(title.id.to_string());
        }
        movie.set_details_for_test(details);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| input::focus_for_test("movie/more/11", window, cx));
    movie.update(cx, |movie, cx| {
        let gone = application::MetadataError::NotFound;
        movie.detail.picture_failed("10".into(), &gone);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| input::is_painted_for_test("movie/more/10", cx)));
    focus_is("movie/more/11", cx);
}

#[gpui::test]
fn a_sheet_without_recommendations_has_no_empty_row(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let catalog = BrowseCatalog::new(Arc::new(Sheet(1, &[])));
    movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
    cx.run_until_parked();
    assert!(painted_section("movie-cast", cx));
    assert!(!painted_section("movie-more", cx));
}

/// Sesión de un perfil con idioma de audio (HU-64); se lee al abrir las fuentes.
fn speaks(language: Option<Language>, cx: &mut VisualTestContext) {
    prefers(
        domain::Preferences {
            audio: language.map(domain::AudioPreference::Language),
            subtitles: None,
            ..Default::default()
        },
        cx,
    );
}

fn prefers(preferences: domain::Preferences, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        cx.set_global(ActiveLibrary(Some(LibrarySession {
            profile: domain::ProfileId(1),
            preferences,
            service: Err("sin listas".into()),
            collections: Err("sin colecciones".into()),
            catalog: None,
            settings: None,
        })));
    });
}

fn seeded(description: &str) -> Stream {
    let mut stream = torrent_stream();
    stream.description = description.into();
    // Cada descripción es un torrent distinto: los iguales se unen.
    if let StreamSource::Torrent(file) = &mut stream.source {
        let hash = |sum: u128, byte| sum.wrapping_mul(131).wrapping_add(u128::from(byte));
        file.info_hash = format!("{:040x}", description.bytes().fold(0, hash));
    }
    stream
}

/// `count` fuentes iguales en todo menos en su archivo: las del mismo se unen.
fn copies(stream: Stream, count: u32) -> Vec<Stream> {
    (0..count)
        .map(|index| {
            let mut copy = stream.clone();
            if let StreamSource::Torrent(file) = &mut copy.source {
                file.file_index = Some(index);
            }
            copy
        })
        .collect()
}

/// La primera tiene más semillas y es en inglés; la segunda, en latino.
fn two_languages() -> Vec<Stream> {
    vec![seeded("👤 90 English"), seeded("👤 5 Latino")]
}

fn addons(first: Vec<Stream>, second: Vec<Stream>) -> StreamsState {
    report(
        [first, second]
            .into_iter()
            .map(|streams| AddonStreams {
                addon: "Prueba".into(),
                result: Ok(streams),
            })
            .collect(),
    )
}

#[track_caller]
fn above(first: &'static str, second: &'static str, cx: &mut VisualTestContext) {
    let top = |selector, cx: &mut VisualTestContext| cx.debug_bounds(selector).unwrap().top();
    assert!(
        top(first, cx) < top(second, cx),
        "{first} va antes que {second}"
    );
}

/// Los idiomas de la lista son `wanted`; ninguno son todas.
#[track_caller]
fn chosen(page: &Entity<MoviePage>, wanted: &[Language], cx: &mut VisualTestContext) {
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.read_with(cx, |movie, cx| {
        assert_eq!(movie.shown_tab(cx).languages(), wanted)
    });
}

/// Abre los filtros, pulsa `keys` y aplica.
fn pick(keys: &[&str], cx: &mut VisualTestContext) {
    click(sources::FILTERS, cx);
    for key in keys {
        click(key, cx);
        focus_is(key, cx);
    }
    click(APPLY, cx);
    focus_is(sources::FILTERS, cx);
}

const APPLY: &str = "sources/filters/apply";
const LATINO_TAB: &str = "sources/tab/es-419";
const ALL_TAB: &str = "sources/tab/all";
const ENGLISH_TAB: &str = "sources/tab/en";

#[gpui::test]
fn choosing_languages_keeps_the_focus_and_the_list_returns_to_the_top(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    let strip = cx
        .debug_bounds("sources-filters-open")
        .expect("desde la carga");

    let mut streams = two_languages();
    streams.extend(copies(seeded("👤 1"), 20));
    update_sources(&page, addons(streams.clone(), vec![]), cx);
    assert_eq!(cx.debug_bounds("sources-filters-open").unwrap(), strip);
    chosen(&page, &[Language::SpanishLatam], cx);
    // La de latino y, debajo, las que no lo dicen; la de inglés no.
    above("source-0-1", "sources-unknown", cx);
    above("sources-unknown", "source-0-2", cx);
    assert!(cx.debug_bounds("source-0-0").is_none());
    focus_is("sources/row/0-1", cx);

    // Arriba lleva a los filtros y abajo, a la primera fila.
    cx.simulate_keystrokes("up");
    focus_is(sources::FILTERS, cx);
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", cx);

    // Con el teclado: se marca otro sin quitar el primero; nada cambia hasta «Aplicar».
    let scroll = page.read_with(cx, |page, cx| page.movie.read(cx).streams_scroll.clone());
    scroll.set_offset(point(px(0.), px(-200.)));
    cx.update(|window, cx| input::focus_for_test(sources::FILTERS, window, cx));
    cx.simulate_keystrokes("enter");
    focus_is(sources::PROFILE, cx);
    above(ALL_TAB, ENGLISH_TAB, cx);
    cx.simulate_keystrokes("down down enter");
    focus_is(ENGLISH_TAB, cx);
    chosen(&page, &[Language::SpanishLatam], cx);
    assert_eq!(scroll.offset(), point(px(0.), px(-200.)));
    cx.update(|window, cx| input::focus_for_test(APPLY, window, cx));
    cx.simulate_keystrokes("enter");
    focus_is(sources::FILTERS, cx);
    chosen(&page, &[Language::SpanishLatam, Language::English], cx);
    assert_eq!(scroll.offset(), point(px(0.), px(0.)));
    above("source-0-0", "source-0-1", cx);
    above("source-0-1", "sources-unknown", cx);

    // Esc descarta lo marcado sin aplicar (CA-156.5).
    click(sources::FILTERS, cx);
    click(ENGLISH_TAB, cx);
    cx.simulate_keystrokes("escape");
    focus_is(sources::FILTERS, cx);
    chosen(&page, &[Language::SpanishLatam, Language::English], cx);

    // Quitar los dos deja todas, y «Todos» quita los que haya.
    pick(&[LATINO_TAB, ENGLISH_TAB], cx);
    chosen(&page, &[], cx);
    pick(&[ENGLISH_TAB, ALL_TAB], cx);
    chosen(&page, &[], cx);
    assert!(cx.debug_bounds("sources-unknown").is_none());
    assert!(player.calls.lock().unwrap().is_empty());

    // Otro addon trae un idioma nuevo con los idiomas a la vista: va al final sin mover los
    // demás ni el foco.
    click(sources::FILTERS, cx);
    let places = [LATINO_TAB, ALL_TAB, ENGLISH_TAB].map(|key| cx.debug_bounds(key).unwrap().top());
    let french = vec![seeded("👤 500 French"), seeded("👤 400 French")];
    update_sources(&page, addons(streams.clone(), french.clone()), cx);
    focus_is(sources::PROFILE, cx);
    assert_eq!(
        [LATINO_TAB, ALL_TAB, ENGLISH_TAB].map(|key| cx.debug_bounds(key).unwrap().top()),
        places
    );
    above(LATINO_TAB, "sources/tab/fr", cx);
    // Con más de tres, los demás están en la lista entera (CA-156.3).
    assert!(cx.debug_bounds("sources-all-languages").is_none());
    let mut more = french;
    more.push(seeded("👤 3 German"));
    update_sources(&page, addons(streams, more), cx);
    assert!(cx.debug_bounds("sources/tab/de").is_none());
    click("sources/filters/languages", cx);
    focus_is(ALL_TAB, cx);
    above(ENGLISH_TAB, "sources/tab/fr", cx);
    above("sources/tab/fr", "sources/tab/de", cx);
    click("sources/languages-done", cx);
    focus_is("sources/filters/languages", cx);
    cx.simulate_keystrokes("escape");
    focus_is(sources::FILTERS, cx);
    above("source-1-0", "source-0-0", cx);

    // Mirar los idiomas sin cambiarlos no mueve la lista.
    scroll.set_offset(point(px(0.), px(-100.)));
    pick(&[ALL_TAB], cx);
    assert_eq!(scroll.offset(), point(px(0.), px(-100.)));
}

#[gpui::test]
fn languages_chosen_while_loading_keep_the_focus_when_sources_arrive(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishSpain), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    pick(&[ALL_TAB], cx);
    update_sources(&page, ready(two_languages()), cx);
    focus_is(sources::FILTERS, cx);
    above("source-0-0", "source-0-1", cx);
}

/// Una lista larga solo pinta lo que se ve y algo más, y se recorre entera (AD-110).
#[gpui::test]
fn a_long_list_paints_only_what_is_near_the_view(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(copies(seeded("👤 1"), 300)), cx);
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            (0..300)
                .filter(|n| input::is_painted_for_test(&sources::row_key((0, *n)), cx))
                .collect::<Vec<_>>()
        })
    };
    let first = painted(cx);
    assert!(first.len() < 40 && first[0] == 0, "{first:?}");
    // El foco baja fila a fila más allá de lo pintado al abrir.
    for _ in 0..60 {
        cx.simulate_keystrokes("down");
    }
    focus_is("sources/row/0-60", cx);
    // Con la rueda lejos, la enfocada sigue ahí y se pinta lo que se ve.
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let scroll = movie.read_with(cx, |movie, _| movie.streams_scroll.clone());
    let end = -scroll.max_offset().y;
    scroll.set_offset(point(px(0.), end));
    movie.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let last = painted(cx);
    assert!(
        last.contains(&299) && last.contains(&60) && last.len() < 40,
        "{last:?}"
    );
    focus_is("sources/row/0-60", cx);
}

#[gpui::test]
fn without_a_language_all_is_chosen_and_the_order_is_the_classic(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(None, cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    chosen(&page, &[], cx);
    assert!(cx.debug_bounds("sources-no-language").is_none());
    above("source-0-0", "source-0-1", cx);
    focus_is("sources/row/0-0", cx);
    // La fila sí dice lo que declara la fuente (CA-64.4).
    assert!(cx.debug_bounds("source-audio-0-1").is_some());
    click(sources::FILTERS, cx);
    above(ALL_TAB, ENGLISH_TAB, cx);
}

/// AD-111: no hay un «Español» aparte; una fuente que solo dice eso ofrece las dos variantes, y un
/// perfil que lo tenía empieza con las dos marcadas.
#[gpui::test]
fn plain_spanish_is_offered_as_its_two_variants(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::Spanish), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![seeded("👤 9 🇪🇸"), seeded("English")]), cx);
    chosen(&page, &Language::SPANISH_VARIANTS, cx);
    click(sources::FILTERS, cx);
    assert!(cx.debug_bounds(LATINO_TAB).is_some());
    assert!(cx.debug_bounds("sources/tab/es-ES").is_some());
    assert!(cx.debug_bounds("sources/tab/es").is_none());
}

/// CA-66.1: las variantes del español van antes que idiomas con más fuentes.
#[gpui::test]
fn the_other_spanish_goes_before_languages_with_more_sources(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let streams = ["English", "English", "Castellano", "Latino"].map(seeded);
    update_sources(&page, addons(streams.to_vec(), vec![]), cx);
    click(sources::FILTERS, cx);
    // De izquierda a derecha y de arriba abajo.
    let place = |key: &'static str, cx: &mut VisualTestContext| {
        let tile = cx.debug_bounds(key).unwrap();
        (tile.top(), tile.left())
    };
    let places = [ALL_TAB, LATINO_TAB, "sources/tab/es-ES", ENGLISH_TAB].map(|key| place(key, cx));
    assert!(places.is_sorted(), "{places:?}");
}

/// CA-66.4: la del perfil sale aunque no haya ninguna, y lo dice cuando ya respondieron todos
/// sin mover la fila que se mira.
#[gpui::test]
fn the_profile_tab_shows_with_nothing_and_says_so_once_all_answered(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| movie.unanswered = vec![1]);
    let english = vec![
        seeded("👤 9 English"),
        seeded("👤 2 Sub Latino"),
        seeded("👤 1"),
    ];
    update_sources(&page, addons(english.clone(), vec![]), cx);
    chosen(&page, &[Language::SpanishLatam], cx);
    assert!(cx.debug_bounds("sources-no-language").is_none());
    assert!(cx.debug_bounds("source-0-0").is_none(), "en inglés");
    assert!(cx.debug_bounds("source-audio-0-1").is_none(), "subtítulos");
    let top = cx.debug_bounds("sources-panel").unwrap().top();
    assert!(cx.debug_bounds("sources-more").unwrap().bottom() <= top + px(100.));
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-2", cx);
    let row = cx.debug_bounds("source-0-2").unwrap();

    movie.update(cx, |movie, _| movie.unanswered.clear());
    update_sources(&page, addons(english, vec![]), cx);
    assert!(cx.debug_bounds("sources-more").is_none());
    above("sources-no-language", "source-0-2", cx);
    above("sources-unknown", "source-0-2", cx);
    // Arriba del todo no hay desplazamiento que compense: la
    // enfocada se mueve como mucho una fila.
    let moved = row.top() - cx.debug_bounds("source-0-2").unwrap().top();
    assert!(moved >= px(0.) && moved <= row.size.height, "{moved:?}");
    focus_is("sources/row/0-2", cx);
}

/// CA-66.6: la pestaña se recuerda por perfil, también si el título no la trae.
#[gpui::test]
fn the_chosen_tab_is_remembered_for_each_profile(cx: &mut TestAppContext) {
    let store = Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
    let profiles = application::ManageProfiles::new(store.clone());
    let ids = ["Ana", "Luis"].map(|name| profiles.create(name).unwrap().id);
    let (page, cx, _) = movie_page(cx);
    let open = |profile, streams, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            cx.set_global(ActiveLibrary(Some(LibrarySession {
                profile,
                preferences: domain::Preferences {
                    audio: Some(domain::AudioPreference::Language(Language::SpanishLatam)),
                    subtitles: None,
                    ..Default::default()
                },
                service: Err("sin listas".into()),
                collections: Err("sin colecciones".into()),
                catalog: None,
                settings: Some(application::ManageSettings::new(store.clone())),
            })));
        });
        click(sources::TRIGGER, cx);
        update_sources(&page, ready(streams), cx);
    };
    open(ids[0], two_languages(), cx);
    pick(&[LATINO_TAB, ENGLISH_TAB], cx);
    cx.simulate_keystrokes("escape");
    open(ids[0], two_languages(), cx);
    chosen(&page, &[Language::English], cx);
    focus_is("sources/row/0-0", cx);
    cx.simulate_keystrokes("escape");
    open(ids[1], two_languages(), cx);
    chosen(&page, &[Language::SpanishLatam], cx);
    cx.simulate_keystrokes("escape");
    open(ids[0], vec![seeded("👤 1 Latino")], cx);
    chosen(&page, &[Language::English], cx);
}

/// CA-147.2: con todo lo que puede decir una fila, en Televisión a 1600 × 900 y 125 % cada dato
/// queda en su columna. La letra de las pruebas es más ancha que la real.
fn the_fullest_row_fits(cx: &mut TestAppContext, engine_on: bool) {
    let engine = TestEngine(Default::default(), engine_on);
    let (page, cx, _) = movie_page_with(cx, engine);
    cx.simulate_resize(gpui::size(px(1266.), px(682.)));
    cx.update(|window, _| window.set_rem_size(px(20.)));
    speaks(Some(Language::SpanishLatam), cx);
    if engine_on {
        let torrents = page.read_with(cx, |page, cx| page.movie.read(cx).torrents.clone());
        torrents.update(cx, |panel, cx| {
            panel.ask(cx);
            panel.accept(cx);
        });
        cx.run_until_parked();
    }
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, MovieView::open_sources);
    cx.run_until_parked();
    movie.update(cx, |movie, _| {
        movie.title_language = Some(Language::English)
    });
    // «Multi audio» deja además el botón de comprobar.
    let mut full = seeded("👤 886 💾 8.8 GB Multi Audio Latino");
    full.addon = "Un addon de nombre larguísimo que no cabe en la fila".into();
    full.subtitles.push(Subtitle {
        url: "http://127.0.0.1/prueba.srt".into(),
        lang: "spa".into(),
    });
    update_sources(&page, ready(copies(full, 2)), cx);
    let row = cx.debug_bounds("source-0-1").unwrap();
    assert_eq!(cx.debug_bounds("sources/check/0-1").is_some(), engine_on);
    let audio = cx.debug_bounds("source-audio-0-1").unwrap();
    let subtitles = cx.debug_bounds("source-subtitles-0-1").unwrap();
    assert!(audio.right() <= subtitles.left(), "{audio:?} {subtitles:?}");
    assert!(subtitles.right() <= row.right(), "{subtitles:?} {row:?}");
    // La línea de datos de la enfocada se trunca y no ensancha la fila.
    let line = cx.debug_bounds("sources-detail").unwrap();
    assert!(line.right() <= row.right(), "{line:?} {row:?}");
}

#[gpui::test]
fn the_fullest_row_fits_on_television_with_the_engine_off(cx: &mut TestAppContext) {
    the_fullest_row_fits(cx, false);
}

#[gpui::test]
fn the_fullest_row_fits_on_television_with_the_engine_on(cx: &mut TestAppContext) {
    the_fullest_row_fits(cx, true);
}

fn audio_track(id: u32, lang: &str, selected: bool) -> application::Track {
    application::Track {
        id,
        lang: Some(lang.into()),
        title: None,
        selected,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    }
}

/// El reproductor ya lee las pistas del medio que se le dio.
fn playing(player: &FakePlayer, tracks: Vec<application::Track>, cx: &mut VisualTestContext) {
    {
        let mut info = player.info.lock().unwrap();
        info.state = PlaybackState::Playing;
        info.audio_tracks = tracks;
    }
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
}

fn play_first(page: &Entity<MoviePage>, language: Option<Language>, cx: &mut VisualTestContext) {
    speaks(language, cx);
    click(sources::TRIGGER, cx);
    update_sources(page, ready(vec![http()]), cx);
    cx.simulate_keystrokes("enter");
}

#[gpui::test]
fn the_profile_audio_is_asked_before_loading_and_not_changed_afterwards(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    play_first(&page, Some(Language::SpanishLatam), cx);
    // Se prefirió antes de cargar.
    assert_eq!(
        *player.preferred.lock().unwrap(),
        [(Some(Language::SpanishLatam), 0)]
    );
    // La pista la elige el reproductor al abrir el medio (CA-66.9): la pantalla no la cambia,
    // aunque suene otra, ni avisa, porque el medio trae el idioma.
    let tracks = vec![audio_track(1, "eng", true), audio_track(2, "es-419", false)];
    playing(&player, tracks, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    assert!(cx.debug_bounds("player-notice").is_none());
}

#[gpui::test]
fn a_source_without_the_language_says_so_without_stopping(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    play_first(&page, Some(Language::English), cx);
    playing(&player, vec![audio_track(1, "spa", true)], cx);
    assert!(cx.debug_bounds("player-notice").is_some());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(7));
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-notice").is_none());
}

/// Reproduce con un perfil en inglés una fuente con audio `lang` y abre el panel de pistas.
fn tracks_of<'a>(
    cx: &'a mut TestAppContext,
    from_library: bool,
    lang: &str,
) -> (
    Entity<MoviePage>,
    &'a mut VisualTestContext,
    Arc<FakePlayer>,
) {
    let (page, cx, player) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| movie.from_library = from_library);
    play_first(&page, Some(Language::English), cx);
    playing(&player, vec![audio_track(1, lang, true)], cx);
    let view = movie.read_with(cx, |movie, _| movie.playback().unwrap().clone());
    frame(&view, &player, cx);
    cx.simulate_keystrokes("t down enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-tracks-panel").is_some());
    (page, cx, player)
}

/// CA-64.7: la última acción del panel de pistas vuelve a la lista sin salir del título.
fn choose_another_returns_to_the_list(cx: &mut TestAppContext, from_library: bool) {
    let (page, cx, player) = tracks_of(cx, from_library, "spa");
    let back = cx.debug_bounds("menu-back").unwrap();
    let title = cx.debug_bounds("menu-title").unwrap();
    let source = cx.debug_bounds("player-other-source").unwrap();
    assert!(back.right() <= title.left());
    assert!(source.top() > title.bottom());
    click("player/tracks/other", cx);
    cx.run_until_parked();
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    assert!(movie.read_with(cx, |movie, _| movie.playing.is_none() && movie.sources_open));
    assert!(cx.debug_bounds("sources-panel").is_some());
    assert!(player.calls.lock().unwrap().contains(&Call::Stop));
    assert!(!page.read_with(cx, |page, _| page.went_back));
    focus_is("sources/row/0-0", cx);
}

#[gpui::test]
fn a_source_without_the_language_offers_another_one(cx: &mut TestAppContext) {
    choose_another_returns_to_the_list(cx, false);
}

#[gpui::test]
fn choosing_another_source_from_the_library_stays_in_the_title(cx: &mut TestAppContext) {
    choose_another_returns_to_the_list(cx, true);
}

#[gpui::test]
fn a_source_with_the_language_does_not_offer_another(cx: &mut TestAppContext) {
    let (_, cx, _) = tracks_of(cx, false, "eng");
    assert!(cx.debug_bounds("player-other-source").is_none());
}

/// CA-63.1: la pantalla de apertura lleva el año de una película o la temporada y el episodio.
#[gpui::test]
fn the_opening_screen_names_the_year_or_the_episode(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        let cover = movie.cover();
        assert_eq!(cover.title.as_ref(), "Película de prueba");
        assert_eq!(cover.detail.as_deref(), Some("2026"));
        assert!(!cover.episode && cover.art.is_none());
        let episode = Episode {
            season: 1,
            number: 2,
            name: String::new(),
            runtime_minutes: None,
            thumbnail: None,
            aired: true,
        };
        movie.watch = Watch::Episode(movie.watch.title().clone(), episode);
        let cover = movie.cover();
        assert_eq!(cover.detail.as_deref(), Some("Temporada 1 · Episodio 2"));
        assert!(cover.episode);
    });
}

#[gpui::test]
fn a_profile_without_a_language_clears_the_shared_player_preference(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    play_first(&page, Some(Language::SpanishSpain), cx);
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    cx.simulate_keystrokes("escape");
    play_first(&page, None, cx);
    let preferred: Vec<_> = player
        .preferred
        .lock()
        .unwrap()
        .iter()
        .map(|&(language, _)| language)
        .collect();
    assert_eq!(preferred, [Some(Language::SpanishSpain), None]);
    playing(&player, vec![audio_track(1, "eng", true)], cx);
    assert!(cx.debug_bounds("player-notice").is_none());
}

/// Lo que prefiere un perfil no pasa al siguiente, que comparte el reproductor.
#[gpui::test]
fn the_subtitles_of_a_profile_do_not_pass_to_the_next_one(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    let spanish = domain::Preferences {
        audio: Some(domain::AudioPreference::Language(Language::SpanishLatam)),
        subtitles: Some(Language::SpanishLatam),
        ..Default::default()
    };
    let subtitle = || audio_track(7, "spa", false);
    let chosen = |player: &FakePlayer| {
        let calls = player.calls.lock().unwrap();
        calls
            .iter()
            .filter(|call| matches!(call, Call::Subtitle(_)))
            .count()
    };
    let play = |preferences, page: &Entity<MoviePage>, cx: &mut VisualTestContext| {
        prefers(preferences, cx);
        click(sources::TRIGGER, cx);
        update_sources(page, ready(vec![http()]), cx);
        cx.simulate_keystrokes("enter");
        player.info.lock().unwrap().subtitle_tracks = vec![subtitle()];
        playing(&player, vec![audio_track(1, "spa", true)], cx);
    };
    play(spanish, &page, cx);
    assert_eq!(chosen(&player), 1);
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    cx.simulate_keystrokes("escape");
    play(Default::default(), &page, cx);
    assert_eq!(chosen(&player), 1);
    assert_eq!(player.preferred.lock().unwrap().last().unwrap().0, None);
}

/// HU-75: la fuente con la que se vio sale primera y enfocada, también si llega después que otras,
/// y otra pasa a serlo al verla.
#[gpui::test]
fn the_last_source_used_comes_first_and_focused(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let profile = application::ProfileStore::insert(&store, "Ana").unwrap().id;
    let progress = ManageProgress::new(Arc::new(store));
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.track_progress(Some((progress.clone(), profile)))
    });
    let named = |name: &str| Stream {
        name: name.into(),
        ..http()
    };
    let list = || vec![named("Una"), named("Dos"), named("Tres")];
    let saved = || {
        let entries = progress.continue_watching(profile).unwrap();
        entries.first().and_then(|entry| entry.source.clone())
    };

    click(sources::TRIGGER, cx);
    update_sources(&page, ready(list()), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-last-0-2").is_none());
    cx.simulate_keystrokes("down down enter");
    assert_eq!(saved(), None, "todavía no se ha visto nada");
    {
        let mut info = player.info.lock().unwrap();
        info.state = PlaybackState::Playing;
        info.position_secs = Some(30.);
        info.duration_secs = Some(100.);
    }
    cx.executor().advance_clock(Duration::from_secs(6));
    cx.run_until_parked();
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    assert!(saved().unwrap().contains("Tres"));
    // Al volver del reproductor nada cambia de sitio.
    above("source-0-0", "source-0-2", cx);

    cx.simulate_keystrokes("escape");
    click(sources::TRIGGER, cx);
    update_sources(&page, addons(vec![named("Una")], vec![]), cx);
    focus_is("sources/row/0-0", cx);
    update_sources(&page, addons(vec![named("Una")], vec![named("Tres")]), cx);
    focus_is("sources/row/1-0", cx);
    above("source-1-0", "source-0-0", cx);
    assert!(cx.debug_bounds("source-last-1-0").is_some());
    assert!(cx.debug_bounds("source-last-0-0").is_none());
}

/// CA-159.4: el pie dice qué puede ser un español sin precisar, solo al estar en su fila y salvo
/// que ya diga que es la última usada.
#[gpui::test]
fn the_footer_explains_a_plain_spanish(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let list = vec![seeded("👤 9 Latino"), seeded("👤 8 Spanish")];
    update_sources(&page, ready(list.clone()), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-vague-0-0").is_none());
    // Entre las dos, el título de su grupo.
    cx.simulate_keystrokes("down");
    focus_is("sources/group/spanish", cx);
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", cx);
    let note = cx.debug_bounds("source-vague-0-1").unwrap();
    let footer = cx.debug_bounds("sources-detail").unwrap();
    assert!(note.bottom() <= footer.bottom() && note.right() <= footer.right());

    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let mut plain = list[1].clone();
    if let StreamSource::Torrent(file) = &mut plain.source {
        file.info_hash = "b".repeat(40);
    }
    // Al abrir se vuelve a leer cuál fue la última: se fija después. Sin la propuesta anterior,
    // que se quedaría con el foco.
    cx.simulate_keystrokes("escape");
    click(sources::TRIGGER, cx);
    movie.update(cx, |movie, _| {
        movie.revealed = None;
        movie.last_source = ReadSource::new((0, 0), &plain)
            .fingerprint()
            .map(sources::Remembered::Last);
    });
    update_sources(&page, ready(vec![list[0].clone(), plain]), cx);
    focus_is("sources/row/0-1", cx);
    assert!(cx.debug_bounds("source-last-0-1").is_some());
    assert!(cx.debug_bounds("source-vague-0-1").is_none());
}

/// Con un idioma elegido, la última usada sube aunque no diga el suyo; sin semillas se marca, pero
/// no sube; y si es de otro idioma no sale.
#[gpui::test]
fn the_last_source_used_respects_the_languages_and_the_dead_torrents(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    for (last, marked, first) in [
        ("👤 5 Sin decir", true, "source-0-1"),
        // Sin semillas no se propone: lo dice el pie al estar en ella (AD-200).
        ("👤 0 Sin decir", false, "source-0-0"),
        ("👤 5 English", false, "source-0-0"),
    ] {
        let another = last.ends_with("English");
        let mut last = seeded(last);
        if let StreamSource::Torrent(file) = &mut last.source {
            file.info_hash = "b".repeat(40);
        }
        movie.update(cx, |movie, _| {
            movie.last_source = ReadSource::new((0, 0), &last)
                .fingerprint()
                .map(sources::Remembered::Last);
        });
        update_sources(&page, ready(vec![seeded("👤 9 Latino"), last]), cx);
        assert_eq!(cx.debug_bounds("source-last-0-1").is_some(), marked);
        let other = if first == "source-0-0" {
            "source-0-1"
        } else {
            "source-0-0"
        };
        if marked {
            above(first, other, cx);
        } else if another {
            assert!(cx.debug_bounds(other).is_none());
        }
    }
    // Sola arriba, no cuenta como una del idioma: se sigue diciendo que no hay ninguna.
    let mut last = seeded("👤 5 Sin decir");
    last.name = "Otra".into();
    movie.update(cx, |movie, _| {
        movie.last_source = ReadSource::new((0, 0), &last)
            .fingerprint()
            .map(sources::Remembered::Last);
    });
    update_sources(&page, ready(vec![last]), cx);
    let row = cx.debug_bounds("source-0-0").unwrap();
    let notice = cx.debug_bounds("sources-no-language").unwrap();
    assert!(row.bottom() <= notice.top(), "{row:?} {notice:?}");
}

/// El siguiente episodio, sin fuente propia, propone la del mismo torrent que el anterior; con
/// fuente propia manda la suya, y con dos archivos posibles no se propone ninguno.
#[gpui::test]
fn the_next_episode_offers_the_same_pack(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let profile = application::ProfileStore::insert(&store, "Ana").unwrap().id;
    let progress = ManageProgress::new(Arc::new(store));
    let file = |hash: &str, index, text: &str| {
        let mut stream = seeded(text);
        if let StreamSource::Torrent(file) = &mut stream.source {
            file.info_hash = hash.repeat(40);
            file.file_index = Some(index);
        }
        stream
    };
    let print = |stream: &Stream| ReadSource::new((0, 0), stream).fingerprint();
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.track_progress(Some((progress.clone(), profile)));
        movie.came_from(print(&file("b", 3, "")));
    });
    let other = file("a", 0, "👤 90 Otra");
    let pack = file("b", 4, "👤 5 Paquete");
    let list = || ready(vec![other.clone(), pack.clone()]);

    click(sources::TRIGGER, cx);
    update_sources(&page, list(), cx);
    focus_is("sources/row/0-1", cx);
    above("source-0-1", "source-0-0", cx);
    assert!(cx.debug_bounds("source-last-0-1").is_some());

    // Otro addon ofrece el mismo archivo: sigue siendo uno solo.
    let twice = addons(vec![other.clone(), pack.clone()], vec![pack.clone()]);
    update_sources(&page, twice, cx);
    assert!(cx.debug_bounds("source-last-0-1").is_some());
    let unclear = vec![other.clone(), pack.clone(), file("b", 5, "👤 4 Extra")];
    update_sources(&page, ready(unclear), cx);
    assert!(cx.debug_bounds("source-last-0-1").is_none());
    above("source-0-0", "source-0-1", cx);
    let dead = vec![other.clone(), file("b", 4, "👤 0 Paquete")];
    update_sources(&page, ready(dead), cx);
    above("source-0-0", "source-0-1", cx);

    let title = movie.read_with(cx, |movie, _| movie.watch.title().into());
    let entry = ProgressEntry {
        title,
        season: None,
        episode: None,
        position_secs: 30.,
        duration_secs: Some(100.),
        updated_at_ms: 1,
        watched: false,
        source: print(&other),
    };
    progress.save(profile, &entry).unwrap();
    cx.simulate_keystrokes("escape");
    click(sources::TRIGGER, cx);
    movie.update(cx, |movie, _| movie.revealed = None);
    update_sources(&page, list(), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-last-0-0").is_some());
    assert!(cx.debug_bounds("source-last-0-1").is_none());
}

/// CA-156.2 y CA-155.1: se marcan varias calidades; lo menor de 720 comparte una y lo que no
/// dice la suya tiene la propia.
#[gpui::test]
fn several_qualities_can_be_chosen(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    let found = ["👤 9 1080p", "👤 8 480p", "👤 7 360p", "👤 6"].map(seeded);
    update_sources(&page, ready(found.into()), cx);
    click(sources::FILTERS, cx);
    let painted = |lines, cx: &mut VisualTestContext| {
        cx.debug_bounds(sources::quality_key(lines).leak())
            .is_some()
    };
    assert!(painted(1080, cx) && painted(480, cx) && painted(0, cx));
    assert!(!painted(360, cx));
    focus_is(&sources::quality_key(1080), cx);
    let quality = |lines| -> &'static str { sources::quality_key(lines).leak() };
    click(quality(480), cx);
    // Hasta aplicar, la lista sigue entera.
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("source-0-0").is_some());
    pick(&[quality(480)], cx);
    assert!(cx.debug_bounds("source-0-0").is_none());
    assert!(cx.debug_bounds("source-0-1").is_some());
    assert!(cx.debug_bounds("source-0-2").is_some());
    assert!(cx.debug_bounds("source-0-3").is_none());
    pick(&[quality(0)], cx);
    assert!(cx.debug_bounds("source-0-3").is_some());
    assert!(cx.debug_bounds("source-0-0").is_none());
}

/// CA-156.4: por semillas o por tamaño en los dos sentidos, con lo que no lo dice al final.
#[gpui::test]
fn sources_can_be_ordered_by_seeds_or_size(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    let found = [
        "👤 5 💾 9 GB",
        "👤 90 💾 1 GB",
        "👤 40 💾 4 GB",
        "Sin datos",
    ];
    update_sources(&page, ready(found.map(seeded).into()), cx);
    // De arriba abajo; la primera es la propuesta.
    let order = |cx: &mut VisualTestContext| {
        let mut rows: Vec<_> = (0..4)
            .map(|n| {
                let row = cx.debug_bounds(format!("source-0-{n}").leak()).unwrap();
                (row.top(), n)
            })
            .collect();
        rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows.into_iter().map(|(_, n)| n).collect::<Vec<_>>()
    };
    let classic = order(cx);
    pick(&["sources/filters/order/seeds"], cx);
    assert_eq!(order(cx), [1, 2, 0, 3]);
    click(sources::FILTERS, cx);
    click(sources::order_key(sources::Order::FewestSeeds), cx);
    click(APPLY, cx);
    assert_eq!(order(cx), [0, 2, 1, 3]);
    pick(&["sources/filters/order/size"], cx);
    assert_eq!(order(cx), [0, 2, 1, 3]);
    click(sources::FILTERS, cx);
    click(sources::order_key(sources::Order::Smallest), cx);
    click(APPLY, cx);
    assert_eq!(order(cx), [1, 2, 0, 3]);
    pick(&[sources::order_key(sources::Order::Default)], cx);
    assert_eq!(order(cx), classic);
}

/// CA-156.6, CA-156.7 y AD-208: quitar los filtros o ver todas no borra los idiomas guardados.
#[gpui::test]
fn removing_the_filters_keeps_the_saved_languages(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    pick(&[ENGLISH_TAB], cx);
    let both = [Language::SpanishLatam, Language::English];
    let saved = |cx: &mut VisualTestContext| cx.update(|_, cx| ActiveLibrary::source_prefs(cx).tab);
    let before = saved(cx);
    chosen(&page, &both, cx);
    pick(&["sources/filters/clear"], cx);
    chosen(&page, &[], cx);
    assert_eq!(saved(cx), before);

    // Solo hay de inglés y se pide latino: se dice y se ofrece ver todas.
    update_sources(&page, ready(vec![seeded("👤 9 English")]), cx);
    pick(&[LATINO_TAB], cx);
    assert!(cx.debug_bounds("sources-nothing-matches").is_some());
    assert!(cx.debug_bounds("source-0-0").is_none());
    let before = saved(cx);
    click("sources/filters/show-all", cx);
    assert!(cx.debug_bounds("source-0-0").is_some());
    chosen(&page, &[], cx);
    assert_eq!(saved(cx), before);
}

/// En Escritorio las opciones caben a la altura de la maqueta y el ancho mínimo.
#[gpui::test]
fn the_filter_panel_never_runs_under_its_footer(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.simulate_resize(gpui::size(px(960.), px(853.)));
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let streams = [
        "👤 9 2160p Latino",
        "👤 8 1080p Castellano",
        "👤 7 720p English",
        "👤 6 480p French",
        "👤 5 Latino",
    ];
    update_sources(&page, ready(streams.map(seeded).into()), cx);
    // En el sitio de la insignia va el texto, no una raya.
    let none = cx
        .debug_bounds("source-no-quality-0-4")
        .expect("sin calidad");
    assert!(none.size.width > px(48.), "{none:?}");
    click(sources::FILTERS, cx);
    let fits = |last: &'static str, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let options = cx.debug_bounds("sources-filter-options").expect("opciones");
        let last = cx.debug_bounds(last).expect("última opción");
        let apply = cx.debug_bounds("sources-apply").expect("aplicar");
        let totals = cx.debug_bounds("sources-totals").expect("contadores");
        assert!(last.bottom() <= options.bottom(), "{last:?} {options:?}");
        assert!(options.bottom() <= apply.top() && apply.bottom() <= totals.top());
        assert!(cx.debug_bounds("sources-panel").unwrap().bottom() < px(853.));
    };
    fits(sources::order_key(sources::Order::Default), cx);
    click("sources/filters/order/size", cx);
    fits(sources::order_key(sources::Order::Smallest), cx);

    cx.simulate_resize(gpui::size(px(960.), px(600.)));
    cx.run_until_parked();
    let options = cx.debug_bounds("sources-filter-options").unwrap();
    for key in [
        "sources/filters/quality/2160",
        "sources/filters/quality/1080",
        "sources/filters/quality/720",
        "sources/filters/quality/480",
        "sources/filters/quality/0",
        sources::PROFILE,
        ALL_TAB,
        LATINO_TAB,
        "sources/tab/es-ES",
        ENGLISH_TAB,
        sources::ALL_LANGUAGES,
        "sources/filters/order/default",
        "sources/filters/order/seeds",
        "sources/filters/order/size",
        sources::order_key(sources::Order::Largest),
        sources::order_key(sources::Order::Smallest),
    ] {
        cx.update(|window, cx| {
            input::refocus(key, cx);
            window.refresh();
        });
        cx.run_until_parked();
        focus_is(key, cx);
        let bounds = cx.update(|_, cx| input::bounds_for_test(key, cx));
        assert!(
            options.left() <= bounds.left()
                && bounds.right() <= options.right()
                && options.top() <= bounds.top()
                && bounds.bottom() <= options.bottom(),
            "{key}: {bounds:?} fuera de {options:?}"
        );
    }
    assert!(options.bottom() <= cx.debug_bounds("sources-apply").unwrap().top());
    assert!(cx.debug_bounds("sources-panel").unwrap().bottom() < px(600.));
}

/// Con muchos idiomas, el mando lleva cada fila a la vista y permite elegir al final.
#[gpui::test]
fn television_filter_focus_scrolls_to_the_end(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.simulate_resize(gpui::size(px(960.), px(1000.)));
    cx.update(|window, _| window.set_rem_size(px(20.)));
    speaks(Some(Language::SpanishLatam), cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.set_mode(DisplayMode::Television, cx);
    });
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    click(sources::FILTERS, cx);
    movie.update(cx, |movie, cx| {
        let draft = movie.filtering.as_mut().unwrap();
        draft.tab = SourceTab::Languages(Language::MORE_AUDIO_CHOICES[..20].to_vec());
        draft.order = sources::Order::Largest;
        cx.notify();
    });
    cx.run_until_parked();
    // La leyenda del mando aparece con la primera tecla y ocupa parte del panel.
    cx.simulate_keystrokes("down up");
    let options = cx.debug_bounds("sources-filter-options").expect("opciones");
    let apply = cx.debug_bounds("sources-apply").expect("aplicar");
    let totals = cx.debug_bounds("sources-totals").expect("contadores");
    assert!(options.bottom() <= apply.top() && apply.bottom() <= totals.top());
    assert!(totals.bottom() < px(1000.), "{totals:?}");
    assert!(cx.debug_bounds("list-more").is_some());

    let visible = |key: &str, cx: &mut VisualTestContext| {
        let bounds = cx.update(|_, cx| input::bounds_for_test(key, cx));
        assert!(
            options.top() <= bounds.top()
                && bounds.bottom() <= options.bottom()
                && options.left() <= bounds.left()
                && bounds.right() <= options.right(),
            "{key}: {bounds:?} fuera de {options:?}"
        );
        assert_eq!(cx.debug_bounds("sources-apply"), Some(apply), "{key}");
        assert_eq!(cx.debug_bounds("sources-totals"), Some(totals));
    };
    let largest = sources::order_key(sources::Order::Largest);
    let smallest = sources::order_key(sources::Order::Smallest);
    let mut opened_languages = false;
    let mut reached_end = false;
    for _ in 0..18 {
        cx.simulate_keystrokes("down");
        let at = cx.update(|window, cx| input::focused(window, cx)).unwrap();
        visible(&at, cx);
        if at == sources::ALL_LANGUAGES {
            cx.simulate_keystrokes("enter");
            assert!(movie.read_with(cx, |movie, _| {
                movie.filtering.as_ref().unwrap().all_languages
            }));
            cx.simulate_keystrokes("escape");
            focus_is(sources::ALL_LANGUAGES, cx);
            visible(sources::ALL_LANGUAGES, cx);
            opened_languages = true;
        }
        if at == largest || at == smallest {
            if at == largest {
                cx.simulate_keystrokes("right");
            }
            reached_end = true;
            break;
        }
    }
    assert!(
        opened_languages,
        "el foco no pasó por «Ver todos los idiomas»"
    );
    assert!(reached_end, "el foco no llegó al último renglón del orden");
    focus_is(smallest, cx);
    visible(smallest, cx);
    assert!(cx.debug_bounds("list-more").is_none());
    cx.simulate_keystrokes("enter");
    assert_eq!(
        movie.read_with(cx, |movie, _| movie.filtering.as_ref().unwrap().order),
        sources::Order::Smallest
    );
}

#[gpui::test]
fn filter_footer_counts_sources_that_answered(cx: &mut TestAppContext) {
    use checks::{Checks, Link, LinkKey};

    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    let streams = ["👤 9", "👤 8", "👤 7"].map(seeded);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.checks =
            Checks::for_test(streams.iter().map(|stream| stream.source.clone()).collect());
        for (stream, result) in streams.iter().zip([
            Link::Silent,
            Link::Testing { again: false },
            Link::Testing { again: false },
        ]) {
            movie
                .checks
                .links
                .insert(LinkKey::from(&stream.source), result);
        }
    });
    update_sources(&page, ready(streams.into()), cx);
    click(sources::FILTERS, cx);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let assert_progress = |expected: &str, cx: &mut VisualTestContext| {
        let (nodes, _) = cx.update(|window, _| input::accessible_for_test(window));
        assert!(cx.debug_bounds("sources-progress").is_some());
        assert!(nodes.iter().any(|node| node == expected), "{nodes:?}");
    };
    assert_progress("Status Respondieron: 0 de 1", cx);
    movie.update(cx, |movie, cx| {
        movie.checks.links.insert(
            LinkKey::from(&seeded("👤 8").source),
            Link::Alive(Duration::from_millis(50)),
        );
        movie.streams.forget();
        cx.notify();
    });
    cx.run_until_parked();
    assert_progress("Status Respondieron: 1 de 1", cx);
}

fn dubbed(description: &str) -> Stream {
    let mut stream = http();
    stream.description = description.into();
    stream.source = StreamSource::Url(format!("http://127.0.0.1/{}.mp4", description.len()));
    stream
}

/// Reproduce la primera de `streams` con el perfil en inglés y abre el menú Audio.
fn audio_menu(
    cx: &mut TestAppContext,
    streams: Vec<Stream>,
) -> (
    Entity<MoviePage>,
    Entity<PlayerView>,
    &mut VisualTestContext,
    Arc<FakePlayer>,
) {
    audio_menu_with_track(cx, streams, Language::English, audio_track(1, "eng", true))
}

fn audio_menu_with_track(
    cx: &mut TestAppContext,
    streams: Vec<Stream>,
    language: Language,
    track: application::Track,
) -> (
    Entity<MoviePage>,
    Entity<PlayerView>,
    &mut VisualTestContext,
    Arc<FakePlayer>,
) {
    let (page, cx, player) = movie_page(cx);
    speaks(Some(language), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(streams), cx);
    cx.simulate_keystrokes("enter");
    playing(&player, vec![track], cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let view = movie.read_with(cx, |movie, _| movie.playback().unwrap().clone());
    frame(&view, &player, cx);
    cx.simulate_keystrokes("t down enter");
    cx.run_until_parked();
    player.calls.lock().unwrap().clear();
    (page, view, cx, player)
}

fn versions() -> Vec<Stream> {
    vec![
        dubbed("1080p English"),
        dubbed("1080p Audio Latino"),
        dubbed("720p Audio Castellano."),
    ]
}

fn painted(key: &str, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| input::is_painted_for_test(key, cx))
}

/// CA-190.1: las pistas del archivo y, debajo, los idiomas que solo están en otras fuentes.
#[gpui::test]
fn the_audio_menu_lists_the_tracks_and_then_other_sources(cx: &mut TestAppContext) {
    let (_, view, cx, _) = audio_menu(cx, versions());
    let dubs = view.read_with(cx, |view, _| {
        (0..)
            .map_while(|i| view.dub(i).map(|d| (d.language, d.quality.clone())))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        dubs,
        [
            (Language::SpanishLatam, Some("1080p".to_owned())),
            (Language::SpanishSpain, Some("720p".to_owned())),
        ]
    );
    let top = |key: &str, cx: &mut VisualTestContext| {
        cx.update(|_, cx| input::center_for_test(key, cx)).y
    };
    let (track, first) = (top("player/audio/1", cx), top("player/dub/0", cx));
    assert!(track < first && first < top("player/dub/1", cx));
}

/// CA-190.2: la otra fuente se carga donde iba, con su aviso y sin la pantalla de apertura.
#[gpui::test]
fn choosing_a_dub_loads_that_source_at_the_same_minute(cx: &mut TestAppContext) {
    let (_, view, cx, player) = audio_menu(cx, versions());
    click("player/dub/0", cx);
    cx.run_until_parked();
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::LoadAt("http://127.0.0.1/18.mp4".into(), 20.)]
    );
    assert_eq!(
        player.preferred.lock().unwrap().last().unwrap().0,
        Some(Language::SpanishLatam)
    );
    assert!(cx.debug_bounds("player-changing").is_some());
    assert!(cx.debug_bounds("player-tracks-panel").is_none());
    assert!(!view.read_with(cx, |view, _| view.loading()));
    let id = player.info.lock().unwrap().load_id;
    let tick = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    };
    {
        let mut info = player.info.lock().unwrap();
        info.load_id = id - 1;
        info.state = PlaybackState::Ended;
    }
    tick(cx);
    assert!(cx.debug_bounds("player-changing").is_some());
    {
        let mut info = player.info.lock().unwrap();
        info.load_id = id;
        info.position_secs = Some(0.);
    }
    playing(&player, vec![audio_track(1, "es-419", true)], cx);
    assert!(cx.debug_bounds("player-changing").is_some());
    {
        let mut info = player.info.lock().unwrap();
        info.position_secs = Some(20.);
        info.buffering = Some(30);
    }
    tick(cx);
    assert!(cx.debug_bounds("player-changing").is_some());
    player.info.lock().unwrap().buffering = None;
    tick(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.info.position_secs),
        Some(20.)
    );
    assert!(cx.debug_bounds("player-changing").is_none());
    assert!(!view.read_with(cx, |view, _| view.loading()));
}

/// CA-190.3: si no responde, vuelve la anterior en el mismo minuto y lo dice.
#[gpui::test]
fn a_dub_that_fails_goes_back_to_the_previous_source(cx: &mut TestAppContext) {
    let (page, view, cx, player) = audio_menu(cx, versions());
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    view.update(cx, |view, _| view.manual_audio = Some(2));
    let before = movie.read_with(cx, |movie, _| movie.current.clone());
    click("player/dub/0", cx);
    cx.run_until_parked();
    player.calls.lock().unwrap().clear();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(30));
    cx.run_until_parked();
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::LoadAt("http://127.0.0.1/13.mp4".into(), 20.)]
    );
    assert!(movie.read_with(cx, |movie, _| movie.current == before));
    assert!(cx.debug_bounds("player-notice").is_none());
    assert!(cx.debug_bounds("player-changing").is_some());
    player.info.lock().unwrap().position_secs = Some(20.);
    playing(
        &player,
        vec![audio_track(1, "eng", true), audio_track(2, "fre", false)],
        cx,
    );
    assert!(player.calls.lock().unwrap().contains(&Call::Audio(2)));
    assert!(cx.debug_bounds("player-changing").is_some());
    assert!(cx.debug_bounds("player-notice").is_none());
    playing(
        &player,
        vec![audio_track(1, "eng", false), audio_track(2, "fre", true)],
        cx,
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.info.position_secs),
        Some(20.)
    );
    assert!(cx.debug_bounds("player-notice").is_some());
    assert!(cx.debug_bounds("player-changing").is_none());
    assert!(!view.read_with(cx, |view, _| view.failed()));
}

/// CA-190.2: un torrent con el motor apagado pide antes el consentimiento y no corta lo que se ve.
#[gpui::test]
fn a_torrent_dub_asks_for_consent_and_rejecting_keeps_playing(cx: &mut TestAppContext) {
    let torrent = seeded("1080p Audio Latino 👤 5");
    let (page, _, cx, player) = audio_menu(cx, vec![dubbed("1080p English"), torrent]);
    click("player/dub/0", cx);
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    assert!(player.calls.lock().unwrap().is_empty());
    let torrents = page.read_with(cx, |page, cx| page.movie.read(cx).torrents.clone());
    torrents.update(cx, TorrentPanel::reject);
    cx.run_until_parked();
    assert!(player.calls.lock().unwrap().is_empty());
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_some() && !page.went_back);
    });
}

/// CA-190.4: sin otras fuentes, solo las pistas.
#[gpui::test]
fn without_other_sources_the_audio_menu_shows_only_the_tracks(cx: &mut TestAppContext) {
    let (_, _, cx, _) = audio_menu(cx, vec![dubbed("1080p English")]);
    assert!(painted("player/audio/1", cx));
    assert!(!painted("player/dub/0", cx));
}

#[gpui::test]
fn unlabelled_audio_takes_the_single_declared_language_and_hides_the_duplicate(
    cx: &mut TestAppContext,
) {
    let mut track = audio_track(1, "es-419", true);
    track.lang = None;
    let (_, view, cx, _) = audio_menu_with_track(
        cx,
        vec![dubbed("1080p Audio Latino"), dubbed("720p Audio Latino")],
        Language::SpanishLatam,
        track,
    );
    assert!(view.read_with(cx, |view, _| view.source_language
        == Some(Language::SpanishLatam)));
    assert!(painted("player/audio/1", cx));
    assert!(!painted("player/dub/0", cx));
}

#[gpui::test]
fn a_second_selection_cannot_replace_a_change_awaiting_consent(cx: &mut TestAppContext) {
    let (page, view, cx, player) = audio_menu(
        cx,
        vec![
            dubbed("1080p English"),
            seeded("1080p Audio Latino 👤 5"),
            dubbed("720p Audio Castellano."),
        ],
    );
    let (latino, castellano) = view.read_with(cx, |view, _| {
        let index = |language| {
            (0..)
                .map_while(|i| view.dub(i))
                .position(|dub| dub.language == language)
                .unwrap()
        };
        (index(Language::SpanishLatam), index(Language::SpanishSpain))
    });
    click(&format!("player/dub/{latino}"), cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    cx.update(|window, cx| movie.update(cx, |movie, cx| movie.change_dub(castellano, window, cx)));
    assert!(player.calls.lock().unwrap().is_empty());
    movie.read_with(cx, |movie, _| {
        assert_eq!(
            movie.change.as_ref().unwrap().language,
            Some(Language::SpanishLatam)
        );
    });
    cx.update(|window, cx| movie.update(cx, |movie, cx| movie.stop(window, cx)));
    assert!(movie.read_with(cx, |movie, _| movie.waiting.is_none()));
}

#[gpui::test]
fn the_return_can_time_out_without_claiming_success(cx: &mut TestAppContext) {
    let (_, view, cx, _) = audio_menu(cx, versions());
    click("player/dub/0", cx);
    view.update(cx, |view, cx| {
        view.source_ready(Err("no se pudo abrir".into()), cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-changing").is_some());
    assert!(cx.debug_bounds("player-notice").is_none());
    cx.executor().advance_clock(Duration::from_secs(30));
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.failed()));
    assert!(cx.debug_bounds("player-notice").is_none());
    assert!(painted("player/failed/other", cx));
}

#[gpui::test]
fn leaving_during_a_change_saves_the_previous_source_and_position(cx: &mut TestAppContext) {
    use crate::player::progress::PlaybackProgress;
    let (page, view, cx, player) = audio_menu(cx, versions());
    let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let profile = application::ProfileStore::insert(&store, "Ana").unwrap().id;
    let progress = ManageProgress::new(Arc::new(store));
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let (title, source) = movie.read_with(cx, |movie, _| {
        (
            movie.watch.title().into(),
            movie
                .current
                .as_ref()
                .and_then(|stream| ReadSource::new((0, 0), stream).fingerprint()),
        )
    });
    assert!(source.is_some());
    view.update(cx, |view, cx| {
        view.track_progress(
            PlaybackProgress::new(
                (progress.clone(), profile),
                title,
                None,
                (None, source.clone()),
                cx.background_executor().now(),
            ),
            cx,
        )
    });
    click("player/dub/0", cx);
    player.info.lock().unwrap().position_secs = Some(0.);
    playing(&player, vec![audio_track(1, "es-419", true)], cx);
    cx.update(|window, cx| movie.update(cx, |movie, cx| movie.stop(window, cx)));
    let entries = progress.continue_watching(profile).unwrap();
    assert_eq!(entries[0].source, source);
    assert_eq!(entries[0].position_secs, 20.);
    assert!(!entries[0].watched);
}
