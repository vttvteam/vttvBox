//! Elegir qué fuente se descarga (HU-140), en el diálogo de fuentes, y
//! dónde se guarda (HU-141).

use super::checks::LinkKey;
use super::{MovieView, Step as Next, Switch, Watch};
use crate::input::{self, Dir, Spot, actions::GoBack};
use crate::screens::library::ActiveLibrary;
use crate::screens::sources::{self, StreamsState, video_size};
use crate::theme;
use crate::widgets::button::{button, icon_button, plain_button, tall};
use crate::widgets::collection_name::{card, scrim};
use crate::widgets::icon;
use application::{
    DownloadError, DownloadState, DownloadedEpisode, Extras, ListStreams, ManageDownloads,
    ManageStorage, NewDownload, SavedTitle,
};
use domain::{Episode, Stream, StreamSource, Title};
use gpui::{
    AnyElement, App, Context, Div, FontWeight, Global, Image, PathPromptOptions, Stateful, Window,
    div, prelude::*,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Las carpetas de la aplicación, para saber cuánto espacio queda.
pub(crate) struct Disk(pub ManageStorage);

impl Global for Disk {}

/// Las descargas, comunes a todos los perfiles.
pub(crate) struct Downloads(pub ManageDownloads);

impl Global for Downloads {}

impl Downloads {
    /// La cola, si se pudo leer.
    pub(crate) fn get(cx: &App) -> Option<ManageDownloads> {
        cx.try_global::<Self>().map(|downloads| downloads.0.clone())
    }
}

/// Si esa película ya está descargada dentro de la aplicación (CA-142.6).
pub(super) fn in_app(title: &Title, cx: &App) -> bool {
    Downloads::get(cx).is_some_and(|downloads| {
        downloads.list().iter().any(|status| {
            let of = &status.download;
            let done = of.state == DownloadState::Done && of.folder.is_none();
            done && (of.title.kind, of.title.id) == (title.kind, title.id)
        })
    })
}

/// El «Descargar» de una ficha. En Televisión crece y sigue a «Otra versión» (CA-178.2).
pub(crate) fn on_sheet(
    button: Stateful<Div>,
    key: &'static str,
    television: bool,
) -> (Stateful<Div>, Spot) {
    let button = button.debug_selector(|| "sheet-download".into());
    let spot = Spot::new(key);
    if television {
        (tall(button), spot.toward(Dir::Right, sources::TRIGGER))
    } else {
        (button, spot)
    }
}

/// Tarjeta de los diálogos de descarga: título con su X, texto, avisos y botones.
pub(super) struct DownloadCard {
    pub dialog: &'static str,
    pub close_key: &'static str,
    pub title: &'static str,
    pub lines: Vec<String>,
    pub warnings: Vec<String>,
    pub error: Option<String>,
    pub buttons: Option<AnyElement>,
}

impl DownloadCard {
    pub(super) fn render(
        self,
        close: impl Fn(&mut MovieView, &mut Context<MovieView>) + 'static,
        cx: &mut Context<MovieView>,
    ) -> Div {
        let close = input::clickable(
            icon_button("download-close", icon::CLOSE, "Cerrar", None, theme::text()),
            Spot::new(self.close_key).in_dialog(self.dialog),
            cx,
            move |view, _, _, cx| close(view, cx),
        );
        let heading = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .text_xl()
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.title)
            .child(close);
        let text = |color, line: String| div().text_color(color).child(line);
        card()
            .child(heading)
            .children((self.lines.into_iter()).map(|line| text(theme::text_secondary(), line)))
            .children((self.warnings.into_iter()).map(|line| text(theme::warning(), line)))
            .children(self.error.map(|error| {
                text(theme::error(), error).debug_selector(|| "download-error".into())
            }))
            .children(self.buttons)
    }
}

/// Diálogo que pregunta dónde se guarda.
const WHERE: &str = "download-where";

