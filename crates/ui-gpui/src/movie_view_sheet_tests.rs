//! La ficha que busca sola y propone (HU-175).

use super::*;
use crate::movie_view::ficha::START;

/// Abre la ficha como la abre el catálogo: busca sin panel.
fn sheet<'a>(cx: &'a mut TestAppContext, addons: &[(u64, Option<usize>)]) -> Lookup<'a> {
    let torrents = Torrents::new(Arc::new(TestEngine::default()));
    let mut it = fake_page(cx, addons, Default::default(), None, torrents);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, MovieView::search);
    it.cx.run_until_parked();
    it.checked();
    it
}

fn no_dialog(it: &mut Lookup) {
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
}

fn revealed(it: &mut Lookup) -> bool {
    !it.painted("badge-ghost") && !it.painted("movie-searching")
}

fn face(it: &mut Lookup) -> Bounds<Pixels> {
    it.cx.debug_bounds("face-Reproducir").expect("Reproducir")
}

/// CA-175.1 y CA-175.2: lo pulsado mientras busca se reproduce al revelarse, una sola vez, y el
/// botón no cambia de tamaño.
#[gpui::test]
fn what_is_pressed_while_searching_plays_once_when_revealed(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(0)), (10, Some(1))]);
    no_dialog(&mut it);
    it.advance(1);
    assert_eq!(it.asked(), ["0"]);
    assert!(it.painted("movie-searching"));
    // Mientras busca ya solo se ve el anillo centrado, sin texto.
    assert!(it.painted("badge-ghost") && it.painted("sheet-ring"));
    let before = face(&mut it);
    let ring = it.cx.debug_bounds("sheet-ring").expect("anillo al buscar");
    let off = ring.center() - before.center();
    assert!(off.x.abs() < px(1.) && off.y.abs() < px(1.), "{off:?}");
    click(START, it.cx);
    it.cx.run_until_parked();
    // La flecha tiene el foco y una tecla mantenida no la activa.
    focus_is("movie/back", it.cx);
    it.cx.simulate_keystrokes("enter");
    assert_eq!(it.loads(), 0);
    no_dialog(&mut it);
    assert!(it.painted("sheet-wait") && it.painted("sheet-ring") && it.painted("badge-ghost"));
    assert!(!it.painted("face-Reproducir"));
    let status = it.cx.debug_bounds("sheet-wait").expect("fase");
    let off = status.center().y - before.center().y;
    assert!(off.abs() < px(1.), "en el sitio del botón: {off:?}");
    it.advance(20);
    assert_eq!(it.loads(), 1);
}

/// CA-184.2 y CA-184.3: cada fase con su texto, sin «N de M» ni porcentajes; la línea de
/// debajo a los 5 s y las salidas a los 10 y a los 20 s.
#[gpui::test]
fn the_wait_says_each_phase_and_how_to_leave(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, StreamsState::Loading);
    click(START, cx);
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    let said = |cx: &mut VisualTestContext, text: &str| {
        cx.run_until_parked();
        cx.update(|window, _| {
            window.refresh();
        });
        cx.run_until_parked();
        let (nodes, _) = cx.update(|window, _| input::accessible_for_test(window));
        assert!(
            nodes.iter().any(|node| node.ends_with(text)),
            "{text}: {nodes:?}"
        );
        assert!(
            !nodes
                .iter()
                .any(|node| node.contains('%') || node.contains(" de "))
        );
    };
    let note = |cx: &mut VisualTestContext| movie.read_with(cx, |movie, cx| movie.wait_text(cx));
    let advance = |cx: &mut VisualTestContext, secs| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(secs));
        cx.run_until_parked();
    };
    said(cx, "Buscando fuentes…");
    assert_eq!(note(cx), None);
    movie.update(cx, |movie, cx| {
        movie.streams = ready(vec![http()]);
        movie.unanswered = Vec::new();
        movie.search_live = false;
        cx.notify();
    });
    said(cx, "Comprobando fuentes…");
    advance(cx, 4);
    assert_eq!(note(cx), None);
    advance(cx, 1);
    assert_eq!(note(cx).as_deref(), Some("Ya respondió 1 fuente"));
    assert!(cx.debug_bounds("sheet-wait-note").is_some());
    assert!(cx.debug_bounds("sheet-exit").is_none());
    advance(cx, 5);
    assert_eq!(note(cx).as_deref(), Some("Ya respondió 1 fuente"));
    assert!(cx.debug_bounds("sheet-exit-back").is_some());
    assert!(cx.debug_bounds("sheet-exit-key").is_some());
    assert!(cx.debug_bounds("face-Elegir otra fuente").is_none());
    advance(cx, 10);
    let back = cx.debug_bounds("sheet-exit-back").expect("volver");
    let other = cx.debug_bounds("face-Elegir otra fuente").expect("otra");
    assert!((back.center().y - other.center().y).abs() < px(1.));
    assert_eq!(other.left() - back.right(), px(16.));
    assert_eq!(other.size.height, px(36.));
}

