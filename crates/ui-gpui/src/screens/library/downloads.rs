//! Pestaña «Descargas»: el avance de cada una y sus botones (CA-134.5), y las terminadas, que se
//! ven sin internet (HU-135) o mientras se descargan (HU-136).

use super::{ActiveLibrary, CatalogView, Library, Tab, openable};
use crate::input::{self, Spot};
use crate::movie_view::download::{Downloads, why_not};
use crate::screens::sources::video_size;
use crate::theme;
use crate::widgets::button::{button, icon_button};
use crate::widgets::collection_name::modal;
use crate::widgets::continue_row::progress_text;
use crate::widgets::icon;
use application::{Download, DownloadState, DownloadStatus};
use domain::{Title, TitleKind};
use gpui::{
    AnyElement, AnyWindowHandle, App, Context, Div, FontWeight, Image, SharedString, Window,
    accesskit::Role, div, prelude::*, px, relative, rems,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

/// Diálogo que confirma una cancelación o un borrado.
pub(in crate::screens) const DISCARD: &str = "download-discard";
/// Diálogo que avisa antes de ver una película que se está descargando.
pub(in crate::screens) const WATCH: &str = "download-watch";
/// Cada cuánto se actualiza el avance.
const REFRESH: Duration = Duration::from_secs(1);

/// Lo que la pestaña recuerda.
#[derive(Default)]
pub(super) struct DownloadsTab {
    /// Hay una tarea que la repinta.
    ticking: bool,
    discard: Option<Discard>,
    error: Option<String>,
    /// La que se va a ver sin terminar: su id, su nombre y la ventana del reproductor.
    watch: Option<(i64, String, AnyWindowHandle)>,
    /// Por qué no se hizo lo último que se pidió en la lista.
    notice: Option<String>,
    /// Las terminadas cuyo archivo ya no está.
    missing: HashSet<i64>,
    /// Dónde dejó cada película el perfil, por su id de TMDB: posición y duración.
    resumes: HashMap<u64, (f64, Option<f64>)>,
    posters: HashMap<i64, Option<Arc<Image>>>,
}

/// La que se va a cancelar o borrar.
struct Discard {
    id: i64,
    name: String,
    /// Lo que ocupa, si está terminada.
    frees: Option<u64>,
}

impl Library {
    pub(super) fn render_downloads(&mut self, cx: &mut Context<CatalogView>) -> Div {
        self.tick(cx);
        let Some(downloads) = Downloads::get(cx) else {
            return div()
                .text_color(theme::error())
                .child("No se pudieron leer las descargas. Reinicia vttvBox.");
        };
        let list = downloads.list();
        if list.is_empty() {
            return div()
                .debug_selector(|| "downloads-empty".into())
                .text_color(theme::text_secondary())
                .child(
                    "Aún no hay descargas. Añádelas con el botón de descarga de cada película.",
                );
        }
        for status in &list {
            self.load_cover(&status.download, cx);
        }
        let total = total_text(&list, &self.downloads.missing);
        let rows: Vec<_> = (list.iter().enumerate())
            .map(|(index, status)| self.download_row(status, index, cx))
            .collect();
        let list = div()
            .id("downloads-list")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .children(rows);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .children(total.map(|total| {
                div()
                    .debug_selector(|| "downloads-total".into())
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(total)
            }))
            .children((self.downloads.notice.clone()).map(|notice| {
                div()
                    .debug_selector(|| "downloads-notice".into())
                    .text_color(theme::error())
                    .child(notice)
            }))
            .child(list)
    }

    /// Deja «Descargas» como la pestaña que se ve al abrir la biblioteca.
    pub(in crate::screens) fn show_downloads(&mut self) {
        self.tab = Tab::Downloads;
    }

    /// Dice en la lista por qué no se hizo algo.
    pub(in crate::screens) fn download_failed(&mut self, why: String) {
        self.downloads.notice = Some(why);
    }

    /// El título de una terminada o en curso y su póster, si ya cargó.
    pub(in crate::screens) fn downloaded(
        &self,
        id: i64,
        cx: &App,
    ) -> Option<(Title, Option<Arc<Image>>)> {
        let list = Downloads::get(cx)?.list();
        let film = (list.into_iter().map(|of| of.download)).find(|of| of.id == id)?;
        let title = Title {
            year: film.year,
            ..openable(&film.title)
        };
        Some((title, self.downloads.posters.get(&id).cloned().flatten()))
    }

    /// Pide una vez el póster: el guardado con la película o, si no lo tiene, el del catálogo.
    fn load_cover(&mut self, download: &Download, cx: &mut Context<CatalogView>) {
        let id = download.id;
        if self.downloads.posters.contains_key(&id) {
            return;
        }
        self.downloads.posters.insert(id, None);
        let (downloads, url) = (Downloads::get(cx), download.title.poster.clone());
        let catalog = ActiveLibrary::session(cx).and_then(|session| session.catalog.clone());
        cx.spawn(async move |this, cx| {
            let read = move || {
                (downloads.and_then(|downloads| downloads.poster(id)))
                    .or_else(|| catalog?.poster(&url?).ok())
            };
            let bytes = cx.background_executor().spawn(async move { read() }).await;
            if let Some(bytes) = bytes {
                this.update(cx, |view, cx| {
                    let image = Arc::new(crate::widgets::picture(bytes));
                    view.library.downloads.posters.insert(id, Some(image));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Mira qué archivos faltan y dónde se quedó cada una, y repinta, mientras se vea la pestaña.
    fn tick(&mut self, cx: &mut Context<CatalogView>) {
        if std::mem::replace(&mut self.downloads.ticking, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                let needed = this.update(cx, |view, cx| {
                    let seen = view.library.tab == Tab::Downloads && view.shows_library();
                    let needed = Downloads::get(cx).filter(|_| seen);
                    view.library.downloads.ticking = needed.is_some();
                    needed.map(|downloads| (downloads, view.library.progress()))
                });
                let Ok(Some((downloads, progress))) = needed else {
                    return;
                };
                let look = move || {
                    let missing = downloads.missing().into_iter().collect();
                    let mut resumes = HashMap::new();
                    let Some((service, profile)) = progress else {
                        return (missing, resumes);
                    };
                    for status in downloads.list() {
                        let id = status.download.title.id;
                        let saved = service.for_title(profile, TitleKind::Movie, id);
                        let entry = saved.ok().and_then(|entries| entries.into_iter().next());
                        if let Some(entry) = entry.filter(|entry| !entry.is_watched()) {
                            resumes.insert(id, (entry.position_secs, entry.duration_secs));
                        }
                    }
                    (missing, resumes)
                };
                let found = cx.background_executor().spawn(async move { look() }).await;
                this.update(cx, |view, cx| {
                    let tab = &mut view.library.downloads;
                    (tab.missing, tab.resumes) = found;
                    cx.notify();
                })
                .ok();
                cx.background_executor().timer(REFRESH).await;
            }
        })
        .detach();
    }

    fn download_row(
        &self,
        status: &DownloadStatus,
        index: usize,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let download = &status.download;
        let id = download.id;
        let name = match download.year {
            Some(year) => format!("{} ({year})", download.title.name),
            None => download.title.name.clone(),
        };
        let done = download.state == DownloadState::Done;
        let missing = done && self.downloads.missing.contains(&id);
        let ready = done && !missing;
        let failed = missing || matches!(download.state, DownloadState::Failed(_));
        let mut text = if missing {
            "El archivo ya no está en el disco.".to_owned()
        } else {
            status_text(status)
        };
        let playable = ready && download.folder.is_none();
        if let Some(&(at, total)) =
            (self.downloads.resumes.get(&download.title.id)).filter(|_| playable)
        {
            text = format!("{text} · {}", progress_text(at, total));
        }
        let running = !matches!(
            download.state,
            DownloadState::Done | DownloadState::Removing
        );
        let bar = download.size.filter(|_| running).map(|size| {
            let part = download.received as f64 / size.max(1) as f64;
            div()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(theme::progress_track())
                .child(
                    div()
                        .w(relative(part.clamp(0., 1.) as f32))
                        .h_full()
                        .rounded_full()
                        .bg(theme::ivory()),
                )
        });
        let info = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_clamp(1)
                    .child(name.clone()),
            )
            .child(
                div()
                    .debug_selector(move || format!("download-status-{index}"))
                    .text_sm()
                    .text_color(if failed {
                        theme::error()
                    } else {
                        theme::text_secondary()
                    })
                    .child(text),
            )
            .children(bar);
        let key = format!("library/downloads/{id}");
        let toggle = match download.state {
            DownloadState::Active | DownloadState::Waiting => Some((icon::PAUSE, "Pausar")),
            DownloadState::Paused(_) => Some((icon::DOWNLOAD, "Reanudar")),
            DownloadState::Failed(_) => Some((icon::ROTATE_CW, "Reintentar")),
            DownloadState::Removing | DownloadState::Done => None,
        };
        let toggle = toggle.map(|(glyph, action)| {
            input::clickable(
                icon_button(
                    // Con la acción: si no, la ayuda abierta seguiría diciendo la anterior.
                    SharedString::from(format!("download-{action}-{index}")),
                    glyph,
                    format!("{action} {name}"),
                    Some(&format!("{key}/toggle")),
                    theme::text(),
                ),
                Spot::new(format!("{key}/toggle")).in_list(&self.scroll, index),
                cx,
                move |view, _, _, cx| view.library.toggle_download(id, cx),
            )
        });
        let open = ready.then(|| {
            input::clickable(
                button(
                    ("download-open", index),
                    "Abrir carpeta",
                    theme::surface_2(),
                )
                .role(Role::Button)
                .aria_label(format!("Abrir la carpeta de {name}")),
                Spot::new(format!("{key}/open")).in_list(&self.scroll, index),
                cx,
                move |_, _, _, cx| {
                    let file = Downloads::get(cx).and_then(|downloads| downloads.file(id));
                    if let Some(folder) = file.as_deref().and_then(|file| file.parent()) {
                        cx.open_with_system(folder);
                    }
                },
            )
        });
        // Aquí no se borra ningún vídeo: no hace falta confirmar.
        let forget = (done && !playable).then(|| {
            input::clickable(
                button(
                    ("download-forget", index),
                    "Quitar de la lista",
                    theme::surface_2(),
                )
                .role(Role::Button)
                .aria_label(format!("Quitar {name} de la lista")),
                Spot::new(format!("{key}/forget")).in_list(&self.scroll, index),
                cx,
                move |view, _, _, cx| view.library.forget_download(id, cx),
            )
        });
        let frees = playable.then(|| download.size.unwrap_or(0));
        let discard = (running || playable).then(|| {
            let name = name.clone();
            let action = if playable { "Borrar" } else { "Cancelar" };
            input::clickable(
                icon_button(
                    ("download-cancel", index),
                    icon::TRASH,
                    format!("{action} la descarga de {name}"),
                    Some(&format!("{key}/cancel")),
                    theme::text(),
                ),
                Spot::new(format!("{key}/cancel")).in_list(&self.scroll, index),
                cx,
                move |view, _, _, cx| {
                    let tab = &mut view.library.downloads;
                    let name = name.clone();
                    (tab.discard, tab.error) = (Some(Discard { id, name, frees }), None);
                    input::open_dialog(DISCARD, cx);
                    cx.notify();
                },
            )
        });
        let poster = self.downloads.posters.get(&id).and_then(Option::as_ref);
        let card = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_3()
            .p_2()
            .rounded_md()
            .child(Self::framed(poster).w(rems(3.)).h(rems(4.5)))
            .child(info);
        let early = download.state == DownloadState::Active && !status.checking;
        let play = (playable || early).then(|| {
            let film = name.clone();
            input::clickable(
                icon_button(
                    ("download-play", index),
                    icon::PLAY,
                    format!("Reproducir {name}"),
                    Some(&play_key(id)),
                    theme::text(),
                ),
                Spot::new(play_key(id)).in_list(&self.scroll, index),
                cx,
                move |view, _, window, cx| {
                    if !early {
                        return view.play_download(id, window, cx);
                    }
                    let window = window.window_handle();
                    view.library.downloads.watch = Some((id, film.clone(), window));
                    input::open_dialog(WATCH, cx);
                    cx.notify();
                },
            )
        });
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_3()
            .pr_3()
            .rounded_md()
            .bg(theme::surface_color())
            .border_1()
            .border_color(theme::border())
            .child(card)
            .children(play)
            .children(toggle)
            .children(open)
            .children(forget)
            .children(discard)
    }

    /// Quita una terminada de la lista sin borrar su vídeo.
    fn forget_download(&mut self, id: i64, cx: &mut Context<CatalogView>) {
        let Some(downloads) = Downloads::get(cx) else {
            return;
        };
        self.downloads.notice = downloads.forget(id).err().map(|error| {
            tracing::warn!(%error, "no se pudo quitar una descarga de la lista");
            "No se pudo quitar de la lista. Inténtalo de nuevo.".to_owned()
        });
        cx.notify();
    }

    /// Pausa la que corre o espera, y devuelve a la cola las demás.
    fn toggle_download(&mut self, id: i64, cx: &mut Context<CatalogView>) {
        let Some(downloads) = Downloads::get(cx) else {
            return;
        };
        let runs = |of: &DownloadStatus| {
            let state = &of.download.state;
            of.download.id == id && matches!(state, DownloadState::Active | DownloadState::Waiting)
        };
        if downloads.list().iter().any(runs) {
            downloads.pause(id);
        } else if let Err(error) = downloads.resume(id) {
            tracing::warn!(%error, "no se pudo reanudar una descarga");
        }
        cx.notify();
    }

    /// Cierra la confirmación sin cancelar la descarga.
    pub(in crate::screens) fn keep_download(&mut self, cx: &mut Context<CatalogView>) {
        self.downloads.discard = None;
        input::close_dialog(DISCARD, cx);
        cx.notify();
    }

    /// Cierra el aviso sin reproducir.
    pub(in crate::screens) fn leave_watch(&mut self, cx: &mut Context<CatalogView>) {
        self.downloads.watch = None;
        input::close_dialog(WATCH, cx);
        cx.notify();
    }

    /// Avisa de lo que cuesta ver una película mientras se descarga (CA-136.1).
    pub(super) fn watch_dialog(&self, cx: &mut Context<CatalogView>) -> Option<AnyElement> {
        let (id, name, window) = self.downloads.watch.as_ref()?;
        let (id, window) = (*id, *window);
        Some(modal(
            WATCH,
            format!("¿Ver «{name}» mientras se descarga?"),
            div()
                .text_color(theme::text_secondary())
                .child("La descarga puede tardar más y el vídeo puede tener pausas o cortes.")
                .into_any_element(),
            "Reproducir",
            false,
            None,
            move |view: &mut CatalogView, cx| {
                view.library.leave_watch(cx);
                let view = cx.entity();
                cx.defer(move |cx| {
                    let play = |_, window: &mut Window, cx: &mut App| {
                        view.update(cx, |view, cx| view.play_download(id, window, cx));
                    };
                    window.update(cx, play).ok();
                });
            },
            |view, cx| view.library.leave_watch(cx),
            cx,
        ))
    }

    fn discard_download(&mut self, cx: &mut Context<CatalogView>) {
        let (Some(chosen), Some(downloads)) = (&self.downloads.discard, Downloads::get(cx)) else {
            return;
        };
        let removed = match chosen.frees {
            Some(_) => downloads.delete(chosen.id),
            None => downloads.cancel(chosen.id),
        };
        match removed {
            Ok(()) => self.keep_download(cx),
            Err(error) => {
                tracing::warn!(%error, "no se pudo borrar una descarga");
                self.downloads.error = Some("No se pudo borrar. Inténtalo de nuevo.".into());
                cx.notify();
            }
        }
    }

    pub(super) fn discard_dialog(&self, cx: &mut Context<CatalogView>) -> Option<AnyElement> {
        let Discard { name, frees, .. } = self.downloads.discard.as_ref()?;
        let text = match frees {
            Some(size) => format!(
                "Libera {}. Tu progreso y tus listas no cambian.",
                video_size(*size)
            ),
            None => "Se detiene y se borra lo recibido.".to_owned(),
        };
        Some(modal(
            DISCARD,
            format!("¿Borrar la descarga de «{name}»?"),
            div()
                .text_color(theme::text_secondary())
                .child(text)
                .into_any_element(),
            if frees.is_some() {
                "Borrar descarga"
            } else {
                "Borrar"
            },
            true,
            self.downloads.error.as_deref(),
            |view: &mut CatalogView, cx| view.library.discard_download(cx),
            |view, cx| view.library.keep_download(cx),
            cx,
        ))
    }
}

/// El botón de reproducir de una descarga.
pub(in crate::screens) fn play_key(id: i64) -> String {
    format!("library/downloads/{id}/play")
}

/// Cuántas películas hay en la aplicación y cuánto ocupan (CA-135.1).
fn total_text(list: &[DownloadStatus], missing: &HashSet<i64>) -> Option<String> {
    let sizes: Vec<_> = (list.iter().map(|status| &status.download))
        .filter(|of| of.state == DownloadState::Done && of.folder.is_none())
        .filter(|of| !missing.contains(&of.id))
        .map(|of| of.size.unwrap_or(0))
        .collect();
    let films = match sizes.len() {
        0 => return None,
        1 => "1 película".to_owned(),
        count => format!("{count} películas"),
    };
    Some(format!("{films} · {}", video_size(sizes.iter().sum())))
}

/// Lo que dice la fila: en qué punto está y cuánto lleva.
fn status_text(status: &DownloadStatus) -> String {
    let download = &status.download;
    let mut parts = Vec::new();
    match &download.state {
        DownloadState::Done => {
            let place = match &download.folder {
                Some(folder) => format!("Guardada en {}", folder.display()),
                None => "Descargada".to_owned(),
            };
            parts.push(place);
            parts.extend(download.size.map(video_size));
            return parts.join(" · ");
        }
        DownloadState::Removing => return "Borrando…".to_owned(),
        DownloadState::Waiting => parts.push("En espera".to_owned()),
        DownloadState::Paused(None) => parts.push("En pausa".to_owned()),
        DownloadState::Paused(Some(error)) => parts.push(format!("En pausa. {}", why_not(error))),
        DownloadState::Failed(error) => parts.push(format!("Detenida. {}", why_not(error))),
        DownloadState::Active if status.checking => parts.push("Conectando…".to_owned()),
        DownloadState::Active => {}
    }
    let received = video_size(download.received);
    match download.size {
        Some(size) => {
            // Hacia abajo: 100 % es solo cuando está entera.
            let percent = u128::from(download.received) * 100 / u128::from(size.max(1));
            parts.push(format!("{percent} %"));
            parts.push(format!("{received} de {}", video_size(size)));
        }
        None => parts.push(received),
    }
    if download.state == DownloadState::Active && !status.checking {
        parts.push(format!("{}/s", video_size(status.speed)));
    }
    if status.restarted {
        parts.push("La fuente no permite continuar: empezó de cero".to_owned());
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{DownloadError, SavedTitle};

    /// CA-134.5 y CA-134.9: qué dice cada estado.
    #[test]
    fn each_state_says_where_the_download_is() {
        let mut status = DownloadStatus {
            download: Download {
                id: 1,
                imdb: "tt1".into(),
                title: SavedTitle {
                    kind: domain::TitleKind::Movie,
                    id: 1,
                    name: "El faro".into(),
                    poster: None,
                },
                year: None,
                size: Some(2_000_000_000),
                received: 1_999_000_000,
                folder: None,
                file: "El faro".into(),
                state: DownloadState::Active,
            },
            speed: 4_500_000,
            checking: false,
            restarted: false,
        };
        assert_eq!(status_text(&status), "99 % · 2.0 GB de 2.0 GB · 4.5 MB/s");
        status.download.size = None;
        assert_eq!(status_text(&status), "2.0 GB · 4.5 MB/s");
        status.download.state = DownloadState::Failed(DownloadError::NoAnswer);
        assert_eq!(
            status_text(&status),
            "Detenida. La fuente no responde. · 2.0 GB"
        );
        status.download.state = DownloadState::Done;
        status.download.size = Some(2_000_000_000);
        let list = [status.clone(), status.clone()];
        let total = total_text(&list, &HashSet::new());
        assert_eq!(total.as_deref(), Some("2 películas · 4.0 GB"));
        assert_eq!(total_text(&list, &HashSet::from([1])), None);
        status.download.size = None;
        status.download.folder = Some("Cine".into());
        assert_eq!(status_text(&status), "Guardada en Cine");
    }
}
