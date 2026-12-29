//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

mod filters;
mod look;

use crate::input::{self, Spot, nav::Dir};
use crate::movie_view::MovieView;
use crate::movie_view::checks::{self, Check, Checks, Link, LinkKey};
use crate::movie_view::download::{self, Download};
use crate::movie_view::labels::{self, Label};
use crate::screens::mascot::{self, Mascot, Scene, mascot};
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{button, named};
use crate::widgets::icon;
use crate::widgets::language_flag;
use crate::widgets::side_panel::{SidePanel, fading_list};
use application::{Connection, ReadSource, ReadSources, SourceTab, StreamsReport, TabSources};
use domain::{Language, Stream, StreamSource};
pub(crate) use filters::{ALL_LANGUAGES, Chip, Draft, Order, order_key, quality_key};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Element, ElementId, FontWeight,
    GlobalElementId, InspectorElementId, LayoutId, Pixels, Point, ScrollHandle, SharedString,
    Window, canvas, div, point, prelude::*, px, rems,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Nombre del diálogo de fuentes.
pub(crate) const DIALOG: &str = "sources";
/// Botón que lo abre, al que vuelve el foco.
pub(crate) const TRIGGER: &str = "movie/play";
/// Idiomas de la lista (CA-66.1) y el botón que los abre.
const TABS: &str = "sources/tab/";
/// Botón que abre «Filtros y orden» (HU-156). Va con la clave de los idiomas: al llegar más
/// fuentes, la lista no le quita el foco.
pub(crate) const FILTERS: &str = "sources/tab/open";
/// Alto de una fila, en rem; van pegadas.
const ROW: f32 = 2.75;
const ROW_GAP: f32 = 0.;
/// Filas pintadas de más por arriba y por abajo de lo que se ve: la flecha llega a la contigua, y
/// absorben los textos que hay entre filas.
const OVERDRAW: usize = 4;

/// Tras moverse las filas, cuánto se ignora un clic que no caiga en la fila bajo el puntero.
pub(crate) const CLICK_GRACE: Duration = Duration::from_millis(500);

/// Posición del addon y del stream dentro de su respuesta: identifica una fila aunque se mueva.
pub(crate) type RowId = (usize, usize);

/// Clave de foco de una fila.
pub(crate) fn row_key((addon, stream): RowId) -> String {
    format!("sources/row/{addon}-{stream}")
}

/// Botón «Comprobar idioma» de una fila.
pub(crate) fn check_key((addon, stream): RowId) -> String {
    format!("sources/check/{addon}-{stream}")
}

/// La opción de un idioma o, sin él, «Todas».
pub(crate) fn tab_key(language: Option<Language>) -> String {
    match language {
        None => format!("{TABS}all"),
        Some(language) => format!("{TABS}{}", language.code()),
    }
}

fn language_name(language: Language) -> &'static str {
    language.name().unwrap_or("Otro idioma")
}

/// Las filas que se ven, contadas desde `top` píxeles del principio de la lista.
fn in_view(top: f32, height: f32, rem: f32) -> std::ops::Range<usize> {
    let pitch = (ROW + ROW_GAP) * rem;
    let top = top.max(0.);
    (top / pitch).floor() as usize..((top + height) / pitch).ceil() as usize
}

/// Si el texto no dice todo el audio que trae: nada, o «multi audio».
pub(crate) fn unsaid(stream: &Stream) -> bool {
    stream.many_dubs() || stream.languages().is_empty()
}

/// Si la fila lleva el botón de comprobar (CA-65.2).
fn checkable(source: &ReadSource, state: Option<&Check>) -> bool {
    matches!(source.stream.source, StreamSource::Torrent(_))
        && !matches!(state, Some(Check::Known(_)))
        && source.unsaid()
}

/// Lo que la lista pintó la última vez, para que no salte al llegar más fuentes (AD-80).
#[derive(Default)]
pub(crate) struct Listing {
    rows: Vec<RowId>,
    /// Hijo de la lista que ocupaba cada fila: entre los dos grupos hay textos.
    slots: Vec<usize>,
    /// La fuente de la tarjeta y cuándo pasó a ser otra.
    card: Option<RowId>,
    card_moved_at: Option<Instant>,
    /// Se decía que ninguna es del idioma de la pestaña: esa línea también mueve filas.
    notice: bool,
    /// Las que no habían respondido.
    failed: Vec<RowId>,
    /// Dónde estaba el puntero al abrir: quieto ahí no cuenta como haber tocado la lista.
    pointer: Option<Point<Pixels>>,
    moves: u64,
    /// La persona movió el foco, desplazó la lista o puso el puntero sobre una fila.
    touched: bool,
    /// Fila que estaba bajo el puntero en el último cambio.
    hovered: Option<RowId>,
    /// Fila bajo el puntero ahora: su texto completo sale al pie.
    pointed: Option<RowId>,
    /// Última vez que cambiaron de sitio las filas que ya se veían.
    moved_at: Option<Instant>,
    /// Tras «Aplicar», el foco vuelve a los filtros y no a la primera fila.
    keep_focus: bool,
}

/// Fila que debe seguir a `y` píxeles del borde de arriba de la lista.
#[derive(Clone, Copy)]
pub(crate) struct Anchor {
    row: RowId,
    y: Pixels,
}

impl Listing {
    /// La persona cambió de pestaña: lo siguiente es una lista nueva, y un clic recién movidas las
    /// filas no cuenta.
    pub(crate) fn reorder(&mut self, now: Instant) {
        *self = Self {
            moved_at: Some(now),
            ..Self::default()
        };
    }

    /// El foco ya tiene destino: la lista que se rehace no lo mueve.
    pub(crate) fn keep_focus(&mut self) {
        self.keep_focus = true;
    }

    /// Se llama antes de pintar `rows`, con las medidas del fotograma anterior todavía en
    /// `scroll`; `slots` es el hijo de la lista que ocupa cada una, y `failed`, las que no
    /// respondieron. Con `covered`, los idiomas
    /// están en su lugar y el foco no se toca.
    pub(crate) fn sync(
        &mut self,
        (card, rows): (Option<RowId>, Vec<RowId>),
        (slots, notice, failed): (Vec<usize>, bool, Vec<RowId>),
        scroll: &ScrollHandle,
        covered: bool,
        window: &Window,
        cx: &mut App,
    ) -> Option<Anchor> {
        let pointer = window.mouse_position();
        let opened_at = *self.pointer.get_or_insert(pointer);
        let card_changed = self.card != card;
        if card_changed && self.card.is_some() {
            self.card_moved_at = Some(cx.background_executor().now());
        }
        self.card = card;
        if !card_changed && self.rows == rows && self.slots == slots && self.notice == notice {
            return None;
        }
        let same_notice = self.notice == notice;
        self.notice = notice;
        let had_failed = std::mem::replace(&mut self.failed, failed);
        // Con el consentimiento del motor encima, o en una pestaña, no se quita el foco.
        let on_top = !covered
            && input::last_dialog(cx) == Some(DIALOG)
            && !std::mem::take(&mut self.keep_focus)
            && !input::focused(window, cx).is_some_and(|key| key.starts_with(TABS));
        // Al abrir, el foco va a la tarjeta o, sin ella, a la primera fila.
        let first = (card.as_ref().or(rows.first()))
            .filter(|_| on_top && (card_changed || self.rows != rows));
        if self.rows.is_empty() {
            self.moves = input::moves(cx);
            if let Some(&first) = first {
                input::refocus(row_key(first), cx);
            }
            (self.rows, self.slots) = (rows, slots);
            return None;
        }
        let view = scroll.bounds();
        let offset = scroll.offset().y;
        let on_screen = |i: usize| {
            let mut bounds = scroll.bounds_for_item(self.slots[i])?;
            bounds.origin.y += offset;
            Some(bounds)
        };
        let old = 0..self.rows.len();
        let hovered = (pointer != opened_at && view.contains(&pointer))
            .then(|| {
                old.clone()
                    .find(|&i| on_screen(i).is_some_and(|row| row.contains(&pointer)))
            })
            .flatten();
        self.touched |= hovered.is_some() || offset != px(0.) || input::moves(cx) != self.moves;
        // El foco en el botón de una fila cuenta como el de la fila, y como haberla tocado.
        let on_check = old
            .clone()
            .find(|&i| input::is_focused(&check_key(self.rows[i]), window, cx));
        self.touched |= on_check.is_some();
        let anchor = if self.touched {
            let focused = on_check.or_else(|| {
                old.clone()
                    .find(|&i| input::is_focused(&row_key(self.rows[i]), window, cx))
            });
            // Un foco que se dejó fuera de la vista no manda: se queda quieta la primera que se ve.
            // Ni el que se fue a otra pestaña.
            let visible = |i: usize| {
                on_screen(i)
                    .is_some_and(|row| row.bottom() > view.top() && row.top() < view.bottom())
            };
            // La que se acaba de apartar tampoco: seguirla movería la lista (CA-122.5).
            let stays = |&i: &usize| {
                let row = &self.rows[i];
                // La que pasó a la tarjeta conserva el foco.
                card == Some(*row)
                    || rows.contains(row)
                        && (!self.failed.contains(row) || had_failed.contains(row))
            };
            if on_top
                && let Some(i) = focused.filter(|i| !stays(i))
                && let Some(next) = (i + 1..self.rows.len()).chain((0..i).rev()).find(stays)
            {
                input::refocus(row_key(self.rows[next]), cx);
            }
            let listed = |&i: &usize| rows.contains(&self.rows[i]) && stays(&i);
            hovered
                .filter(listed)
                .or(focused.filter(|&i| visible(i)).filter(listed))
                .or_else(|| old.clone().find(|&i| visible(i) && listed(&i)))
                .and_then(|i| {
                    Some(Anchor {
                        row: self.rows[i],
                        y: on_screen(i)?.top() - view.top(),
                    })
                })
        } else {
            if let Some(&first) = first {
                input::refocus(row_key(first), cx);
            }
            None
        };
        self.hovered = hovered.map(|i| self.rows[i]);
        if !(same_notice && rows.starts_with(&self.rows) && slots.starts_with(&self.slots)) {
            self.moved_at = Some(cx.background_executor().now());
        }
        (self.rows, self.slots) = (rows, slots);
        anchor
    }

    /// Si la persona ya tocó la lista: entonces la fila que mira no se mueve al llegar más.
    pub(crate) fn touched(&self) -> bool {
        self.touched
    }

