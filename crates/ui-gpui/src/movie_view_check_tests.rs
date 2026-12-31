//! Comprobación del idioma de las fuentes (HU-65), con un motor falso que responde cuando la
//! prueba quiere y la memoria de SQLite.

use super::*;
use application::{ManageSettings, SourceCodes, TrackInfo, Tracks};
use infra_store::SqliteStore;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[derive(Default)]
struct Checker {
    on: AtomicBool,
    /// Hashes por los que se ha preguntado, en orden.
    asked: Mutex<Vec<String>>,
    /// Como `asked`, de las pruebas de conexión.
    tested: Mutex<Vec<String>>,
    cancelled: AtomicUsize,
    finished: AtomicUsize,
    /// Sin respuesta para un hash, se espera hasta que se dé o se cancele.
    answers: Mutex<HashMap<String, Result<Tracks, TorrentError>>>,
    /// No atiende a la cancelación: su resultado llega tarde.
    deaf: AtomicBool,
}

impl TorrentEngine for Checker {
    fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }
    fn turn_on(&self) -> Result<(), TorrentError> {
        self.on.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn turn_off(&self) {
        self.on.store(false, Ordering::SeqCst);
    }
    fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        Ok(Box::new(TestMedia))
    }
    fn tracks(&self, file: &TorrentFile, cancelled: &AtomicBool) -> Result<Tracks, TorrentError> {
        self.asked.lock().unwrap().push(file.info_hash.clone());
        self.wait(file, cancelled)
    }
    fn answers(
        &self,
        file: &TorrentFile,
        read_tracks: bool,
        cancelled: &AtomicBool,
    ) -> Result<(Duration, u64, Option<Tracks>), TorrentError> {
        self.tested.lock().unwrap().push(file.info_hash.clone());
        let tracks = self.wait(file, cancelled)?;
        let after = Duration::from_millis(match &file.info_hash[..1] {
            "f" => 100,
            "b" => 300,
            _ => 1200,
        });
        Ok((after, 2_100_000_000, read_tracks.then_some(tracks)))
    }
}

impl Checker {
    /// Espera la respuesta que dé la prueba, o la cancelación.
    fn wait(&self, file: &TorrentFile, cancelled: &AtomicBool) -> Result<Tracks, TorrentError> {
        let result = loop {
            if cancelled.load(Ordering::SeqCst) && !self.deaf.load(Ordering::SeqCst) {
                self.cancelled.fetch_add(1, Ordering::SeqCst);
                break Err(TorrentError::Open("comprobación cancelada".into()));
            }
            if let Some(answer) = self.answers.lock().unwrap().get(&file.info_hash) {
                break answer.clone();
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        self.finished.fetch_add(1, Ordering::SeqCst);
        result
    }
}

struct Checks<'a> {
    movie: Entity<MovieView>,
    cx: &'a mut VisualTestContext,
    player: Arc<FakePlayer>,
    engine: Arc<Checker>,
    store: Arc<SqliteStore>,
}

/// Página con el motor encendido o no, sin abrir aún las fuentes.
fn setup(cx: &mut TestAppContext, engine_on: bool) -> Checks<'_> {
    // Las comprobaciones van en hilos propios.
    cx.executor().allow_parking();
    let engine = Arc::new(Checker::default());
    let store = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
    let torrents = Torrents::new(engine.clone())
        .remembering(ManageSettings::new(store.clone()))
        .with_memory(store.clone());
    let (page, cx, player) = movie_page_on(cx, torrents);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let mut checks = Checks {
        movie,
        cx,
        player,
        engine,
        store,
    };
    if engine_on {
        checks.turn_on();
    }
    checks
}

impl Checks<'_> {
    fn turn_on(&mut self) {
        let torrents = self
            .movie
            .read_with(self.cx, |movie, _| movie.torrents.clone());
        torrents.update(self.cx, |panel, cx| {
            panel.ask(cx);
            panel.accept(cx);
        });
        self.cx.run_until_parked();
    }

    /// Abre las fuentes con un perfil de `language` y llega la respuesta del único addon.
    fn open(&mut self, language: Option<Language>, streams: Vec<Stream>) {
        speaks(language, self.cx);
        click(sources::TRIGGER, self.cx);
        self.arrive(streams);
    }

    fn arrive(&mut self, streams: Vec<Stream>) {
        self.movie.update(self.cx, |movie, cx| {
            movie.streams = ready(vec![]);
            movie.unanswered = vec![0];
            movie.answered(0, Ok(streams), cx);
        });
        self.cx.run_until_parked();
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        for _ in 0..3000 {
            self.cx.run_until_parked();
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no llegó: {what}");
    }

    fn asked(&mut self, count: usize) -> Vec<String> {
        self.until("las comprobaciones", |this| {
            this.engine.asked.lock().unwrap().len() >= count
        });
        // Por si llegara alguna de más.
        std::thread::sleep(Duration::from_millis(20));
        let mut asked = self.engine.asked.lock().unwrap().clone();
        asked.sort();
        asked
    }

    fn answer(&mut self, of: char, answer: Result<&[&str], TorrentError>) {
        let tracks = answer.map(|codes| Tracks {
            audio: codes
                .iter()
                .map(|code| TrackInfo {
                    lang: Some((*code).into()),
                    ..TrackInfo::default()
                })
                .collect(),
            subtitles: vec![],
        });
        self.engine.answers.lock().unwrap().insert(hash(of), tracks);
        self.until("el resultado", |this| {
            this.movie.read_with(this.cx, |movie, _| {
                let key = checks::LinkKey::File((hash(of), None));
                movie.checks.states.get(&key) != Some(&checks::Check::Checking)
                    && !matches!(
                        movie.checks.links.get(&key),
                        Some(checks::Link::Testing { .. })
                    )
            })
        });
    }

    /// Los hashes cuya conexión se probó, cuando ya son `count`.
    fn tested(&mut self, count: usize) -> Vec<String> {
        self.until("las pruebas", |this| {
            this.engine.tested.lock().unwrap().len() >= count
        });
        std::thread::sleep(Duration::from_millis(20));
        self.cx.run_until_parked();
        let mut tested = self.engine.tested.lock().unwrap().clone();
        tested.sort();
        tested
    }

    fn painted(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn played(&mut self) -> bool {
        !self.player.calls.lock().unwrap().is_empty()
    }
}

fn hash(of: char) -> String {
    of.to_string().repeat(40)
}

fn source(of: char, description: &str) -> Stream {
    let mut stream = stream(StreamSource::Torrent(TorrentFile {
        info_hash: hash(of),
        file_index: None,
        trackers: vec![],
    }));
    stream.description = description.into();
    stream
}

/// Siete sin idioma, de más a menos semillas: a (70) … g (10).
fn seven() -> Vec<Stream> {
    "abcdefg"
        .chars()
        .zip((1..=7).rev())
        .map(|(of, n)| source(of, &format!("👤 {}0", n)))
        .collect()
}

fn hashes(of: &str) -> Vec<String> {
    of.chars().map(hash).collect()
}

const LATINO: Option<Language> = Some(Language::SpanishLatam);

/// CA-65.1: con el motor apagado no se pregunta por ninguna ni hay botones.
#[gpui::test]
fn with_the_engine_off_nothing_is_checked(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    t.open(LATINO, seven());
    std::thread::sleep(Duration::from_millis(20));
    t.cx.run_until_parked();
    assert!(t.engine.asked.lock().unwrap().is_empty());
    assert!(!t.painted("sources/check/0-0"));
}

/// CA-61.2: con los idiomas apagados no hay orden, etiquetas, botones ni comprobaciones.
#[gpui::test]
fn with_languages_off_the_list_is_the_one_from_before(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::Languages(false)));
    t.open(
        LATINO,
        vec![source('a', "👤 9"), source('b', "👤 5 Latino")],
    );
    std::thread::sleep(Duration::from_millis(20));
    t.cx.run_until_parked();
    assert!(t.engine.asked.lock().unwrap().is_empty());
    for selector in ["sources-tabs", "sources/check/0-0", "source-audio-0-1"] {
        assert!(!t.painted(selector), "{selector}");
    }
    let (a, b) = (
        t.cx.debug_bounds("source-0-0"),
        t.cx.debug_bounds("source-0-1"),
    );
    assert!(a.unwrap().top() < b.unwrap().top());
}

