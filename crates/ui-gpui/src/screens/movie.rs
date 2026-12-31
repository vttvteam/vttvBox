//! Ficha de película (HU-16, AD-57): foto de fondo, datos del título, reparto y «Más como esta».
//! Solo se pintan las secciones que TMDB entregó. La foto es la banda superior de la página, con
//! el texto anclado abajo bajo el oscurecido (`theme::photo_shade`, AD-239); las filas van sobre
//! el fondo: primero las relacionadas y después el reparto.

use crate::input::{self, Spot};
use crate::screens::profiles::initial;
use crate::theme;
use crate::widgets::button::{
    RING_ROOM, SHEET_HEIGHT, SHEET_RADIUS, icon_button, primary_blocks, sheet_blocks, tooltip,
};
use crate::widgets::continue_row::{Resume, left_text, with_bar};
use crate::widgets::icon;
use crate::widgets::poster_card::Picture;
use crate::widgets::row::scroll_row;
use crate::widgets::skeleton;
use application::{BrowseCatalog, MetadataError};
use domain::{Title, TitleDetails, TitleKind};
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, FontWeight, Image,
    IndentAdjustment, LineFragment, ObjectFit, Pixels, Rgba, ScrollHandle, SharedString, Stateful,
    Window, div, ease_out_quint, img, linear_color_stop, linear_gradient, prelude::*, px, relative,
    rems, rgba,
};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Lo que la cabecera espera a la ficha y a su foto antes de salir sin ellas, como en Inicio.
const SHEET_WAIT: Duration = Duration::from_secs(4);

/// Tarjetas de «Más como esta» y personas del reparto que se muestran.
const MAX_MORE: usize = 12;
const MAX_CAST: usize = 6;
/// Tamaño del nombre en la ficha, en Escritorio y en Televisión, y el menor de esta (rem).
const SHEET_TITLE: f32 = 4.;
const SHEET_TITLE_MIN: f32 = 2.75;
/// Medidas de la cabecera en Escritorio (maqueta pc-02b), en rem: margen izquierdo, ancho del
/// texto y el del nombre, que puede sobresalir.
const SHEET_LEFT: f32 = 4.;
const SHEET_TEXT: f32 = 37.5;
const SHEET_NAME: f32 = 47.5;
/// En una película, lo que la banda deja a «Relacionadas» al pie de la ventana y lo que separa
/// de ella los botones: quedan a 190 px del borde inferior, como en la maqueta.
const SHEET_PEEK: f32 = 9.375;
const SHEET_FOOT: f32 = 1.6875;
const TV_TITLE: f32 = 6.8;
const TV_TITLE_MIN: f32 = 4.;
/// Alto de ventana (rem) bajo el que un título grande empuja la espera contra sus salidas.
const TV_SHORT: f32 = 46.;
/// Ancho mínimo de una columna del reparto (rem).
const CAST_WIDTH: f32 = 16.;
/// Alto de la cabecera con la foto, como parte del alto de la ventana: deja los botones en el
/// último tercio y las relacionadas asomando debajo (CA-179.1 y CA-179.3).
const SHEET_HERO: f32 = 0.82;
/// En una serie, los episodios son lo principal: la foto deja más sitio debajo.
const SERIES_HERO: f32 = 0.72;
/// Una tarjeta de «Relacionadas» (rem).
const RELATED: (f32, f32) = (21.25, 12.);

/// La sinopsis de la ficha: líneas antes de «Leer más», letra, interlineado y ancho máximo (rem),
/// y el sitio que se deja a «Leer más» a su derecha.
struct Synopsis {
    lines: usize,
    size: f32,
    line: f32,
    width: f32,
    more: f32,
}

const SYNOPSIS: Synopsis = Synopsis {
    lines: 2,
    size: 1.,
    line: 1.5,
    width: 32.5,
    more: 0.,
};
const TV_SYNOPSIS: Synopsis = Synopsis {
    lines: 3,
    size: 1.5,
    line: 2.07,
    width: 53.,
    more: 9.,
};

/// Acción de abrir otro título de «Más como esta».
pub(crate) type OpenTitle<V> = fn(&mut V, Title, &mut Window, &mut Context<V>);

/// Cuánto de la ficha está despejado mientras espera el vídeo (HU-184).
#[derive(Clone, Copy, Default)]
pub(crate) struct Curtain {
    /// Se pulsó «Reproducir»: solo quedan la foto, la flecha, el título y la espera.
    pub cleared: bool,
    /// El resto ya terminó de desvanecerse.
    pub done: bool,
    /// Está volviendo tras cancelar o fallar.
    pub returning: bool,
    /// Ya hay fotograma: queda solo la foto.
    pub landed: bool,
}

