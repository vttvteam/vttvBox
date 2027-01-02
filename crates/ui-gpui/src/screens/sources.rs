//! Diálogo de fuentes de una película o un episodio (HU-17). Las fuentes llegan addon a addon
//! sin que la lista salte bajo la persona (HU-45, AD-80).

mod filters;
mod look;

use crate::input::{self, Spot, nav::Dir};
use crate::movie_view::MovieView;
use crate::movie_view::checks::{self, Check, Checks, Link, LinkKey};
use crate::movie_view::download::Download;
use crate::movie_view::ficha::subtitles_mark;
use crate::movie_view::labels::{self, Label};
use crate::player::dubs::Dub;
use crate::screens::mascot::{self, Mascot, Scene, mascot};
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{self, button, named};
use crate::widgets::icon::{self, glyph};
use crate::widgets::language_flag;
use crate::widgets::side_panel::{Frame, SidePanel, fading_list};
use crate::widgets::skeleton;
use application::{
    Connection, HiddenGroups, ReadSource, ReadSources, SourceTab, StreamsReport, TabSources,
    language_rank, vague_spanish,
};
use domain::{Language, Stream, StreamSource};
pub(crate) use filters::{ALL_LANGUAGES, Draft, Order, PROFILE, order_key, quality_key};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Element, ElementId, FontWeight,
    GlobalElementId, InspectorElementId, LayoutId, Pixels, Point, ScrollHandle, SharedString,
    Window, canvas, div, point, prelude::*, px, rems,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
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
/// Los títulos de los grupos que se pueden ocultar.
const GROUPS: &str = "sources/group/";
/// Alto de una fila, en rem; van pegadas. 40 px: con el pie de datos (CA-194.2) siguen cabiendo
/// las filas de CA-161.8 y CA-147.6.
const ROW: f32 = 2.5;
/// En Televisión, unos 96 px: la calidad grande y los subtítulos debajo.
const TV_ROW: f32 = 3.25;
const ROW_GAP: f32 = 0.;
/// Lo que va en el sitio de la calidad cuando la fuente no la dice.
const NO_QUALITY: &str = "Sin indicar";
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

/// Un grupo de la lista que se puede ocultar (HU-168).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    /// Las que solo dicen «español».
    Spanish,
    /// Las que no dicen su idioma.
    Unknown,
}

impl Group {
    /// Oculta el grupo o vuelve a mostrarlo.
    pub(crate) fn toggle(self, hidden: &mut HiddenGroups) {
        let of = match self {
            Self::Spanish => &mut hidden.spanish,
            Self::Unknown => &mut hidden.unknown,
        };
        *of = !*of;
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Spanish => "sources/group/spanish",
            Self::Unknown => "sources/group/unknown",
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Spanish => "Español sin precisar",
            Self::Unknown => "No dicen su idioma",
        }
    }

    const fn selector(self) -> &'static str {
        match self {
            Self::Spanish => "sources-vague",
            Self::Unknown => "sources-unknown",
        }
    }
}

/// Un grupo de la tabla: cuántas fuentes tiene y cuántas filas da, que son ninguna si está oculto.
#[derive(Clone, Copy)]
pub(crate) struct Section {
    group: Group,
    count: usize,
    rows: usize,
}

/// Un hijo de la lista, en su orden.
#[derive(Clone, Copy)]
enum Item {
    Row(usize),
    /// Que ninguna es de los idiomas elegidos.
    NoLanguage,
    /// La cabecera de las que siguen, por el idioma de su audio (CA-176.2); sin él, las que no
    /// lo dicen.
    Language(Option<Language>),
    Title(Section),
    /// El título de las que no respondieron.
    Quiet,
}

/// Una fuente que se puede probar sola.
pub(crate) struct Candidate {
    /// De dónde sale.
    pub source: StreamSource,
    /// Su grupo y el puesto de su idioma: una respuesta no vale por las de un nivel anterior que
    /// falten por probar (CA-167.2 y CA-168.3).
    pub level: (usize, usize),
    /// No declara 0 semillas.
    pub seeded: bool,
}

/// Lo que se compara entre dos pintados de la lista, además de las filas.
pub(crate) struct Shape {
    /// El hijo de la lista que ocupa cada fila.
    slots: Vec<usize>,
    /// Las claves de lo que puede tener el foco, filas y títulos, en su orden.
    stops: Vec<String>,
    notice: bool,
    failed: Vec<RowId>,
    /// La fila propuesta.
    lead: Option<RowId>,
}

fn language_name(language: Language) -> &'static str {
    language.name().unwrap_or("Otro idioma")
}

/// Las filas que se ven, contadas desde `top` píxeles del principio de la lista.
fn in_view(top: f32, height: f32, pitch: f32) -> std::ops::Range<usize> {
    let top = top.max(0.);
    (top / pitch).floor() as usize..((top + height) / pitch).ceil() as usize
}