/// CA-65.1 y CA-166.3: de 5 en 5, las de más semillas entre las que no dicen su idioma ni se recuerdan, sin las
/// de 0 y en el orden de semillas, no en el del idioma.
#[gpui::test]
fn the_best_seeded_unknown_sources_are_checked_once(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    application::LanguageMemory::remember(
        &*t.store,
        &TorrentFile {
            info_hash: hash('z'),
            file_index: None,
            trackers: vec![],
        },
        &SourceCodes {
            audio: vec!["es-419".into()],
            subtitles: None,
        },
    )
    .unwrap();
    let mut streams = seven();
    streams.push(source('y', "👤 900 Latino"));
    streams.push(source('z', "👤 800"));
    streams.push(source('x', "👤 0"));
    t.open(LATINO, streams.clone());
    assert_eq!(t.asked(5), hashes("abcde"));
    // La recordada dice su idioma sin preguntar.
    assert!(t.painted("source-audio-0-8"));
    assert!(t.painted("source-check-0-0"), "Comprobando…");

    // Otra respuesta no elige más en la misma apertura.
    t.arrive(streams);
    assert_eq!(t.asked(5), hashes("abcde"));
}

/// CA-166.1 y CA-166.2: hasta 20, también las que solo dicen «español», y ni una más.
#[gpui::test]
fn up_to_twenty_unclear_sources_are_checked(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let mut streams = vec![
        source('A', "👤 900 Español"),
        source('B', "👤 800 Latino"),
        source('C', "👤 700 English"),
    ];
    let unknown = "abcdefghijklmnopqrstu";
    streams.extend(
        unknown
            .chars()
            .zip((1..=21).rev())
            .map(|(of, n)| source(of, &format!("👤 {n}0"))),
    );
    t.open(None, streams);
    assert_eq!(t.asked(5), hashes("Aabcd"));
    for of in "Aabcdefghijklmnopqrs".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    assert_eq!(t.asked(20), hashes("Aabcdefghijklmnopqrs"));
}

/// CA-65.2: pulsar el botón no reproduce, con ratón ni teclado, y la sexta espera turno.
#[gpui::test]
fn the_check_button_does_not_play_and_waits_its_turn(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(LATINO, seven());
    t.asked(5);
    click("sources/check/0-5", t.cx);
    click("sources/check/0-5", t.cx);
    assert!(!t.played());
    assert!(t.painted("source-check-0-5"));
    assert_eq!(t.asked(5).len(), 5);
    t.answer('a', Ok(&["eng"]));
    assert_eq!(t.asked(6), hashes("abcdef"));

    // Con el teclado: derecha desde la fila llega al botón y Enter comprueba sin reproducir.
    t.cx.update(|window, cx| input::focus_for_test("sources/row/0-6", window, cx));
    t.cx.simulate_keystrokes("right");
    focus_is("sources/check/0-6", t.cx);
    t.cx.simulate_keystrokes("enter");
    assert!(!t.played());
    assert!(t.painted("source-check-0-6"));
}

/// CA-65.3 y 65.6: el idioma, «sin indicar» o el fallo en la fila; lo que se supo se recuerda
/// y un fallo se puede repetir.
#[gpui::test]
fn results_are_shown_and_remembered_and_a_failure_can_be_retried(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    // Sin idioma en el perfil la pestaña es «Todas», que enseña cualquier resultado.
    t.open(None, seven());
    t.asked(5);
    let row = t.cx.debug_bounds("source-0-0").unwrap();
    t.answer('a', Ok(&["es-419"]));
    t.answer('b', Ok(&[]));
    t.answer('c', Err(TorrentError::NotFound));
    assert!(t.painted("source-audio-0-0"));
    assert!(!t.painted("sources/check/0-0"));
    assert!(t.painted("source-check-0-1"), "sin indicar");
    assert!(!t.painted("sources/check/0-1"));
    assert!(t.painted("source-check-0-2"), "no se pudo");
    assert_eq!(t.cx.debug_bounds("source-0-0").unwrap().size, row.size);

    // Lo del archivo que falló no se guarda.
    let files: Vec<_> = "abc"
        .chars()
        .map(|of| TorrentFile {
            info_hash: hash(of),
            file_index: None,
            trackers: vec![],
        })
        .collect();
    let audio = |codes: &[&str]| {
        Some(SourceCodes {
            audio: codes.iter().map(|code| (*code).into()).collect(),
            subtitles: Some(vec![]),
        })
    };
    assert_eq!(
        application::LanguageMemory::codes(&*t.store, &files).unwrap(),
        [audio(&["es-419"]), audio(&[]), None]
    );

    t.engine.answers.lock().unwrap().remove(&hash('c'));
    // Con idiomas sabidos las filas se agruparon: se espera a que un clic vuelva a contar.
    t.cx.executor().advance_clock(Duration::from_secs(1));
    click("sources/check/0-2", t.cx);
    t.answer('c', Ok(&["eng"]));
    assert!(t.painted("source-audio-0-2"));

    // Al volver a abrir, las recordadas no se preguntan.
    t.cx.simulate_keystrokes("escape");
    t.engine.asked.lock().unwrap().clear();
    t.open(None, seven());
    assert_eq!(t.asked(4), hashes("defg"));
    assert!(t.painted("source-audio-0-0"));
}

