//! La ficha en «Televisión», a 1920 × 1080 (HU-178).

use super::*;
use crate::movie_view::ficha::START;
use crate::theme;
use application::DisplayMode;
use gpui::{px, size};

/// 22 px de letra con el interlineado de GPUI.
const SMALLEST_LINE: f32 = 22. * 1.6;

/// Pone la ventana como la deja el catálogo en «Televisión».
fn television(cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(1920.), px(1080.)));
    cx.update(|window, _| {
        window.set_rem_size(px(theme::BASE_REM * theme::scale(DisplayMode::Television)));
        window.refresh();
    });
}

fn tv<'a>(cx: &'a mut TestAppContext) -> Lookup<'a> {
    let torrents = Torrents::new(Arc::new(TestEngine::default()));
    let mut it = fake_page(cx, &[(1, Some(2))], Default::default(), None, torrents);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, cx| {
        movie.set_mode(DisplayMode::Television, cx);
        movie.detail.set_for_test(sample_details(0, 2));
        movie.search(cx);
    });
    television(it.cx);
    it.cx.run_until_parked();
    it.checked();
    it.advance(1);
    it
}

fn press(key: &str, it: &mut Lookup) {
    it.cx.simulate_keystrokes(key);
    it.cx.run_until_parked();
}

fn bounds(selector: &'static str, it: &mut Lookup) -> Bounds<Pixels> {
    it.cx.debug_bounds(selector).expect(selector)
}

/// CA-178.2.
#[gpui::test]
fn the_remote_goes_from_play_to_download_to_the_other_version(cx: &mut TestAppContext) {
    let mut it = tv(cx);
    focus_is(START, it.cx);
    for (key, at) in [
        ("right", download::TRIGGER),
        ("right", sources::TRIGGER),
        ("right", crate::widgets::add_to_panel::TRIGGER),
    ] {
        press(key, &mut it);
        focus_is(at, it.cx);
    }
    for (key, at) in [
        ("left", sources::TRIGGER),
        ("left", download::TRIGGER),
        ("left", START),
    ] {
        press(key, &mut it);
        focus_is(at, it.cx);
    }
    press("down", &mut it);
    it.cx.update(|window, cx| {
        let related = ["movie/more/10", "movie/more/11"];
        assert!(related.iter().any(|key| input::is_focused(key, window, cx)));
    });
}

fn click_focus(key: &str, it: &mut Lookup) {
    it.cx
        .update(|window, cx| input::focus_for_test(key, window, cx));
    it.cx.run_until_parked();
}

/// CA-178.3.
#[gpui::test]
fn the_panel_is_walked_up_and_down_and_back_returns_to_the_other_version(cx: &mut TestAppContext) {
    let mut it = tv(cx);
    click_focus(sources::TRIGGER, &mut it);
    press("enter", &mut it);
    let top = bounds("sources-lit", &mut it).top();
    press("down", &mut it);
    let below = bounds("sources-lit", &mut it).top();
    assert!(below > top, "{top:?} {below:?}");
    press("up", &mut it);
    assert_eq!(bounds("sources-lit", &mut it).top(), top);
    press("escape", &mut it);
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, it.cx);
    press("enter", &mut it);
    press("enter", &mut it);
    assert_eq!(it.loads(), 1);
}

/// CA-178.1 y CA-178.4.
#[gpui::test]
fn the_sheet_and_its_panel_keep_the_television_sizes(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let mut source = http();
    source.name = "1080p Latino".into();
    let answered = source.clone();
    movie.update(cx, |movie, cx| {
        movie.set_mode(DisplayMode::Television, cx);
        // Un nombre que no cabe en una línea: no encoge, parte en dos.
        let mut details = sample_details(0, 0);
        details.title.name = "Un nombre larguísimo que no cabe en una sola línea de la tele".into();
        movie.detail.set_for_test(details);
        movie.search_live = true;
        movie.streams = ready(vec![source]);
        cx.notify();
    });
    television(cx);
    cx.run_until_parked();
    super::sheet::responded(&movie, &[answered], cx);
    // La píldora que se ve, no su envoltorio con el aire del anillo.
    for selector in ["face-Reproducir", "face-Descargar", "face-Agregar a"] {
        let face = cx.debug_bounds(selector).expect(selector).size;
        assert!(face.height >= px(64.), "{selector}: {face:?}");
    }
    let add = cx.debug_bounds("face-Agregar a").expect("+").size;
    assert_eq!(add.width, add.height, "«+» sigue redondo");
    let title = cx
        .debug_bounds("sheet-title")
        .expect("sheet-title")
        .size
        .height;
    assert!(title >= px(2. * 80. * 1.1), "{title:?}");
    for selector in ["badge-label", "movie-other-label"] {
        let height = cx.debug_bounds(selector).expect(selector).size.height;
        assert!(height >= px(SMALLEST_LINE), "{selector}: {height:?}");
    }
    let flag = cx
        .debug_bounds("badge-flag")
        .expect("badge-flag")
        .size
        .width;
    assert!(flag >= px(24.) && flag <= px(28.), "{flag:?}");
    let audio = cx.debug_bounds("badge-audio").expect("badge-audio");
    let label = cx.debug_bounds("badge-label").expect("badge-label");
    assert!(label.right() <= audio.right() && label.bottom() <= audio.bottom());
}

/// CA-178.1 y CA-178.3: filas grandes y ningún texto del panel por debajo de 22 px.
#[gpui::test]
fn the_panel_keeps_the_television_sizes(cx: &mut TestAppContext) {
    let mut it = tv(cx);
    click_focus(sources::TRIGGER, &mut it);
    press("enter", &mut it);
    // Una fila mide 3,25 rem: con él, el menor texto del panel (0,75 rem) no baja de 22 px.
    let row = bounds("source-0-0", &mut it).size.height;
    assert!(row / 3.25 * 0.75 >= px(22.), "{row:?}");
    // La enfocada, con sus datos, no pega el texto a sus bordes.
    let lit = bounds("source-0-0", &mut it);
    let data = bounds("sources-detail", &mut it);
    let air = lit.bottom() - data.bottom();
    assert!(air >= px(8.), "{lit:?} {data:?}");
    let panel = bounds("sources-panel", &mut it);
    assert_eq!(panel.right(), px(1920.));
    assert!(panel.size.width < px(960.), "{panel:?}");
    // Un panel lateral de la altura de la ventana, no una tarjeta (CA-179.6).
    // Llena la ficha entera; la página de prueba tiene un botón encima, el catálogo no.
    let sheet = bounds("sources-scrim", &mut it);
    assert_eq!(panel.size.height, sheet.size.height);
    let height = it.cx.update(|window, _| window.viewport_size().height);
    assert_eq!(panel.bottom(), height);
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    let bottom = sheet::text_bottom(it.cx);
    assert!(bottom > 2. / 3. && bottom < 1., "{bottom}");
}