/// CA-184.2 y CA-184.4: con la fuente ya elegida se pasa a «Conectando», y la ficha sigue
/// delante del reproductor hasta el primer fotograma.
#[gpui::test]
fn a_chosen_source_goes_to_connecting_and_the_sheet_stays_until_the_first_frame(
    cx: &mut TestAppContext,
) {
    let mut it = sheet(cx, &[(1, Some(1))]);
    it.advance(1);
    click(START, it.cx);
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 1);
    it.cx.simulate_accessibility_activation();
    it.cx.update(|window, _| window.refresh());
    it.cx.run_until_parked();
    let (nodes, _) = it.cx.update(|window, _| input::accessible_for_test(window));
    assert!(
        nodes.iter().any(|node| node.ends_with("Conectando")),
        "{nodes:?}"
    );
    assert!(it.painted("player-sheet") && it.painted("sheet-ring"));
    assert!(!it.painted("player-loading"));
    focus_is("movie/back", it.cx);
    let view = it.view();
    {
        let mut info = it.player.info.lock().unwrap();
        info.state = application::PlaybackState::Playing;
        info.loaded_at = Some(it.cx.executor().now());
    }
    crate::player::view::tests::frame(&view, &it.player, it.cx);
    (it.cx.executor()).advance_clock(std::time::Duration::from_millis(121));
    it.cx.run_until_parked();
    assert!(!it.painted("player-sheet") && !it.painted("player-loading"));
    // CA-190.5: sin la ficha, el teclado es del reproductor.
    (it.cx.executor()).advance_clock(std::time::Duration::from_secs(1));
    it.cx.run_until_parked();
    it.cx.simulate_keystrokes("space");
    let calls = it.player.calls.lock().unwrap();
    let paused = crate::player::view::tests::Call::Pause(true);
    assert!(calls.contains(&paused), "{calls:?}");
    drop(calls);
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    focus_is(START, it.cx);
}

/// CA-184.1: mientras ningún addon responde se está buscando, no comprobando.
#[gpui::test]
fn with_no_answer_yet_the_wait_says_searching(cx: &mut TestAppContext) {
    let it = sheet(cx, &[(30, Some(1))]);
    click(START, it.cx);
    it.cx.run_until_parked();
    it.cx.simulate_accessibility_activation();
    it.cx.update(|window, _| window.refresh());
    it.cx.run_until_parked();
    let (nodes, _) = it.cx.update(|window, _| input::accessible_for_test(window));
    assert!(
        nodes.iter().any(|node| node.ends_with("Buscando fuentes…")),
        "{nodes:?}"
    );
}

/// A 1522 × 844 en Televisión las salidas no tapan la fase, con un título de dos líneas.
#[gpui::test]
fn on_a_short_television_the_exits_do_not_cover_the_wait(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, StreamsState::Loading);
    cx.simulate_resize(gpui::size(px(1522.), px(844.)));
    cx.update(|window, _| window.set_rem_size(px(20.)));
    movie.update(cx, |movie, cx| {
        movie.set_mode(DisplayMode::Television, cx);
        let mut details = sample_details(0, 0);
        details.title.name = "La venganza".into();
        details.title.synopsis = "Una sinopsis larga que llena sus líneas. ".repeat(8);
        movie.detail.set_for_test(details);
    });
    cx.run_until_parked();
    click(START, cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(20));
    cx.run_until_parked();
    let status = cx.debug_bounds("sheet-wait").expect("fase");
    let exit = cx.debug_bounds("sheet-exit").expect("salidas");
    assert!(status.bottom() <= exit.top(), "{status:?} {exit:?}");
}