/// Si leer las pistas puede decir más del audio que el texto: nada, «multi audio» o un español sin
/// precisar.
pub(crate) fn unclear(stream: &Stream) -> bool {
    let said = stream.languages();
    stream.many_dubs() || said.is_empty() || said.contains(&Language::Spanish)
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
    /// Hijo de la lista que ocupaba cada fila: entre los grupos hay textos.
    slots: Vec<usize>,
    /// Lo que podía tener el foco, en su orden.
    stops: Vec<String>,
    /// Cuándo pasó el foco solo a otra fuente (CA-161.7), y cuántas veces lo había movido la
    /// persona hasta entonces.
    led_at: Option<(Instant, u64)>,
    /// Se decía que ninguna es del idioma de la pestaña: esa línea también mueve filas.
    notice: bool,
    /// Las que no habían respondido.
    failed: Vec<RowId>,
    /// La que tenía el foco sin tocar nada: la propuesta o, sin ella, la primera.
    proposed: Option<RowId>,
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
    /// Se acaba de plegar o desplegar un grupo: lo de arriba no cambia y no hay fila que sujetar.
    folded: bool,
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

    /// Se plegó o desplegó un grupo: el desplazamiento se queda como está, para no mover su
    /// título.
    pub(crate) fn fold(&mut self) {
        self.folded = true;
    }

    /// El foco ya tiene destino: la lista que se rehace no lo mueve.
    pub(crate) fn keep_focus(&mut self) {
        self.keep_focus = true;
    }

    /// Se llama antes de pintar `rows`, con las medidas del fotograma anterior todavía en
    /// `scroll`. Con `covered`, los idiomas están en su lugar y el foco no se toca.
    pub(crate) fn sync(
        &mut self,
        rows: Vec<RowId>,
        shape: Shape,
        scroll: &ScrollHandle,
        covered: bool,
        window: &Window,
        cx: &mut App,
    ) -> Option<Anchor> {
        let Shape {
            slots,
            stops,
            notice,
            failed,
            lead,
        } = shape;
        let pointer = window.mouse_position();
        let opened_at = *self.pointer.get_or_insert(pointer);
        let folded = std::mem::take(&mut self.folded);
        // Sin tocar nada, el foco es de la propuesta o, sin ella, de la primera fila.
        let proposed = lead.or_else(|| rows.first().copied());
        // Puede cambiar sin que se mueva ninguna fila: cada grupo tiene su primera.
        let led = std::mem::replace(&mut self.proposed, proposed) != proposed;
        let same = self.rows == rows && self.slots == slots && self.stops == stops;
        if same && self.notice == notice && !led {
            return None;
        }
        let same_notice = self.notice == notice;
        self.notice = notice;
        let had_failed = std::mem::replace(&mut self.failed, failed);
        let old_stops = std::mem::replace(&mut self.stops, stops);
        let focus = input::focused(window, cx);
        let on_title = focus.as_ref().filter(|key| key.starts_with(GROUPS));
        // Con el consentimiento del motor encima, o en una pestaña, no se quita el foco.
        let free = !covered && input::last_dialog(cx) == Some(DIALOG);
        // El título que desaparece cede el foco a lo que ocupa su sitio (CA-168.4).
        if free && let Some(title) = on_title {
            self.touched = true;
            if !self
                .stops
                .iter()
                .any(|stop| stop.as_str() == title.as_ref())
            {
                self.refocus_near(&old_stops, title, cx);
            }
        }
        let on_top = free
            && !std::mem::take(&mut self.keep_focus)
            && on_title.is_none()
            && !focus.is_some_and(|key| key.starts_with(TABS));
        let first = proposed.filter(|_| on_top && (led || self.rows != rows));
        if self.rows.is_empty() {
            self.moves = input::moves(cx);
            if let Some(first) = first {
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
                rows.contains(row) && (!self.failed.contains(row) || had_failed.contains(row))
            };
            if on_top && let Some(i) = focused.filter(|i| !stays(i)) {
                if let Some(next) = (i + 1..self.rows.len()).chain((0..i).rev()).find(stays) {
                    self.led_at = Some((cx.background_executor().now(), input::moves(cx)));
                    input::refocus(row_key(self.rows[next]), cx);
                } else {
                    // Sin filas, queda el título que ocupa su sitio.
                    self.refocus_near(&old_stops, &row_key(self.rows[i]), cx);
                }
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
            if let Some(first) = first {
                if led {
                    self.led_at = Some((cx.background_executor().now(), input::moves(cx)));
                }
                input::refocus(row_key(first), cx);
            }
            None
        };
        self.hovered = hovered.map(|i| self.rows[i]);
        if !(same_notice && rows.starts_with(&self.rows) && slots.starts_with(&self.slots)) {
            self.moved_at = Some(cx.background_executor().now());
        }
        (self.rows, self.slots) = (rows, slots);
        anchor.filter(|_| !folded)
    }

    /// Pone el foco en lo que ahora está donde estaba `gone` entre `before`.
    fn refocus_near(&self, before: &[String], gone: &str, cx: &mut App) {
        let at = before.iter().position(|stop| stop == gone).unwrap_or(0);
        if let Some(next) = self.stops.get(at).or_else(|| self.stops.last()) {
            input::refocus(next.clone(), cx);
        }
    }

    /// Si la persona ya tocó la lista: entonces la fila que mira no se mueve al llegar más.
    pub(crate) fn touched(&self) -> bool {
        self.touched
    }

    /// Fila bajo el puntero.
    pub(crate) fn pointed(&self) -> Option<RowId> {
        self.pointed
    }

    fn point(&mut self, row: RowId, over: bool) {
        if over {
            self.pointed = Some(row);
        } else if self.pointed == Some(row) {
            self.pointed = None;
        }
    }

    /// Un clic recién movida la lista pudo apuntarse a otra fuente. El teclado y el mando siguen a
    /// la fila enfocada: solo se filtran si el foco acaba de pasar solo a otra y nadie lo ha movido
    /// después (CA-161.7).
    fn stale_click(&self, event: &ClickEvent, row: RowId, cx: &mut App) -> bool {
        let now = cx.background_executor().now();
        let moved_at = match event {
            ClickEvent::Mouse(_) if self.hovered == Some(row) => None,
            ClickEvent::Mouse(_) => self.moved_at,
            _ => (self.led_at)
                .filter(|&(_, moves)| moves == input::moves(cx))
                .map(|(at, _)| at),
        };
        moved_at.is_some_and(|at| now.duration_since(at) < CLICK_GRACE)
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
    Ready(Box<Found>),
}

impl StreamsState {
    /// Cambió algo de lo comprobado: las filas se vuelven a leer.
    pub(crate) fn forget(&mut self) {
        if let Self::Ready(found) = self {
            found.tables.clear();
        }
    }
}

/// Lo que respondieron los addons y sus filas. Leer el texto de cada fuente es lo caro de la
/// lista: se lee una vez por informe. Las filas se rehacen además con cada comprobación.
pub(crate) struct Found {
    /// Respuestas de los addons hasta ahora.
    pub(crate) report: StreamsReport,
    read: Option<ReadSources>,
    /// Las dos últimas: cada fotograma pide la de la lista y la de la propuesta.
    tables: Vec<(TableKey, Rc<Table>)>,
    /// La fuente propuesta al descargar y los filtros con que se eligió: no cambia al llegar
    /// otras respuestas (CA-160.6).
    kept: Option<(Filters, RowId)>,
}

/// Idiomas, calidades y orden elegidos.
type Filters = (SourceTab, Vec<u16>, Order);

impl From<StreamsReport> for Box<Found> {
    fn from(report: StreamsReport) -> Self {
        Self::new(Found {
            report,
            read: None,
            tables: Vec::new(),
            kept: None,
        })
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
    /// Los idiomas que van primero, en orden: los del perfil al seguirlo y, al descargar,
    /// también los guardados (CA-167.2 y CA-167.6).
    pub priority: Vec<Language>,
    /// Los grupos que no dan filas (CA-168.5).
    pub hidden: HiddenGroups,
    /// Se elige qué descargar (HU-140).
    pub download: bool,
    /// Solo las de esas calidades; ninguna son todas (CA-156.2).
    pub qualities: Vec<u16>,
    /// El orden elegido (CA-156.4).
    pub order: Order,
    /// Es la que enseña la ficha: solo vale una que ya respondió (CA-195.1).
    pub sheet: bool,
    /// El equipo tiene gráfica dedicada: se prefiere 4K (CA-195.3).
    pub uhd: bool,
    /// Falta algún addon por responder.
    pub searching: bool,
    /// Lo mismo, aunque la ficha ya no espere por las pruebas.
    pub asking: bool,
    /// El nombre del título (CA-195.6).
    pub title: String,
    /// El año de la película; en una serie no se compara.
    pub year: Option<u16>,
    /// Los addons que respondieron con el panel ya abierto, en ese orden: sus fuentes van al final
    /// de su grupo (CA-176.4).
    pub late: Vec<usize>,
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

    /// Por qué es la propuesta.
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
    /// La fuente propuesta, la primera de su grupo, y por qué lo es (CA-161.1).
    pub lead: Option<(&'static str, RowId)>,
    /// Las calidades que hay, de mayor a menor; 0 son las que no la dicen.
    pub present: Vec<u16>,
    /// Primero las de la pestaña y, detrás, las de cada grupo que se ve.
    pub rows: Vec<Source>,
    /// Cuántas son de la pestaña.
    pub shown: usize,
    /// Cuántas van en el primer grupo: las de la pestaña y la recordada, que puede no serlo.
    top: usize,
    /// Los grupos con fuentes, detrás del primero.
    sections: Vec<Section>,
    /// Todas las fuentes, se vean o no; al descargar, sin las HLS.
    pub total: usize,
    /// Las que dieron los addons.
    pub found: usize,
    /// Mientras se prueban, cuántas respondieron y cuántas se piden.
    answers: Option<(usize, usize)>,
    /// Van ordenadas por semillas: la tabla las enseña en su columna.
    by_seeds: bool,
    /// Idiomas que declara alguna, de más a menos fuentes.
    pub counts: Vec<(Language, usize)>,
    /// Las del idioma del perfil y de los elegidos que ninguna declara tal cual.
    own: Vec<(Language, usize)>,
    /// Al descargar, lo que no está en las filas.
    tested: Tested,
}

/// Al descargar, lo que queda por probar y lo que no se ofrece (HU-140).
#[derive(Default)]
struct Tested {
    /// Quedan por probar, como mucho.
    pending: usize,
    /// Respondieron y son HLS.
    hls: usize,
}

impl Table {
    /// Si la propuesta `id` es del primer nivel preferido (CA-181.1): la recordada o una del
    /// primer idioma elegido. Con una usada antes que aún puede llegar, las demás esperan.
    pub(crate) fn first_level(&self, id: RowId, key: &TableKey) -> bool {
        let at = self.rows.iter().position(|source| source.id == id);
        at.filter(|&at| at < self.top).is_some_and(|at| {
            let source = &self.rows[at];
            source.last.is_some()
                || (source.first && !matches!(key.last, Some(Remembered::Last(_))))
        })
    }

    fn count(&self, language: Option<Language>) -> usize {
        match language {
            None => self.total,
            Some(language) => (self.own.iter().chain(&self.counts))
                .find(|(of, _)| *of == language)
                .map_or(0, |&(_, count)| count),
        }
    }

    /// Las que no respondieron, estén donde estén.
    pub(crate) fn failed(&self) -> Vec<RowId> {
        self.rows
            .iter()
            .filter(|source| source.link.is_some_and(Link::failed))
            .map(|source| source.id)
            .collect()
    }

    /// Si hay fuentes y los filtros no dejan ver ninguna (CA-156.7).
    pub(crate) fn filtered_out(&self, qualities: &[u16], tab: &SourceTab, searching: bool) -> bool {
        let chosen = !qualities.is_empty() || !tab.languages().is_empty();
        // Con un grupo oculto siguen los títulos (CA-168.4).
        let empty = self.rows.is_empty() && self.sections.is_empty();
        chosen && !searching && self.total > 0 && empty
    }

    /// Si, ya con todas las respuestas, ninguna fuente trae los idiomas elegidos (CA-66.4).
    pub(crate) fn none_in(&self, tab: &SourceTab, searching: bool) -> bool {
        !tab.languages().is_empty() && !searching && self.shown == 0 && self.total > 0
    }

    /// Los hijos de la lista, en su orden: de aquí salen la posición de cada fila, lo que puede
    /// tener el foco y lo que se pinta.
    fn items(&self, notice: bool) -> Vec<Item> {
        let mut items = Vec::new();
        // Sin ningún idioma que decir no hay grupos.
        let named = (self.rows.iter().take(self.top)).any(|source| source.spoken().is_some());
        let mut group = None;
        for (i, source) in self.rows.iter().enumerate().take(self.top) {
            let spoken = source.spoken();
            if named && group != Some(spoken) {
                group = Some(spoken);
                items.push(Item::Language(spoken));
            }
            items.push(Item::Row(i));
        }
        items.extend(notice.then_some(Item::NoLanguage));
        let mut next = self.top;
        for &section in &self.sections {
            items.push(Item::Title(section));
            items.extend((next..next + section.rows).map(Item::Row));
            next += section.rows;
        }
        if next < self.rows.len() {
            items.push(Item::Quiet);
            items.extend((next..self.rows.len()).map(Item::Row));
        }
        items
    }

    /// La clave de foco de un hijo, si puede tenerlo.
    fn stop(&self, item: Item) -> Option<String> {
        match item {
            Item::Row(i) => Some(row_key(self.rows[i].id)),
            Item::Title(section) => Some(section.group.key().to_owned()),
            Item::NoLanguage | Item::Language(_) | Item::Quiet => None,
        }
    }

    /// Lo primero de la lista que puede tener el foco.
    fn entry(&self) -> Option<String> {
        (self.items(false).into_iter()).find_map(|item| self.stop(item))
    }

    /// La forma de la lista, para saber qué cambió desde el último pintado.
    pub(crate) fn shape(&self, notice: bool, marked: Option<RowId>) -> Shape {
        let items = self.items(notice);
        let slots = (items.iter().enumerate())
            .filter_map(|(at, item)| matches!(item, Item::Row(_)).then_some(at))
            .collect();
        Shape {
            slots,
            stops: (items.into_iter())
                .filter_map(|item| self.stop(item))
                .collect(),
            notice,
            failed: self.failed(),
            lead: marked.or(self.lead.map(|(_, id)| id)),
        }
    }
}

impl Found {
    /// Da el informe para añadir respuestas y olvida lo calculado con el anterior.
    pub(crate) fn edit(&mut self) -> &mut StreamsReport {
        self.tables.clear();
        self.read = None;
        &mut self.report
    }

    /// Filas que hay que mostrar para `key`, que se calculan solo si cambió algo.
    pub(crate) fn table(&mut self, key: TableKey, checks: &Checks) -> Rc<Table> {
        if let Some((_, table)) = self.tables.iter().find(|(of, _)| *of == key) {
            return table.clone();
        }
        let read = &*self.read.get_or_insert_with(|| self.report.read());
        let found = read.len();
        let (files, tested) = if key.download {
            let (files, hls) = downloadable(read, checks);
            let tested = Tested {
                pending: checks.pending(),
                hls,
            };
            (Some(files), tested)
        } else {
            (None, Tested::default())
        };
        let report = files.as_ref().unwrap_or(read);
        let known = |stream: &Stream| checks::known(&checks.states, stream);
        let mut rows = report.in_tab(&key.tab, &known);
        let shown = rows.shown.len();
        // Las de todos los idiomas: las opciones no cambian al elegir uno.
        let mut present: Vec<u16> = (report.in_tab(&SourceTab::All, &known).shown.iter())
            .map(|source| bucket(source.resolution))
            .collect();
        present.sort_unstable_by(|a, b| b.cmp(a));
        present.dedup();
        for group in [&mut rows.shown, &mut rows.vague, &mut rows.unknown] {
            group.retain(|source| chosen_quality(&key.qualities, source));
        }
        let upcoming = checks.upcoming();
        let waiting = |source: &ReadSource| {
            matches!(checks.link(&source.stream), Some(Link::Testing { .. }))
                || upcoming.contains(&LinkKey::from(&source.stream.source))
        };
        // En cada grupo, el orden elegido o, sin él, por idioma y dentro de la más rápida a la
        // más lenta; después las que se prueban, y las demás conservan su orden (CA-122.5,
        // CA-156.4, CA-158.8 y CA-167.2).
        let rank = |source: &ReadSource| match key.order {
            Order::Default => {
                language_rank(&key.priority, &source.languages(known(&source.stream)))
            }
            _ => 0,
        };
        for group in [&mut rows.shown, &mut rows.vague, &mut rows.unknown] {
            group.sort_by_cached_key(|source| {
                let link = checks.link(&source.stream);
                let speed = match key.by_speed {
                    true => place(link, key.discard),
                    false => (
                        u8::from(!key.discard && link.is_some_and(Link::failed)),
                        Duration::ZERO,
                    ),
                };
                let still = key.by_speed && link.is_none() && !waiting(source);
                let arrival = (key.late.iter())
                    .position(|&addon| addon == source.id.0)
                    .map_or(0, |at| at + 1);
                (rank(source), arrival, still, speed, key.order.rank(source))
            });
        }
        let failed = |source: &ReadSource| checks.link(&source.stream).is_some_and(Link::failed);
        let last = pin_last(&mut rows, key.last.as_ref(), key.hidden, |source| {
            key.discard || !failed(source)
        });
        let mut quiet = Vec::new();
        let mut sections = Vec::new();
        let groups = [
            (&mut rows.shown, None),
            (&mut rows.vague, Some(Group::Spanish)),
            (&mut rows.unknown, Some(Group::Unknown)),
        ];
        for (rows, group) in groups {
            let (mut out, stay): (Vec<_>, Vec<_>) = std::mem::take(rows)
                .into_iter()
                .partition(|source| key.discard && failed(source));
            *rows = stay;
            let count = rows.len();
            let hidden = match group {
                Some(Group::Spanish) => key.hidden.spanish,
                Some(Group::Unknown) => key.hidden.unknown,
                None => false,
            };
            if hidden {
                rows.clear();
                out.clear();
            }
            quiet.append(&mut out);
            if let Some(group) = group
                && count > 0
            {
                sections.push(Section {
                    group,
                    count,
                    rows: rows.len(),
                });
            }
        }
        let links = || {
            (rows.shown.iter().chain(&rows.vague).chain(&rows.unknown))
                .map(|source| checks.link(&source.stream))
        };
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
        let quiet_from = top + rows.vague.len() + rows.unknown.len();
        let wanted = match key.priority.is_empty() {
            true => key.tab.languages(),
            false => &key.priority,
        };
        let wanted = &wanted[..wanted.len().min(1)];
        let mut sources: Vec<Source> = rows
            .shown
            .into_iter()
            .chain(rows.vague)
            .chain(rows.unknown)
            .chain(quiet)
            .map(|source| Source {
                link: checks.link(&source.stream),
                waiting: waiting(source),
                fastest: fastest.is_some() && checks.link(&source.stream) == fastest,
                first: language_rank(wanted, &source.languages(known(&source.stream))) == 0,
                preferred: language_rank(&key.priority, &source.languages(known(&source.stream)))
                    != usize::MAX,
                rank: language_rank(&key.priority, &source.languages(known(&source.stream))),
                // Lo ya probado no se comprueba aparte.
                last: last
                    .filter(|(id, _)| *id == source.id)
                    .map(|(_, label)| label),
                ..Source::new(source, checks::state(&checks.states, &source.stream), &key)
            })
            .collect();
        let groups: Vec<_> = std::iter::once(top)
            .chain(sections.iter().map(|section| section.rows))
            .scan(0, |start, len| {
                let from = *start;
                *start += len;
                Some(from..*start)
            })
            .collect();
        // La última usada puede estar aún por llegar o por responder: las demás la esperan.
        let coming = matches!(key.last, Some(Remembered::Last(_)))
            && match sources.iter().find(|source| source.last.is_some()) {
                Some(source) => match source.link {
                    None | Some(Link::Testing { again: false }) => true,
                    Some(Link::Alive(_)) => source.checking,
                    Some(_) => false,
                },
                None => key.asking,
            };
        // Siempre que se pueda: si apareciera después, empujaría la lista que se mira.
        let lead = if key.download {
            let alive = |source: &Source| matches!(source.link, Some(Link::Alive(_)));
            let filters = (key.tab.clone(), key.qualities.clone(), key.order);
            let id = self.kept.take().filter(|(of, _)| *of == filters);
            let kept = id.and_then(|(_, id)| {
                (sources.iter()).position(|source| source.id == id && alive(source))
            });
            // La primera de un idioma preferido que responda o, terminadas las pruebas, la de siempre.
            let at = kept
                .or_else(|| (sources.iter()).position(|source| source.preferred && alive(source)))
                .or_else(|| {
                    let listed = (tested.pending == 0).then_some(&sources[..quiet_from])?;
                    featured(listed, &groups, &key).map(|(_, at)| at)
                });
            self.kept = at.map(|at| (filters, sources[at].id));
            at.map(|at| (FIRST, at))
        } else {
            let listed = &sources[..quiet_from];
            match key.sheet {
                true => answered(listed, &groups, coming, &key),
                false => featured(listed, &groups, &key),
            }
        };
        let lead = lead.map(|(title, at)| {
            // Sube a la primera fila de su grupo: no pasa a otro (CA-168.2).
            let group = groups.iter().find(|group| group.contains(&at));
            let start = group.map_or(at, |group| group.start);
            let source = sources.remove(at);
            let id = source.id;
            sources.insert(start, source);
            (title, id)
        });
        // Juntas las de cada idioma, en el orden en que aparece el primero.
        let mut seen = Vec::new();
        sources[..top].sort_by_cached_key(|source| {
            let spoken = source.spoken();
            seen.iter().position(|&of| of == spoken).unwrap_or_else(|| {
                seen.push(spoken);
                seen.len() - 1
            })
        });
        let table = Rc::new(Table {
            lead,
            present,
            shown,
            top,
            sections,
            total: report.len(),
            found,
            answers: checks.answers().filter(|_| checks.pending() > 0),
            by_seeds: key.order.by_seeds(),
            counts,
            own,
            tested,
            rows: sources,
        });
        self.tables.truncate(1);
        self.tables.insert(0, (key, table.clone()));
        table
    }

    /// Un idioma y la mejor fuente de cada uno entre las que no son `playing`, en el orden de la
    /// tabla (CA-190.1). Las que no respondieron o no tienen semillas no se ofrecen.
    pub(crate) fn dubs(&mut self, key: TableKey, checks: &Checks, playing: &Stream) -> Vec<Dub> {
        let table = self.table(key, checks);
        let Some(read) = &self.read else {
            return Vec::new();
        };
        let read: std::collections::HashMap<_, _> = (read.in_tab(&SourceTab::All, &|_| None).shown)
            .into_iter()
            .map(|source| (source.id, source))
            .collect();
        let mut dubs: Vec<Dub> = Vec::new();
        for row in &table.rows {
            if row.stream.source == playing.source
                || row.seeders == Some(0)
                || row.link.is_some_and(Link::failed)
            {
                continue;
            }
            let Some(source) = read.get(&row.id) else {
                continue;
            };
            let spoken = source.languages(checks::known(&checks.states, &source.stream));
            for language in spoken {
                if language.name().is_some() && !dubs.iter().any(|dub| dub.language == language) {
                    dubs.push(Dub {
                        language,
                        quality: row.resolution.clone(),
                        stream: row.stream.clone(),
                    });
                }
            }
        }
        // Un «español» sin precisar sobra si ya se sabe de alguno cuál es.
        if (dubs.iter()).any(|dub| Language::SPANISH_VARIANTS.contains(&dub.language)) {
            dubs.retain(|dub| dub.language != Language::Spanish);
        }
        dubs
    }

    /// Las que se ven, en el orden en que conviene probarlas (CA-158.3 y CA-158.4): la recordada,
    /// las de los idiomas elegidos y las que no dicen el suyo, y en cada grupo el orden elegido o,
    /// sin él, las de más semillas. Al final, las que declaran 0.
    pub(crate) fn candidates(&mut self, key: &TableKey, checks: &Checks) -> Vec<Candidate> {
        let report = &*self.read.get_or_insert_with(|| self.report.read());
        let known = |stream: &Stream| checks::known(&checks.states, stream);
        let mut rows = report.in_tab(&key.tab, &known);
        // Las ocultas no se prueban solas (CA-168.6).
        if key.hidden.spanish {
            rows.vague.clear();
        }
        if key.hidden.unknown {
            rows.unknown.clear();
        }
        for group in [&mut rows.shown, &mut rows.vague, &mut rows.unknown] {
            group.retain(|source| chosen_quality(&key.qualities, source));
            group.sort_by_key(|source| match key.order {
                Order::Default => Order::MostSeeds.rank(source),
                order => order.rank(source),
            });
            if key.order == Order::Default {
                group.sort_by_cached_key(|source| {
                    language_rank(&key.priority, &source.languages(known(&source.stream)))
                });
            }
        }
        pin_last(&mut rows, key.last.as_ref(), key.hidden, |_| true);
        let groups = [rows.shown, rows.vague, rows.unknown];
        let (alive, empty): (Vec<_>, Vec<_>) = (groups.into_iter().enumerate())
            .flat_map(|(group, rows)| rows.into_iter().map(move |source| (group, source)))
            .map(|(group, source)| {
                let rank = match key.order {
                    Order::Default => {
                        language_rank(&key.priority, &source.languages(known(&source.stream)))
                    }
                    _ => 0,
                };
                Candidate {
                    source: source.stream.source.clone(),
                    level: (group, rank),
                    seeded: key.order != Order::Default || source.seeders != Some(0),
                }
            })
            .partition(|candidate| candidate.seeded);
        alive.into_iter().chain(empty).collect()
    }

    /// Cuántas fuentes dejaría ver esa elección (CA-156.5).
    pub(crate) fn matching(
        &mut self,
        draft: &Draft,
        download: bool,
        hidden: HiddenGroups,
        checks: &Checks,
    ) -> usize {
        let read = &*self.read.get_or_insert_with(|| self.report.read());
        let files = download.then(|| downloadable(read, checks).0);
        let report = files.as_ref().unwrap_or(read);
        let known = |stream: &Stream| checks::known(&checks.states, stream);
        let mut rows = report.in_tab(&draft.tab, &known);
        if hidden.spanish {
            rows.vague.clear();
        }
        if hidden.unknown {
            rows.unknown.clear();
        }
        (rows.shown.iter().chain(&rows.vague).chain(&rows.unknown))
            .filter(|source| chosen_quality(&draft.qualities, source))
            .count()
    }
}

/// La propuesta sin motivo: no se lee.
const FIRST: &str = "Primera de la lista";

const STARTING: &str = "Activando el motor de torrents…";
/// Filas de carga antes de la primera respuesta.
const GHOSTS: usize = 8;

/// Las que se pueden descargar, con el tamaño que declara el archivo si ya se comprobó (CA-140.5),
/// y cuántas se apartan por ser HLS (CA-140.6).
fn downloadable(read: &ReadSources, checks: &Checks) -> (ReadSources, usize) {
    let mut hls = 0;
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for source in read.in_tab(&SourceTab::All, &|_| None).shown {
        let of = LinkKey::from(&source.stream.source);
        let probe = checks.probes.get(&of).copied();
        // Varios addons pueden dar la misma.
        if !seen.insert(of) {
            continue;
        }
        match probe {
            Some(probe) if probe.hls => hls += 1,
            Some(probe) => files.push(ReadSource {
                size: probe.size,
                ..source.clone()
            }),
            None => files.push(source.clone()),
        }
    }
    (files.into_iter().collect(), hls)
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
    hidden: HiddenGroups,
    can_lead: impl Fn(&ReadSource) -> bool,
) -> Option<(RowId, &'static str)> {
    let last = last?;
    let is_last = |source: &&ReadSource| last.is(source);
    // Dos archivos distintos del paquete para un episodio: no se sabe cuál es.
    let mut prints = (rows.shown.iter().chain(&rows.vague).chain(&rows.unknown))
        .filter(|source| is_last(source))
        .map(|source| source.fingerprint());
    let first = prints.next()?;
    if prints.any(|print| print != first) {
        return None;
    }
    let (group, seen) = if rows.shown.iter().any(is_last) {
        (&mut rows.shown, true)
    } else if rows.vague.iter().any(is_last) {
        (&mut rows.vague, !hidden.spanish)
    } else {
        (&mut rows.unknown, !hidden.unknown)
    };
    let at = group.iter().position(is_last)?;
    let source = group[at];
    // La de un grupo oculto no sale (CA-168.2).
    if seen && source.seeders != Some(0) && can_lead(source) {
        group.remove(at);
        rows.shown.insert(0, source);
    }
    Some((source.id, last.label()))
}

/// Cuál de las que sirven se propone (CA-161.1): la recordada o, del primer grupo con alguna que
/// sirva (CA-168.3), la que antes respondió o la primera. Mientras se busca, solo la recordada
/// (CA-161.6).
fn featured(
    listed: &[Source],
    groups: &[Range<usize>],
    key: &TableKey,
) -> Option<(&'static str, usize)> {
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
    let direct = |source: &Source| matches!(source.stream.source, StreamSource::Url(_));
    // Mientras se leen las pistas que deciden su idioma, un enlace directo aún no se propone
    // (CA-183.2).
    let link_of = |source: &Source| match source.link {
        Some(Link::Alive(_)) if source.checking && direct(source) => {
            Some(Link::Testing { again: false })
        }
        link => link,
    };
    let answered = |source: &Source| matches!(link_of(source), Some(Link::Alive(_)));
    // Hasta que responda un enlace directo de los que se comprueban, sigue la espera: así la
    // propuesta no cambia bajo el puntero.
    let mut links = listed.iter().filter(|source| direct(source)).map(&link_of);
    let pending = links
        .clone()
        .any(|link| matches!(link, Some(Link::Testing { .. })));
    if pending && !links.any(|link| matches!(link, Some(Link::Alive(_)))) {
        return None;
    }
    // Si se comprueban los enlaces directos, solo vale uno que ya respondió (CA-152.2).
    let checking = (listed.iter()).any(|source| direct(source) && source.link.is_some());
    let works = |source: &Source| {
        let answered = answered(source);
        source.seeders != Some(0)
            && !link_of(source).is_some_and(Link::failed)
            && (answered || !checking || !direct(source))
    };
    // Terminadas las pruebas, una que respondió va antes que una sin probar. Cada grupo ya va por
    // idioma y rapidez.
    let ended = listed.iter().any(|source| source.fastest);
    let at = groups.iter().find_map(|group| {
        let first = |good: &dyn Fn(&Source) -> bool| group.clone().find(|&at| good(&listed[at]));
        (ended.then(|| first(&answered)).flatten()).or_else(|| first(&works))
    })?;
    let title = match listed[at].fastest {
        true => "Respuesta más rápida",
        false => FIRST,
    };
    Some((title, at))
}

/// Cuál enseña la ficha: solo una que ya respondió (CA-195.1). La última usada o, del primer grupo con
/// alguna, la que mejor encaja en idioma, subtítulos, calidad y rapidez (CA-195.2). Mientras se
/// busca, solo la usada o una del primer grupo que lo cumpla todo (CA-195.4).
fn answered(
    listed: &[Source],
    groups: &[Range<usize>],
    coming: bool,
    key: &TableKey,
) -> Option<(&'static str, usize)> {
    // Un enlace directo cuyas pistas aún se leen no cuenta: falta su idioma (CA-183.2).
    let responded = |source: &Source| {
        matches!(source.link, Some(Link::Alive(_)))
            && source.seeders != Some(0)
            && !(source.checking && matches!(source.stream.source, StreamSource::Url(_)))
    };
    if let Some(remembered) = &key.last
        && let Some(at) =
            (listed.iter()).position(|source| source.last.is_some() && responded(source))
    {
        return Some((remembered.title(), at));
    }
    if key.searching && coming {
        return None;
    }
    // La de otra película no se propone (CA-195.6).
    let ready = |source: &Source| responded(source) && !source.other;
    let perfect = |source: &Source| {
        source.first && source.subs && !source.cam && quality_rank(source.lines, key.uhd) == 0
    };
    // Con un orden elegido en los filtros, manda el de la lista.
    let score = |&at: &usize| {
        let source: &Source = &listed[at];
        let speed = match source.link {
            Some(Link::Alive(after)) => after,
            _ => Duration::MAX,
        };
        (key.order == Order::Default).then(|| {
            let quality = quality_rank(source.lines, key.uhd);
            (source.rank, !source.subs, source.cam, quality, speed)
        })
    };
    let groups = if key.searching {
        &groups[..groups.len().min(1)]
    } else {
        groups
    };
    let at = groups.iter().find_map(|group| {
        (group.clone())
            .filter(|&at| ready(&listed[at]) && (!key.searching || perfect(&listed[at])))
            .min_by_key(score)
    })?;
    let title = match listed[at].fastest {
        true => "Respuesta más rápida",
        false => FIRST,
    };
    Some((title, at))
}

/// Si el nombre de la fuente es de otra película, por el año, y si dice que se grabó en cine
/// (CA-195.6). Las palabras del título no cuentan: «1917» o «Blade Runner 2049» no son años.
fn suspect(stream: &Stream, title: &str, year: Option<u16>) -> (bool, bool) {
    const CINEMA: [&str; 9] = [
        "cam", "camrip", "hdcam", "hqcam", "hdts", "hdtc", "telesync", "telecine", "tsrip",
    ];
    let words = |text: &str| -> Vec<String> {
        (text.split(|of: char| !of.is_alphanumeric()))
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let own = words(title);
    let file = stream.file_name.as_deref().unwrap_or_default();
    let said: Vec<_> = (file.lines())
        .chain(stream.description.lines())
        .chain(stream.name.lines())
        // Las semillas y el tamaño no son parte del nombre.
        .filter(|line| !line.contains(['👤', '💾']))
        .flat_map(words)
        .filter(|word| !own.contains(word))
        .collect();
    let mut years = (said.iter())
        .filter(|word| word.len() == 4)
        .filter_map(|word| word.parse::<u16>().ok())
        .filter(|found| (1900..2100).contains(found))
        .peekable();
    let other = year
        .is_some_and(|year| years.peek().is_some() && years.all(|found| found.abs_diff(year) > 1));
    let cam = said.iter().any(|word| CINEMA.contains(&word.as_str()));
    (other, cam)
}

/// Puesto de una calidad: primero la que el equipo aprovecha, luego la otra, 720p, las demás y,
/// al final, las que no la dicen.
fn quality_rank(lines: u16, uhd: bool) -> u8 {
    match lines {
        2160 | 4320 => u8::from(!uhd),
        1080 => u8::from(uhd),
        720 => 2,
        0 => 4,
        _ => 3,
    }
}

/// Si un subtítulo en `found` le sirve a quien pide `wanted`: un español sin precisar vale para
/// cualquiera.
fn serves(found: Language, wanted: Language) -> bool {
    let spanish = |of| of == Language::Spanish || Language::SPANISH_VARIANTS.contains(&of);
    found == wanted
        || (found == Language::Spanish && spanish(wanted))
        || (wanted == Language::Spanish && spanish(found))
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
    /// Se está probando o es de las siguientes (CA-158.8).
    waiting: bool,
    /// La etiqueta de la fuente recordada.
    last: Option<&'static str>,
    /// Cómo va o en qué quedó la prueba de su conexión (HU-122).
    link: Option<Link>,
    /// Es la que antes respondió.
    pub(crate) fastest: bool,
    /// Es del primer idioma elegido; sin ninguno, todas lo son.
    first: bool,
    /// Es de alguno de los idiomas preferidos; sin ninguno, todas lo son. Se decide con lo que
    /// dicen todos los addons que la dan.
    preferred: bool,
    /// El puesto de su idioma entre los que van primero.
    rank: usize,
    /// Trae subtítulos del idioma del perfil; sin uno elegido, todas.
    subs: bool,
    /// Las líneas de su calidad; 0 si no la dice.
    lines: u16,
    /// Su nombre trae el año de otra película.
    other: bool,
    /// Grabada en cine.
    cam: bool,
    /// La bandera y el nombre corto del audio que se ve.
    heard: Option<(Option<Language>, String)>,
    /// El audio que se ve es un español que no dice cuál (CA-159.4).
    vague: bool,
    /// Los códigos de los subtítulos.
    codes: Option<String>,
    /// El primer subtítulo, para la insignia de la ficha.
    subbed: Option<Subbed>,
}

impl Source {
    /// Si la ficha debe cambiar `old` por esta: la última usada o una mejor en idioma, subtítulos,
    /// copia o calidad. Por rapidez no cambia, para que no salte entre iguales (CA-195.4).
    pub(crate) fn improves(&self, old: &Self, uhd: bool) -> bool {
        let score = |of: &Self| (of.rank, !of.subs, of.cam, quality_rank(of.lines, uhd));
        old.last.is_none() && (self.last.is_some() || score(self) < score(old))
    }

    fn new(source: &ReadSource, state: Option<&Check>, key: &TableKey) -> Self {
        let stream = &source.stream;
        let torrent = matches!(stream.source, StreamSource::Torrent(_));
        let checked = match state {
            Some(Check::Known(found)) => Some(found),
            _ => None,
        };
        let (audio, subtitles) = if key.languages {
            let found = source.languages(checked.map(|found| found.audio.clone()));
            let wanted = wanted(&found, key);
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
                subbed: external.is_some().then_some(Subbed::With(None)),
                codes: external,
            }
        };
        let subtitles = subtitles.or_else(|| {
            (shown.codes.as_deref() == Some(NO_SUBTITLES))
                .then(|| (NO_SUBTITLES.into(), "sin subtítulos en el archivo".into()))
        });
        // Una «multi audio» dice su idioma y aun así se comprueba (CA-65.3).
        let note = state
            .filter(|_| key.languages && (audio.is_none() || checked.is_none()))
            .map(check_note);
        let video = checked.and_then(|found| found.subtitles.as_deref());
        let subs = key.subtitles.is_none_or(|wanted| {
            labels::subtitle_languages(video, source, Some(wanted))
                .is_some_and(|found| found.iter().any(|&of| serves(of, wanted)))
        });
        let (other, cam) = suspect(stream, &key.title, key.year);
        Self {
            id: source.id,
            other,
            cam,
            rank: 0,
            subs,
            lines: source.resolution,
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
            waiting: false,
            last: None,
            link: None,
            fastest: false,
            first: false,
            preferred: false,
            vague: matches!(shown.heard, Some((Some(Language::Spanish), _))),
            heard: shown.heard,
            subbed: shown.subbed,
            codes: shown.codes,
            stream: stream.clone(),
        }
    }

    /// El idioma de su grupo en la lista; sin él no lleva cabecera.
    fn spoken(&self) -> Option<Language> {
        (self.heard.as_ref()).map(|(language, _)| language.unwrap_or(Language::OTHER))
    }

    /// Lo que la ficha dice de ella antes de reproducirla.
    pub(crate) fn badges(&self) -> Badges {
        Badges {
            quality: self.resolution.clone(),
            audio: (self.heard.clone())
                .map(|(language, name)| (language.unwrap_or(Language::OTHER), name)),
            subtitles: self.subbed,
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

    /// El único aviso del pie, para que quepa el addon: por qué se propone (`lead`) o que es la
    /// recordada y, si no lo es, qué puede ser un español sin precisar (CA-159.4). «Respuesta más
    /// rápida» le cede el sitio porque ya se ve en su columna.
    fn notice(&self, lead: Option<&'static str>) -> Option<&'static str> {
        if self.last.is_none() && self.vague {
            return Some(EITHER_SPANISH);
        }
        lead.or(self.last)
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
}

/// Los datos de las insignias de la ficha (HU-175).
#[derive(Clone)]
pub(crate) struct Badges {
    /// La resolución, como «1080p».
    pub(crate) quality: Option<String>,
    /// El idioma del audio y su nombre corto.
    pub(crate) audio: Option<(Language, String)>,
    /// `None` si no se sabe de ninguno.
    pub(crate) subtitles: Option<Subbed>,
}

/// Lo que se sabe de los subtítulos.
#[derive(Clone, Copy)]
pub(crate) enum Subbed {
    /// Se miró el archivo y no trae.
    Without,
    /// Trae, con su primer idioma si se sabe.
    With(Option<Language>),
}

/// Lo que se dice de un español sin precisar.
const EITHER_SPANISH: &str = "Puede ser latino o castellano";

/// La celda de un archivo que se miró y no trae subtítulos.
const NO_SUBTITLES: &str = "No";

/// De los elegidos, el que mejor sirve una fuente que trae `found`; la del grupo de español sin
/// precisar empieza por él (CA-168.1).
fn wanted(found: &[Language], key: &TableKey) -> Option<Language> {
    let chosen = key.tab.languages();
    if vague_spanish(chosen, found) {
        return Some(Language::Spanish);
    }
    (chosen.iter().copied())
        .min_by_key(|language| language.distance(found))
        .or(key.profile)
}

/// Los textos cortos y enteros del audio y los subtítulos de una fuente.
struct Shown {
    heard: Option<(Option<Language>, String)>,
    codes: Option<String>,
    subbed: Option<Subbed>,
}

impl Shown {
    fn read(
        source: &ReadSource,
        checked: Option<&application::SourceLanguages>,
        key: &TableKey,
    ) -> Self {
        let found = source.languages(checked.map(|found| found.audio.clone()));
        let wanted = wanted(&found, key);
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
        let video = checked.and_then(|found| found.subtitles.as_deref());
        let subtitles = labels::subtitle_languages(video, source, key.subtitles);
        // Se miró el archivo y no trae ninguno completo; sin mirarlo no se dice (CA-159.3).
        let none = subtitles.is_none() && video.is_some_and(<[_]>::is_empty);
        let codes = match &subtitles {
            Some(found) => Some(codes(found)),
            None => none.then(|| NO_SUBTITLES.to_owned()),
        };
        let subbed = match &subtitles {
            Some(found) => Some(Subbed::With(found.first().copied())),
            None => none.then_some(Subbed::Without),
        };
        Self {
            heard,
            codes,
            subbed,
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
    /// El perfil tiene idiomas que usar.
    pub profile: bool,
    /// Los grupos ocultos.
    pub hidden: HiddenGroups,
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
    /// Fila con el foco, en ella o en su botón.
    pub focused: Option<RowId>,
    /// El foco está en el botón de la fila.
    pub on_button: bool,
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
    /// La mascota del panel sin fuentes.
    pub mascot: &'a Rc<RefCell<Option<Mascot>>>,
    /// La fila de la fuente que la ficha enseña, que lleva la marca (CA-176.2).
    pub marked: Option<RowId>,
    /// Ancho del panel (rem).
    pub width: f32,
    /// Las filas de Televisión: calidad arriba y subtítulos debajo.
    pub television: bool,
    /// Pueden llegar o reordenarse filas: la tarjeta va en su alto máximo, con la lista acotada
    /// para poder mantener en su sitio la que se mira.
    pub tall: bool,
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
            let mut content = vec![body];
            content.extend((!draft.all_languages).then(|| self.totals().into_any_element()));
            // La lista de idiomas no tiene alto propio; las opciones sí, y pueden pasar del de
            // las fuentes para no quedar bajo el pie.
            let options = !draft.all_languages;
            let frame = self.frame(!options, options);
            return SidePanel {
                dialog: DIALOG,
                subject: self.title,
                title,
                close_key: "sources/close",
                note: None,
                below: false,
                inset: true,
                back: true,
                width: self.width,
                frame,
                tools: None,
            }
            .render(content, |view, cx| view.dismiss_sources(cx), cx);
        }
        let rows = self.table.found > 0;
        // Con fuentes o a la espera de ellas el panel no cambia de partes: movería las filas.
        let fixed = match self.state {
            StreamsState::Loading => true,
            StreamsState::Failed { .. } => false,
            StreamsState::Ready(_) => rows || self.searching,
        };
        let starting = self.waiting || self.engine == Engine::Starting;
        // Con torrents lo dice la línea del motor; si no, la cabecera.
        let note = if starting && fixed && !self.engine_line() {
            Some(SharedString::from(STARTING))
        } else {
            // Las pruebas se leen en «Filtros y orden» (CA-179.5).
            self.progress().filter(|_| self.searching)
        };
        let mut content = Vec::new();
        content.extend(self.error.map(|error| error_box(error).into_any_element()));
        match self.state {
            StreamsState::Failed { message, retryable } => {
                content.push(self.failure(message, *retryable, cx));
            }
            StreamsState::Loading => {
                content.push(self.under_columns(self.placeholder_list(), None));
            }
            StreamsState::Ready(found) if !fixed => content.push(self.nothing(&found.report, cx)),
            StreamsState::Ready(found) => {
                content.extend(self.engine_notice(cx).map(IntoElement::into_any_element));
                content.extend(
                    (self.download).map(|download| self.sizes(download, cx).into_any_element()),
                );
                // Con la conexión lenta, es durante esta espera cuando hace falta decirlo.
                content.extend(
                    connection_line(&found.report, self.searching)
                        .map(|line| secondary().child(line).into_any_element()),
                );
                let hidden = (self.table).filtered_out(&self.qualities, &self.tab, self.searching);
                if hidden {
                    content.push(self.nothing_matches(cx));
                } else {
                    let list = self.list(cx);
                    let detail = self.detail(cx);
                    content.push(self.under_columns(list, detail));
                }
            }
        }
        // Solo una lista deja que la tarjeta se ajuste a lo que mide.
        let listed = fixed && self.table.found > 0 && !self.nothing_visible();
        let shown = self.table.rows.len();
        let noun = if shown == 1 { "fuente" } else { "fuentes" };
        let subject = match shown {
            0 => self.title.clone(),
            shown => format!("{} · {shown} {noun}", self.title),
        };
        let frame = self.frame(!listed || self.tall, false);
        let body = div().min_h_0().flex().flex_col().gap_2();
        let body = match frame {
            Frame::Card { .. } => body.flex_auto(),
            _ => body.flex_1(),
        };
        let tools = fixed.then(|| self.filters_button(cx).into_any_element());
        SidePanel {
            frame,
            tools,
            dialog: DIALOG,
            subject,
            title: if self.download.is_some() {
                "Descargar"
            } else {
                "Otra versión"
            },
            close_key: "sources/close",
            note,
            below: true,
            inset: true,
            back: false,
            width: self.width,
        }
        .render(
            vec![body.children(content).into_any_element()],
            |view, cx| view.dismiss_sources(cx),
            cx,
        )
    }

    /// Tarjeta en Escritorio y panel lateral en Televisión (AD-239).
    fn frame(&self, tall: bool, roomy: bool) -> Frame {
        if self.television {
            Frame::Television
        } else {
            Frame::Card { tall, roomy }
        }
    }

    /// Los filtros no dejan ninguna fila.
    fn nothing_visible(&self) -> bool {
        (self.table).filtered_out(&self.qualities, &self.tab, self.searching)
    }

    /// Cuántas fuentes quedan y cómo van las pruebas, bajo los filtros (CA-179.5).
    fn totals(&self) -> Div {
        let total = self.table.total;
        let noun = if total == 1 { "fuente" } else { "fuentes" };
        let count = (total > 0).then(|| format!("{} de {total} {noun}", self.table.rows.len()));
        secondary()
            .debug_selector(|| "sources-totals".into())
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .justify_between()
            .gap_3()
            .px_3()
            .children(count)
            .children(self.progress().map(|note| {
                div()
                    .id("sources-progress")
                    .debug_selector(|| "sources-progress".into())
                    .role(gpui::accesskit::Role::Status)
                    .aria_label(note.clone())
                    .child(note)
            }))
    }

    fn row_height(&self) -> f32 {
        if self.television { TV_ROW } else { ROW }
    }

    /// Lo que dice la cabecera mientras faltan addons (CA-149.2) o el pie durante las pruebas.
    fn progress(&self) -> Option<SharedString> {
        if !self.searching {
            let (of, wanted) = self.table.answers?;
            return Some(format!("Respondieron: {of} de {wanted}").into());
        }
        let (of, total) = self.answered.filter(|_| self.table.found > 0)?;
        Some(searching_more(total.saturating_sub(of)).into())
    }

    /// Que aún no hay ninguna fila, sobre las de carga (CA-161.6).
    fn loading_line(&self) -> Div {
        let text = match self.answered {
            Some((of, total)) => searching_more(total.saturating_sub(of)),
            None => "Buscando fuentes".to_owned(),
        };
        secondary()
            .debug_selector(|| "sources-loading".into())
            .flex_shrink_0()
            .px_3()
            .py_1()
            .child(text)
    }

    /// La columna antes de la respuesta: las semillas al ordenar por ellas y, con el motor
    /// apagado, el tipo.
    fn kind_title(&self) -> Option<&'static str> {
        if self.table.by_seeds {
            Some("Semillas")
        } else {
            (self.engine != Engine::On).then_some("Tipo")
        }
    }

    /// `list` bajo los títulos de las columnas, pegados a ella. Solo en Escritorio: las filas de
    /// Televisión no son una tabla. `foot` va pegado debajo, sin el hueco entre partes del panel,
    /// para no quitarle filas a la lista.
    fn under_columns(&self, list: AnyElement, foot: Option<AnyElement>) -> AnyElement {
        if self.television {
            return list;
        }
        div()
            .flex_auto()
            .min_h_0()
            .flex()
            .flex_col()
            .child(look::columns(self.kind_title()))
            .child(list)
            .children(foot)
            .into_any_element()
    }

    /// Las filas por venir, con la forma de las que llegan.
    fn ghosts(&self, count: usize) -> Div {
        if self.television {
            look::ghosts(count, self.row_height())
        } else {
            look::table_ghosts(count, self.row_height(), self.kind_title().is_some())
        }
    }

    /// Los títulos y las filas por venir, antes de que llegue ninguna.
    fn placeholder_list(&self) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.loading_line())
            .child(self.ghosts(GHOSTS))
            .into_any_element()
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
                .children(language.map(|language| language_flag(language, theme::text())))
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
            .child(secondary().px_3().child(if self.download.is_some() {
                "Varios a la vez. Solo para esta descarga."
            } else {
                "Varios a la vez. Se guardan al aplicar."
            }))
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
        // Sin ninguna, como al volver de los filtros, la propuesta.
        let find = |id: RowId| self.table.rows.iter().find(|source| source.id == id);
        row.and_then(find)
            .or_else(|| self.table.lead.and_then(|(_, lead)| find(lead)))
    }

    /// La fila señalada, que va en marfil (CA-161.2). Con el foco en su botón no lleva el color,
    /// que taparía el anillo.
    fn lit(&self, cx: &mut App) -> Option<RowId> {
        if self.on_button {
            None
        } else if input::ring_visible(cx) {
            self.focused
        } else {
            let lead = (self.marked.or(self.table.lead.map(|(_, lead)| lead)))
                .map(|lead| self.focused.unwrap_or(lead));
            // En la tarjeta, además, la que está bajo el puntero muestra «Elegir» (CA-179.4).
            self.pointed.filter(|_| !self.television).or(lead)
        }
    }

    /// La fila que enseña sus datos: solo la que se enfoca o se apunta (CA-176.5).
    fn described(&self, cx: &mut App) -> Option<RowId> {
        if input::ring_visible(cx) {
            self.focused.or(self.pointed)
        } else {
            self.pointed.or(self.focused)
        }
    }

    /// El pie de la tabla de Escritorio: los datos de la fila señalada o, sin ella, de la
    /// propuesta (CA-194.2). Mide siempre lo mismo para que las filas no salten.
    fn detail(&self, cx: &mut App) -> Option<AnyElement> {
        let id = self.described(cx).or_else(|| self.lit(cx));
        let source = self.table.rows.iter().find(|source| Some(source.id) == id);
        (!self.television).then(|| {
            div()
                .flex_shrink_0()
                // Una línea de 1 rem y su margen: cada píxel de más es una fila menos.
                .h(rems(1.25))
                .px_3()
                .border_t_1()
                .border_color(theme::hover())
                .pt_1()
                .children(
                    source.map(|source| self.about(source).text_color(theme::text_secondary())),
                )
                .into_any_element()
        })
    }

    /// Tamaño, semillas, respuesta, addon y archivo, en una línea (CA-176.5).
    fn about(&self, source: &Source) -> Div {
        let (addon, n) = source.id;
        let last = source.last.is_some();
        // Por qué se propone (CA-161.4) o, sin proponerla, que es la recordada (CA-75.4).
        let why = (self.table.lead)
            .filter(|&(title, id)| id == source.id && title != FIRST)
            .map(|(title, _)| title);
        let why = source.notice(why);
        let vague = why == Some(EITHER_SPANISH);
        let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
        // En la tabla, lo que ya tiene columna no se repite.
        let narrow = self.television;
        let seeds = narrow || !self.table.by_seeds;
        let data = [
            (narrow && torrent && self.engine != Engine::On).then(|| "Torrent".to_owned()),
            source.size.clone().filter(|_| narrow),
            source.seeders.filter(|_| seeds).map(seeds_text),
            (source.response().filter(|_| narrow)).map(|after| format!("Responde en {after}")),
            Some(source.stream.addon.clone()),
            Some(source.version.clone()),
        ];
        let data: Vec<_> = data.into_iter().flatten().collect();
        let text = why.map(str::to_owned).into_iter().chain(data);
        div()
            .debug_selector(|| "sources-detail".into())
            .flex()
            .min_w_0()
            .map(|line| match self.television {
                true => line
                    .pl(rems(1.5))
                    .text_size(rems(0.8125))
                    .line_height(rems(1.)),
                false => line.text_size(rems(0.75)).line_height(rems(1.)),
            })
            .when(last, |line| {
                line.child(div().debug_selector(move || format!("source-last-{addon}-{n}")))
            })
            .when(vague, |line| {
                line.child(div().debug_selector(move || format!("source-vague-{addon}-{n}")))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    // En la tarjeta la fila no da para una segunda línea; en Televisión, sí.
                    .map(|data| match self.television {
                        true => data.line_clamp(2).text_ellipsis(),
                        false => data.truncate(),
                    })
                    .child(text.collect::<Vec<_>>().join("  ·  ")),
            )
    }

    /// Lo que hace elegir una fuente al descargar.
    fn download_action(&self) -> Option<&'static str> {
        self.download.map(|_| "Descargar")
    }

    /// Si hay torrents que esperan al motor.
    fn engine_line(&self) -> bool {
        let torrent = |source: &Source| matches!(source.stream.source, StreamSource::Torrent(_));
        self.engine != Engine::On && self.table.rows.iter().any(torrent)
    }

    /// Sobre la tabla, que el motor está apagado y cómo encenderlo (CA-161.5 y CA-160.8).
    fn engine_notice(&self, cx: &mut Context<MovieView>) -> Option<Div> {
        let starting = self.waiting || self.engine == Engine::Starting;
        let off = matches!(
            self.engine,
            Engine::Off | Engine::Asking | Engine::Failed(_)
        );
        (self.engine_line() && (starting || off)).then(|| {
            div()
                .debug_selector(|| "sources-engine-off".into())
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_3()
                // El alto del botón: al arrancar, la tabla no se mueve.
                .min_h(rems(2.5))
                .pl_3()
                .text_sm()
                .child(
                    div()
                        .when(starting, |text| {
                            text.debug_selector(|| "sources-waiting".into())
                        })
                        .flex_1()
                        .min_w_0()
                        .child(if starting {
                            STARTING
                        } else {
                            "Motor de torrents apagado"
                        }),
                )
                .children(off.then(|| {
                    input::clickable(
                        button("sources-engine-on", "Activar", theme::surface_2())
                            .role(gpui::accesskit::Role::Button)
                            .aria_label("Activar el motor de torrents"),
                        Spot::new("sources/engine").in_dialog(DIALOG),
                        cx,
                        |view, _, _, cx| view.ask_engine(cx),
                    )
                }))
        })
    }

    /// Lo que pesa la fuente en la que se está y lo que cabe (CA-140.5).
    fn sizes(&self, download: Download, cx: &mut App) -> Div {
        let size = self.current(cx).map(|source| match &source.size {
            Some(size) => format!("Tamaño: {size}"),
            None => "Tamaño desconocido".to_owned(),
        });
        let free = (download.free).map(|free| format!("Espacio libre: {}", size_text(free)));
        div()
            .debug_selector(|| "sources-sizes".into())
            // El mismo margen que las filas y sus títulos.
            .px_3()
            .flex()
            .flex_shrink_0()
            // Dos tamaños de letra, centrados entre sí.
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(size.unwrap_or_else(|| "Tamaño: elige una fuente".to_owned())),
            )
            .children(free.map(|free| secondary().child(free)))
    }

    /// Tras las filas para descargar: las que no se ofrecen (CA-140.6).
    fn not_offered(&self, cx: &mut Context<MovieView>) -> Div {
        let text = match self.table.tested.hls {
            1 => "1 fuente HLS no se puede descargar.".to_owned(),
            hls => format!("{hls} fuentes HLS no se pueden descargar."),
        };
        // Si no queda ninguna otra, pedirlas otra vez.
        let again = (!self.searching && self.table.total == 0).then(|| retry(cx));
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .items_start()
            .gap_2()
            .py_1()
            // El mismo margen que las filas.
            .px_3()
            .child(
                secondary()
                    .debug_selector(|| "sources-hls".into())
                    .child(text),
            )
            .children(again)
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
        let notice = self.table.none_in(&self.tab, self.searching);
        let items = self.table.items(notice);
        let painted = self.painted_rows(&items);
        let lit = self.lit(cx);
        let entry = self.table.entry();
        let proposed = self
            .marked
            .or(self.table.lead.map(|(_, lead)| lead))
            .or_else(|| self.table.rows.first().map(|source| source.id));
        let shown: Vec<_> = (items.iter().enumerate())
            .map(|(slot, &item)| {
                let first = self.table.stop(item) == entry;
                match item {
                    Item::Row(i) => {
                        let source = &self.table.rows[i];
                        let proposed = proposed == Some(source.id);
                        // Lejos de la vista, un hueco igual de alto: una lista larga cuesta lo
                        // mismo que una corta y cada fila sigue siendo el hijo `slot`. La
                        // propuesta y la enfocada se pintan siempre: el foco puede ir a ellas.
                        if proposed || painted.contains(&slot) || self.focused == Some(source.id) {
                            let spot = (first, proposed, lit == Some(source.id));
                            self.source_row(spot, slot, source, &anchored, cx)
                        } else {
                            div()
                                .h(rems(self.row_height()))
                                .flex_shrink_0()
                                .into_any_element()
                        }
                    }
                    Item::NoLanguage => none_in(&self.tab).into_any_element(),
                    // En la tabla el idioma lo dice su columna; el hueco mantiene los puestos.
                    Item::Language(_) if !self.television => div().into_any_element(),
                    Item::Language(language) => {
                        language_header(language, self.television).into_any_element()
                    }
                    Item::Title(section) => self.group_title(section, slot, first, cx),
                    Item::Quiet => look::group("No respondieron", self.television)
                        .debug_selector(|| "sources-quiet".into())
                        .into_any_element(),
                }
            })
            .collect();
        let pitch = (self.row_height() + ROW_GAP) * self.rem;
        let (scroll, len) = (self.scroll.clone(), items.len());
        // Al pintar, el foco pudo llevar la lista a otra parte: otro fotograma con esas filas.
        let watch = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                if moving {
                    // Otro fotograma, para medir el hueco justo.
                    window.request_animation_frame();
                }
                let height = f32::from(scroll.bounds().size.height);
                let seen = in_view(-f32::from(scroll.offset().y), height, pitch);
                if seen.start < painted.start.min(len) || seen.end.min(len) > painted.end {
                    window.request_animation_frame();
                }
            },
        );
        let list = div()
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
            .children(self.searching.then(|| {
                // Sin ninguna fila, las de carga ocupan su sitio.
                let count = if self.table.rows.is_empty() {
                    GHOSTS
                } else {
                    3
                };
                div()
                    .flex_shrink_0()
                    .children(self.table.rows.is_empty().then(|| self.loading_line()))
                    .child(self.ghosts(count))
            }))
            .when(self.table.tested.hls > 0, |list| {
                list.child(self.not_offered(cx))
            })
            // Siempre está, aunque mida cero: `held_room` lo busca en este sitio.
            .child(div().h(room).flex_shrink_0())
            .child(watch.absolute().size_0());
        // En la tarjeta la lista mide lo que sus filas, hasta el alto máximo.
        let card = !self.television;
        let fit = |of: gpui::Stateful<Div>| if card { of.flex_auto() } else { of };
        let list = fading_list(self.scroll, fit(list), cx);
        let list = if card {
            list.flex_auto()
        } else {
            list.flex_1()
        };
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
        div()
            .map(|wrapper| {
                if card {
                    wrapper.flex_auto()
                } else {
                    wrapper.flex_1()
                }
            })
            .min_h_0()
            .flex()
            .flex_col()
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

    /// Los hijos cuyas filas se pintan enteras. Un título mide casi como una fila.
    fn painted_rows(&self, items: &[Item]) -> std::ops::Range<usize> {
        let bounds = self.scroll.bounds().size;
        let pitch = (self.row_height() + ROW_GAP) * self.rem;
        // Antes del primer fotograma no hay medidas: caben menos que en toda la ventana.
        let height = if bounds.height > px(0.) {
            f32::from(bounds.height)
        } else {
            self.window_height
        };
        let anchored = self.anchor.and_then(|anchor| {
            let row = |item: &Item| match *item {
                Item::Row(i) => self.table.rows[i].id == anchor.row,
                _ => false,
            };
            let at = items.iter().position(row)?;
            Some(at as f32 * pitch - f32::from(anchor.y))
        });
        let top = anchored.unwrap_or_else(|| -f32::from(self.scroll.offset().y));
        let seen = in_view(top, height, pitch);
        seen.start.saturating_sub(OVERDRAW)..seen.end + OVERDRAW
    }

    /// El título de un grupo, que lo oculta o lo muestra (CA-168.4).
    fn group_title(
        &self,
        section: Section,
        slot: usize,
        first: bool,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let Section { group, count, .. } = section;
        let open = !match group {
            Group::Spanish => self.hidden.spanish,
            Group::Unknown => self.hidden.unknown,
        };
        let noun = if count == 1 { "fuente" } else { "fuentes" };
        let title = look::fold(
            group.key().into(),
            group.name(),
            count,
            open,
            self.row_height(),
            self.television,
        )
        .debug_selector(move || group.selector().into())
        .role(gpui::accesskit::Role::Button)
        .aria_expanded(open)
        .aria_label(format!("{}, {count} {noun}", group.name()));
        let mut spot = Spot::new(group.key())
            .in_dialog(DIALOG)
            .in_list(self.scroll, slot);
        if first {
            spot = spot.toward(Dir::Up, FILTERS);
            // Sin ninguna fila, el foco empieza en el primer título.
            if self.table.rows.is_empty() {
                spot = spot.initial();
            }
        }
        input::clickable(title, spot, cx, move |view, _, _, cx| {
            view.toggle_group(group, cx);
        })
        .into_any_element()
    }

    /// La fila de `source`, que es el hijo `slot` de la lista.
    fn source_row(
        &self,
        (first, proposed, lit): (bool, bool, bool),
        slot: usize,
        source: &Source,
        anchored: &Rc<Cell<Option<LayoutId>>>,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let id = source.id;
        // Arriba desde la primera fila se vuelve al botón de los filtros.
        let spot = |key: String| {
            let spot = Spot::new(key).in_dialog(DIALOG).in_list(self.scroll, slot);
            if first {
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
        // En la tabla de Escritorio los datos van al pie (`detail`), no en la fila.
        let described = self.television && self.described(cx) == Some(id);
        let row = row(
            source,
            self.engine == Engine::On,
            self.download_action(),
            lit,
            self.row_height(),
        )
        // Con los datos en dos líneas la fila de Televisión crece.
        .when(described, |row| {
            row.h_auto().min_h(rems(self.row_height())).py(rems(0.375))
        })
        .child(if self.television {
            self.cells(source, lit, &spot, cx)
        } else {
            let row = div().h(rems(1.5));
            look::grid(row, self.table_cells(source, lit, &spot, cx))
        })
        .children(described.then(|| {
            let ink = if lit {
                theme::on_ivory()
            } else {
                theme::text_secondary()
            };
            self.about(source).text_color(ink)
        }))
        .on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
            view.listing.point(id, *hovered);
            cx.notify();
        }));
        let row = input::clickable(
            row,
            if proposed {
                row_spot.initial()
            } else {
                row_spot
            },
            cx,
            move |view, event, window, cx| {
                let now = cx.background_executor().now();
                if !view.listing.stale_click(event, id, cx)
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
        (filled, ink): (bool, gpui::Rgba),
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
        // Apagado mientras trabaja.
        let ink = if busy {
            gpui::Rgba { a: 0.35, ..ink }
        } else {
            ink
        };
        let button = look::round(key.clone().into(), data, filled, ink);
        let button = named(button, name, Some(&key)).debug_selector(move || key.clone());
        let of = source.stream.source.clone();
        let spot = spot.toward(Dir::Left, row_key(id));
        input::clickable(button, spot, cx, move |view, event, _, cx| {
            // Pulsarlo no reproduce.
            cx.stop_propagation();
            if view.listing.stale_click(event, id, cx) {
                return;
            }
            match &of {
                of if retry => view.test(of.clone(), cx),
                StreamSource::Torrent(file) => view.check(file.clone(), cx),
                StreamSource::Url(_) => {}
            }
        })
    }

    /// Lo que se ve de la fila de `source` en Televisión: calidad, subtítulos, su prueba y la marca.
    fn cells(
        &self,
        source: &Source,
        lit: bool,
        spot: &impl Fn(String) -> Spot,
        cx: &mut Context<MovieView>,
    ) -> Div {
        let (addon, n) = source.id;
        let engine_on = self.engine == Engine::On;
        let retry = source.retryable(engine_on);
        let check = engine_on && source.checkable && !retry;
        // Sobre el marfil, los datos van en oscuro (CA-161.2).
        let (ink, strong) = if lit {
            (theme::on_ivory(), theme::on_ivory())
        } else {
            (theme::text_secondary(), theme::text())
        };
        // Al probar un torrent se leen sus subtítulos; un enlace directo no los dice.
        let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
        let reading = source.codes.is_none() && (source.checking || source.waiting && torrent);
        let none = move || format!("source-no-quality-{addon}-{n}");
        let quality = div()
            .text_lg()
            .line_height(rems(1.25))
            .font_weight(FontWeight::SEMIBOLD)
            .child(match &source.resolution {
                Some(resolution) => div().child(SharedString::from(resolution.clone())),
                None => div()
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(ink)
                    .debug_selector(none)
                    .child(NO_QUALITY),
            });
        // Marca de que la fila dice su idioma, que está en la cabecera del grupo.
        let quality = quality.children(
            (source.heard.is_some())
                .then(|| div().debug_selector(move || format!("source-audio-{addon}-{n}"))),
        );
        let subtitles = if reading {
            div()
                .child("Comprobando…")
                .debug_selector(move || format!("source-loading-subtitles-{addon}-{n}"))
        } else {
            match source.subbed.filter(|_| said(source)) {
                Some(subbed) => subtitles_mark(subbed, strong)
                    .debug_selector(move || format!("source-subtitles-{addon}-{n}")),
                None => div()
                    .child("Sin comprobar")
                    .debug_selector(move || format!("source-unchecked-{addon}-{n}")),
            }
        };
        let proposal = self.marked == Some(source.id);
        // Van bajo la calidad, más tenues.
        let subtitles = subtitles.text_sm().text_color(ink);
        let check_button = |cx: &mut Context<MovieView>| {
            let name = if source.note == Some(check_note(&Check::Failed)) {
                "No se pudo comprobar el idioma"
            } else {
                "Comprobar idioma del audio"
            };
            check.then(|| {
                let spot = spot(check_key(source.id));
                self.action_button(source, icon::UNKNOWN, name, (false, ink), spot, cx)
            })
        };
        let checked = || div().debug_selector(move || format!("source-check-{addon}-{n}"));
        let audio = match &source.heard {
            // Una «multi audio» dice su idioma y aun así se comprueba (CA-65.3).
            Some(_) => check_button(cx).map(|button| {
                if source.note.is_some() {
                    checked().child(button)
                } else {
                    div().child(button)
                }
            }),
            None if source.checking => Some(
                div()
                    .flex()
                    .items_center()
                    .children(check.then(|| {
                        let spot = spot(check_key(source.id));
                        self.action_button(
                            source,
                            icon::UNKNOWN,
                            "Comprobando idioma…",
                            (false, ink),
                            spot,
                            cx,
                        )
                    }))
                    .child(
                        // Si los subtítulos ya lo dicen, no se repite.
                        checked()
                            .text_sm()
                            .text_color(ink)
                            .children((!reading).then_some("Comprobando…")),
                    ),
            ),
            None if source.note.is_some() || check => {
                Some(checked().map(|cell| match check_button(cx) {
                    Some(button) => cell.child(button),
                    None => cell.child(look::unknown(ink)),
                }))
            }
            None => None,
        };
        let response = if retry {
            let spot = spot(check_key(source.id));
            let note = div().debug_selector(move || format!("source-link-{addon}-{n}"));
            Some(note.child(self.action_button(
                source,
                icon::ROTATE_CW,
                "Probar de nuevo",
                // Este lleva su propio fondo oscuro.
                (true, theme::text_secondary()),
                spot,
                cx,
            )))
        } else {
            match source.link {
                _ if source.waiting => None,
                // El tiempo se lee en la línea de datos; aquí solo queda su sitio.
                Some(_) => Some(div().debug_selector(move || format!("source-link-{addon}-{n}"))),
                None => Some(div().debug_selector(move || format!("source-untested-{addon}-{n}"))),
            }
        };
        // La marca de la propuesta o, al descargar, de la señalada, a la izquierda (CA-179.4).
        let mark = if proposal {
            let check = glyph(icon::CHECK, strong).size_4();
            Some(check.debug_selector(move || format!("source-proposal-{addon}-{n}")))
        } else {
            (lit && self.download.is_some()).then(|| glyph(icon::DOWNLOAD, strong).size_4())
        };
        let left = div()
            .w(rems(1.))
            .flex()
            .flex_none()
            .justify_center()
            .when(lit, |of| of.debug_selector(|| "sources-lit".into()))
            .children(mark);
        div()
            .flex()
            .items_center()
            .gap_2()
            // Con los datos debajo cabe en el mismo alto: la fila no crece ni empuja a las demás.
            .h(rems(2.25))
            .child(left)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(quality)
                    .child(subtitles.line_height(rems(1.))),
            )
            .children(audio)
            .children(response)
    }

    /// Las celdas de `source` en la tabla de Escritorio (CA-194.1).
    fn table_cells(
        &self,
        source: &Source,
        lit: bool,
        spot: &impl Fn(String) -> Spot,
        cx: &mut Context<MovieView>,
    ) -> look::Cells {
        let (addon, n) = source.id;
        let engine_on = self.engine == Engine::On;
        let retry = source.retryable(engine_on);
        let check = engine_on && source.checkable && !retry;
        // Sobre el marfil, los datos van en oscuro (CA-161.2).
        let (ink, strong) = if lit {
            (theme::on_ivory(), theme::on_ivory())
        } else {
            (theme::text_secondary(), theme::text())
        };
        let dash = || div().text_color(ink).child("—");
        let small = |selector: String| {
            div()
                .debug_selector(move || selector.clone())
                .text_sm()
                .text_color(ink)
        };
        let text = |value: &Option<String>, selector: String| match value {
            Some(value) => small(selector).child(value.clone()),
            None => dash(),
        };
        let loading = |kind: &'static str, width: f32| {
            div()
                .debug_selector(move || format!("source-loading-{kind}-{addon}-{n}"))
                .child(if lit {
                    skeleton::on_ivory(width, 0.75)
                } else {
                    skeleton::on_panel(width, 0.75)
                })
        };
        // Al probar un torrent se leen sus subtítulos; un enlace directo no los dice.
        let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
        let reading = source.codes.is_none() && (source.checking || source.waiting && torrent);
        let check_button = |cx: &mut Context<MovieView>| {
            let name = if source.note == Some(check_note(&Check::Failed)) {
                "No se pudo comprobar el idioma"
            } else {
                "Comprobar idioma del audio"
            };
            check.then(|| {
                let spot = spot(check_key(source.id));
                self.action_button(source, icon::UNKNOWN, name, (false, ink), spot, cx)
            })
        };
        let audio = match &source.heard {
            Some((language, name)) => div()
                .debug_selector(move || format!("source-audio-{addon}-{n}"))
                .flex()
                .items_center()
                .gap_2()
                .child(language_flag(language.unwrap_or(Language::OTHER), strong))
                .child(div().text_sm().child(name.clone()))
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
                        (false, ink),
                        spot,
                        cx,
                    )
                }))
                .child(small(format!("source-check-{addon}-{n}")).child("Comprobando…")),
            None if source.note.is_some() || check => div()
                .debug_selector(move || format!("source-check-{addon}-{n}"))
                .map(|cell| match check_button(cx) {
                    Some(button) => cell.child(button),
                    None => cell.child(look::unknown(ink)),
                }),
            None => div().child(look::unknown(ink)),
        };
        let response = if retry {
            let spot = spot(check_key(source.id));
            let note = div().debug_selector(move || format!("source-link-{addon}-{n}"));
            note.child(self.action_button(
                source,
                icon::ROTATE_CW,
                "Probar de nuevo",
                // Este lleva su propio fondo oscuro.
                (true, theme::text_secondary()),
                spot,
                cx,
            ))
        } else {
            match source.link {
                _ if source.waiting => loading("response", 1.875),
                Some(_) => text(&source.response(), format!("source-link-{addon}-{n}")),
                // Sin probar queda vacío: un «—» junto a los bloques de carga parecía un
                // resultado (CA-158.8).
                None => div().debug_selector(move || format!("source-untested-{addon}-{n}")),
            }
        };
        let kind = self.kind_title().map(|_| {
            if !self.table.by_seeds {
                return div().children((torrent && !engine_on).then(|| {
                    small(format!("source-torrent-{addon}-{n}"))
                        .text_color(if lit { ink } else { theme::warning() })
                        .child("Torrent")
                }));
            }
            let selector = format!("source-column-seeds-{addon}-{n}");
            if !torrent {
                return small(selector).child("Directo");
            }
            text(&source.seeders.map(|count| count.to_string()), selector)
        });
        // La propuesta lleva su marca; la señalada, lo que hace elegirla.
        let mark = if self.marked == Some(source.id) {
            Some(
                glyph(icon::CHECK, strong)
                    .size_4()
                    .debug_selector(move || format!("source-proposal-{addon}-{n}")),
            )
        } else {
            lit.then(|| {
                // El triángulo, relleno, pesa más: va más pequeño.
                let (mark, side) = match self.download {
                    Some(_) => (icon::DOWNLOAD, 1.),
                    None => (button::PLAY, 0.75),
                };
                glyph(mark, strong).size(rems(side))
            })
        };
        let quality = div()
            .font_weight(FontWeight::SEMIBOLD)
            // Marca de la fila señalada, lleve el icono que lleve.
            .when(lit, |cell| cell.debug_selector(|| "sources-lit".into()))
            .child(match &source.resolution {
                Some(resolution) => div().child(resolution.clone()),
                None => dash().debug_selector(move || format!("source-no-quality-{addon}-{n}")),
            });
        look::Cells {
            mark,
            quality,
            audio,
            subtitles: if reading {
                loading("subtitles", 2.125)
            } else if !said(source) {
                div().debug_selector(move || format!("source-unchecked-{addon}-{n}"))
            } else {
                match source.subbed {
                    Some(subbed) => subtitles_mark(subbed, strong)
                        .text_sm()
                        .debug_selector(move || format!("source-subtitles-{addon}-{n}")),
                    None => dash(),
                }
            },
            size: text(&source.size, format!("source-size-{addon}-{n}")),
            kind,
            response,
        }
    }

    /// Por qué no se pudo preguntar a los addons y qué lo resuelve (HU-151).
    fn failure(&self, message: &str, retryable: bool, cx: &mut Context<MovieView>) -> AnyElement {
        let (selector, scene, title, text) = failure_texts(message);
        let action = if needs_key(message) {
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
        let (kind, title, text) = nothing_texts(report, self.subject);
        let (selector, scene, actions) = match kind {
            Nothing::NoAddons => ("sources-empty", Scene::Waiting, vec![go(true, cx)]),
            Nothing::Silent => ("sources-silent", Scene::Asleep, vec![again(cx)]),
            Nothing::Unavailable => (
                "sources-unavailable",
                Scene::Refused,
                vec![again(cx), go(false, cx)],
            ),
        };
        let face = mascot(self.mascot.clone(), scene, mascot::PANEL);
        look::empty(face, title, text, actions)
            .debug_selector(move || selector.into())
            .into_any_element()
    }
}

