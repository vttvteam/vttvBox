//! Descargar una temporada de una vez (CA-187.3, HU-138): con la fuente propuesta para el primer
//! episodio se buscan las de los demás y se añaden juntos, sin preguntar.

use super::checks::LinkKey;
use super::download::{Downloads, checked_size, keep_alive, let_go, why_not};
use super::{MovieView, StreamsState};
use application::{
    DownloadError, DownloadedEpisode, Extras, ManageDownloads, NewDownload, PlannedEpisode,
    SavedTitle, SeriesPlan, plan_series,
};
use domain::{Episode, Stream};
use futures::{StreamExt, channel::mpsc, channel::oneshot};
use gpui::Context;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cuántos episodios se nombran; de los demás se dice cuántos son.
const NAMED: usize = 12;

/// La búsqueda de las fuentes de una temporada y lo que encontró. Al soltarla se cancela.
pub(crate) struct Planning {
    total: usize,
    done: usize,
    step: Step,
    stop: Arc<AtomicBool>,
    picker: Option<Arc<()>>,
    picker_error: Option<String>,
}

enum Step {
    Searching,
    /// Se están creando los archivos.
    Adding,
    /// No caben: faltan esos bytes (CA-187.3).
    Retry(SeriesPlan, DownloadError),
    /// Ya está; con lo que haya que decir.
    Done(Option<String>),
}

impl Planning {
    pub(super) fn start_picker(&mut self, token: Arc<()>) -> bool {
        if self.picker.is_some() || !matches!(self.step, Step::Retry(..)) {
            return false;
        }
        self.picker = Some(token);
        true
    }

    pub(super) fn finish_picker(&mut self, token: &Arc<()>) -> bool {
        if self
            .picker
            .as_ref()
            .is_some_and(|of| Arc::ptr_eq(of, token))
        {
            self.picker = None;
            return true;
        }
        false
    }

    pub(super) fn picker_error(&mut self, why: String) {
        self.picker_error = Some(why);
    }
}