/// CA-184.5: Esc cancela y el foco vuelve a «Reproducir»; la búsqueda no reproduce después.
#[gpui::test]
fn escape_cancels_the_wait_and_returns_to_play(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(0)), (10, Some(1))]);
    click(START, it.cx);
    it.cx.run_until_parked();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update_in(it.cx, |movie, window, cx| movie.back(window, cx));
    it.cx.run_until_parked();
    focus_is(START, it.cx);
    assert!(!it.painted("sheet-wait"));
    it.advance(20);
    assert_eq!(it.loads(), 0);
    it.page.read_with(it.cx, |page, _| assert!(!page.went_back));

    // Ya abriendo el reproductor, igual.
    click(START, it.cx);
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 1);
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    focus_is(START, it.cx);
    movie.read_with(it.cx, |movie, _| assert!(movie.playback().is_none()));
}

/// CA-184.1: desde el primer instante del fundido, el mando no llega a lo que se desvanece.
#[gpui::test]
fn what_fades_out_takes_no_focus(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(0)), (30, Some(1))]);
    it.advance(1);
    click(START, it.cx);
    it.cx.run_until_parked();
    for key in ["down", "right", "down", "right", "up", "left", "down"] {
        it.cx.simulate_keystrokes(key);
        it.cx.run_until_parked();
        focus_is("movie/back", it.cx);
    }
    // A los 20 s, las salidas sí; «Elegir otra fuente» abre «Otra versión».
    it.advance(20);
    let other = it.cx.debug_bounds("face-Elegir otra fuente").expect("otra");
    it.cx
        .simulate_click(other.center(), gpui::Modifiers::default());
    it.cx.run_until_parked();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.read_with(it.cx, |movie, _| assert!(movie.sources_open));
    assert_eq!(it.loads(), 0);
}

/// CA-184.7: en Televisión ningún texto de la espera baja de 22 px.
#[gpui::test]
fn on_television_the_wait_is_not_smaller_than_the_mockup(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, StreamsState::Loading);
    cx.simulate_resize(gpui::size(px(1920.), px(1080.)));
    cx.update(|window, _| window.set_rem_size(px(20.)));
    movie.update(cx, |movie, cx| movie.set_mode(DisplayMode::Television, cx));
    click(START, cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(10));
    cx.run_until_parked();
    let status = cx.debug_bounds("sheet-wait").expect("fase");
    assert!(status.size.height >= px(64.), "{status:?}");
    let back = cx.debug_bounds("sheet-exit-back").expect("salida");
    assert!(back.size.height >= px(24.), "{back:?}");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(10));
    cx.run_until_parked();
    let other = cx.debug_bounds("face-Elegir otra fuente").expect("otra");
    assert_eq!(other.size.height, px(64.));
}

/// CA-175.3 y CA-175.4: con todos, sin esperar los 4 s; luego no cambia.
#[gpui::test]
fn the_proposal_is_shown_when_all_answered_and_then_stays(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1)), (2, Some(1))]);
    it.advance(1);
    assert!(!revealed(&mut it));
    it.advance(1);
    assert!(revealed(&mut it));
    // Llega otra lista, sin la propuesta.
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, cx| {
        let mut other = http();
        other.source = StreamSource::Url("http://127.0.0.1/otra.mp4".into());
        movie.streams = ready(vec![other]);
        cx.notify();
    });
    it.cx.run_until_parked();
    click(START, it.cx);
    let movie = movie.read_with(it.cx, |movie, _| movie.current.clone());
    let url = movie.map(|stream| stream.source);
    assert!(matches!(url, Some(StreamSource::Url(url)) if !url.ends_with("otra.mp4")));
}

/// CA-195.4, CA-175.6 y vuelta del reproductor.
#[gpui::test]
fn after_eight_seconds_the_best_answered_is_shown_and_enter_plays_it(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1)), (20, Some(1))]);
    it.advance(7);
    assert!(!revealed(&mut it));
    it.advance(1);
    assert!(revealed(&mut it));
    focus_is(START, it.cx);
    it.cx.simulate_keystrokes("enter");
    assert_eq!(it.loads(), 1);
    it.cx.simulate_keystrokes("escape");
    no_dialog(&mut it);
    focus_is(START, it.cx);
    assert!(revealed(&mut it));
}

