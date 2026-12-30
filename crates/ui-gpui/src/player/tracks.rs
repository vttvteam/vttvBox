use super::controls::{Command, TRACKS_DIALOG as TRACKS};
use super::view::PlayerView;
use crate::input::{self, Spot};
use crate::movie_view::labels;
use crate::screens::library::ActiveLibrary;
use crate::theme;
use crate::widgets::icon;
use crate::widgets::selectable::marked;
use crate::widgets::{
    button::{button, square},
    text_field::{Submit, TextField},
};
use application::{Track, preferred_subtitle};
use domain::Language;
use gpui::{
    AnyElement, Context, FontWeight, ScrollHandle, SharedString, Window, accesskit::Toggled, div,
    prelude::*, px, rems,
};

use super::monitor::Monitor;
use crate::widgets::icon::glyph;
use application::{Adjustment, Aspect, MediaMenu};

/// Texto de una opción y de su nota en el panel de Televisión (rem).
const TV_TEXT: f32 = 1.5;
const TV_NOTE: f32 = 1.2;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Root,
    Video,
    Audio,
    Subs,
    Speed,
    Aspect,
    Torrent,
    Download,
    Upload,
    Delay,
    Scale,
    More,
    Style,
    Stats,
}
impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Root => "Ajustes",
            Self::Audio => "Audio",
            Self::Subs => "Subtítulos",
            Self::Video => "Video",
            Self::Speed => "Velocidad",
            Self::Aspect => "Relación de aspecto",
            Self::Torrent => "Torrent",
            Self::Download => "Límite de descarga",
            Self::Upload => "Límite de subida",
            Self::Delay => "Sincronización",
            Self::Scale => "Tamaño",
            Self::More => "Más idiomas",
            Self::Style => "Estilo",
            Self::Stats => "Estadísticas",
        }
    }
    fn parent(self) -> Self {
        match self {
            Self::Download | Self::Upload => Self::Torrent,
            Self::Delay | Self::Scale => Self::Style,
            Self::More | Self::Style => Self::Subs,
            _ => Self::Root,
        }
    }
    fn key(self) -> String {
        format!("player/menu/{}", self.title())
    }
}
#[derive(Default)]
pub(super) struct Tracks {
    pub(super) open: bool,
    pub(super) scroll: ScrollHandle,
    page: Page,
    custom: Option<gpui::Entity<TextField>>,
    invalid: bool,
    refreshed: Option<std::time::Instant>,
}
impl Tracks {
    pub(super) fn refresh_due(&mut self, now: std::time::Instant) -> bool {
        if self.refreshed.is_some_and(|last| {
            now.saturating_duration_since(last) < std::time::Duration::from_millis(400)
        }) {
            return false;
        }
        self.refreshed = Some(now);
        true
    }
    pub(super) fn reset(&mut self) {
        self.scroll = ScrollHandle::new();
        self.page = Page::Root;
    }
    fn enter(&mut self, page: Page, cx: &mut Context<PlayerView>) {
        self.page = page;
        self.invalid = false;
        self.custom = matches!(page, Page::Download | Page::Upload).then(|| {
            let field = cx.new(|cx| {
                let mut f = TextField::new("player/custom-rate", "Otro valor (MB/s)", cx);
                f.dialog = Some(TRACKS);
                f
            });
            cx.subscribe(&field, |view, _, _: &Submit, cx| apply_custom(view, cx))
                .detach();
            field
        });
        self.scroll = ScrollHandle::new();
        input::focus_initial(cx);
        cx.notify();
    }
    pub(super) fn back(&mut self, cx: &mut Context<PlayerView>) -> bool {
        let old = self.page;
        if old == Page::Root {
            return false;
        }
        self.enter(old.parent(), cx);
        input::refocus(old.key(), cx);
        true
    }
}
#[derive(Clone, Copy)]
enum Action {
    Open(Page),
    Adjust(Adjustment),
    Audio(u32),
    Sub(Option<u32>),
    /// Un idioma de otra fuente, por su puesto en el menú.
    Dub(usize),
    Monitor,
    Limit(bool, u32),
}
impl Action {
    fn run(self, v: &mut PlayerView, cx: &mut Context<PlayerView>) {
        match self {
            Self::Open(page) => return v.tracks.enter(page, cx),
            Self::Adjust(a) => v.player.adjust(a),
            Self::Audio(id) => v.pick_audio(id, cx),
            Self::Sub(id) => v.pick_subtitle(id, cx),
            // Quien abre la fuente cierra el panel.
            Self::Dub(index) => return v.pick_dub(index, cx),
            Self::Monitor => {
                Monitor::toggle(cx);
                cx.notify();
                return;
            }
            Self::Limit(up, n) => {
                if let Some(t) = v.player.transfer() {
                    t.limit(up, std::num::NonZeroU32::new(n))
                }
            }
        }
        v.tracks.back(cx);
    }
}
struct Rows<'a, 'b> {
    items: Vec<AnyElement>,
    scroll: &'a ScrollHandle,
    cx: &'a mut Context<'b, PlayerView>,
    initial: bool,
    /// Ninguna fila es la elegida: el foco empieza en la primera.
    first: bool,
    television: bool,
}
impl Rows<'_, '_> {
    fn note(&mut self, text: impl Into<SharedString>) {
        self.items.push(
            div()
                .flex_shrink_0()
                .p_2()
                .text_sm()
                .text_color(theme::text_secondary())
                .child(text.into())
                .into_any_element(),
        );
    }
    fn push(&mut self, el: gpui::Stateful<gpui::Div>, action: Action, selected: bool) {
        let i = self.items.len();
        let key = match action {
            Action::Open(p) => p.key(),
            Action::Audio(id) => format!("player/audio/{id}"),
            Action::Sub(Some(id)) => format!("player/sub/{id}"),
            Action::Sub(None) => "player/sub/off".into(),
            Action::Dub(index) => format!("player/dub/{index}"),
            _ => format!("player/choice/{i}"),
        };
        let mut spot = Spot::new(key).in_dialog(TRACKS).in_list(self.scroll, i);
        let start = selected || matches!(action, Action::Open(_) | Action::Monitor);
        if !self.initial && (start || self.first) {
            spot = spot.initial();
            self.initial = true;
        }
        // En Televisión, opciones grandes (CA-190.5).
        let el = el.when(self.television, |el| {
            el.py(rems(0.9)).text_size(rems(TV_TEXT))
        });
        self.items.push(
            input::clickable(el.flex_shrink_0(), spot, self.cx, move |v, _, _, cx| {
                action.run(v, cx)
            })
            .into_any_element(),
        );
    }
    fn option(&mut self, label: String, selected: bool, action: Action) {
        self.push(
            marked(("choice", self.items.len()), label, selected),
            action,
            selected,
        )
    }
    /// El punto del elegido, o su sitio, para que los textos queden alineados.
    fn dot(on: bool) -> gpui::Div {
        div()
            .size(rems(0.375))
            .flex_none()
            .rounded_full()
            .when(on, |dot| dot.bg(theme::ivory()))
    }
    fn line(&self, label: String, note: Option<String>) -> gpui::Div {
        let size = if self.television { TV_NOTE } else { 0.75 };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(label)
            .children(note.map(|note| {
                div()
                    .text_size(rems(size))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme::text_secondary())
                    .child(note)
            }))
    }
    fn row(&self, spoken: String) -> gpui::Stateful<gpui::Div> {
        div()
            .id(("menu", self.items.len()))
            .role(gpui::accesskit::Role::Button)
            .aria_label(spoken)
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .text_sm()
            .hover(|s| s.bg(theme::hover()))
    }
    /// Una pista o un idioma: con su punto si es el elegido (CA-190.1).
    fn choice(&mut self, label: String, note: Option<String>, selected: bool, action: Action) {
        let spoken = match &note {
            Some(note) => format!("{label}, {note}"),
            None => label.clone(),
        };
        let line = self.line(label, note).when(selected, |line| {
            line.debug_selector(|| "selected-label".into())
        });
        let el = self
            .row(spoken)
            .when(selected, |el| el.font_weight(FontWeight::SEMIBOLD))
            .child(Self::dot(selected))
            .child(line);
        // Otra fuente no es una pista que esté puesta o quitada: es un botón.
        let state = if selected {
            Toggled::True
        } else {
            Toggled::False
        };
        let el = match action {
            Action::Dub(_) => el,
            _ => el.aria_toggled(state),
        };
        self.push(el, action, selected)
    }
    /// Lleva a otra página, sin icono y alineada con las pistas.
    fn entry(&mut self, page: Page, note: Option<String>) {
        let spoken = match &note {
            Some(note) => format!("{}, {note}", page.title()),
            None => page.title().into(),
        };
        let el = self
            .row(spoken)
            .child(Self::dot(false))
            .child(self.line(page.title().into(), note))
            .child(glyph(icon::CHEVRON_RIGHT, theme::text_secondary()).size_4());
        self.push(el, Action::Open(page), false);
    }
    fn separator(&mut self) {
        self.items.push(
            div()
                .flex_shrink_0()
                .h(px(1.))
                .mx_2()
                .my_1()
                .bg(theme::border())
                .into_any_element(),
        );
    }
    fn link(&mut self, page: Page, ico: &'static [u8], value: String) {
        let label = page.title();
        let el = div()
            .id(("menu", self.items.len()))
            .role(gpui::accesskit::Role::Button)
            .aria_label(format!("{label} {value}"))
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(theme::surface_2()))
            .child(glyph(ico, theme::text()).size_4())
            .child(div().flex_1().child(label))
            .child(
                div()
                    .min_w_0()
                    .max_w(px(135.))
                    .truncate()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(value),
            )
            .child(glyph(icon::CHEVRON_RIGHT, theme::text_secondary()).size_4());
        self.push(el, Action::Open(page), false);
    }
    fn summary(&mut self, m: &MediaMenu) {
        let Some(v) = &m.video else { return };
        let mut parts = vec![format!("{} × {}", v.width, v.height)];
        if let Some(f) = v.fps {
            parts.push(format!("{} fps", decimal(f)))
        }
        if let Some(b) = m.bitrate {
            parts.push(format!("{} Mbps", decimal(b / 1e6)))
        }
        let mut card = div()
            .flex_shrink_0()
            .p_3()
            .rounded_lg()
            .bg(theme::surface_2())
            .text_sm()
            .text_color(theme::text_secondary())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::ivory())
                            .child(format!("{}p", v.height)),
                    )
                    .children(m.hdr.iter().map(|h| {
                        div()
                            .rounded_md()
                            .px_2()
                            .text_xs()
                            .bg(theme::ivory())
                            .text_color(theme::on_ivory())
                            .child(h.clone())
                    }))
                    .children(v.codec.iter().map(|c| {
                        div()
                            .rounded_md()
                            .px_2()
                            .text_xs()
                            .bg(theme::border())
                            .text_color(theme::text())
                            .child(c.to_uppercase())
                    })),
            )
            .child(parts.join(" · "));
        if let Some(a) = &m.audio {
            card = card.child(a.clone())
        }
        self.items.push(card.into_any_element());
    }
}
fn decimal(n: f64) -> String {
    format!("{n:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn ratio(a: Aspect) -> &'static str {
    match a {
        Aspect::Fit => "Ajustar",
        Aspect::Fill => "Rellenar",
        Aspect::Wide => "16:9",
        Aspect::Standard => "4:3",
    }
}
fn selected(tracks: &[Track], fallback: &str) -> String {
    tracks
        .iter()
        .position(|t| t.selected)
        .and_then(|i| track_labels(tracks).get(i).cloned())
        .unwrap_or_else(|| fallback.into())
}
fn apply_custom(view: &mut PlayerView, cx: &mut Context<PlayerView>) {
    let Some(field) = &view.tracks.custom else {
        return;
    };
    if let Some(n) = application::parse_limit(field.read(cx).text()) {
        Action::Limit(view.tracks.page == Page::Upload, n).run(view, cx)
    } else {
        view.tracks.invalid = true;
        cx.notify();
    }
}
fn limit(n: Option<u32>) -> String {
    n.map_or_else(
        || "Sin límite".into(),
        |n| format!("{} MB/s", application::format_limit(n)),
    )
}
fn transfer_rows(rows: &mut Rows, page: Page, view: &PlayerView, m: &MediaMenu) {
    let Some(t) = view.player.transfer() else {
        return;
    };
    let s = t.snapshot();
    if page == Page::Torrent {
        let metric = |name: &'static str, value: String| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_shrink_0()
                .px_2()
                .py_1()
                .text_sm()
                .child(div().text_color(theme::text_secondary()).child(name))
                .child(value)
                .into_any_element()
        };
        if let Some((d, u, p)) = s.rates {
            rows.items
                .push(metric("Descarga", format!("{} MB/s", decimal(d))));
            rows.items
                .push(metric("Subida", format!("{} MB/s", decimal(u))));
            rows.items.push(metric("Pares conectados", p.to_string()));
        }
        if let Some(n) = m.buffer {
            let secs = n.max(0.).round() as u64;
            rows.items.push(metric(
                "Búfer",
                format!("{} min {:02} s", secs / 60, secs % 60),
            ));
        }
        if let Some((used, max)) = s.cache {
            rows.items.push(metric(
                "Caché",
                format!(
                    "{} de {} GiB",
                    decimal(used as f64 / 1073741824.),
                    decimal(max as f64 / 1073741824.)
                ),
            ));
            if max > 0 {
                rows.items.push(
                    div()
                        .mx_2()
                        .h(px(4.))
                        .flex_shrink_0()
                        .bg(theme::border())
                        .rounded_full()
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(theme::ivory())
                                .w(gpui::relative(used.min(max) as f32 / max as f32)),
                        )
                        .into_any_element(),
                );
            }
        }
        rows.items.push(
            div()
                .flex_shrink_0()
                .h(px(1.))
                .my_2()
                .bg(theme::border())
                .into_any_element(),
        );
        rows.link(Page::Download, icon::ARROW_DOWN, limit(s.limits[0]));
        rows.link(Page::Upload, icon::ARROW_UP, limit(s.limits[1]));
    } else {
        let up = page == Page::Upload;
        let mut rates = vec![0, 500000, 1000000, 2000000, 5000000, 10000000];
        if let Some(n) = s.limits[usize::from(up)]
            && !rates.contains(&n)
        {
            rates.push(n);
            rates.sort_unstable();
        }
        for n in rates {
            rows.option(
                limit((n != 0).then_some(n)),
                s.limits[usize::from(up)].unwrap_or(0) == n,
                Action::Limit(up, n),
            )
        }
    }
}
fn root(rows: &mut Rows, view: &PlayerView, m: &MediaMenu) {
    rows.summary(m);
    rows.link(
        Page::Video,
        icon::VIDEO,
        m.video
            .as_ref()
            .map_or_else(String::new, |v| format!("{}p", v.height)),
    );
    rows.link(
        Page::Audio,
        icon::VOLUME,
        selected(&view.info.audio_tracks, ""),
    );
    rows.link(
        Page::Subs,
        icon::CAPTIONS,
        selected(&view.info.subtitle_tracks, "Desactivados"),
    );
    rows.link(
        Page::Speed,
        icon::GAUGE,
        m.speed
            .map_or_else(String::new, |s| format!("{}×", decimal(s))),
    );
    rows.link(Page::Aspect, icon::MAXIMIZE, ratio(m.aspect).into());
    if let Some(t) = view.player.transfer() {
        rows.link(
            Page::Torrent,
            icon::ARROW_DOWN,
            t.snapshot()
                .rates
                .map_or_else(String::new, |(d, _, _)| format!("{} MB/s", decimal(d))),
        )
    }
    rows.link(
        Page::Stats,
        icon::SLIDERS,
        if Monitor::open(rows.cx) {
            "Activo".into()
        } else {
            String::new()
        },
    );
}
fn options(rows: &mut Rows, view: &PlayerView, m: &MediaMenu, page: Page) {
    match page {
        Page::Root => root(rows, view, m),
        Page::Torrent | Page::Download | Page::Upload => transfer_rows(rows, page, view, m),
        Page::Audio => audio(rows, view),
        Page::Subs => subtitles(rows, view, m),
        Page::More => {
            let tracks = &view.info.subtitle_tracks;
            let main = main_subtitles(view);
            for (t, label) in tracks.iter().zip(track_labels(tracks)) {
                if !main.iter().any(|shown| shown.id == t.id) {
                    rows.choice(label, None, t.selected, Action::Sub(Some(t.id)))
                }
            }
        }
        Page::Style => {
            rows.link(
                Page::Delay,
                icon::SLIDERS,
                m.delay
                    .map_or_else(String::new, |n| format!("{} s", decimal(n))),
            );
            rows.link(
                Page::Scale,
                icon::CAPTIONS,
                m.scale
                    .map_or_else(String::new, |n| format!("{} %", decimal(n * 100.))),
            )
        }
        Page::Stats => {
            rows.summary(m);
            if Monitor::offered(rows.cx) {
                rows.option(
                    "Monitor de recursos".into(),
                    Monitor::open(rows.cx),
                    Action::Monitor,
                )
            } else {
                rows.note("Monitor de recursos desactivado en Rendimiento.")
            }
        }
        Page::Speed | Page::Scale | Page::Delay => {
            let values: &[f64] = match page {
                Page::Delay => &[-2., -1., -0.5, -0.25, 0., 0.25, 0.5, 1., 2.],
                _ => &[0.5, 0.75, 1., 1.25, 1.5, 2.],
            };
            for &n in values {
                let (label, current, a) = match page {
                    Page::Delay => (
                        format!("{} s", decimal(n)),
                        m.delay,
                        Adjustment::SubtitleDelay(n),
                    ),
                    Page::Scale => (
                        format!("{} %", decimal(n * 100.)),
                        m.scale,
                        Adjustment::SubtitleScale(n),
                    ),
                    _ => (format!("{}×", decimal(n)), m.speed, Adjustment::Speed(n)),
                };
                rows.option(label, current == Some(n), Action::Adjust(a))
            }
        }
        Page::Aspect => {
            for a in [Aspect::Fit, Aspect::Fill, Aspect::Wide, Aspect::Standard] {
                rows.option(
                    ratio(a).into(),
                    m.aspect == a,
                    Action::Adjust(Adjustment::Aspect(a)),
                )
            }
        }
        Page::Video => {
            rows.summary(m);
            if m.variants.len() > 1 {
                rows.option(
                    "Automática".into(),
                    m.selected.is_none(),
                    Action::Adjust(Adjustment::Video(None)),
                );
                for &(id, h) in &m.variants {
                    rows.option(
                        format!("{h}p"),
                        m.selected == Some(id),
                        Action::Adjust(Adjustment::Video(Some(id))),
                    )
                }
            } else {
                rows.note("Sin otras calidades disponibles.")
            }
        }
    }
}
fn audio(rows: &mut Rows, view: &PlayerView) {
    let tracks = &view.info.audio_tracks;
    if tracks.is_empty() {
        rows.note("Sin pistas de audio.")
    }
    let inferred = match tracks.as_slice() {
        [track]
            if track.title.is_none()
                && Language::of_track(track.lang.as_deref(), None).is_none() =>
        {
            view.source_language
        }
        _ => None,
    };
    let spoken =
        |t: &Track| inferred.or_else(|| Language::of_track(t.lang.as_deref(), t.title.as_deref()));
    for (t, label) in tracks.iter().zip(track_labels(tracks)) {
        let mut label = inferred.map_or(label, |language| labels::short(language).to_owned());
        if view.original.is_some() && spoken(t) == view.original {
            label.push_str(" · original");
        }
        rows.choice(label, None, t.selected, Action::Audio(t.id))
    }
    // Solo los idiomas que el archivo no trae (CA-190.1).
    let held: Vec<_> = tracks.iter().filter_map(spoken).collect();
    let missing = |language: Language| {
        !held.contains(&language)
            && !(language == Language::Spanish
                && held
                    .iter()
                    .any(|of| Language::SPANISH_VARIANTS.contains(of)))
    };
    let others: Vec<_> = (view.dubs.iter().enumerate())
        .filter(|(_, dub)| missing(dub.language))
        .collect();
    if !others.is_empty() {
        rows.separator();
    }
    for (index, dub) in others {
        let note = match &dub.quality {
            Some(quality) => format!("Otra fuente · {quality}"),
            None => "Otra fuente".into(),
        };
        let label = labels::short(dub.language).to_owned();
        rows.choice(label, Some(note), false, Action::Dub(index))
    }
}

