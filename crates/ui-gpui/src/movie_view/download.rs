//! Elegir qué fuente se descarga (HU-140), en el diálogo de fuentes, y
//! dónde se guarda (HU-141).

use super::checks::LinkKey;
use super::ficha::Stage;
use super::{MovieView, OpenActivity, OpenDownloads, Step as Next, Switch, Watch};
use crate::input::{self, Dir, Spot, actions::GoBack};
use crate::screens::library::ActiveLibrary;
use crate::screens::sources::{self, StreamsState, video_size};
use crate::theme;
use crate::torrent_panel::Engine;
use crate::widgets::button::{
    RING_ROOM, SHEET_HEIGHT, TALL, button, glass_icon_button, icon_button, plain_button,
    sheet_glass, tall,
};
use crate::widgets::collection_name::{card, scrim};
use crate::widgets::icon;
use application::{
    DownloadError, DownloadState, DownloadStatus, DownloadedEpisode, Extras, ListStreams,
    ManageDownloads, ManageStorage, NewDownload, SavedTitle, SourceProbe,
};
use domain::{Episode, Stream, StreamSource, Title};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Global, Image, PathPromptOptions, Stateful,
    Window, accesskit::Role, div, prelude::*, px, relative, rems,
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

/// La descarga de una película o de un episodio, con la que no ha terminado por delante.
pub(crate) fn status_of(
    title: &Title,
    episode: Option<(u16, u16)>,
    cx: &App,
) -> Option<DownloadStatus> {
    let mut all = Downloads::get(cx)?.list();
    all.retain(|of| {
        let of = &of.download;
        (of.title.kind, of.title.id) == (title.kind, title.id)
            && of.episode.as_ref().map(|of| (of.season, of.number)) == episode
    });
    let at = (all.iter()).position(|of| of.download.state != DownloadState::Done);
    let at = at.unwrap_or(0);
    (at < all.len()).then(|| all.swap_remove(at))
}

/// Cuánto se lleva recibido, de 0 a 1.
pub(crate) fn portion(of: &application::Download) -> f32 {
    of.size
        .filter(|&size| size > 0)
        .map_or(0., |size| (of.received as f64 / size as f64).min(1.) as f32)
}

/// En qué está una descarga, con su porcentaje si se sabe (CA-185.1, CA-186.2).
pub(crate) fn state_text(of: &application::Download) -> String {
    let percent = |label: &str| match of.size {
        Some(size) if size > 0 => {
            let percent = (portion(of) * 100.) as u32;
            format!("{label} · {} %", percent.min(99))
        }
        _ => label.to_owned(),
    };
    match &of.state {
        DownloadState::Active => percent("Descargando"),
        DownloadState::Paused(Some(DownloadError::NoSpace { missing })) => {
            format!(
                "Faltan {} de espacio. Libera espacio y reanuda.",
                video_size(*missing)
            )
        }
        DownloadState::Paused(Some(error)) => why_not(error),
        DownloadState::Paused(None) => percent("En pausa"),
        DownloadState::Waiting => "En espera".into(),
        DownloadState::Failed(_) => "Descarga detenida".into(),
        DownloadState::Removing => "Borrando…".into(),
        DownloadState::Done => "Completada".into(),
    }
}

/// Las vistas que aún buscan o añaden algo: salir de su pantalla no lo cancela.
#[derive(Default)]
struct Held(Vec<Entity<MovieView>>);

impl Global for Held {}

pub(super) fn keep_alive(cx: &mut Context<MovieView>) {
    let view = cx.entity();
    let held = &mut cx.default_global::<Held>().0;
    if !held.contains(&view) {
        held.push(view);
    }
}

pub(super) fn let_go(cx: &mut Context<MovieView>) {
    let view = cx.entity();
    cx.default_global::<Held>().0.retain(|of| *of != view);
}

