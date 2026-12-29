//! Los idiomas del perfil (HU-167) y el español sin precisar en su grupo (HU-168), con un perfil
//! guardado en SQLite.

use super::*;
use application::{ManageProfiles, ManageSettings, SourcePrefs};
use domain::{AudioPreference, Preferences};
use infra_store::SqliteStore;

const SPANISH: &str = "sources/group/spanish";
const UNKNOWN: &str = "sources/group/unknown";

struct Profile(ManageSettings, domain::ProfileId);

impl Profile {
    fn new() -> Self {
        let store = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let id = ManageProfiles::new(store.clone()).create("Ana").unwrap().id;
        Self(ManageSettings::new(store), id)
    }

    /// Entra con esos audios, en orden.
    fn speaks(&self, audios: &[Language], cx: &mut VisualTestContext) {
        let preferences = Preferences {
            audio: audios.first().copied().map(AudioPreference::Language),
            additional: (audios.iter().skip(1))
                .map(|&language| domain::AudioPriority {
                    audio: AudioPreference::Language(language),
                    subtitles: None,
                    alternative: None,
                })
                .collect(),
            ..Default::default()
        };
        prefers(preferences, cx);
        let settings = self.0.clone();
        let id = self.1;
        cx.update(|_, cx| {
            let library = cx.global_mut::<ActiveLibrary>();
            if let Some(session) = &mut library.0 {
                session.profile = id;
                session.settings = Some(settings);
            }
        });
    }

    fn saved(&self) -> SourcePrefs {
        self.0.source_prefs(self.1).unwrap().unwrap_or_default()
    }
}

fn shown(selector: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(selector).is_some()
}

/// Una en latino, una en «español» a secas y una que no dice su idioma.
fn three_groups() -> Vec<Stream> {
    ["👤 5 Latino", "👤 90 Spanish", "👤 1"].map(seeded).into()
}

/// CA-168.4 y CA-168.5: se oculta con ratón y teclado, el foco se queda y el perfil lo recuerda.
#[gpui::test]
fn a_hidden_group_keeps_its_title_and_is_remembered(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let profile = Profile::new();
    profile.speaks(&[Language::SpanishLatam], cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(three_groups()), cx);
    above("source-0-0", "sources-vague", cx);
    above("sources-vague", "source-0-1", cx);
    above("source-0-1", "sources-unknown", cx);

    click(SPANISH, cx);
    focus_is(SPANISH, cx);
    assert!(shown("sources-vague", cx) && !shown("source-0-1", cx));
    assert!(profile.saved().hidden.spanish);
    assert_eq!(profile.saved().tab, None);

    cx.simulate_keystrokes("escape enter");
    update_sources(&page, ready(three_groups()), cx);
    assert!(shown("sources-vague", cx) && !shown("source-0-1", cx));
    cx.simulate_keystrokes("down");
    focus_is(SPANISH, cx);
    cx.simulate_keystrokes("enter");
    focus_is(SPANISH, cx);
    assert!(shown("source-0-1", cx));
    assert!(!profile.saved().hidden.spanish);
}

/// CA-168.4: con todo oculto siguen los títulos, sin «No hay fuentes con estos filtros».
#[gpui::test]
fn with_every_group_hidden_the_titles_stay(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let profile = Profile::new();
    profile.speaks(&[Language::SpanishLatam], cx);
    click(sources::TRIGGER, cx);
    let streams: Vec<_> = ["👤 90 Spanish", "👤 1"].map(seeded).into();
    update_sources(&page, ready(streams), cx);
    click(SPANISH, cx);
    click(UNKNOWN, cx);
    focus_is(UNKNOWN, cx);
    assert!(shown("sources-vague", cx) && shown("sources-unknown", cx));
    assert!(!shown("source-0-0", cx) && !shown("source-0-1", cx));
    assert!(!shown("sources-nothing-matches", cx));
    cx.simulate_keystrokes("enter");
    focus_is(UNKNOWN, cx);
    assert!(shown("source-0-1", cx));
}

/// CA-168.4: si el grupo desaparece, el foco pasa al título que ocupa su sitio.
#[gpui::test]
fn the_focus_of_a_group_that_goes_away_takes_its_place(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let profile = Profile::new();
    profile.speaks(&[Language::SpanishLatam], cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(three_groups()), cx);
    click(SPANISH, cx);
    let mut left = three_groups();
    left.remove(1);
    update_sources(&page, ready(left), cx);
    focus_is(UNKNOWN, cx);
}