impl Drop for Planning {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl MovieView {
    /// Busca la fuente de los demás episodios a partir de la elegida para el primero.
    pub(super) fn plan_batch(&mut self, stream: &Stream, cx: &mut Context<Self>) {
        let (Some((first, rest)), Ok(service)) = (
            self.batch.as_ref().and_then(|batch| batch.split_first()),
            self.service.clone(),
        ) else {
            return;
        };
        let probe = self
            .checks
            .probes
            .get(&LinkKey::from(&stream.source))
            .copied();
        let mut chosen = PlannedEpisode {
            episode: first.clone(),
            stream: stream.clone(),
            size: None,
            other_language: false,
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.planning = Some(Planning {
            total: rest.len() + 1,
            done: 0,
            step: Step::Searching,
            stop: stop.clone(),
            picker: None,
            picker_error: None,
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
                match checked_size(Ok(&service), &chosen.stream, probe.as_ref()) {
                    Ok(size) => {
                        chosen.size = size;
                        let _ = each.unbounded_send(size);
                    }
                    Err(why) => {
                        send.send((SeriesPlan::default(), Some(why))).ok();
                        return;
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
            while told.next().await.is_some() {
                let current = this.update(cx, |view, cx| {
                    let planning = view.planning_of(&stop)?;
                    planning.done += 1;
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
                if plan.found.is_empty() {
                    let why = error.unwrap_or_else(|| "Sin fuentes para esta temporada.".into());
                    planning.step = Step::Done(Some(why));
                    let_go(cx);
                    return cx.notify();
                }
                view.add_batch(
                    plan,
                    crate::screens::library::ActiveLibrary::download_folder(cx),
                    false,
                    cx,
                );
            })
            .ok();
        })
        .detach();
        keep_alive(cx);
        cx.notify();
    }

    /// La búsqueda en curso, si sigue siendo la de `stop`.
    fn planning_of(&mut self, stop: &Arc<AtomicBool>) -> Option<&mut Planning> {
        (self.planning.as_mut()).filter(|planning| Arc::ptr_eq(&planning.stop, stop))
    }

    /// Añade a la cola todos los episodios encontrados, en `folder` o en la aplicación.
    pub(super) fn save_batch(
        &mut self,
        folder: Option<PathBuf>,
        remember: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(planning) = self.planning.as_ref().filter(|of| of.picker.is_none()) else {
            return;
        };
        if let Step::Retry(plan, _) = &planning.step {
            self.add_batch(plan.clone(), folder, remember, cx);
        }
    }

    fn add_batch(
        &mut self,
        plan: SeriesPlan,
        folder: Option<PathBuf>,
        remember: bool,
        cx: &mut Context<Self>,
    ) {
        let title = self.watch.title().clone();
        let imdb = (self.query.as_ref()).and_then(|query| query.imdb_id().map(str::to_owned));
        let downloads = Downloads::get(cx);
        let Some(planning) = self.planning.as_mut() else {
            return;
        };
        planning.picker_error = None;
        let (Some(imdb), Some(downloads)) = (imdb, downloads) else {
            let why = "Las descargas no están disponibles. Reinicia vttvBox.";
            planning.step = Step::Done(Some(why.into()));
            let_go(cx);
            return cx.notify();
        };
        let stop = planning.stop.clone();
        planning.step = Step::Adding;
        let new: Vec<_> = (plan.found.iter())
            .map(|of| NewDownload {
                imdb: imdb.clone(),
                title: SavedTitle::from(&title),
                episode: Some(DownloadedEpisode {
                    season: of.episode.season,
                    number: of.episode.number,
                    name: of.episode.name.clone(),
                }),
                detail: None,
                year: title.year,
                size: of.size,
                source: of.stream.source.clone(),
                folder: folder.clone(),
            })
            .collect();
        keep_alive(cx);
        cx.spawn(async move |this, cx| {
            let queue = downloads.clone();
            let added = cx
                .background_executor()
                .spawn(async move { queue.add_episodes(&new) })
                .await;
            this.update(cx, |view, cx| {
                let step = match added {
                    Ok(ids) => {
                        if remember && ids.iter().any(Option::is_some) {
                            crate::screens::library::ActiveLibrary::set_download_folder(
                                folder.as_deref(),
                                cx,
                            );
                        }
                        let note = gaps(&plan);
                        view.keep_batch(downloads, plan.found, ids, cx);
                        Step::Done(note)
                    }
                    Err(error @ (DownloadError::NoSpace { .. } | DownloadError::Storage(_))) => {
                        Step::Retry(plan, error)
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo añadir una serie");
                        Step::Done(Some(why_not(&error)))
                    }
                };
                if let Some(planning) = view.planning_of(&stop) {
                    planning.step = step;
                }
                let_go(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Lo que la temporada tiene que decir: cuánto falta de espacio o un texto.
    pub(crate) fn batch_notice(&self) -> Option<(Option<u64>, Option<String>, bool)> {
        let planning = self.planning.as_ref()?;
        match &planning.step {
            Step::Searching => {
                let text = format!("Buscando fuentes… {} de {}", planning.done, planning.total);
                Some((None, Some(text), false))
            }
            Step::Adding => Some((None, Some("Añadiendo…".into()), false)),
            Step::Retry(_, error) => {
                if let Some(why) = &planning.picker_error {
                    return Some((None, Some(format!("{} {why}", why_not(error))), true));
                }
                match error {
                    DownloadError::NoSpace { missing } => Some((Some(*missing), None, false)),
                    error => Some((None, Some(why_not(error)), true)),
                }
            }
            Step::Done(note) => note.clone().map(|note| (None, Some(note), false)),
        }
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
}

/// Lo que no salió como se pidió (CA-144.4).
fn gaps(plan: &SeriesPlan) -> Option<String> {
    let mut lines = Vec::new();
    if !plan.missing.is_empty() {
        lines.push(format!("Sin fuente: {}.", names(plan.missing.iter())));
    }
    let other = (plan.found.iter()).filter(|of| of.other_language);
    let other: Vec<_> = other.map(|of| &of.episode).collect();
    if !other.is_empty() {
        lines.push(format!("En otro idioma: {}.", names(other.into_iter())));
    }
    (!lines.is_empty()).then(|| lines.join(" "))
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
