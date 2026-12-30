//! Insignias de la ficha: un dato corto con borde fino y sin relleno (HU-175).

use crate::theme;
use crate::widgets::skeleton;
use gpui::{Div, FontWeight, div, prelude::*, px, rems};

/// Alto de una insignia y de su hueco (rem).
const HEIGHT: f32 = 1.375;

/// Un dato con su borde.
pub(crate) fn badge(content: impl IntoElement) -> Div {
    div()
        .h(rems(HEIGHT))
        .px(rems(0.4375))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(theme::glass_border())
        .text_size(rems(0.75))
        .font_weight(FontWeight::SEMIBOLD)
        .child(content)
}

/// El hueco gris de una insignia por venir.
pub(crate) fn badge_ghost(width: f32) -> Div {
    // El borde lo deja ver sobre una foto clara.
    let border = gpui::Rgba {
        a: 0.25,
        ..theme::text()
    };
    skeleton::block()
        .w(rems(width))
        .h(rems(HEIGHT))
        .rounded(px(5.))
        .border_1()
        .border_color(border)
}