/// Lo que se desvanece al pulsar; oculto conserva su sitio y no recibe clics ni foco.
pub(crate) fn veil<E>(element: E, id: &'static str, curtain: Curtain) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    let fade = |millis| Animation::new(Duration::from_millis(millis)).with_easing(ease_out_quint());
    if curtain.cleared && curtain.done {
        element.invisible().into_any_element()
    } else if curtain.cleared {
        element
            .with_animation((id, 0usize), fade(150), |element, t| {
                element.opacity(1. - t)
            })
            .into_any_element()
    } else if curtain.returning {
        element
            .with_animation((id, 1usize), fade(120), |element, t| element.opacity(t))
            .into_any_element()
    } else {
        element.into_any_element()
    }
}

/// Controles que pone la vista dueña: Volver, Reproducir y «+» (que ella conoce).
pub(crate) struct Controls {
    /// Botón Volver.
    pub back: AnyElement,
    /// Botón Reproducir.
    pub play: AnyElement,
    /// Lo que se va a reproducir, entre los datos y los botones (HU-175).
    pub badges: Option<AnyElement>,
    /// Aviso bajo la fila de botones, superpuesto: no mueve nada.
    pub note: Option<AnyElement>,
    /// Abajo a la izquierda, cómo salir de la espera (CA-184.3).
    pub exit: Option<AnyElement>,
    /// Botón de favoritos, pendientes y colecciones.
    pub add: Option<AnyElement>,
    /// Botón de descargar; solo en una película (CA-140.1).
    pub download: Option<AnyElement>,
    /// Avance de lo que se dejó a medias: la barra bajo el botón y lo que queda en los datos.
    pub resume: Option<Resume>,
    /// Contenido propio de la vista (en una serie, temporadas y episodios), tras la cabecera.
    /// Mientras la ficha espera, la vista entrega sus bloques.
    pub body: Option<AnyElement>,
    /// Qué secciones se muestran.
    pub show: Show,
    /// Modo «Televisión»: textos mayores (CA-178.1).
    pub television: bool,
    /// Lo que se despeja mientras se espera el vídeo.
    pub curtain: Curtain,
}

/// Texto corriente de la ficha en Televisión (rem): 26 px a 1920 × 1080.
const TV_TEXT: f32 = 1.3;

/// Secciones de TMDB que se pintan bajo la cabecera.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    /// Reparto y recomendados.
    All,
    /// Solo el reparto.
    Cast,
    /// Solo los recomendados.
    More,
    /// Ninguna.
    Nothing,
}

/// Aviso a la vista dueña al terminar la carga de la ficha: `Err` con el motivo si falló.
pub(crate) type Loaded<V> = fn(&mut V, Result<(), String>, &mut Context<V>);

/// Ficha de un título: metadatos, fondo, reparto y recomendados. La usan las películas y las
/// series.
pub(crate) struct Detail {
    details: Option<TitleDetails>,
    backdrop: Option<Arc<Image>>,
    /// Tono de la foto, para su oscurecido lateral.
    tint: Rgba,
    /// La ficha está pedida y aún no ha respondido.
    loading: bool,
    /// La foto falló, o venció la espera: la cabecera se pinta sin ella.
    photo_failed: bool,
    overdue: bool,
    /// GPUI ya decodificó la foto: con solo los bytes aún no se ve.
    decoded: Cell<bool>,
    /// Imágenes pequeñas que no llegaron: muestran su sustituto y no un bloque.
    failed: HashSet<String>,
    /// Pósters de las recomendaciones y retratos del reparto, por su dirección.
    images: HashMap<String, Arc<Image>>,
    more: ScrollHandle,
    page: ScrollHandle,
    /// La sinopsis larga se está mostrando entera.
    expanded: Rc<Cell<bool>>,
    /// Se esperó sin conocer la sinopsis: su sitio se conserva, mida lo que mida (CA-54.5).
    reserved: Cell<bool>,
    /// Cargas pedidas: lo que llegue de una anterior se descarta.
    pub(crate) generation: u64,
}

impl Detail {
    /// Ficha vacía, sin cargar.
    pub fn new() -> Self {
        Self {
            details: None,
            backdrop: None,
            tint: theme::bg(),
            loading: false,
            photo_failed: false,
            overdue: false,
            decoded: Cell::new(false),
            failed: HashSet::new(),
            images: HashMap::new(),
            more: ScrollHandle::new(),
            page: ScrollHandle::new(),
            expanded: Rc::default(),
            reserved: Cell::new(false),
            generation: 0,
        }
    }

    /// Metadatos, cuando ya se cargaron.
    pub(crate) fn details(&self) -> Option<&TitleDetails> {
        self.details.as_ref()
    }

    /// Si hay reparto que mostrar.
    pub(crate) fn has_cast(&self) -> bool {
        self.details.as_ref().is_some_and(|d| !d.cast.is_empty())
    }

    /// Si hay recomendados que mostrar.
    pub(crate) fn has_more(&self) -> bool {
        self.details
            .as_ref()
            .is_some_and(|d| !d.recommendations.is_empty())
    }

    /// Cuánto ha subido la página; la cabecera, que pinta la ventana, sube con ella.
    pub(crate) fn scroll_y(&self) -> Pixels {
        self.page.offset().y
    }