    /// Fila bajo el puntero.
    pub(crate) fn pointed(&self) -> Option<RowId> {
        self.pointed
    }

    /// Un clic recién movida la lista pudo apuntarse a otra fuente. El teclado y el mando
    /// siguen a la fila enfocada y no se filtran.
    fn point(&mut self, row: RowId, over: bool) {
        if over {
            self.pointed = Some(row);
        } else if self.pointed == Some(row) {
            self.pointed = None;
        }
    }

    fn stale_click(&self, event: &ClickEvent, row: RowId, now: Instant) -> bool {
        let moved_at = if self.card == Some(row) {
            self.card_moved_at
        } else if self.hovered == Some(row) {
            None
        } else {
            self.moved_at
        };
        matches!(event, ClickEvent::Mouse(_))
            && moved_at.is_some_and(|at| now.duration_since(at) < CLICK_GRACE)
    }
}

/// En qué punto está la búsqueda de fuentes.
pub(crate) enum StreamsState {
    /// Buscando, sin ninguna respuesta todavía.
    Loading,
    /// No se pudo buscar.
    Failed {
        /// Texto que se muestra.
        message: String,
        /// Si sirve de algo reintentar.
        retryable: bool,
    },
    /// Con respuestas, aunque falten addons.
    Ready(Found),
}

impl StreamsState {
    /// Cambió algo de lo comprobado: las filas se vuelven a leer.
    pub(crate) fn forget(&mut self) {
        if let Self::Ready(found) = self {
            found.table = None;
        }
    }
}

/// Lo que respondieron los addons y sus filas. Leer el texto de cada fuente es lo caro de la
/// lista: se lee una vez por informe. Las filas se rehacen además con cada comprobación.
pub(crate) struct Found {
    /// Respuestas de los addons hasta ahora.
    pub(crate) report: StreamsReport,
    read: Option<ReadSources>,
    table: Option<(TableKey, Rc<Table>)>,
}

impl From<StreamsReport> for Found {
    fn from(report: StreamsReport) -> Self {
        Self {
            report,
            read: None,
            table: None,
        }
    }
}

/// De qué depende la tabla además del informe y de lo comprobado.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TableKey {
    /// Idiomas elegidos.
    pub tab: SourceTab,
    /// Idioma de audio del perfil.
    pub profile: Option<Language>,
    /// Idioma original del título (HU-62).
    pub original: Option<Language>,
    /// Idioma de subtítulos del perfil.
    pub subtitles: Option<Language>,
    /// Lo del idioma está encendido en Configuración (HU-61).
    pub languages: bool,
    /// La fuente que va la primera (HU-75).
    pub last: Option<Remembered>,
    /// Las que no respondieron van al final de toda la lista (HU-124).
    pub discard: bool,
    /// Las que respondieron van por rapidez: con la prueba encendida, no al comprobar solo
    /// los enlaces directos.
    pub by_speed: bool,
    /// Se elige qué descargar (HU-140), con el motor de torrents encendido o no.
    pub download: Option<bool>,
    /// Solo las de esas calidades; ninguna son todas (CA-156.2).
    pub qualities: Vec<u16>,
    /// El orden elegido (CA-156.4).
    pub order: Order,
    /// Falta algún addon por responder.
    pub searching: bool,
}

/// La huella de una fuente ya usada y de dónde viene (HU-75).
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Remembered {
    /// La última con la que se vio esto mismo.
    Last(String),
    /// La del episodio anterior: se busca otro archivo de su torrent.
    Before(String),
}

impl Remembered {
    fn is(&self, source: &ReadSource) -> bool {
        match self {
            Self::Last(print) => source.fingerprint().as_ref() == Some(print),
            Self::Before(print) => source.same_pack(print),
        }
    }

    /// Lo que dice la tarjeta.
    const fn title(&self) -> &'static str {
        match self {
            Self::Last(_) => "Última usada",
            Self::Before(_) => "Misma que el episodio anterior",
        }
    }

    /// Lo que dice su fila.
    const fn label(&self) -> &'static str {
        match self {
            Self::Last(_) => "La última que usaste",
            Self::Before(_) => "Como el episodio anterior",
        }
    }
}

/// Las filas de la pestaña elegida y las cuentas de las pestañas.
#[derive(Default)]
pub(crate) struct Table {
    /// La fuente destacada, que no se repite en las filas, y por qué lo es.
    pub card: Option<(&'static str, Source)>,
    /// Las calidades que hay, de mayor a menor; 0 son las que no la dicen.
    pub present: Vec<u16>,
    /// Primero las de la pestaña y, detrás, las que no dicen su idioma.
    pub rows: Vec<Source>,
    /// Cuántas son de la pestaña.
    pub shown: usize,
    /// Cuántas van en el primer grupo: las de la pestaña y la recordada, que puede no serlo.
    top: usize,
    /// Desde qué fila van las que se apartan al final por no responder (CA-122.4).
    quiet: usize,
    /// Todas las fuentes, se vean o no.
    pub total: usize,
    /// La tarjeta espera a que responda un enlace directo.
    checking: bool,
    /// Idiomas que declara alguna, de más a menos fuentes.
    pub counts: Vec<(Language, usize)>,
    /// Las del idioma del perfil y de los elegidos que ninguna declara tal cual.
    own: Vec<(Language, usize)>,
    /// Al descargar, lo que no está en las filas.
    tested: Tested,
}

/// Las fuentes que no se ofrecen para descargar (HU-140).
#[derive(Default)]
struct Tested {
    /// Se están probando o esperan turno.
    pending: usize,
    /// Se pueden probar y no se ha pedido.
    left: usize,
    /// Respondieron y son HLS.
    hls: usize,
    /// Hay torrents que el motor apagado no deja probar.
    torrents: bool,
}

impl Table {
    fn count(&self, language: Option<Language>) -> usize {
        match language {
            None => self.total,
            Some(language) => (self.own.iter().chain(&self.counts))
                .find(|(of, _)| *of == language)
                .map_or(0, |&(_, count)| count),
        }
    }

    /// La de la tarjeta y las de las filas.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Source> {
        (self.card.iter().map(|(_, source)| source)).chain(&self.rows)
    }

    /// Las que no respondieron, estén donde estén.
    pub(crate) fn failed(&self) -> Vec<RowId> {
        self.all()
            .filter(|source| source.link.is_some_and(Link::failed))
            .map(|source| source.id)
            .collect()
    }

    /// Si, ya con todas las respuestas, ninguna fuente trae los idiomas elegidos (CA-66.4).
    pub(crate) fn none_in(&self, tab: &SourceTab, searching: bool) -> bool {
        !tab.languages().is_empty() && !searching && self.shown == 0 && self.total > 0
    }

    /// El hijo de la lista que ocupa cada fila: entre los dos primeros grupos,
    /// uno con el aviso de `notice` y el título, y otro antes de las que no respondieron.
    pub(crate) fn slots(&self, notice: bool) -> Vec<usize> {
        let between = usize::from(notice || self.top < self.quiet);
        (0..self.rows.len())
            .map(|i| {
                let titles = if i < self.top { 0 } else { between };
                i + titles + usize::from(i >= self.quiet)
            })
            .collect()
    }
}

impl Found {
    /// Da el informe para añadir respuestas y olvida lo calculado con el anterior.
    pub(crate) fn edit(&mut self) -> &mut StreamsReport {
        self.table = None;
        self.read = None;
        &mut self.report
    }

    /// Filas que hay que mostrar para `key`, que se calculan solo si cambió algo.
    pub(crate) fn table(&mut self, key: TableKey, checks: &Checks) -> Rc<Table> {
        if let Some((of, table)) = &self.table
            && *of == key
        {
            return table.clone();
        }
        if let Some(engine_on) = key.download {
            return self.download_table(key, engine_on, checks);
        }
        let report = &*self.read.get_or_insert_with(|| self.report.read());
        let known = |stream: &Stream| checks::known(&checks.states, stream);
        let mut rows = report.in_tab(&key.tab, &known);
        let shown = rows.shown.len();
        // Las de todos los idiomas: las opciones no cambian al elegir uno.
        let mut present: Vec<u16> = (report.in_tab(&SourceTab::All, &known).shown.iter())
            .map(|source| bucket(source.resolution))
            .collect();
        present.sort_unstable_by(|a, b| b.cmp(a));
        present.dedup();
        for group in [&mut rows.shown, &mut rows.unknown] {
            group.retain(|source| chosen_quality(&key.qualities, source));
        }
        // En cada grupo, el orden elegido o, sin él, de la más rápida a la más lenta; las demás
        // conservan su orden (CA-122.5 y CA-156.4).
        for group in [&mut rows.shown, &mut rows.unknown] {
            group.sort_by_key(|source| {
                let link = checks.link(&source.stream);
                let speed = match key.by_speed {
                    true => place(link, key.discard),
                    false => (
                        u8::from(!key.discard && link.is_some_and(Link::failed)),
                        Duration::ZERO,
                    ),
                };
                (speed, key.order.rank(source))
            });
        }
        let failed = |source: &ReadSource| checks.link(&source.stream).is_some_and(Link::failed);
        let last = pin_last(&mut rows, key.last.as_ref(), |source| {
            key.discard || !failed(source)
        });
        let mut quiet = Vec::new();
        for group in [&mut rows.shown, &mut rows.unknown] {
            let (out, stay) = std::mem::take(group)
                .into_iter()
                .partition(|source| key.discard && failed(source));
            *group = stay;
            let mut out: Vec<_> = out;
            quiet.append(&mut out);
        }
        let links = || (rows.shown.iter().chain(&rows.unknown)).map(|s| checks.link(&s.stream));
        let fastest = key.by_speed.then(|| fastest(links())).flatten();
        let counts = if key.languages {
            report.language_counts(&known)
        } else {
            Vec::new()
        };
        let own = (key.profile.iter().chain(key.tab.languages()))
            .filter(|&&language| !counts.iter().any(|&(of, _)| of == language))
            .map(|&language| {
                let rows = report.in_tab(&SourceTab::language(language), &known);
                (language, rows.shown.len())
            })
            .collect();
        let top = rows.shown.len();
        let quiet_from = top + rows.unknown.len();
        let mut sources: Vec<Source> = rows
            .shown
            .into_iter()
            .chain(rows.unknown)
            .chain(quiet)
            .map(|source| Source {
                link: checks.link(&source.stream),
                fastest: fastest.is_some() && checks.link(&source.stream) == fastest,
                last: last
                    .filter(|(id, _)| *id == source.id)
                    .map(|(_, label)| label),
                ..Source::new(source, checks::state(&checks.states, &source.stream), &key)
            })
            .collect();
        // Siempre que se pueda: si apareciera después, empujaría la lista que se mira.
        let card = featured(&sources[..quiet_from], &key);
        let checking = card.is_none()
            && (sources[..quiet_from].iter())
                .any(|source| matches!(source.link, Some(Link::Testing { .. })));
        let (card, top, quiet_from) = match card {
            Some((title, at)) => {
                let top = top - usize::from(at < top);
                (Some((title, sources.remove(at))), top, quiet_from - 1)
            }
            None => (None, top, quiet_from),
        };
        let table = Rc::new(Table {
            card,
            present,
            shown,
            top,
            quiet: quiet_from,
            total: report.len(),
            checking,
            counts,
            own,
            tested: Tested::default(),
            rows: sources,
        });
        self.table = Some((key, table.clone()));
        table
    }

