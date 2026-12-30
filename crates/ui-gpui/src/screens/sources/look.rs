//! El aspecto de «Otra versión» (HU-147 a HU-150, HU-156, HU-161 y HU-176): los grupos, los filtros,
//! la espera y el panel sin fuentes. No decide qué se muestra.

use crate::theme;
use crate::widgets::badge::badge_ghost;
use crate::widgets::icon::{self, glyph};
use crate::widgets::skeleton;
use gpui::{Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rems};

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
pub(super) fn ghosts(count: usize, height: f32) -> Div {
    let rows = (0..count).map(|i| {
        div()
            .flex()
            .items_center()
            .gap_3()
            .h(rems(height))
            .pl_3()
            .opacity(1. - i as f32 * 0.8 / count as f32)
            .child(badge_ghost(3.5))
            .child(skeleton::on_panel(4.5, 0.75))
    });
    div().flex().flex_col().flex_shrink_0().children(rows)
}

/// El nombre de un grupo como va en su título: en la tarjeta, en mayúsculas.
pub(super) fn heading(text: &str, television: bool) -> SharedString {
    if television {
        text.to_owned().into()
    } else {
        text.to_uppercase().into()
    }
}

/// Título de un grupo de filas.
pub(super) fn group(text: &'static str, television: bool) -> Div {
    div()
        .flex_shrink_0()
        .px_3()
        .pt_3p5()
        .pb_1p5()
        .map(|title| {
            if television {
                title
                    .text_size(rems(0.8125))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text_secondary())
            } else {
                title
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(gpui::rgb(0x9E9E9E))
            }
        })
        .child(heading(text, television))
}

/// El título de un grupo que se puede ocultar (CA-168.4), con cuántas fuentes tiene.
pub(super) fn fold(
    id: SharedString,
    text: &'static str,
    count: usize,
    open: bool,
    height: f32,
    television: bool,
) -> Stateful<Div> {
    let chevron = if open {
        icon::CHEVRON_DOWN
    } else {
        icon::CHEVRON_RIGHT
    };
    theme::pointer(group(text, television).id(id))
        // Alto como una fila, con el texto centrado en su fondo.
        .h(rems(height))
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