/// Pedido que ya está preparando alguno de los episodios solicitados.
pub(crate) fn pending_order(
    title: &Title,
    episodes: &[(u16, u16)],
    cx: &App,
) -> Option<Entity<MovieView>> {
    let held = cx.try_global::<Held>()?;
    held.0
        .iter()
        .find(|view| {
            let view = view.read(cx);
            let subject = view.watch.title();
            (subject.kind, subject.id) == (title.kind, title.id)
                && episodes
                    .iter()
                    .any(|episode| view.order_episodes.contains(episode))
        })
        .cloned()
}

/// Lo que se pide descargar sin abrir nada y espera la propuesta (CA-187.2, CA-187.3).
pub(crate) enum Order {
    /// Lo que enseña esta vista.
    One,
    /// Esos episodios, que empiezan por el de esta vista.
    Season(Vec<Episode>),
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
    probe: Option<SourceProbe>,
    picker: Option<Arc<()>>,
    step: Step,
    /// Se pidió con un solo toque: sin diálogo (CA-185.1).
    quiet: bool,
}

/// En qué punto está el diálogo.
#[derive(Clone)]
enum Step {
    /// Se espera a la persona, con el fallo del intento anterior.
    Asking(Option<String>),
    /// Se está creando el archivo o hay un selector de carpetas abierto.
    Busy,
    /// Ya está en la cola.
    Added,
    /// No cabe: faltan esos bytes (CA-185.2).
    Short(u64),
    Destination(DownloadError),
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

    /// Descarga la propuesta en el destino de siempre, sin preguntar nada (CA-185.1).
    pub(crate) fn download_revealed(&mut self, cx: &mut Context<Self>) {
        if let Some(stream) = self.revealed_stream().cloned() {
            self.fetch_stream(stream, cx);
        }
    }

    /// Añade `stream` o, con una temporada entera, busca las demás. Un torrent con el motor
    /// apagado pide encenderlo primero.
    pub(super) fn fetch_stream(&mut self, stream: Stream, cx: &mut Context<Self>) {
        if self
            .saving
            .as_ref()
            .is_some_and(|saving| matches!(saving.step, Step::Busy))
        {
            return;
        }
        self.download_error = None;
        if matches!(stream.source, StreamSource::Torrent(_)) && self.torrents_on(cx).is_none() {
            self.awaiting = Some(stream);
            return self.ask_engine(cx);
        }
        if self.batch.is_some() {
            return self.plan_batch(&stream, cx);
        }
        self.saving = Some(self.chosen_to_save(stream, true));
        keep_alive(cx);
        self.save(ActiveLibrary::download_folder(cx), false, cx);
    }

    fn chosen_to_save(&self, stream: Stream, quiet: bool) -> Saving {
        let probe = self.checks.probes.get(&LinkKey::from(&stream.source));
        Saving {
            probe: probe.copied(),
            picker: None,
            step: Step::Asking(None),
            stream,
            quiet,
        }
    }

    /// Pide descargar en cuanto haya propuesta, sin que la vista se pinte.
    pub(crate) fn order(&mut self, order: Order, cx: &mut Context<Self>) {
        self.preview();
        self.order_episodes = match &order {
            Order::One => match &self.watch {
                Watch::Episode(_, episode) => vec![(episode.season, episode.number)],
                Watch::Movie(_) => Vec::new(),
            },
            Order::Season(episodes) => episodes.iter().map(|of| (of.season, of.number)).collect(),
        };
        self.ordered = Some(order);
        keep_alive(cx);
        cx.observe_self(Self::run_order).detach();
        self.search(cx);
        cx.notify();
    }

    fn run_order(&mut self, cx: &mut Context<Self>) {
        if self.ordered.is_none() || self.order_consent {
            return;
        }
        self.reveal(cx);
        if let Some(stream) = self.revealed_stream().cloned() {
            if let Some(Order::Season(episodes)) = self.ordered.take() {
                self.batch = Some(episodes);
            }
            self.fetch_stream(stream, cx);
        } else if let Some(trouble) = self.trouble(cx) {
            if self.torrents_on(cx).is_none() && self.only_torrents() {
                self.order_consent = true;
                self.ask_engine(cx);
                return;
            }
            self.ordered = None;
            let why = format!("{}. {}", trouble.title, trouble.text);
            self.fail_download(why, cx);
        }
    }