/// Si el fallo se resuelve en la clave de TMDB.
pub(crate) fn needs_key(message: &str) -> bool {
    use crate::messages;
    matches!(message, messages::NO_KEY | messages::TMDB | messages::VAULT)
}

/// Lo que se dice de por qué no se pudo preguntar a los addons: su selector en el panel, la
/// escena, el título y el texto. La clave se resuelve en Catálogo; lo demás, reintentando o, si no
/// sirve, cerrando.
pub(crate) fn failure_texts(message: &str) -> (&'static str, Scene, &'static str, &str) {
    use crate::messages;
    match message {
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
    }
}

/// Por qué la búsqueda acabó sin ninguna fuente.
#[derive(Clone, Copy)]
pub(crate) enum Nothing {
    /// No hay addons instalados.
    NoAddons,
    /// Ninguno respondió.
    Silent,
    /// Respondieron y ninguno la tiene.
    Unavailable,
}

/// El título y el texto de una búsqueda sin fuentes (HU-150).
pub(crate) fn nothing_texts(
    report: &StreamsReport,
    subject: &str,
) -> (Nothing, &'static str, String) {
    let answered = report.addons.iter().filter(|a| a.result.is_ok()).count();
    if report.installed == 0 {
        (
            Nothing::NoAddons,
            "Aún no tienes addons",
            "Las fuentes para ver títulos\nvienen de los addons que instales.".to_owned(),
        )
    } else if !report.addons.is_empty() && answered == 0 {
        (
            Nothing::Silent,
            "Los addons no respondieron",
            "Revisa tu conexión y vuelve a intentarlo.".to_owned(),
        )
    } else {
        let who = match answered {
            1 => "1 addon respondió.\nNo tiene".to_owned(),
            _ => format!("{answered} addons respondieron.\nNinguno tiene"),
        };
        (
            Nothing::Unavailable,
            "No hay fuentes",
            format!("{who} {subject}."),
        )
    }
}

