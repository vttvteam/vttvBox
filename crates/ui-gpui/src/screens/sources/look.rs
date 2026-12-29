//! El aspecto de «Elegir fuente» (HU-147 a HU-150, HU-156 y HU-157): la rejilla de la tabla, la
//! tarjeta, los filtros, la espera y el panel sin fuentes. No decide qué se muestra.

use crate::theme;
use crate::widgets::icon::{self, glyph};
use crate::widgets::{skeleton, waves};
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rems};

/// Columnas de ancho fijo, en rem; la del audio ocupa lo que queda.
pub(super) const QUALITY: f32 = 3.5;
const SUBTITLES: f32 = 4.25;
const SIZE: f32 = 3.625;
const KIND: f32 = 3.5;
const RESPONSE: f32 = 4.125;
const COLUMN_GAP: f32 = 0.5;
/// Alto de la tarjeta y de su hueco mientras se espera: no mueve la tabla al llegar.
pub(super) const CARD: f32 = 5.5;
/// Alto de la zona del pie.
pub(super) const DETAIL: f32 = 5.25;
/// Los mismos en una pantalla baja, como la de Televisión: si no, no se vería ninguna fila.
pub(super) const SHORT_CARD: f32 = 5.;
pub(super) const SHORT_DETAIL: f32 = 3.25;
/// Por debajo de este alto de ventana, en rem, la pantalla es baja.
pub(super) const SHORT: f32 = 40.;

/// El contenido de cada columna de una fila, ya centrado.
pub(super) struct Cells {
    pub quality: Div,
    pub audio: Div,
    pub subtitles: Div,
    pub size: Div,
    /// Sin ella, con el motor de torrents encendido, no hay columna.
    pub kind: Option<Div>,
    pub response: Div,
}

/// Una columna de ancho fijo, con su contenido centrado.
fn column(width: f32) -> Div {
    div()
        .w(rems(width))
        .flex_none()
        .flex()
        .justify_center()
        .items_center()
        .whitespace_nowrap()
}

fn grid(row: Div, cells: Cells) -> Div {
    row.child(column(QUALITY).child(cells.quality))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .items_center()
                .whitespace_nowrap()
                .child(cells.audio),
        )
        .child(column(SUBTITLES).child(cells.subtitles))
        .child(column(SIZE).child(cells.size))
        .children(cells.kind.map(|kind| column(KIND).child(kind)))
        .child(column(RESPONSE).child(cells.response))
}

/// Las celdas de una fila de la tabla, dentro de `row`.
pub(super) fn cells(row: Stateful<Div>, cells: Cells) -> Stateful<Div> {
    let inner = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(rems(COLUMN_GAP));
    row.child(grid(inner, cells))
}

/// Los títulos de las columnas, con la línea que los separa de las filas.
pub(super) fn heading(kind: Option<&'static str>) -> Div {
    let title = |text: &'static str| div().child(text);
    let row = div()
        .flex()
        .items_center()
        .gap(rems(COLUMN_GAP))
        .flex_shrink_0()
        .px_3()
        .pb_1()
        .border_b_1()
        .border_color(theme::hover())
        .text_size(rems(0.8125))
        .text_color(theme::text_secondary());
    grid(
        row,
        Cells {
            quality: title("Calidad"),
            audio: title("Audio"),
            subtitles: title("Subtítulos"),
            size: title("Tamaño"),
            kind: kind.map(title),
            response: title("Respuesta"),
        },
    )
}

/// Botón redondo pequeño de una celda.
pub(super) fn round(
    id: SharedString,
    data: &'static [u8],
    filled: bool,
    dim: bool,
) -> Stateful<Div> {
    let tint = if dim {
        theme::border()
    } else {
        theme::text_secondary()
    };
    let side = if filled { 1. } else { 1.25 };
    theme::pointer(div().id(id))
        .size(rems(1.75))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(filled, |button| button.bg(theme::surface_2()))
        .child(glyph(data, tint).size(rems(side)))
}

/// Audio que no se sabe y que no se puede comprobar: el mismo icono, sin botón.
pub(super) fn unknown() -> Div {
    div()
        .size(rems(1.75))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(glyph(icon::UNKNOWN, theme::text_secondary()).size_5())
}

/// Botón de filtro en píldora; el elegido va en marfil.
pub(super) fn filter(id: SharedString, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(rems(2.125))
        .px(rems(0.875))
        .rounded_full()
        .whitespace_nowrap()
        .cursor_pointer()
        .text_sm()
        .map(|chip| {
            if on {
                chip.bg(theme::ivory())
                    .text_color(theme::on_ivory())
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                chip.bg(theme::surface_2())
                    .hover(|chip| chip.bg(theme::hover()))
            }
        })
}

