//! Ajustes de reproducción del perfil activo (HU-131).
use crate::{
    input::{self, Spot},
    theme,
    widgets::{
        button::{button, confirm_button, dropdown},
        selectable::marked,
        side_panel::over_window,
        text_field::{Submit, TextField},
    },
};
use application::{Aspect, ManageSettings, PlaybackDefaults, format_limit, parse_limit};
use domain::Profile;
use gpui::{
    Anchor, Bounds, Context, Div, Entity, Pixels, ScrollHandle, Window, anchored, div, point,
    prelude::*, px,
};

const PICKER: &str = "playback-preference";
const LIMITS: [&str; 2] = ["Descarga", "Subida"];
const FIELDS: [&str; 2] = ["prefs/down", "prefs/up"];

/// Preferencias editables, sin referencias al reproductor abierto.
pub(crate) struct Panel {
    profile: Profile,
    services: Option<ManageSettings>,
    prefs: PlaybackDefaults,
    expanded: Option<(&'static str, Bounds<Pixels>)>,
    scroll: ScrollHandle,
    fields: [Entity<TextField>; 2],
    editing: Option<usize>,
    error: Option<&'static str>,
}
impl Panel {
    /// Carga las preferencias de la sesión y prepara los campos editables.
    pub(crate) fn new(
        profile: &Profile,
        services: Option<ManageSettings>,
        cx: &mut Context<Self>,
    ) -> Self {
        let prefs = services
            .as_ref()
            .and_then(|s| s.playback(profile.id).ok())
            .unwrap_or_default();
        let fields = std::array::from_fn(|i| {
            let field = cx.new(|cx| TextField::new(FIELDS[i], "Ej. 2,5", cx));
            cx.subscribe(&field, move |panel, _, _: &Submit, cx| {
                if panel.editing == Some(i) {
                    panel.apply_limit(i, cx);
                }
            })
            .detach();
            field
        });
        Self {
            profile: profile.clone(),
            services,
            prefs,
            fields,
            editing: None,
            expanded: None,
            scroll: ScrollHandle::new(),
            error: None,
        }
    }
    /// Descarta el aviso al cambiar de sección.
    pub(crate) fn clear_error(&mut self) {
        self.editing = None;
        self.error = None;
    }

    fn save(&mut self, value: PlaybackDefaults, cx: &mut Context<Self>) {
        if self
            .services
            .as_ref()
            .is_some_and(|s| s.save_playback(self.profile.id, value).is_ok())
        {
            self.prefs = value;
            self.error = None
        } else {
            self.error = Some("No se pudo guardar el ajuste.")
        }
        cx.notify();
    }
    fn close_picker(&mut self, cx: &mut Context<Self>) {
        input::close_dialog(PICKER, cx);
        self.expanded = None;
        cx.notify();
    }

