//! Descargar una serie de una vez (HU-144, HU-138): con la fuente elegida para el primer episodio
//! se buscan las de los demás, se dice cuánto suman y se añaden juntos.

use super::checks::LinkKey;
use super::download::{DownloadCard, Downloads, file_size, why_not};
use super::{MovieView, StreamsState};
use crate::input::{self, Spot, actions::GoBack};
use crate::screens::sources::video_size;
use crate::theme;
use crate::widgets::button::{button, plain_button};
use crate::widgets::collection_name::scrim;
use application::{
    DownloadedEpisode, Extras, ManageDownloads, NewDownload, PlannedEpisode, SavedTitle,
    SeriesPlan, plan_series,
};
use domain::{Episode, Stream};
use futures::{StreamExt, channel::mpsc, channel::oneshot};
use gpui::{AnyElement, Context, accesskit::Role, div, prelude::*};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Diálogo con el avance de la búsqueda y su resultado.
const PLAN: &str = "download-plan";
/// Cuántos episodios se nombran; de los demás se dice cuántos son.
const NAMED: usize = 12;

/// La búsqueda de las fuentes de una serie y lo que encontró. Al soltarla se cancela.
pub(crate) struct Planning {
    total: usize,
    done: usize,
    size: u64,
    step: Step,
    /// Se están creando los archivos: los botones siguen a la vista sin hacer nada.
    busy: bool,
    stop: Arc<AtomicBool>,
}

enum Step {
    Searching,
    /// Con el fallo del intento anterior de añadirla.
    Ready(SeriesPlan, Option<String>),
    Added(usize),
}

impl Drop for Planning {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl MovieView {
    /// Abre el panel de descargas para `episodes`, que empiezan por el que se ve.
    pub(crate) fn open_batch(&mut self, episodes: Vec<Episode>, cx: &mut Context<Self>) {
        self.batch = Some(episodes);
        self.open_download(cx);
    }