/// AD-234: cerrar el panel no cancela; salir de la ficha, sí.
#[gpui::test]
fn closing_the_panel_does_not_cancel_the_search(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1)), (3, Some(1))]);
    click(sources::TRIGGER, it.cx);
    it.cx.run_until_parked();
    it.cx.simulate_keystrokes("escape");
    it.advance(3);
    assert_eq!(it.asked(), ["0", "1"]);
    assert!(revealed(&mut it));
}

/// CA-195.5: sin motor el torrent no se puede probar: la ficha lo pide y no reproduce nada.
#[gpui::test]
fn without_the_engine_the_sheet_asks_for_it_and_proposes_no_torrent(cx: &mut TestAppContext) {
    let turned_on = Arc::new(AtomicUsize::new(0));
    let (page, cx, player) = movie_page_with(cx, TestEngine(turned_on.clone(), false));
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.search_live = true;
        movie.streams = ready(vec![torrent_stream()]);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(says(&movie, cx).0, "Activa el motor de torrents");
    assert!(cx.debug_bounds("badge-quality").is_none());
    click(START, cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    assert_eq!(turned_on.load(Ordering::SeqCst), 0);
    click("torrents/accept", cx);
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 1);
    assert!(player.calls.lock().unwrap().is_empty());
}

/// La ficha que ya buscó y tiene `state`.
fn searched(
    cx: &mut TestAppContext,
    state: StreamsState,
) -> (Entity<MovieView>, &mut VisualTestContext, Arc<FakePlayer>) {
    let (page, cx, player) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.search_live = true;
        movie.streams = state;
        cx.notify();
    });
    cx.run_until_parked();
    (movie, cx, player)
}

/// Como si ya hubieran respondido a su prueba: sin eso la ficha no propone nada (CA-195.1).
pub(super) fn responded(movie: &Entity<MovieView>, streams: &[Stream], cx: &mut VisualTestContext) {
    movie.update(cx, |movie, cx| {
        for stream in streams {
            let alive = checks::Link::Alive(Duration::from_millis(50));
            movie.checks.links.insert((&stream.source).into(), alive);
        }
        movie.streams.forget();
        cx.notify();
    });
    cx.run_until_parked();
}

fn says(movie: &Entity<MovieView>, cx: &mut VisualTestContext) -> (&'static str, String) {
    movie.update(cx, |movie, cx| {
        let trouble = movie.trouble(cx).expect("un motivo");
        (trouble.title, trouble.text)
    })
}

fn empty_report(installed: usize, answers: usize) -> StreamsState {
    StreamsState::Ready(
        StreamsReport {
            addons: (0..answers)
                .map(|_| AddonStreams {
                    addon: "Prueba".into(),
                    result: Ok(Vec::new()),
                })
                .collect(),
            installed,
            connection: Connection::Stable,
            mbps: None,
        }
        .into(),
    )
}

/// CA-177.1 y CA-177.2.
#[gpui::test]
fn without_sources_the_sheet_says_why_and_offers_a_way_out(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, empty_report(2, 2));
    assert_eq!(
        says(&movie, cx),
        (
            "No hay fuentes",
            "2 addons respondieron. Ninguno tiene esta película.".to_owned()
        )
    );
    assert!(cx.debug_bounds("badge-ghost").is_none());
    assert!(cx.update(|_, cx| input::is_painted_for_test("movie/addons", cx)));
    assert!(!cx.update(|_, cx| input::is_painted_for_test(sources::TRIGGER, cx)));
    // «Reintentar» vuelve a buscar, sin abrir el panel.
    click(START, cx);
    cx.run_until_parked();
    assert_eq!(says(&movie, cx).0, "No se pudieron cargar las fuentes");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));

    for (state, title) in [
        (empty_report(0, 0), "Aún no tienes addons"),
        (
            StreamsState::Failed {
                message: crate::messages::NO_KEY.into(),
                retryable: false,
            },
            "Falta la clave de TMDB",
        ),
        (
            StreamsState::Failed {
                message: crate::messages::OFFLINE.into(),
                retryable: true,
            },
            "Sin conexión",
        ),
        (
            StreamsState::Failed {
                message: crate::messages::NO_IMDB.into(),
                retryable: false,
            },
            "Título no reconocido",
        ),
    ] {
        movie.update(cx, |movie, cx| {
            movie.streams = state;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(says(&movie, cx).0, title);
    }
}

/// CA-177.3.
#[gpui::test]
fn filters_that_hide_everything_lead_to_another_version(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, ready(vec![http()]));
    movie.update(cx, |movie, cx| {
        movie.revealed = None;
        movie.qualities = vec![2160];
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(
        says(&movie, cx).0,
        "Ninguna fuente coincide con tus filtros"
    );
    click(START, cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
}

/// CA-177.4: el vídeo falla, se dice en la ficha y no se prueba con otra.
#[gpui::test]
fn a_proposal_that_fails_does_not_choose_another(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(2))]);
    it.advance(1);
    click(START, it.cx);
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 1);
    it.stop_at(PlaybackState::Failed("corte".into()));
    // Sin pulsar nada vuelve la ficha, con el foco en «Otra versión».
    focus_is(START, it.cx);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    assert_eq!(says(&movie, it.cx).0, "La fuente no respondió");
    assert_eq!(it.loads(), 1);
    no_dialog(&mut it);
    click(START, it.cx);
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
}