fn searching_more(missing: usize) -> String {
    match missing {
        1 => "Buscando en 1 addon más".to_owned(),
        missing => format!("Buscando en {missing} addons más"),
    }
}

/// La cabecera de un grupo de idioma, con su bandera (CA-176.2).
fn language_header(language: Option<Language>, television: bool) -> Div {
    let Some(language) = language else {
        return look::group(Group::Unknown.name(), television)
            .debug_selector(|| "sources-group-none".into());
    };
    look::group("", television)
        .debug_selector(move || format!("sources-group-{}", language.code()))
        .flex()
        .items_center()
        .gap_2()
        .child(language_flag(language, theme::text()))
        .child(look::heading(labels::short(language), television))
}

fn retry(cx: &mut Context<MovieView>) -> gpui::Stateful<Div> {
    input::clickable(
        button("sources-retry", "Reintentar", theme::surface_2()),
        Spot::new("sources/retry").in_dialog(DIALOG).initial(),
        cx,
        |view, _, _, cx| view.retry_sources(cx),
    )
}

/// Que ninguna fuente es de los idiomas elegidos (CA-66.4), sin foco.
fn none_in(tab: &SourceTab) -> Div {
    let names: Vec<_> = (tab.languages().iter())
        .map(|&language| labels::spoken(language))
        .collect();
    secondary()
        .debug_selector(|| "sources-no-language".into())
        .px_3()
        .flex_shrink_0()
        .py_1()
        .child(format!("Ninguna en {} por ahora.", names.join(" o ")))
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
/// `lit`, la señalada en Televisión, va en marfil.
fn row(
    source: &Source,
    engine_on: bool,
    download: Option<&'static str>,
    lit: bool,
    height: f32,
) -> gpui::Stateful<Div> {
    let (addon, n) = source.id;
    let row = div().id(SharedString::from(row_key((addon, n))));
    let row = if lit {
        row.cursor_pointer()
            .bg(theme::ivory())
            .text_color(theme::on_ivory())
            .hover(|row| row.bg(theme::ivory_hover()))
    } else {
        theme::pointer(row)
    };
    row.debug_selector(move || format!("source-{addon}-{n}"))
        .role(gpui::accesskit::Role::Button)
        .aria_label(accessible_name(source, engine_on, download))
        .flex()
        .flex_col()
        .justify_center()
        .flex_shrink_0()
        .h(rems(height))
        .px_3()
        .rounded(px(8.))
}

/// La opción que comparten las resoluciones menores de 720 (CA-155.1).
const SD: u16 = 480;

/// Si sus subtítulos se conocen, por sus códigos o por su prueba.
fn said(source: &Source) -> bool {
    source.codes.is_some() || source.link.is_some()
}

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
/// Con `download`, lo que hace elegirla en ese panel.
fn accessible_name(source: &Source, engine_on: bool, download: Option<&'static str>) -> String {
    let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
    let action = if let Some(action) = download {
        action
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
        source
            .vague
            .then(|| "puede ser latino o castellano".to_owned()),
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
            priority: Vec::new(),
            hidden: HiddenGroups::default(),
            download: false,
            qualities: Vec::new(),
            order: Order::Default,
            uhd: false,
            sheet: false,
            searching: false,
            asking: false,
            title: String::new(),
            year: None,
            late: Vec::new(),
        };
        let name = |stream: &Stream, state: Option<&Check>, engine_on| {
            accessible_name(
                &Source::new(&ReadSource::new((0, 0), stream), state, &key),
                engine_on,
                None,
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
        // CA-159.4: un español sin precisar lo dice.
        assert!(!name(&stream, None, true).contains("puede ser"));
        stream.description = "Spanish".into();
        assert!(
            name(&stream, None, true)
                .contains("doblada al español, puede ser latino o castellano, Prueba")
        );
        let read = |stream: &Stream| Source::new(&ReadSource::new((0, 0), stream), None, &key);
        // El archivo dice «spa» y su nombre, «Castellano»: no se dice que pueda ser latino.
        let tracks = Check::Known(application::SourceLanguages {
            audio: vec![Language::Spanish, Language::English],
            subtitles: None,
        });
        let checked = |text: &str| {
            let stream = Stream {
                description: text.into(),
                ..stream.clone()
            };
            Source::new(&ReadSource::new((0, 0), &stream), Some(&tracks), &key).notice(None)
        };
        let file = "Peli (2024) [1080p][Castellano EAC3 5.1Ingles AC3 5.1][Subs].mkv";
        assert_eq!(checked(file), None);
        assert_eq!(
            checked("Peli.2024.1080p.mkv"),
            Some("Puede ser latino o castellano")
        );
        let mut plain = read(&stream);
        let fast = Some("Respuesta más rápida");
        assert_eq!(plain.notice(None), Some("Puede ser latino o castellano"));
        assert_eq!(plain.notice(fast), Some("Puede ser latino o castellano"));
        plain.last = Some("última usada");
        let before = Some("Misma que el episodio anterior");
        assert_eq!(plain.notice(before), before);
        assert_eq!(plain.notice(None), Some("última usada"));
        stream.description = "Latino".into();
        assert_eq!(read(&stream).notice(fast), fast);
        assert_eq!(read(&stream).notice(None), None);
        // La pestaña manda sobre el perfil: en la de inglés, el original no es un doblaje.
        stream.description = "English Latino".into();
        for (tab, expected) in [
            (SourceTab::language(Language::English), "EN +1"),
            (SourceTab::All, "Doblada ES-MX +1"),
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
        // CA-159.3: solo si se miró el archivo se dice que no trae.
        let looked = |subtitles| {
            Check::Known(application::SourceLanguages {
                audio: vec![Language::English],
                subtitles,
            })
        };
        for (subtitles, cell, spoken) in [
            (Some(vec![]), Some("No"), true),
            (None, None, false),
            (Some(vec![Language::OTHER]), Some("Sí"), false),
        ] {
            let state = looked(subtitles);
            let read = ReadSource::new((0, 0), &stream);
            assert_eq!(
                Source::new(&read, Some(&state), &key).codes.as_deref(),
                cell
            );
            let said = name(&stream, Some(&state), true).contains("sin subtítulos en el archivo");
            assert_eq!(said, spoken, "{cell:?}");
        }
    }

    fn torrent(of: char, description: &str) -> Stream {
        Stream {
            addon: "Prueba".into(),
            name: String::new(),
            description: description.into(),
            size_bytes: None,
            file_name: None,
            binge_group: None,
            source: StreamSource::Torrent(domain::TorrentFile {
                info_hash: of.to_string().repeat(40),
                file_index: None,
                trackers: vec![],
            }),
            subtitles: vec![],
        }
    }

    fn key(tab: SourceTab) -> TableKey {
        TableKey {
            asking: false,
            title: String::new(),
            year: None,
            tab,
            profile: Some(Language::SpanishLatam),
            original: None,
            subtitles: None,
            languages: true,
            last: None,
            priority: Vec::new(),
            hidden: HiddenGroups::default(),
            discard: true,
            by_speed: true,
            download: false,
            qualities: Vec::new(),
            order: Order::Default,
            uhd: false,
            sheet: false,
            searching: false,
            late: Vec::new(),
        }
    }

    /// CA-158.8: dentro de su grupo, la que se va a probar va antes que la que no.
    #[test]
    fn the_source_being_tested_goes_before_the_rest_of_its_group() {
        let streams = vec![torrent('a', "👤 9 Latino"), torrent('b', "👤 5 Latino")];
        let next = streams[1].source.clone();
        let mut found: Box<Found> = StreamsReport {
            addons: vec![application::AddonStreams {
                addon: "Prueba".into(),
                result: Ok(streams),
            }],
            installed: 1,
            connection: Connection::Stable,
            mbps: None,
        }
        .into();
        let tab = SourceTab::language(Language::SpanishLatam);
        let table = found.table(key(tab), &Checks::for_test(vec![next]));
        assert_eq!(table.rows[0].id, (0, 1));
    }

    fn report(addons: Vec<Vec<Stream>>) -> Box<Found> {
        StreamsReport {
            installed: addons.len(),
            addons: (addons.into_iter())
                .map(|streams| application::AddonStreams {
                    addon: "Prueba".into(),
                    result: Ok(streams),
                })
                .collect(),
            connection: Connection::Stable,
            mbps: None,
        }
        .into()
    }

    /// CA-176.4: lo que llega tarde queda al final aunque responda antes.
    #[test]
    fn a_late_source_stays_last_even_if_it_answers_faster() {
        let streams = [torrent('a', "👤 9 Latino"), torrent('b', "👤 5 Latino")];
        let mut checks = Checks::for_test(Vec::new());
        for (stream, millis) in streams.iter().zip([400, 50]) {
            let after = Duration::from_millis(millis);
            checks
                .links
                .insert(LinkKey::from(&stream.source), Link::Alive(after));
        }
        let mut found = report(streams.into_iter().map(|stream| vec![stream]).collect());
        let mut key = key(SourceTab::language(Language::SpanishLatam));
        key.late = vec![1];
        let table = found.table(key, &checks);
        assert_eq!(
            [table.rows[0].id, table.rows[1].id],
            [(0, 0), (1, 0)],
            "la tardía, detrás"
        );
    }

    /// CA-195.1 a CA-195.4: la ficha solo propone lo que respondió, primero por idioma y calidad.
    #[test]
    fn the_sheet_proposes_only_what_answered_by_quality_of_the_computer() {
        let streams = [
            torrent('a', "👤 9 720p Latino"),
            torrent('b', "👤 9 2160p Latino"),
            torrent('c', "👤 9 1080p Latino"),
            torrent('d', "👤 9 2160p English"),
            torrent('e', "👤 99 1080p Latino"),
        ];
        let mut checks = Checks::for_test(Vec::new());
        // La última no responde y la de 720p es la más rápida.
        for (stream, millis) in streams.iter().zip([50, 400, 300, 10]) {
            let after = Duration::from_millis(millis);
            let link = Link::Alive(after);
            checks.links.insert(LinkKey::from(&stream.source), link);
        }
        let mut found = report(vec![streams.to_vec()]);
        let mut sheet = key(SourceTab::All);
        sheet.priority = vec![Language::SpanishLatam];
        sheet.sheet = true;
        let mut proposed = |key: TableKey, checks: &Checks| {
            found.tables.clear();
            let table = found.table(key, checks);
            table.lead.map(|(_, id)| id.1)
        };
        assert_eq!(proposed(sheet.clone(), &checks), Some(2), "1080p");
        let uhd = TableKey {
            uhd: true,
            ..sheet.clone()
        };
        assert_eq!(proposed(uhd, &checks), Some(1), "4K");
        let searching = TableKey {
            searching: true,
            ..sheet.clone()
        };
        assert_eq!(proposed(searching.clone(), &checks), Some(2), "cumple todo");
        // La que responde después y es mejor sustituye a la que estaba (CA-195.4).
        let table = found.table(sheet.clone(), &checks);
        let row = |at: usize| table.rows.iter().find(|row| row.id.1 == at).unwrap();
        assert!(row(2).improves(row(0), false), "más calidad");
        assert!(!row(0).improves(row(2), false));
        assert!(!row(4).improves(row(2), false), "solo más rápida o igual");
        let mut proposed = |key: TableKey, checks: &Checks| {
            found.tables.clear();
            let table = found.table(key, checks);
            table.lead.map(|(_, id)| id.1)
        };
        checks.links.remove(&LinkKey::from(&streams[2].source));
        assert_eq!(proposed(searching, &checks), None, "ninguna lo cumple aún");
        assert_eq!(proposed(sheet.clone(), &Checks::for_test(Vec::new())), None);
        // Una última usada que ya no se ofrece solo se espera mientras faltan addons (CA-195.4).
        let gone = TableKey {
            last: Some(Remembered::Last("no está".into())),
            searching: true,
            ..sheet.clone()
        };
        checks.links.insert(
            LinkKey::from(&streams[2].source),
            Link::Alive(Duration::ZERO),
        );
        assert_eq!(proposed(gone.clone(), &checks), Some(2), "no se espera");
        let asking = TableKey {
            asking: true,
            ..gone
        };
        assert_eq!(proposed(asking.clone(), &checks), None, "puede llegar");
        // La que sigue probándose sí se espera.
        let testing = TableKey {
            last: Some(Remembered::Last(format!("{}/", "b".repeat(40)))),
            ..asking
        };
        let link = Link::Testing { again: false };
        checks.links.insert(LinkKey::from(&streams[1].source), link);
        assert_eq!(proposed(testing, &checks), None, "en prueba");
    }

    /// CA-195.6: el año de otra película descarta y la grabada en cine va al final.
    #[test]
    fn a_source_of_another_film_or_filmed_in_a_cinema_is_suspect() {
        let read =
            |description| suspect(&torrent('a', description), "Blade Runner 2049", Some(2017));
        assert_eq!(read("Blade.Runner.2049.2017.1080p"), (false, false));
        assert_eq!(read("Blade.Runner.2049.1080p\n👤 2001"), (false, false));
        assert_eq!(read("Blade.Runner.1982.1080p"), (true, false));
        assert_eq!(read("Blade.Runner.2049.2018.HDTS"), (false, true));
        assert_eq!(read("Blade.Runner.2049.CAMRip.mp4.ts"), (false, true));
    }

    /// Cada fotograma alterna la tabla de la lista y la de la propuesta sin rehacerlas.
    #[test]
    fn two_alternating_keys_reuse_their_tables() {
        let mut found = report(vec![vec![torrent('a', "👤 9 Latino")]]);
        let checks = Checks::for_test(Vec::new());
        let list = key(SourceTab::All);
        let mut proposal = list.clone();
        proposal.searching = true;
        let first = found.table(list.clone(), &checks);
        let second = found.table(proposal.clone(), &checks);
        assert!(Rc::ptr_eq(&first, &found.table(list, &checks)));
        assert!(Rc::ptr_eq(&second, &found.table(proposal, &checks)));
    }

    /// CA-168.1: en su grupo dice «Español» aunque traiga otro idioma elegido.
    #[test]
    fn a_vague_source_is_named_spanish_first() {
        let read = ReadSource::new((0, 0), &torrent('a', "Spanish English"));
        let chosen = SourceTab::Languages(vec![Language::SpanishLatam, Language::English]);
        let row = Source::new(&read, None, &key(chosen));
        assert_eq!(row.heard.unwrap().1, "Español +1");
    }
}
