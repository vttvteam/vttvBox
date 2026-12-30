//! Sección Almacenamiento (HU-98 a HU-100, HU-135 a HU-137): cuánto ocupa todo, dónde se
//! guarda, cómo cambiarlo y cómo borrarlo.

use super::{checkbox, group, label, note, rows, switch};
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::{RING_ROOM, button};
use crate::widgets::selectable::chip;
use crate::widgets::{collection_name::modal, side_panel::over_window};
use application::{
    Contents, Disk, IMAGE_CHOICES_MB, ImageSpace, ManageProfiles, ManageStorage, Places,
    StorageError, Unwiped, Usage,
};
use domain::Profile;
use gpui::{
    ClickEvent, Context, Div, EventEmitter, FontWeight, PathPromptOptions, Rgba, Role,
    SharedString, Stateful, Task, Window, div, prelude::*, px, relative, rems,
};
use std::path::{Path, PathBuf};

const RESET: &str = "storage-reset";
const WIPE: &str = "storage-wipe";
const WIPE_FILMS: &str = "storage-wipe/films";
/// Lo que se espera a que la aplicación se cierre para reiniciarse.
const RESTART_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// El perfil activo volvió a sus valores predeterminados.
pub struct ProfileReset;

impl EventEmitter<ProfileReset> for StoragePanel {}

/// Lo que se pregunta antes de borrar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asking {
    Profile,
    Everything,
}

impl Asking {
    fn dialog(self) -> &'static str {
        match self {
            Self::Profile => RESET,
            Self::Everything => WIPE,
        }
    }
}

/// Panel con las carpetas de la aplicación.
pub struct StoragePanel {
    service: Option<ManageStorage>,
    /// Hay un cambio en curso o un selector de carpetas abierto.
    busy: bool,
    /// Por qué no se pudo hacer el último cambio y el control que lo pidió.
    error: Option<(&'static str, &'static str)>,
    /// Imágenes guardadas; `None` si no hay dónde guardarlas.
    images: Option<ImageSpace>,
    /// Espacio para imágenes elegido, en MB.
    image_mb: Option<u32>,
    resizing: Option<Task<()>>,
    /// Los perfiles y el activo; `None` si no se pudieron abrir los datos.
    profile: Option<(ManageProfiles, Profile)>,
    asking: Option<Asking>,
    /// Por qué no se borró, dentro del diálogo.
    refused: Option<&'static str>,
    /// Ya se avisó de que la clave de TMDB no se puede quitar: se borra el resto.
    keep_key: bool,
    /// El borrado total incluye lo descargado. Sin marcar cada vez que se pregunta.
    wipe_films: bool,
    /// Lo que ocupa la aplicación; `None` hasta la primera medida.
    usage: Option<Usage>,
    /// Medida en curso. Al empezar otra se descarta.
    measuring: Option<Task<()>>,
}

impl StoragePanel {
    /// Crea el panel; sin `service` no hay carpetas que enseñar.
    pub fn new(service: Option<ManageStorage>) -> Self {
        Self {
            service,
            busy: false,
            error: None,
            images: None,
            image_mb: None,
            resizing: None,
            profile: None,
            asking: None,
            refused: None,
            keep_key: false,
            wipe_films: false,
            usage: None,
            measuring: None,
        }
    }