/// CA-175.9: el panel de descargar no hace olvidar las fuentes que no respondieron.
#[gpui::test]
fn a_dead_source_stays_dead_after_the_download_panel(cx: &mut TestAppContext) {
    let torrents = Torrents::new(Arc::new(TestEngine::default()));
    let mut it = fake_page(cx, &[(1, Some(2))], Default::default(), None, torrents);
    *it.fakes.alive.lock().unwrap() = false;
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, MovieView::search);
    it.cx.run_until_parked();
    it.checked();
    it.advance(1);
    assert_eq!(says(&movie, it.cx).0, "Ninguna fuente está lista");
    movie.update(it.cx, MovieView::open_download);
    it.cx.run_until_parked();
    it.checked();
    // Detrás del panel tampoco se ofrece reproducir (CA-175.11).
    assert_eq!(says(&movie, it.cx).0, "Ninguna fuente está lista");
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    it.checked();
    assert_eq!(says(&movie, it.cx).0, "Ninguna fuente está lista");
}

/// La ficha con todas sus fuentes caídas.
fn dead<'a>(cx: &'a mut TestAppContext) -> (Lookup<'a>, Entity<MovieView>) {
    let torrents = Torrents::new(Arc::new(TestEngine::default()));
    let mut it = fake_page(cx, &[(1, Some(2))], Default::default(), None, torrents);
    *it.fakes.alive.lock().unwrap() = false;
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, MovieView::search);
    it.cx.run_until_parked();
    it.checked();
    it.advance(1);
    (it, movie)
}

/// CA-175.10: cerrar antes de que termine la nueva prueba no las revive.
#[gpui::test]
fn closing_while_they_are_tested_again_keeps_them_dead(cx: &mut TestAppContext) {
    let (it, movie) = dead(cx);
    *it.fakes.stalled.lock().unwrap() = true;
    movie.update(it.cx, MovieView::open_download);
    it.cx.run_until_parked();
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    let proposed = movie.update(it.cx, |movie, _| movie.revealed_stream().cloned());
    assert_eq!(proposed, None);
    *it.fakes.stalled.lock().unwrap() = false;
}

/// CA-175.12: la que ya respondió no queda como caída por cerrar mientras se leen sus pistas.
#[gpui::test]
fn one_that_answered_is_not_kept_as_dead(cx: &mut TestAppContext) {
    let (it, movie) = dead(cx);
    *it.fakes.alive.lock().unwrap() = true;
    *it.fakes.held.lock().unwrap() = true;
    movie.update(it.cx, MovieView::open_download);
    for _ in 0..200 {
        it.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(1));
    }
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    let trouble = movie.update(it.cx, |movie, cx| movie.trouble(cx).map(|t| t.title));
    assert_eq!(trouble, None);
    *it.fakes.held.lock().unwrap() = false;
}

/// CA-177.4: sin reproductor la causa es este equipo y otra versión no la arregla.
#[gpui::test]
fn without_a_player_the_sheet_does_not_blame_the_source(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, ready(vec![http()]));
    responded(&movie, &[http()], cx);
    movie.update(cx, |movie, cx| {
        movie.player = Err("sin reproductor".into());
        cx.notify();
    });
    click(START, cx);
    cx.run_until_parked();
    assert_eq!(
        says(&movie, cx),
        ("No se puede reproducir", "sin reproductor".to_owned())
    );
}