    /// Todavía no hay con qué pintar la cabecera completa (CA-54.4).
    pub(crate) fn waiting(&self) -> bool {
        let photo_due = self.details.as_ref().is_some_and(|d| d.backdrop.is_some())
            && !self.decoded.get()
            && !self.photo_failed;
        !self.overdue && (self.loading || photo_due)
    }

    /// Una portada que no existe saca su título de los recomendados (CA-47.2); con un fallo de
    /// red pasajero se queda, con su nombre.
    pub(crate) fn picture_failed(&mut self, url: String, error: &MetadataError) {
        if *error == MetadataError::NotFound
            && let Some(details) = &mut self.details
        {
            // Cortados antes: no debe asomar uno cuya portada no se pidió.
            details.recommendations.truncate(MAX_MORE);
            (details.recommendations).retain(|title| title.poster.as_ref() != Some(&url));
        }
        self.failed.insert(url);
    }

    fn picture_of(&self, url: Option<&String>) -> Picture {
        let Some(url) = url else {
            return Picture::Missing;
        };
        match self.images.get(url) {
            Some(image) => Picture::Ready(image.clone()),
            None if self.failed.contains(url) => Picture::Missing,
            None => Picture::Pending,
        }
    }

    /// La foto de fondo, si ya llegó.
    pub(crate) fn backdrop(&self) -> Option<Arc<Image>> {
        self.backdrop.clone()
    }

    /// La foto de la serie, para la vista de uno de sus episodios, que no tiene ficha propia.
    pub(crate) fn borrow_backdrop(&mut self, series: &Detail) {
        self.backdrop = series.backdrop.clone();
        self.tint = series.tint;
    }

    #[cfg(test)]
    pub(crate) fn set_for_test(&mut self, details: TitleDetails) {
        self.details = Some(details);
    }