    /// Mide lo que ocupa la aplicación fuera del hilo de la interfaz. Hasta que termina se ve la
    /// medida anterior (HU-137).
    pub fn measure(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.measuring = Some(cx.spawn(async move |this, cx| {
            let usage = cx
                .background_executor()
                .spawn(async move { service.usage() })
                .await;
            this.update(cx, |this, cx| {
                this.usage = Some(usage);
                this.measuring = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// Permite restablecer `profile`, que es el activo (HU-135).
    pub fn with_profile(mut self, profiles: Option<ManageProfiles>, profile: &Profile) -> Self {
        self.profile = profiles.map(|profiles| (profiles, profile.clone()));
        self
    }

    fn ask(&mut self, asking: Asking, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        // Pudo cambiar de nombre en Perfiles después de entrar.
        if let Some((profiles, profile)) = &mut self.profile
            && let Ok(now) = profiles.choose(profile.id)
        {
            *profile = now;
        }
        self.asking = Some(asking);
        self.refused = None;
        self.keep_key = false;
        self.wipe_films = false;
        input::open_dialog(asking.dialog(), cx);
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        // Un borrado en curso ya no se puede cancelar.
        if self.busy {
            return;
        }
        if let Some(asking) = self.asking.take() {
            input::close_dialog(asking.dialog(), cx);
        }
        cx.notify();
    }

    fn reset_profile(&mut self, cx: &mut Context<Self>) {
        let (Some((profiles, profile)), false) = (self.profile.clone(), self.busy) else {
            return;
        };
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { profiles.reset(profile.id) })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match done {
                    Ok(()) => {
                        this.cancel(cx);
                        cx.emit(ProfileReset);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo restablecer el perfil");
                        this.refused = Some(crate::messages::RESET_PROFILE);
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Quita la clave de TMDB, anota el borrado y reinicia: los datos se borran al abrir (AD-184).
    fn wipe(&mut self, cx: &mut Context<Self>) {
        let (Some(service), false) = (self.service.clone(), self.busy) else {
            return;
        };
        self.busy = true;
        let (keep_key, films) = (self.keep_key, self.wipe_films);
        cx.spawn(async move |this, cx| {
            let key = if keep_key {
                Ok(())
            } else {
                forget_key(cx).await
            };
            let done = match key {
                Ok(()) => cx
                    .background_executor()
                    .spawn(async move { service.request_wipe(films) })
                    .await
                    .map_err(|error| {
                        tracing::warn!(%error, "no se pudo pedir el borrado");
                        crate::messages::WIPE
                    }),
                Err(error) => {
                    tracing::warn!(%error, "no se pudo quitar la clave");
                    Err(crate::messages::WIPE_KEY)
                }
            };
            this.update(cx, |this, cx| {
                match done {
                    // Sigue ocupado hasta que la ventana se cierra.
                    Ok(()) => this.restart(cx),
                    Err(error) => {
                        this.busy = false;
                        this.keep_key = error == crate::messages::WIPE_KEY;
                        this.refused = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Reinicia. Si la ventana sigue abierta un rato después, dice qué hacer.
    fn restart(&mut self, cx: &mut Context<Self>) {
        cx.restart();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RESTART_WAIT).await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.refused = Some(crate::messages::WIPE_RESTART);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Las dos formas de borrar, cada una con lo que se lleva.
    fn deletions(&self, places: &Places, cx: &mut Context<Self>) -> Div {
        let row = |name: String, detail: &'static str, action| {
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(label(name, detail))
                .child(div().flex_none().child(action))
        };
        let profile = self.profile.as_ref().map(|(_, profile)| {
            row(
                format!("Perfil «{}»", profile.name),
                "Biblioteca, colecciones, progreso, idiomas y ajustes de reproducción.",
                Self::action("storage/reset", "Restablecer perfil", cx, |this, cx| {
                    this.ask(Asking::Profile, cx)
                })
                .into_any_element(),
            )
        });
        let everything = row(
            "Toda la aplicación".into(),
            "Perfiles, addons, ajustes, archivos temporales y clave de TMDB. Requiere reiniciar.",
            Self::action("storage/wipe", "Borrar todos los datos", cx, |this, cx| {
                this.ask(Asking::Everything, cx)
            })
            .into_any_element(),
        );
        group("Borrar datos")
            .child(rows().children(profile).child(everything))
            .children(places.unwiped.as_ref().map(|left| {
                let (text, paths) = match left {
                    Unwiped::Everything => (crate::messages::WIPE_BUSY, &[][..]),
                    Unwiped::Files(paths) => (crate::messages::WIPE_LEFT, &paths[..]),
                };
                div()
                    .text_color(theme::error())
                    .child(text)
                    .children(paths.iter().map(|path| div().child(shown(path))))
            }))
    }

    fn confirmation(
        &self,
        asking: Asking,
        places: &Places,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (title, lines, button) = match asking {
            Asking::Profile => {
                let name = self.profile.as_ref().map(|(_, profile)| &*profile.name);
                (
                    format!("¿Restablecer el perfil «{}»?", name.unwrap_or_default()),
                    vec![
                        "Se borran su biblioteca, sus colecciones y su progreso. Los idiomas y los ajustes de reproducción vuelven a los predeterminados.".to_owned(),
                        "Esta acción no se puede deshacer.".into(),
                    ],
                    "Restablecer perfil",
                )
            }
            Asking::Everything => {
                let mut lines = vec![
                    "Se borran todos los perfiles, los addons, los ajustes, los archivos temporales y la clave de TMDB guardada. vttvBox se reinicia.".to_owned(),
                    "Esta acción no se puede deshacer.".into(),
                ];
                if let Some(dir) = &places.left {
                    lines.push(format!("No se borran los datos de {}.", shown(dir)));
                }
                for dir in &places.away {
                    lines.push(format!(
                        "No se borran los archivos temporales de {}: no está disponible.",
                        shown(dir)
                    ));
                }
                (
                    "¿Borrar todos los datos de vttvBox?".to_owned(),
                    lines,
                    "Borrar y reiniciar",
                )
            }
        };
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .text_color(theme::text_secondary())
            .children(lines.into_iter().map(|line| div().child(line)))
            .children((asking == Asking::Everything).then(|| {
                checkbox(
                    WIPE_FILMS,
                    WIPE,
                    "Borrar también las descargas",
                    Some(
                        "Sin marcar, las terminadas siguen ocupando espacio, pero ya no salen en «Descargas». Las guardadas en otra carpeta no se borran.",
                    ),
                    self.wipe_films,
                    cx,
                    |this: &mut Self, cx| {
                        // Con el borrado en curso ya no cambia nada.
                        if !this.busy {
                            this.wipe_films = !this.wipe_films;
                            cx.notify();
                        }
                    },
                )
                .text_color(theme::text())
            }))
            .into_any_element();
        let modal = modal(
            asking.dialog(),
            title,
            body,
            button,
            true,
            self.refused,
            move |this, cx| match asking {
                Asking::Profile => this.reset_profile(cx),
                Asking::Everything => this.wipe(cx),
            },
            Self::cancel,
            cx,
        );
        over_window(div().size_full().child(modal), window)
    }

    /// Ofrece elegir cuánto ocupan las imágenes guardadas (HU-103).
    pub fn with_images(mut self, images: Option<ImageSpace>) -> Self {
        self.image_mb = images.as_ref().map(ImageSpace::mb);
        self.images = images;
        self
    }

    fn choose_space(&mut self, mb: u32, cx: &mut Context<Self>) {
        let (Some(images), None) = (self.images.clone(), &self.resizing) else {
            return;
        };
        self.resizing = Some(cx.spawn(async move |this, cx| {
            // Bajar el tope borra archivos: fuera del hilo de la interfaz.
            let result = cx
                .background_executor()
                .spawn(async move { images.set_mb(mb) })
                .await;
            this.update(cx, |this, cx| {
                this.resizing = None;
                match result {
                    Ok(()) => {
                        this.image_mb = Some(mb);
                        this.error = None;
                        this.measure(cx);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo guardar el espacio para imágenes");
                        this.error = Some((
                            "storage/images",
                            "No se pudo guardar el límite. Inténtalo de nuevo.",
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn image_space(&self, chosen: u32, cx: &mut Context<Self>) -> Div {
        let choices = IMAGE_CHOICES_MB.map(|mb| {
            input::clickable(
                chip(format!("settings-images-{mb}"), space(mb), mb == chosen),
                Spot::new(format!("settings/images/{mb}")),
                cx,
                move |this, _, _, cx| this.choose_space(mb, cx),
            )
        });
        div()
            .self_stretch()
            .flex()
            .flex_col()
            .child(label(
                "Caché de imágenes",
                "Límite en disco, con reemplazo LRU.",
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .ml(px(-RING_ROOM))
                    .children(choices),
            )
            .children(failure(self.error, "storage/images"))
    }

    /// Hace un cambio fuera del hilo de la interfaz: toca el disco y puede borrar imágenes.
    fn change(
        &mut self,
        key: &'static str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&ManageStorage) -> Result<(), StorageError> + Send + 'static,
        message: fn(&StorageError) -> &'static str,
    ) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { change(&service) })
                .await;
            this.update(cx, |this, cx| {
                this.busy = false;
                this.error = done.err().map(|error| {
                    tracing::warn!(kind = ?std::mem::discriminant(&error), "no se cambió la carpeta");
                    (key, message(&error))
                });
                // Dejar una carpeta borra sus imágenes.
                this.measure(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Elegir".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match picked {
                    Ok(Ok(Some(mut paths))) => {
                        if let Some(dir) = paths.pop() {
                            this.change(
                                "storage/choose",
                                cx,
                                move |service| service.set_downloads(Some(&dir)),
                                crate::messages::downloads_folder,
                            );
                        }
                    }
                    Ok(Err(_)) => this.error = Some(("storage/choose", crate::messages::FOLDER)),
                    // Se canceló.
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn action(
        key: &'static str,
        text: &'static str,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        input::clickable(
            button(key, text, theme::surface_2()),
            Spot::new(key),
            cx,
            move |this, _: &ClickEvent, _, cx| act(this, cx),
        )
    }

    fn open(key: &'static str, dir: PathBuf, cx: &mut Context<Self>) -> impl IntoElement {
        Self::action(key, "Abrir carpeta", cx, move |_, cx| {
            cx.open_with_system(&dir)
        })
    }
}

/// Una parte de lo que ocupa la aplicación.
struct Part {
    name: &'static str,
    detail: String,
    color: theme::Chart,
    /// En bytes; `None` si no se pudo medir.
    size: Option<u64>,
}

/// Las partes, siempre en el mismo orden y con el mismo color. `image_mb` es el límite elegido.
fn parts(usage: &Usage, image_mb: Option<u32>) -> [Part; 5] {
    [
        Part {
            name: "Aplicación",
            detail: "Programa y reproductor.".into(),
            color: theme::Chart::Neutral,
            size: usage.app,
        },
        Part {
            name: "Imágenes",
            detail: image_mb.map_or_else(
                || "Carátulas y fondos.".into(),
                |mb| format!("Carátulas y fondos. Límite: {}.", space(mb)),
            ),
            color: theme::Chart::Blue,
            size: usage.images,
        },
        Part {
            name: "Vídeo temporal",
            detail: "Se borra al terminar la reproducción.".into(),
            color: theme::Chart::Orange,
            size: usage.video,
        },
        Part {
            name: "Descargas",
            detail: "Películas y series. No incluye las guardadas en otra carpeta.".into(),
            color: theme::Chart::Violet,
            size: usage.films,
        },
        Part {
            name: "Datos",
            detail: usage.contents.map_or_else(
                || "Perfiles, biblioteca, progreso y addons.".into(),
                contents,
            ),
            color: theme::Chart::Teal,
            size: usage.data,
        },
    ]
}

/// Qué hay en los datos.
fn contents(saved: Contents) -> String {
    let count = |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    format!(
        "{} y {}. Biblioteca y progreso: {} y {}.",
        count(saved.profiles, "perfil", "perfiles"),
        count(saved.addons, "addon", "addons"),
        count(saved.movies, "película", "películas"),
        count(saved.series, "serie", "series"),
    )
}

/// Un límite de los que se ofrecen.
fn space(mb: u32) -> String {
    match mb {
        1024.. => format!("{} GB", mb / 1024),
        _ => format!("{mb} MB"),
    }
}

/// Un peso con la unidad que le toca, contada de 1024 en 1024 como los límites.
fn weight(bytes: u64) -> String {
    let kb = bytes as f64 / 1024.;
    let mb = kb / 1024.;
    // Los cortes van tras el redondeo: ninguno se escribe «1024».
    if kb < 1023.5 {
        format!("{} KB", kb.ceil())
    } else if mb < 1023.95 {
        format!("{mb:.1} MB").replace('.', ",")
    } else if mb < 1023.95 * 1024. {
        format!("{:.1} GB", mb / 1024.).replace('.', ",")
    } else {
        format!("{:.1} TB", mb / 1024. / 1024.).replace('.', ",")
    }
}

/// Qué parte de `total` es `part`.
fn share(part: u64, total: u64) -> String {
    let percent = part as f64 / total.max(1) as f64 * 100.;
    if part > 0 && percent < 0.01 {
        "menos del 0,01 %".into()
    } else if percent < 1. {
        format!("{percent:.2} %").replace('.', ",")
    } else {
        format!("{percent:.1} %").replace('.', ",")
    }
}

/// Una barra dividida en partes con su color. Vacía, guarda su sitio.
fn split_bar(parts: impl IntoIterator<Item = (Rgba, u64)>) -> Div {
    let parts: Vec<_> = (parts.into_iter()).filter(|(_, size)| *size > 0).collect();
    let total: u64 = parts.iter().map(|(_, size)| size).sum();
    let last = parts.len().saturating_sub(1);
    div()
        .flex()
        .gap(px(2.))
        .h(rems(0.5))
        .mb_2()
        .when(parts.is_empty(), |bar| {
            bar.rounded_full().bg(theme::surface_2())
        })
        .children(parts.into_iter().enumerate().map(|(i, (color, size))| {
            div()
                .h_full()
                .w(relative(size as f32 / total as f32))
                // Lo muy pequeño también se ve; el peso exacto está escrito.
                .min_w(px(4.))
                .bg(color)
                .when(i == 0, |part| part.rounded_l_full())
                .when(i == last, |part| part.rounded_r_full())
        }))
}

/// La muestra de color que une un nombre con su parte de la barra.
fn swatch(color: Rgba) -> Div {
    div()
        .flex_none()
        .size(rems(0.625))
        .rounded(rems(0.1875))
        .bg(color)
}

/// Un disco: lo que ocupan los demás, lo que ocupa la aplicación y lo libre. `None` hasta la
/// primera medida.
fn disk_row(disk: Option<&Disk>) -> Stateful<Div> {
    let name = disk.map_or_else(|| "Disco".to_owned(), |disk| format!("Disco {}", disk.name));
    let space = disk.and_then(|disk| Some((disk.ours, disk.space?)));
    let size = match (disk, space) {
        (None, _) => "Calculando…".into(),
        (_, None) => "No disponible".into(),
        (_, Some((_, (total, _)))) => weight(total),
    };
    let parts = space.map(|(ours, (total, free))| {
        let others = total.saturating_sub(free).saturating_sub(ours);
        [
            ("Otros archivos", theme::progress_track(), others, None),
            ("vttvBox", theme::ivory(), ours, Some(share(ours, total))),
            ("Libre", theme::hover(), free, None),
        ]
    });
    let legend: Vec<_> = (parts.iter().flatten())
        .map(|(name, color, size, share)| {
            let size = weight(*size);
            let text = match share {
                Some(share) => format!("{name}: {size} ({share})"),
                None => format!("{name}: {size}"),
            };
            (*color, text)
        })
        .collect();
    let spoken: Vec<_> = legend.iter().map(|(_, text)| text.as_str()).collect();
    let bar = split_bar((parts.iter().flatten()).map(|(_, color, size, _)| (*color, *size)));
    div()
        .id(SharedString::from(format!("storage-{name}")))
        .role(Role::ListItem)
        .aria_label(format!("{name}, {size}. {}", spoken.join(". ")))
        .flex()
        .flex_col()
        .pb_3()
        .child(
            div()
                .flex()
                .justify_between()
                .gap_4()
                .py_2()
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(div().flex_none().child(size)),
        )
        .child(bar)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1()
                .min_h(rems(1.25))
                .text_sm()
                .text_color(theme::text_secondary())
                .children(legend.into_iter().map(|(color, text)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(swatch(color))
                        .child(text)
                })),
        )
}

/// Los discos con lo que ocupa en ellos la aplicación y, debajo, en qué se reparte (HU-137).
fn disk_usage(usage: Option<&Usage>, image_mb: Option<u32>) -> Div {
    let unknown = Usage::default();
    let parts = parts(usage.unwrap_or(&unknown), image_mb);
    let total: u64 = parts.iter().filter_map(|part| part.size).sum();
    let partial = usage.is_some() && parts.iter().any(|part| part.size.is_none());
    let title = if partial {
        "Total parcial de vttvBox"
    } else {
        "Total de vttvBox"
    };
    let sum = match usage {
        None => "Calculando…".to_owned(),
        Some(_) if total == 0 && partial => "No disponible".into(),
        Some(_) => weight(total),
    };
    let bar = split_bar((parts.iter()).filter_map(|part| Some((part.color.fill(), part.size?))));
    let disks: Vec<_> = match usage {
        None => vec![disk_row(None)],
        Some(usage) => usage
            .disks
            .iter()
            .map(|disk| disk_row(Some(disk)))
            .collect(),
    };
    let measured = usage.is_some();
    let list = parts.into_iter().map(|part| {
        let size = match part.size {
            Some(size) => weight(size),
            None if measured => "No disponible".into(),
            None => String::new(),
        };
        div()
            .id(part.name)
            // Con `Label` Windows no expone el nombre.
            .role(Role::ListItem)
            .aria_label(format!("{}: {size}. {}", part.name, part.detail))
            .flex()
            .items_start()
            .gap_3()
            .child(swatch(part.color.fill()).mt(rems(1.)))
            .child(label(part.name, part.detail))
            .child(div().flex_none().py_2().child(size))
    });
    group("Espacio en disco").child(
        rows()
            .id("storage-usage")
            .role(Role::List)
            .aria_label("Espacio en disco")
            .children(disks)
            .child(
                div()
                    .id("storage-total")
                    .role(Role::ListItem)
                    .aria_label(format!("{title}: {sum}"))
                    .flex()
                    .justify_between()
                    .py_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(sum),
            )
            .child(bar)
            .children(list),
    )
}

/// Quita la clave de TMDB del almacén del sistema, si hay alguna.
async fn forget_key(cx: &mut gpui::AsyncApp) -> gpui::Result<()> {
    let key = crate::compose::CREDENTIAL;
    if cx.update(|cx| cx.read_credentials(key)).await?.is_some() {
        cx.update(|cx| cx.delete_credentials(key)).await?;
    }
    Ok(())
}

/// La ruta como texto que se puede partir en varias líneas entre carpetas.
fn shown(path: &Path) -> String {
    let mut text = path.display().to_string();
    for separator in ['/', '\\'] {
        text = text.replace(separator, &format!("{separator}\u{200b}"));
    }
    text
}

/// El fallo, junto al control que lo causó: al final de la sección no se vería sin bajar.
fn failure(error: Option<(&'static str, &'static str)>, key: &str) -> Option<Div> {
    error
        .filter(|(at, _)| *at == key)
        .map(|(_, text)| div().text_color(theme::error()).child(text))
}

fn actions() -> Div {
    div().flex().flex_wrap().gap_2()
}

impl Render for StoragePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(places) = self.service.as_ref().map(ManageStorage::places) else {
            return div().child(note("No se pudieron abrir los datos."));
        };
        let portable = if let Some(stalled) = places.stalled {
            crate::messages::stalled(stalled)
        } else if places.portable_next == places.portable {
            "Datos en la carpeta de la aplicación. La clave de TMDB permanece en este equipo. Las películas descargadas no se transfieren."
        } else if places.portable_next {
            "Al reiniciar, los datos se copian a la carpeta de la aplicación. Las películas descargadas no se transfieren."
        } else {
            "Al reiniciar, los datos se copian a la carpeta de este equipo. Las películas descargadas no se transfieren."
        };
        let deletions = self.deletions(&places, cx);
        let confirmation =
            (self.asking).map(|asking| self.confirmation(asking, &places, window, cx));
        let data = group("Datos")
            .child(rows().child(label(
                "Perfiles, biblioteca, progreso y addons",
                shown(&places.data),
            )))
            .child(actions().child(Self::open("storage/open-data", places.data.clone(), cx)))
            .child(switch(
                "storage/portable",
                "Modo portable",
                label("Modo portable", portable),
                places.portable_next,
                cx,
                |this: &mut Self, on, cx| {
                    if !this.busy {
                        this.change(
                            "storage/portable",
                            cx,
                            move |service| service.set_portable(on),
                            crate::messages::portable,
                        );
                    }
                },
            ))
            .children(failure(self.error, "storage/portable"))
            .children(places.left.map(|dir| {
                div()
                    .self_stretch()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_2()
                    .child(rows().child(label(
                        if places.portable {
                            "Datos en este equipo"
                        } else {
                            "Datos en la carpeta de la aplicación"
                        },
                        if places.portable {
                            format!("{}. Sin uso en modo portable.", shown(&dir))
                        } else {
                            format!("{}. Solo se usan en modo portable.", shown(&dir))
                        },
                    )))
                    .child(Self::open("storage/open-left", dir, cx))
            }));
        let detail = match (&places.downloads_chosen, places.downloads_changed) {
            (Some(dir), true) => format!("Al reiniciar: {}", shown(dir)),
            (None, true) => "Al reiniciar: carpeta predeterminada".into(),
            (Some(dir), false) if places.downloads_missing => format!(
                "{}. Ruta provisional: {} no está disponible.",
                shown(&places.downloads),
                shown(dir)
            ),
            _ => shown(&places.downloads),
        };
        let downloads = group("Archivos temporales")
            .child(rows().child(label("Imágenes y vídeo temporal", detail)))
            .children(failure(self.error, "storage/choose"))
            .child(
                actions()
                    .child(Self::action(
                        "storage/choose",
                        "Elegir carpeta",
                        cx,
                        Self::pick,
                    ))
                    .when(places.downloads_chosen.is_some(), |row| {
                        row.child(Self::action(
                            "storage/default",
                            "Usar la predeterminada",
                            cx,
                            |this, cx| {
                                if !this.busy {
                                    this.change(
                                        "storage/choose",
                                        cx,
                                        |service| service.set_downloads(None),
                                        crate::messages::downloads_folder,
                                    );
                                }
                            },
                        ))
                    })
                    .child(Self::open("storage/open-downloads", places.downloads, cx)),
            )
            .children(self.image_mb.map(|mb| self.image_space(mb, cx)));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_6()
            .child(disk_usage(self.usage.as_ref(), self.image_mb))
            .child(data)
            .child(downloads)
            .child(deletions)
            .children(confirmation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{ImageCache, ManageSettings, Places, StoragePlaces};
    use gpui::TestAppContext;
    use std::sync::{Arc, Mutex};

    /// Carpetas inventadas. No se puede escribir en `solo-lectura`.
    struct Fake(Mutex<Places>);

    impl StoragePlaces for Fake {
        fn places(&self) -> Places {
            self.0.lock().unwrap().clone()
        }
        fn usage(&self) -> Usage {
            Usage {
                images: Some(5 << 20),
                ..Usage::default()
            }
        }
        fn set_portable(&self, on: bool) -> Result<(), StorageError> {
            self.0.lock().unwrap().portable_next = on;
            Ok(())
        }
        fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError> {
            if dir == Some(Path::new("solo-lectura")) {
                return Err(StorageError::NotWritable);
            }
            let mut places = self.0.lock().unwrap();
            places.downloads_chosen = dir.map(Path::to_path_buf);
            places.downloads_changed = dir.is_some();
            Ok(())
        }
        fn request_wipe(&self, films: bool) -> Result<(), StorageError> {
            let mut places = self.0.lock().unwrap();
            // La primera falla, como con el disco lleno.
            match places.unwiped.take() {
                Some(_) => Err(StorageError::NotWritable),
                None => {
                    places.data = format!("borrado pedido: {films}").into();
                    Ok(())
                }
            }
        }
    }

    struct NoImages;

    impl ImageCache for NoImages {
        fn get(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn put(&self, _: &str, _: &[u8]) {}
        fn set_limit(&self, _: u64) {}
    }

    struct Host(gpui::Entity<StoragePanel>);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input::root(div().size_full().child(self.0.clone()), cx)
        }
    }

    #[gpui::test]
    fn the_keyboard_switches_portable_mode_and_the_downloads_folder(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let fake = Arc::new(Fake(Mutex::new(Places {
            data: "datos".into(),
            downloads: "datos".into(),
            ..Places::default()
        })));
        let store = infra_store::SqliteStore::open(Path::new(":memory:")).unwrap();
        let settings = ManageSettings::new(Arc::new(store));
        let images = ImageSpace::new(Arc::new(NoImages), settings);
        let service = ManageStorage::new(fake.clone(), images);
        let (host, cx) =
            cx.add_window_view(|_, cx| Host(cx.new(|_| StoragePanel::new(Some(service)))));
        let press = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| input::focus_for_test(key, window, cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        };
        press("storage/portable", cx);
        assert!(fake.places().portable_next);
        press("storage/portable", cx);
        assert!(!fake.places().portable_next);

        let painted = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| input::is_painted_for_test(key, cx))
        };
        assert!(!painted("storage/default", cx));
        press("storage/choose", cx);
        cx.simulate_path_prompt_response(|_| Some(vec!["solo-lectura".into()]));
        cx.run_until_parked();
        let error = |cx: &gpui::VisualTestContext| host.read_with(cx, |h, cx| h.0.read(cx).error);
        assert!(error(cx).is_some());
        assert_eq!(fake.places().downloads_chosen, None);

        press("storage/choose", cx);
        cx.simulate_path_prompt_response(|_| Some(vec!["disco".into()]));
        cx.run_until_parked();
        assert_eq!(error(cx), None);
        assert_eq!(fake.places().downloads_chosen, Some("disco".into()));
        press("storage/default", cx);
        assert_eq!(fake.places().downloads_chosen, None);
    }

    /// CA-135.3, CA-135.4, CA-136.4 y CA-136.8 con el teclado.
    #[gpui::test]
    fn deleting_asks_first_and_cancelling_changes_nothing(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let store = Arc::new(infra_store::SqliteStore::open(Path::new(":memory:")).unwrap());
        let profiles = ManageProfiles::new(store.clone());
        let ana = profiles.create("Ana").unwrap();
        let chosen = domain::Preferences {
            subtitles: Some(domain::Language::SUBTITLE_CHOICES[0]),
            ..Default::default()
        };
        profiles.set_preferences(ana.id, chosen.clone()).unwrap();
        let fake = Arc::new(Fake(Mutex::new(Places {
            unwiped: Some(application::Unwiped::Everything),
            ..Places::default()
        })));
        let images = ImageSpace::new(Arc::new(NoImages), ManageSettings::new(store));
        let service = ManageStorage::new(fake.clone(), images);
        let (host, cx) = cx.add_window_view(|_, cx| {
            Host(cx.new(|_| {
                StoragePanel::new(Some(service)).with_profile(Some(profiles.clone()), &ana)
            }))
        });
        let resets = Arc::new(Mutex::new(0));
        let seen = resets.clone();
        let panel = host.read_with(cx, |host, _| host.0.clone());
        cx.update(|_, cx| {
            cx.subscribe(&panel, move |_, _: &ProfileReset, _| {
                *seen.lock().unwrap() += 1;
            })
            .detach();
        });
        let preferences = || profiles.choose(ana.id).unwrap().preferences;
        let press = |key: &str, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| input::focus_for_test(key, window, cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        };
        for (trigger, leave) in [
            ("storage/reset", "enter"),
            ("storage/reset", "escape"),
            ("storage/wipe", "enter"),
            ("storage/wipe", "escape"),
        ] {
            press(trigger, cx);
            cx.update(|window, cx| {
                assert!(input::is_focused("collection-dialog/cancel", window, cx))
            });
            cx.simulate_keystrokes(leave);
            cx.run_until_parked();
            cx.update(|window, cx| {
                assert_eq!(input::top_dialog(cx), None);
                assert!(input::is_focused(trigger, window, cx));
            });
        }
        assert_eq!(preferences(), chosen);
        assert_eq!(fake.places().data, PathBuf::new());

        press("storage/reset", cx);
        press("collection-dialog/submit", cx);
        assert_eq!(preferences(), domain::Preferences::default());
        assert_eq!(*resets.lock().unwrap(), 1);

        // CA-136.9: la casilla empieza sin marcar cada vez.
        press("storage/wipe", cx);
        press(WIPE_FILMS, cx);
        assert!(panel.read_with(cx, |panel, _| panel.wipe_films));
        press("collection-dialog/cancel", cx);
        press("storage/wipe", cx);
        assert!(!panel.read_with(cx, |panel, _| panel.wipe_films));
        press(WIPE_FILMS, cx);
        // Si no se puede pedir, el diálogo sigue y lo dice; al repetir, reinicia.
        press("collection-dialog/submit", cx);
        let refused = |cx: &gpui::VisualTestContext| panel.read_with(cx, |panel, _| panel.refused);
        assert_eq!(refused(cx), Some(crate::messages::WIPE));
        press("collection-dialog/submit", cx);
        assert_eq!(fake.places().data, PathBuf::from("borrado pedido: true"));
        assert!(panel.read_with(cx, |panel, _| panel.busy));
        // Si la ventana no se cierra, el diálogo no se queda bloqueado.
        cx.executor().advance_clock(RESTART_WAIT);
        cx.run_until_parked();
        assert_eq!(refused(cx), Some(crate::messages::WIPE_RESTART));
        assert!(!panel.read_with(cx, |panel, _| panel.busy));
    }

    #[test]
    fn weights_and_counts_read_as_text() {
        for (bytes, text) in [
            (0, "0 KB"),
            (1, "1 KB"),
            (111_445, "109 KB"),
            ((1 << 20) - 1, "1,0 MB"),
            (133_665_792, "127,5 MB"),
            ((1 << 30) - 1, "1,0 GB"),
            (3 << 30, "3,0 GB"),
            ((1 << 40) - 1, "1,0 TB"),
        ] {
            assert_eq!(weight(bytes), text);
        }
        for (part, text) in [
            (0, "0,00 %"),
            (1, "menos del 0,01 %"),
            (4_000, "0,40 %"),
            (125_000, "12,5 %"),
        ] {
            assert_eq!(share(part, 1_000_000), text);
        }
        let saved = Contents {
            profiles: 1,
            addons: 0,
            movies: 14,
            series: 1,
        };
        assert_eq!(
            contents(saved),
            "1 perfil y 0 addons. Biblioteca y progreso: 14 películas y 1 serie."
        );
    }

    #[gpui::test]
    fn the_image_space_is_chosen_with_the_keyboard_and_remembered(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let store = infra_store::SqliteStore::open(Path::new(":memory:")).unwrap();
        let settings = ManageSettings::new(Arc::new(store));
        let images = ImageSpace::new(Arc::new(NoImages), settings.clone());
        let fake = Arc::new(Fake(Mutex::new(Places::default())));
        let service = ManageStorage::new(fake, images.clone());
        let saved = images.clone();
        let (host, cx) = cx.add_window_view(|_, cx| {
            Host(cx.new(|_| StoragePanel::new(Some(service)).with_images(Some(images))))
        });
        let chosen =
            |cx: &gpui::VisualTestContext| host.read_with(cx, |h, cx| h.0.read(cx).image_mb);
        assert_eq!(chosen(cx), Some(512));
        cx.update(|window, cx| input::focus_for_test("settings/images/1024", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(chosen(cx), Some(1024));
        assert_eq!(settings.image_mb(), Ok(Some(1024)));
        // CA-137.2: cambiar el límite mide otra vez.
        let usage = host.read_with(cx, |h, cx| h.0.read(cx).usage.clone());
        assert_eq!(usage.and_then(|usage| usage.images), Some(5 << 20));
        cx.update(|window, cx| assert!(input::is_focused("settings/images/1024", window, cx)));
        // Al reabrir se lee lo elegido.
        let reopened = StoragePanel::new(None).with_images(Some(saved));
        assert_eq!(reopened.image_mb, Some(1024));
    }
}