    fn only_torrents(&self) -> bool {
        let StreamsState::Ready(found) = &self.streams else {
            return false;
        };
        let mut streams = found.report.streams().peekable();
        streams.peek().is_some() && streams.all(|of| matches!(of.source, StreamSource::Torrent(_)))
    }

    pub(super) fn download_engine_changed(&mut self, engine: Engine, cx: &mut Context<Self>) {
        if !self.order_consent {
            return;
        }
        match engine {
            Engine::On => {
                self.order_consent = false;
                self.auto_check(cx);
                cx.notify();
            }
            Engine::Off | Engine::Failed(_) => {
                self.order_consent = false;
                self.ordered = None;
                let why = match engine {
                    Engine::Failed(why) => why,
                    _ => "El motor de torrents sigue apagado.".into(),
                };
                self.fail_download(why, cx);
            }
            _ => {}
        }
    }

    /// Lo que no llegó a pedirse se dice donde iba su botón.
    pub(super) fn fail_download(&mut self, why: String, cx: &mut Context<Self>) {
        self.saving = None;
        self.download_error = Some(why);
        let_go(cx);
        cx.notify();
    }

    /// La descarga completa de la película de esta ficha.
    pub(crate) fn downloaded_film(&self, cx: &gpui::App) -> Option<i64> {
        matches!(self.watch, Watch::Movie(_))
            .then(|| status_of(self.watch.title(), None, cx))
            .flatten()
            .map(|of| of.download)
            .filter(|of| of.state == DownloadState::Done)
            .map(|of| of.id)
    }

    /// El «Descargar» de una ficha, que después dice cómo va (CA-185.1, CA-185.3, CA-185.4).
    pub(crate) fn sheet_download(
        &mut self,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(notice) = self.download_notice(key, true, cx) {
            return notice;
        }
        let episode = match &self.watch {
            Watch::Episode(_, of) => Some((of.season, of.number)),
            Watch::Movie(_) => None,
        };
        let status = status_of(self.watch.title(), episode, cx).map(|of| of.download);
        let done = status
            .as_ref()
            .is_some_and(|of| of.state == DownloadState::Done);
        let listed = status.is_some();
        let busy =
            (self.saving.as_ref()).is_some_and(|of| of.quiet && matches!(of.step, Step::Busy));
        // Sin propuesta aún no hay qué descargar (CA-175.2), ni sin fuentes.
        let off = !listed
            && (busy
                || self.pressed.is_some()
                || (self.revealed.is_none()
                    && (self.proposing()
                        || self.trouble(cx).is_some_and(|trouble| trouble.no_sources))));
        let television = self.television();
        let (size, ink) = (if television { 1.25 } else { 1.1875 }, theme::text());
        let (glyph, label) = match &status {
            Some(of) if done => (
                icon::glyph(icon::DOWNLOADED, ink)
                    .size(rems(size))
                    .into_any_element(),
                "Descargado".to_owned(),
            ),
            Some(of) => (
                icon::progress_ring(portion(of), size, ink).into_any_element(),
                state_text(of),
            ),
            None => (
                icon::glyph(icon::DOWNLOAD, ink)
                    .size(rems(size))
                    .into_any_element(),
                if busy { "Descargando" } else { "Descargar" }.to_owned(),
            ),
        };
        let button = if television {
            glass_icon_button("movie-download", glyph, label)
        } else {
            sheet_glass("movie-download", glyph, label)
        }
        .when(off, |button| button.opacity(0.4));
        let (button, spot) = on_sheet(button, key, television);
        input::clickable(button, spot, cx, move |view, _, _, cx| {
            if done {
                cx.emit(OpenDownloads);
            } else if listed {
                cx.emit(OpenActivity);
            } else if off {
            } else if view.revealed.is_some() {
                view.download_revealed(cx);
            } else if view.preview {
                cx.emit(Stage::Download);
            } else {
                view.open_download(cx);
            }
        })
        .into_any_element()
    }