/// CA-65.7: reproducir la que se está comprobando funciona igual y cancela lo pendiente.
fn cancels(cx: &mut TestAppContext, how: fn(&mut Checks<'_>)) {
    let mut t = setup(cx, true);
    t.open(LATINO, seven());
    t.asked(5);
    click("sources/check/0-5", t.cx);
    how(&mut t);
    t.until("la cancelación", |t| {
        t.engine.cancelled.load(Ordering::SeqCst) == 5
    });
    // La que esperaba turno no llega al motor y nada queda como fallo.
    assert_eq!(t.asked(5).len(), 5);
    assert!(
        t.movie
            .read_with(t.cx, |movie, _| movie.checks.states.is_empty())
    );
}

#[gpui::test]
fn playing_cancels_the_pending_checks(cx: &mut TestAppContext) {
    cancels(cx, |t| {
        click("sources/row/0-0", t.cx);
        t.cx.run_until_parked();
        assert_eq!(*t.player.calls.lock().unwrap(), [Call::Load]);
    });
}

#[gpui::test]
fn leaving_the_sheet_cancels_the_pending_checks(cx: &mut TestAppContext) {
    cancels(cx, |t| {
        t.movie.update(t.cx, |movie, _| movie.stop_search());
    });
}

#[gpui::test]
fn turning_the_engine_off_cancels_the_pending_checks(cx: &mut TestAppContext) {
    cancels(cx, |t| {
        let torrents = t.movie.read_with(t.cx, |movie, _| movie.torrents.clone());
        torrents.update(t.cx, |panel, cx| panel.turn_off(|_| {}, cx));
        t.cx.run_until_parked();
    });
}

/// Un resultado que llega después de cerrar no aparece en la lista siguiente.
#[gpui::test]
fn a_late_result_does_not_reach_another_list(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.engine.deaf.store(true, Ordering::SeqCst);
    t.open(LATINO, seven());
    t.asked(5);
    t.cx.simulate_keystrokes("escape");
    // Con 0 semillas no se comprueba sola.
    t.open(None, vec![source('q', "👤 0")]);
    for of in "abcde".chars() {
        t.answer(of, Ok(&["es-419"]));
    }
    t.until("los hilos", |t| {
        t.engine.finished.load(Ordering::SeqCst) == 5
    });
    t.cx.run_until_parked();
    assert!(
        t.movie
            .read_with(t.cx, |movie, _| movie.checks.states.is_empty())
    );
    assert!(!t.painted("source-audio-0-0"));
}

/// CA-65.8: con el interruptor apagado no se comprueba solo, y el botón sigue valiendo.
#[gpui::test]
fn with_the_switch_off_checking_is_only_manual(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    ManageSettings::new(t.store.clone())
        .set_check_languages(false)
        .unwrap();
    t.open(LATINO, seven());
    std::thread::sleep(Duration::from_millis(20));
    t.cx.run_until_parked();
    assert!(t.engine.asked.lock().unwrap().is_empty());
    click("sources/check/0-0", t.cx);
    assert_eq!(t.asked(1), hashes("a"));
}

/// CA-66.5: también sin idioma en el perfil, y las «multi audio» aunque declaren alguno.
#[gpui::test]
fn without_a_language_and_with_many_dubs_it_is_checked_too(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = vec![
        source('m', "👤 9 Multi Audio Latino"),
        source('n', "👤 5"),
        source('o', "👤 3 English"),
    ];
    t.open(None, streams);
    assert_eq!(t.asked(2), hashes("mn"));
    assert!(t.painted("sources/check/0-0"));
    assert!(!t.painted("sources/check/0-2"));
    // La que ya dice un idioma también muestra cómo va (CA-65.3).
    assert!(t.painted("source-check-0-0"), "Comprobando…");
    t.answer('m', Err(TorrentError::NotFound));
    assert!(t.painted("source-check-0-0"), "no se pudo");
    assert!(t.painted("source-audio-0-0"));
}

#[gpui::test]
fn turning_the_engine_on_with_the_panel_open_starts_checking(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    t.open(LATINO, seven());
    assert!(t.engine.asked.lock().unwrap().is_empty());
    t.turn_on();
    assert_eq!(t.asked(5), hashes("abcde"));
}

/// Si el resultado quita el botón enfocado, el foco va a su fila.
#[gpui::test]
fn the_focus_of_a_button_that_goes_away_moves_to_its_row(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(None, seven());
    t.asked(5);
    t.cx.simulate_keystrokes("right");
    focus_is("sources/check/0-0", t.cx);
    t.answer('a', Ok(&["eng"]));
    focus_is("sources/row/0-0", t.cx);
}

/// CA-65.5: el idioma comprobado sube la fuente sin mover la fila enfocada.
#[gpui::test]
fn a_result_reorders_without_moving_the_focused_row(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(LATINO, seven());
    t.asked(5);
    t.cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", t.cx);
    let focused = t.cx.debug_bounds("source-0-1").unwrap();
    t.answer('c', Ok(&["es-419"]));
    t.cx.run_until_parked();
    focus_is("sources/row/0-1", t.cx);
    assert_eq!(t.cx.debug_bounds("source-0-1").unwrap(), focused);
    above("source-0-2", "source-0-0", t.cx);
}

/// El clic que iba al botón no reproduce si el resultado llega justo antes.
#[gpui::test]
fn a_click_on_a_button_that_just_went_away_does_not_play(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    // En «Todas» la fila no cambia de sitio con el resultado.
    t.open(None, seven());
    t.asked(5);
    let button = t.cx.debug_bounds("sources/check/0-1").unwrap().center();
    // Sin idioma que decir: con uno, la fila cambiaría de grupo.
    t.answer('b', Ok(&[]));
    t.cx.simulate_click(button, Modifiers::default());
    assert!(!t.played());
    t.cx.executor().advance_clock(Duration::from_secs(1));
    t.cx.simulate_click(button, Modifiers::default());
    assert!(t.played());
}

/// CA-65.6: lo que se reproduce también se recuerda, a partir de sus pistas.
#[gpui::test]
fn the_tracks_of_a_played_torrent_are_remembered(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    ManageSettings::new(t.store.clone())
        .set_check_languages(false)
        .unwrap();
    t.open(LATINO, seven());
    click("sources/row/0-0", t.cx);
    t.cx.run_until_parked();
    // Del video, ni el forzado ni el subtítulo externo cuentan.
    let subtitle = |lang: &str, external, forced| application::Track {
        external,
        forced,
        ..audio_track(1, lang, false)
    };
    t.player.info.lock().unwrap().subtitle_tracks = vec![
        subtitle("spa", false, false),
        subtitle("eng", true, false),
        subtitle("fre", false, true),
    ];
    playing(&t.player, vec![audio_track(1, "jpn", true)], t.cx);
    let file = TorrentFile {
        info_hash: hash('a'),
        file_index: None,
        trackers: vec![],
    };
    assert_eq!(
        application::LanguageMemory::codes(&*t.store, &[file]).unwrap(),
        [Some(SourceCodes {
            audio: vec!["jpn".into()],
            subtitles: Some(vec!["spa".into()]),
        })]
    );
}

/// Página con el motor encendido y la prueba de conexión activa (HU-122).
fn testing(cx: &mut TestAppContext) -> Checks<'_> {
    let t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestSources(true)));
    t
}

/// Doce, de más a menos semillas: a (120) … l (10).
fn twelve() -> Vec<Stream> {
    "abcdefghijkl"
        .chars()
        .zip((1..=12).rev())
        .map(|(of, n)| source(of, &format!("👤 {n}0")))
        .collect()
}

/// CA-158.1 y CA-122.6: hasta que responden 10, de 5 en 5; la prueba da el idioma y las
/// comprobaciones de idioma van a las demás.
#[gpui::test]
fn the_first_ten_are_tested_and_their_language_is_not_asked_again(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    assert_eq!(t.tested(5), hashes("abcde"));
    assert!(t.engine.asked.lock().unwrap().is_empty());
    for of in "abcdefghij".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    assert_eq!(t.tested(10), hashes("abcdefghij"));
    assert_eq!(t.asked(2), hashes("kl"));
    assert!(t.painted("source-audio-0-0"));
    assert!(t.painted("source-link-0-0"));
    assert!(!t.painted("sources-quiet"));
}

