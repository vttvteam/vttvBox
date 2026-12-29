//! Bloques de carga (AD-93): neutros, con la forma de lo que viene, que laten por opacidad. Todos
//! leen el mismo reloj y solo piden otro fotograma mientras alguno está a la vista.

use crate::theme;
use crate::widgets::poster_card;
use gpui::{
    App, Div, ElementId, Global, SharedString, Stateful, Window, canvas, div, fill, prelude::*, px,
    rems,
};
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

/// Las esperas más cortas no se pintan, para que no parpadeen (CA-54.6).
const DELAY: Duration = Duration::from_millis(150);
const PERIOD: Duration = Duration::from_millis(1600);
/// Sin ningún bloque pintado durante este tiempo, el siguiente empieza otra espera.
const GAP: Duration = Duration::from_millis(500);

/// La espera en curso: cuándo empezó y cuándo se pintó el último bloque.
#[derive(Default)]
struct Pulse(Option<(Instant, Instant)>);

impl Global for Pulse {}

/// Opacidad del latido; `None` mientras la espera no llega a `DELAY`.
fn alpha(waited: Duration) -> Option<f32> {
    let beat = waited.checked_sub(DELAY)?.as_secs_f32() / PERIOD.as_secs_f32();
    Some(0.8 + 0.2 * (beat * TAU).cos())
}

fn beat(cx: &mut App) -> Option<f32> {
    let now = cx.background_executor().now();
    let pulse = cx.default_global::<Pulse>();
    let since = match pulse.0 {
        Some((since, seen)) if now - seen < GAP => since,
        _ => now,
    };
    pulse.0 = Some((since, now));
    alpha(now - since)
}

fn shape(round: bool, color: gpui::Rgba) -> Div {
    let paint = canvas(
        |_, _, _| {},
        move |bounds, (), window: &mut Window, cx: &mut App| {
            if !bounds.intersects(&window.content_mask().bounds) {
                return;
            }
            let alpha = beat(cx);
            // Con movimiento reducido se queda quieto en cuanto aparece.
            let still = cx.reduce_motion();
            if !still || alpha.is_none() {
                window.request_animation_frame();
            }
            let Some(alpha) = alpha else { return };
            let alpha = if still { 1. } else { alpha };
            let radius = if round {
                bounds.size.height / 2.
            } else {
                px(f32::from(window.rem_size()) * 0.375)
            };
            let color = gpui::Rgba { a: alpha, ..color };
            window.paint_quad(fill(bounds, color).corner_radii(radius));
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    div().relative().flex_none().child(paint)
}

/// Bloque con las esquinas de las tarjetas; el tamaño lo pone quien lo usa.
pub fn block() -> Div {
    shape(false, theme::surface_2())
}

/// Bloque redondo: retratos, píldoras y botones.
pub fn pill() -> Div {
    shape(true, theme::surface_2())
}

/// Renglón de texto por venir.
pub fn line(width: f32, height: f32) -> Div {
    block().w(rems(width)).h(rems(height))
}

/// Bloque sobre un panel, donde el de siempre no se distingue del fondo (CA-158.8).
pub fn on_panel(width: f32, height: f32) -> Div {
    shape(false, theme::border()).w(rems(width)).h(rems(height))
}

/// El mismo, sobre la fila señalada, que es marfil (CA-161.2).
pub fn on_ivory(width: f32, height: f32) -> Div {
    shape(false, theme::ivory_rest())
        .w(rems(width))
        .h(rems(height))
}

/// Alto de un renglón respecto a su letra: el que pone GPUI por defecto.
pub const LINE: f32 = 1.62;

/// Cubre con renglones un texto que ya se conoce: ocupa lo mismo que él, sin enseñarlo. `size` es
/// su letra y `line` el alto de cada renglón, en rem.
pub fn veil(text: Div, size: f32, line: f32) -> Div {
    // Ningún texto de la ficha pasa de este número de renglones.
    const LINES: usize = 6;
    div().relative().max_w_full().child(text.invisible()).child(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .overflow_hidden()
            .children((0..LINES).map(|_| {
                div()
                    .h(rems(line))
                    .flex()
                    .items_center()
                    .child(block().w_full().h(rems(size)))
            })),
    )
}

/// Una zona que carga: su único aviso para el lector de pantalla (CA-54.7).
pub fn zone(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(|| "skeleton".into())
        .role(gpui::accesskit::Role::Status)
        .aria_label(SharedString::from("Cargando"))
}

/// Una tarjeta de póster por venir, con las medidas de `poster_card`.
pub fn poster() -> Div {
    poster_sized(poster_card::WIDTH)
}

/// La de una rejilla, con el ancho de sus columnas (rem).
pub fn poster_sized(width: f32) -> Div {
    let height = poster_card::height(width);
    div()
        .w(rems(width))
        .h(rems(height))
        .flex_none()
        .p_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(block().w_full().h(rems(poster_card::poster_height(width))))
        .child(line(7., 0.875))
        .child(line(4., 0.75))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_wait_paints_nothing_and_a_long_one_beats_softly() {
        assert_eq!(alpha(Duration::from_millis(149)), None);
        assert_eq!(alpha(DELAY), Some(1.));
        for ms in (150..3400).step_by(100) {
            let alpha = alpha(Duration::from_millis(ms)).expect("visible");
            assert!((0.59..=1.).contains(&alpha), "{ms}: {alpha}");
        }
    }
}