    /// En el sitio del botón: la búsqueda, que no cabe (CA-185.2) o por qué no se pudo. `sheet`
    /// dice que es una ficha, donde además se ofrece elegir otra fuente.
    pub(crate) fn download_notice(
        &self,
        key: &'static str,
        sheet: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let quiet = self.saving.as_ref().filter(|of| of.quiet);
        let (mut short, mut text, mut again) = (
            None,
            self.download_error.clone(),
            sheet && self.download_error.is_some(),
        );
        let mut destination = false;
        if self.ordered.is_some() {
            text = Some("Buscando fuentes…".to_owned());
        }
        match quiet.map(|of| &of.step) {
            Some(Step::Short(missing)) => short = Some(*missing),
            Some(Step::Asking(Some(why))) => (text, again) = (Some(why.clone()), sheet),
            Some(Step::Destination(error)) => {
                let why = why_not(error);
                text = Some(text.map_or(why.clone(), |note| format!("{why} {note}")));
                destination = true;
            }
            Some(Step::Busy) => text = Some("Añadiendo…".into()),
            _ => {}
        }
        if let Some((missing, note, retry)) = self.batch_notice() {
            (short, text, destination) = (missing, note, retry);
        }
        if short.is_none() && text.is_none() {
            return None;
        }
        let television = self.television();
        let ink = if short.is_some() {
            theme::warning()
        } else {
            theme::text_secondary()
        };
        let text = match short {
            Some(missing) => {
                let warning = format!("Faltan {} de espacio", video_size(missing));
                match text {
                    Some(note) => format!("{warning}. {note}"),
                    None => warning,
                }
            }
            None => text?,
        };
        let folder = short.is_some() || destination;
        let action = |id: &'static str, label: &'static str| {
            let face = button(id, label, theme::surface_2())
                .role(Role::Button)
                .py_2()
                .flex_none();
            match (sheet, television) {
                // En la ficha mide como el botón de al lado.
                (true, _) => face.self_stretch().flex().items_center(),
                (false, true) => tall(face),
                (false, false) => face,
            }
        };
        let spot = || {
            let spot = Spot::new(key);
            if television {
                spot.toward(Dir::Right, sources::TRIGGER)
            } else {
                spot
            }
        };
        let folder = folder.then(|| {
            input::clickable(
                action("sheet-folder", "Elegir carpeta…"),
                spot(),
                cx,
                |view, _, _, cx| view.choose_folder(cx),
            )
            .debug_selector(|| "sheet-folder".into())
        });
        let again = (again && folder.is_none()).then(|| {
            input::clickable(
                action("sheet-other-download", "Elegir otra fuente"),
                spot(),
                cx,
                |view, _, _, cx| {
                    view.saving = None;
                    view.download_error = None;
                    if view.preview {
                        cx.emit(Stage::Download);
                    } else {
                        view.open_download(cx);
                    }
                },
            )
            .debug_selector(|| "sheet-other-download".into())
        });
        let inside = destination.then(|| {
            input::clickable(
                action("sheet-inside", "En la aplicación"),
                Spot::new(format!("{key}/inside")),
                cx,
                |view, _, _, cx| {
                    if view.planning.is_some() {
                        view.save_batch(None, true, cx);
                    } else {
                        view.save(None, true, cx);
                    }
                },
            )
            .debug_selector(|| "sheet-inside".into())
        });
        Some(
            div()
                .debug_selector(|| "sheet-download-notice".into())
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                // En la ficha ocupa el alto del botón al que sustituye, con letra que cabe en él
                // (CA-185.5).
                .when(sheet, |notice| {
                    // La cara del botón de al lado queda dentro del aire de su anillo de foco.
                    let notice = if television {
                        notice
                            .min_h(rems(TALL))
                            .py(px(RING_ROOM))
                            .text_size(rems(1.1))
                    } else {
                        let notice = notice.min_h(rems(SHEET_HEIGHT)).my(px(RING_ROOM));
                        notice.text_size(rems(0.9375))
                    };
                    notice.line_height(relative(1.3))
                })
                .child(
                    div()
                        .max_w(rems(22.))
                        .text_color(ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text),
                )
                .children(folder)
                .children(inside)
                .children(again)
                .into_any_element(),
        )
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
        self.saving = Some(self.chosen_to_save(stream.clone(), false));
        input::open_dialog(WHERE, cx);
        cx.notify();
    }