    /// Cuántas fuentes dejaría ver esa elección (CA-156.5).
    pub(crate) fn matching(&mut self, draft: &Draft, checks: &Checks) -> usize {
        let report = &*self.read.get_or_insert_with(|| self.report.read());
        let known = |stream: &Stream| checks::known(&checks.states, stream);
        let rows = report.in_tab(&draft.tab, &known);
        (rows.shown.iter().chain(&rows.unknown))
            .filter(|source| chosen_quality(&draft.qualities, source))
            .count()
    }

    /// Las que respondieron y son un archivo: primero las del idioma preferente y, dentro de cada
    /// grupo, de la más rápida a la más lenta (CA-140.3). No se quita ninguna por su idioma.
    fn download_table(&mut self, key: TableKey, engine_on: bool, checks: &Checks) -> Rc<Table> {
        let report = &*self.read.get_or_insert_with(|| self.report.read());
        let mut tested = Tested::default();
        let mut seen = HashSet::new();
        let mut alive = Vec::new();
        for source in report.in_tab(&SourceTab::All, &|_| None).shown {
            let of = LinkKey::from(&source.stream.source);
            let probe = checks.probes.get(&of).copied().unwrap_or_default();
            let testable = engine_on || matches!(of, LinkKey::Url(_));
            // Varios addons pueden dar la misma.
            if !seen.insert(of) {
                continue;
            }
            match checks.link(&source.stream) {
                Some(Link::Alive(_)) if probe.hls => tested.hls += 1,
                Some(Link::Alive(after)) => alive.push((after, probe, source)),
                Some(Link::Testing { .. }) => tested.pending += 1,
                Some(Link::Silent) => {}
                None if testable => tested.left += 1,
                None => tested.torrents = true,
            }
        }
        let preferred: Vec<_> = (key.tab.languages().iter().chain(&key.profile)).collect();
        // Lo cerca que queda del preferente que mejor sirve; 3 es de ninguno.
        let far = |source: &ReadSource| {
            let found = source.languages(checks::known(&checks.states, &source.stream));
            let far = preferred.iter().map(|language| language.distance(&found));
            far.min().unwrap_or(3)
        };
        alive.sort_by_cached_key(|&(after, _, source)| (far(source), after));
        let most = (tested.pending == 0 && alive.len() > 1)
            .then(|| alive.iter().map(|&(after, ..)| after).min())
            .flatten();
        let rows: Vec<_> = (alive.into_iter())
            .map(|(after, probe, source)| Source {
                link: Some(Link::Alive(after)),
                fastest: most == Some(after),
                // El que declara el archivo, no el texto del addon (CA-140.5).
                size: probe.size.map(size_text),
                checkable: false,
                download: true,
                ..Source::new(source, checks::state(&checks.states, &source.stream), &key)
            })
            .collect();
        let table = Rc::new(Table {
            shown: rows.len(),
            top: rows.len(),
            quiet: rows.len(),
            total: report.len(),
            rows,
            tested,
            ..Table::default()
        });
        self.table = Some((key, table.clone()));
        table
    }
}

/// Puesto de una fuente en su grupo: las que respondieron, de la más rápida a la más lenta, y las
/// demás. Sin `discard`, las que fallan van tras las probadas y antes que las otras (CA-124.3).
fn place(link: Option<Link>, discard: bool) -> (u8, Duration) {
    match link {
        Some(Link::Alive(after)) => (0, after),
        _ if discard => (1, Duration::ZERO),
        Some(link) if link.failed() => (2, Duration::ZERO),
        Some(_) => (1, Duration::ZERO),
        None => (3, Duration::ZERO),
    }
}

/// La respuesta más rápida, con dos o más y ninguna prueba pendiente (CA-122.3).
fn fastest(links: impl Iterator<Item = Option<Link>>) -> Option<Link> {
    let mut times = Vec::new();
    for link in links.flatten() {
        match link {
            Link::Alive(after) => times.push(after),
            Link::Testing { .. } => return None,
            Link::Silent => {}
        }
    }
    (times.len() > 1)
        .then(|| times.into_iter().min().map(Link::Alive))
        .flatten()
}

/// Sube al principio la fuente recordada, si está en la pestaña, y dice cuál es y su etiqueta.
/// Un torrent sin semillas, o la que no cumple `can_lead`, se queda en su sitio: ahí iría el foco
/// y no arrancaría.
fn pin_last(
    rows: &mut TabSources,
    last: Option<&Remembered>,
    can_lead: impl Fn(&ReadSource) -> bool,
) -> Option<(RowId, &'static str)> {
    let last = last?;
    let is_last = |source: &&ReadSource| last.is(source);
    // Dos archivos distintos del paquete para un episodio: no se sabe cuál es.
    let mut prints = (rows.shown.iter().chain(&rows.unknown))
        .filter(|source| is_last(source))
        .map(|source| source.fingerprint());
    let first = prints.next()?;
    if prints.any(|print| print != first) {
        return None;
    }
    let group = if rows.shown.iter().any(is_last) {
        &mut rows.shown
    } else {
        &mut rows.unknown
    };
    let at = group.iter().position(is_last)?;
    let source = group[at];
    if source.seeders != Some(0) && can_lead(source) {
        group.remove(at);
        rows.shown.insert(0, source);
    }
    Some((source.id, last.label()))
}

/// Cuál de las que sirven va en la tarjeta (CA-147.1): la recordada, la que antes respondió o la
/// primera. Mientras se busca, solo la recordada (CA-149.3).
fn featured(listed: &[Source], key: &TableKey) -> Option<(&'static str, usize)> {
    if let Some(remembered) = &key.last
        && listed
            .first()
            .is_some_and(|source| source.last.is_some() && source.seeders != Some(0))
    {
        return Some((remembered.title(), 0));
    }
    if key.searching {
        return None;
    }
    if let Some(at) = listed.iter().position(|source| source.fastest) {
        return Some(("Respuesta más rápida", at));
    }
    let direct = |source: &Source| matches!(source.stream.source, StreamSource::Url(_));
    // Hasta que responda un enlace directo de los que se comprueban, sigue la espera: así la
    // tarjeta no cambia bajo el puntero.
    let mut links = listed
        .iter()
        .filter(|source| direct(source))
        .map(|source| source.link);
    let pending = links
        .clone()
        .any(|link| matches!(link, Some(Link::Testing { .. })));
    if pending && !links.any(|link| matches!(link, Some(Link::Alive(_)))) {
        return None;
    }
    // Si se comprueban los enlaces directos, solo vale uno que ya respondió (CA-152.2).
    let checking = (listed.iter()).any(|source| direct(source) && source.link.is_some());
    let works = |source: &Source| {
        let answered = matches!(source.link, Some(Link::Alive(_)));
        source.seeders != Some(0)
            && !source.link.is_some_and(Link::failed)
            && (answered || !checking || !direct(source))
    };
    let at = listed.iter().position(works)?;
    Some(("Primera de la lista", at))
}

/// Los idiomas y sus cuentas (CA-148.3): «Todos» (`None`), el del perfil y los demás en el orden
/// en que aparecieron. Los elegidos salen aunque este título no los traiga.
pub(crate) fn tabs(
    profile: Option<Language>,
    others: &[Language],
    chosen: &SourceTab,
    table: &Table,
) -> Vec<(Option<Language>, Option<usize>)> {
    // Un perfil en «español» a secas tiene elegidas las dos variantes, que ya van en `chosen`.
    let mut tabs: Vec<_> = [None]
        .into_iter()
        .chain((profile.filter(|&language| language != Language::Spanish)).map(Some))
        .collect();
    for &language in others.iter().chain(chosen.languages()) {
        if !tabs.contains(&Some(language)) {
            tabs.push(Some(language));
        }
    }
    tabs.into_iter()
        .map(|tab| (tab, (table.total > 0).then(|| table.count(tab))))
        .collect()
}

/// Una fuente con los textos de su fila ya leídos.
pub(crate) struct Source {
    /// Con qué se identifica su fila.
    pub id: RowId,
    /// El stream del addon.
    pub stream: Stream,
    resolution: Option<String>,
    size: Option<String>,
    seeders: Option<u32>,
    version: String,
    audio: Option<Label>,
    /// Cómo va la comprobación y, si no dejó ningún idioma que decir, en qué quedó.
    note: Option<&'static str>,
    /// Lo que se ve de los subtítulos y lo que se oye.
    subtitles: Option<(String, String)>,
    /// Lleva el botón de comprobar cuando el motor está encendido.
    pub checkable: bool,
    checking: bool,
    /// La etiqueta de la fuente recordada.
    last: Option<&'static str>,
    /// Cómo va o en qué quedó la prueba de su conexión (HU-122).
    link: Option<Link>,
    /// Es la que antes respondió.
    pub(crate) fastest: bool,
    /// Elegirla la descarga en vez de reproducirla.
    download: bool,
    /// La bandera y el nombre corto del audio que se ve.
    heard: Option<(Option<Language>, String)>,
    /// Los códigos de los subtítulos.
    codes: Option<String>,
    /// El audio y los subtítulos con sus nombres enteros, para el pie.
    in_full: (Option<String>, Option<String>),
}