/// CA-158.1: se prueban más hasta que responden las elegidas, y ninguna después.
#[gpui::test]
fn sources_are_tested_until_the_chosen_number_answers(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(3)));
    t.open(None, twelve());
    assert_eq!(t.tested(3), hashes("abc"));
    // Al fallar una se prueban hasta 5 a la vez.
    t.answer('a', Err(TorrentError::NotFound));
    assert_eq!(t.tested(6), hashes("abcdef"));
    for of in "bcdef".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    // Con dos respuestas aún se probaron «g» y «h»; con la tercera, ninguna más.
    assert_eq!(t.tested(8), hashes("abcdefgh"));
}

/// CA-158.1: si no responde ninguna, se deja a los 40 intentos.
#[gpui::test]
fn testing_stops_after_forty_attempts(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    let streams = silent(&mut t, 60);
    t.open(None, streams);
    assert_eq!(t.tested(40).len(), 40);
}

/// CA-158.2: los enlaces directos no dejan sin probar a los torrents.
#[gpui::test]
fn direct_links_do_not_use_up_the_attempts(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    let direct = |n| stream(StreamSource::Url(format!("https://example.invalid/{n}")));
    let mut streams: Vec<_> = (0..9).map(direct).collect();
    streams.extend(twelve());
    t.open(None, streams);
    for of in "abcdefghij".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    assert_eq!(t.tested(10), hashes("abcdefghij"));
}

/// HU-176: desde la primera fila, también desde su botón, arriba va a «Filtros».
#[gpui::test]
fn up_from_the_first_row_and_its_button_goes_to_the_filters(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(1)));
    t.open(None, vec![source('a', "👤 3")]);
    for key in ["sources/row/0-0", "sources/check/0-0"] {
        t.cx.update(|window, cx| input::focus_for_test(key, window, cx));
        t.cx.run_until_parked();
        t.cx.simulate_keystrokes("up");
        t.cx.run_until_parked();
        focus_is(sources::FILTERS, t.cx);
    }
}

/// CA-158.3 y CA-168.3: con «Latino» elegido, un «español» sin precisar con muchas semillas no se
/// prueba antes que un «Latino» con pocas, y las que declaran 0 van al final.
#[gpui::test]
fn the_best_seeded_of_the_chosen_language_are_tested_first(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    let mut streams = vec![source('z', "👤 0 Latino")];
    streams.extend("abcde".chars().map(|of| source(of, "👤 3 Latino")));
    streams.push(source('m', "👤 258 Spanish"));
    streams.push(source('n', "👤 900 English"));
    t.open(LATINO, streams);
    assert_eq!(t.tested(5), hashes("abcde"));
    above("source-0-1", "source-0-6", t.cx);
}

/// CA-158.4 y CA-158.5: al ordenar se eligen otra vez, aunque los idiomas sean los mismos.
#[gpui::test]
fn another_order_tests_what_is_now_on_top(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(1)));
    t.open(None, twelve());
    for of in "abcde".chars() {
        t.answer(of, Err(TorrentError::NotFound));
    }
    t.answer('f', Ok(&["eng"]));
    for of in "ghij".chars() {
        t.answer(of, Err(TorrentError::NotFound));
    }
    let before = t.tested(10).len();
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(2)));
    t.movie.update(t.cx, |movie, cx| {
        movie.order = sources::Order::FewestSeeds;
        movie.auto_test(cx);
    });
    let now = t.tested(before + 1);
    assert!(now.contains(&hash('l')), "{now:?}");
}

/// CA-161.1: la propuesta dice cuánto tardó aunque queden pruebas.
#[gpui::test]
fn the_first_row_says_how_long_it_took_while_others_are_tested(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    t.answer('a', Ok(&["eng"]));
    assert!(t.painted("source-link-0-0"));
}

/// CA-158.8 y CA-158.9: se ve qué se está averiguando y cuántas respondieron.
#[gpui::test]
fn rows_being_tested_show_that_they_load(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(7)));
    t.open(None, twelve());
    // Cinco en marcha y dos que esperan; «a» es la propuesta.
    assert!(t.painted("source-loading-subtitles-0-1"));
    assert!(t.painted("source-loading-subtitles-0-6"));
    assert!(!t.painted("source-loading-subtitles-0-7"));
    assert!(t.painted("source-untested-0-7") && !t.painted("source-untested-0-6"));
    let answers = |t: &mut Checks<'_>| t.movie.read_with(t.cx, |m, _| m.checks.answers());
    assert_eq!(answers(&mut t), Some((0, 7)));
    t.answer('b', Ok(&["eng"]));
    assert_eq!(answers(&mut t), Some((1, 7)));
    let (link, no) = ("source-link-0-1", "source-subtitles-0-1");
    assert!(t.painted(link) && t.painted(no));
    assert!(!t.painted("source-loading-subtitles-0-1"));
    for of in "acdefg".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    for n in 0..7 {
        assert!(!t.painted(format!("source-loading-subtitles-0-{n}").leak()));
    }
}

/// CA-122.3: solo con todas las pruebas terminadas se sabe cuál es la más rápida.
#[gpui::test]
fn the_fastest_is_named_when_every_test_ends(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve().into_iter().take(3).collect());
    let fastest = |t: &mut Checks<'_>| {
        t.movie.update(t.cx, |movie, cx| {
            let key = movie.table_key(cx);
            let StreamsState::Ready(found) = &mut movie.streams else {
                panic!("sin fuentes");
            };
            let table = found.table(key, &movie.checks);
            let rows = table.rows.iter().filter(|row| row.fastest);
            rows.map(|row| row.id).collect::<Vec<_>>()
        })
    };
    t.tested(3);
    t.answer('a', Ok(&["eng"]));
    t.answer('b', Ok(&["eng"]));
    assert!(fastest(&mut t).is_empty());
    t.answer('c', Err(TorrentError::NotFound));
    assert_eq!(fastest(&mut t), [(0, 1)]);
}

/// CA-122.5: de la más rápida a la más lenta, luego las que no se probaron y al final las mudas.
#[gpui::test]
fn sources_go_from_the_fastest_to_the_slowest(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    t.answer('a', Err(TorrentError::NotFound));
    for of in "bcdefghij".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    let order = t.movie.update(t.cx, |movie, cx| {
        let key = movie.table_key(cx);
        let StreamsState::Ready(found) = &mut movie.streams else {
            panic!("sin fuentes");
        };
        let table = found.table(key, &movie.checks);
        table.rows.iter().map(|row| row.id.1).collect::<Vec<_>>()
    });
    // «f» tarda 100 ms; «b», 300; las demás, 1200 y conservan su orden. Sin probar: «k» y «l».
    assert_eq!(order, [5, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 0]);
}