/// La tarjeta de la fuente destacada: lo que es a la izquierda y su botón al lado.
pub(super) fn card(
    title: impl IntoElement,
    what: Option<Div>,
    facts: impl Iterator<Item = Div>,
    button: Stateful<Div>,
    extra: Option<Stateful<Div>>,
    short: bool,
) -> Div {
    let text = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .child(
            div()
                .map(|title| {
                    if short {
                        title.text_base()
                    } else {
                        title.text_xl()
                    }
                })
                .line_height(rems(1.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(what)
        .child(
            div()
                .flex()
                .gap_4()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_sm()
                .text_color(theme::text_secondary())
                .children(facts),
        );
    // El rótulo largo del botón va en dos líneas.
    let button = button
        .max_w(rems(11.5))
        .whitespace_normal()
        .text_center()
        .line_height(rems(1.125));
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .h(rems(if short { SHORT_CARD } else { CARD }))
        .px_3()
        .rounded_xl()
        .bg(theme::surface_2())
        .child(text)
        .child(button)
        .children(extra)
}

/// Una opción del panel de filtros; la elegida de una calidad va en marfil.
pub(super) fn tile(id: SharedString, on: bool) -> Stateful<Div> {
    filter(id, on).h(rems(2.75)).rounded(px(12.)).px_3()
}

/// El carril de las opciones de las que solo vale una.
pub(super) fn segmented() -> Div {
    div()
        .flex()
        .gap_1()
        .p_1()
        .rounded_full()
        .bg(theme::surface_2())
}

/// Una de ellas; la elegida va en marfil.
pub(super) fn segment(id: SharedString, on: bool) -> Stateful<Div> {
    filter(id, on)
        .flex_1()
        .justify_center()
        .when(!on, |segment| segment.bg(gpui::rgba(0)))
}

/// Botón redondo del pie de los filtros.
pub(super) fn circle(id: SharedString) -> Stateful<Div> {
    theme::pointer(div().id(id))
        .size(rems(2.75))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::surface_2())
}

/// El botón principal de la tarjeta.
pub(super) fn play(id: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .justify_center()
        .items_center()
        .h(rems(2.75))
        .px_4()
        .rounded_full()
        .bg(theme::ivory())
        .text_color(theme::on_ivory())
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|button| button.bg(theme::ivory_hover()))
}

/// El hueco de la tarjeta mientras se busca; `answered` son los addons que han respondido y
/// cuántos hay, si ya se sabe.
pub(super) fn waiting(answered: Option<(usize, usize)>, still: bool, short: bool) -> Div {
    let side = if short { 3. } else { 4.5 };
    let mark = if still {
        div().size(rems(side)).flex_none()
    } else {
        waves::waves(side, answered.is_some_and(|(of, _)| of > 0))
    };
    let meta = answered.map(|(of, total)| {
        let noun = if total == 1 { "addon" } else { "addons" };
        let verb = if of == 1 {
            "respondió"
        } else {
            "respondieron"
        };
        format!("{of} de {total} {noun} {verb}")
    });
    let segments = answered.map(|(of, total)| {
        div()
            .flex()
            .gap_1()
            .mt(rems(if short { 0.25 } else { 0.875 }))
            .children((0..total).map(|i| {
                div().flex_1().h_1().rounded(px(2.)).bg(if i < of {
                    theme::ivory()
                } else {
                    theme::border()
                })
            }))
    });
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_5()
        .h(rems(if short { SHORT_CARD } else { CARD }))
        .px_5()
        .rounded_xl()
        .bg(theme::surface_2())
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .map(|title| {
                            if short {
                                title.text_base()
                            } else {
                                title.text_xl()
                            }
                        })
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Buscando fuentes"),
                )
                .children(meta.map(|meta| {
                    div()
                        .text_sm()
                        .text_color(theme::text_secondary())
                        .child(meta)
                }))
                .children(segments),
        )
}

/// Filas por venir, cada una más tenue que la anterior.
pub(super) fn ghosts(count: usize, kind: bool) -> Div {
    const WIDTHS: [f32; 6] = [4., 5.5, 3.25, 4.75, 3.75, 4.375];
    let bar = |width: f32| skeleton::line(width, 0.75);
    let rows = (0..count).map(|i| {
        let row = div()
            .flex()
            .items_center()
            .gap(rems(COLUMN_GAP))
            .h(rems(super::ROW))
            .px_3()
            .opacity(1. - i as f32 * 0.8 / count as f32);
        grid(
            row,
            Cells {
                quality: bar(2.375),
                audio: div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(skeleton::block().w(px(24.)).h(px(18.)))
                    .child(bar(WIDTHS[i % WIDTHS.len()])),
                subtitles: bar(2.125),
                size: bar(2.875),
                kind: kind.then(|| bar(2.75)),
                response: bar(1.875),
            },
        )
    });
    div().flex().flex_col().flex_shrink_0().children(rows)
}

/// Título de un grupo de filas.
pub(super) fn group(text: &'static str) -> Div {
    div()
        .flex_shrink_0()
        .px_3()
        .pt_4()
        .pb_1p5()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text())
        .child(text)
}

/// El centro del panel cuando no hay ninguna fuente.
pub(super) fn empty(
    mascot: impl IntoElement,
    title: &'static str,
    text: String,
    actions: Vec<gpui::AnyElement>,
) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px_6()
        .pb(rems(4.5))
        .child(div().mb(rems(1.75)).child(mascot))
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_center()
                .child(title),
        )
        .child(
            div()
                .mt_1p5()
                .max_w(rems(20.))
                .text_sm()
                .text_center()
                .text_color(theme::text_secondary())
                .child(text),
        )
        .child(div().flex().gap_3().mt_6().children(actions))
}

/// Botón en píldora del panel sin fuentes; el principal va en marfil.
pub(super) fn action(id: &'static str, label: &'static str, main: bool) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .h(rems(2.5))
        .px_5()
        .rounded_full()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .map(|button| {
            if main {
                button
                    .bg(theme::ivory())
                    .text_color(theme::on_ivory())
                    .hover(|button| button.bg(theme::ivory_hover()))
            } else {
                button
                    .bg(theme::surface_2())
                    .hover(|button| button.bg(theme::hover()))
            }
        })
        .child(label)
}

/// Casilla de la lista de idiomas; marcada, en marfil con su marca.
pub(super) fn checkbox(on: bool) -> Div {
    div()
        .size(rems(1.125))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(if on {
            theme::ivory()
        } else {
            gpui::rgb(0x808080)
        })
        .when(on, |boxed| {
            boxed
                .bg(theme::ivory())
                .child(glyph(icon::CHECK, theme::on_ivory()).size_3p5())
        })
}