/// Los subtítulos a mano (CA-191.1): uno por idioma del perfil y, si es otro, el que se ve.
fn main_subtitles(view: &PlayerView) -> Vec<&Track> {
    let tracks = &view.info.subtitle_tracks;
    let selected = tracks.iter().find(|t| t.selected);
    let mut main: Vec<&Track> = Vec::new();
    for language in view.subtitle_languages() {
        let same = selected.filter(|t| {
            Language::of_track(t.lang.as_deref(), t.title.as_deref()) == Some(language)
        });
        let found = same.or_else(|| {
            let id = preferred_subtitle(tracks, language)?;
            tracks.iter().find(|t| t.id == id)
        });
        if let Some(found) = found.filter(|t| !main.iter().any(|shown| shown.id == t.id)) {
            main.push(found);
        }
    }
    if let Some(selected) = selected.filter(|t| !main.iter().any(|shown| shown.id == t.id)) {
        main.push(selected);
    }
    main
}

fn subtitles(rows: &mut Rows, view: &PlayerView, m: &MediaMenu) {
    let tracks = &view.info.subtitle_tracks;
    let off = !tracks.iter().any(|t| t.selected);
    rows.choice("Desactivados".into(), None, off, Action::Sub(None));
    let main = main_subtitles(view);
    for t in &main {
        let language = Language::of_track(t.lang.as_deref(), t.title.as_deref());
        let label = language
            .and_then(Language::name)
            .map_or_else(|| track_label(t), str::to_owned);
        rows.choice(label, None, t.selected, Action::Sub(Some(t.id)))
    }
    rows.separator();
    if tracks.len() > main.len() {
        rows.entry(Page::More, None);
    }
    // Predeterminado es lo guardado en Configuración.
    let usual = ActiveLibrary::playback_defaults(rows.cx);
    let same = |now: Option<f64>, usual: f64| now.is_none_or(|now| (now - usual).abs() < 1e-6);
    let plain = same(m.scale, f64::from(usual.scale) / 100.)
        && same(m.delay, f64::from(usual.delay) / 1000.);
    let style = if plain {
        "Predeterminado"
    } else {
        "Personalizado"
    };
    rows.entry(Page::Style, Some(style.into()));
}
pub(super) fn tracks_panel(
    view: &PlayerView,
    window: &Window,
    cx: &mut Context<PlayerView>,
) -> AnyElement {
    let page = view.tracks.page;
    let scroll = &view.tracks.scroll;
    let mut list = Rows {
        items: vec![],
        scroll,
        cx,
        initial: false,
        first: page == Page::More,
        television: view.television,
    };
    options(&mut list, view, &view.player.menu(), page);
    let initial = list.initial;
    let rows = div()
        .id("tracks")
        .track_scroll(scroll)
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_1()
        .children(list.items);
    let close_spot = Spot::new("player/tracks/close").in_dialog(TRACKS);
    let source = (page == Page::Audio && view.lacks_language).then(|| {
        let button = div()
            .id("player-other-source")
            .debug_selector(|| "player-other-source".into())
            .role(gpui::accesskit::Role::Button)
            .aria_label("Elegir otra fuente")
            .flex()
            .items_center()
            .gap_2()
            .rounded_md()
            .px_2()
            .py_2()
            .cursor_pointer()
            .hover(|s| s.bg(theme::surface_2()))
            .child(glyph(icon::LAYOUT_GRID, theme::ivory()).size_4())
            .child(div().flex_1().child("Elegir otra fuente"))
            .child(glyph(icon::CHEVRON_RIGHT, theme::text_secondary()).size_4());
        div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme::border())
            .pt_2()
            .child(input::clickable(
                button,
                Spot::new("player/tracks/other").in_dialog(TRACKS),
                cx,
                |view, _, _, cx| view.choose_source(cx),
            ))
    });
    let close = input::clickable(
        square(
            "player-close-tracks",
            glyph(
                if page == Page::Root {
                    icon::CLOSE
                } else {
                    icon::ARROW_LEFT
                },
                theme::text(),
            ),
        )
        .cursor_pointer()
        .role(gpui::accesskit::Role::Button)
        .aria_label(if page == Page::Root {
            "Cerrar"
        } else {
            "Volver"
        }),
        if !initial {
            close_spot.initial()
        } else {
            close_spot
        },
        cx,
        |view, _, window, cx| view.perform(Command::Back, window, cx),
    );
    let custom = view
        .tracks
        .custom
        .as_ref()
        .filter(|_| matches!(page, Page::Download | Page::Upload))
        .map(|field| {
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_1()
                .pt_2()
                .border_t_1()
                .border_color(theme::border())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(field.clone()))
                        .child(input::clickable(
                            button("apply-rate", "Aplicar", theme::surface_2()),
                            Spot::new("player/apply-rate").in_dialog(TRACKS),
                            cx,
                            |v, _, _, cx| apply_custom(v, cx),
                        )),
                )
                .when(view.tracks.invalid, |el| {
                    el.child(div().text_sm().child("Introduce de 0,016384 a 1000 MB/s."))
                })
        });
    let television = view.television;
    input::dialog(
        TRACKS,
        div()
            .debug_selector(|| "player-tracks-panel".to_owned())
            // Un clic dentro no llega al vídeo.
            .occlude()
            .flex_shrink_0()
            .border_color(theme::border())
            .bg(theme::glass_panel())
            .map(|panel| {
                if television {
                    panel
                        .h_full()
                        .w(rems(35.))
                        .max_w(gpui::relative(0.9))
                        .border_l_1()
                        .px(rems(2.8))
                        .py(rems(2.5))
                } else {
                    panel
                        .self_end()
                        .mr_6()
                        .w(px(360.).min(window.viewport_size().width * 0.9))
                        .max_h(
                            (window.viewport_size().height * 0.73).min(
                                (window.viewport_size().height - view.upnext.band.get() - px(36.))
                                    .max(px(0.)),
                            ),
                        )
                        .rounded(px(12.))
                        .border_1()
                        .p_4()
                }
            })
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(close.debug_selector(|| "menu-back".into()))
                    .child(
                        div()
                            .debug_selector(|| "menu-title".into())
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(television, |title| title.text_size(rems(2.2)))
                            .child(page.title()),
                    ),
            )
            .child(rows)
            .children(source)
            .children(custom),
        cx,
    )
}