impl Source {
    fn new(source: &ReadSource, state: Option<&Check>, key: &TableKey) -> Self {
        let stream = &source.stream;
        let torrent = matches!(stream.source, StreamSource::Torrent(_));
        let checked = match state {
            Some(Check::Known(found)) => Some(found),
            _ => None,
        };
        let (audio, subtitles) = if key.languages {
            let found = source.languages(checked.map(|found| found.audio.clone()));
            // De los elegidos, el que mejor sirve esta fuente.
            let wanted = (key.tab.languages().iter().copied())
                .min_by_key(|language| language.distance(&found))
                .or(key.profile);
            let video = checked.and_then(|found| found.subtitles.as_deref());
            (
                labels::audio(&found, wanted, key.original),
                labels::subtitles(video, source, key.subtitles)
                    .map(|label| (label.text, label.spoken)),
            )
        } else {
            // Como antes de lo del idioma: solo los que ofrece el addon (CA-61.2).
            let external = (!stream.subtitles.is_empty()).then(|| languages(stream));
            (
                None,
                external.map(|found| (found.clone(), format!("subtítulos {found}"))),
            )
        };
        let shown = if key.languages {
            Shown::read(source, checked, key)
        } else {
            let external = (!stream.subtitles.is_empty()).then(|| languages(stream));
            Shown {
                heard: None,
                codes: external.clone(),
                in_full: (None, external),
            }
        };
        // Una «multi audio» dice su idioma y aun así se comprueba (CA-65.3).
        let note = state
            .filter(|_| key.languages && (audio.is_none() || checked.is_none()))
            .map(check_note);
        Self {
            id: source.id,
            resolution: resolution_label(source.resolution),
            size: source.size.map(size_text),
            seeders: source.seeders.filter(|_| torrent),
            version: if source.version.is_empty() {
                "Fuente sin nombre".to_owned()
            } else {
                source.version.clone()
            },
            audio,
            note,
            subtitles,
            checkable: key.languages && checkable(source, state),
            checking: state == Some(&Check::Checking),
            last: None,
            link: None,
            fastest: false,
            download: false,
            heard: shown.heard,
            codes: shown.codes,
            in_full: shown.in_full,
            stream: stream.clone(),
        }
    }

    /// Si no respondió y se puede volver a probar.
    fn retryable(&self, engine_on: bool) -> bool {
        self.link.is_some_and(Link::failed)
            && (engine_on || matches!(self.stream.source, StreamSource::Url(_)))
    }

    /// Si su fila lleva un botón, de probar o de comprobar el idioma.
    pub(crate) fn has_button(&self, engine_on: bool) -> bool {
        self.retryable(engine_on) || (engine_on && self.checkable)
    }

    /// Cuánto tardó en responder, si respondió.
    fn response(&self) -> Option<String> {
        match self.link? {
            Link::Alive(after) => Some(seconds(after)),
            Link::Testing { .. } | Link::Silent => None,
        }
    }

    /// Lo que oye un lector de pantalla de su conexión.
    fn link_note(&self) -> Option<String> {
        Some(match self.link? {
            Link::Testing { .. } => "probando".into(),
            Link::Silent => "no respondió".into(),
            Link::Alive(after) if self.fastest => format!("la más rápida: {}", seconds(after)),
            Link::Alive(after) => format!("responde en {}", seconds(after)),
        })
    }