/// CA-168.2: la recordada de un grupo oculto no sale; si se ve su grupo, va la primera.
#[gpui::test]
fn the_remembered_source_of_a_hidden_group_does_not_show(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let profile = Profile::new();
    profile.speaks(&[Language::SpanishLatam], cx);
    click(sources::TRIGGER, cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.last_source = ReadSource::new((0, 0), &three_groups()[1])
            .fingerprint()
            .map(sources::Remembered::Last);
    });
    update_sources(&page, ready(three_groups()), cx);
    above("source-0-1", "source-0-0", cx);
    above("source-0-0", "sources-unknown", cx);
    assert!(!shown("sources-vague", cx));

    movie.update(cx, |movie, cx| {
        movie.toggle_group(sources::Group::Spanish, cx)
    });
    cx.run_until_parked();
    assert!(!shown("source-0-1", cx) && shown("sources-vague", cx));
}

/// CA-167.3 a CA-167.5: el interruptor marca los del perfil o «Todos», y se guarda aunque los
/// idiomas sean los mismos.
#[gpui::test]
fn the_switch_follows_the_profile(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let profile = Profile::new();
    let audios = [Language::SpanishLatam, Language::English];
    profile.speaks(&audios, cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    chosen(&page, &audios, cx);
    assert!(shown("sources-chip-profile", cx));
    above("source-0-1", "source-0-0", cx);

    // Apagarlo marca «Todos»; encenderlo, los del perfil.
    click(sources::FILTERS, cx);
    focus_is(sources::PROFILE, cx);
    let draft = |cx: &mut VisualTestContext| {
        page.read_with(cx, |page, cx| {
            let draft = page.movie.read(cx).filtering.clone().unwrap();
            (draft.follows, draft.tab.languages().to_vec())
        })
    };
    click(sources::PROFILE, cx);
    assert_eq!(draft(cx), (false, vec![]));
    click(sources::PROFILE, cx);
    assert_eq!(draft(cx), (true, audios.to_vec()));
    // Desmarcar un idioma lo apaga y conserva los demás.
    click(ENGLISH_TAB, cx);
    assert_eq!(draft(cx), (false, vec![Language::SpanishLatam]));
    click(ENGLISH_TAB, cx);
    click(APPLY, cx);
    // Los mismos idiomas, ya como selección propia: sin icono.
    assert_eq!(
        profile.saved().tab.unwrap().languages(),
        [Language::SpanishLatam, Language::English]
    );
    assert!(!shown("sources-chip-profile", cx));
    // Una selección propia no ordena por idioma: vuelven a ir por semillas.
    above("source-0-0", "source-0-1", cx);

    pick(&[sources::PROFILE], cx);
    assert_eq!(profile.saved().tab, None);
    assert!(shown("sources-chip-profile", cx));
    above("source-0-1", "source-0-0", cx);

    // CA-167.4: un cambio del perfil se nota al volver a abrir.
    cx.simulate_keystrokes("escape");
    profile.speaks(&[Language::English], cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    chosen(&page, &[Language::English], cx);
}

/// CA-167.3: sin idiomas en el perfil no hay interruptor.
#[gpui::test]
fn without_profile_languages_there_is_no_switch(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    Profile::new().speaks(&[], cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    click(sources::FILTERS, cx);
    assert!(shown("sources-filter-panel", cx) && !shown(sources::PROFILE, cx));
}

/// CA-168.5 y AD-208: la ✕ no guarda «Todos» al plegar, y aplicar idiomas conserva los pliegues.
#[gpui::test]
fn folding_and_applying_keep_each_other(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let profile = Profile::new();
    profile.speaks(&[Language::SpanishLatam], cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(three_groups()), cx);
    click("sources/filters/chip/languages", cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.toggle_group(sources::Group::Spanish, cx)
    });
    assert_eq!(profile.saved().tab, None);
    assert!(profile.saved().hidden.spanish);

    pick(&[LATINO_TAB], cx);
    assert!(profile.saved().tab.is_some());
    assert!(profile.saved().hidden.spanish);
}