    /// Cierra el diálogo. Si ya se añadió, también el panel de fuentes.
    fn close_saving(&mut self, cx: &mut Context<Self>) {
        if self
            .saving
            .as_ref()
            .is_some_and(|of| matches!(of.step, Step::Busy))
        {
            return;
        }
        let Some(saving) = self.saving.take() else {
            return;
        };
        input::close_dialog(WHERE, cx);
        if saving.picker.is_some() {
            let_go(cx);
        }
        if matches!(saving.step, Step::Added) {
            self.dismiss_sources(cx);
        }
        cx.notify();
    }

    /// Si se puede elegir dónde: mientras se guarda, los botones siguen a la vista sin hacer nada.
    fn asking(&self) -> bool {
        (self.saving.as_ref())
            .is_some_and(|saving| matches!(saving.step, Step::Asking(_)) && saving.picker.is_none())
    }

    /// Abre el selector del sistema; cancelarlo deja el diálogo como estaba (CA-141.1).
    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let token = Arc::new(());
        let batch = if let Some(planning) = self.planning.as_mut() {
            if !planning.start_picker(token.clone()) {
                return;
            }
            true
        } else if let Some(saving) = self.saving.as_mut() {
            if saving.picker.is_some() || matches!(saving.step, Step::Busy | Step::Added) {
                return;
            }
            saving.picker = Some(token.clone());
            false
        } else {
            return;
        };
        keep_alive(cx);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Guardar aquí".into()),
        });
        cx.spawn(async move |this, cx| {
            let picked = picked.await.map(|picked| picked.map(|paths| paths?.pop()));
            this.update(cx, |view, cx| {
                let same = if batch {
                    view.planning
                        .as_mut()
                        .is_some_and(|of| of.finish_picker(&token))
                } else {
                    view.saving.as_mut().is_some_and(|of| {
                        let same = of.picker.as_ref().is_some_and(|of| Arc::ptr_eq(of, &token));
                        if same {
                            of.picker = None;
                        }
                        same
                    })
                };
                if !same {
                    return;
                }
                let_go(cx);
                match picked {
                    Ok(Ok(Some(folder))) if batch => view.save_batch(Some(folder), true, cx),
                    Ok(Ok(Some(folder))) => view.save(Some(folder), true, cx),
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "no se pudo abrir el selector de carpetas");
                        let why = "No se pudo abrir el selector de carpetas.".to_owned();
                        if let Some(planning) = view.planning.as_mut().filter(|_| batch) {
                            planning.picker_error(why);
                        } else if view.saving.as_ref().is_some_and(|of| of.quiet) {
                            view.download_error = Some(why);
                        } else {
                            view.saving_step(Step::Asking(Some(why)), cx);
                        }
                        cx.notify();
                    }
                    _ => cx.notify(),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Añade lo elegido a la cola: en `folder` o, sin ella, dentro de la aplicación.
    fn save(&mut self, folder: Option<PathBuf>, remember: bool, cx: &mut Context<Self>) {
        let Some(saving) = &self.saving else {
            return;
        };
        if saving.picker.is_some() || matches!(saving.step, Step::Busy | Step::Added) {
            return;
        }
        let imdb = self.query.as_ref().and_then(|query| query.imdb_id());
        let (Some(imdb), Some(downloads)) = (imdb, Downloads::get(cx)) else {
            let why = "Las descargas no están disponibles. Reinicia vttvBox.".to_owned();
            return self.saving_step(Step::Asking(Some(why)), cx);
        };
        let title = self.watch.title();
        // Desde la biblioteca el título llega sin año: lo dice su ficha.
        let sheet = self.detail.details().and_then(|details| details.title.year);
        let episode = match &self.watch {
            Watch::Episode(_, of) => Some(DownloadedEpisode {
                season: of.season,
                number: of.number,
                name: of.name.clone(),
            }),
            Watch::Movie(_) => None,
        };
        let (stream, probe) = (saving.stream.clone(), saving.probe);
        let mut new = NewDownload {
            imdb: imdb.to_owned(),
            title: SavedTitle::from(title),
            episode,
            detail: None,
            year: title.year.or(sheet),
            size: None,
            source: stream.source.clone(),
            folder: folder.clone(),
        };
        if new.episode.is_none() {
            new.detail = self.download_traits(&stream, cx);
        }
        let service = self.service.clone();
        self.download_error = None;
        keep_alive(cx);
        self.saving_step(Step::Busy, cx);
        cx.spawn(async move |this, cx| {
            let added = cx
                .background_executor()
                .spawn(async move {
                    new.size = checked_size(service.as_ref(), &stream, probe.as_ref())
                        .map_err(SaveError::Source)?;
                    downloads.add(&new).map_err(SaveError::Queue)
                })
                .await;
            this.update(cx, |view, cx| {
                let_go(cx);
                let quiet = view.saving.as_ref().is_some_and(|of| of.quiet);
                let step = match added {
                    Ok(id) => {
                        if remember {
                            ActiveLibrary::set_download_folder(folder.as_deref(), cx);
                        }
                        view.keep_extras(id, cx);
                        if quiet {
                            // El botón ya lo dice.
                            view.saving = None;
                            return cx.notify();
                        }
                        Step::Added
                    }
                    Err(SaveError::Queue(error)) => {
                        tracing::warn!(%error, "no se pudo añadir una descarga");
                        match error {
                            DownloadError::NoSpace { missing } if quiet => Step::Short(missing),
                            DownloadError::Storage(_) if quiet => Step::Destination(error),
                            _ => Step::Asking(Some(why_not(&error))),
                        }
                    }
                    Err(SaveError::Source(why)) => Step::Asking(Some(why)),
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
        let (stream, (title, episode)) = (saving.stream.clone(), self.watch.parts());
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
                let (subtitles, failed) = service.external_subtitles(
                    &title,
                    episode.as_ref(),
                    &stream,
                    &wanted,
                    connection,
                );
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
        let saving = self.saving.as_ref().filter(|of| !of.quiet)?;
        let added = matches!(saving.step, Step::Added);
        let (title, text) = if added {
            let text = "Su avance está en Biblioteca, en «Descargas».".to_owned();
            ("Descarga añadida", text)
        } else {
            let size = match saving.probe.as_ref().and_then(|probe| probe.size) {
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
                        view.save(None, true, cx);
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
enum SaveError {
    Source(String),
    Queue(DownloadError),
}

pub(super) fn checked_size(
    service: Result<&ListStreams, &String>,
    stream: &Stream,
    probe: Option<&SourceProbe>,
) -> Result<Option<u64>, String> {
    match probe {
        Some(probe) => downloadable_size(probe),
        None => file_size(service, stream),
    }
}

fn downloadable_size(probe: &SourceProbe) -> Result<Option<u64>, String> {
    if probe.hls {
        return Err("Es una lista HLS y no se puede descargar. Elige otra.".into());
    }
    Ok(probe.size)
}

pub(super) fn file_size(
    service: Result<&ListStreams, &String>,
    stream: &Stream,
) -> Result<Option<u64>, String> {
    let StreamSource::Url(url) = &stream.source else {
        return Ok(stream.size());
    };
    match service.map(|service| service.answers(url, stream.size())) {
        Ok(Ok((_, probe))) => downloadable_size(&probe),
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

/// Descargas de prueba que aceptan lo que se pida: la que corre se queda en el 34 %.
#[cfg(test)]
pub(crate) mod fake {
    use application::{
        Download, DownloadError, DownloadState, DownloadStore, Extras, LinkDownloader,
        ManageDownloads, MediaSource, NewDownload, Progress,
    };
    use domain::StreamSource;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub(crate) struct Store {
        saved: Mutex<Vec<Download>>,
        /// Lo que se pidió añadir.
        pub added: Mutex<Vec<NewDownload>>,
        /// Lo libre fuera de una carpeta elegida, que siempre tiene sitio.
        pub free: AtomicU64,
        /// Carpetas a las que les falla el alta.
        pub unavailable: Mutex<Vec<PathBuf>>,
    }

    impl DownloadStore for Store {
        fn list(&self) -> Result<Vec<Download>, DownloadError> {
            Ok(self.saved.lock().unwrap().clone())
        }
        fn add(&self, new: &NewDownload) -> Result<Download, DownloadError> {
            if new
                .folder
                .as_ref()
                .is_some_and(|dir| self.unavailable.lock().unwrap().contains(dir))
            {
                return Err(DownloadError::Storage("carpeta desconectada".into()));
            }
            let mut added = self.added.lock().unwrap();
            added.push(new.clone());
            Ok(Download {
                id: 100 + added.len() as i64,
                imdb: new.imdb.clone(),
                title: new.title.clone(),
                episode: new.episode.clone(),
                detail: new.detail.clone(),
                year: new.year,
                size: Some(100),
                received: 0,
                folder: new.folder.clone(),
                file: "a".into(),
                state: DownloadState::Waiting,
            })
        }
        fn source(&self, _: i64) -> Result<StreamSource, DownloadError> {
            Ok(StreamSource::Url("http://127.0.0.1/a.mp4".into()))
        }
        fn partial(&self, _: &Download) -> Result<PathBuf, DownloadError> {
            Ok(PathBuf::from("a"))
        }
        fn save(&self, _: i64, _: u64, _: Option<u64>) -> Result<(), DownloadError> {
            Ok(())
        }
        fn finish(&self, _: &Download) -> Result<(String, u64), DownloadError> {
            Ok(("a".into(), 100))
        }
        fn discard(&self, _: &Download) -> Result<(), DownloadError> {
            Ok(())
        }
        fn delete(&self, _: &Download) -> Result<(), DownloadError> {
            Ok(())
        }
        fn file(&self, _: &Download) -> Option<PathBuf> {
            None
        }
        fn open(&self, _: &Download) -> Result<Box<dyn MediaSource>, DownloadError> {
            Err(DownloadError::NotYet)
        }
        fn keep(&self, _: &Download, _: &Extras) -> Result<(), DownloadError> {
            Ok(())
        }
        fn extras(&self, _: &Download) -> Extras {
            Extras::default()
        }
        fn free_space(&self, folder: Option<&Path>) -> Option<u64> {
            folder.map_or(Some(self.free.load(Ordering::SeqCst)), |_| Some(u64::MAX))
        }
    }

    struct Links;

    impl LinkDownloader for Links {
        fn download(&self, _: &str, _: &Path, progress: &Progress) -> Result<(), DownloadError> {
            progress.begin(34, Some(100));
            while !progress.stopped() {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Err(DownloadError::Stopped)
        }
    }

    /// Una cola nueva sobre `saved`, con sitio de sobra.
    pub(crate) fn queue(saved: Vec<Download>) -> (Arc<Store>, ManageDownloads) {
        let store = Arc::new(Store {
            saved: Mutex::new(saved),
            free: AtomicU64::new(u64::MAX),
            ..Store::default()
        });
        let downloads = ManageDownloads::new(store.clone(), Arc::new(Links)).unwrap();
        (store, downloads)
    }
}
