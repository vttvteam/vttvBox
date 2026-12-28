//! Ajustes de reproducción del perfil activo (HU-131).
use crate::{
    input::{self, Spot},
    screens::library::{ActiveLibrary, Languages},
    theme,
    widgets::{button::button, selectable::chip, text_field::TextField},
};
use application::{
    Aspect, ManageProfiles, ManageSettings, PlaybackDefaults, format_limit, parse_limit,
};
use domain::{AudioPreference, Language, Profile};
use gpui::{Context, Div, Entity, Window, div, prelude::*};

/// Preferencias editables, sin referencias al reproductor abierto.
pub(crate) struct Panel {
    profile: Profile,
    services: Option<(ManageSettings, ManageProfiles)>,
    prefs: PlaybackDefaults,
    fields: [Entity<TextField>; 2],
    error: Option<&'static str>,
}
impl Panel {
    /// Carga las preferencias de la sesión y prepara los campos editables.
    pub(crate) fn new(
        profile: &Profile,
        services: Option<(ManageSettings, ManageProfiles)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let prefs = services
            .as_ref()
            .and_then(|(s, _)| s.playback(profile.id).ok())
            .unwrap_or_default();
        let fields = std::array::from_fn(|i| {
            cx.new(|cx| {
                let mut f = TextField::new(["prefs/down", "prefs/up"][i], "MB/s", cx);
                if prefs.limits[i] != 0 {
                    f.set_text(&format_limit(prefs.limits[i]), cx)
                }
                f
            })
        });
        Self {
            profile: profile.clone(),
            services,
            prefs,
            fields,
            error: None,
        }
    }
    fn save(&mut self, value: PlaybackDefaults, cx: &mut Context<Self>) {
        if self
            .services
            .as_ref()
            .is_some_and(|(s, _)| s.save_playback(self.profile.id, value).is_ok())
        {
            self.prefs = value;
            self.error = None
        } else {
            self.error = Some("No se pudo guardar el ajuste.")
        }
        cx.notify();
    }
    fn choices<T: Copy + PartialEq + 'static>(
        &self,
        title: &'static str,
        current: T,
        options: Vec<(T, String)>,
        set: fn(&mut PlaybackDefaults, T),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut row = div().flex().flex_wrap().gap_1();
        for (i, (value, label)) in options.into_iter().enumerate() {
            let key = format!("prefs/{title}/{i}");
            row = row.child(input::clickable(
                chip(
                    gpui::SharedString::from(key.clone()),
                    label,
                    current == value,
                ),
                Spot::new(key),
                cx,
                move |v, _, _, cx| {
                    let mut p = v.prefs;
                    set(&mut p, value);
                    v.save(p, cx)
                },
            ));
        }
        super::group(title).child(row)
    }
    fn languages(&self, audio: bool, cx: &mut Context<Self>) -> Div {
        let title = if audio { "Audio" } else { "Subtítulos" };
        let mut options = vec![(
            None,
            if audio {
                "Sin preferencia"
            } else {
                "Desactivados"
            },
        )];
        if audio {
            options.push((Some(AudioPreference::Original), "Original"))
        }
        let languages = if audio {
            Language::AUDIO_CHOICES
                .into_iter()
                .chain(Language::MORE_AUDIO_CHOICES)
                .collect::<Vec<_>>()
        } else {
            Language::SUBTITLE_CHOICES.to_vec()
        };
        for l in languages {
            if let Some(name) = l.name() {
                options.push((Some(AudioPreference::Language(l)), name))
            }
        }
        let mut row = div().flex().flex_wrap().gap_1();
        let current = if audio {
            self.profile.preferences.audio
        } else {
            self.profile
                .preferences
                .subtitles
                .map(AudioPreference::Language)
        };
        for (i, (value, label)) in options.into_iter().enumerate() {
            let key = format!("prefs/{title}/{i}");
            row = row.child(input::clickable(
                chip(
                    gpui::SharedString::from(key.clone()),
                    label.into(),
                    current == value,
                ),
                Spot::new(key),
                cx,
                move |v, _, _, cx| {
                    let mut prefs = v.profile.preferences;
                    if audio {
                        prefs.audio = value
                    } else {
                        prefs.subtitles = match value {
                            Some(AudioPreference::Language(l)) => Some(l),
                            _ => None,
                        }
                    }
                    if let Some(saved) = v
                        .services
                        .as_ref()
                        .and_then(|(_, p)| p.set_preferences(v.profile.id, prefs).ok())
                    {
                        v.profile = saved;
                        v.error = None;
                        if cx.has_global::<ActiveLibrary>()
                            && let Some(active) = cx.global_mut::<ActiveLibrary>().0.as_mut()
                            && active.profile == v.profile.id
                        {
                            active.preferences = prefs
                        }
                    } else {
                        v.error = Some("No se pudo guardar el idioma.")
                    }
                    cx.notify();
                },
            ));
        }
        super::group(title).child(row)
    }
    fn limit(&self, i: usize, cx: &mut Context<Self>) -> Div {
        let n = self.prefs.limits[i];
        let mut row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(div().w(gpui::px(140.)).child(self.fields[i].clone()));
        for reset in [false, true] {
            let key = format!("prefs/{i}/{reset}");
            row = row.child(input::clickable(
                button(
                    gpui::SharedString::from(key.clone()),
                    if reset { "Sin límite" } else { "Aplicar" },
                    theme::surface_2(),
                ),
                Spot::new(key),
                cx,
                move |v, _, _, cx| {
                    let mut p = v.prefs;
                    p.limits[i] = if reset {
                        0
                    } else if let Some(rate) = parse_limit(v.fields[i].read(cx).text()) {
                        rate
                    } else {
                        v.error = Some("Introduce de 0,016384 a 1000 MB/s.");
                        cx.notify();
                        return;
                    };
                    v.save(p, cx);
                    if reset && v.error.is_none() {
                        v.fields[i].update(cx, |f, cx| f.set_text("", cx));
                    }
                },
            ));
        }
        super::group(["Descarga de torrents (MB/s)", "Subida de torrents (MB/s)"][i])
            .child(row)
            .child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(if n == 0 {
                        "Sin límite".into()
                    } else {
                        format!("{} MB/s", format_limit(n))
                    }),
            )
    }
}
impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.prefs;
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(format!("Valores iniciales de {}", self.profile.name))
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
                    |p, h| p.height = h,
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
                    |p, n| p.speed = n,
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
                |p, a| p.aspect = a,
                cx,
            ))
            .when(Languages::on(cx), |r| {
                r.child(self.languages(true, cx))
                    .child(self.languages(false, cx))
            })
            .child(
                self.choices(
                    "Tamaño de subtítulos",
                    p.scale,
                    [50, 75, 100, 125, 150, 200]
                        .map(|n| (n, format!("{n} %")))
                        .to_vec(),
                    |p, n| p.scale = n,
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
                    |p, n| p.delay = n,
                    cx,
                ),
            )
            .child(self.limit(0, cx))
            .child(self.limit(1, cx))
            .children(
                self.error
                    .map(|e| div().text_color(theme::ivory()).child(e)),
            )
    }
}