/// CA-124.3 y CA-124.4: sin descartarlas, las que fallan van tras las probadas y antes que las
/// demás, aunque sea la última que se usó, y el foco no las sigue.
#[gpui::test]
fn silent_sources_kept_go_right_after_the_tested_ones(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::DiscardSilent(false)));
    t.open(None, twelve());
    t.tested(5);
    let order = |t: &mut Checks<'_>| {
        t.movie.update(t.cx, |movie, cx| {
            let key = movie.table_key(cx);
            let StreamsState::Ready(found) = &mut movie.streams else {
                panic!("sin fuentes");
            };
            let table = found.table(key, &movie.checks);
            table.rows.iter().map(|row| row.id.1).collect::<Vec<_>>()
        })
    };
    t.cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", t.cx);
    // Con otras cinco a medio probar, ya va detrás de ellas y delante de las demás.
    t.answer('b', Err(TorrentError::NotFound));
    t.cx.run_until_parked();
    assert_eq!(order(&mut t), [0, 2, 3, 4, 5, 1, 6, 7, 8, 9, 10, 11]);
    focus_is("sources/row/0-2", t.cx);
    t.answer('a', Err(TorrentError::NotFound));
    for of in "cdefghijkl".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    assert_eq!(order(&mut t), [5, 2, 3, 4, 6, 7, 8, 9, 10, 11, 0, 1]);
    assert!(!t.painted("sources-quiet"));

    // La última que se usó no va la primera si no responde.
    let print = t.movie.update(t.cx, |movie, _| {
        let StreamsState::Ready(found) = &movie.streams else {
            panic!("sin fuentes");
        };
        let read = found.report.read();
        read.in_tab(&SourceTab::All, &|_| None).shown[0]
            .fingerprint()
            .unwrap()
    });
    t.movie.update(t.cx, |movie, _| {
        movie.last_source = Some(sources::Remembered::Last(print));
    });
    assert_eq!(order(&mut t), [5, 2, 3, 4, 6, 7, 8, 9, 10, 11, 0, 1]);

    // Al encenderlo vuelven al final, con su título.
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::DiscardSilent(true)));
    assert_eq!(order(&mut t)[..10], [5, 2, 3, 4, 6, 7, 8, 9, 10, 11]);
}

/// CA-124.3: la que falla no sale de su grupo de idioma.
#[gpui::test]
fn a_silent_source_kept_stays_in_its_language_group(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| {
        cx.set_global(crate::screens::library::DiscardSilent(false));
        cx.set_global(crate::screens::library::TestCount(2));
    });
    t.open(
        LATINO,
        vec![
            source('a', "👤 90 Latino"),
            source('b', "👤 80 Latino"),
            source('c', "👤 70 Latino"),
            source('d', "👤 60"),
        ],
    );
    t.answer('a', Err(TorrentError::NotFound));
    t.answer('b', Ok(&["spa"]));
    t.cx.run_until_parked();
    // «c» se prueba en lugar de la que falló; «d» no dice su idioma.
    above("source-0-1", "source-0-2", t.cx);
    above("source-0-2", "source-0-0", t.cx);
    above("source-0-0", "source-0-3", t.cx);
}

/// CA-122.4 y CA-122.5: la que falla va al final sin llevarse el foco ni la lista, y si responde
/// después vuelve a su sitio.
#[gpui::test]
fn a_silent_source_goes_last_and_comes_back_when_it_answers(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve().into_iter().take(4).collect());
    t.tested(4);
    t.cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", t.cx);
    t.answer('b', Err(TorrentError::NotFound));
    t.cx.run_until_parked();
    focus_is("sources/row/0-2", t.cx);
    // CA-161.7: el foco pasó solo a la vecina, y Enter aún no la reproduce.
    t.cx.simulate_keystrokes("enter");
    assert!(!t.played());
    assert!(t.painted("sources-quiet"));
    above("source-0-3", "source-0-1", t.cx);
    above("source-0-0", "source-0-2", t.cx);

    // Mientras se repite no se mueve.
    t.engine.answers.lock().unwrap().remove(&hash('b'));
    t.cx.executor().advance_clock(Duration::from_secs(1));
    click("sources/check/0-1", t.cx);
    assert_eq!(t.tested(5).len(), 5);
    assert!(!t.played());
    above("source-0-3", "source-0-1", t.cx);
    t.answer('b', Ok(&["eng"]));
    t.cx.run_until_parked();
    assert!(!t.painted("sources-quiet"));
    above("source-0-1", "source-0-2", t.cx);
}

/// CA-122.7 y CA-122.8: apagar el motor o cerrar cancela y no cuenta como fallo.
#[gpui::test]
fn turning_the_engine_off_or_closing_cancels_the_tests(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    t.tested(5);
    let torrents = t.movie.read_with(t.cx, |movie, _| movie.torrents.clone());
    torrents.update(t.cx, |panel, cx| panel.turn_off(|_| {}, cx));
    let cancelled = |t: &mut Checks<'_>, count| {
        t.until("la cancelación", |t| {
            t.engine.cancelled.load(Ordering::SeqCst) == count
        });
        let left = |movie: &MovieView, _: &gpui::App| movie.checks.links.len();
        assert_eq!(t.movie.read_with(t.cx, left), 0);
    };
    cancelled(&mut t, 5);
    // Sin motor no queda nada en marcha ni por probar.
    let progress = |t: &mut Checks<'_>| {
        let of =
            |movie: &MovieView, _: &gpui::App| (movie.checks.pending(), movie.checks.answers());
        t.movie.read_with(t.cx, of)
    };
    assert_eq!(progress(&mut t), (0, None));
    // Al encenderlo se prueban las mismas.
    t.turn_on();
    t.tested(10);
    t.movie.update(t.cx, |movie, _| movie.stop_search());
    cancelled(&mut t, 10);
}

/// CA-122.2: otro idioma trae otras primeras, que se prueban al aplicar los filtros.
#[gpui::test]
fn another_language_tests_its_own_first_sources(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    let mut streams: Vec<_> = twelve().into_iter().take(10).collect();
    streams.push(source('m', "👤 1 English"));
    t.open(None, streams);
    for of in "abcdefghijm".chars() {
        t.answer(of, Ok(&["spa"]));
    }
    assert_eq!(t.tested(10), hashes("abcdefghij"));
    t.movie.update(t.cx, |movie, cx| {
        movie.open_filters(cx);
        movie.choose_tab(Some(Language::English), cx);
    });
    assert_eq!(t.tested(10).len(), 10);
    t.movie.update(t.cx, |movie, cx| movie.apply_filters(cx));
    assert_eq!(t.tested(11), hashes("abcdefghijm"));
}

/// CA-122.9: apagado, que es como empieza, no se prueba ninguna.
#[gpui::test]
fn without_the_switch_no_source_is_tested(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(None, twelve());
    t.asked(5);
    assert!(t.engine.tested.lock().unwrap().is_empty());
    assert!(!t.painted("source-link-0-0"));
}

/// Abre el panel de descarga y llega la respuesta del único addon.
fn open_download(t: &mut Checks<'_>, streams: Vec<Stream>) {
    speaks(LATINO, t.cx);
    click(download::TRIGGER, t.cx);
    t.arrive(streams);
}

/// CA-140.3: salen todas desde el principio, también sin el ajuste de probar encendido; la que no
/// responde va al final. Elegir una sin esperar su prueba no reproduce: pregunta dónde se guarda.
#[gpui::test]
fn every_source_can_be_downloaded_without_waiting_for_its_test(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    open_download(
        &mut t,
        vec![source('a', "👤 9 English"), source('b', "👤 5 Latino")],
    );
    assert_eq!(t.tested(2), hashes("ab"));
    assert!(t.painted("source-0-0") && t.painted("source-0-1"));
    click("sources/row/0-0", t.cx);
    assert!(!t.played());
    assert!(t.movie.read_with(t.cx, |movie, _| movie.saving.is_some()));
    t.answer('b', Err(TorrentError::NotFound));
    t.answer('a', Ok(&["eng"]));
    above("source-0-0", "sources-quiet", t.cx);
    above("sources-quiet", "source-0-1", t.cx);
    assert!(t.engine.asked.lock().unwrap().is_empty());
}