    /// Busca la fuente de los demás episodios a partir de la elegida para el primero.
    pub(super) fn plan_batch(&mut self, stream: &Stream, cx: &mut Context<Self>) {
        let (Some((first, rest)), Ok(service)) = (
            self.batch.as_ref().and_then(|batch| batch.split_first()),
            self.service.clone(),
        ) else {
            return;
        };
        let probe = self.checks.probes.get(&LinkKey::from(&stream.source));
        let probed = probe.is_some();
        let mut chosen = PlannedEpisode {
            episode: first.clone(),
            stream: stream.clone(),
            size: probe.and_then(|probe| probe.size),
            other_language: false,
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.planning = Some(Planning {
            total: rest.len() + 1,
            done: usize::from(probed),
            size: chosen.size.unwrap_or(0),
            step: Step::Searching,
            busy: false,
            stop: stop.clone(),
        });
        let (rest, series) = (rest.to_vec(), self.watch.title().clone());
        let torrents = self.torrents_on(cx);
        let (each, mut told) = mpsc::unbounded();
        let (send, plan) = oneshot::channel();
        let flag = stop.clone();
        // Hilo propio: puede bloquear minutos y no debe quitar sitio a imágenes y fichas.
        let spawned = std::thread::Builder::new()
            .name("series-plan".into())
            .spawn(move || {
                if !probed {
                    match file_size(Ok(&service), &chosen.stream) {
                        Ok(size) => {
                            chosen.size = size;
                            let _ = each.unbounded_send(size);
                        }
                        Err(why) => {
                            send.send((SeriesPlan::default(), Some(why))).ok();
                            return;
                        }
                    }
                }
                let torrents = torrents.as_ref();
                let plan = plan_series(&service, torrents, &series, chosen, &rest, &flag, |size| {
                    // Falla solo si ya se cerró el diálogo.
                    let _ = each.unbounded_send(size);
                });
                send.send((plan, None)).ok();
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "no se pudo preparar la descarga de una serie");
        }
        cx.spawn(async move |this, cx| {
            while let Some(size) = told.next().await {
                let current = this.update(cx, |view, cx| {
                    let planning = view.planning_of(&stop)?;
                    planning.done += 1;
                    planning.size += size.unwrap_or(0);
                    cx.notify();
                    Some(())
                });
                if !matches!(current, Ok(Some(()))) {
                    return;
                }
            }
            let (plan, error) = match plan.await {
                Ok(plan) => plan,
                // El hilo no llegó a empezar o se cayó.
                Err(_) => {
                    let why = "No se pudieron buscar las fuentes. Inténtalo de nuevo.";
                    (SeriesPlan::default(), Some(why.into()))
                }
            };
            this.update(cx, |view, cx| {
                let Some(planning) = view.planning_of(&stop) else {
                    return;
                };
                let next = match plan.found.is_empty() {
                    true => "batch/close",
                    false => "batch/submit",
                };
                planning.step = Step::Ready(plan, error);
                input::refocus(next, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        input::open_dialog(PLAN, cx);
        cx.notify();
    }

    /// La búsqueda en curso, si sigue siendo la de `stop`.
    fn planning_of(&mut self, stop: &Arc<AtomicBool>) -> Option<&mut Planning> {
        (self.planning.as_mut()).filter(|planning| Arc::ptr_eq(&planning.stop, stop))
    }

    /// Cierra el diálogo y cancela la búsqueda. Si ya se añadió, vuelve a la serie.
    fn close_batch(&mut self, cx: &mut Context<Self>) {
        let Some(planning) = &self.planning else {
            return;
        };
        let added = matches!(planning.step, Step::Added(_));
        if planning.busy {
            return;
        }
        self.planning = None;
        input::close_dialog(PLAN, cx);
        if added {
            self.dismiss_sources(cx);
        }
        cx.notify();
    }

    /// Añade a la cola todos los episodios encontrados.
    fn save_batch(&mut self, cx: &mut Context<Self>) {
        let title = self.watch.title().clone();
        let imdb = (self.query.as_ref()).and_then(|query| query.imdb_id().map(str::to_owned));
        let downloads = Downloads::get(cx);
        let Some(planning) = (self.planning.as_mut()).filter(|planning| !planning.busy) else {
            return;
        };
        let Step::Ready(plan, error) = &mut planning.step else {
            return;
        };
        let (Some(imdb), Some(downloads)) = (imdb, downloads) else {
            *error = Some("Las descargas no están disponibles. Reinicia vttvBox.".into());
            return cx.notify();
        };
        let (plan, stop) = (plan.clone(), planning.stop.clone());
        planning.busy = true;
        let new: Vec<_> = (plan.found.iter())
            .map(|of| NewDownload {
                imdb: imdb.clone(),
                title: SavedTitle::from(&title),
                episode: Some(DownloadedEpisode {
                    season: of.episode.season,
                    number: of.episode.number,
                    name: of.episode.name.clone(),
                }),
                year: title.year,
                size: of.size,
                source: of.stream.source.clone(),
                folder: None,
            })
            .collect();
        cx.spawn(async move |this, cx| {
            let queue = downloads.clone();
            let added = cx
                .background_executor()
                .spawn(async move { queue.add_episodes(&new) })
                .await;
            this.update(cx, |view, cx| {
                let step = match added {
                    Ok(ids) => {
                        let count = ids.iter().flatten().count();
                        view.keep_batch(downloads, plan.found, ids, cx);
                        input::refocus("batch/close", cx);
                        Step::Added(count)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo añadir una serie");
                        Step::Ready(plan, Some(why_not(&error)))
                    }
                };
                if let Some(planning) = view.planning_of(&stop) {
                    (planning.step, planning.busy) = (step, false);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Guarda el póster y los subtítulos de cada episodio, de uno en uno (CA-139.1). Un fallo solo
    /// se registra.
    fn keep_batch(
        &self,
        downloads: ManageDownloads,
        planned: Vec<PlannedEpisode>,
        ids: Vec<Option<i64>>,
        cx: &mut Context<Self>,
    ) {
        let connection = match &self.streams {
            StreamsState::Ready(found) => found.report.connection,
            _ => Default::default(),
        };
        let (title, catalog, wanted) = (
            self.watch.title().clone(),
            self.catalog.clone(),
            self.track_preferences().subtitles(),
        );
        let service = self.service.clone();
        let work = move || {
            let keep = |id, extras: &Extras| {
                if let Err(error) = downloads.keep(id, extras) {
                    tracing::warn!(%error, "no se pudo guardar lo que acompaña a una descarga");
                }
            };
            let poster = (catalog.zip(title.poster.as_ref()))
                .and_then(|(catalog, url)| catalog.poster(url).ok());
            if let Some(&first) = ids.iter().flatten().next() {
                keep(
                    first,
                    &Extras {
                        poster,
                        subtitles: Vec::new(),
                    },
                );
            }
            let Ok(service) = service else {
                return;
            };
            for (of, id) in planned.iter().zip(ids) {
                let Some(id) = id else {
                    continue;
                };
                let episode = Some(&of.episode);
                let (subtitles, failed) =
                    service.external_subtitles(&title, episode, &of.stream, &wanted, connection);
                let saved = subtitles.len();
                tracing::info!(saved, failed, "subtítulos de un episodio descargado");
                keep(
                    id,
                    &Extras {
                        poster: None,
                        subtitles,
                    },
                );
            }
        };
        // shortcut: si se cierra la aplicación antes de acabar, los episodios que falten quedan sin
        // subtítulos externos; guardar lo pendiente en la base de datos si llega a molestar.
        // Hilo propio: con una serie larga tarda minutos.
        let spawned = std::thread::Builder::new()
            .name("series-extras".into())
            .spawn(work);
        if let Err(error) = spawned {
            tracing::warn!(%error, "no se pudieron guardar los subtítulos de una serie");
        }
        cx.notify();
    }

    /// El avance de la búsqueda, lo que se descargaría y, después, dónde seguirlo.
    pub(super) fn batch_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let planning = self.planning.as_ref()?;
        let free = (self.download.and_then(|download| download.free))
            .map(|free| format!("Espacio libre: {}", video_size(free)));
        let mut lines = Vec::new();
        let mut warnings = Vec::new();
        let (mut failure, mut ready) = (None, false);
        let title = match &planning.step {
            Step::Searching => {
                lines.push(format!(
                    "{} de {} episodios · {}",
                    planning.done,
                    planning.total,
                    video_size(planning.size)
                ));
                "Buscando fuentes…"
            }
            Step::Ready(plan, error) => {
                lines.push(format!("{} · {}", count(plan.found.len()), size_of(plan)));
                lines.extend(free);
                if !plan.missing.is_empty() {
                    warnings.push(format!("Sin fuente: {}.", names(plan.missing.iter())));
                }
                let other = (plan.found.iter()).filter(|of| of.other_language);
                let other: Vec<_> = other.map(|of| &of.episode).collect();
                if !other.is_empty() {
                    warnings.push(format!("En otro idioma: {}.", names(other.into_iter())));
                }
                // Sin ningún episodio no hay nada que añadir.
                (failure, ready) = (error.clone(), !plan.found.is_empty());
                match ready {
                    true => "¿Descargar la serie?",
                    false => "No se puede descargar",
                }
            }
            Step::Added(added) => {
                lines.push(format!(
                    "{}. Su avance está en Biblioteca, en «Descargas».",
                    count(*added)
                ));
                "Descarga añadida"
            }
        };
        let submit = ready.then(|| {
            let cancel = input::clickable(
                button("batch-cancel", "Cancelar", theme::surface_2())
                    .role(Role::Button)
                    .flex_1()
                    .py_2()
                    .text_center(),
                Spot::new("batch/cancel").in_dialog(PLAN),
                cx,
                |view, _, _, cx| view.close_batch(cx),
            );
            let submit = input::clickable(
                plain_button("batch-submit", "Descargar", theme::ivory())
                    .role(Role::Button)
                    .flex_1()
                    .py_2()
                    .text_center()
                    .text_color(theme::on_ivory())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::ivory_hover())),
                Spot::new("batch/submit").in_dialog(PLAN).initial(),
                cx,
                |view, _, _, cx| view.save_batch(cx),
            );
            let row = div().flex().gap_3().mt_2().child(cancel).child(submit);
            row.into_any_element()
        });
        let body = DownloadCard {
            dialog: PLAN,
            close_key: "batch/close",
            title,
            lines,
            warnings,
            error: failure,
            buttons: submit,
        }
        .render(Self::close_batch, cx);
        let el = scrim()
            .on_action(cx.listener(|view, _: &GoBack, _, cx| view.close_batch(cx)))
            .child(body);
        Some(input::dialog(PLAN, el, cx))
    }
}

fn count(episodes: usize) -> String {
    match episodes {
        1 => "1 episodio".into(),
        count => format!("{count} episodios"),
    }
}

/// La suma, que es un mínimo si alguna fuente no dice su tamaño.
fn size_of(plan: &SeriesPlan) -> String {
    let known: u64 = plan.found.iter().filter_map(|of| of.size).sum();
    if plan.found.iter().all(|of| of.size.is_some()) {
        video_size(known)
    } else if known == 0 {
        "tamaño desconocido".into()
    } else {
        format!("más de {}", video_size(known))
    }
}

fn names<'a>(episodes: impl ExactSizeIterator<Item = &'a Episode>) -> String {
    let more = episodes.len().saturating_sub(NAMED);
    let mut names: Vec<_> = (episodes.take(NAMED))
        .map(|of| format!("T{} E{}", of.season, of.number))
        .collect();
    if more > 0 {
        names.push(format!("y {more} más"));
    }
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn episodes(count: u16) -> Vec<Episode> {
        (1..=count)
            .map(|number| Episode {
                season: 2,
                number,
                name: String::new(),
                runtime_minutes: None,
                thumbnail: None,
                aired: true,
            })
            .collect()
    }

    /// CA-144.4: se dice cuáles faltan sin llenar la pantalla.
    #[test]
    fn a_long_list_of_episodes_is_cut() {
        assert_eq!(names(episodes(2).iter()), "T2 E1, T2 E2");
        assert!(names(episodes(14).iter()).ends_with("T2 E12, y 2 más"));
    }
}
