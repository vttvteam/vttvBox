//! Panel para elegir (AD-90, AD-96): «Otra versión», «Temporadas» y «Agregar a». Va al lado
//! derecho o, en «Otra versión» de Escritorio, como tarjeta centrada (AD-239).

use crate::input::{self, Spot, actions::GoBack};
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::help::{Button, help};
use crate::widgets::icon;
use gpui::{
    AnyElement, App, Bounds, Context, Div, Element, ElementId, FontWeight, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, ScrollHandle, SharedString, Stateful, Window, anchored,
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, relative, rems, rgba,
};

/// Panel lateral con título, botón de cerrar y contenido.
pub(crate) struct SidePanel {
    /// Nombre del diálogo.
    pub dialog: &'static str,
    /// Título de la obra, en pequeño sobre el del panel; vacío si no va de ninguna.
    pub subject: String,
    /// Título del panel.
    pub title: &'static str,
    /// Clave de foco del botón de cerrar.
    pub close_key: &'static str,
    /// Aviso detrás del nombre de la obra, en su línea: no mueve nada.
    pub note: Option<SharedString>,
    /// La obra va debajo del título, y el aviso en una línea propia que se reserva (CA-176.1).
    pub below: bool,
    /// Los textos de la cabecera se alinean con filas que tienen su propio margen.
    pub inset: bool,
    /// Es una vista dentro de otra: en lugar de la X, una flecha para volver, antes del título.
    pub back: bool,
    /// Ancho (rem).
    pub width: f32,
    /// Cómo se presenta.
    pub frame: Frame,
    /// Botones de la cabecera, antes del de cerrar.
    pub tools: Option<AnyElement>,
}

/// La forma del panel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frame {
    /// Panel lateral derecho.
    Side,
    /// Panel lateral con los márgenes de Televisión (CA-179.6).
    Television,
    /// Tarjeta centrada a lo ancho. Su borde de arriba no se mueve: al llegar filas crece hacia
    /// abajo. `tall` la deja en su alto máximo, para los estados que no tienen alto propio.
    Card {
        /// En su alto máximo.
        tall: bool,
        /// Puede crecer hacia abajo más que las demás, para no recortar lo que lleva.
        roomy: bool,
    },
}

/// Alto máximo de la tarjeta, como parte del de la ventana.
const CARD_HEIGHT: f32 = 0.7;
/// Y lo que deja encima: con su alto máximo queda centrada.
const CARD_TOP: f32 = (1. - CARD_HEIGHT) / 2.;
/// El alto máximo de la que puede crecer más.
const CARD_ROOMY: f32 = 0.83;

/// Un botón de la cabecera de la tarjeta: redondo sobre un fondo tenue.
pub(crate) fn header_button(button: Stateful<Div>) -> Stateful<Div> {
    button.size(rems(2.25)).rounded_full().bg(rgba(0xFFFFFF14))
}

/// El ancho de un panel (rem).
pub(crate) const WIDTH: f32 = 32.5;