/// Lo elegido para descargar mientras se decide dónde.
pub(crate) struct Saving {
    stream: Stream,
    size: Option<u64>,
    /// Ya se sabe que responde y no es HLS.
    probed: bool,
    step: Step,
}

/// En qué punto está el diálogo.
enum Step {
    /// Se espera a la persona, con el fallo del intento anterior.
    Asking(Option<String>),
    /// Se está creando el archivo o hay un selector de carpetas abierto.
    Busy,
    /// Ya está en la cola.
    Added,
}

/// Lo del panel mientras se elige qué descargar.
#[derive(Clone, Copy)]
pub(crate) struct Download {
    /// Espacio libre al abrir el panel, en bytes.
    pub free: Option<u64>,
}

impl Download {
    fn new(cx: &App) -> Self {
        Self {
            free: cx.try_global::<Disk>().and_then(|disk| disk.0.free_space()),
        }
    }
}

impl MovieView {
    /// Abre el panel para elegir qué se descarga.
    pub(crate) fn open_download(&mut self, cx: &mut Context<Self>) {
        self.download = Some(Download::new(cx));
        self.show_sources(cx);
    }

    /// Pide encender el motor sin elegir ninguna fuente, con el aviso de siempre (CA-140.7).
    pub(crate) fn ask_engine(&mut self, cx: &mut Context<Self>) {
        self.torrents.update(cx, |panel, cx| panel.ask(cx));
    }

    /// La persona eligió una fila: se reproduce o, en el panel de descargas, se guarda.
    pub(crate) fn choose_source(
        &mut self,
        stream: &Stream,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.download.is_none() {
            self.chose(stream, cx);
            return self.play(stream, window, cx);
        }
        self.waiting = None;
        // Encenderlo sigue con la elegida, como al reproducir (CA-08.3).
        if matches!(stream.source, StreamSource::Torrent(_)) && self.torrents_on(cx).is_none() {
            self.waiting = Some(stream.clone());
            return self.ask_engine(cx);
        }
        if self.batch.is_some() {
            return self.plan_batch(stream, cx);
        }
        let probe = self.checks.probes.get(&LinkKey::from(&stream.source));
        self.saving = Some(Saving {
            stream: stream.clone(),
            size: probe.and_then(|probe| probe.size),
            probed: probe.is_some(),
            step: Step::Asking(None),
        });
        input::open_dialog(WHERE, cx);
        cx.notify();
    }

    /// Cierra el diálogo. Si ya se añadió, también el panel de fuentes.
    fn close_saving(&mut self, cx: &mut Context<Self>) {
        let Some(saving) = self.saving.take() else {
            return;
        };
        input::close_dialog(WHERE, cx);
        if matches!(saving.step, Step::Added) {
            self.dismiss_sources(cx);
        }
        cx.notify();
    }

    /// Si se puede elegir dónde: mientras se guarda, los botones siguen a la vista sin hacer nada.
    fn asking(&self) -> bool {
        (self.saving.as_ref()).is_some_and(|saving| matches!(saving.step, Step::Asking(_)))
    }