/// Los textos de una lista: los que coinciden se numeran, para poder distinguirlos.
fn track_labels(tracks: &[Track]) -> Vec<String> {
    let labels: Vec<_> = tracks.iter().map(track_label).collect();
    (labels.iter().enumerate())
        .map(|(n, label)| {
            let same = |labels: &[String]| labels.iter().filter(|other| *other == label).count();
            match same(&labels) {
                1 => label.clone(),
                _ => format!("{label} ({})", same(&labels[..=n])),
            }
        })
        .collect()
}

/// Texto de una pista: su idioma en español y su título, si dice algo más. Un código que no se
/// conoce se muestra tal cual. Los subtítulos de un addon llegan sin título; los del respaldo
/// llevan su origen (AD-74).
fn track_label(track: &Track) -> String {
    let title = track.title.as_deref();
    let language = Language::of_track(track.lang.as_deref(), title);
    let name = language.and_then(Language::name);
    let base = match (name, language) {
        (Some(name), Some(language)) => match title.filter(|title| !language.is_all_of(title)) {
            Some(title) => format!("{name} · {title}"),
            None => name.to_owned(),
        },
        _ => match (title, &track.lang) {
            (Some(title), Some(lang)) => format!("{title} ({lang})"),
            (Some(only), None) => only.to_owned(),
            (None, Some(only)) => only.clone(),
            (None, None) => format!("Pista {}", track.id),
        },
    };
    if track.external && title.is_none() {
        format!("{base} · del addon")
    } else {
        base
    }
}