impl SidePanel {
    /// `close` atiende el botón, Esc o el mando y el clic en el velo.
    pub fn render<V: 'static>(
        self,
        body: Vec<AnyElement>,
        close: impl Fn(&mut V, &mut Context<V>) + Copy + 'static,
        cx: &mut Context<V>,
    ) -> AnyElement {
        let dialog = self.dialog;
        let card = matches!(self.frame, Frame::Card { .. });
        // Sin nombre al enfocarla: bajo la X parecería un segundo botón de cerrar. El foco de
        // partida lo pone el cuerpo; si no hay nada que enfocar, cae aquí.
        let (glyph, name) = if self.back {
            (icon::ARROW_LEFT, "Volver")
        } else {
            (icon::CLOSE, "Cerrar")
        };
        let button = icon_button(self.close_key, glyph, name, None, theme::text());
        let button = input::clickable(
            if card { header_button(button) } else { button },
            Spot::new(self.close_key).in_dialog(dialog),
            cx,
            move |view, _, _, cx| close(view, cx),
        );
        let on_back = cx.listener(move |view, _: &GoBack, _, cx| close(view, cx));
        let outside = div()
            .id("side-panel-scrim")
            .debug_selector(move || format!("{dialog}-scrim"))
            .absolute()
            .inset_0()
            .on_click(cx.listener(move |view, _, _, cx| {
                if input::top_dialog(cx) == Some(dialog) {
                    close(view, cx);
                }
            }));
        let (back, close_button) = if self.back {
            (Some(button), None)
        } else {
            (None, Some(button))
        };
        let small = || {
            div()
                .text_sm()
                .when(card, |line| line.text_size(rems(0.8125)))
                .text_color(theme::text_secondary())
        };
        let noted = self.note.is_some();
        let note = self.note.map(|note| {
            div()
                .debug_selector(move || format!("{dialog}-more"))
                .flex_none()
                .child(note)
        });
        let subject = (!self.subject.is_empty()).then(|| div().min_w_0().child(self.subject));
        let title = div()
            .map(|title| {
                if card {
                    title.text_xl()
                } else {
                    title.text_2xl()
                }
            })
            .font_weight(FontWeight::BOLD)
            .child(self.title);
        let lines = div().flex_1().min_w_0();
        let lines = if self.below {
            // La obra y el aviso comparten dos líneas reservadas: sin aviso, el título de la
            // obra puede usar las dos y no se corta. El alto no cambia.
            let kept = if noted { 1 } else { 2 };
            lines.child(title).child(
                small()
                    .min_h(rems(2.5))
                    .line_height(rems(1.25))
                    .flex()
                    .flex_col()
                    .children(subject.map(|subject| subject.line_clamp(kept).text_ellipsis()))
                    .child(div().flex().children(note)),
            )
        } else {
            lines
                .children(subject.map(|subject| {
                    small()
                        .flex()
                        .gap_3()
                        .child(subject.truncate())
                        .children(note)
                }))
                .child(title)
        };
        let header = div()
            .flex()
            .flex_shrink_0()
            .items_start()
            .gap_2()
            .when(self.inset && back.is_none(), |header| header.pl_3())
            .when(card, |header| header.pr_3())
            .children(back)
            .child(lines)
            .children(self.tools)
            .children(close_button);
        // Con el ratón no hay pie ni hueco: la lista crece por abajo y ninguna fila se mueve.
        let footer = input::help_state(cx).1.then(|| {
            div()
                .mt_auto()
                .flex()
                .flex_wrap()
                .flex_shrink_0()
                .gap_x_5()
                .gap_y_2()
                .border_t_1()
                .border_color(theme::border())
                .pt_2()
                .text_sm()
                .text_color(theme::text_secondary())
                .child(hint(Button::Navigate, "Navegar", cx))
                .child(hint(Button::Choose, "Elegir", cx))
                .child(hint(Button::Back, "Cerrar", cx))
        });
        let panel = div()
            .debug_selector(move || format!("{dialog}-panel"))
            // Un clic dentro no llega al velo.
            .occlude()
            .w(rems(self.width))
            .max_w_full()
            .flex()
            .flex_col()
            .bg(theme::surface_color())
            .text_color(theme::text())
            .map(|panel| match self.frame {
                Frame::Side => panel.h_full().gap_3().p_4(),
                Frame::Television => panel
                    .h_full()
                    .gap_3()
                    .pt(rems(1.85))
                    .pb(rems(1.85))
                    .pl(rems(1.9))
                    .pr(rems(2.7)),
                Frame::Card { tall, roomy } => panel
                    .max_h(relative(
                        if roomy { CARD_ROOMY } else { CARD_HEIGHT } / (1. - CARD_TOP),
                    ))
                    .when(tall, |panel| {
                        panel.h(relative(CARD_HEIGHT / (1. - CARD_TOP)))
                    })
                    .gap_2()
                    .pt(rems(1.375))
                    .pb_3()
                    .px_2()
                    .rounded(px(14.))
                    .shadow_lg(),
            })
            .map(|panel| {
                if card {
                    panel.border_1().border_color(rgba(0xFFFFFF12))
                } else {
                    panel.border_l_1().border_color(theme::border())
                }
            })
            .child(header)
            .children(body)
            .children(footer);
        input::dialog(
            dialog,
            div()
                .absolute()
                .inset_0()
                .flex()
                .map(|layer| if card { layer } else { layer.justify_end() })
                .bg(theme::scrim())
                .on_action(on_back)
                .child(outside)
                .child(if card {
                    div()
                        .absolute()
                        .top(relative(CARD_TOP))
                        .h(relative(1. - CARD_TOP))
                        .w_full()
                        .flex()
                        .items_start()
                        .justify_center()
                        .child(panel)
                        .into_any_element()
                } else {
                    panel.into_any_element()
                }),
            cx,
        )
    }
}

/// Una entrada del pie: la tecla o el botón y lo que hace.
fn hint(button: Button, label: &'static str, cx: &mut App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(help(button, cx))
        .child(label)
}

/// La lista del panel, con el borde de abajo difuminado mientras quede algo por ver (CA-56.4).
/// `list` ya lleva `overflow_y_scroll` y `track_scroll(scroll)`.
pub(crate) fn fading_list(scroll: &ScrollHandle, list: Stateful<Div>, cx: &mut App) -> Div {
    let more = |scroll: &ScrollHandle| scroll.max_offset().y + scroll.offset().y > px(1.);
    let shown = more(scroll);
    let surface = theme::surface_color();
    // Con teclado o mando la fila enfocada queda en este borde: solo se difumina su margen.
    let height = if input::help_state(cx).1 { 0.5 } else { 1.5 };
    // Las medidas salen del fotograma anterior: si cambian, se pide otro.
    let watch = {
        let scroll = scroll.clone();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                if more(&scroll) != shown {
                    window.refresh();
                }
            },
        )
    };
    div()
        .relative()
        .flex()
        .flex_col()
        .min_h_0()
        .child(list.min_h_0())
        .children(shown.then(|| {
            div()
                .debug_selector(|| "list-more".into())
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(rems(height))
                .bg(linear_gradient(
                    0.,
                    linear_color_stop(surface, 0.),
                    linear_color_stop(gpui::Rgba { a: 0., ..surface }, 1.),
                ))
        }))
        .child(watch.absolute().size_0())
}

/// Para lo que flota desde dentro de una página con márgenes o desplazamiento: se ancla a la
/// ventana para taparla entera, y fuera del flujo, para no empujar la página.
pub(crate) fn over_window(view: Div, window: &Window) -> Div {
    let size = window.viewport_size();
    div().absolute().child(
        anchored().position(point(px(0.), px(0.))).child(
            div()
                .relative()
                .w(size.width)
                .h(size.height)
                .occlude()
                .child(view),
        ),
    )
}

/// `child` con otro tamaño de rem: todo lo que mide en rem crece junto (la ficha de Televisión).
pub(crate) struct Zoomed {
    /// El rem de `child`.
    pub rem: Pixels,
    /// Lo que crece.
    pub child: AnyElement,
}

impl Element for Zoomed {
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
        let layout = window.with_rem_size(Some(self.rem), |window| {
            self.child.request_layout(window, cx)
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_rem_size(Some(self.rem), |window| {
            self.child.prepaint(window, cx);
        });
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
        window.with_rem_size(Some(self.rem), |window| self.child.paint(window, cx));
    }
}