    /// Pide la ficha a TMDB y, después, la foto de fondo, los retratos y los pósters de las
    /// recomendaciones, una a una: la ficha se pinta con lo que va llegando. Un fallo deja la ficha básica.
    pub fn load<V: 'static>(
        &mut self,
        catalog: BrowseCatalog,
        (kind, id): (TitleKind, u64),
        cx: &mut Context<V>,
        me: fn(&mut V) -> &mut Detail,
        done: Loaded<V>,
    ) {
        self.generation += 1;
        self.failed.clear();
        self.decoded.set(false);
        (self.loading, self.photo_failed, self.overdue) = (true, false, false);
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SHEET_WAIT).await;
            this.update(cx, |view, cx| {
                let detail = me(view);
                if detail.generation == generation && detail.waiting() {
                    detail.overdue = true;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let service = catalog.clone();
            let result = cx
                .background_executor()
                .spawn(async move { service.details(kind, id) })
                .await;
            let details = match result {
                Ok(details) => details,
                Err(error) => {
                    tracing::warn!(%error, "no se pudo cargar la ficha del título");
                    this.update(cx, |view, cx| {
                        me(view).loading = false;
                        cx.notify();
                        done(view, Err(crate::messages::metadata(&error, match kind {
                            TitleKind::Series => "No se pudieron cargar las temporadas. Inténtalo de nuevo en unos minutos.",
                            TitleKind::Movie => "No se pudo cargar este título. Inténtalo de nuevo en unos minutos.",
                        }).into()), cx)
                    })
                    .ok();
                    return;
                }
            };
            let urls: Vec<String> = details
                .backdrop
                .iter()
                .cloned()
                .chain(
                    details
                        .cast
                        .iter()
                        .take(MAX_CAST)
                        .filter_map(|member| member.portrait.clone()),
                )
                .chain(
                    details
                        .recommendations
                        .iter()
                        .take(MAX_MORE)
                        .filter_map(|title| art_of(&details, title).cloned()),
                )
                .collect();
            let backdrop = details.backdrop.clone();
            this.update(cx, |view, cx| {
                if me(view).generation != generation {
                    return;
                }
                me(view).loading = false;
                me(view).details = Some(details);
                done(view, Ok(()), cx);
                cx.notify();
            })
            .ok();
            let service = catalog.clone();
            let urls = cx
                .background_executor()
                .spawn(async move { service.saved_first(urls) })
                .await;
            for url in urls {
                let (service, fetch) = (catalog.clone(), url.clone());
                let is_backdrop = backdrop.as_ref() == Some(&url);
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        service
                            .poster(&fetch)
                            .map(|bytes| (is_backdrop.then(|| theme::photo_tint(&bytes)), bytes))
                    })
                    .await;
                let (tint, bytes) = match result {
                    Ok(found) => found,
                    Err(error) => {
                        tracing::warn!("no se pudo cargar una imagen de la ficha");
                        this.update(cx, |view, cx| {
                            let detail = me(view);
                            if is_backdrop {
                                detail.photo_failed = true;
                            } else {
                                detail.picture_failed(url, &error);
                            }
                            cx.notify();
                        })
                        .ok();
                        continue;
                    }
                };
                let image = Arc::new(crate::widgets::picture(bytes));
                this.update(cx, |view, cx| {
                    let detail = me(view);
                    match tint {
                        Some(tint) => (detail.backdrop, detail.tint) = (Some(image), tint),
                        None => {
                            detail.images.insert(url, image);
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Dibuja la ficha de `title`. `open`
    /// abre un recomendado.
    pub fn render<V: 'static>(
        &self,
        title: &Title,
        mut controls: Controls,
        window: &mut Window,
        cx: &mut Context<V>,
        open: OpenTitle<V>,
    ) -> Stateful<Div> {
        let details = self.details.as_ref();
        let (body, show) = (controls.body.take(), controls.show);
        let title = details.map_or(title, |details| &details.title);
        // En una pestaña el título ya lo pone ella.
        let headed = show == Show::All;
        let page = div()
            .id("movie-page")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        if let Some(photo) = self.backdrop.clone() {
            self.decoded
                .set(photo.get_render_image(window, cx).is_some());
        }
        let waiting = self.waiting();
        let television = controls.television;
        let page = page.when(television, |page| page.text_size(rems(TV_TEXT)));
        let synopsis = self.synopsis(&title.synopsis, waiting, television, window, cx);
        let rem = window.rem_size();
        let left = sheet_left(television, cx);
        // En Televisión el nombre no baja de 80 px: parte en más líneas. En Escritorio se
        // achica hasta caber en una.
        let (size, column) = if television {
            let column = window.viewport_size().width * theme::text_edge(window, cx)
                - rems(left).to_pixels(rem);
            let short = window.viewport_size().height < rems(TV_SHORT).to_pixels(rem);
            let big = if short { TV_TITLE_MIN } else { TV_TITLE };
            let size = theme::title_size(&title.name, big, column, window, cx);
            (size.max(TV_TITLE_MIN), None)
        } else {
            let column = (window.viewport_size().width - rems(left + 1.5).to_pixels(rem))
                .min(rems(SHEET_NAME).to_pixels(rem));
            let sizes = (SHEET_TITLE, SHEET_TITLE_MIN);
            let size = theme::line_title_size(&title.name, sizes, column, window, cx);
            (size, Some(column))
        };
        let back = std::mem::replace(&mut controls.back, div().into_any_element());
        let curtain = controls.curtain;
        let exit = controls.exit.take().filter(|_| !curtain.landed);
        let header = header((title, size, column), details, synopsis, controls, waiting);
        let view = window.viewport_size().height;
        let (height, foot) = match title.kind {
            TitleKind::Movie if !television => (view - rems(SHEET_PEEK).to_pixels(rem), SHEET_FOOT),
            TitleKind::Movie => (view * SHEET_HERO, 1.),
            TitleKind::Series => (view * SERIES_HERO, 1.),
        };
        // Despejada, la foto llena la ventana y el texto no se mueve.
        let foot = rems(foot).to_pixels(rem);
        let (height, foot) = if curtain.cleared && curtain.done {
            (view, foot + view - height)
        } else {
            (height, foot)
        };
        let hero = self.hero(
            if curtain.landed {
                header.invisible()
            } else {
                header
            },
            if curtain.landed {
                div().into_any_element()
            } else {
                back
            },
            (height, foot, television),
            window,
            waiting,
            cx,
        );
        let rows = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap_6()
            .items_start()
            .pl(rems(left))
            .pr(rems(theme::right(cx)))
            .map(|rows| if television { rows.pt_8() } else { rows.pt_5() })
            .pb_6();
        let cast = details
            .filter(|_| !waiting && matches!(show, Show::All | Show::Cast))
            .and_then(|details| self.cast(details, headed, television, window, cx));
        let more = details
            .filter(|_| !waiting && matches!(show, Show::All | Show::More))
            .and_then(|details| self.more(details, headed, television, window, cx, open));
        let rows = if waiting {
            rows.child(body.unwrap_or_else(|| related_blocks(television).into_any_element()))
        } else {
            rows.children(body).children(more).children(cast)
        };
        let rows = veil(rows, "sheet-rows-veil", curtain);
        let page = input::page(page, &self.page, |page| page.child(hero).child(rows));
        let exit = exit.map(|exit| {
            div()
                .absolute()
                .left(rems(left))
                .bottom(rems(if television { 2.7 } else { 4. }))
                .child(exit)
        });
        div()
            .id("sheet")
            .size_full()
            .relative()
            .child(page)
            .children(exit)
    }

    /// La banda con la foto, bajo el oscurecido, y la cabecera del título encima.
    fn hero(
        &self,
        header: Div,
        back: AnyElement,
        (height, foot, television): (Pixels, Pixels, bool),
        window: &Window,
        waiting: bool,
        cx: &App,
    ) -> Div {
        let edge = theme::text_edge(window, cx);
        let photo = (self.backdrop.clone().filter(|_| !waiting))
            .map(|image| theme::photo(image, self.tint, edge));
        div()
            .debug_selector(|| "sheet-hero".into())
            .relative()
            .flex_shrink_0()
            .w_full()
            .min_h(height)
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end()
            .children(photo)
            .child(
                header
                    .relative()
                    .map(|header| {
                        if television {
                            header.w(relative(edge))
                        } else {
                            header.w(rems(SHEET_LEFT.max(theme::left(cx)) + SHEET_TEXT))
                        }
                    })
                    .pl(rems(sheet_left(television, cx)))
                    // Deja libre la cabecera de la ventana, que flota encima.
                    .pt(rems(5.5))
                    .pb(foot),
            )
            .child(
                div()
                    .absolute()
                    // En Escritorio, a la altura de la barra; el dibujo, en el margen.
                    .top(rems(if television { 1. } else { 1.1875 }))
                    .left(rems(sheet_left(television, cx) - 0.75))
                    .child(back),
            )
    }

    /// La sinopsis en pocas líneas; si no cabe, con «Leer más» a su derecha para verla entera.
    /// Durante la espera son renglones que ocupan lo mismo.
    fn synopsis<V: 'static>(
        &self,
        text: &str,
        waiting: bool,
        television: bool,
        window: &Window,
        cx: &mut Context<V>,
    ) -> Option<Div> {
        // En un solo párrafo: el recorte cuenta líneas por el ancho y no ve los saltos.
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text = flat.as_str();
        let of = if television { TV_SYNOPSIS } else { SYNOPSIS };
        let rem = window.rem_size();
        if waiting && text.is_empty() {
            self.reserved.set(true);
        }
        let whole = rems(of.line * of.lines as f32);
        let slot = self.reserved.get().then_some(whole);
        if text.is_empty() {
            return slot.map(|height| {
                let widths = [30., 24., 18.].into_iter().take(of.lines);
                let widths = widths.filter(|_| waiting);
                div().h(height).children(widths.map(|width| {
                    div()
                        .h(rems(of.line))
                        .flex()
                        .items_center()
                        .child(skeleton::line(width, of.size))
                }))
            });
        }
        let column = window.viewport_size().width * theme::text_edge(window, cx)
            - rems(sheet_left(television, cx)).to_pixels(rem);
        let width = (column - rems(of.more).to_pixels(rem)).min(rems(of.width).to_pixels(rem));
        let mut wrapper = cx
            .text_system()
            .line_wrapper(window.text_style().font(), rems(of.size).to_pixels(rem));
        let mut breaks = |text: &str| -> Vec<usize> {
            let parts = [LineFragment::text(text)];
            wrapper
                .wrap_line(&parts, width, IndentAdjustment::NoIndent)
                .map(|boundary| boundary.ix)
                .collect()
        };
        let cut = cut_at(text, breaks(text).get(of.lines - 1).copied());
        // En Escritorio no hay «Leer más»: el texto entero está en la ayuda emergente.
        let long = television && cut.is_some();
        let expanded = television && self.expanded.get();
        let whole = SharedString::from(text.to_owned());
        let hint = (!television && cut.is_some() && !waiting).then(|| whole.clone());
        let shown = cut.filter(|_| !expanded).unwrap_or_else(|| text.to_owned());
        let more = long.then(|| {
            let label = if expanded { "Leer menos" } else { "Leer más" };
            let link = div()
                .h(rems(of.line))
                .px_2()
                .flex()
                .flex_none()
                .items_center()
                .rounded_md()
                .text_size(rems(of.size.min(1.2)))
                .font_weight(FontWeight::SEMIBOLD);
            if waiting {
                return link.invisible().child("Leer más").into_any_element();
            }
            let flag = self.expanded.clone();
            input::clickable(
                theme::pointer(link.id("synopsis-more"))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(label)
                    .child(label),
                Spot::new("sheet/synopsis-more"),
                cx,
                move |_, _, _, cx| {
                    flag.set(!flag.get());
                    cx.notify();
                },
            )
            .into_any_element()
        });
        // La última línea va aparte para que «Leer más» quede a su lado y no al borde de la
        // columna (CA-16.10).
        let last = more.as_ref().and_then(|_| breaks(&shown).last().copied());
        let (head, tail) = shown.split_at(last.unwrap_or(shown.len()));
        let mut more = more;
        let text = div()
            .debug_selector(|| "sheet-synopsis".into())
            .w(width)
            .text_size(rems(of.size))
            .line_height(rems(of.line))
            .when(!television, |text| text.text_color(theme::text_secondary()))
            .when(!expanded && last.is_none(), |text| {
                text.line_clamp(of.lines)
            })
            .child(SharedString::from(head.trim_end().to_owned()))
            .children(last.map(|_| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "sheet-synopsis-tail".into())
                            .whitespace_nowrap()
                            .child(SharedString::from(tail.to_owned())),
                    )
                    .children(more.take())
            }));
        let text = if television {
            text.into_any_element()
        } else {
            div()
                .id("synopsis")
                .role(gpui::accesskit::Role::Paragraph)
                .aria_label(whole)
                .when_some(hint, |el, whole| el.tooltip(tooltip(whole)))
                .child(text)
                .into_any_element()
        };
        Some(
            div()
                .when_some(slot, |column, height| column.min_h(height))
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .child(veiled(waiting, div().child(text), of.size, of.line))
                        .children(more),
                ),
        )
    }

    fn cast<V: 'static>(
        &self,
        details: &TitleDetails,
        headed: bool,
        television: bool,
        window: &Window,
        cx: &mut Context<V>,
    ) -> Option<Div> {
        if details.cast.is_empty() {
            return None;
        }
        let people = details.cast.iter().take(MAX_CAST).map(|member| {
            let portrait = member.portrait.as_ref().and_then(|p| self.images.get(p));
            let pending = matches!(self.picture_of(member.portrait.as_ref()), Picture::Pending);
            let circle = div()
                .size(rems(5.5))
                .flex_none()
                .rounded_full()
                .when(!pending, |circle| circle.bg(theme::surface_2()))
                .flex()
                .items_center()
                .justify_center()
                .map(|circle| match portrait {
                    None if pending => circle.child(skeleton::pill().size_full()),
                    Some(image) => circle.child(
                        img(image.clone())
                            .size_full()
                            .rounded_full()
                            .object_fit(ObjectFit::Cover),
                    ),
                    None => circle
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(initial(&member.name))),
                });
            let character = member.character.clone().filter(|c| !c.is_empty());
            div()
                .debug_selector(|| "cast-member".into())
                .min_w_0()
                .flex()
                .items_center()
                .gap_3()
                .child(circle)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .line_clamp(2)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(SharedString::from(member.name.clone())),
                        )
                        .children(
                            character.map(|c| div().line_clamp(2).child(SharedString::from(c))),
                        ),
                )
        });
        Some(
            section("movie-cast", headed.then_some("Reparto"), television)
                .items_start()
                .child(cast_grid(television, window, cx).children(people)),
        )
    }

    fn more<V: 'static>(
        &self,
        details: &TitleDetails,
        headed: bool,
        television: bool,
        window: &Window,
        cx: &mut Context<V>,
        open: OpenTitle<V>,
    ) -> Option<Div> {
        if details.recommendations.is_empty() {
            return None;
        }
        let cards = details
            .recommendations
            .iter()
            .take(MAX_MORE)
            .enumerate()
            .map(|(i, title)| {
                // Por título y no por posición: si se va uno, el foco sigue en el suyo.
                let key = format!("movie/more/{}", title.id);
                let chosen = title.clone();
                let art = self.picture_of(art_of(details, title));
                let card = related_card(title, art, input::is_focused(&key, window, cx));
                input::clickable(
                    card,
                    Spot::new(key).in_list(&self.more, i),
                    cx,
                    move |view, _: &ClickEvent, window, cx| open(view, chosen.clone(), window, cx),
                )
                .into_any_element()
            });
        Some(
            section("movie-more", headed.then_some("Relacionadas"), television).child(
                // El relleno de la tarjeta queda fuera: la imagen se alinea con el título.
                div()
                    .ml(rems(-0.25))
                    .child(scroll_row("movie-more-row", &self.more, cards)),
            ),
        )
    }
}