/// CA-140.2: la del idioma preferente va primero aunque sea más lenta, y no falta ninguna.
#[gpui::test]
fn downloads_put_the_preferred_language_first_without_hiding_the_rest(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = vec![source('a', "👤 9 English"), source('b', "👤 5 Latino")];
    open_download(&mut t, streams);
    t.tested(2);
    t.answer('a', Ok(&["eng"]));
    std::thread::sleep(Duration::from_millis(5));
    t.answer('b', Ok(&["es-419"]));
    let mut top = |row| t.cx.debug_bounds(row).unwrap().top();
    assert!(top("source-0-1") < top("source-0-0"));
}

/// `count` torrents que no responden.
fn silent(t: &mut Checks<'_>, count: u32) -> Vec<Stream> {
    (0..count)
        .filter_map(|n| char::from_u32(0x4e00 + n))
        .map(|of| {
            let silent = Err(TorrentError::NotFound);
            t.engine.answers.lock().unwrap().insert(hash(of), silent);
            source(of, "👤 9")
        })
        .collect()
}

/// CA-160.5: como al reproducir, hasta 40 intentos.
#[gpui::test]
fn downloads_stop_after_forty_attempts(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = silent(&mut t, 45);
    open_download(&mut t, streams);
    assert_eq!(t.tested(40).len(), 40);
}

/// CA-160.5: con las elegidas ya no se prueba ninguna más.
#[gpui::test]
fn downloads_test_until_the_chosen_number_answers(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(2)));
    open_download(&mut t, twelve());
    assert_eq!(t.tested(2), hashes("ab"));
    t.answer('a', Ok(&["eng"]));
    t.answer('b', Ok(&["eng"]));
    assert_eq!(t.tested(2), hashes("ab"));
}

/// CA-158.1: los torrents no esperan turno tras los enlaces directos.
#[test]
fn torrents_wait_for_the_direct_links_ahead_of_them() {
    let mut sources: Vec<_> = (0..5)
        .map(|n| StreamSource::Url(format!("https://example.invalid/{n}")))
        .collect();
    sources.push(source('a', "").source);
    let mut checks = checks::Checks::for_test(sources.clone());
    assert_eq!(checks.next(), sources[..5]);
    let testing = checks::Link::Testing { again: false };
    for source in &sources[..5] {
        checks.links.insert(source.into(), testing);
    }
    assert!(checks.next().is_empty());
    checks
        .links
        .insert((&sources[0]).into(), checks::Link::Silent);
    assert_eq!(checks.next(), sources[5..]);
    checks
        .links
        .insert((&sources[0]).into(), checks::Link::Alive(Duration::ZERO));
    assert!(checks.next().is_empty());
}

/// CA-160.5: las de los idiomas preferidos se prueban antes, aunque tengan menos semillas.
#[gpui::test]
fn downloads_test_the_preferred_languages_first(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(1)));
    open_download(
        &mut t,
        vec![source('a', "👤 900 English"), source('b', "👤 5 Latino")],
    );
    assert_eq!(t.tested(1), hashes("b"));
}

/// CA-160.6: la propuesta espera a una del idioma preferido y ya no cambia.
#[gpui::test]
fn the_download_lead_stays_with_the_first_preferred_source(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = vec![
        source('a', "👤 9 English"),
        source('c', "👤 5 Latino"),
        source('f', "👤 4 Latino"),
    ];
    open_download(&mut t, streams);
    t.tested(3);
    t.answer('a', Ok(&["eng"]));
    assert!(!t.painted("sources-lit"));
    t.answer('c', Ok(&["es-419"]));
    let card = |t: &mut Checks<'_>, row| {
        let mark = t.cx.debug_bounds("sources-lit").unwrap().center();
        t.cx.debug_bounds(row).unwrap().contains(&mark)
    };
    assert!(card(&mut t, "source-0-1"));
    // «f» es más rápida.
    t.answer('f', Ok(&["es-419"]));
    assert!(card(&mut t, "source-0-1"));
}

/// CA-160.6 y CA-65.9: el idioma lo dice el segundo addon que da el mismo torrent, y sus pistas
/// solo «spa». No es de los preferidos: la propuesta espera a la que sí lo es.
#[gpui::test]
fn the_download_lead_knows_what_another_addon_says_of_the_same_file(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = vec![
        source('a', "👤 9"),
        source('a', "👤 9 Castellano"),
        source('c', "👤 5 Latino"),
    ];
    open_download(&mut t, streams);
    t.tested(2);
    t.answer('a', Ok(&["spa"]));
    assert!(t.painted("source-0-0") && !t.painted("sources-lit"));
    t.answer('c', Ok(&["es-419"]));
    let mark = t.cx.debug_bounds("sources-lit").unwrap().center();
    assert!(t.cx.debug_bounds("source-0-2").unwrap().contains(&mark));
}

/// CA-160.6: sin ninguna de los preferidos, al terminar lleva la primera.
#[gpui::test]
fn the_download_lead_takes_the_first_one_at_the_end(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = vec![source('a', "👤 9 English"), source('b', "👤 5 Latino")];
    open_download(&mut t, streams);
    t.tested(2);
    t.answer('a', Ok(&["eng"]));
    assert!(!t.painted("sources-lit"));
    t.answer('b', Err(TorrentError::NotFound));
    assert!(t.painted("sources-lit"));
}

/// CA-160.1, CA-160.3 y CA-160.7: los filtros son los de «Elegir fuente», no se guardan en el
/// perfil, y si ocultan todas se dice.
#[gpui::test]
fn download_filters_last_until_the_panel_closes(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(2)));
    let streams = ["👤 9 1080p English", "👤 8 720p English", "👤 7 English"];
    let streams = "abc".chars().zip(streams);
    open_download(&mut t, streams.map(|(of, text)| source(of, text)).collect());
    assert!(t.painted("sources-filters-open"));
    let saved = |t: &mut Checks<'_>| t.cx.update(|_, cx| ActiveLibrary::source_prefs(cx).tab);
    let before = saved(&mut t);
    t.answer('a', Ok(&["eng"]));
    t.answer('b', Ok(&["eng"]));
    pick(&[sources::quality_key(1080).leak()], t.cx);
    assert!(t.painted("source-0-0") && !t.painted("source-0-1"));
    pick(&[sources::quality_key(1080).leak()], t.cx);
    pick(&[ENGLISH_TAB], t.cx);
    assert_eq!(saved(&mut t), before);

    t.movie.update(t.cx, |movie, cx| {
        movie.tab = Some(SourceTab::Languages(vec![Language::Japanese]));
        movie.auto_test(cx);
        cx.notify();
    });
    t.cx.run_until_parked();
    assert!(t.painted("sources-nothing-matches"));
    click("sources/filters/show-all", t.cx);
    assert!(t.painted("source-0-0") && t.painted("source-0-1"));
}