/// Marca como elegida la pista `id` (ninguna con `None`) sin esperar al reproductor, para
/// que la lista responda al clic al instante; el reproductor confirma en su siguiente lectura.
pub(super) fn mark_selected(tracks: &mut [Track], id: Option<u32>) {
    for track in tracks {
        track.selected = Some(track.id) == id;
    }
}

#[test]
fn menu_values_are_short_and_back_returns_to_the_parent() {
    assert_eq!(decimal(59.94005994), "59,94");
    assert_eq!(decimal(1.), "1");
    assert_eq!(limit(Some(500000)), "0,5 MB/s");
    assert_eq!(limit(Some(3750000)), "3,75 MB/s");
    assert!(Page::Upload.parent() == Page::Torrent);
    assert!(Page::Delay.parent() == Page::Style);
    assert!(Page::More.parent() == Page::Subs);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track(id: u32, lang: Option<&str>, title: Option<&str>, external: bool) -> Track {
        Track {
            id,
            lang: lang.map(Into::into),
            title: title.map(Into::into),
            selected: false,
            external,
            forced: false,
            hearing_impaired: false,
            visual_impaired: false,
        }
    }

    #[test]
    fn track_labels_name_the_language_in_spanish_without_repeating_it() {
        for (lang, title, external, expected) in [
            (Some("eng"), None, false, "Inglés"),
            (Some("spa"), Some("Español"), false, "Español"),
            (Some("spa"), Some("Latino"), false, "Español (Latino)"),
            (
                Some("spa"),
                Some("Español (LAT)"),
                false,
                "Español (Latino)",
            ),
            (Some("spa"), Some("Castellano"), false, "Español (España)"),
            (
                Some("es-ES"),
                Some("Español de España"),
                false,
                "Español (España)",
            ),
            (None, Some("Latino"), false, "Español (Latino)"),
            (Some("fre"), Some("French"), false, "Francés"),
            (Some("eng"), Some("SDH"), false, "Inglés · SDH"),
            (
                Some("spa"),
                Some("Latino 5.1"),
                false,
                "Español (Latino) · Latino 5.1",
            ),
            (
                Some("es-419"),
                Some("OpenSubtitles"),
                true,
                "Español (Latino) · OpenSubtitles",
            ),
            (Some("fra"), None, true, "Francés · del addon"),
            (Some("tlh"), None, false, "tlh"),
            (Some("tlh"), Some("Klingon"), false, "Klingon (tlh)"),
            (Some("und"), None, false, "und"),
            (None, Some("Surround"), false, "Surround"),
            (None, None, false, "Pista 3"),
        ] {
            assert_eq!(track_label(&track(3, lang, title, external)), expected);
        }
    }

    #[test]
    fn tracks_with_the_same_text_are_numbered() {
        let latin = |id| track(id, Some("es-419"), Some("OpenSubtitles"), true);
        let english = track(2, Some("eng"), None, false);
        assert_eq!(
            track_labels(&[latin(1), english, latin(3)]),
            [
                "Español (Latino) · OpenSubtitles (1)",
                "Inglés",
                "Español (Latino) · OpenSubtitles (2)",
            ]
        );
    }

    #[test]
    fn marking_a_track_selects_only_that_one_and_none_clears_all() {
        let mut tracks = vec![track(1, None, None, false), track(2, None, None, false)];
        mark_selected(&mut tracks, Some(2));
        assert_eq!(
            tracks.iter().map(|t| t.selected).collect::<Vec<_>>(),
            [false, true]
        );
        mark_selected(&mut tracks, None);
        assert!(tracks.iter().all(|t| !t.selected));
    }
}