    /// Qué es, en una frase: la calidad y el audio (CA-157.1).
    fn what(&self) -> Div {
        let (addon, n) = self.id;
        let piece = |kind: &'static str, text: String| {
            div()
                .debug_selector(move || format!("source-{kind}-{addon}-{n}"))
                .flex_none()
                .child(text)
        };
        let quality = self.resolution.as_ref();
        let (kind, audio) = match (&self.heard, self.note) {
            (Some((_, name)), _) if name.starts_with("Otro") => ("audio", "otro audio".to_owned()),
            (Some((_, name)), _) => {
                let name = name.to_lowercase();
                let audio = match quality {
                    Some(_) => format!("en {name}"),
                    None => format!("Audio {name}"),
                };
                ("audio", audio)
            }
            (None, Some(note)) => ("check", note.to_lowercase()),
            (None, None) => ("unknown", "audio sin indicar".to_owned()),
        };
        // Con «en» sigue la frase; lo demás va tras una coma.
        let comma = if audio.starts_with("en ") { "" } else { "," };
        let audio = match (quality, self.heard.is_some()) {
            (None, false) => capitalized(&audio),
            _ => audio,
        };
        // Una «multi audio» dice su idioma y aun así se comprueba (CA-65.3).
        let checking = (self.heard.as_ref())
            .and(self.note)
            .map(|note| piece("check", format!("· {}", note.to_lowercase())));
        div()
            .flex()
            .gap_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .children(quality.map(|text| piece("quality", format!("{text}{comma}"))))
            .child(piece(kind, audio))
            .children(checking)
    }

    /// Los datos de la tarjeta, cada uno con la marca para las pruebas. Se entienden sin
    /// nombre aparte.
    fn facts(&self) -> Vec<(&'static str, String)> {
        let subtitles = self.codes.as_deref().map(|codes| {
            let text = match codes {
                "Sí" => "Con subtítulos".to_owned(),
                codes => format!("Subtítulos {codes}"),
            };
            ("subtitles", text)
        });
        let size = (self.size.clone()).map(|size| ("size", size));
        let response = (self.response()).map(|time| ("link", format!("Responde en {time}")));
        let seeds = (self.seeders).map(|count| ("seeds", seeds_text(count)));
        // La que va por rápida dice cuánto tardó.
        let third = if self.fastest {
            response.or(seeds)
        } else {
            seeds.or(response)
        };
        [subtitles, size, third].into_iter().flatten().collect()
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Los textos cortos y enteros del audio y los subtítulos de una fuente.
struct Shown {
    heard: Option<(Option<Language>, String)>,
    codes: Option<String>,
    in_full: (Option<String>, Option<String>),
}

impl Shown {
    fn read(
        source: &ReadSource,
        checked: Option<&application::SourceLanguages>,
        key: &TableKey,
    ) -> Self {
        let found = source.languages(checked.map(|found| found.audio.clone()));
        let wanted = (key.tab.languages().iter().copied())
            .min_by_key(|language| language.distance(&found))
            .or(key.profile);
        let audio = labels::ordered(&found, wanted);
        let heard = match audio.first() {
            Some(&first) => {
                let more = match audio.len() - 1 {
                    0 => String::new(),
                    others => format!(" +{others}"),
                };
                Some((Some(first), format!("{}{more}", labels::short(first))))
            }
            None => (!found.is_empty()).then(|| (None, "Otro".to_owned())),
        };
        let spoken = |languages: &[Language]| {
            let names: Vec<_> = languages.iter().map(|&of| labels::spoken(of)).collect();
            names.join(", ")
        };
        let video = checked.and_then(|found| found.subtitles.as_deref());
        let subtitles = labels::subtitle_languages(video, source, key.subtitles);
        let codes = subtitles.as_ref().map(|found| codes(found));
        let subtitles = subtitles.map(|found| {
            if found.is_empty() {
                "sin indicar el idioma".to_owned()
            } else {
                spoken(&found)
            }
        });
        Self {
            heard,
            codes,
            in_full: ((!audio.is_empty()).then(|| spoken(&audio)), subtitles),
        }
    }
}

/// «ES, EN +2»: dos como mucho y cuántos más; «Sí» si hay y no se sabe cuáles.
fn codes(found: &[Language]) -> String {
    let mut codes: Vec<String> = Vec::new();
    for &language in found {
        let code = match language {
            Language::SpanishLatam | Language::SpanishSpain => "ES".to_owned(),
            other => other.code().to_uppercase(),
        };
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    let more = codes.len().saturating_sub(2);
    codes.truncate(2);
    match more {
        _ if codes.is_empty() => "Sí".to_owned(),
        0 => codes.join(", "),
        more => format!("{} +{more}", codes.join(", ")),
    }
}

fn seconds(after: Duration) -> String {
    format!("{:.1} s", after.as_secs_f32()).replace('.', ",")
}

/// El tamaño de la tabla, con coma decimal y sin un «,0» que no dice nada.
fn size_text(bytes: u64) -> String {
    video_size(bytes).replace(".0 ", " ").replace('.', ",")
}

/// Lo que hace falta para dibujar el diálogo de fuentes.
pub(crate) struct Panel<'a> {
    /// Título del diálogo.
    pub title: String,
    /// Qué se va a ver, para el lector de pantalla.
    pub subject: &'static str,
    /// En qué punto está la búsqueda.
    pub state: &'a StreamsState,
    /// Las filas de `state`; vacía mientras no hay informe.
    pub table: Rc<Table>,
    /// Los idiomas que se ofrecen; sin ellos no hay botón (CA-66.12).
    pub tabs: Vec<(Option<Language>, Option<usize>)>,
    /// Se ve «Filtros y orden», o la lista de idiomas, en lugar de las fuentes.
    pub filtering: Option<Draft>,
    /// Cuántas quedarían al aplicarlo.
    pub matches: usize,
    /// Tamaño de letra y alto de la ventana, en píxeles, para saber qué filas caben.
    pub rem: f32,
    /// Alto de la ventana, en píxeles.
    pub window_height: f32,
    /// Idiomas elegidos.
    pub tab: SourceTab,
    /// Desplazamiento de las opciones de los filtros.
    pub tabs_scroll: &'a ScrollHandle,
    /// Desplazamiento de la lista.
    pub scroll: &'a ScrollHandle,
    /// Falta algún addon por responder.
    pub searching: bool,
    /// Fila que no debe moverse al llegar más fuentes.
    pub anchor: Option<Anchor>,
    /// La lista ya se tocó: necesita sitio de sobra para mantener una fila donde estaba.
    pub touched: bool,
    /// Estado del motor de torrents.
    pub engine: Engine,
    /// Fila con el foco.
    pub focused: Option<RowId>,
    /// Fila bajo el puntero.
    pub pointed: Option<RowId>,
    /// Se está abriendo una fuente.
    pub waiting: bool,
    /// Fallo de la última fuente elegida.
    pub error: Option<&'a str>,
    /// Se elige qué descargar.
    pub download: Option<Download>,
    /// Cuántos addons han respondido y cuántos hay.
    pub answered: Option<(usize, usize)>,
    /// Las calidades elegidas.
    pub qualities: Vec<u16>,
    /// El orden elegido.
    pub order: Order,
    /// La mascota del panel sin fuentes.
    pub mascot: &'a Rc<RefCell<Option<Mascot>>>,
}

impl Panel<'_> {
    /// Dibuja el diálogo, o el menú de idiomas si está abierto.
    pub fn render(self, cx: &mut Context<MovieView>) -> gpui::AnyElement {
        if let Some(draft) = &self.filtering {
            let (title, body) = if draft.all_languages {
                ("Idiomas de las fuentes", self.language_menu(draft, cx))
            } else {
                ("Filtros y orden", self.filter_panel(draft, cx))
            };
            let note = self.progress();
            return SidePanel {
                dialog: DIALOG,
                subject: self.title,
                title,
                close_key: "sources/close",
                note,
                inset: true,
                back: true,
            }
            .render(vec![body], |view, cx| view.dismiss_sources(cx), cx);
        }
        let rows = self.table.total > 0;
        // Con fuentes o a la espera de ellas el panel no cambia de partes: movería las filas.
        let fixed = match self.state {
            StreamsState::Loading => true,
            StreamsState::Failed { .. } => false,
            StreamsState::Ready(_) => rows || self.searching,
        };
        // Con una tarjeta de torrent lo dice su botón; si no, la cabecera.
        let card_says = (self.table.card.as_ref())
            .is_some_and(|(_, source)| matches!(source.stream.source, StreamSource::Torrent(_)));
        let note = match (self.waiting || self.engine == Engine::Starting, fixed) {
            (true, true) if !card_says => {
                Some(SharedString::from("Activando el motor de torrents…"))
            }
            _ => self.progress(),
        };
        let mut content = Vec::new();
        content.extend(self.error.map(|error| error_box(error).into_any_element()));
        match self.state {
            StreamsState::Failed { message, retryable } => {
                content.push(self.failure(message, *retryable, cx));
            }
            StreamsState::Loading => {
                content.push(self.filter_bar(cx).into_any_element());
                content.push(self.waiting_card(None, cx));
                content.push(self.placeholder_list());
            }
            StreamsState::Ready(found) if !fixed => content.push(self.nothing(&found.report, cx)),
            StreamsState::Ready(found) => {
                if self.download.is_none() {
                    content.push(self.filter_bar(cx).into_any_element());
                }
                content.extend(
                    (self.download).map(|download| self.sizes(download, cx).into_any_element()),
                );
                // Con la conexión lenta, es durante esta espera cuando hace falta decirlo.
                content.extend(
                    connection_line(&found.report, self.searching)
                        .map(|line| secondary().child(line).into_any_element()),
                );
                match (&self.table.card, self.download) {
                    (Some((title, source)), None) => {
                        content.push(self.card(title, source, cx));
                    }
                    (None, None) if self.searching || self.table.checking => {
                        content.push(self.waiting_card(self.answered, cx));
                    }
                    _ => {}
                }
                content.push(if self.filtered_out() {
                    self.nothing_matches(cx)
                } else {
                    self.list(cx)
                });
            }
        }
        if fixed {
            content.push(self.detail(cx).into_any_element());
        }
        SidePanel {
            dialog: DIALOG,
            subject: self.title,
            title: if self.download.is_some() {
                "Descargar"
            } else {
                "Elegir fuente"
            },
            close_key: "sources/close",
            note,
            inset: true,
            back: false,
        }
        .render(
            vec![
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(content)
                    .into_any_element(),
            ],
            |view, cx| view.dismiss_sources(cx),
            cx,
        )
    }

    /// Si la ventana es baja para la tarjeta y el pie enteros.
    fn short(&self) -> bool {
        self.window_height < look::SHORT * self.rem
    }

    /// Si hay fuentes y los filtros no dejan ver ninguna (CA-156.7).
    fn filtered_out(&self) -> bool {
        let chosen = !self.qualities.is_empty() || !self.tab.languages().is_empty();
        self.download.is_none()
            && chosen
            && !self.searching
            && self.table.total > 0
            && self.table.all().next().is_none()
    }

    /// La columna antes de la respuesta: las semillas al ordenar por ellas y, con el motor
    /// apagado o al descargar, el tipo.
    fn kind_title(&self) -> Option<&'static str> {
        if self.order.by_seeds() {
            Some("Semillas")
        } else {
            (self.download.is_some() || self.engine != Engine::On).then_some("Tipo")
        }
    }

    /// Lo que dice la cabecera mientras faltan addons (CA-149.2).
    fn progress(&self) -> Option<SharedString> {
        let (of, total) = self
            .answered
            .filter(|_| self.searching && self.table.total > 0)?;
        let noun = if total == 1 { "addon" } else { "addons" };
        Some(format!("Buscando: {of} de {total} {noun}").into())
    }

    fn waiting_card(&self, answered: Option<(usize, usize)>, cx: &mut App) -> AnyElement {
        div()
            .debug_selector(|| "sources-loading".into())
            .flex_shrink_0()
            .child(look::waiting(answered, cx.reduce_motion(), self.short()))
            .into_any_element()
    }

    /// Los títulos y las filas por venir, antes de que llegue ninguna.
    fn placeholder_list(&self) -> AnyElement {
        let kind = self.kind_title();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(look::heading(kind))
            .child(look::ghosts(6, kind.is_some()))
            .into_any_element()
    }

    /// La fuente destacada (CA-147.1): es su fila, con forma de tarjeta.
    fn card(
        &self,
        title: &'static str,
        source: &Source,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let id = source.id;
        let (addon, n) = id;
        let engine_on = self.engine == Engine::On;
        let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
        let starting = torrent && (self.waiting || self.engine == Engine::Starting);
        let label = if starting {
            "Activando el motor de torrents…"
        } else if torrent && !engine_on {
            "Activar motor y reproducir"
        } else {
            "Reproducir"
        };
        let spot = |key: String| Spot::new(key).in_dialog(DIALOG).toward(Dir::Up, FILTERS);
        let extra = self.has_extra(source).then(|| {
            let (data, name) = if source.retryable(engine_on) {
                (icon::ROTATE_CW, "Probar de nuevo")
            } else {
                (icon::UNKNOWN, "Comprobar idioma del audio")
            };
            self.action_button(source, data, name, false, spot(check_key(id)), cx)
        });
        let chosen = source.stream.clone();
        let button = look::play(SharedString::from(row_key(id)))
            .debug_selector(move || format!("source-{addon}-{n}"))
            .role(gpui::accesskit::Role::Button)
            .aria_label(accessible_name(source, engine_on))
            .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
                view.listing.point(id, *hovered);
                cx.notify();
            }))
            .child(
                div()
                    // Sin esto el rótulo largo no parte en dos líneas.
                    .min_w_0()
                    .when(starting, |text| {
                        text.debug_selector(|| "sources-waiting".into())
                    })
                    .child(label),
            );
        let mut card_spot = spot(row_key(id)).initial();
        if self.has_extra(source) {
            card_spot = card_spot.toward(Dir::Right, check_key(id));
        }
        let button = input::clickable(button, card_spot, cx, move |view, event, window, cx| {
            let now = cx.background_executor().now();
            if !view.listing.stale_click(event, id, now)
                && !view.checks.just_settled(&chosen, event, now)
            {
                view.choose_source(&chosen, window, cx);
            }
        });
        let last = source.last.is_some();
        let short = self.short();
        // La fuente recordada o la más rápida se titulan por el motivo; las demás, por lo que son.
        let reason = (title != "Primera de la lista").then_some(title);
        let heading = div()
            .when(last, |heading| {
                heading.debug_selector(move || format!("source-last-{addon}-{n}"))
            })
            .truncate()
            .child(match reason {
                Some(reason) => div().child(reason),
                None => source.what(),
            });
        let what = reason.map(|_| source.what().text_sm().text_color(theme::text_secondary()));
        let facts = source.facts().into_iter().map(|(kind, text)| {
            div()
                .debug_selector(move || format!("source-{kind}-{addon}-{n}"))
                .flex_none()
                .child(text)
        });
        look::card(heading, what, facts, button, extra, short)
            .debug_selector(|| "sources-card".into())
            .into_any_element()
    }

    /// Si la fuente lleva, además de elegirse, probar de nuevo o comprobar su idioma.
    fn has_extra(&self, source: &Source) -> bool {
        source.has_button(self.engine == Engine::On)
    }

    /// La lista entera de idiomas, dentro de los filtros: se marcan uno o varios (CA-156.3).
    fn language_menu(&self, draft: &Draft, cx: &mut Context<MovieView>) -> AnyElement {
        let options = self.tabs.iter().enumerate().map(|(i, &(language, count))| {
            let key = tab_key(language);
            let name = language.map_or("Todos los idiomas", language_name);
            let on = match language {
                Some(language) => draft.tab.languages().contains(&language),
                None => draft.tab.languages().is_empty(),
            };
            let selector = key.clone();
            let spoken = count.map_or_else(|| name.to_owned(), |count| format!("{name}, {count}"));
            let option = theme::pointer(div().id(SharedString::from(key.clone())))
                .debug_selector(move || selector.clone())
                .role(gpui::accesskit::Role::Button)
                .aria_label(spoken)
                .aria_toggled(if on {
                    gpui::accesskit::Toggled::True
                } else {
                    gpui::accesskit::Toggled::False
                })
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_3()
                .px_3()
                .h(rems(if language.is_none() { 3.25 } else { 2.75 }))
                .rounded_lg()
                .when(language.is_none(), |all| {
                    all.bg(theme::surface_2()).font_weight(FontWeight::SEMIBOLD)
                })
                .child(look::checkbox(on))
                .children(language.map(language_flag))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .children(count.map(|count| secondary().child(count.to_string())));
            let option = input::clickable(
                option,
                Spot::new(key)
                    .in_dialog(DIALOG)
                    .in_list(self.tabs_scroll, i + usize::from(language.is_some())),
                cx,
                move |view, _, _, cx| view.choose_tab(language, cx),
            );
            (language.is_none(), option.into_any_element())
        });
        let mut list = Vec::new();
        for (all, option) in options {
            list.push(option);
            if all {
                list.push(
                    secondary()
                        .flex_shrink_0()
                        .px_3()
                        .pt_5()
                        .pb_1p5()
                        .mb_1()
                        .border_b_1()
                        .border_color(theme::hover())
                        .child("Por idioma")
                        .into_any_element(),
                );
            }
        }
        div()
            .debug_selector(|| "sources-languages".into())
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                secondary()
                    .px_3()
                    .child("Varios a la vez. Se guardan al aplicar."),
            )
            .child(
                div()
                    .id("sources-languages")
                    .track_scroll(self.tabs_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(list),
            )
            .child(input::clickable(
                look::play("sources-languages-done".into())
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Listo")
                    .child("Listo"),
                Spot::new("sources/languages-done").in_dialog(DIALOG),
                cx,
                |view, _, _, cx| view.dismiss_sources(cx),
            ))
            .into_any_element()
    }

    /// La fuente enfocada o bajo el puntero, según con qué se esté moviendo.
    fn current(&self, cx: &mut App) -> Option<&Source> {
        let row = if input::ring_visible(cx) {
            self.focused.or(self.pointed)
        } else {
            self.pointed.or(self.focused)
        };
        // Sin ninguna, como al volver de los filtros, la de la tarjeta.
        row.and_then(|row| self.table.all().find(|source| source.id == row))
            .or_else(|| self.table.card.as_ref().map(|(_, source)| source))
    }

    /// Lo que pesa la fuente en la que se está y lo que cabe (CA-140.5).
    fn sizes(&self, download: Download, cx: &mut App) -> Div {
        let size = self.current(cx).map(|source| match &source.size {
            Some(size) => format!("Tamaño: {size}"),
            None => "Tamaño desconocido".to_owned(),
        });
        let free = (download.free).map(|free| format!("Espacio libre: {}", video_size(free)));
        div()
            .debug_selector(|| "sources-sizes".into())
            .flex()
            .flex_shrink_0()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(size.unwrap_or_else(|| "Tamaño: elige una fuente".to_owned())),
            )
            .children(free.map(|free| secondary().child(free)))
    }

    /// Tras las filas para descargar: lo que falta por probar y lo que no se ofrece.
    fn untested(&self, cx: &mut Context<MovieView>) -> Div {
        let Tested {
            pending,
            left,
            hls,
            torrents,
        } = self.table.tested;
        let none = self.table.rows.is_empty();
        let done = !self.searching && pending == 0;
        let status = if self.searching {
            Some("Las fuentes se prueban al terminar la búsqueda.".to_owned())
        } else if pending > 0 {
            Some(match pending {
                1 => "Falta 1 por probar.".to_owned(),
                _ => format!("Faltan {pending} por probar."),
            })
        } else if none && hls == 0 {
            Some(if torrents {
                "Ninguna fuente directa respondió. Activa el motor para probar los torrents."
                    .to_owned()
            } else {
                "Ninguna fuente respondió.".to_owned()
            })
        } else {
            None
        };
        let hls = match hls {
            0 => None,
            1 => Some("1 fuente HLS no se puede descargar.".to_owned()),
            _ => Some(format!("{hls} fuentes HLS no se pueden descargar.")),
        };
        let more = (done && left > 0).then(|| {
            // Va tras la última fila: sin búsqueda en curso no hay nada antes de la primera.
            let spot = Spot::new(download::MORE)
                .in_dialog(DIALOG)
                .in_list(self.scroll, self.table.rows.len());
            input::clickable(
                button("sources-more", "Probar más", theme::surface_2())
                    .debug_selector(|| "sources-more".into())
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Probar más fuentes"),
                if none { spot.initial() } else { spot },
                cx,
                |view, _, _, cx| view.test_more(cx),
            )
        });
        let again = (done && none && left == 0).then(|| retry(cx));
        div()
            .debug_selector(|| "sources-untested".into())
            .flex()
            .flex_col()
            .flex_shrink_0()
            .items_start()
            .gap_2()
            .py_1()
            .children(status.map(|text| secondary().child(text)))
            .children(hls.map(|text| {
                secondary()
                    .debug_selector(|| "sources-hls".into())
                    .child(text)
            }))
            .children(more)
            .children(again)
    }

    /// El pie (CA-147.5): el archivo, el audio y los subtítulos enteros y de dónde viene; el
    /// texto completo del addon se alcanza desplazando.
    fn detail(&self, cx: &mut Context<MovieView>) -> gpui::Stateful<Div> {
        let lines = self.current(cx).map(|source| {
            let (audio, subtitles) = &source.in_full;
            let audio = audio.as_deref().unwrap_or("idioma desconocido");
            // Cada dato en su renglón, con su nombre: seguidos no se distinguían (CA-157.2).
            let data = |label: &'static str, value: String| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .child(div().flex_none().w(rems(5.)).child(label))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(theme::text())
                            .child(value),
                    )
            };
            let seeds = source
                .seeders
                .map(|count| data("Semillas", count.to_string()));
            div()
                .child(
                    div()
                        .truncate()
                        .text_color(theme::text())
                        .child(source.version.clone()),
                )
                .child(div().flex().child(data("Audio", audio.to_owned())))
                .children(
                    subtitles
                        .clone()
                        .map(|found| div().flex().child(data("Subtítulos", found))),
                )
                .child(
                    div()
                        .flex()
                        .gap_4()
                        .child(data("Addon", source.stream.addon.clone()))
                        .children(seeds),
                )
                .children(source.last.map(|last| div().truncate().child(last)))
                .child(div().pt_2().child(full_text(&source.stream)))
        });
        div()
            .id("sources-detail")
            .debug_selector(|| "sources-detail".into())
            .flex_shrink_0()
            .mt_auto()
            .h(rems(if self.short() {
                look::SHORT_DETAIL
            } else {
                look::DETAIL
            }))
            .overflow_y_scroll()
            .border_t_1()
            // Sin fuente que describir, el hueco se guarda sin la línea.
            .border_color(if lines.is_some() {
                theme::hover()
            } else {
                gpui::rgba(0)
            })
            .px_3()
            .pt_2()
            .text_size(rems(0.8125))
            .line_height(rems(1.21875))
            .text_color(theme::text_secondary())
            .children(lines)
    }

    fn list(&self, cx: &mut Context<MovieView>) -> AnyElement {
        let anchored: Rc<Cell<Option<LayoutId>>> = Rc::default();
        // Hueco al final para no mover la fila en listas cortas: una pantalla mientras se recoloca
        // y, después, solo el que sostiene la posición. Así no se puede desplazar hasta el vacío.
        let moving = self.anchor.is_some();
        let room = if moving {
            self.scroll.bounds().size.height
        } else {
            self.held_room()
        };
        let notice = self.download.is_none() && self.table.none_in(&self.tab, self.searching);
        let painted = self.painted_rows();
        let slots = self.table.slots(notice);
        let mut shown: Vec<_> = (self.table.rows.iter().zip(slots).enumerate())
            .map(|(i, (source, slot))| {
                // Lejos de la vista, un hueco igual de alto: una lista larga cuesta lo mismo que
                // una corta y cada fila sigue siendo el hijo `slot`. La primera y la enfocada se
                // pintan siempre, porque el foco puede ir a ellas.
                if i == 0 || painted.contains(&i) || self.focused == Some(source.id) {
                    let first = i == 0 && self.table.card.is_none();
                    self.source_row(first, slot, source, &anchored, cx)
                } else {
                    div().h(rems(ROW)).flex_shrink_0().into_any_element()
                }
            })
            .collect();
        let quiet = shown.split_off(self.table.quiet);
        let unknown = shown.split_off(self.table.top);
        let (scroll, rem, len) = (self.scroll.clone(), self.rem, self.table.rows.len());
        // Al pintar, el foco pudo llevar la lista a otra parte: otro fotograma con esas filas.
        let watch = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                if moving {
                    // Otro fotograma, para medir el hueco justo.
                    window.request_animation_frame();
                }
                let height = f32::from(scroll.bounds().size.height);
                let seen = in_view(-f32::from(scroll.offset().y), height, rem);
                if seen.start < painted.start.min(len) || seen.end.min(len) > painted.end {
                    window.request_animation_frame();
                }
            },
        );
        let list =
            div()
                .id("sources-list")
                .debug_selector(|| "sources-list".into())
                .track_scroll(self.scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(rems(ROW_GAP))
                .children(shown)
                .children(
                    (notice || !unknown.is_empty())
                        .then(|| between(notice.then_some(&self.tab), !unknown.is_empty())),
                )
                .children(unknown)
                .children((!quiet.is_empty()).then(|| {
                    look::group("No respondieron").debug_selector(|| "sources-quiet".into())
                }))
                .children(quiet)
                .children(
                    (self.searching && self.download.is_none())
                        .then(|| look::ghosts(3, self.kind_title().is_some())),
                )
                .when(self.download.is_some() && self.table.total > 0, |list| {
                    list.child(self.untested(cx))
                })
                // Siempre está, aunque mida cero: `held_room` lo busca en este sitio.
                .child(div().h(room).flex_shrink_0())
                .child(watch.absolute().size_0());
        let list = fading_list(self.scroll, list, cx).flex_1();
        let list = match self.anchor {
            Some(anchor) => pinned(
                list.into_any_element(),
                anchored,
                anchor.y,
                self.scroll.clone(),
            )
            .into_any_element(),
            None => list.into_any_element(),
        };
        let columns = !self.table.rows.is_empty() || self.searching;
        let kind = self.kind_title();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(columns.then(|| look::heading(kind)))
            .child(list)
            .into_any_element()
    }

    /// El hueco que necesita la lista para quedarse donde está, con las medidas del fotograma
    /// anterior. Nunca crece: un giro de rueda llega aquí antes de que GPUI lo limite al contenido.
    fn held_room(&self) -> Pixels {
        if !self.touched {
            return px(0.);
        }
        let view = self.scroll.bounds();
        // El penúltimo hijo es el hueco: donde empieza, acaba el contenido.
        let gap = (self.scroll.children_count().checked_sub(2))
            .and_then(|at| self.scroll.bounds_for_item(at));
        gap.map_or(px(0.), |gap| {
            let content = gap.top() - view.top();
            (view.size.height - self.scroll.offset().y - content)
                .min(gap.size.height)
                .max(px(0.))
        })
    }

    /// Las filas que se pintan enteras.
    fn painted_rows(&self) -> std::ops::Range<usize> {
        let bounds = self.scroll.bounds().size;
        // Antes del primer fotograma no hay medidas: caben menos que en toda la ventana.
        let height = if bounds.height > px(0.) {
            f32::from(bounds.height)
        } else {
            self.window_height
        };
        let anchored = self.anchor.and_then(|anchor| {
            let at = (self.table.rows.iter()).position(|source| source.id == anchor.row)?;
            Some(at as f32 * (ROW + ROW_GAP) * self.rem - f32::from(anchor.y))
        });
        let top = anchored.unwrap_or_else(|| -f32::from(self.scroll.offset().y));
        let seen = in_view(top, height, self.rem);
        seen.start.saturating_sub(OVERDRAW)..seen.end + OVERDRAW
    }

    /// La fila de `source`, que es el hijo `slot` de la lista.
    fn source_row(
        &self,
        first: bool,
        slot: usize,
        source: &Source,
        anchored: &Rc<Cell<Option<LayoutId>>>,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let id = source.id;
        // Arriba desde la primera fila se vuelve al botón de los filtros.
        let up = first && self.download.is_none();
        let spot = |key: String| {
            let spot = Spot::new(key).in_dialog(DIALOG).in_list(self.scroll, slot);
            if up {
                spot.toward(Dir::Up, FILTERS)
            } else {
                spot
            }
        };
        let mut row_spot = spot(row_key(id));
        if source.has_button(self.engine == Engine::On) {
            row_spot = row_spot.toward(Dir::Right, check_key(id));
        }
        let chosen = source.stream.clone();
        let row = look::cells(
            row(source, self.engine == Engine::On),
            self.cells(source, &spot, cx),
        )
        .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
            view.listing.point(id, *hovered);
            cx.notify();
        }));
        let row = input::clickable(
            row,
            if first { row_spot.initial() } else { row_spot },
            cx,
            move |view, event, window, cx| {
                let now = cx.background_executor().now();
                if !view.listing.stale_click(event, id, now)
                    && !view.checks.just_settled(&chosen, event, now)
                {
                    view.choose_source(&chosen, window, cx);
                }
            },
        );
        match self.anchor {
            Some(anchor) if anchor.row == id => {
                let anchored = anchored.clone();
                Hook {
                    child: row.into_any_element(),
                    on_layout: Box::new(move |layout| anchored.set(Some(layout))),
                    on_prepaint: Box::new(|_, _| {}),
                }
                .into_any_element()
            }
            _ => row.into_any_element(),
        }
    }

    /// El botón de probar de nuevo o de comprobar el idioma, que no reproduce al pulsarlo.
    fn action_button(
        &self,
        source: &Source,
        data: &'static [u8],
        name: &'static str,
        filled: bool,
        spot: Spot,
        cx: &mut Context<MovieView>,
    ) -> gpui::Stateful<Div> {
        let id = source.id;
        let key = check_key(id);
        let retry = source.retryable(self.engine == Engine::On);
        let busy = if retry {
            matches!(source.link, Some(Link::Testing { .. }))
        } else {
            source.checking
        };
        let button = look::round(key.clone().into(), data, filled, busy);
        let button = named(button, name, Some(&key)).debug_selector(move || key.clone());
        let of = source.stream.source.clone();
        let spot = spot.toward(Dir::Left, row_key(id));
        input::clickable(button, spot, cx, move |view, event, _, cx| {
            // Pulsarlo no reproduce.
            cx.stop_propagation();
            let now = cx.background_executor().now();
            if view.listing.stale_click(event, id, now) {
                return;
            }
            match &of {
                of if retry => view.test(of.clone(), cx),
                StreamSource::Torrent(file) => view.check(file.clone(), cx),
                StreamSource::Url(_) => {}
            }
        })
    }

    /// Las celdas de la fila de `source`.
    fn cells(
        &self,
        source: &Source,
        spot: &impl Fn(String) -> Spot,
        cx: &mut Context<MovieView>,
    ) -> look::Cells {
        let (addon, n) = source.id;
        let engine_on = self.engine == Engine::On;
        let retry = source.retryable(engine_on);
        let check = engine_on && source.checkable && !retry;
        let dash = || div().text_color(theme::text_secondary()).child("—");
        let small = |selector: String| {
            div()
                .debug_selector(move || selector.clone())
                .text_sm()
                .text_color(theme::text_secondary())
        };
        let text = |value: &Option<String>, selector: String| match value {
            Some(value) => small(selector).child(value.clone()),
            None => dash(),
        };
        let check_button = |cx: &mut Context<MovieView>| {
            let name = if source.note == Some(check_note(&Check::Failed)) {
                "No se pudo comprobar el idioma"
            } else {
                "Comprobar idioma del audio"
            };
            check.then(|| {
                let spot = spot(check_key(source.id));
                self.action_button(source, icon::UNKNOWN, name, false, spot, cx)
            })
        };
        let audio = match &source.heard {
            Some((language, name)) => div()
                .debug_selector(move || format!("source-audio-{addon}-{n}"))
                .flex()
                .items_center()
                .gap_2()
                .child(language_flag(language.unwrap_or(Language::OTHER)))
                .child(div().child(name.clone()))
                // Una «multi audio» dice su idioma y aun así se comprueba (CA-65.3).
                .children(check_button(cx).map(|button| {
                    div()
                        .when(source.note.is_some(), |cell| {
                            cell.debug_selector(move || format!("source-check-{addon}-{n}"))
                        })
                        .child(button)
                })),
            None if source.checking => div()
                .flex()
                .items_center()
                .children(check.then(|| {
                    let spot = spot(check_key(source.id));
                    self.action_button(
                        source,
                        icon::UNKNOWN,
                        "Comprobando idioma…",
                        false,
                        spot,
                        cx,
                    )
                }))
                .child(small(format!("source-check-{addon}-{n}")).child("Comprobando…")),
            None if source.note.is_some() || check => div()
                .debug_selector(move || format!("source-check-{addon}-{n}"))
                .map(|cell| match check_button(cx) {
                    Some(button) => cell.child(button),
                    None => cell.child(look::unknown()),
                }),
            None if self.table.card.is_some() || !source.download => div().child(look::unknown()),
            None => dash(),
        };
        let response = if retry {
            let spot = spot(check_key(source.id));
            let note = div().debug_selector(move || format!("source-link-{addon}-{n}"));
            note.child(self.action_button(
                source,
                icon::ROTATE_CW,
                "Probar de nuevo",
                true,
                spot,
                cx,
            ))
        } else {
            match source.link {
                Some(Link::Testing { .. }) => small(format!("source-link-{addon}-{n}")).child("…"),
                Some(_) => text(&source.response(), format!("source-link-{addon}-{n}")),
                None => dash(),
            }
        };
        let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
        let kind = self.kind_title().map(|_| {
            if !self.order.by_seeds() {
                return div().children((torrent && !engine_on).then(|| {
                    small(format!("source-torrent-{addon}-{n}"))
                        .text_color(theme::warning())
                        .child("Torrent")
                }));
            }
            let selector = format!("source-column-seeds-{addon}-{n}");
            if !torrent {
                return small(selector).child("Directo");
            }
            text(&source.seeders.map(|count| count.to_string()), selector)
        });
        look::Cells {
            quality: div()
                .font_weight(FontWeight::SEMIBOLD)
                .map(|cell| match &source.resolution {
                    Some(resolution) => cell.child(resolution.clone()),
                    None => cell.child(dash()),
                }),
            audio,
            subtitles: text(&source.codes, format!("source-subtitles-{addon}-{n}")),
            size: text(&source.size, format!("source-size-{addon}-{n}")),
            kind,
            response,
        }
    }

    /// Por qué no se pudo preguntar a los addons y qué lo resuelve (HU-151).
    fn failure(&self, message: &str, retryable: bool, cx: &mut Context<MovieView>) -> AnyElement {
        use crate::messages;
        // La clave se resuelve en Catálogo; lo demás, reintentando o, si no sirve, cerrando.
        let (selector, scene, title, text) = match message {
            messages::NO_KEY => (
                "sources-no-key",
                Scene::Waiting,
                "Falta la clave de TMDB",
                "Se usa para buscar las fuentes de este título.",
            ),
            messages::TMDB => (
                "sources-rejected",
                Scene::Refused,
                "TMDB rechazó la clave",
                "Cámbiala para buscar las fuentes.",
            ),
            messages::VAULT => (
                "sources-vault",
                Scene::Refused,
                "No se pudo leer tu clave de TMDB",
                "Vuelve a escribirla en Catálogo.",
            ),
            messages::OFFLINE => (
                "sources-offline",
                Scene::Asleep,
                "Sin conexión",
                "Revisa tu conexión y vuelve a intentarlo.",
            ),
            messages::NO_IMDB => (
                "sources-unrecognized",
                Scene::Refused,
                "Título no reconocido",
                "Los addons no pueden buscarlo.\nPrueba con otro.",
            ),
            messages::SOURCES => (
                "sources-failed",
                Scene::Asleep,
                "No se pudieron cargar las fuentes",
                "Inténtalo de nuevo en unos minutos.",
            ),
            // Cualquier otro motivo ya dice qué hacer.
            other => (
                "sources-failed",
                Scene::Asleep,
                "No se pudieron cargar las fuentes",
                other,
            ),
        };
        let key = matches!(message, messages::NO_KEY | messages::TMDB | messages::VAULT);
        let action = if key {
            input::clickable(
                look::action("sources-key", "Ir a Catálogo", true),
                Spot::new("sources/key").in_dialog(DIALOG).initial(),
                cx,
                |view, _, _, cx| view.go_to_key(cx),
            )
        } else if retryable {
            input::clickable(
                look::action("sources-retry", "Reintentar", true),
                Spot::new("sources/retry").in_dialog(DIALOG).initial(),
                cx,
                |view, _, _, cx| view.retry_sources(cx),
            )
        } else {
            input::clickable(
                look::action("sources-dismiss", "Cerrar", true),
                // Sin foco de partida: la X ya lo tiene y hace lo mismo.
                Spot::new("sources/dismiss").in_dialog(DIALOG),
                cx,
                |view, _, _, cx| view.dismiss_sources(cx),
            )
        };
        let face = mascot(self.mascot.clone(), scene, mascot::PANEL);
        look::empty(
            face,
            title,
            text.to_owned(),
            vec![action.into_any_element()],
        )
        .debug_selector(move || selector.into())
        .into_any_element()
    }

    /// Sin ninguna fuente (HU-150): por qué y qué se puede hacer. El detalle de cada fallo va al
    /// registro (AD-76).
    fn nothing(&self, report: &StreamsReport, cx: &mut Context<MovieView>) -> AnyElement {
        let answered = report.addons.iter().filter(|a| a.result.is_ok()).count();
        let go = |main: bool, cx: &mut Context<MovieView>| {
            let spot = Spot::new("sources/addons").in_dialog(DIALOG);
            input::clickable(
                look::action("sources-addons", "Ir a Fuentes", main),
                if main { spot.initial() } else { spot },
                cx,
                |view, _, _, cx| view.go_to_addons(cx),
            )
            .into_any_element()
        };
        let again = |cx: &mut Context<MovieView>| {
            input::clickable(
                look::action("sources-retry", "Reintentar", true),
                Spot::new("sources/retry").in_dialog(DIALOG).initial(),
                cx,
                |view, _, _, cx| view.retry_sources(cx),
            )
            .into_any_element()
        };
        let (selector, scene, title, text, actions) = if report.installed == 0 {
            (
                "sources-empty",
                Scene::Waiting,
                "Aún no tienes addons",
                "Las fuentes para ver títulos\nvienen de los addons que instales.".to_owned(),
                vec![go(true, cx)],
            )
        } else if !report.addons.is_empty() && answered == 0 {
            (
                "sources-silent",
                Scene::Asleep,
                "Los addons no respondieron",
                "Revisa tu conexión y vuelve a intentarlo.".to_owned(),
                vec![again(cx)],
            )
        } else {
            let who = match answered {
                1 => "1 addon respondió.\nNo tiene".to_owned(),
                _ => format!("{answered} addons respondieron.\nNinguno tiene"),
            };
            (
                "sources-unavailable",
                Scene::Refused,
                "No hay fuentes",
                format!("{who} {}.", self.subject),
                vec![again(cx), go(false, cx)],
            )
        };
        let face = mascot(self.mascot.clone(), scene, mascot::PANEL);
        look::empty(face, title, text, actions)
            .debug_selector(move || selector.into())
            .into_any_element()
    }
}