/// CA-160.8: con el motor apagado se puede activar desde el panel.
#[gpui::test]
fn the_engine_can_be_turned_on_from_the_download_panel(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    open_download(&mut t, vec![source('a', "👤 9")]);
    assert!(t.painted("sources-engine-off"));
    click("sources/engine", t.cx);
    // Antes sale el aviso de siempre: el motor sigue apagado.
    assert!(!t.engine.is_on());
    let panel = t.movie.read_with(t.cx, |movie, _| movie.torrents.clone());
    let state = panel.read_with(t.cx, |panel, _| panel.engine().clone());
    assert_eq!(state, crate::torrent_panel::Engine::Asking);
    panel.update(t.cx, |panel, cx| panel.accept(cx));
    t.cx.run_until_parked();
    assert!(!t.painted("sources-engine-off"));
}

/// CA-140.7: sin motor no se prueba ningún torrent, y al encenderlo sí.
#[gpui::test]
fn downloads_do_not_turn_the_engine_on(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    open_download(&mut t, vec![source('a', "👤 9")]);
    assert!(t.engine.tested.lock().unwrap().is_empty());
    t.turn_on();
    assert_eq!(t.tested(1), hashes("a"));
}

/// CA-140.8: cerrar cancela, y Reproducir vuelve a abrir la lista de siempre.
#[gpui::test]
fn closing_the_download_panel_cancels_its_tests(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    open_download(&mut t, vec![source('a', "👤 9")]);
    t.tested(1);
    t.movie.update(t.cx, |movie, cx| movie.dismiss_sources(cx));
    t.until("la cancelación", |t| {
        t.engine.cancelled.load(Ordering::SeqCst) == 1
    });
    t.open(None, vec![source('a', "👤 9")]);
    assert!(t.painted("source-0-0") && !t.painted("sources-sizes"));
}

/// CA-140.6: una lista HLS que responde no sale, y se dice.
#[gpui::test]
fn hls_sources_are_left_out_and_counted(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    open_download(&mut t, vec![source('a', "👤 9")]);
    t.answer('a', Ok(&["eng"]));
    assert!(t.painted("source-0-0") && !t.painted("sources-hls"));
    t.movie.update(t.cx, |movie, cx| {
        for probe in movie.checks.probes.values_mut() {
            probe.hls = true;
        }
        movie.streams.forget();
        cx.notify();
    });
    t.cx.run_until_parked();
    assert!(!t.painted("source-0-0") && t.painted("sources-hls"));
}

/// CA-168.3: las del primer grupo se prueban y van antes, aunque otras tengan más semillas.
#[gpui::test]
fn sources_being_tested_go_before_the_rest(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(2)));
    let mut streams: Vec<_> = "abc".chars().map(|of| source(of, "👤 3 Latino")).collect();
    streams.extend("mn".chars().map(|of| source(of, "👤 258 Spanish")));
    t.open(LATINO, streams);
    assert_eq!(t.tested(2), hashes("ab"));
    assert!(t.painted("source-loading-subtitles-0-0"));
    above("source-0-0", "source-0-4", t.cx);
}

/// Entra con latino y, detrás, inglés.
fn latino_and_english(t: &mut Checks<'_>) {
    let preferences = domain::Preferences {
        audio: Some(domain::AudioPreference::Language(Language::SpanishLatam)),
        additional: vec![domain::AudioPriority {
            audio: domain::AudioPreference::Language(Language::English),
            subtitles: None,
            alternative: None,
        }],
        ..Default::default()
    };
    prefers(preferences, t.cx);
}

/// Si la fila señalada es `row`.
fn lit_row(t: &mut Checks<'_>, row: &'static str) -> bool {
    let mark = t.cx.debug_bounds("sources-lit").unwrap().center();
    t.cx.debug_bounds(row).unwrap().contains(&mark)
}

/// CA-168.2 y CA-168.3: un «español» sin precisar que responde antes ni se mezcla ni se propone.
#[gpui::test]
fn a_fast_plain_spanish_is_neither_mixed_nor_proposed(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(
        LATINO,
        vec![source('f', "👤 90 Spanish"), source('a', "👤 5 Latino")],
    );
    t.tested(2);
    t.answer('f', Ok(&["spa"]));
    t.answer('a', Ok(&["es-419"]));
    above("source-0-1", "sources-vague", t.cx);
    above("sources-vague", "source-0-0", t.cx);
    assert!(lit_row(&mut t, "source-0-1"));
}

/// CA-168.6: su idioma se sigue comprobando y, si es uno elegido, pasa al primer grupo.
#[gpui::test]
fn a_checked_plain_spanish_moves_to_the_first_group(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(
        LATINO,
        vec![source('f', "👤 90 Spanish"), source('a', "👤 5 Latino")],
    );
    assert!(t.painted("sources-vague"));
    t.tested(2);
    t.answer('f', Ok(&["es-419"]));
    assert!(!t.painted("sources-vague"));
    assert!(t.painted("source-0-0"));
}

/// CA-168.6: las ocultas no se prueban solas y, al ocultarlas, las que esperaban se cancelan.
#[gpui::test]
fn hidden_sources_are_not_tested(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    speaks(LATINO, t.cx);
    click(sources::TRIGGER, t.cx);
    t.movie.update(t.cx, |movie, _| movie.hidden.spanish = true);
    t.arrive(vec![
        source('f', "👤 90 Spanish"),
        source('a', "👤 5 Latino"),
    ]);
    assert_eq!(t.tested(1), hashes("a"));
}

/// CA-167.2: siguiendo el perfil, la rapidez no pasa por delante del idioma.
#[gpui::test]
fn a_faster_second_language_does_not_go_first(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    latino_and_english(&mut t);
    click(sources::TRIGGER, t.cx);
    t.arrive(vec![
        source('f', "👤 90 English"),
        source('a', "👤 5 Latino"),
    ]);
    t.tested(2);
    t.answer('f', Ok(&["eng"]));
    t.answer('a', Ok(&["es-419"]));
    above("source-0-1", "source-0-0", t.cx);
    assert!(lit_row(&mut t, "source-0-1"));
}

/// CA-167.6: al descargar van primero los del perfil, en su orden, aunque otro responda antes, y
/// el interruptor empieza apagado.
#[gpui::test]
fn downloads_follow_the_order_of_the_profile(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    latino_and_english(&mut t);
    click(download::TRIGGER, t.cx);
    t.arrive(vec![
        source('f', "👤 90 English"),
        source('a', "👤 5 Latino"),
        source('c', "👤 4 French"),
    ]);
    t.tested(3);
    t.answer('c', Ok(&["fra"]));
    // La propuesta se pone con la primera preferida que responde y ya no cambia (CA-160.6).
    t.answer('a', Ok(&["es-419"]));
    t.answer('f', Ok(&["eng"]));
    above("source-0-1", "source-0-0", t.cx);
    above("source-0-0", "source-0-2", t.cx);
    click(sources::FILTERS, t.cx);
    let follows = t.movie.read_with(t.cx, |movie, _| {
        movie.filtering.as_ref().map(|draft| draft.follows)
    });
    assert_eq!(follows, Some(false));
}

/// CA-168.3: un enlace directo en «español» sin precisar que responde no evita que se pruebe el
/// latino, ni se propone por delante.
#[gpui::test]
fn a_plain_spanish_link_does_not_stand_in_for_latino(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(1)));
    let mut link = stream(StreamSource::Url("https://example.invalid/1".into()));
    link.description = "Spanish".into();
    let alive = checks::Link::Alive(Duration::from_millis(50));
    let key = checks::LinkKey::from(&link.source);
    speaks(LATINO, t.cx);
    click(sources::TRIGGER, t.cx);
    t.movie.update(t.cx, |movie, _| {
        movie.checks.links.insert(key, alive);
    });
    t.arrive(vec![link, source('a', "👤 5 Latino")]);
    assert_eq!(t.tested(1), hashes("a"));
    assert!(lit_row(&mut t, "source-0-1"));
    t.answer('a', Ok(&["es-419"]));
    assert!(lit_row(&mut t, "source-0-1"));
}