/// CA-175.4 y CA-81.1: una dirección caducada se busca otra vez, al pulsar y al volver.
#[gpui::test]
fn an_expired_proposal_is_searched_again(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1))]);
    it.advance(1);
    it.advance(601);
    click(START, it.cx);
    it.cx.run_until_parked();
    assert_eq!(it.loads(), 0);
    // Lo pulsado se reproduce al revelarse la lista nueva.
    it.advance(1);
    assert_eq!(it.asked(), ["0", "0"]);
    assert_eq!(it.loads(), 1);
    it.advance(601);
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    it.advance(1);
    assert_eq!(it.asked(), ["0", "0", "0"]);
    assert!(revealed(&mut it));
}

/// CA-175.1: abrir otro título desde la ficha cancela lo que faltaba.
#[gpui::test]
fn opening_a_related_title_drops_the_search(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1)), (10, Some(1))]);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, cx| {
        movie.set_details_for_test(sample_details(0, 2));
        cx.notify();
    });
    it.cx.run_until_parked();
    it.advance(1);
    it.cx
        .update(|window, cx| input::focus_for_test("movie/more/11", window, cx));
    it.cx.simulate_keystrokes("enter enter");
    it.advance(20);
    assert_eq!(it.asked(), ["0"]);
    movie.read_with(it.cx, |movie, _| {
        assert!(!movie.search_live);
        assert_eq!(movie.checks.busy(), 0);
    });
}

/// CA-176.2: el foco de «Otra versión» empieza en la fuente de la ficha.
#[gpui::test]
fn another_version_starts_on_the_proposed_row(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, ready(["👤 9", "👤 8"].map(seeded).into()));
    click(sources::TRIGGER, cx);
    movie.update(cx, |movie, cx| {
        movie.streams = ready(["👤 9", "👤 8"].map(seeded).into());
        movie.chose(&seeded("👤 8"), cx);
        cx.notify();
    });
    cx.run_until_parked();
    focus_is("sources/row/0-1", cx);
    // Sin calidad ni subtítulos conocidos, se dice.
    assert!(cx.debug_bounds("source-no-quality-0-1").is_some());
    assert!(cx.debug_bounds("source-unchecked-0-1").is_some());
}

/// CA-176.1, CA-176.3 y CA-194.1: en la tabla, las de un idioma van juntas y sin cabecera, la
/// propuesta lleva la marca y Esc devuelve el foco.
#[gpui::test]
fn another_version_groups_by_language_and_marks_the_proposal(cx: &mut TestAppContext) {
    let streams = ["👤 9 Latino", "👤 8 English", "👤 7 Latino"].map(seeded);
    let (movie, cx, _) = searched(cx, ready(streams.into()));
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    movie.update(cx, |movie, cx| {
        movie.streams = ready(
            ["👤 9 Latino", "👤 8 English", "👤 7 Latino"]
                .map(seeded)
                .into(),
        );
        movie.tab = Some(application::SourceTab::All);
        cx.notify();
    });
    cx.run_until_parked();
    responded(&movie, &["👤 9 Latino"].map(seeded), cx);
    above("sources-columns", "source-0-0", cx);
    above("source-0-0", "source-0-2", cx);
    above("source-0-2", "source-0-1", cx);
    assert!(cx.debug_bounds("sources-group-es-419").is_none());
    assert!(cx.debug_bounds("source-proposal-0-0").is_some());
    assert!(cx.debug_bounds("source-proposal-0-2").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, cx);
}

/// CA-176.4: con el panel abierto, lo que llega va detrás y la fila enfocada no se mueve.
#[gpui::test]
fn what_arrives_with_the_panel_open_goes_last(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(5, Some(2)), (1, Some(2))]);
    it.advance(1);
    click(sources::TRIGGER, it.cx);
    it.cx.run_until_parked();
    it.cx.simulate_keystrokes("down");
    it.cx.run_until_parked();
    focus_is("sources/row/1-1", it.cx);
    let before = it.row("source-1-1").unwrap();
    it.advance(4);
    focus_is("sources/row/1-1", it.cx);
    assert_eq!(it.row("source-1-1").unwrap(), before);
    above("source-1-1", "source-0-0", it.cx);
}