fn retry(cx: &mut Context<MovieView>) -> gpui::Stateful<Div> {
    input::clickable(
        button("sources-retry", "Reintentar", theme::surface_2()),
        Spot::new("sources/retry").in_dialog(DIALOG).initial(),
        cx,
        |view, _, _, cx| view.retry_sources(cx),
    )
}

/// Entre los dos grupos, sin foco: que ninguna es de los idiomas elegidos y el título de las que
/// no dicen el suyo (CA-66.4).
fn between(none_in: Option<&SourceTab>, unknown: bool) -> Div {
    let notice = none_in.map(|tab| {
        let names: Vec<_> = (tab.languages().iter())
            .map(|&language| labels::spoken(language))
            .collect();
        div()
            .debug_selector(|| "sources-no-language".into())
            .child(format!("Ninguna en {} por ahora.", names.join(" o ")))
    });
    let heading = unknown.then(|| {
        div()
            .debug_selector(|| "sources-unknown".into())
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::text())
            .child("No dicen su idioma")
    });
    // En una sola línea, para que quepan más filas.
    secondary()
        .px_3()
        .flex()
        .flex_wrap()
        .justify_between()
        .gap_x_4()
        .flex_shrink_0()
        .py_1()
        .children(heading)
        .children(notice)
}

/// Envuelve un elemento para ver su `LayoutId` y actuar antes de que se prepare su pintado.
struct Hook {
    child: AnyElement,
    on_layout: Box<dyn Fn(LayoutId)>,
    on_prepaint: BeforePrepaint,
}