/// CA-168.6: una oculta que resulta ser latina entra en la lista y se prueba.
#[gpui::test]
fn a_hidden_source_found_to_be_latino_is_tested(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    speaks(LATINO, t.cx);
    click(sources::TRIGGER, t.cx);
    t.movie.update(t.cx, |movie, _| movie.hidden.spanish = true);
    t.arrive(vec![
        source('f', "👤 90 Spanish"),
        source('a', "👤 5 Latino"),
    ]);
    assert_eq!(t.tested(1), hashes("a"));
    // Al terminar la prueba, se comprueba el idioma de la oculta.
    t.answer('a', Err(TorrentError::NotFound));
    t.answer('f', Ok(&["es-419"]));
    assert_eq!(t.tested(2), hashes("af"));
    assert!(t.painted("source-0-0"));
}

/// CA-122.3 y CA-167.2: la más rápida lo dice aunque la propuesta sea de un idioma anterior.
#[gpui::test]
fn the_fastest_is_named_even_if_another_language_goes_first(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    latino_and_english(&mut t);
    click(sources::TRIGGER, t.cx);
    t.arrive(vec![
        source('f', "👤 90 English"),
        source('a', "👤 5 Latino"),
    ]);
    t.tested(2);
    t.answer('f', Ok(&["eng"]));
    t.answer('a', Ok(&["es-419"]));
    let table = t.movie.update(t.cx, |movie, cx| {
        let key = movie.table_key(cx);
        let StreamsState::Ready(found) = &mut movie.streams else {
            panic!("sin fuentes");
        };
        found.table(key, &movie.checks)
    });
    let fastest: Vec<_> = (table.rows.iter().filter(|row| row.fastest))
        .map(|row| row.id)
        .collect();
    assert_eq!(fastest, [(0, 0)]);
    assert_eq!(table.lead, Some(("Primera de la lista", (0, 1))));
}

/// CA-161.1: si la propuesta cambia sin que se mueva ninguna fila, el foco va con ella.
#[gpui::test]
fn the_focus_follows_a_proposal_that_moves_no_rows(cx: &mut TestAppContext) {
    let t = setup(cx, true);
    speaks(LATINO, t.cx);
    click(sources::TRIGGER, t.cx);
    let streams = vec![source('a', "👤 0 Latino"), source('f', "👤 90 Spanish")];
    t.movie.update(t.cx, |movie, cx| {
        let addon = |name: &str| AddonStreams {
            addon: name.into(),
            result: Ok(vec![]),
        };
        movie.streams = report(vec![addon("Uno"), addon("Dos")]);
        movie.unanswered = vec![0, 1];
        movie.answered(0, Ok(streams), cx);
    });
    t.cx.run_until_parked();
    focus_is("sources/row/0-0", t.cx);
    t.movie
        .update(t.cx, |movie, cx| movie.answered(1, Ok(vec![]), cx));
    t.cx.run_until_parked();
    focus_is("sources/row/0-1", t.cx);
}

/// CA-167.2: un enlace directo en el segundo idioma del perfil no evita que se pruebe el primero.
#[gpui::test]
fn a_link_in_the_second_language_does_not_stand_in_for_the_first(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(1)));
    latino_and_english(&mut t);
    click(sources::TRIGGER, t.cx);
    let mut link = stream(StreamSource::Url("https://example.invalid/1".into()));
    link.description = "English".into();
    let alive = checks::Link::Alive(Duration::from_millis(50));
    let key = checks::LinkKey::from(&link.source);
    t.movie.update(t.cx, |movie, _| {
        movie.checks.links.insert(key, alive);
    });
    t.arrive(vec![link, source('a', "👤 5 Latino")]);
    assert_eq!(t.tested(1), hashes("a"));
}

/// CA-158.1: las pruebas empiezan con el primer addon que responde, sin esperar a los demás.
#[gpui::test]
fn a_slow_addon_does_not_hold_the_tests(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    click(sources::TRIGGER, t.cx);
    t.movie.update(t.cx, |movie, cx| {
        let addon = |name: &str| AddonStreams {
            addon: name.into(),
            result: Ok(vec![]),
        };
        movie.streams = report(vec![addon("Uno"), addon("Dos")]);
        movie.unanswered = vec![0, 1];
        movie.answered(0, Ok(vec![source('a', "👤 9")]), cx);
    });
    assert_eq!(t.tested(1), hashes("a"));
    t.movie.update(t.cx, |movie, cx| {
        movie.answered(1, Ok(vec![source('b', "👤 5")]), cx);
    });
    assert_eq!(t.tested(2), hashes("ab"));
}

/// CA-140.7: elegir un torrent con el motor apagado pide encenderlo y sigue con la descarga.
#[gpui::test]
fn choosing_a_torrent_to_download_asks_for_the_engine(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    open_download(&mut t, vec![source('a', "👤 9")]);
    click("sources/row/0-0", t.cx);
    let saving = |t: &mut Checks<'_>| t.movie.read_with(t.cx, |movie, _| movie.saving.is_some());
    assert!(!saving(&mut t) && !t.engine.is_on());
    let panel = t.movie.read_with(t.cx, |movie, _| movie.torrents.clone());
    panel.update(t.cx, |panel, cx| panel.accept(cx));
    t.cx.run_until_parked();
    assert!(saving(&mut t) && !t.played());
}

/// CA-175.9 a CA-175.12: reabrir o recargar la lista no olvida la que no respondió.
#[test]
fn reopening_or_reloading_the_list_keeps_what_did_not_answer() {
    use crate::movie_view::checks::{Checks, Link, LinkKey};
    let url = |name: &str| Stream {
        source: StreamSource::Url(name.into()),
        ..http()
    };
    let key = |name: &str| LinkKey::Url(name.into());
    let mut checks = Checks::default();
    checks.links.insert(key("a"), Link::Silent);
    checks.links.insert(key("b"), Link::Alive(Duration::ZERO));
    let checks = checks.known_good();
    assert_eq!(checks.link(&url("a")), Some(Link::Silent));
    assert_eq!(checks.link(&url("b")), Some(Link::Alive(Duration::ZERO)));
    let checks = checks.restarted();
    assert_eq!(checks.link(&url("a")), Some(Link::Silent));
    assert_eq!(checks.link(&url("b")), None);
}

/// HU-183: un enlace con las pistas a medio leer no se da por bueno al reabrir la lista: se
/// vuelve a probar entero.
#[test]
fn a_link_with_unread_tracks_is_not_kept_as_good() {
    use crate::movie_view::checks::{Check, Checks, Link, LinkKey};
    let key = |url: &str| LinkKey::Url(url.into());
    let mut checks = Checks::default();
    for url in ["a", "b"] {
        checks.links.insert(key(url), Link::Alive(Duration::ZERO));
    }
    checks.states.insert(key("a"), Check::Checking);
    let kept = checks.known_good();
    assert!(!kept.links.contains_key(&key("a")) && kept.links.contains_key(&key("b")));
}