/// La imagen apaisada de un recomendado; sin ella, su póster recortado.
fn art_of<'a>(details: &'a TitleDetails, title: &'a Title) -> Option<&'a String> {
    let backdrops = &details.recommendation_backdrops;
    let backdrop = backdrops.iter().find(|(id, _)| *id == title.id);
    backdrop.map(|(_, url)| url).or(title.poster.as_ref())
}

/// Tarjeta horizontal con el nombre sobre la imagen; mientras esta llega, un bloque sin nombre.
fn related_card(title: &Title, art: Picture, focused: bool) -> Stateful<Div> {
    let radius = px(14.);
    let name = SharedString::from(title.name.clone());
    let pending = matches!(art, Picture::Pending);
    let caption = div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .px_4()
        .pt_3()
        .pb_6()
        .rounded_t(radius)
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgba(0x000000B8), 0.),
            linear_color_stop(rgba(0x00000000), 1.),
        ))
        .truncate()
        .font_weight(FontWeight::SEMIBOLD)
        .child(name.clone());
    theme::pointer(div().id(("more", title.id)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(name)
        .flex_none()
        .p_1()
        .rounded(px(18.))
        .when(focused, |card| card.bg(theme::hover()))
        .child(
            div()
                .debug_selector(|| "related-card".into())
                .relative()
                .w(rems(RELATED.0))
                .h(rems(RELATED.1))
                .rounded(radius)
                .overflow_hidden()
                .when(!pending, |frame| frame.bg(theme::surface_2()))
                .children(match art {
                    Picture::Ready(image) => Some(
                        img(image)
                            .size_full()
                            .rounded(radius)
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                    ),
                    Picture::Pending => Some(skeleton::block().size_full().into_any_element()),
                    Picture::Missing => None,
                })
                .children((!pending).then_some(caption)),
        )
}

/// `text` tal cual o, durante la espera, los renglones que ocupan su sitio.
fn veiled(waiting: bool, text: Div, size: f32, line: f32) -> Div {
    if waiting {
        skeleton::veil(text, size, line)
    } else {
        text
    }
}

/// Las columnas del reparto se reparten todo el ancho de la fila (CA-57.5).
fn cast_grid(television: bool, window: &Window, cx: &App) -> Div {
    let width = f32::from(window.viewport_size().width) / f32::from(window.rem_size())
        - sheet_left(television, cx)
        - theme::right(cx);
    let (columns, _) = theme::columns(width, CAST_WIDTH, 1.);
    div().w_full().grid().grid_cols(columns as u16).gap_4()
}

/// Las relacionadas por venir, la primera fila bajo la cabecera de una película.
fn related_blocks(television: bool) -> impl IntoElement {
    let card = || {
        div()
            .p_1()
            .flex_none()
            .child(skeleton::block().w(rems(RELATED.0)).h(rems(RELATED.1)))
    };
    div()
        .debug_selector(|| "related-loading".into())
        .w_full()
        .child(
            skeleton::zone("sheet-rows-loading")
                .w_full()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .overflow_hidden()
                .child(skeleton::veil(
                    heading_text("Relacionadas", television),
                    heading_size(television),
                    heading_size(television) * skeleton::LINE,
                ))
                .child(
                    div()
                        .ml(rems(-0.25))
                        .flex()
                        .gap_3()
                        .children((0..4).map(|_| card())),
                ),
        )
}

/// «Volver» discreto, sin caja, con su flecha.
pub(crate) fn back_link() -> Stateful<Div> {
    theme::pointer(div().id("back"))
        .role(gpui::accesskit::Role::Button)
        .aria_label("Volver")
        // El dibujo empieza en el borde de la columna, con el título (CA-57.8).
        .ml(rems(-0.5))
        .px_2()
        .py_1()
        .rounded_md()
        .flex()
        .items_center()
        .gap_2()
        .child(icon::glyph(icon::ARROW_LEFT, theme::text()))
        .child("Volver")
}

/// En la ficha, «Volver» es solo la flecha (CA-179.2).
pub(crate) fn back_arrow(key: &str) -> Stateful<Div> {
    icon_button("back", icon::ARROW_LEFT, "Volver", Some(key), theme::text())
        .debug_selector(|| "sheet-back".into())
}

/// El principio de `text` hasta donde empieza la línea que ya no cabe (`end`), sin la última
/// palabra para dejar sitio a los puntos suspensivos. `None` si cabe entero.
fn cut_at(text: &str, end: Option<usize>) -> Option<String> {
    let head = text.get(..end?)?.trim_end();
    let words = head
        .rfind(char::is_whitespace)
        .map_or(head, |at| &head[..at]);
    Some(format!(
        "{}…",
        words.trim_end_matches([',', ';', ':', '.', ' ', '\n'])
    ))
}

fn header(
    (title, size, column): (&Title, f32, Option<Pixels>),
    details: Option<&TitleDetails>,
    synopsis: Option<Div>,
    controls: Controls,
    waiting: bool,
) -> Div {
    let television = controls.television;
    let curtain = controls.curtain;
    let mut facts = vec![];
    facts.extend(title.year.map(|year| year.to_string()));
    // Un solo género (AD-239).
    facts.extend(details.and_then(|d| d.genres.first().cloned()));
    facts.extend(details.and_then(|d| d.season_count).map(seasons_label));
    // Lo que queda sustituye a la duración: juntas partían la línea en Televisión.
    facts.extend(match controls.resume {
        Some(resume) => Some(left_text(resume)),
        None => (details.filter(|d| d.season_count.is_none()))
            .and_then(|d| d.runtime_minutes)
            .map(runtime),
    });
    // Los datos ocupan un renglón desde el principio, se conozcan o no: al llegar no mueven lo
    // demás (CA-54.5).
    if facts.is_empty() {
        facts.push("\u{a0}".into());
    }
    // Lo que separa los datos, la sinopsis, las insignias y los botones (rem).
    let [above_facts, above_synopsis, above_badges, above_buttons] = if television {
        [1.5, 0.7, 1.7, 2.]
    } else {
        [1., 0.75, 1.375, 1.625]
    };
    let facts_size = if television { TV_TEXT } else { 0.9375 };
    let line_of_facts = if television {
        div()
            .truncate()
            .child(SharedString::from(facts.join("  ·  ")))
    } else {
        // Separados por puntos de 3 px.
        let dot = || {
            div()
                .size(px(3.))
                .flex_none()
                .rounded_full()
                .bg(theme::text_disabled())
        };
        let parts = facts.into_iter().enumerate().flat_map(|(i, fact)| {
            let fact = div().flex_none().child(SharedString::from(fact));
            (i > 0)
                .then(|| dot().into_any_element())
                .into_iter()
                .chain([fact.into_any_element()])
        });
        div()
            .flex()
            .items_center()
            .gap(rems(0.625))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_color(Rgba {
                a: 0.87,
                ..theme::text()
            })
            .children(parts)
    };
    let facts = div()
        .w_full()
        .text_size(rems(facts_size))
        .line_height(rems(facts_size * skeleton::LINE))
        .font_weight(FontWeight::SEMIBOLD)
        .when(television, |facts| {
            facts.text_color(theme::text_secondary())
        })
        .child(line_of_facts);
    let buttons = div()
        .debug_selector(|| "sheet-actions".into())
        // El aire del anillo no suma a la separación.
        .mt(rems(above_buttons - 0.3125))
        // El aire del anillo de foco no desalinea el botón con el texto.
        .ml(px(-RING_ROOM))
        // El sitio de la barra de avance.
        .pb_2()
        .flex()
        .items_start()
        .gap(rems(0.125));
    let buttons = if waiting {
        let round = [controls.add, controls.download]
            .into_iter()
            .flatten()
            .map(|_| {
                let block = if television {
                    skeleton::pill().size(rems(3.))
                } else {
                    skeleton::block()
                        .size(rems(SHEET_HEIGHT))
                        .rounded(px(SHEET_RADIUS))
                };
                div().p(px(RING_ROOM)).child(block)
            });
        let play = if television {
            primary_blocks("Reproducir")
        } else {
            sheet_blocks("Reproducir")
        };
        buttons.child(play).children(round)
    } else {
        let rest = div()
            .flex()
            .items_start()
            .gap(rems(0.125))
            .children(controls.download)
            .children(controls.add);
        let resume = controls.resume.filter(|_| !curtain.cleared);
        buttons
            .child(with_bar(controls.play, resume))
            .child(veil(rest, "sheet-rest-veil", curtain))
    };
    let buttons = buttons.relative().children((controls.note).map(|note| {
        div()
            .absolute()
            .top(relative(1.))
            .left(px(RING_ROOM))
            .child(note)
    }));
    let line = if television { 0.95 } else { 1.02 };
    let name = div()
        .debug_selector(|| "sheet-title".into())
        .text_size(rems(size))
        .line_height(relative(line))
        .font_weight(FontWeight::BOLD)
        .when_some(column, |name, width| name.w(width))
        .child(SharedString::from(title.name.clone()));
    let text = div()
        .debug_selector(|| "sheet-text".into())
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .child(veiled(waiting, name, size, size * line))
        .child(veil(
            veiled(waiting, facts, facts_size, facts_size * skeleton::LINE)
                .mt(rems(above_facts))
                .when(waiting, |facts| facts.w(rems(14.))),
            "sheet-facts-veil",
            curtain,
        ))
        .children(synopsis.map(|synopsis| {
            veil(
                synopsis.mt(rems(above_synopsis)),
                "sheet-synopsis-veil",
                curtain,
            )
        }))
        .children((controls.badges).map(|badges| {
            veil(
                div().mt(rems(above_badges)).child(badges),
                "sheet-badges-veil",
                curtain,
            )
        }))
        .child(buttons);
    div().flex().flex_col().items_start().child(if waiting {
        skeleton::zone("sheet-loading")
            .w_full()
            .child(text)
            .into_any_element()
    } else {
        text.into_any_element()
    })
}

/// Sección de la ficha: solo existe si tiene contenido.
fn section(selector: &'static str, heading: Option<&'static str>, television: bool) -> Div {
    div()
        .debug_selector(|| selector.into())
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .children(heading.map(|heading| heading_text(heading, television)))
}

fn heading_size(television: bool) -> f32 {
    if television { 1.25 } else { 1.0625 }
}

fn heading_text(heading: &'static str, television: bool) -> Div {
    div()
        .text_size(rems(heading_size(television)))
        .font_weight(if television {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::BOLD
        })
        .child(heading)
}

/// Margen izquierdo de la ficha (rem): en Escritorio, el de la maqueta.
fn sheet_left(television: bool, cx: &App) -> f32 {
    if television {
        theme::left(cx)
    } else {
        theme::left(cx).max(SHEET_LEFT)
    }
}

fn seasons_label(count: u16) -> String {
    match count {
        1 => "1 temporada".into(),
        n => format!("{n} temporadas"),
    }
}

/// Duración para mostrar, por ejemplo «1 h 45 min».
pub(crate) fn runtime(minutes: u16) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_synopsis_is_cut_between_words() {
        assert_eq!(cut_at("Corta.", None), None);
        assert_eq!(
            cut_at("uno dos, tres cuatro", Some(14)),
            Some("uno dos…".into())
        );
    }

    #[test]
    fn runtime_reads_as_hours_and_minutes() {
        assert_eq!(runtime(45), "45 min");
        assert_eq!(runtime(120), "2 h");
        assert_eq!(runtime(112), "1 h 52 min");
    }
}