    /// Abre el selector del sistema; cancelarlo deja el diálogo como estaba (CA-141.1).
    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        self.saving_step(Step::Busy, cx);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Guardar aquí".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await.map(|picked| picked.map(|paths| paths?.pop()));
            this.update(cx, |view, cx| match picked {
                Ok(Ok(Some(folder))) => view.save(Some(folder), cx),
                Ok(Err(error)) => {
                    tracing::warn!(%error, "no se pudo abrir el selector de carpetas");
                    let why = "No se pudo abrir el selector de carpetas.".to_owned();
                    view.saving_step(Step::Asking(Some(why)), cx);
                }
                _ => view.saving_step(Step::Asking(None), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Añade lo elegido a la cola: en `folder` o, sin ella, dentro de la aplicación.
    fn save(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(saving) = &self.saving else {
            return;
        };
        let imdb = self.query.as_ref().and_then(|query| query.imdb_id());
        let (Some(imdb), Some(downloads)) = (imdb, Downloads::get(cx)) else {
            let why = "Las descargas no están disponibles. Reinicia vttvBox.".to_owned();
            return self.saving_step(Step::Asking(Some(why)), cx);
        };
        let title = self.watch.title();
        // Desde la biblioteca el título llega sin año: lo dice su ficha.
        let sheet = self.detail.details().and_then(|details| details.title.year);
        let mut new = NewDownload {
            imdb: imdb.to_owned(),
            title: SavedTitle::from(title),
            episode: None,
            year: title.year.or(sheet),
            size: saving.size,
            source: saving.stream.source.clone(),
            folder,
        };
        let (stream, probed) = (saving.stream.clone(), saving.probed);
        let service = self.service.clone();
        self.saving_step(Step::Busy, cx);
        cx.spawn(async move |this, cx| {
            let added = cx
                .background_executor()
                .spawn(async move {
                    if !probed {
                        new.size = file_size(service.as_ref(), &stream)?;
                    }
                    downloads.add(&new).map_err(|error| {
                        tracing::warn!(%error, "no se pudo añadir una descarga");
                        why_not(&error)
                    })
                })
                .await;
            this.update(cx, |view, cx| {
                let step = match added {
                    Ok(id) => {
                        view.keep_extras(id, cx);
                        Step::Added
                    }
                    Err(why) => Step::Asking(Some(why)),
                };
                view.saving_step(step, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Baja el póster y los subtítulos que se ofrecerían con conexión y los guarda con la película
    /// (CA-142.3). Un fallo solo se registra: la película se descarga igual.
    fn keep_extras(&self, id: i64, cx: &mut Context<Self>) {
        let (Some(saving), Some(downloads)) = (&self.saving, Downloads::get(cx)) else {
            return;
        };
        let inside = |downloads: &ManageDownloads| {
            let list = downloads.list();
            (list.iter()).any(|of| of.download.id == id && of.download.folder.is_none())
        };
        if !inside(&downloads) {
            return;
        }
        let connection = match &self.streams {
            StreamsState::Ready(found) => found.report.connection,
            _ => Default::default(),
        };
        let (stream, title) = (saving.stream.clone(), self.watch.title().clone());
        let (service, catalog, wanted) = (
            self.service.clone(),
            self.catalog.clone(),
            self.track_preferences().subtitles(),
        );
        cx.background_executor()
            .spawn(async move {
                let poster = (catalog.zip(title.poster.as_ref()))
                    .and_then(|(catalog, url)| catalog.poster(url).ok());
                // Antes que los subtítulos, que pueden tardar.
                let keep = |extras: &Extras| {
                    if let Err(error) = downloads.keep(id, extras) {
                        tracing::warn!(%error, "no se pudo guardar lo que acompaña a una descarga");
                    }
                };
                keep(&Extras {
                    poster,
                    subtitles: Vec::new(),
                });
                let Ok(service) = service else {
                    return;
                };
                let (subtitles, failed) =
                    service.external_subtitles(&title, None, &stream, &wanted, connection);
                tracing::info!(
                    saved = subtitles.len(),
                    failed,
                    "subtítulos de una descarga"
                );
                keep(&Extras {
                    poster: None,
                    subtitles,
                });
            })
            .detach();
    }

    /// Reproduce una película descargada, sin conexión (HU-142), o la que se está descargando
    /// (HU-143). `art` es la foto de la pantalla
    /// de apertura.
    pub(crate) fn play_film(
        &mut self,
        id: i64,
        art: Option<Arc<Image>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Ok(player), Some(downloads)) = (self.player.clone(), Downloads::get(cx)) else {
            return;
        };
        self.from_library = true;
        self.film = Some(id);
        self.art = art.or_else(|| self.art.take());
        // Los idiomas del perfil.
        self.reset_sources(cx);
        player.defaults(ActiveLibrary::playback_defaults(cx));
        player.prefer_tracks(self.track_preferences());
        let playback = self.started(None, &player, window, cx);
        playback.update(cx, |view, cx| view.wait_for_source(cx));
        let play_id = self.play_id;
        cx.spawn(async move |this, cx| {
            let opened = cx
                .background_executor()
                .spawn(async move { downloads.open(id) })
                .await;
            this.update(cx, |view, cx| {
                let Some(playback) = view.playing.as_ref().filter(|_| play_id == view.play_id)
                else {
                    return;
                };
                let mut received = None;
                let result = match opened {
                    Ok(film) => {
                        received = film.received;
                        player
                            .load_source(film.source)
                            // Cargar un medio vacía la cola de subtítulos.
                            .map(|()| {
                                film.subtitles
                                    .into_iter()
                                    .for_each(|of| player.add_subtitle(of));
                            })
                            .map_err(|error| crate::messages::player(&error).to_owned())
                    }
                    Err(error @ DownloadError::NotYet) => Err(why_not(&error)),
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo abrir una descarga");
                        Err("No se pudo abrir el archivo descargado.".to_owned())
                    }
                };
                playback.update(cx, |view, cx| {
                    view.limit_seek(received);
                    view.source_ready(result, cx);
                    view.subtitles_searched(cx);
                });
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Los episodios terminados de esta serie a cada lado del que se ve: su id y qué son
    /// (CA-139.3).
    pub(super) fn films_around(&self, cx: &App) -> [Option<(i64, Episode)>; 2] {
        let (Watch::Episode(series, shown), Some(downloads)) = (&self.watch, Downloads::get(cx))
        else {
            return [None, None];
        };
        let at = (shown.season, shown.number);
        let mut done: Vec<_> = (downloads.list().into_iter().map(|of| of.download))
            .filter(|of| of.state == DownloadState::Done && of.title.id == series.id)
            .filter_map(|of| Some((of.id, listed(of.episode.as_ref()?))))
            .collect();
        done.sort_by_key(|(_, of)| (of.season, of.number));
        let place = |of: &Episode| (of.season, of.number);
        let previous = done.iter().rfind(|(_, of)| place(of) < at).cloned();
        [previous, done.into_iter().find(|(_, of)| place(of) > at)]
    }

    /// Pasa al episodio descargado de al lado, con su pantalla de apertura.
    pub(super) fn go_to_film(&mut self, step: Next, window: &mut Window, cx: &mut Context<Self>) {
        let [previous, next] = self.films_around(cx);
        let wanted = match step {
            Next::Previous => previous,
            Next::Next => next,
        };
        let (Some((id, episode)), Ok(player)) = (wanted, self.player.clone()) else {
            return;
        };
        let Some((departure, was_fullscreen)) = self.leave_episode(step, episode, window, cx)
        else {
            return;
        };
        self.switch = Some(Switch {
            wanted: None,
            window: window.window_handle(),
            was_fullscreen,
            ahead: None,
            unasked: false,
        });
        self.open_player(&player, window, cx);
        self.play_film(id, None, window, cx);
        if let (Some(departure), Some(view)) = (departure, &self.playing) {
            view.update(cx, |view, cx| view.arrive(departure, window, cx));
        }
    }

    fn saving_step(&mut self, step: Step, cx: &mut Context<Self>) {
        if let Some(saving) = &mut self.saving {
            // Al añadirse se van los demás botones: el foco va al que queda.
            if matches!(step, Step::Added) {
                input::refocus("download/close", cx);
            }
            saving.step = step;
        }
        cx.notify();
    }

    /// Pregunta dónde se guarda y, después, dice dónde seguir la descarga.
    pub(super) fn saving_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let saving = self.saving.as_ref()?;
        let added = matches!(saving.step, Step::Added);
        let (title, text) = if added {
            let text = "Su avance está en Biblioteca, en «Descargas».".to_owned();
            ("Descarga añadida", text)
        } else {
            let size = match saving.size {
                Some(size) => format!("Tamaño: {}", video_size(size)),
                None => "Tamaño desconocido".to_owned(),
            };
            ("¿Dónde quieres guardarla?", size)
        };
        let buttons = (!added).then(|| {
            let folder = input::clickable(
                button("download-folder", "Elegir carpeta…", theme::surface_2())
                    .flex_1()
                    .py_2()
                    .text_center(),
                Spot::new("download/folder").in_dialog(WHERE),
                cx,
                |view, _, _, cx| {
                    if view.asking() {
                        view.choose_folder(cx);
                    }
                },
            );
            let app = input::clickable(
                plain_button("download-app", "En la aplicación", theme::ivory())
                    .flex_1()
                    .py_2()
                    .text_center()
                    .text_color(theme::on_ivory())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::ivory_hover())),
                Spot::new("download/app").in_dialog(WHERE).initial(),
                cx,
                |view, _, _, cx| {
                    if view.asking() {
                        view.save(None, cx);
                    }
                },
            );
            let row = div().flex().gap_3().mt_2().child(folder).child(app);
            row.into_any_element()
        });
        let error = match &saving.step {
            Step::Asking(error) => error.clone(),
            _ => None,
        };
        let body = DownloadCard {
            dialog: WHERE,
            close_key: "download/close",
            title,
            lines: vec![text],
            warnings: Vec::new(),
            error,
            buttons,
        }
        .render(Self::close_saving, cx);
        let el = scrim()
            .on_action(cx.listener(|view, _: &GoBack, _, cx| view.close_saving(cx)))
            .child(body);
        Some(input::dialog(WHERE, el, cx))
    }
}

/// El episodio de una descarga, con lo que se guardó de él.
pub(crate) fn listed(of: &DownloadedEpisode) -> Episode {
    Episode {
        season: of.season,
        number: of.number,
        name: of.name.clone(),
        runtime_minutes: None,
        thumbnail: None,
        aired: true,
    }
}

/// Comprueba un enlace directo sin probar antes de descargarlo y da su tamaño; una lista HLS se
/// guardaría como si fuera el vídeo (CA-140.6). De un torrent da el tamaño anunciado, para saber si
/// cabe; al empezar, el motor pone el real. Bloquea.
pub(super) fn file_size(
    service: Result<&ListStreams, &String>,
    stream: &Stream,
) -> Result<Option<u64>, String> {
    let StreamSource::Url(url) = &stream.source else {
        return Ok(stream.size());
    };
    match service.map(|service| service.answers(url, stream.size())) {
        Ok(Ok((_, probe))) if probe.hls => {
            Err("Es una lista HLS y no se puede descargar. Elige otra.".to_owned())
        }
        Ok(Ok((_, probe))) => Ok(probe.size),
        _ => Err(why_not(&DownloadError::NoAnswer)),
    }
}

/// Texto para una descarga que no empieza o se detiene.
pub(crate) fn why_not(error: &DownloadError) -> String {
    match error {
        DownloadError::Stopped => "En pausa.".into(),
        DownloadError::EngineOff => {
            "El motor de torrents está apagado. Actívalo en Configuración → Fuentes.".into()
        }
        DownloadError::NoAnswer => "La fuente no responde.".into(),
        DownloadError::Source(_) => "La fuente falló. Reintenta o elige otra.".into(),
        DownloadError::NoSpace { missing } => format!(
            "No hay espacio suficiente. Libera {} para dejar 1 GB libre.",
            video_size(*missing)
        ),
        DownloadError::DiskFull => "El disco está lleno. Libera espacio y reanuda.".into(),
        DownloadError::Duplicate => "Ya está en «Descargas».".into(),
        DownloadError::NotYet => {
            "Este vídeo no se puede ver hasta que termine la descarga, que sigue en curso.".into()
        }
        DownloadError::Storage(_) => "No se puede escribir en esa carpeta.".into(),
    }
}

/// Botón que abre el panel, al que vuelve el foco.
pub(crate) const TRIGGER: &str = "movie/download";