    fn choices<T: Copy + PartialEq + 'static>(
        &self,
        title: &'static str,
        current: T,
        options: Vec<(T, String)>,
        set: impl Fn(&mut Self, T, &mut Context<Self>) + Copy + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = format!("prefs/{title}");
        let label = options
            .iter()
            .find(|(v, _)| *v == current)
            .map_or_else(|| "Personalizado".to_string(), |(_, text)| text.clone());
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::default()));
        let measured = bounds.clone();
        let trigger = input::clickable(
            dropdown(key.clone(), label.clone())
                .debug_selector(move || format!("video-trigger-{title}"))
                .w(gpui::rems(10.))
                .justify_between()
                .bg(theme::surface_2())
                .border_color(theme::border())
                .aria_label(format!("{title}, {label}")),
            Spot::new(key),
            cx,
            move |v, _, _, cx| {
                v.expanded = Some((title, bounds.get()));
                v.scroll = ScrollHandle::new();
                input::open_dialog(PICKER, cx);
                cx.notify();
            },
        );
        let row = div()
            .flex()
            .items_center()
            .flex_wrap()
            .justify_between()
            .gap_2()
            .py_2()
            .child(title)
            .child(
                div()
                    .child(trigger)
                    .on_children_prepainted(move |children, _, _| {
                        if let Some(button) = children.first() {
                            measured.set(*button);
                        }
                    }),
            );
        let Some((_, target)) = self.expanded.filter(|(name, _)| *name == title) else {
            return row;
        };
        let height = window.viewport_size().height;
        let available = target.top().max(height - target.bottom()) - px(20.);

        let mut list = div()
            .id("video-options")
            .debug_selector(|| "video-options".into())
            .w(target.size.width)
            .max_h(available.max(px(48.)))
            .p_1()
            .rounded_lg()
            .bg(theme::surface_color())
            .border_1()
            .border_color(theme::border())
            .shadow_lg()
            .occlude()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        for (i, (value, label)) in options.into_iter().enumerate() {
            let key = format!("prefs/{title}/{i}");
            let spot = Spot::new(key.clone())
                .in_dialog(PICKER)
                .in_list(&self.scroll, i);
            list = list.child(input::clickable(
                marked(key, label, current == value)
                    .flex_none()
                    .px_3()
                    .py_1(),
                if current == value {
                    spot.initial()
                } else {
                    spot
                },
                cx,
                move |v, _, _, cx| {
                    v.close_picker(cx);
                    set(v, value, cx);
                },
            ));
        }
        let popup = anchored()
            .anchor(Anchor::TopRight)
            .attach(target, Anchor::BottomRight)
            .offset(point(px(0.), px(5.)))
            .child(list);
        let overlay = div()
            .absolute()
            .inset_0()
            .on_action(
                cx.listener(|panel, _: &crate::input::actions::GoBack, _, cx| {
                    panel.close_picker(cx)
                }),
            )
            .child(
                div()
                    .id("video-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|panel, _, _, cx| panel.close_picker(cx))),
            )
            .child(popup);
        row.child(over_window(
            div()
                .absolute()
                .inset_0()
                .child(input::dialog(PICKER, overlay, cx)),
            window,
        ))
    }
    fn change(&mut self, change: impl FnOnce(&mut PlaybackDefaults), cx: &mut Context<Self>) {
        let mut prefs = self.prefs;
        change(&mut prefs);
        self.save(prefs, cx);
    }

    fn finish_limit(&mut self, i: usize, cx: &mut Context<Self>) {
        self.clear_error();
        input::refocus(format!("prefs/{}", LIMITS[i]), cx);
        cx.notify();
    }

    fn apply_limit(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(rate) = parse_limit(self.fields[i].read(cx).text()) else {
            self.error = Some("Introduce un valor entre 0,016384 y 1000 MB/s.");
            input::refocus(FIELDS[i], cx);
            cx.notify();
            return;
        };
        self.change(|p| p.limits[i] = rate, cx);
        if self.error.is_none() {
            self.finish_limit(i, cx);
        }
    }

    fn limit(&self, i: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        if self.editing == Some(i) {
            let cancel = format!("prefs/{i}/cancel");
            let apply = format!("prefs/{i}/apply");
            return div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .py_2()
                .child(LIMITS[i])
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(div().w(gpui::rems(8.)).child(self.fields[i].clone()))
                        .child("MB/s")
                        .child(input::clickable(
                            button(cancel.clone(), "Cancelar", theme::surface_2()),
                            Spot::new(cancel),
                            cx,
                            move |v, _, _, cx| v.finish_limit(i, cx),
                        ))
                        .child(input::clickable(
                            confirm_button(apply.clone(), "Aplicar"),
                            Spot::new(apply),
                            cx,
                            move |v, _, _, cx| v.apply_limit(i, cx),
                        )),
                );
        }
        let current = self.prefs.limits[i];
        let mut rates = vec![
            0, 500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000, 25_000_000,
        ];
        if let Err(at) = rates.binary_search(&current) {
            rates.insert(at, current);
        }
        let mut options: Vec<_> = rates
            .into_iter()
            .map(|rate| {
                (
                    Some(rate),
                    if rate == 0 {
                        "Sin límite".into()
                    } else {
                        format!("{} MB/s", format_limit(rate))
                    },
                )
            })
            .collect();
        options.push((None, "Personalizar…".into()));
        self.choices(
            LIMITS[i],
            Some(current),
            options,
            move |v, rate, cx| {
                v.clear_error();
                if let Some(rate) = rate {
                    v.change(|p| p.limits[i] = rate, cx);
                } else {
                    let text = if current == 0 {
                        String::new()
                    } else {
                        format_limit(current)
                    };
                    v.fields[i].update(cx, |field, cx| field.set_text(&text, cx));
                    v.editing = Some(i);
                    input::refocus(FIELDS[i], cx);
                    cx.notify();
                }
            },
            window,
            cx,
        )
    }
    /// Límites de transferencia del perfil en Fuentes.
    pub(crate) fn limits(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(format!("Límites de transferencia · {}", self.profile.name)),
            )
            .child(
                super::rows()
                    .child(self.limit(0, window, cx))
                    .child(self.limit(1, window, cx)),
            )
            .children(
                self.error
                    .map(|e| div().text_color(theme::error()).child(e)),
            )
    }
    /// Valores iniciales del perfil en Vídeo.
    pub(crate) fn video(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = self.prefs;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(format!("Reproducción de {}", self.profile.name)),
            )
            .child(
                super::rows()
                    .child(
                        self.choices(
                            "Calidad preferida",
                            p.height,
                            [0, 480, 720, 1080, 1440, 2160]
                                .map(|h| {
                                    (
                                        h,
                                        if h == 0 {
                                            "Automática".into()
                                        } else {
                                            format!("{h}p")
                                        },
                                    )
                                })
                                .to_vec(),
                            |v, value, cx| v.change(|p| p.height = value, cx),
                            window,
                            cx,
                        ),
                    )
                    .child(
                        self.choices(
                            "Velocidad",
                            p.speed,
                            [50, 75, 100, 125, 150, 200]
                                .map(|n| (n, format!("{}×", f64::from(n) / 100.).replace('.', ",")))
                                .to_vec(),
                            |v, value, cx| v.change(|p| p.speed = value, cx),
                            window,
                            cx,
                        ),
                    )
                    .child(self.choices(
                        "Relación de aspecto",
                        p.aspect,
                        vec![
                            (Aspect::Fit, "Ajustar".into()),
                            (Aspect::Fill, "Rellenar".into()),
                            (Aspect::Wide, "16:9".into()),
                            (Aspect::Standard, "4:3".into()),
                        ],
                        |v, value, cx| v.change(|p| p.aspect = value, cx),
                        window,
                        cx,
                    ))
                    .child(
                        self.choices(
                            "Tamaño de subtítulos",
                            p.scale,
                            [50, 75, 100, 125, 150, 200]
                                .map(|n| (n, format!("{n} %")))
                                .to_vec(),
                            |v, value, cx| v.change(|p| p.scale = value, cx),
                            window,
                            cx,
                        ),
                    )
                    .child(
                        self.choices(
                            "Sincronización de subtítulos",
                            p.delay,
                            [-2000, -1000, -500, -250, 0, 250, 500, 1000, 2000]
                                .map(|n| (n, format!("{n} ms")))
                                .to_vec(),
                            |v, value, cx| v.change(|p| p.delay = value, cx),
                            window,
                            cx,
                        ),
                    ),
            )
            .children(
                self.error
                    .map(|e| div().text_color(theme::error()).child(e)),
            )
    }
}