type BeforePrepaint = Box<dyn Fn(Bounds<Pixels>, &mut Window)>;

impl Element for Hook {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = self.child.request_layout(window, cx);
        (self.on_layout)(layout);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        (self.on_prepaint)(bounds, window);
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// Desplaza la lista entre el cálculo del diseño y su pintado para que la fila anclada
/// (`row`) quede donde estaba, sin un fotograma intermedio con el salto.
fn pinned(
    list: AnyElement,
    row: Rc<Cell<Option<LayoutId>>>,
    y: Pixels,
    scroll: ScrollHandle,
) -> Hook {
    Hook {
        child: list,
        on_layout: Box::new(|_| {}),
        on_prepaint: Box::new(move |list, window| {
            if let Some(row) = row.get() {
                let top = window.layout_bounds(row).top();
                scroll.set_offset(point(scroll.offset().x, list.top() + y - top));
            }
        }),
    }
}

/// La fila de una fuente, sin sus celdas.
fn row(source: &Source, engine_on: bool) -> gpui::Stateful<Div> {
    let (addon, n) = source.id;
    theme::pointer(div().id(SharedString::from(row_key((addon, n)))))
        .debug_selector(move || format!("source-{addon}-{n}"))
        .role(gpui::accesskit::Role::Button)
        .aria_label(accessible_name(source, engine_on))
        .flex()
        .flex_shrink_0()
        .h(rems(ROW))
        .items_center()
        .px_3()
        .rounded(px(10.))
}

/// La opción que comparten las resoluciones menores de 720 (CA-155.1).
const SD: u16 = 480;

/// Si la fuente es de una calidad elegida; sin ninguna elegida, todas lo son.
fn chosen_quality(chosen: &[u16], source: &ReadSource) -> bool {
    chosen.is_empty() || chosen.contains(&bucket(source.resolution))
}

fn bucket(lines: u16) -> u16 {
    match lines {
        1..720 => SD,
        lines => lines,
    }
}

fn resolution_label(lines: u16) -> Option<String> {
    match lines {
        0 => None,
        4320 => Some("8K".into()),
        2160 => Some("4K".into()),
        lines => Some(format!("{lines}p")),
    }
}

fn seeds_text(seeders: u32) -> String {
    match seeders {
        1 => "1 semilla".to_owned(),
        _ => format!("{seeders} semillas"),
    }
}

/// Lo que oye un lector de pantalla: los mismos datos que se ven en la fila, enteros.
fn accessible_name(source: &Source, engine_on: bool) -> String {
    let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
    let action = if source.download {
        "Descargar"
    } else if torrent && !engine_on {
        "Activar motor para ver"
    } else {
        "Reproducir"
    };
    [
        Some(action.to_owned()),
        source.last.map(str::to_lowercase),
        source.resolution.clone(),
        source.size.clone(),
        source.seeders.map(seeds_text),
        source.link_note(),
        source.audio.as_ref().map(|audio| audio.spoken.clone()),
        source.note.map(str::to_lowercase),
        Some(source.stream.addon.clone()),
        source.subtitles.as_ref().map(|(_, spoken)| spoken.clone()),
        Some(source.version.clone()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}

/// Lo que dice la fila de una comprobación sin idioma que mostrar (CA-65.3).
fn check_note(check: &Check) -> &'static str {
    match check {
        Check::Checking => "Comprobando…",
        Check::Failed => "No se pudo comprobar",
        Check::Known(_) => "Idioma sin indicar",
    }
}

/// Cómo se nombra el audio de un perfil en un aviso.
pub(crate) fn spoken(language: Language) -> String {
    match language {
        Language::SpanishLatam | Language::SpanishSpain | Language::Spanish => "español".into(),
        other => other
            .name()
            .map_or_else(|| "su idioma original".into(), str::to_lowercase),
    }
}

fn languages(stream: &Stream) -> String {
    let mut languages: Vec<_> = stream
        .subtitles
        .iter()
        .map(|subtitle| subtitle.lang.trim())
        .filter(|lang| !lang.is_empty())
        .collect();
    languages.sort_unstable();
    languages.dedup();
    if languages.is_empty() {
        "externos".to_owned()
    } else {
        languages.join(" · ")
    }
}

/// El texto tal como lo declara el addon, sin recortar. Primero la descripción, que lleva el
/// nombre del archivo: el del stream repite el addon y la calidad de la fila.
fn full_text(stream: &Stream) -> String {
    let parts = [stream.description.trim(), stream.name.trim()];
    let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join("\n")
}

/// Un tamaño para leerlo, en unidades de 1000.
pub(crate) fn video_size(bytes: u64) -> String {
    let mut size = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if size < 1000. {
            return format!("{size:.1} {unit}");
        }
        size /= 1000.;
    }
    format!("{size:.1} TB")
}

fn secondary() -> Div {
    div().text_sm().text_color(theme::text_secondary())
}

fn error_box(message: &str) -> Div {
    div()
        .debug_selector(|| "sources-error".into())
        .flex_shrink_0()
        .p_2()
        .rounded_md()
        .bg(theme::surface_2())
        .border_1()
        .border_color(theme::error())
        .child(message.to_owned())
}

/// Solo mientras se busca: al terminar ya no queda nada que esperar.
fn connection_line(report: &StreamsReport, searching: bool) -> Option<String> {
    (searching && report.connection == Connection::Slow).then(|| {
        format!(
            "Tu conexión va lenta. La lista puede tardar hasta {} segundos.",
            report.connection.addon_wait().as_secs()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slow_connection_line_goes_away_when_the_search_ends() {
        let report = StreamsReport {
            addons: vec![],
            installed: 1,
            connection: Connection::Slow,
            mbps: None,
        };
        assert!(connection_line(&report, true).is_some());
        assert_eq!(connection_line(&report, false), None);
    }

    #[test]
    fn the_accessible_name_says_resolution_size_seeds_and_addon() {
        let mut stream = Stream {
            addon: "Prueba".into(),
            name: "Prueba\n4k".into(),
            description: "Versión.larga.mkv\n👤 45 💾 2.1 GB".into(),
            size_bytes: None,
            file_name: None,
            binge_group: None,
            source: StreamSource::Torrent(domain::TorrentFile {
                info_hash: "a".repeat(40),
                file_index: None,
                trackers: vec![],
            }),
            subtitles: vec![],
        };
        let key = TableKey {
            tab: SourceTab::All,
            profile: None,
            original: Some(Language::English),
            subtitles: None,
            languages: true,
            last: None,
            discard: true,
            by_speed: false,
            download: None,
            qualities: Vec::new(),
            order: Order::Default,
            searching: false,
        };
        let name = |stream: &Stream, state: Option<&Check>, engine_on| {
            accessible_name(
                &Source::new(&ReadSource::new((0, 0), stream), state, &key),
                engine_on,
            )
        };
        assert_eq!(
            name(&stream, None, false),
            "Activar motor para ver, 4K, 2,1 GB, 45 semillas, Prueba, Versión.larga.mkv"
        );
        assert!(name(&stream, Some(&Check::Failed), true).contains("no se pudo comprobar, Prueba"));
        stream.description = "Latino\nSubs: Spanish".into();
        assert!(
            name(&stream, None, true)
                .contains("doblada al español latino, Prueba, subtítulos en español")
        );
        // La pestaña manda sobre el perfil: en la de inglés, el original no es un doblaje.
        stream.description = "English Latino".into();
        for (tab, expected) in [
            (SourceTab::language(Language::English), "EN"),
            (SourceTab::All, "Doblada ES-MX"),
        ] {
            let key = TableKey {
                tab,
                profile: Some(Language::SpanishLatam),
                ..key.clone()
            };
            let audio = Source::new(&ReadSource::new((0, 0), &stream), None, &key)
                .audio
                .unwrap();
            assert_eq!(audio.text, expected);
        }
        stream.description = String::new();
        stream.name = String::new();
        assert_eq!(
            name(&stream, None, true),
            "Reproducir, Prueba, Fuente sin nombre"
        );
    }
}