/// Dónde acaban los botones de la ficha, como parte del alto de la ventana.
pub(super) fn text_bottom(cx: &mut VisualTestContext) -> f32 {
    let buttons = cx.debug_bounds("sheet-actions").expect("botones");
    buttons.bottom() / cx.update(|window, _| window.viewport_size().height)
}

/// CA-179.1 a CA-179.3: el texto, anclado en el último tercio, y «Relacionadas» antes que el
/// reparto.
#[gpui::test]
fn the_sheet_anchors_its_text_low_and_lists_related_before_the_cast(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(2, 2));
        cx.notify();
    });
    cx.run_until_parked();
    let bottom = text_bottom(cx);
    assert!(bottom > 2. / 3. && bottom < 1., "{bottom}");
    above("sheet-title", "sheet-actions", cx);
    above("sheet-actions", "movie-more", cx);
    above("movie-more", "movie-cast", cx);
    let card = cx.debug_bounds("related-card").expect("tarjeta");
    assert!(card.size.width > card.size.height, "{card:?}");
}

/// Las medidas de la maqueta pc-02b en Escritorio.
#[gpui::test]
fn the_desktop_sheet_keeps_the_measures_of_the_mockup(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, ready(vec![http()]));
    responded(&movie, &[http()], cx);
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    movie.update(cx, |movie, cx| {
        let mut details = sample_details(0, 2);
        details.title.name = "La venganza".into();
        details.title.synopsis = "palabra ".repeat(200);
        movie.detail.set_for_test(details);
        cx.notify();
    });
    cx.run_until_parked();
    let title = cx.debug_bounds("sheet-title").expect("título");
    assert!(title.size.height < px(64. * 1.5), "una línea: {title:?}");
    assert_eq!(title.left(), px(64.));
    assert!(!cx.update(|_, cx| input::is_painted_for_test("sheet/synopsis-more", cx)));
    let synopsis = cx.debug_bounds("sheet-synopsis").expect("sinopsis");
    assert_eq!(synopsis.size.height, px(48.), "dos líneas");
    for selector in ["face-Reproducir", "face-Descargar", "face-Agregar a"] {
        let face = cx.debug_bounds(selector).expect(selector).size;
        assert_eq!(face.height, px(44.), "{selector}");
    }
    for selector in ["badge-quality", "badge-audio"] {
        if let Some(badge) = cx.debug_bounds(selector) {
            assert_eq!(badge.size.height, px(22.), "{selector}");
        }
    }
    assert!(cx.debug_bounds("badge-quality").is_some());
    let face = cx.debug_bounds("face-Reproducir").expect("Reproducir");
    // A 190 px del pie de una ventana de 900, como en la maqueta.
    let hero = cx.debug_bounds("sheet-hero").expect("banda");
    assert_eq!(hero.size.height, px(750.));
    assert!(
        (hero.bottom() - face.bottom() - px(40.)).abs() < px(1.),
        "{face:?}"
    );
}

/// CA-179.4: en Escritorio «Otra versión» es una tarjeta centrada, sin filtros a la vista.
#[gpui::test]
fn another_version_is_a_centred_card(cx: &mut TestAppContext) {
    let (movie, cx, _) = searched(cx, ready(vec![http()]));
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    movie.update(cx, MovieView::open_sources);
    // Abrir vuelve a pedirlas, y esta ficha no tiene a quién: se le dan otra vez.
    movie.update(cx, |movie, cx| {
        movie.streams = ready(vec![http()]);
        cx.notify();
    });
    cx.run_until_parked();
    let card = cx.debug_bounds("sources-panel").expect("tarjeta");
    let window = cx.update(|window, _| window.viewport_size());
    assert_eq!(card.size.width, px(520.));
    assert!(
        (card.center().x - window.width / 2.).abs() < px(1.),
        "{card:?}"
    );
    assert!(card.size.height <= window.height * 0.7, "{card:?}");
    assert!(
        card.top() > px(0.) && card.bottom() < window.height,
        "{card:?}"
    );
    assert!(cx.debug_bounds("sources-filters-open").is_some());
    assert!(cx.debug_bounds("sources-totals").is_none());
    click(sources::FILTERS, cx);
    cx.run_until_parked();
    assert!(cx.debug_bounds("sources-totals").is_some());
}

