//! Tarjeta de póster (HU-21): imagen 2:3, nombre y «año · género». Con el foco o el puntero encima
//! solo cambia el realce; la sinopsis está en la ficha. La usan el catálogo, Inicio, Buscar y
//! «Más como esta».

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::skeleton;
use domain::Title;
use gpui::{
    ClickEvent, Context, Div, FontWeight, Image, ObjectFit, SharedString, Stateful, Window, div,
    img, prelude::*, px, rems,
};
use std::sync::Arc;

/// Medidas en rem, para que el modo televisión (AD-63) las escale con la interfaz.
pub const WIDTH: f32 = 10.;
const CAPTION_HEIGHT: f32 = 2.5;
/// Alto total: póster, pie, el relleno de 0,25 rem por lado que deja ver el anillo de foco
/// y la separación de 0,25 rem entre ambos.
pub const HEIGHT: f32 = height(WIDTH);

/// Alto del póster 2:3 y alto total de una tarjeta de `width` rem; las rejillas la ensanchan
/// para llenar su ancho.
pub const fn poster_height(width: f32) -> f32 {
    width * 1.5
}
/// Alto de la tarjeta para un ancho dado, en rem.
pub const fn height(width: f32) -> f32 {
    poster_height(width) + CAPTION_HEIGHT + 0.75
}

/// Imagen de una tarjeta: lista, por llegar o sin ella (no la hay o falló).
#[derive(Clone)]
pub enum Picture {
    /// Lista para mostrarse.
    Ready(Arc<Image>),
    /// Se está descargando.
    Pending,
    /// No hay o no se pudo descargar.
    Missing,
}

/// Lo que muestra una tarjeta. Mientras su póster llega es un bloque sin nombre (CA-54.3) y
/// `focused` dice si tiene el foco real (`input::is_focused`), que la realza como el puntero.
pub struct Card<'a> {
    /// Título que representa.
    pub title: &'a Title,
    /// Género que se muestra bajo el nombre.
    pub genre: Option<&'a str>,
    /// Póster.
    pub image: Picture,
    /// Tiene el foco.
    pub focused: bool,
    /// Ancho de la tarjeta en rem, `WIDTH` salvo en las rejillas.
    pub width: f32,
}

/// Tarjeta de un título. `on_open` se llama al pulsarla.
pub fn poster_card<V: 'static>(
    id: impl Into<gpui::ElementId>,
    card: Card,
    spot: Spot,
    cx: &mut Context<V>,
    on_open: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    render(id, card, spot, None, cx, on_open)
}

/// Tarjeta de una descarga, con el anillo en la imagen y una barra opcional sobre el póster.
pub(crate) fn download_card<V: 'static>(
    id: impl Into<gpui::ElementId>,
    card: Card,
    spot: Spot,
    // Deja sitio al «…» junto al título.
    more: bool,
    progress: Option<Div>,
    cx: &mut Context<V>,
    on_open: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    render(
        id,
        card,
        spot.own_ring(),
        Some(DownloadDecoration { progress, more }),
        cx,
        on_open,
    )
}

struct DownloadDecoration {
    progress: Option<Div>,
    more: bool,
}

fn render<V: 'static>(
    id: impl Into<gpui::ElementId>,
    card: Card,
    spot: Spot,
    download: Option<DownloadDecoration>,
    cx: &mut Context<V>,
    on_open: impl Fn(&mut V, &ClickEvent, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let Card {
        title,
        genre,
        image,
        focused,
        width,
    } = card;
    let pending = matches!(image, Picture::Pending);
    let picture = match image {
        Picture::Ready(image) => img(image)
            .size_full()
            .rounded_md()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        Picture::Pending => skeleton::block().size_full().into_any_element(),
        // Marcador neutro con el nombre, nunca arte inventado (diseno.md, catálogo).
        Picture::Missing => div()
            .size_full()
            .p_2()
            .flex()
            .items_center()
            .justify_center()
            .text_center()
            .text_sm()
            .text_color(theme::text_secondary())
            .child(SharedString::from(title.name.clone()))
            .into_any_element(),
    };
    let detail = match (title.year, genre) {
        (Some(year), Some(genre)) => format!("{year} · {genre}"),
        (Some(year), None) => year.to_string(),
        (None, Some(genre)) => genre.to_owned(),
        (None, None) => String::new(),
    };
    // Aunque no se vea, el lector de pantalla y el ratón saben qué título abre.
    let name = SharedString::from(title.name.clone());
    const POSTER: &str = "download-poster";
    let is_download = download.is_some();
    let more = download.as_ref().is_some_and(|decoration| decoration.more);
    let keyboard = is_download && input::ring_visible(cx);
    let card = theme::pointer(div().id(id))
        .when(is_download, |card| card.group(POSTER))
        .role(gpui::accesskit::Role::Button)
        .aria_label(name.clone())
        .when(focused && !is_download, |card| card.bg(theme::hover()))
        .w(rems(width))
        .h(rems(height(width)))
        .flex_none()
        .p_1()
        .flex()
        .flex_col()
        .gap_1()
        .rounded_lg()
        .child(
            div()
                .relative()
                .w_full()
                .h(rems(poster_height(width)))
                .flex_none()
                .rounded_md()
                .overflow_hidden()
                .when(!pending, |frame| frame.bg(theme::surface_2()))
                .child(picture)
                .children(
                    download
                        .and_then(|decoration| decoration.progress)
                        .map(|bar| div().absolute().bottom_2().left_2().right_2().child(bar)),
                )
                .when(is_download, |frame| {
                    frame.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_md()
                            .border(px(3.))
                            .border_color(gpui::transparent_black())
                            .when(keyboard && focused, |ring| {
                                ring.border_color(theme::ivory())
                            })
                            .when(!keyboard, |ring| {
                                ring.group_hover(POSTER, |style| style.border_color(theme::ivory()))
                            }),
                    )
                }),
        )
        .child(
            div()
                .h(rems(CAPTION_HEIGHT))
                .flex_none()
                .overflow_hidden()
                .when(more, |caption| caption.pr(rems(2.25)))
                .map(|caption| {
                    if pending {
                        caption
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(skeleton::line(7., 0.875))
                            .child(skeleton::line(4., 0.75))
                    } else {
                        caption
                            .child(
                                div()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(theme::text_secondary())
                                    .child(detail),
                            )
                    }
                }),
        );
    input::clickable(card, spot, cx, on_open)
}
