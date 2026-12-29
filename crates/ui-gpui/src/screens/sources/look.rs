//! El aspecto de «Elegir fuente» (HU-147 a HU-150, HU-156, HU-157 y HU-161): la rejilla de la tabla, la
//! fila señalada, los filtros, la espera y el panel sin fuentes. No decide qué se muestra.

use crate::theme;
use crate::widgets::icon::{self, glyph};
use crate::widgets::skeleton;
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rems};

/// Columnas de ancho fijo, en rem; la del audio ocupa lo que queda.
const QUALITY: f32 = 3.;
/// Sitio del icono de la fila señalada, y lo que lo separa de la calidad.
const MARK: f32 = 1.;
const MARK_GAP: f32 = 0.25;
const SUBTITLES: f32 = 4.25;
const SIZE: f32 = 3.625;
const KIND: f32 = 3.5;
const RESPONSE: f32 = 4.125;
const COLUMN_GAP: f32 = 0.5;
/// Alto de la zona del pie.
pub(super) const DETAIL: f32 = 3.25;
/// El contenido de cada columna de una fila, ya centrado.
pub(super) struct Cells {
    /// El icono de la fila señalada; en las demás, el hueco.
    pub mark: Option<gpui::Svg>,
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
    let mark = div()
        .w(rems(MARK))
        .flex()
        .flex_none()
        .justify_center()
        .children(cells.mark);
    let quality = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(rems(MARK_GAP))
        .child(mark)
        .child(column(QUALITY).child(cells.quality));
    row.child(quality)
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
        .pl_1()
        .pr_3()
        .pb_1()
        // La fila señalada no toca la línea.
        .mb_1()
        .border_b_1()
        .border_color(theme::hover())
        .text_size(rems(0.8125))
        .text_color(theme::text_secondary());
    grid(
        row,
        Cells {
            mark: None,
            quality: title("Calidad"),
            audio: title("Audio"),
            subtitles: title("Subtítulos"),
            size: title("Tamaño"),
            kind: kind.map(|kind| title(kind).debug_selector(|| "sources-kind".into())),
            response: title("Respuesta"),
        },
    )
}

/// Botón redondo pequeño de una celda, con el icono en `tint`.
pub(super) fn round(
    id: SharedString,
    data: &'static [u8],
    filled: bool,
    tint: gpui::Rgba,
) -> Stateful<Div> {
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
pub(super) fn unknown(tint: gpui::Rgba) -> Div {
    div()
        .size(rems(1.75))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(glyph(icon::UNKNOWN, tint).size_5())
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

/// El botón principal de los filtros.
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

/// Filas por venir, cada una más tenue que la anterior.
pub(super) fn ghosts(count: usize, kind: bool) -> Div {
    const WIDTHS: [f32; 6] = [4., 5.5, 3.25, 4.75, 3.75, 4.375];
    let bar = |width: f32| skeleton::on_panel(width, 0.75);
    let rows = (0..count).map(|i| {
        let row = div()
            .flex()
            .items_center()
            .gap(rems(COLUMN_GAP))
            .h(rems(super::ROW))
            .pl_1()
            .pr_3()
            .opacity(1. - i as f32 * 0.8 / count as f32);
        grid(
            row,
            Cells {
                mark: None,
                quality: bar(2.375),
                audio: div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(skeleton::on_panel(1.5, 1.125))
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

/// El título de un grupo que se puede ocultar (CA-168.4), con cuántas fuentes tiene.
pub(super) fn fold(
    id: SharedString,
    text: &'static str,
    count: usize,
    open: bool,
) -> Stateful<Div> {
    let chevron = if open {
        icon::CHEVRON_DOWN
    } else {
        icon::CHEVRON_RIGHT
    };
    theme::pointer(group(text).id(id))
        // Alto como una fila, con el texto centrado en su fondo.
        .h(rems(super::ROW))
        .py_0()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(10.))
        .child(
            div()
                .font_weight(FontWeight::NORMAL)
                .text_color(theme::text_secondary())
                .child(count.to_string()),
        )
        .child(
            div()
                .ml_auto()
                .child(glyph(chevron, theme::text_secondary())),
        )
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