/// CA-181.1 y CA-181.3: pulsado, una del primer nivel no espera los 4 s, y lo que llega después
/// no cambia la reproducción.
#[gpui::test]
fn once_pressed_a_first_level_source_plays_without_waiting(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1)), (10, Some(1))]);
    click(START, it.cx);
    it.advance(1);
    assert_eq!(it.loads(), 1);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let playing = movie.read_with(it.cx, |movie, _| movie.current.clone());
    it.advance(20);
    assert_eq!(it.loads(), 1);
    movie.read_with(it.cx, |movie, _| assert_eq!(movie.current, playing));
}

/// CA-181.2: con solo fuentes que no dicen el idioma del perfil se espera como siempre.
#[gpui::test]
fn once_pressed_a_worse_source_still_waits(cx: &mut TestAppContext) {
    let torrents = Torrents::new(Arc::new(TestEngine::default()));
    let preferences = domain::Preferences {
        audio: Some(domain::AudioPreference::Language(Language::English)),
        ..Default::default()
    };
    let addons = [(1, Some(1)), (10, Some(1))];
    let mut it = fake_page(cx, &addons, preferences, None, torrents);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, MovieView::search);
    it.cx.run_until_parked();
    it.checked();
    click(START, it.cx);
    it.advance(7);
    assert_eq!(it.loads(), 0);
    it.advance(1);
    assert_eq!(it.loads(), 1);
}

/// CA-181.4: sin pulsar, la ficha espera como antes.
#[gpui::test]
fn without_a_press_a_first_level_source_still_waits(cx: &mut TestAppContext) {
    let mut it = sheet(cx, &[(1, Some(1)), (10, Some(1))]);
    it.advance(3);
    assert!(!revealed(&mut it));
    assert_eq!(it.loads(), 0);
}

/// CA-180.1: la última respuesta se anota si la búsqueda llega a terminar.
#[gpui::test]
fn a_finished_search_times_its_last_answer(cx: &mut TestAppContext) {
    let buffer = crate::tests::Buffer::default();
    let writer = buffer.clone();
    let _log = tracing::subscriber::set_default(crate::log_to(move || writer.clone()));
    let _second = tracing::Dispatch::new(crate::log_to(std::io::sink));
    let mut it = sheet(cx, &[(1, Some(1)), (2, Some(1))]);
    it.advance(2);
    let log = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("ultima_respuesta"), "{log}");
}

/// CA-180.1 y CA-180.2: cada paso deja su línea, sin direcciones, títulos ni hashes.
#[gpui::test]
fn every_step_is_timed_without_saying_what_is_watched(cx: &mut TestAppContext) {
    let buffer = crate::tests::Buffer::default();
    let writer = buffer.clone();
    let _log = tracing::subscriber::set_default(crate::log_to(move || writer.clone()));
    // Con un solo registro, otra prueba a la vez puede dejar una línea apagada para todos.
    let _second = tracing::Dispatch::new(crate::log_to(std::io::sink));
    let mut it = sheet(cx, &[(1, Some(1)), (10, Some(1))]);
    click(START, it.cx);
    it.advance(1);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let view = movie.read_with(it.cx, |movie, _| {
        movie.playing.clone().expect("reproductor")
    });
    {
        let mut info = it.player.info.lock().unwrap();
        info.state = application::PlaybackState::Playing;
        info.loaded_at = Some(it.cx.executor().now());
    }
    crate::player::view::tests::frame(&view, &it.player, it.cx);
    let log = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<_> = log.lines().filter(|line| line.contains("timing")).collect();
    for step in [
        "muestra_de_conexion",
        "imdb",
        "primera_respuesta",
        "primera_valida",
        "propuesta",
        "clic",
        "apertura",
        "primer_fotograma",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(step)),
            "{step}: {log}"
        );
    }
    // Al reproducir se cortó la búsqueda: no hay última respuesta.
    assert!(!lines.iter().any(|line| line.contains("ultima_respuesta")));
    // Ni direcciones, ni el título, ni el id de lo que se ve.
    for secret in ["://", "127.0.0.1", "prueba", "Película", "tt1", "magnet"] {
        assert!(!lines.iter().any(|line| line.contains(secret)), "{log}");
    }
}
