//! Pantalla principal: listas de películas y series, y la ficha abierta.

mod activity;
mod browse;
#[path = "home.rs"]
mod home;
mod shelves;

use self::browse::Browse;
use crate::compose::Services;
use crate::input::{self, actions::GoBack};
use crate::movie_view::{
    Back, MovieView, OpenActivity, OpenAddons, OpenDownloads, OpenKey, OpenTitle, PlaybackChanged,
    Watch,
};
use crate::player::controls::{NextEpisode, PreviousEpisode, Step};
use crate::player::monitor::Monitor;
use crate::screens::library::{self, Languages, Library, SkipIntros};
use crate::screens::search::Search;
use crate::screens::series::SeriesView;
use crate::screens::sources;
use crate::settings::addons::{self, AddonsPanel};
use crate::settings::video::VideoChoice;
use crate::settings::{self, Section};
use crate::shell::{self, Destination};
use crate::theme;
use crate::torrent_panel::{self, Engine, TorrentPanel};
use crate::widgets::add_to_panel::AddToPanel;
use crate::widgets::avatar::LiveAvatar;
use application::ProgressEntry;
use application::{
    BrowseCatalog, Catalog, DiscoverCatalog, DisplayMode, Home, ListStreams, ManageSettings,
    MetadataError, NavPlace, Player, VideoPath,
};
use domain::{Profile, Title, TitleKind};
use gpui::{
    Context, Div, Entity, EventEmitter, Image, ScrollHandle, Window, div, prelude::*, px, rems,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

pub(super) enum State {
    Loading,
    Failed(String),
    Ready(Catalog),
}

/// Suelta una imagen con su textura.
fn release(image: Arc<Image>, window: &mut Window, cx: &mut gpui::App) {
    if let Some(decoded) = image.clone().get_render_image(window, cx) {
        cx.drop_image(decoded, Some(window));
    }
    image.remove_asset(cx);
}

/// La persona pidió cambiar de perfil desde su avatar (CA-23.5).
pub struct SwitchProfile;

impl EventEmitter<SwitchProfile> for CatalogView {}

/// Aplicación de un perfil: la navegación y la pantalla que se está viendo.
pub struct CatalogView {
    profile: Profile,
    profile_settings: Entity<super::profiles::ProfilesView>,
    playback_settings: Entity<settings::playback::Panel>,
    service: Option<BrowseCatalog>,
    state: State,
    pub(super) posters: HashMap<String, Arc<Image>>,
    /// Pósters que pidió la rejilla, del más antiguo al más nuevo, para liberar los viejos.
    poster_order: VecDeque<String>,
    requested: HashSet<String>,
    /// Los que no están guardados en el dispositivo: hay que descargarlos.
    unsaved: HashSet<String>,
    inflight: usize,
    /// Pósters que no se pudieron bajar: su tarjeta muestra el nombre y no un bloque.
    failed: HashSet<String>,
    /// Pósters de lo que se ve: el tope de memoria no los retira.
    pub(super) in_view: HashSet<String>,
    /// Imágenes retiradas, cuya textura se libera al pintar el siguiente fotograma.
    stale: Vec<Arc<Image>>,
    /// Destacados de Inicio y el que se muestra (HU-15).
    featured: Vec<Title>,
    featured_at: usize,
    /// El destacado que se pinta: el elegido, o el anterior mientras llega la foto de aquel.
    hero_at: Option<usize>,
    /// Venció la espera de la foto, y número de la espera en curso (CA-54.2).
    hero_overdue: bool,
    hero_wait: u64,
    /// Filas de títulos de Inicio: las dos de populares y una por género (HU-51).
    home_rows: Vec<(TitleKind, Browse)>,
    /// Dónde empiezan esas filas dentro de la página, medido al pintar.
    feed_top: Rc<Cell<f32>>,
    /// Películas y Series: género, títulos cargados y posición (HU-21).
    movies: Browse,
    series: Browse,
    discover: Result<DiscoverCatalog, String>,
    addons: Entity<AddonsPanel>,
    /// Panel del proveedor de metadatos, en Configuración.
    pub(crate) metadata: Entity<settings::metadata::MetadataPanel>,
    /// La mascota de las pantallas sin catálogo.
    pub(super) mascot: Rc<RefCell<Option<super::mascot::Mascot>>>,
    /// Sección Almacenamiento de Configuración.
    pub(crate) storage: Entity<settings::storage::StoragePanel>,
    /// Almacenamiento está a la vista: al entrar se mide otra vez (HU-137).
    storage_shown: bool,
    home_scroll: ScrollHandle,
    /// Fichas de los títulos de Inicio; se piden después de medir la conexión (`art_ready`).
    art: home::Art,
    art_ready: bool,
    /// Fichas de Inicio que salieron del disco y falta renovar (AD-112).
    saved_art: HashSet<(TitleKind, u64)>,
    /// Las listas que se ven son de esta sesión, y hay algo suyo sin guardar.
    home_fresh: bool,
    home_unsaved: bool,
    /// Tono sacado de cada foto de Inicio, por su dirección.
    pub(super) tints: HashMap<String, gpui::Rgba>,
    /// Títulos de Inicio cuya foto no hay que esperar: no tienen o falló.
    no_photo: HashSet<(TitleKind, u64)>,
    movies_scroll: ScrollHandle,
    series_scroll: ScrollHandle,
    streams: Result<ListStreams, String>,
    player: Result<Arc<dyn Player>, String>,
    torrents: Entity<TorrentPanel>,
    /// Película o serie abierta, que ocupa el lugar de las listas.
    opened: Option<Opened>,
    /// Fichas que quedan debajo de la abierta, tras elegir un título de «Más como esta».
    trail: Vec<Opened>,
    destination: Destination,
    pub(super) library: Library,
    pub(super) search: Search,
    /// «Agregar a» del destacado de Inicio (HU-24).
    add_to: AddToPanel,
    /// Sección de Configuración, conservada durante la sesión (CA-27.7).
    section: Section,
    /// Modo de pantalla (HU-10), leído al abrir y cambiado sin reiniciar.
    mode: DisplayMode,
    settings: Result<ManageSettings, String>,
    /// El indicador de descargas y «Actividad» (HU-186).
    activity: activity::Activity,
}

/// Lo que ocupa el lugar de las listas al elegir un título.
#[derive(Clone)]
enum Opened {
    Movie(Entity<MovieView>),
    Series(Entity<SeriesView>),
}

impl CatalogView {
    /// Crea la vista del perfil y empieza a cargar Inicio.
    pub fn new(services: Services, profile: Profile, cx: &mut Context<Self>) -> Self {
        let Services {
            catalog: service,
            discover,
            search,
            store,
            player,
            torrents,
        } = services;
        let profile_settings = cx.new(|cx| {
            super::profiles::ProfilesView::for_settings(
                store
                    .as_ref()
                    .map(|s| s.profiles.clone())
                    .map_err(Clone::clone),
                &profile,
                cx,
            )
        });
        cx.observe(&profile_settings, |_, _, cx| cx.notify())
            .detach();
        let playback_settings = cx.new(|cx| {
            settings::playback::Panel::new(
                &profile,
                store.as_ref().ok().map(|s| s.settings.clone()),
                cx,
            )
        });
        cx.observe(&playback_settings, |_, _, cx| cx.notify())
            .detach();
        let setup = store.as_ref().ok().and_then(|s| s.setup.clone());
        let storage = store.as_ref().ok().and_then(|store| store.storage.clone());
        let images = setup.as_ref().and_then(|setup| setup.images.clone());
        if let Some(storage) = storage.clone() {
            cx.set_global(crate::movie_view::download::Disk(storage));
        }
        if let Some(downloads) = store.as_ref().ok().and_then(|s| s.downloads.clone()) {
            if let Ok(torrents) = &torrents {
                downloads.use_torrents(torrents.clone());
            }
            cx.set_global(crate::movie_view::download::Downloads(downloads));
        }
        let profiles = store.as_ref().ok().map(|store| store.profiles.clone());
        let storage = cx.new(|_| {
            settings::storage::StoragePanel::new(storage)
                .with_images(images)
                .with_profile(profiles, &profile)
        });
        let metadata = cx.new(|cx| settings::metadata::MetadataPanel::new(setup, cx));
        // Su campo también se pinta en las pantallas sin catálogo (HU-145).
        cx.observe(&metadata, |_, _, cx| cx.notify()).detach();
        let (addons, streams, settings, progress) = match store {
            Ok(store) => (
                Ok(store.addons),
                store.streams,
                Ok(store.settings),
                Ok(store.progress),
            ),
            Err(error) => (
                Err(error.clone()),
                Err(error.clone()),
                Err(error.clone()),
                Err(error),
            ),
        };
        let mode = settings
            .as_ref()
            .ok()
            .and_then(|settings| settings.display_mode().ok())
            .unwrap_or_default();
        let place = (settings.as_ref().ok()).and_then(|settings| settings.nav_place().ok());
        cx.set_global(theme::Nav(place.unwrap_or_default()));
        let addons = cx.new(|cx| AddonsPanel::new(addons, cx));
        let torrents = cx.new(|_| TorrentPanel::new(torrents));
        // El aviso y el control se pintan desde aquí: un cambio del motor repinta la ventana.
        cx.observe(&torrents, Self::activity_engine_changed)
            .detach();
        torrents.update(cx, TorrentPanel::resume);
        let (service, state) = match service {
            Ok(service) => (Some(service), State::Loading),
            Err(message) => (None, State::Failed(message)),
        };
        // Al cerrar la vista o cambiar de perfil se liberan las imágenes decodificadas.
        cx.on_release(|view, cx| {
            for (_, image) in view.posters.drain() {
                image.remove_asset(cx);
            }
        })
        .detach();
        let mut view = Self {
            library: Library::new(progress, profile.id),
            search: Search::new(search, cx),
            add_to: AddToPanel::default(),
            profile,
            profile_settings,
            playback_settings,
            service,
            state,
            posters: HashMap::new(),
            poster_order: VecDeque::new(),
            requested: HashSet::new(),
            unsaved: HashSet::new(),
            inflight: 0,
            failed: HashSet::new(),
            in_view: HashSet::new(),
            stale: Vec::new(),
            featured: Vec::new(),
            featured_at: 0,
            hero_at: None,
            hero_overdue: false,
            hero_wait: 0,
            home_rows: Vec::new(),
            feed_top: Rc::default(),
            movies: Browse::new(),
            series: Browse::new(),
            discover,
            addons,
            metadata,
            mascot: Rc::default(),
            storage,
            storage_shown: false,
            home_scroll: ScrollHandle::new(),
            art: home::Art::new(),
            art_ready: false,
            saved_art: HashSet::new(),
            home_fresh: false,
            home_unsaved: false,
            tints: HashMap::new(),
            no_photo: HashSet::new(),
            movies_scroll: ScrollHandle::new(),
            series_scroll: ScrollHandle::new(),
            streams,
            player,
            torrents,
            opened: None,
            trail: Vec::new(),
            destination: Destination::Home,
            section: Section::default(),
            mode,
            settings,
            activity: Default::default(),
        };
        view.start_load(cx);
        Self::watch_downloads(cx);
        view
    }

    /// Muestra el último Inicio guardado y pide las listas nuevas; también es el Reintentar del estado sin conexión.
    fn start_load(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.state = State::Loading;
        // Al reintentar se vuelven a pedir las fichas que fallaron.
        let no_photo = std::mem::take(&mut self.no_photo);
        self.art
            .retain(|key, details| details.is_some() && !no_photo.contains(key));
        self.home_rows.clear();
        cx.spawn(async move |this, cx| {
            let saved = service.clone();
            let saved = cx
                .background_executor()
                .spawn(async move { saved.saved_home() })
                .await;
            if let Some((home, art)) = saved {
                this.update(cx, |view, cx| view.show_saved(home, art, cx))
                    .ok();
            }
            let result = cx
                .background_executor()
                .spawn(async move { service.load_home() })
                .await;
            this.update(cx, |view, cx| view.loaded(result, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn opened_movie(&self) -> Option<Entity<MovieView>> {
        match &self.opened {
            Some(Opened::Movie(movie)) => Some(movie.clone()),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(super) fn television_for_test(&mut self, cx: &mut Context<Self>) {
        self.set_mode(DisplayMode::Television, cx);
    }

    /// Aplica el modo al instante y lo guarda; si no se puede guardar, rige esta sesión.
    fn set_mode(&mut self, mode: DisplayMode, cx: &mut Context<Self>) {
        self.mode = mode;
        for opened in self.trail.iter().chain(&self.opened) {
            match opened {
                Opened::Movie(movie) => movie.update(cx, |view, cx| view.set_mode(mode, cx)),
                Opened::Series(series) => series.update(cx, |view, cx| view.set_mode(mode, cx)),
            }
        }
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_display_mode(mode).map_err(|error| error.to_string()))
        {
            tracing::warn!(%error, "no se pudo guardar el modo de pantalla");
        }
        cx.notify();
    }

    /// Como `set_mode`: rige al instante (CA-73.1).
    fn set_nav_place(&mut self, place: NavPlace, cx: &mut Context<Self>) {
        cx.set_global(theme::Nav(place));
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_nav_place(place).map_err(|error| error.to_string()))
        {
            tracing::warn!(%error, "no se pudo guardar el sitio de la barra");
        }
        cx.notify();
    }

    /// Como `set_mode`: rige al instante aunque no se pueda guardar (CA-61.1).
    fn set_languages(&mut self, on: bool, cx: &mut Context<Self>) {
        cx.set_global(Languages(on));
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_languages(on).map_err(|error| error.to_string()))
        {
            tracing::warn!(%error, "no se pudo guardar el uso de los idiomas");
        }
        cx.notify();
    }

    /// Como `set_mode`: rige al instante aunque no se pueda guardar (CA-102.2).
    fn set_skip_intros(&mut self, on: bool, cx: &mut Context<Self>) {
        cx.set_global(SkipIntros(on));
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_skip_intros(on).map_err(|error| error.to_string()))
        {
            tracing::warn!(%error, "no se pudo guardar si se omiten las intros");
        }
        cx.notify();
    }

    /// Como `set_mode`: rige al instante aunque no se pueda guardar (CA-107.3).
    fn set_live_avatar(&mut self, on: bool, cx: &mut Context<Self>) {
        cx.set_global(LiveAvatar(on));
        if let Err(error) = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_live_avatar(on).map_err(|error| error.to_string()))
        {
            tracing::warn!(%error, "no se pudo guardar si se anima el avatar");
        }
        cx.notify();
    }

    /// Se usa al reiniciar, así que solo cuenta si se pudo guardar (CA-120.3).
    /// Igual (CA-119.1).
    fn set_resource_monitor(&mut self, on: bool, cx: &mut Context<Self>) {
        Monitor::offer(on, cx);
        if let Err(error) = self.settings.as_ref().map_err(Clone::clone).and_then(|s| {
            s.set_resource_monitor(on)
                .map_err(|error| error.to_string())
        }) {
            tracing::warn!(%error, "no se pudo guardar si se ofrece el monitor de recursos");
        }
        cx.notify();
    }

    fn set_video_path(&mut self, path: VideoPath, cx: &mut Context<Self>) {
        let saved = self
            .settings
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|s| s.set_video_path(path).map_err(|error| error.to_string()))
            .inspect_err(|error| tracing::warn!(%error, "no se pudo guardar la opción de vídeo"));
        VideoChoice::choose(path, saved.is_ok(), cx);
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn featured_names(&self) -> Vec<String> {
        self.featured
            .iter()
            .map(|title| title.name.clone())
            .collect()
    }

    /// Pantalla y sección de Configuración en que se está.
    pub(crate) fn place(&self) -> (Destination, Section) {
        (self.destination, self.section)
    }

    /// Vuelve a una pantalla y sección, tras recrear la vista.
    pub(crate) fn restore(
        &mut self,
        (to, section): (Destination, Section),
        cx: &mut Context<Self>,
    ) {
        self.section = section;
        self.go(to, cx);
    }

    /// Elegir un destino de la barra cierra la ficha abierta (CA-09.3). El foco se queda en el
    /// elemento de la barra que se eligió: el origen de la ficha ya no tiene a dónde volver.
    pub(super) fn go(&mut self, to: Destination, cx: &mut Context<Self>) {
        // Un episodio abierto también dejó su ficha en la pila de foco.
        if matches!(&self.opened, Some(Opened::Series(series)) if series.read(cx).has_episode()) {
            input::forget_screen(cx);
        }
        if self.opened.take().is_some() {
            input::forget_screen(cx);
        }
        for _ in self.trail.drain(..) {
            input::forget_screen(cx);
        }
        if self.destination == Destination::Library && to != Destination::Library {
            self.library.leave_collections(cx);
        }
        if self.destination == Destination::Library {
            self.library.leave_download_page(cx);
        }
        self.destination = to;
        match to {
            Destination::Library => self.library.reload(),
            Destination::Home => self.library.reload_home(),
            // CA-22.1: Buscar abre con el campo enfocado.
            Destination::Search => input::focus_initial(cx),
            // Los addons pudieron cambiar en Configuración.
            Destination::Movies => self.movies.catalogs_asked = false,
            Destination::Series => self.series.catalogs_asked = false,
            Destination::Settings => {}
        }
        cx.notify();
    }

    /// Los botones laterales del mando cambian de sección si nada tapa la pantalla (CA-121.2).
    fn go_beside(&mut self, step: Step, cx: &mut Context<Self>) {
        if input::top_dialog(cx).is_some() {
            return;
        }
        self.go(self.destination.beside(step), cx);
        input::focus_initial(cx);
    }

    /// Abre una película (HU-03) o una serie (HU-06) en lugar de las listas.
    pub(super) fn open(&mut self, title: Title, window: &mut Window, cx: &mut Context<Self>) {
        input::open_screen(window, cx);
        self.trail.extend(self.opened.take());
        let (streams, player) = (self.streams.clone(), self.player.clone());
        let torrents = self.torrents.clone();
        let opened = match title.kind {
            TitleKind::Movie => {
                let movie = self.movie(Watch::Movie(title), window, cx);
                movie.update(cx, MovieView::search);
                Opened::Movie(movie)
            }
            TitleKind::Series => {
                // Las series solo se listan si hay catálogo, así que siempre hay servicio.
                let Some(catalog) = self.service.clone() else {
                    return;
                };
                let series = cx.new(|cx| {
                    let mut series = SeriesView::new(title, catalog, streams, player, torrents, cx);
                    series.set_mode(self.mode, cx);
                    series.track_progress(self.library.progress());
                    series
                });
                cx.subscribe(&series, |this, _, _: &OpenAddons, cx| this.open_addons(cx))
                    .detach();
                cx.subscribe(&series, |this, _, _: &OpenKey, cx| this.open_key(cx))
                    .detach();
                cx.subscribe(&series, |this, _, _: &OpenDownloads, cx| {
                    this.show_downloads(cx)
                })
                .detach();
                cx.subscribe(&series, |this, _, _: &OpenActivity, cx| {
                    this.open_activity(cx)
                })
                .detach();
                cx.subscribe(&series, |this, _, _: &Back, cx| this.close(cx))
                    .detach();
                cx.subscribe(&series, |_, _, _: &PlaybackChanged, cx| cx.notify())
                    .detach();
                cx.subscribe_in(&series, window, |this, _, OpenTitle(title), window, cx| {
                    this.open(title.clone(), window, cx);
                })
                .detach();
                Opened::Series(series)
            }
        };
        self.opened = Some(opened);
        cx.notify();
    }

    fn movie(
        &self,
        watch: Watch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<MovieView> {
        let movie = cx.new(|cx| {
            let mut movie = MovieView::new(
                watch,
                self.streams.clone(),
                self.player.clone(),
                self.torrents.clone(),
                window,
                cx,
            );
            movie.track_progress(self.library.progress());
            movie.set_mode(self.mode, cx);
            movie
        });
        cx.subscribe(&movie, |this, _, _: &OpenAddons, cx| this.open_addons(cx))
            .detach();
        cx.subscribe(&movie, |this, _, _: &OpenKey, cx| this.open_key(cx))
            .detach();
        cx.subscribe(&movie, |this, movie, _: &OpenDownloads, cx| {
            let film = movie.read(cx).downloaded_film(cx);
            this.show_downloads(cx);
            // Su póster la reproduce: desde la ficha se llega a su página, donde se quita.
            if let Some(id) = film {
                this.library.open_film_page(id, cx);
            }
        })
        .detach();
        cx.subscribe(&movie, |this, _, _: &OpenActivity, cx| {
            this.open_activity(cx)
        })
        .detach();
        cx.subscribe(&movie, |this, _, _: &Back, cx| this.close(cx))
            .detach();
        cx.subscribe(&movie, |_, _, _: &PlaybackChanged, cx| cx.notify())
            .detach();
        cx.subscribe_in(&movie, window, |this, _, OpenTitle(title), window, cx| {
            this.open(title.clone(), window, cx);
        })
        .detach();
        if let Some(catalog) = self.service.clone() {
            movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
        }
        movie
    }

    /// Retoma lo que se dejó a medias con su última fuente (HU-79). Sin una guardada abre la ficha,
    /// con «Continuar» como botón principal (CA-25.12).
    pub(super) fn open_unfinished(
        &mut self,
        entry: ProgressEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let (Some(source), Some(watch)) = (entry.source.clone(), Watch::from_progress(&entry)) {
            let art = home::backdrop(&self.art, &self.posters, entry.title.kind, entry.title.id);
            input::open_screen(window, cx);
            let movie = self.movie(watch, window, cx);
            movie.update(cx, |movie, cx| movie.play_last(source, art, window, cx));
            self.opened = Some(Opened::Movie(movie));
            cx.notify();
            return;
        }
        // Sin catálogo no hay ficha de serie: se va a las fuentes del episodio.
        if entry.title.kind == TitleKind::Series && self.service.is_none() {
            return self.resume(entry, window, cx);
        }
        self.open(library::openable(&entry.title), window, cx);
        if let Some(Opened::Series(series)) = &self.opened {
            series.update(cx, |view, _| view.ask_for(&entry));
        }
    }

    /// Reproduce una película o un episodio, descargado o en curso; al salir se vuelve a
    /// «Descargas» (CA-142.2).
    pub(super) fn play_download(
        &mut self,
        id: i64,
        from: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(why) = &self.player {
            self.library.download_failed(why.clone());
            return cx.notify();
        }
        let Some((watch, poster)) = self.library.downloaded(id, cx) else {
            return;
        };
        let (Watch::Movie(title) | Watch::Episode(title, _)) = &watch;
        let art = home::backdrop(&self.art, &self.posters, title.kind, title.id).or(poster);
        // Pudo abrirse desde el aviso, que ya no está.
        input::open_screen_from(from, cx);
        let movie = self.movie(watch, window, cx);
        movie.update(cx, |movie, cx| movie.play_film(id, art, window, cx));
        self.opened = Some(Opened::Movie(movie));
        cx.notify();
    }

    /// Va directo a las fuentes, desde una acción del Historial.
    pub(super) fn resume(
        &mut self,
        entry: ProgressEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(watch) = Watch::from_progress(&entry) else {
            return;
        };
        input::open_screen(window, cx);
        let movie = self.movie(watch, window, cx);
        movie.update(cx, MovieView::open_from_library);
        self.opened = Some(Opened::Movie(movie));
        cx.notify();
    }

    fn current_playback<'a>(
        &'a self,
        cx: &'a gpui::App,
    ) -> Option<&'a Entity<crate::player::view::PlayerView>> {
        match &self.opened {
            Some(Opened::Movie(movie)) => movie.read(cx).playback(),
            Some(Opened::Series(series)) => series.read(cx).playback(cx),
            None => None,
        }
    }

    /// Escape cierra el diálogo superior o vuelve en la ficha activa por el mismo camino
    /// que su botón de volver, que detiene la reproducción.
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.destination == Destination::Settings
            && self.section == Section::Profiles
            && self
                .profile_settings
                .update(cx, |view, cx| view.dismiss_priority(cx))
        {
            return;
        }
        match input::top_dialog(cx) {
            Some(activity::ACTIVITY) => self.close_activity(window, cx),
            Some(library::COLLECTION_DIALOG) => self.library.dismiss_collection_dialog(cx),
            Some(library::REMOVE) => self.library.dismiss(cx),
            Some(library::DISCARD) => self.library.keep_download(cx),
            Some(library::WATCH) => self.library.leave_watch(cx),
            Some(addons::DIALOG) => self.addons.update(cx, |panel, cx| panel.dismiss(cx)),
            Some(torrent_panel::DIALOG) => self.torrents.update(cx, |panel, cx| panel.reject(cx)),
            Some(settings::video::DIALOG) => {
                VideoChoice::later(cx);
                cx.notify();
            }
            Some(sources::DIALOG) | None => match self.opened.clone() {
                Some(Opened::Movie(movie)) => movie.update(cx, |view, cx| view.back(window, cx)),
                Some(Opened::Series(series)) => {
                    series.update(cx, |view, cx| view.back(window, cx));
                }
                None if self.destination == Destination::Library
                    && (self.library.close_download_page(cx)
                        || self.library.close_collection(cx)) => {}
                None => cx.propagate(),
            },
            Some(_) => cx.propagate(),
        }
    }

    /// Si se ve la biblioteca, sin ninguna ficha encima.
    pub(super) fn shows_library(&self) -> bool {
        self.opened.is_none() && self.destination == Destination::Library
    }

    fn open_addons(&mut self, cx: &mut Context<Self>) {
        self.section = Section::Sources;
        self.go(Destination::Settings, cx);
        input::focus_initial(cx);
    }

    fn open_key(&mut self, cx: &mut Context<Self>) {
        self.section = Section::Metadata;
        self.go(Destination::Settings, cx);
        input::focus_initial(cx);
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        input::close_screen(cx);
        self.opened = self.trail.pop();
        match &self.opened {
            Some(Opened::Movie(movie)) => movie.update(cx, MovieView::come_back),
            Some(Opened::Series(series)) => series.update(cx, SeriesView::come_back),
            None => {}
        }
        self.library.reload_home();
        if self.opened.is_none() && self.destination == Destination::Library {
            self.library.reload();
        }
        cx.notify();
    }

    /// Primera medición de la conexión, con el póster de la primera película (AD-25), y
    /// después la carga de los pósters: medir a la vez que se descargan cuarenta imágenes
    /// daría una velocidad falsa. Al abrir cada película se mide de nuevo.
    fn measure_then_load_posters(&self, catalog: &Catalog, cx: &mut Context<Self>) {
        let streams = self.streams.clone().ok();
        let poster = catalog.movies.first().and_then(|t| t.poster.clone());
        cx.spawn(async move |this, cx| {
            if let (Some(streams), Some(poster)) = (streams, poster) {
                cx.background_executor()
                    .spawn(async move {
                        let (connection, mbps) = streams.measure_connection(Some(&poster));
                        tracing::info!(?connection, ?mbps, "conexión medida al arrancar");
                    })
                    .await;
            }
            this.update(cx, |view, cx| {
                view.art_ready = true;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn loaded(&mut self, result: Result<Home, MetadataError>, cx: &mut Context<Self>) {
        let shown = matches!(self.state, State::Ready(_));
        match result {
            Ok(home) => {
                self.measure_then_load_posters(&home.popular, cx);
                self.home_fresh = true;
                self.home_unsaved = true;
                self.show_home(home, cx);
            }
            // Sin red se conserva lo guardado (CA-49.7). Una clave rechazada sí se avisa.
            Err(error) if shown && error != MetadataError::Unauthorized => {
                tracing::warn!(%error, "no se pudo renovar Inicio; se muestra lo guardado");
                self.art_ready = true;
            }
            Err(error) => {
                tracing::error!(%error, "no se pudieron cargar las listas");
                let message = crate::messages::metadata(&error, crate::messages::TITLES);
                self.state = State::Failed(message.into());
            }
        }
        cx.notify();
    }
}

impl CatalogView {
    /// La barra, igual en los dos modos y en el mismo sitio en todas las pantallas (AD-116).
    fn header(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let place = theme::nav(cx);
        let strip = match place {
            NavPlace::Top => div().pt_4().pr(rems(theme::right(cx))).flex().justify_end(),
            // Flota a un lado, centrada, sobre el margen que le dejan las pantallas.
            NavPlace::Left | NavPlace::Right => div()
                .absolute()
                .top_0()
                .bottom_0()
                .map(|rail| match place {
                    NavPlace::Left => rail.left_4(),
                    _ => rail.right_4(),
                })
                .flex()
                .items_center(),
        };
        let quiet = self.mode == DisplayMode::Television
            && !input::is_focused(&self.destination.spot_key(), window, cx);
        let activity = self.activity_indicator(cx);
        strip.child(shell::topbar(
            self.destination,
            quiet,
            &self.profile,
            activity,
            cx,
            |this, to, _, cx| this.go(to, cx),
            |this, _, _, cx| this.switch_profile(cx),
        ))
    }

    #[cfg(test)]
    pub(crate) fn profile_name(&self) -> &str {
        &self.profile.name
    }

    fn switch_profile(&mut self, cx: &mut Context<Self>) {
        let on = match self.torrents.read(cx).engine() {
            Engine::Asking | Engine::Starting | Engine::Stopping => return,
            Engine::On => true,
            Engine::Off | Engine::Failed(_) => false,
        };
        if on {
            let catalog = cx.weak_entity();
            self.torrents.update(cx, |panel, cx| {
                panel.turn_off(
                    move |cx| {
                        catalog.update(cx, |_, cx| cx.emit(SwitchProfile)).ok();
                    },
                    cx,
                );
            });
        } else {
            cx.emit(SwitchProfile);
        }
    }
}

impl Render for CatalogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Televisión escala la interfaz entera con un factor sobre el rem (diseno.md).
        window.set_rem_size(px(theme::BASE_REM * theme::scale(self.mode)));
        for image in std::mem::take(&mut self.stale) {
            release(image, window, cx);
        }
        let shown =
            self.opened.is_none() && self.place() == (Destination::Settings, Section::Storage);
        if shown && !self.storage_shown {
            self.storage.update(cx, |panel, cx| panel.measure(cx));
        }
        self.storage_shown = shown;
        let tv = self.mode == DisplayMode::Television;
        let curtain = match &self.opened {
            Some(Opened::Movie(movie)) => movie.read(cx).curtain(cx),
            Some(Opened::Series(series)) => series.read(cx).curtain(cx),
            None => Default::default(),
        };
        // En cuanto hay reproductor se ve él, sin esperar a que la ficha se despeje (CA-184.4).
        if let Some(player) = self.current_playback(cx).cloned() {
            if !player.read(cx).uses_shared_navigation() {
                player.update(cx, crate::player::view::PlayerView::share_navigation);
            }
            let panel = self.activity_panel(window, cx);
            let layer = div()
                .size_full()
                .relative()
                .on_action(cx.listener(|view, _: &GoBack, window, cx| view.back(window, cx)))
                .child(player)
                .children(panel)
                .child(self.torrents.clone());
            return input::root(layer, cx);
        }

        let fill = || div().flex_1().min_w_0().min_h_0();
        let screen = match (&self.opened, self.destination) {
            (Some(Opened::Movie(movie)), _) => vec![fill().child(movie.clone())],
            (Some(Opened::Series(series)), _) => vec![fill().child(series.clone())],
            (None, Destination::Settings) => vec![
                fill().child(settings::screen(
                    self.section,
                    (
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .child(settings::general::general(
                                self.mode,
                                cx,
                                |this, mode, _, cx| this.set_mode(mode, cx),
                            ))
                            .child(settings::general::nav_place(cx, Self::set_nav_place))
                            .child(settings::general::languages(
                                Languages::on(cx),
                                cx,
                                Self::set_languages,
                            ))
                            .child(settings::general::skip_intros(
                                SkipIntros::on(cx),
                                cx,
                                Self::set_skip_intros,
                            )),
                        div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .when(cfg!(target_os = "windows"), |body| {
                                body.child(settings::video::path(
                                    window,
                                    cx,
                                    Self::set_video_path,
                                    |_, cx| cx.restart(),
                                ))
                            })
                            .when(self.section == Section::Video, |body| {
                                body.child(
                                    self.playback_settings
                                        .update(cx, |panel, cx| panel.video(window, cx)),
                                )
                            }),
                        div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .child(settings::performance::live_avatar(
                                cx,
                                Self::set_live_avatar,
                            ))
                            .child(settings::performance::resource_monitor(
                                cx,
                                Self::set_resource_monitor,
                            )),
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(crate::widgets::avatar::ringed_avatar(
                                self.profile.id.0,
                                px(48.),
                                px(4.),
                                crate::widgets::avatar::Life::Whole(false),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme::text_secondary())
                                            .child("Perfil activo"),
                                    )
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(self.profile.name.clone()),
                                    ),
                            ),
                        match self.section {
                            Section::Profiles => self
                                .profile_settings
                                .update(cx, |view, cx| view.settings_content(cx)),
                            Section::Sources => self
                                .playback_settings
                                .update(cx, |panel, cx| panel.limits(window, cx)),
                            _ => div(),
                        },
                    ),
                    (&self.addons, &self.metadata),
                    (&self.torrents, &self.storage),
                    cx,
                    |this, section, _, cx| {
                        this.playback_settings
                            .update(cx, |panel, _| panel.clear_error());
                        this.section = section;
                        cx.notify();
                    },
                    |this, cx| this.switch_profile(cx),
                )),
            ],
            (None, Destination::Library) => {
                vec![fill().child(self.library_screen(window, cx))]
            }
            (None, Destination::Movies) => {
                vec![fill().child(self.browse(TitleKind::Movie, window, cx))]
            }
            (None, Destination::Series) => {
                vec![fill().child(self.browse(TitleKind::Series, window, cx))]
            }
            (None, Destination::Search) => vec![fill().child(self.search_screen(tv, window, cx))],
            (None, Destination::Home) => Vec::new(),
        };
        // Lo que ha bajado una página que pasa bajo la barra: la de Inicio o la de una ficha.
        let under = match &self.opened {
            Some(Opened::Movie(movie)) => Some(movie.read(cx).scroll_y()),
            Some(Opened::Series(series)) => Some(series.read(cx).scroll_y(cx)),
            None => (self.destination == Destination::Home).then(|| self.home_scroll.offset().y),
        };
        let header = self.header(window, cx);
        let header = match curtain.cleared || curtain.returning {
            true => div().child(crate::screens::movie::veil(header, "nav-veil", curtain)),
            false => header,
        };
        let on_top = theme::nav(cx) == NavPlace::Top;
        let root = div()
            .size_full()
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &PreviousEpisode, _, cx| {
                this.go_beside(Step::Previous, cx);
            }))
            .on_action(cx.listener(|this, _: &NextEpisode, _, cx| {
                this.go_beside(Step::Next, cx);
            }))
            .relative()
            .flex()
            .bg(theme::bg())
            .text_color(theme::text());
        let root = if let Some(offset) = under {
            // La foto ocupa la ventana a lo ancho y la barra se queda fija encima.
            let page = if self.opened.is_none() {
                vec![self.home(window, cx)]
            } else {
                screen
                    .into_iter()
                    .map(IntoElement::into_any_element)
                    .collect()
            };
            let root = root.child(div().absolute().inset_0().flex().children(page));
            if on_top {
                root.child(theme::under_bar(-offset, window.rem_size()))
                    .child(div().absolute().top_0().left_0().w_full().child(header))
            } else {
                root.child(theme::beside_bar(theme::nav(cx))).child(header)
            }
        } else {
            // Las rejillas llegan hasta el borde inferior de la ventana (CA-57.4).
            let grid = matches!(
                self.destination,
                Destination::Movies | Destination::Series | Destination::Search
            );
            let (above, beside) = if on_top {
                (Some(header), None)
            } else {
                (None, Some(header))
            };
            root.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .when(!on_top, |page| page.pt_6())
                    .children(above)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .pl(rems(theme::left(cx)))
                            .pr(rems(theme::right(cx)))
                            .when(!grid, |body| body.pb_4())
                            .children(screen),
                    ),
            )
            .children(beside)
        };
        // Aviso de consentimiento de torrents (AD-34): superpuesto, desde cualquier pantalla.
        let root = root.when(
            self.destination == Destination::Settings
                && self.section == Section::Profiles
                && self.opened.is_none(),
            |root| {
                root.children(
                    self.profile_settings
                        .update(cx, |view, cx| view.settings_dialogs(cx)),
                )
            },
        );
        let root = root.children(self.activity_panel(window, cx));
        input::root(root.child(self.torrents.clone()), cx)
    }
}

#[cfg(test)]
#[path = "catalog/history_tests.rs"]
mod history_tests;

#[cfg(test)]
mod tests {
    use super::browse::fake;
    use super::*;
    use domain::Addon;
    use gpui::{Modifiers, TestAppContext, point};

    fn title(id: u64) -> Title {
        Title {
            original_language: None,
            id,
            kind: TitleKind::Movie,
            name: format!("Película de prueba {id}"),
            year: None,
            synopsis: String::new(),
            poster: None,
        }
    }

    /// Catálogo con `movies` películas y sin series.
    fn catalog(movies: u64) -> impl FnOnce(&mut Window, &mut Context<CatalogView>) -> CatalogView {
        move |_, cx| {
            let services = Services {
                catalog: Err("sin catálogo".into()),
                discover: Ok(fake::Fake::new(movies).discover()),
                store: Err("sin almacén".into()),
                search: Err("sin búsqueda".into()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
                preferences: Default::default(),
            };
            let mut view = CatalogView::new(services, profile, cx);
            view.state = State::Ready(Catalog {
                movies: (0..movies).map(title).collect(),
                series: Vec::new(),
            });
            view
        }
    }

    fn click(key: &str, cx: &mut gpui::VisualTestContext) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
    }

    fn focused(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| {
            assert!(input::is_focused(key, window, cx), "foco esperado: {key}");
        });
    }

    /// HU-178: el modo llega a la ficha abierta y a la que quedó debajo.
    #[gpui::test]
    fn changing_the_mode_reaches_the_open_sheets(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(catalog(2));
        view.update_in(cx, |view, window, cx| {
            view.open(title(0), window, cx);
            view.open(title(1), window, cx);
            view.television_for_test(cx);
            let sheets: Vec<_> = (view.trail.iter().chain(&view.opened))
                .map(|opened| match opened {
                    Opened::Movie(movie) => movie.read(cx).television(),
                    Opened::Series(_) => false,
                })
                .collect();
            assert_eq!(sheets, [true, true]);
        });
    }

    /// CA-145.1 y CA-145.5: la clave se pone en cualquiera de las pantallas del catálogo.
    #[gpui::test]
    fn without_a_key_every_catalog_screen_asks_for_one(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let missing = || crate::messages::NO_KEY.to_owned();
        let (view, cx) = cx.add_window_view(|_, cx| {
            let services = Services {
                catalog: Err(missing()),
                discover: Err(missing()),
                store: Err("sin almacén".into()),
                search: Err(missing()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
                preferences: Default::default(),
            };
            CatalogView::new(services, profile, cx)
        });
        cx.run_until_parked();
        focused("settings/tmdb-key", cx);
        cx.simulate_accessibility_activation();
        for screen in ["home", "movies", "series", "search"] {
            click(&format!("shell/{screen}"), cx);
            cx.run_until_parked();
            for key in ["tmdb-key", "tmdb-confirm", "tmdb-keys-page"] {
                assert!(painted(&format!("settings/{key}"), cx), "{key} en {screen}");
            }
            assert!(cx.debug_bounds("outage-NoKey").is_some());
            let (names, _) = cx.update(|window, _| input::accessible_for_test(window));
            assert!(
                names
                    .iter()
                    .any(|name| name.ends_with("Input Tu clave de TMDB")),
                "{names:?}"
            );
        }
        assert!(!painted("search/field", cx) && !painted("catalog/movie/genre/all", cx));
        // Con las flechas, que es lo mismo que hace el mando.
        cx.update(|window, cx| input::focus_for_test("settings/tmdb-key", window, cx));
        cx.simulate_keystrokes("down");
        focused("settings/tmdb-keys-page", cx);
        cx.simulate_keystrokes("up right");
        cx.update(|window, cx| input::focus_for_test("settings/tmdb-confirm", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.destination),
            Destination::Search
        );
    }

    use crate::screens::outage::TestDownloads;

    fn install_downloads(store: Arc<TestDownloads>, cx: &mut gpui::App) {
        let links = Arc::new(infra_addons::StremioAddons);
        let downloads = application::ManageDownloads::new(store, links).unwrap();
        cx.set_global(crate::movie_view::download::Downloads(downloads));
    }

    /// HU-186: el indicador, «Actividad», «Reanudar» y «Pausar todo», y el foco al cerrar.
    #[gpui::test]
    fn the_activity_indicator_opens_the_list_and_pauses_everything(cx: &mut TestAppContext) {
        use application::DownloadState;

        let mut film = TestDownloads::film();
        film.state = DownloadState::Paused(None);
        film.received /= 2;
        let (_, downloads) = crate::movie_view::download::fake::queue(vec![film]);
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            cx.set_global(crate::movie_view::download::Downloads(downloads.clone()));
        });
        let (view, cx) = cx.add_window_view(catalog(1));
        assert!(cx.debug_bounds("activity-indicator").is_some());
        click("shell/library", cx);
        view.update(cx, CatalogView::open_activity);
        cx.run_until_parked();
        assert!(cx.debug_bounds("activity-panel").is_some());
        assert!(cx.debug_bounds("activity-row-1").is_some());
        focused("activity/close", cx);
        click("activity/all", cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("activity-pause").is_some());
        click("activity/all", cx);
        for _ in 0..3000 {
            cx.run_until_parked();
            if downloads.list()[0].download.state == DownloadState::Paused(None) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(
            downloads.list()[0].download.state,
            DownloadState::Paused(None)
        );
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("activity-panel").is_none());
        focused("shell/activity", cx);
        click("shell/activity", cx);
        cx.run_until_parked();
        click("activity/close", cx);
        cx.run_until_parked();
        focused("shell/activity", cx);

        click("shell/activity", cx);
        cx.run_until_parked();
        downloads.cancel(1).unwrap();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("activity-indicator").is_none());
        focused("shell/avatar", cx);
    }

    #[gpui::test]
    fn downloads_show_an_empty_state_and_group_movies_and_series_on_pc_and_tv(
        cx: &mut TestAppContext,
    ) {
        use application::{DownloadState, DownloadedEpisode};

        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(Arc::new(TestDownloads::default()), cx);
        });
        let (view, cx) = cx.add_window_view(catalog(1));
        click("shell/library", cx);
        click("library/downloads", cx);
        assert!(cx.debug_bounds("downloads-empty").is_some());

        let mut movie = TestDownloads::film();
        movie.state = DownloadState::Active;
        movie.received /= 2;
        let mut episode = TestDownloads::film();
        episode.id = 2;
        episode.imdb = "tt2".into();
        episode.title.kind = TitleKind::Series;
        episode.title.name = "La señal".into();
        episode.episode = Some(DownloadedEpisode {
            season: 2,
            number: 1,
            name: "La antena".into(),
        });
        let mut special = episode.clone();
        special.id = 3;
        special.episode.as_mut().unwrap().season = 0;
        let entries = vec![movie, episode, special];
        for television in [false, true] {
            if television {
                cx.simulate_resize(gpui::size(px(1920.), px(1080.)));
            }
            view.update(cx, |view, cx| {
                install_downloads(
                    Arc::new(TestDownloads {
                        entries: entries.clone(),
                        ..Default::default()
                    }),
                    cx,
                );
                if television {
                    view.television_for_test(cx);
                }
                cx.notify();
            });
            cx.run_until_parked();
            assert!(cx.debug_bounds("downloads-empty").is_none());
            for tag in [
                "downloads-movies",
                "download-poster-1",
                "download-progress-1",
                "downloads-series",
                "download-poster-3",
            ] {
                assert!(cx.debug_bounds(tag).is_some(), "Falta {tag}");
            }
            assert!(cx.debug_bounds("download-poster-2").is_none());
            click("library/downloads/tt2/poster", cx);
            focused("library/downloads/back", cx);
            for tag in [
                "downloads-detail",
                "downloads-season-0",
                "downloads-season-2",
                "download-detail-row-2",
                "download-detail-row-3",
            ] {
                assert!(cx.debug_bounds(tag).is_some(), "Falta {tag}");
            }
            assert!(painted("library/downloads/2/play", cx));
            click("library/downloads/2/cancel", cx);
            focused("collection-dialog/cancel", cx);
            cx.simulate_keystrokes("enter");
            assert!(painted("library/downloads/2/play", cx));
            click("library/downloads/2/cancel", cx);
            click("collection-dialog/submit", cx);
            assert!(cx.debug_bounds("download-detail-row-2").is_none());
            assert!(cx.debug_bounds("download-detail-row-3").is_some());
            cx.simulate_keystrokes("escape");
            focused("library/downloads/tt2/poster", cx);
        }
    }

    #[gpui::test]
    fn downloads_play_a_local_episode_and_delete_only_the_confirmed_file(cx: &mut TestAppContext) {
        use crate::player::view::tests::{Call, FakePlayer};
        use application::DownloadedEpisode;
        use std::{fs, path::PathBuf};

        struct TestDirectory(PathBuf);
        impl Drop for TestDirectory {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let path = std::env::temp_dir().join(format!("vttvbox-episode-ui-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let directory = TestDirectory(path);
        let entries = (2..=3)
            .map(|id| {
                let mut episode = TestDownloads::film();
                episode.id = id;
                episode.imdb = "tt2".into();
                episode.title.kind = TitleKind::Series;
                episode.episode = Some(DownloadedEpisode {
                    season: 1,
                    number: id as u16,
                    name: format!("El faro {id}"),
                });
                episode.file = format!("{id}.mp4");
                fs::write(directory.0.join(&episode.file), b"\0\0\0 ftyp-").unwrap();
                episode
            })
            .collect();
        let store = Arc::new(TestDownloads {
            entries,
            directory: Some(directory.0.clone()),
            ..Default::default()
        });
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(store.clone(), cx);
        });
        let (view, cx) = cx.add_window_view(catalog(1));
        let player = Arc::new(FakePlayer::default());
        view.update(cx, |view, _| view.player = Ok(player.clone()));
        click("shell/library", cx);
        click("library/downloads", cx);
        click("library/downloads/tt2/poster", cx);
        cx.update(|window, cx| input::focus_for_test("library/downloads/2/play", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(*store.calls.lock().unwrap(), [("open", 2)]);
        assert!(player.calls.lock().unwrap().contains(&Call::Load));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        store.calls.lock().unwrap().clear();

        click("library/downloads/2/cancel", cx);
        focused("collection-dialog/cancel", cx);
        cx.simulate_keystrokes("enter");
        assert!(store.calls.lock().unwrap().is_empty());
        assert!(directory.0.join("2.mp4").is_file());
        click("library/downloads/2/cancel", cx);
        click("collection-dialog/submit", cx);
        assert_eq!(*store.calls.lock().unwrap(), [("delete", 2)]);
        assert!(!directory.0.join("2.mp4").exists());
        assert!(directory.0.join("3.mp4").is_file());

        click("library/downloads/3/cancel", cx);
        click("collection-dialog/submit", cx);
        cx.simulate_keystrokes("escape");
        focused("library/downloads", cx);
    }

    /// CA-188.3: aceptar una película completa la reproduce; desde su ficha se llega a su página,
    /// y en el reproductor no está el indicador de descargas.
    #[gpui::test]
    fn a_complete_download_plays_from_its_poster_without_the_indicator(cx: &mut TestAppContext) {
        use crate::player::view::tests::{Call, FakePlayer};

        let directory =
            std::env::temp_dir().join(format!("vttvbox-film-ui-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("a.mkv"), b"\x1a\x45\xdf\xa3-").unwrap();
        let mut paused = TestDownloads::film();
        paused.id = 2;
        paused.imdb = "tt9".into();
        paused.file = "b.mkv".into();
        paused.state = application::DownloadState::Paused(None);
        paused.received /= 2;
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(
                Arc::new(TestDownloads {
                    entries: vec![TestDownloads::film(), paused],
                    directory: Some(directory.clone()),
                    ..Default::default()
                }),
                cx,
            );
        });
        let (view, cx) = cx.add_window_view(catalog(1));
        let player = Arc::new(FakePlayer::default());
        view.update(cx, |view, _| view.player = Ok(player.clone()));
        click("shell/library", cx);
        click("library/downloads", cx);
        // El clic en el «…» abre su menú, no reproduce (CA-193.4).
        click("library/downloads/1/more", cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("download-menu").is_some());
        assert!(!player.calls.lock().unwrap().contains(&Call::Load));
        cx.simulate_keystrokes("escape");
        focused("library/downloads/1/more", cx);
        click("library/downloads/1/poster", cx);
        cx.run_until_parked();
        assert!(player.calls.lock().unwrap().contains(&Call::Load));
        assert!(cx.debug_bounds("activity-indicator").is_none());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        focused("library/downloads/1/poster", cx);
        assert!(cx.debug_bounds("activity-indicator").is_some());

        view.update(cx, |view, cx| {
            view.library.open_film_page(1, cx);
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert!(input::is_painted_for_test("library/downloads/1/play", cx)));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        click("library/downloads/2/poster", cx);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(!input::is_painted_for_test(
                "library/downloads/2/poster",
                cx
            ))
        });
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// HU-193: el «…» de una película completa, su menú y la confirmación.
    #[gpui::test]
    fn a_downloaded_film_is_managed_from_its_dots(cx: &mut TestAppContext) {
        use crate::player::view::tests::{Call, FakePlayer};

        let directory =
            std::env::temp_dir().join(format!("vttvbox-film-more-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("a.mkv"), b"\x1a\x45\xdf\xa3-").unwrap();
        let mut paused = TestDownloads::film();
        paused.id = 2;
        paused.imdb = "tt9".into();
        paused.file = "b.mkv".into();
        paused.state = application::DownloadState::Paused(None);
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(
                Arc::new(TestDownloads {
                    entries: vec![TestDownloads::film(), paused],
                    directory: Some(directory.clone()),
                    ..Default::default()
                }),
                cx,
            );
        });
        let (view, cx) = cx.add_window_view(catalog(1));
        let player = Arc::new(FakePlayer::default());
        view.update(cx, |view, _| view.player = Ok(player.clone()));
        click("shell/library", cx);
        click("library/downloads", cx);
        // Se ve el botón si pinta su fondo.
        let shown = |cx: &mut gpui::VisualTestContext| {
            let dots = cx.debug_bounds("download-more-1").unwrap();
            cx.update(|window, _| {
                let dots = dots.scale(window.scale_factor());
                window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.bounds == dots && quad.background == theme::surface_2().into())
            })
        };
        assert!(cx.debug_bounds("download-more-2").is_none());
        let poster = cx.debug_bounds("download-poster-1").unwrap();
        cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
        cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
        assert!(!shown(cx));
        cx.simulate_mouse_move(poster.center(), None, Modifiers::default());
        assert!(shown(cx));
        cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
        assert!(!shown(cx));

        // Invisible tras el teclado, un clic sin mover el puntero es de la tarjeta.
        cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
        cx.update(|window, cx| input::focus_for_test("library/downloads", window, cx));
        cx.simulate_keystrokes("down up");
        assert!(!shown(cx));
        click("library/downloads/1/more", cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("download-menu").is_none());
        assert!(player.calls.lock().unwrap().contains(&Call::Load));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        player.calls.lock().unwrap().clear();

        // Bajar desde la pestaña llega al póster, no al «…».
        cx.update(|window, cx| input::focus_for_test("library/downloads", window, cx));
        cx.simulate_keystrokes("down");
        let below = cx.update(|window, cx| input::focused(window, cx).unwrap());
        assert!(below.ends_with("/poster"), "{below}");

        // Con las flechas, también en Televisión: derecha desde el póster.
        view.update(cx, |view, cx| view.television_for_test(cx));
        cx.simulate_resize(gpui::size(px(1920.), px(1080.)));
        cx.update(|window, cx| input::focus_for_test("library/downloads/1/poster", window, cx));
        cx.simulate_keystrokes("right left");
        focused("library/downloads/1/poster", cx);
        assert!(shown(cx));
        cx.simulate_keystrokes("right");
        focused("library/downloads/1/more", cx);
        assert!(shown(cx));

        // El menú empieza en «Abrir carpeta», con el único marfil, y Esc vuelve al «…».
        cx.simulate_keystrokes("enter");
        focused("library/downloads/menu/menu-folder", cx);
        // El único marfil sobre la película, su menú y la pestaña es el fondo de la opción.
        let only_ivory = |row: &'static str, cx: &mut gpui::VisualTestContext| {
            let row = cx.debug_bounds(row).unwrap();
            let area = cx
                .debug_bounds("download-poster-1")
                .unwrap()
                .union(&cx.debug_bounds("download-menu").unwrap());
            // La pestaña «Descargas» tampoco queda en marfil.
            let tab = cx.update(|_, cx| input::center_for_test("library/downloads", cx));
            cx.update(|window, _| {
                let area = area.scale(window.scale_factor());
                let ivory = theme::ivory();
                let mut filled = false;
                for quad in window.painted_quads() {
                    if (quad.background == ivory.into() || quad.border_color == ivory.into())
                        && (area.intersects(&quad.bounds)
                            || quad.bounds.contains(&tab.scale(window.scale_factor())))
                    {
                        assert_eq!(quad.bounds, row.scale(window.scale_factor()));
                        filled |= quad.background == ivory.into();
                    }
                }
                assert!(filled);
            })
        };
        only_ivory("menu-folder", cx);
        cx.simulate_keystrokes("down");
        focused("library/downloads/menu/menu-remove", cx);
        only_ivory("menu-remove", cx);
        cx.simulate_keystrokes("escape");
        assert!(cx.debug_bounds("download-menu").is_none());
        focused("library/downloads/1/more", cx);

        // «Abrir carpeta» entrega al sistema la del vídeo.
        cx.simulate_keystrokes("enter enter");
        assert_eq!(cx.opened_path(), Some(directory.clone()));
        focused("library/downloads/1/more", cx);

        // La confirmación empieza en «Cancelar», que no borra.
        cx.simulate_keystrokes("enter down enter");
        focused("collection-dialog/cancel", cx);
        cx.simulate_keystrokes("enter");
        focused("library/downloads/1/more", cx);
        assert!(directory.join("a.mkv").is_file());
        cx.simulate_keystrokes("enter down enter");
        click("collection-dialog/submit", cx);
        cx.run_until_parked();
        assert!(!directory.join("a.mkv").exists());
        assert!(cx.debug_bounds("download-poster-1").is_none());
        focused("library/downloads", cx);
        assert!(!player.calls.lock().unwrap().contains(&Call::Load));
        std::fs::remove_dir_all(&directory).unwrap();
    }

    /// HU-193: si el vídeo desaparece con el menú abierto, se cierra y los clics vuelven.
    #[gpui::test]
    fn the_film_menu_closes_when_its_video_disappears(cx: &mut TestAppContext) {
        let directory =
            std::env::temp_dir().join(format!("vttvbox-film-gone-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("a.mkv"), b"\x1a\x45\xdf\xa3-").unwrap();
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(
                Arc::new(TestDownloads {
                    entries: vec![TestDownloads::film()],
                    directory: Some(directory.clone()),
                    ..Default::default()
                }),
                cx,
            );
        });
        let (_, cx) = cx.add_window_view(catalog(1));
        click("shell/library", cx);
        click("library/downloads", cx);
        let poster = cx.debug_bounds("download-poster-1").unwrap();
        cx.simulate_mouse_move(poster.center(), None, Modifiers::default());
        click("library/downloads/1/more", cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("download-menu").is_some());

        std::fs::remove_file(directory.join("a.mkv")).unwrap();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        assert!(cx.debug_bounds("download-menu").is_none());
        focused("library/downloads/1/poster", cx);
        click("library/history", cx);
        cx.run_until_parked();
        assert!(cx.debug_bounds("downloads-list").is_none());
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[gpui::test]
    fn downloads_keep_the_total_visible_and_switch_the_poster_ring_with_input(
        cx: &mut TestAppContext,
    ) {
        let entries = (1..=36)
            .map(|id| {
                let mut movie = TestDownloads::film();
                movie.id = id;
                movie.imdb = format!("tt{id}");
                movie
            })
            .collect();
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(
                Arc::new(TestDownloads {
                    entries,
                    ..Default::default()
                }),
                cx,
            );
        });
        let (_, cx) = cx.add_window_view(catalog(1));
        cx.simulate_resize(gpui::size(px(1024.), px(768.)));
        click("shell/library", cx);
        click("library/downloads", cx);
        let total = cx.debug_bounds("downloads-total").unwrap();
        let list = cx.debug_bounds("downloads-list").unwrap();
        assert!(total.bottom() <= list.top());

        let first = cx.debug_bounds("download-poster-1").unwrap();
        let second = cx.debug_bounds("download-poster-2").unwrap();
        let ring = |bounds: gpui::Bounds<gpui::Pixels>, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, _| {
                window.painted_quads().iter().any(|quad| {
                    quad.border_color == theme::ivory().into()
                        && bounds.scale(window.scale_factor()).intersects(&quad.bounds)
                })
            })
        };
        click("library/downloads/1/poster", cx);
        cx.simulate_keystrokes("escape");
        cx.simulate_mouse_move(first.center(), None, Modifiers::default());
        assert!(ring(first, cx));
        cx.simulate_keystrokes("right right");
        focused("library/downloads/2/poster", cx);
        assert!(!ring(first, cx) && ring(second, cx));
        cx.simulate_mouse_move(
            first.center() + point(px(2.), px(0.)),
            None,
            Modifiers::default(),
        );
        assert!(ring(first, cx) && !ring(second, cx));

        let before = cx.debug_bounds("download-poster-2").unwrap();
        cx.simulate_keystrokes("down down down");
        assert!(cx.debug_bounds("download-poster-2").unwrap().top() < before.top());
        let key = cx.update(|window, cx| input::focused(window, cx).unwrap());
        let center = cx.update(|_, cx| input::center_for_test(&key, cx));
        assert!(list.contains(&center));
        assert_eq!(cx.debug_bounds("downloads-total"), Some(total));

        // Con el «…» de la primera fila bajo el borde, derecha desde su póster lo trae a la vista.
        cx.simulate_keystrokes("up up up up");
        cx.update(|window, cx| input::focus_for_test("library/downloads/1/poster", window, cx));
        cx.simulate_keystrokes("up down");
        focused("library/downloads/1/poster", cx);
        let list = cx.debug_bounds("downloads-list").unwrap();
        let dots = cx.debug_bounds("download-more-1").unwrap();
        cx.simulate_resize(gpui::size(
            px(1024.),
            px(768.) - (list.bottom() - dots.top()),
        ));
        let list = cx.debug_bounds("downloads-list").unwrap();
        assert!(!list.contains(&cx.debug_bounds("download-more-1").unwrap().center()));
        cx.simulate_keystrokes("right");
        focused("library/downloads/1/more", cx);
        let dots = cx.debug_bounds("download-more-1").unwrap();
        assert!(list.contains(&dots.center()));
        // Ya en la lista, sigue sin elegirse por posición.
        cx.simulate_keystrokes("left down");
        let below = cx.update(|window, cx| input::focused(window, cx).unwrap());
        assert!(below.ends_with("/poster"), "{below}");
    }

    #[gpui::test]
    fn download_details_recover_metadata_on_reopen(cx: &mut TestAppContext) {
        use crate::screens::library::{ActiveLibrary, LibrarySession};
        use std::sync::atomic::{AtomicBool, Ordering};

        #[derive(Default)]
        struct UnstableCatalog {
            online: AtomicBool,
            offline: std::sync::Mutex<Vec<&'static str>>,
            recovered: std::sync::Mutex<Vec<&'static str>>,
        }

        impl UnstableCatalog {
            fn request(&self, key: &'static str) -> Result<(), MetadataError> {
                if self.online.load(Ordering::SeqCst) {
                    self.recovered.lock().unwrap().push(key);
                    Ok(())
                } else {
                    self.offline.lock().unwrap().push(key);
                    Err(MetadataError::Offline("sin conexión".into()))
                }
            }
        }

        impl application::MetadataProvider for UnstableCatalog {
            fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
                Ok(Vec::new())
            }
            fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
                Ok(None)
            }
            fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
                self.request("miniatura")?;
                Ok(white_jpeg())
            }
            fn details(
                &self,
                kind: TitleKind,
                id: u64,
            ) -> Result<domain::TitleDetails, MetadataError> {
                self.request("película")?;
                application::MetadataProvider::details(&Covers(Default::default()), kind, id)
            }
            fn episodes(&self, _: u64, season: u16) -> Result<Vec<domain::Episode>, MetadataError> {
                self.request("temporada")?;
                Ok(vec![domain::Episode {
                    season,
                    number: 1,
                    name: "La señal".into(),
                    runtime_minutes: Some(42),
                    thumbnail: Some("miniatura".into()),
                    aired: true,
                }])
            }
        }

        let mut episode = TestDownloads::film();
        episode.id = 2;
        episode.imdb = "tt2".into();
        episode.title.id = 2;
        episode.title.kind = TitleKind::Series;
        episode.episode = Some(application::DownloadedEpisode {
            season: 1,
            number: 1,
            name: "La señal".into(),
        });
        let provider = Arc::new(UnstableCatalog::default());
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            install_downloads(
                Arc::new(TestDownloads {
                    entries: vec![TestDownloads::film(), episode],
                    ..Default::default()
                }),
                cx,
            );
            cx.set_global(ActiveLibrary(Some(LibrarySession {
                profile: domain::ProfileId(1),
                preferences: Default::default(),
                service: Err("sin listas".into()),
                collections: Err("sin colecciones".into()),
                catalog: Some(BrowseCatalog::new(provider.clone())),
                settings: None,
            })));
        });
        let (_, cx) = cx.add_window_view(catalog(1));
        click("shell/library", cx);
        click("library/downloads", cx);
        click("library/downloads/tt2/poster", cx);
        cx.run_until_parked();
        assert_eq!(*provider.offline.lock().unwrap(), ["película", "temporada"]);
        provider.online.store(true, Ordering::SeqCst);
        cx.simulate_keystrokes("escape");
        click("library/downloads/tt2/poster", cx);
        cx.run_until_parked();
        let mut recovered = provider.recovered.lock().unwrap().clone();
        recovered.sort_unstable();
        assert_eq!(recovered, ["miniatura", "película", "temporada"]);
        cx.simulate_keystrokes("escape");
        click("library/downloads/tt2/poster", cx);
        assert_eq!(provider.recovered.lock().unwrap().len(), 3);
    }

    #[gpui::test]
    fn offline_the_library_is_one_step_away(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (view, cx) = cx.add_window_view(catalog(0));
        view.update(cx, |view, cx| {
            view.state = State::Failed(crate::messages::OFFLINE.into());
            cx.notify();
        });
        cx.run_until_parked();
        click("outage/library", cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.destination),
            Destination::Library
        );
        cx.update(|_, cx| {
            assert!(!input::is_painted_for_test(
                "library/downloads/1/poster",
                cx
            ))
        });

        // CA-145.7: con algo descargado va directo a «Descargas».
        cx.update(|_, cx| {
            install_downloads(
                Arc::new(TestDownloads {
                    entries: vec![TestDownloads::film()],
                    ..Default::default()
                }),
                cx,
            );
        });
        click("shell/home", cx);
        click("outage/library", cx);
        cx.run_until_parked();
        cx.update(|_, cx| assert!(input::is_painted_for_test("library/downloads/1/poster", cx)));
    }

    #[gpui::test]
    fn the_bar_lists_six_destinations_and_marks_the_chosen_one(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        let destination =
            |cx: &mut gpui::VisualTestContext| catalog.read_with(cx, |view, _| view.destination);
        assert_eq!(destination(cx), Destination::Home);
        for d in Destination::ALL {
            cx.update(|_, cx| {
                assert!(input::is_painted_for_test(
                    &format!("shell/{}", d.key()),
                    cx
                ))
            });
        }

        click("shell/series", cx);
        assert_eq!(destination(cx), Destination::Series);
        cx.update(|_, cx| assert!(!input::is_painted_for_test("catalog/movie/0", cx)));

        // Un destino sin pantalla dice su nombre y la barra sigue visible.
        click("shell/library", cx);
        assert_eq!(destination(cx), Destination::Library);
        cx.update(|_, cx| assert!(input::is_painted_for_test("shell/home", cx)));

        click("shell/movies", cx);
        cx.run_until_parked();
        cx.update(|_, cx| assert!(input::is_painted_for_test("catalog/movie/0", cx)));

        // Con el foco en la barra, Enter elige el destino.
        cx.update(|window, cx| input::focus_for_test("shell/settings", window, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(destination(cx), Destination::Settings);
    }

    #[cfg(target_os = "windows")]
    #[gpui::test]
    fn the_shoulder_buttons_change_section_and_wrap_around(cx: &mut TestAppContext) {
        use crate::input::gamepad::{Command::*, connect_for_test};
        let (catalog, cx) = cx.add_window_view(catalog(1));
        let at =
            |cx: &mut gpui::VisualTestContext| catalog.read_with(cx, |view, _| view.destination);
        assert!(cx.debug_bounds("section-help-0").is_none(), "sin mando");
        let mut send = connect_for_test(cx);
        for to in Destination::ALL
            .into_iter()
            .skip(1)
            .chain([Destination::Home])
        {
            send(Next, cx);
            assert_eq!(at(cx), to);
        }
        assert!(cx.debug_bounds("section-help-1").is_some());
        send(Previous, cx);
        assert_eq!(at(cx), Destination::Settings);
        send(Next, cx);

        // Desde una ficha también; con un panel abierto, no.
        send(Activate, cx);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));
        cx.update(|_, cx| input::open_dialog("prueba", cx));
        send(Next, cx);
        assert_eq!(at(cx), Destination::Home);
        cx.update(|_, cx| input::close_dialog("prueba", cx));
        send(Next, cx);
        assert_eq!(at(cx), Destination::Movies);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
    }

    #[gpui::test]
    fn the_bar_is_hidden_while_a_video_plays(cx: &mut TestAppContext) {
        use crate::player::view::{PlayerView, tests::FakePlayer};
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        cx.simulate_keystrokes("enter");
        let Some(Opened::Movie(movie)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("la ficha no se abrió");
        };
        cx.update(|_, cx| assert!(input::is_painted_for_test("shell/home", cx)));

        let player = cx.update(|window, cx| {
            cx.new(|cx| PlayerView::new("t".into(), Arc::new(FakePlayer::default()), window, cx))
        });
        movie.update(cx, |movie, _| movie.set_playback_for_test(player));
        catalog.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();

        cx.update(|_, cx| assert!(!input::is_painted_for_test("shell/home", cx)));
    }

    #[gpui::test]
    fn back_from_a_sheet_opened_in_another_destination_restores_its_row(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(2));
        click("shell/movies", cx);
        cx.run_until_parked();
        click("catalog/movie/1", cx);
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));

        cx.simulate_keystrokes("escape");

        focused("catalog/movie/1", cx);
    }

    #[gpui::test]
    fn choosing_a_destination_closes_the_sheet_and_keeps_focus_on_the_bar(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        cx.simulate_keystrokes("enter");
        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));

        click("shell/series", cx);

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        focused("shell/series", cx);
        // Una ficha nueva vuelve a su propia fila.
        click("shell/movies", cx);
        cx.run_until_parked();
        click("catalog/movie/0", cx);
        cx.simulate_keystrokes("escape");
        focused("catalog/movie/0", cx);
    }

    #[gpui::test]
    fn enter_on_acatalog_row_opens_its_movie(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| matches!(view.opened, Some(Opened::Movie(_)))));
    }

    #[gpui::test]
    fn escape_closes_only_the_top_dialog(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        ask_to_remove_an_addon(&catalog, cx);
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("addons")));

        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());
        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("torrents")));

        cx.simulate_keystrokes("escape");

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("addons")));

        cx.simulate_keystrokes("escape");

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    }

    #[gpui::test]
    fn enter_on_a_row_scrolled_out_of_view_reveals_it_before_opening(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(30));
        let scroll = catalog.read_with(cx, |view, _| view.movies_scroll.clone());
        // La primera película tiene el foco de partida; la rueda la saca de la vista, una vez
        // aplicado el desplazamiento pendiente de enfocarla.
        cx.update(|window, _| window.refresh());
        scroll.set_offset(point(-scroll.max_offset().x, px(0.)));
        cx.update(|window, _| window.refresh());

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        assert_eq!(scroll.offset(), point(px(0.), px(0.)));

        cx.simulate_keystrokes("enter");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_some()));
    }

    #[gpui::test]
    fn more_like_this_opens_another_page_and_back_restores_the_card_focus(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(2));
        cx.run_until_parked();
        click("catalog/movie/0", cx);
        let Some(Opened::Movie(first)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("no se abrió la ficha");
        };
        first.update(cx, |movie, cx| {
            movie.set_details_for_test(crate::movie_view::tests::sample_details(0, 2));
            cx.notify();
        });
        cx.run_until_parked();

        // La fila asoma al pie: el centro de su tarjeta queda bajo la ventana.
        cx.update(|window, cx| input::focus_for_test("movie/more/11", window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("enter enter");

        let Some(Opened::Movie(second)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("no se abrió la segunda ficha");
        };
        assert_ne!(first.entity_id(), second.entity_id());
        assert_eq!(catalog.read_with(cx, |view, _| view.trail.len()), 1);

        cx.simulate_keystrokes("escape");

        let Some(Opened::Movie(back)) = catalog.read_with(cx, |view, _| view.opened.clone()) else {
            panic!("no volvió a la ficha anterior");
        };
        assert_eq!(back.entity_id(), first.entity_id());
        focused("movie/more/11", cx);

        cx.simulate_keystrokes("escape");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        focused("catalog/movie/0", cx);
    }

    #[gpui::test]
    fn closing_a_film_after_a_click_returns_to_the_row_that_was_clicked(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(2));
        cx.run_until_parked();
        let at = cx.update(|_, cx| input::center_for_test("catalog/movie/1", cx));

        // Un clic real enfoca la fila y abre la ficha sin que haya un fotograma entre medias.
        cx.simulate_click(at, Modifiers::default());

        assert!(catalog.read_with(cx, |view, _| matches!(view.opened, Some(Opened::Movie(_)))));

        cx.simulate_keystrokes("escape");

        assert!(catalog.read_with(cx, |view, _| view.opened.is_none()));
        cx.update(|window, cx| {
            assert!(input::is_focused("catalog/movie/1", window, cx));
        });
    }

    #[gpui::test]
    fn the_notices_close_with_a_click_on_their_visible_button(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        ask_to_remove_an_addon(&catalog, cx);
        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());
        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("torrents")));

        // El aviso de arriba se cierra primero; el de debajo queda a la vista.
        for (button, next) in [
            ("torrents/reject", Some("addons")),
            ("addons/decline", None),
        ] {
            let at = cx.update(|_, cx| input::center_for_test(button, cx));
            cx.simulate_click(at, Modifiers::default());
            cx.update(|_, cx| assert_eq!(input::top_dialog(cx), next, "tras {button}"));
        }
    }

    #[gpui::test]
    fn the_removal_notice_starts_on_cancel_and_blocks_the_menu_behind_it(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        ask_to_remove_an_addon(&catalog, cx);
        focused("addons/decline", cx);

        click("settings/about", cx);

        assert_eq!(section(&catalog, cx), Section::Sources);

        // Cerrado el aviso, el mismo clic sí cambia de sección.
        cx.simulate_keystrokes("escape");
        click("settings/about", cx);

        assert_eq!(section(&catalog, cx), Section::About);
    }

    /// Abre Configuración, Fuentes, y la confirmación de quitar un addon.
    fn ask_to_remove_an_addon(catalog: &Entity<CatalogView>, cx: &mut gpui::VisualTestContext) {
        click("shell/settings", cx);
        click("settings/sources", cx);
        let addons = catalog.read_with(cx, |view, _| view.addons.clone());
        let addon = Addon {
            manifest_url: "https://a.invalid/manifest.json".into(),
            name: "A".into(),
            version: None,
            resources: Vec::new(),
            types: Vec::new(),
        };
        addons.update(cx, |panel, cx| panel.ask_remove(addon, cx));
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("addons")));
    }

    struct EmptyLink;
    impl application::LinkProbe for EmptyLink {
        fn sample(&self, _: &str) -> Result<application::SpeedSample, application::MetadataError> {
            Err(application::MetadataError::Unauthorized)
        }
    }

    /// Catálogo con un almacén en memoria; `settings` es el mismo en cada apertura.
    fn catalog_with(
        settings: &ManageSettings,
    ) -> impl FnOnce(&mut Window, &mut Context<CatalogView>) -> CatalogView {
        let settings = settings.clone();
        move |_, cx| {
            let database =
                Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
            let store = crate::compose::StoreServices {
                setup: None,
                addons: application::ManageAddons::new(
                    Arc::new(infra_addons::StremioAddons),
                    database.clone(),
                ),
                profiles: crate::screens::profiles::service(&[]),
                collections: application::ManageCollections::new(database.clone()),
                progress: application::ManageProgress::new(database.clone()),
                settings,
                downloads: None,
                storage: None,
                languages: database.clone(),
                streams: Ok(ListStreams::new(
                    fake::Fake::new(0),
                    database,
                    Arc::new(infra_addons::StremioAddons),
                    Arc::new(application::ConnectionMonitor::new(Arc::new(EmptyLink))),
                )),
            };
            let services = Services {
                catalog: Err("sin catálogo".into()),
                discover: Err("sin catálogo".into()),
                store: Ok(store),
                search: Err("sin búsqueda".into()),
                player: Err("sin reproductor".into()),
                torrents: Err("sin motor".into()),
            };
            let profile = Profile {
                id: domain::ProfileId(1),
                name: "Ana".into(),
                preferences: Default::default(),
            };
            CatalogView::new(services, profile, cx)
        }
    }

    #[gpui::test]
    fn a_sheet_without_addons_leads_to_them_with_mouse_and_keyboard(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let (catalog, cx) = cx.add_window_view(catalog_with(&ManageSettings::new(database)));

        for keyboard in [false, true] {
            catalog.update_in(cx, |catalog, window, cx| catalog.open(title(1), window, cx));
            cx.run_until_parked();
            assert!(cx.debug_bounds("sheet-nothing").is_some());
            focused(crate::movie_view::ficha::START, cx);
            if keyboard {
                cx.simulate_keystrokes("enter");
            } else {
                click(crate::movie_view::ficha::START, cx);
            }
            assert_eq!(section(&catalog, cx), Section::Sources);
            catalog.read_with(cx, |view, _| {
                assert_eq!(view.destination, Destination::Settings);
                assert!(view.opened.is_none());
            });
        }
    }

    fn painted(key: &str, cx: &mut gpui::VisualTestContext) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    #[gpui::test]
    fn the_mode_changes_without_restart_and_persists(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        assert!(painted("shell/settings", cx));

        click("shell/settings", cx);
        click("settings/mode-television", cx);

        // Sin reiniciar, con la misma barra y los mismos destinos (CA-72.1).
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Television));
        for to in Destination::ALL {
            click(&to.spot_key(), cx);
            assert_eq!(catalog.read_with(cx, |v, _| v.destination), to);
        }

        // Se vuelve a Escritorio desde el mismo selector.
        click("settings/mode-desktop", cx);
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));

        // Una apertura nueva (otra sesión) conserva el último modo elegido (CA-10.5).
        click("settings/mode-television", cx);
        let (reopened, cx) = cx.add_window_view(catalog_with(&settings));
        assert_eq!(
            reopened.read_with(cx, |v, _| v.mode),
            DisplayMode::Television
        );
    }

    /// CA-61.1: se apaga en General, rige al momento y se recuerda.
    #[gpui::test]
    fn languages_are_turned_off_in_general_and_it_is_remembered(cx: &mut TestAppContext) {
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        assert_eq!(settings.languages(), Ok(true));
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        catalog.update(cx, |view, cx| view.go(Destination::Settings, cx));
        cx.run_until_parked();
        for (key, on) in [("settings/languages", false), ("settings/languages", true)] {
            let at = cx.update(|_, cx| input::center_for_test(key, cx));
            cx.simulate_click(at, gpui::Modifiers::default());
            cx.run_until_parked();
            assert_eq!(settings.languages(), Ok(on));
            assert_eq!(cx.update(|_, cx| Languages::on(cx)), on);
        }
    }

    /// CA-102.1 y CA-102.2: encendido por defecto, se apaga en General y se recuerda.
    #[gpui::test]
    fn skipping_intros_is_turned_off_in_general_and_it_is_remembered(cx: &mut TestAppContext) {
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        assert_eq!(settings.skip_intros(), Ok(true));
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        catalog.update(cx, |view, cx| view.go(Destination::Settings, cx));
        cx.run_until_parked();
        for on in [false, true] {
            let at = cx.update(|_, cx| input::center_for_test("settings/skip-intros", cx));
            cx.simulate_click(at, gpui::Modifiers::default());
            cx.run_until_parked();
            assert_eq!(settings.skip_intros(), Ok(on));
            assert_eq!(cx.update(|_, cx| SkipIntros::on(cx)), on);
        }
    }

    /// CA-119.1: apagado por defecto, se enciende en Rendimiento y se recuerda.
    #[gpui::test]
    fn the_resource_monitor_is_offered_from_performance(cx: &mut TestAppContext) {
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        catalog.update(cx, |view, cx| view.go(Destination::Settings, cx));
        cx.run_until_parked();
        assert!(!cx.update(|_, cx| Monitor::offered(cx)));
        click("settings/performance", cx);
        for on in [true, false] {
            click("settings/resource-monitor", cx);
            assert_eq!(settings.resource_monitor(), Ok(on));
            assert_eq!(cx.update(|_, cx| Monitor::offered(cx)), on);
        }
    }

    /// CA-107.1 a CA-107.3: encendido por defecto, se apaga en Rendimiento, se recuerda y el
    /// avatar deja de pedir fotogramas.
    #[gpui::test]
    fn the_avatar_of_the_bar_is_stopped_in_performance(cx: &mut TestAppContext) {
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        catalog.update(cx, |view, cx| view.go(Destination::Settings, cx));
        cx.run_until_parked();
        assert!(cx.update(|_, cx| crate::widgets::avatar::watching_for_test(cx)));
        click("settings/performance", cx);
        for on in [false, true] {
            click("settings/live-avatar", cx);
            assert_eq!(settings.live_avatar(), Ok(on));
            assert_eq!(
                cx.update(|_, cx| crate::widgets::avatar::watching_for_test(cx)),
                on
            );
        }
        // El sistema manda sobre el interruptor (CA-107.4).
        cx.update(|_, cx| cx.set_reduce_motion(true));
        cx.run_until_parked();
        assert!(!cx.update(|_, cx| crate::widgets::avatar::watching_for_test(cx)));
    }

    /// CA-120.1 y CA-120.3: se elige, se recuerda, pide reiniciar y volver a la opción en uso
    /// quita el aviso.
    #[cfg(target_os = "windows")]
    #[gpui::test]
    fn the_video_option_is_remembered_and_asks_to_restart(cx: &mut TestAppContext) {
        use settings::video::Change;
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (_, cx) = cx.add_window_view(catalog_with(&settings));
        cx.simulate_resize(gpui::size(px(960.), px(600.)));
        click("shell/settings", cx);
        click("settings/video", cx);
        let change = |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| VideoChoice::change(cx));
        assert_eq!(settings.video_path(), Ok(VideoPath::Automatic));
        assert_eq!(change(cx), None);

        cx.simulate_keystrokes("right");
        let at = cx.update(|window, cx| input::focused(window, cx)).unwrap();
        assert!(at.starts_with("settings/video-"), "{at}");
        cx.update(|window, cx| input::focus_for_test("settings/video-automatic", window, cx));
        cx.simulate_keystrokes("down down enter");
        assert_eq!(settings.video_path(), Ok(VideoPath::Window));
        assert_eq!(change(cx), Some(Change::Asking));
        // El diálogo empieza en «Más tarde»; las flechas llegan a «Reiniciar ahora» y Escape cierra.
        focused("settings/video-later", cx);
        cx.simulate_keystrokes("right");
        focused("settings/video-restart", cx);
        cx.simulate_keystrokes("escape");
        assert_eq!(change(cx), None);
        focused("settings/video-window", cx);
        // La opción pendiente vuelve a preguntar.
        cx.simulate_keystrokes("enter");
        assert_eq!(change(cx), Some(Change::Asking));
        cx.simulate_keystrokes("enter");
        assert_eq!(change(cx), None);
        assert_eq!(settings.video_path(), Ok(VideoPath::Window));

        cx.update(|window, cx| input::focus_for_test("settings/video-automatic", window, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(settings.video_path(), Ok(VideoPath::Automatic));
        assert_eq!(change(cx), None);
    }

    #[gpui::test]
    fn the_navigation_never_moves_between_screens(cx: &mut TestAppContext) {
        let (catalog, cx) = cx.add_window_view(catalog(3));
        cx.run_until_parked();
        for mode in [DisplayMode::Desktop, DisplayMode::Television] {
            let mut first = None;
            for screen in [
                Destination::Home,
                Destination::Movies,
                Destination::Search,
                Destination::Library,
                Destination::Settings,
            ] {
                catalog.update(cx, |view, cx| {
                    view.mode = mode;
                    view.go(screen, cx);
                });
                cx.run_until_parked();
                let nav = (
                    cx.debug_bounds("topbar").expect("barra").top_right(),
                    cx.update(|_, cx| input::center_for_test("shell/avatar", cx)),
                );
                let here = nav;
                assert_eq!(*first.get_or_insert(here), here, "{mode:?} {screen:?}");
            }
            // La ficha, con su foto, tampoco.
            cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title(1), window, cx)));
            cx.run_until_parked();
            let nav = (
                cx.debug_bounds("topbar").expect("barra").top_right(),
                cx.update(|_, cx| input::center_for_test("shell/avatar", cx)),
            );
            assert_eq!(Some(nav), first, "{mode:?} ficha");
            catalog.update(cx, |view, cx| view.close(cx));
        }
    }

    /// HU-73: a un lado, la barra es vertical, cabe, no tapa el contenido y se llega de lado.
    #[gpui::test]
    fn the_side_bar_fits_beside_the_content_and_is_reached_sideways(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (_, cx) = cx.add_window_view(catalog_with(&settings));
        click("shell/settings", cx);
        click("settings/nav-left", cx);
        assert_eq!(settings.nav_place(), Ok(NavPlace::Left));

        // Una apertura nueva la recuerda.
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        cx.simulate_resize(gpui::size(px(960.), px(600.)));
        for (place, toward, away) in [
            (NavPlace::Left, "left", "right"),
            (NavPlace::Right, "right", "left"),
        ] {
            for mode in [DisplayMode::Desktop, DisplayMode::Television] {
                catalog.update(cx, |view, cx| {
                    view.mode = mode;
                    if theme::nav(cx) != place {
                        view.set_nav_place(place, cx);
                    }
                    view.go(Destination::Settings, cx);
                });
                cx.run_until_parked();
                let bar = cx.debug_bounds("topbar").expect("barra");
                assert!(bar.size.height > bar.size.width * 4., "vertical: {bar:?}");
                let avatar = cx.update(|_, cx| input::center_for_test("shell/avatar", cx));
                assert!(bar.top() > px(0.) && avatar.y > bar.bottom() && avatar.y < px(580.));
                let (left, right, rem) = cx.update(|window, cx| {
                    let rem = f32::from(window.rem_size());
                    (theme::left(cx) * rem, theme::right(cx) * rem, rem)
                });
                let clear = match place {
                    NavPlace::Left => left - f32::from(bar.right()),
                    _ => f32::from(bar.left()) - (960. - right),
                };
                assert!(clear >= rem, "{place:?} {mode:?}: aire {clear}");
            }
            // Se sale por su lado hasta el destino en uso, se recorre y se vuelve.
            cx.update(|window, cx| input::focus_for_test("settings/mode-desktop", window, cx));
            for _ in 0..4 {
                cx.simulate_keystrokes(toward);
            }
            focused("shell/settings", cx);
            cx.simulate_keystrokes("up");
            focused("shell/search", cx);
            cx.simulate_keystrokes("down down");
            focused("shell/avatar", cx);
            cx.simulate_keystrokes(away);
            let at = cx.update(|window, cx| input::focused(window, cx)).unwrap();
            assert!(at.starts_with("settings/"), "vuelve al contenido: {at}");
        }
        // Al volver arriba no se llega de lado.
        click("settings/nav-top", cx);
        cx.update(|window, cx| input::focus_for_test("settings/mode-television", window, cx));
        cx.simulate_keystrokes("right right right");
        let at = cx.update(|window, cx| input::focused(window, cx)).unwrap();
        assert!(at.starts_with("settings/"), "{at}");
    }

    /// HU-196: con una descarga, en los dos modos y en los tres sitios, cada parte de la barra
    /// queda centrada donde le toca.
    #[gpui::test]
    fn every_part_of_the_bar_is_centered_in_its_place(cx: &mut TestAppContext) {
        let mut film = TestDownloads::film();
        film.state = application::DownloadState::Paused(None);
        let (_, downloads) = crate::movie_view::download::fake::queue(vec![film]);
        cx.update(|cx| {
            cx.bind_keys(input::actions::bindings());
            cx.set_global(crate::movie_view::download::Downloads(downloads));
        });
        let (view, cx) = cx.add_window_view(catalog(1));
        let (width, height) = (1280., 800.);
        cx.simulate_resize(gpui::size(px(width), px(height)));
        let mid =
            |b: gpui::Bounds<gpui::Pixels>| (f32::from(b.center().x), f32::from(b.center().y));
        let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() <= 1., "{what}: {a} y {b}");
        for mode in [DisplayMode::Desktop, DisplayMode::Television] {
            for place in [NavPlace::Left, NavPlace::Right, NavPlace::Top] {
                let what = format!("{mode:?} {place:?}");
                view.update(cx, |view, cx| {
                    view.mode = mode;
                    view.set_nav_place(place, cx);
                    view.go(Destination::Settings, cx);
                });
                cx.run_until_parked();
                let bar = cx.debug_bounds("topbar").expect("barra");
                let (bar_x, bar_y) = mid(bar);
                let (ind_x, ind_y) = mid(cx.debug_bounds("activity-indicator").expect("descargas"));
                let avatar = cx.debug_bounds("avatar-face").expect("avatar");
                let (avatar_x, avatar_y) = mid(avatar);
                if place == NavPlace::Top {
                    // Una sola línea, y la marca del actual centrada bajo él.
                    near(ind_y, bar_y, &what);
                    near(avatar_y, bar_y, &what);
                    let line = mid(cx.debug_bounds("nav-underline").expect("línea"));
                    let active = cx
                        .debug_bounds("nav-active-ivory")
                        .or_else(|| cx.debug_bounds("nav-active-quiet"))
                        .expect("actual");
                    near(line.0, mid(active).0, &what);
                } else {
                    // Una sola columna, centrada en el alto, con la marca en el borde.
                    near(ind_x, bar_x, &what);
                    near(avatar_x, bar_x, &what);
                    let column = (f32::from(bar.top()) + f32::from(avatar.bottom())) / 2.;
                    near(column, height / 2., &what);
                    let edge = cx.debug_bounds("nav-edge").expect("marca");
                    match place {
                        NavPlace::Left => near(f32::from(edge.left()), 0., &what),
                        _ => near(f32::from(edge.right()), width, &what),
                    }
                }
                // «Actividad»: bajo la barra arriba; a un lado, centrada en el alto.
                view.update(cx, CatalogView::open_activity);
                cx.run_until_parked();
                let panel = cx.debug_bounds("activity-panel").expect("panel");
                if place == NavPlace::Top {
                    assert!(panel.top() >= bar.bottom(), "{what}: {panel:?}");
                } else {
                    near(mid(panel).1, height / 2., &what);
                }
                cx.update(|window, cx| view.update(cx, |view, cx| view.close_activity(window, cx)));
                cx.run_until_parked();
            }
        }
    }

    #[gpui::test]
    fn on_television_the_current_destination_is_ivory_only_when_focused(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        settings.set_display_mode(DisplayMode::Television).unwrap();
        let (view, cx) = cx.add_window_view(catalog_with(&settings));
        view.update(cx, |view, cx| view.go(Destination::Settings, cx));
        cx.run_until_parked();
        cx.update(|window, cx| input::focus_for_test("shell/settings", window, cx));
        cx.run_until_parked();
        focused("shell/settings", cx);
        assert!(cx.debug_bounds("nav-active-ivory").is_some());
        cx.simulate_keystrokes("left");
        focused("shell/search", cx);
        assert!(cx.debug_bounds("nav-active-quiet").is_some());
        assert!(cx.debug_bounds("nav-active-ivory").is_none());
        cx.simulate_keystrokes("right");
        focused("shell/settings", cx);
        assert!(cx.debug_bounds("nav-active-ivory").is_some());
        cx.simulate_keystrokes("down");
        let at = cx.update(|window, cx| input::focused(window, cx)).unwrap();
        assert!(at.starts_with("settings/"), "{at}");
        assert!(cx.debug_bounds("nav-active-quiet").is_some());
        assert!(cx.debug_bounds("nav-active-ivory").is_none());
    }

    #[gpui::test]
    fn the_top_bar_is_walked_with_the_arrows(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        settings.set_display_mode(DisplayMode::Television).unwrap();
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));

        cx.update(|window, cx| input::focus_for_test("shell/home", window, cx));
        for key in [
            "movies", "series", "library", "search", "settings", "avatar",
        ] {
            cx.simulate_keystrokes("right");
            focused(&format!("shell/{key}"), cx);
        }
        cx.simulate_keystrokes("left left enter");
        // Buscar abre con el campo enfocado y el teclado en pantalla a la vista (CA-10.3, CA-22.1).
        focused("search/field", cx);
        cx.update(|_, cx| assert!(input::is_painted_for_test("osk/Ñ", cx)));
        assert_eq!(
            catalog.read_with(cx, |v, _| v.destination),
            Destination::Search
        );
    }

    fn section(catalog: &Entity<CatalogView>, cx: &mut gpui::VisualTestContext) -> Section {
        catalog.read_with(cx, |view, _| view.section)
    }

    #[gpui::test]
    fn settings_sections_are_walked_with_mouse_and_keyboard(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        click("shell/settings", cx);
        for s in Section::shown() {
            cx.update(|_, cx| {
                assert!(input::is_painted_for_test(
                    &format!("settings/{}", s.key()),
                    cx
                ))
            });
        }
        assert_eq!(section(&catalog, cx), Section::General);
        click("settings/profiles", cx);
        cx.update(|_, cx| assert!(input::is_painted_for_test("profiles/priorities/add", cx)));
        click("profiles/priorities/add", cx);
        cx.simulate_keystrokes("escape escape");
        assert_eq!(section(&catalog, cx), Section::Profiles);
        click("settings/video", cx);
        assert_eq!(section(&catalog, cx), Section::Video);
        cx.update(|_, cx| assert!(!input::is_painted_for_test("prefs/Velocidad/2", cx)));
        click("prefs/Velocidad", cx);
        focused("prefs/Velocidad/2", cx);
        let anchor = cx.debug_bounds("video-trigger-Velocidad").unwrap();
        let menu = cx.debug_bounds("video-options").unwrap();
        assert_eq!(menu.size.width, anchor.size.width);
        assert_eq!(menu.right(), anchor.right());
        assert!(menu.top() >= anchor.bottom() || menu.bottom() <= anchor.top());
        cx.simulate_keystrokes("escape");
        focused("prefs/Velocidad", cx);
        click("settings/sources", cx);
        assert_eq!(section(&catalog, cx), Section::Sources);
        cx.update(|_, cx| assert!(input::is_painted_for_test("addons/add", cx)));

        // Flechas y Enter recorren el menú igual que el mando.
        cx.update(|window, cx| input::focus_for_test("settings/sources", window, cx));
        cx.simulate_keystrokes("down enter");
        focused("settings/storage", cx);
        assert_eq!(section(&catalog, cx), Section::Storage);
        for s in Section::shown()
            .skip_while(|&s| s != Section::Storage)
            .skip(1)
        {
            cx.simulate_keystrokes("down enter");
            focused(&format!("settings/{}", s.key()), cx);
            assert_eq!(section(&catalog, cx), s);
        }
        let between = Section::shown()
            .skip_while(|s| *s != Section::Metadata)
            .count()
            - 1;
        cx.simulate_keystrokes(&format!("{}enter", "up ".repeat(between)));
        assert_eq!(section(&catalog, cx), Section::Metadata);
        cx.update(|_, cx| assert!(input::is_painted_for_test("settings/change-key", cx)));
        cx.simulate_keystrokes(&format!("{}enter", "down ".repeat(between)));
        assert_eq!(section(&catalog, cx), Section::About);
    }

    /// La atribución que piden los términos de TMDB y de TheIntroDB vive en «Acerca de» (CA-01.4,
    /// CA-123.7, CA-125.6).
    #[gpui::test]
    fn about_credits_its_data_services(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(catalog(1));
        click("shell/settings", cx);
        click("settings/about", cx);
        for selector in ["tmdb-logo", "tmdb-credit", "introdb-credit"] {
            assert!(cx.debug_bounds(selector).is_some(), "{selector}");
        }
    }

    #[gpui::test]
    fn the_chosen_section_survives_leaving_and_coming_back(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        click("shell/settings", cx);
        click("settings/about", cx);

        click("shell/movies", cx);
        click("shell/settings", cx);

        assert_eq!(section(&catalog, cx), Section::About);
    }

    #[gpui::test]
    fn the_torrent_control_lives_only_in_sources_and_keeps_its_consent(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let database =
            Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(database);
        let (catalog, cx) = cx.add_window_view(catalog_with(&settings));
        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());
        // Con servicio, para que el control tenga botón.
        torrents.update(cx, |panel, cx| {
            *panel = TorrentPanel::new(Ok(application::Torrents::new(Arc::new(NoEngine))));
            cx.notify();
        });
        cx.run_until_parked();
        let engine =
            |cx: &mut gpui::VisualTestContext| torrents.read_with(cx, |p, _| p.engine().clone());

        // Apagado al abrir (CA-07.5) y sin control fuera de Fuentes.
        assert_eq!(engine(cx), Engine::Off);
        for key in [
            "shell/home",
            "shell/movies",
            "shell/library",
            "shell/settings",
        ] {
            click(key, cx);
            assert!(
                !painted("torrents/engine", cx),
                "control de torrents en {key}"
            );
        }
        click("settings/sources", cx);
        assert!(painted("torrents/engine", cx));

        click("torrents/engine", cx);
        focused("torrents/reject", cx);
        click("torrents/reject", cx);
        assert_eq!(engine(cx), Engine::Off);
    }

    #[gpui::test]
    fn the_consent_shows_over_a_sheet_without_the_control_painted(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let (catalog, cx) = cx.add_window_view(catalog(1));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let torrents = catalog.read_with(cx, |view, _| view.torrents.clone());

        // Lo que hace una fuente torrent con el motor apagado (CA-08.2).
        torrents.update(cx, TorrentPanel::ask);
        cx.run_until_parked();

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some("torrents")));
        assert!(painted("torrents/accept", cx));
        assert!(!painted("torrents/engine", cx));
        focused("torrents/reject", cx);
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
        assert_eq!(
            torrents.read_with(cx, |p, _| p.engine().clone()),
            Engine::Off
        );
    }

    fn white_jpeg() -> Vec<u8> {
        let photo = image::RgbImage::from_pixel(64, 36, image::Rgb([255, 255, 255]));
        let mut jpeg = std::io::Cursor::new(Vec::new());
        photo.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        jpeg.into_inner()
    }

    struct Covers(std::sync::atomic::AtomicUsize);

    impl application::MetadataProvider for Covers {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok((1..3)
                .map(|id| Title {
                    year: Some(2026),
                    synopsis: "Sinopsis".into(),
                    poster: Some(format!("poster-{id}")),
                    ..title(id)
                })
                .collect())
        }
        /// Una foto blanca de verdad: el peor caso para el texto.
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(white_jpeg())
        }
        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }
        fn details(&self, _: TitleKind, id: u64) -> Result<domain::TitleDetails, MetadataError> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(domain::TitleDetails {
                title: title(id),
                backdrop: Some(format!("foto-{id}")),
                genres: vec!["Aventura".into()],
                runtime_minutes: Some(108),
                directors: Vec::new(),
                cast: Vec::new(),
                recommendation_backdrops: Vec::new(),
                recommendations: Vec::new(),
                season_count: None,
                seasons: Vec::new(),
            })
        }
        fn episodes(&self, _: u64, _: u16) -> Result<Vec<domain::Episode>, MetadataError> {
            Ok(Vec::new())
        }
    }

    /// Salir de un episodio por la barra o con el mando no deja guardado a dónde volver.
    #[cfg(target_os = "windows")]
    #[gpui::test]
    fn changing_section_from_an_episode_forgets_both_screens(cx: &mut TestAppContext) {
        use crate::input::gamepad::{Command, connect_for_test};
        let (view, cx) = cx.add_window_view(catalog(1));
        view.update(cx, |view, _| {
            view.service = Some(BrowseCatalog::new(Arc::new(Covers(Default::default()))));
        });
        let series = Title {
            kind: TitleKind::Series,
            ..title(2)
        };
        cx.update(|window, cx| view.update(cx, |view, cx| view.open(series, window, cx)));
        cx.run_until_parked();
        let Some(Opened::Series(series)) = view.read_with(cx, |view, _| view.opened.clone()) else {
            panic!("la serie no se abrió");
        };
        let episode = domain::Episode {
            season: 1,
            number: 1,
            name: "Uno".into(),
            runtime_minutes: None,
            thumbnail: None,
            aired: true,
        };
        cx.update(|window, cx| {
            series.update(cx, |series, cx| series.open_episode(episode, window, cx));
        });
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| input::origins_for_test(cx)), 2);
        let mut send = connect_for_test(cx);
        let mut next = |cx: &mut gpui::VisualTestContext| {
            send(Command::Next, cx);
            view.read_with(cx, |view, _| view.destination)
        };
        // El episodio abre «Elegir fuente», que es un diálogo.
        assert_eq!(cx.update(|_, cx| input::top_dialog(cx)), Some("sources"));
        assert_eq!(next(cx), Destination::Home);
        cx.update(|_, cx| input::close_dialog("sources", cx));
        assert_eq!(next(cx), Destination::Movies);
        assert_eq!(cx.update(|_, cx| input::origins_for_test(cx)), 0);
    }

    #[gpui::test]
    fn the_home_cover_fills_the_window_behind_the_bar_and_header(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let covers = Arc::new(Covers(Default::default()));
        let (view, cx) = cx.add_window_view(catalog(0));
        view.update(cx, |view, cx| {
            view.service = Some(BrowseCatalog::new(covers.clone()));
            view.start_load(cx);
        });
        cx.run_until_parked();

        let window = cx.update(|window, _| window.viewport_size());
        let hero = cx.debug_bounds("home-hero").expect("portada");
        assert_eq!(hero.origin, point(px(0.), px(0.)));
        assert_eq!(hero.size.width, window.width);
        for key in ["shell/home", "shell/avatar", "home/play", "home/info"] {
            let at = cx.update(|_, cx| input::center_for_test(key, cx));
            assert!(hero.contains(&at), "{key} fuera de la portada");
        }

        // La foto y la ficha se piden una sola vez por título, aunque se repinte.
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(covers.0.load(std::sync::atomic::Ordering::SeqCst), 2);
        view.read_with(cx, |view, _| {
            assert!(view.posters.contains_key("foto-1") && view.posters.contains_key("foto-2"));
        });

        // Los indicadores se recorren con las flechas y se eligen con Enter.
        cx.update(|window, cx| input::focus_for_test("home/dot/0", window, cx));
        cx.simulate_keystrokes("right enter");
        focused("home/dot/1", cx);
        assert_eq!(view.read_with(cx, |view, _| view.featured_at), 1);
    }

    #[gpui::test]
    fn art_that_leaves_home_frees_its_photo_texture_and_tint(cx: &mut TestAppContext) {
        use application::MetadataProvider;
        let covers = Arc::new(Covers(Default::default()));
        let (view, cx) = cx.add_window_view(catalog(0));
        view.update(cx, |view, cx| {
            view.service = Some(BrowseCatalog::new(covers.clone()));
            view.start_load(cx);
        });
        cx.run_until_parked();
        // La foto de una entrada de «Continuar viendo» que acaba de salir de la fila.
        // Otros bytes que la portada: GPUI identifica cada imagen por su contenido.
        let mut bytes = white_jpeg();
        bytes.push(0);
        let old = Arc::new(crate::widgets::picture(bytes));
        let decoded = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| old.clone().get_render_image(window, cx))
        };
        decoded(cx);
        cx.run_until_parked();
        assert!(decoded(cx).is_some());
        view.update(cx, |view, cx| {
            let key = (TitleKind::Movie, 99);
            let mut details = covers.details(key.0, key.1).unwrap();
            details.backdrop = Some("vieja".into());
            view.art.insert(key, Some(details));
            view.posters.insert("vieja".into(), old.clone());
            view.tints.insert("vieja".into(), theme::bg());
            cx.notify();
        });
        cx.run_until_parked();

        view.read_with(cx, |view, _| {
            assert!(!view.art.contains_key(&(TitleKind::Movie, 99)));
            assert!(!view.posters.contains_key("vieja") && !view.tints.contains_key("vieja"));
            // Lo que sigue a la vista no se toca.
            assert!(view.posters.contains_key("foto-1"));
        });
        assert!(decoded(cx).is_none(), "la imagen decodificada se libera");
    }

    #[gpui::test]
    fn text_over_a_photo_stays_inside_the_dense_shade(cx: &mut TestAppContext) {
        let covers = Arc::new(Covers(Default::default()));
        let (view, cx) = cx.add_window_view(catalog(0));
        view.update(cx, |view, cx| {
            view.service = Some(BrowseCatalog::new(covers.clone()));
            view.start_load(cx);
        });
        cx.run_until_parked();

        // Los dos últimos, la ventana mínima (CA-57.2).
        let screens = [
            (DisplayMode::Desktop, 1920., 1080.),
            (DisplayMode::Desktop, 1100., 760.),
            (DisplayMode::Television, 1920., 1080.),
            (DisplayMode::Desktop, 960., 600.),
            (DisplayMode::Television, 960., 600.),
        ];
        // Con foto, la capa de oscurecido se pinta, cubre el texto y lo deja a 4,5:1 aunque la
        // foto sea blanca. GPUI no deja leer píxeles en las pruebas: el color se calcula.
        let shaded = |cx: &mut gpui::VisualTestContext, selectors: &[&'static str]| {
            let edge = cx.update(|window, cx| theme::text_edge(window, cx));
            let shade = cx
                .debug_bounds("photo-shade")
                .expect("oscurecido sobre la foto");
            for &selector in selectors {
                let text = cx.debug_bounds(selector).expect(selector);
                assert!(
                    shade.contains(&text.origin) && shade.contains(&text.bottom_right()),
                    "{selector} fuera del oscurecido"
                );
                let x = f32::from(text.right() - shade.left()) / f32::from(shade.size.width);
                let foot = f32::from(shade.bottom() - text.top()) / f32::from(shade.size.height);
                let ratio = theme::contrast_over_white_photo(x, foot, edge);
                assert!(ratio >= 4.5, "{selector}: {ratio:.2}:1");
            }
        };
        let fits = |cx: &mut gpui::VisualTestContext, width: f32, selectors: &[&'static str]| {
            let edge = cx.update(|window, cx| theme::text_edge(window, cx));
            for &selector in selectors {
                let bounds = cx.debug_bounds(selector).expect(selector);
                assert!(
                    bounds.right() <= px(width * edge + 1.),
                    "{selector} a {width}: {:?} pasa de la zona densa ({edge})",
                    bounds.right()
                );
            }
        };
        for place in [NavPlace::Left, NavPlace::Right, NavPlace::Top] {
            for (mode, width, height) in screens {
                view.update(cx, |view, cx| {
                    view.mode = mode;
                    view.set_nav_place(place, cx);
                });
                cx.simulate_resize(gpui::size(px(width), px(height)));
                cx.run_until_parked();
                fits(cx, width, &["home-title", "home-synopsis"]);
                shaded(cx, &["home-title", "home-synopsis"]);
            }
        }

        cx.update(|window, cx| view.update(cx, |view, cx| view.open(title(1), window, cx)));
        // La ficha que pide al abrirse llega antes que la de la prueba, que la sustituye.
        cx.run_until_parked();
        view.update(cx, |view, cx| {
            let Some(Opened::Movie(movie)) = &view.opened else {
                panic!("no se abrió la ficha");
            };
            movie.update(cx, |movie, cx| {
                movie.set_details_for_test(domain::TitleDetails {
                    title: Title {
                        name: "Un título bastante largo que tiene que partirse en líneas".into(),
                        synopsis: "Una sinopsis larga que ocupa varias líneas. ".repeat(8),
                        ..title(1)
                    },
                    backdrop: None,
                    genres: Vec::new(),
                    runtime_minutes: None,
                    directors: Vec::new(),
                    cast: vec![domain::CastMember {
                        name: "Intérprete".into(),
                        character: None,
                        portrait: None,
                    }],
                    recommendation_backdrops: Vec::new(),
                    recommendations: Vec::new(),
                    season_count: None,
                    seasons: Vec::new(),
                });
                cx.notify();
            });
        });
        for (mode, width, height) in screens {
            view.update(cx, |view, cx| {
                view.mode = mode;
                cx.notify();
            });
            cx.simulate_resize(gpui::size(px(width), px(height)));
            cx.run_until_parked();
            fits(cx, width, &["sheet-title", "sheet-synopsis"]);
            let hero = cx.debug_bounds("sheet-hero").expect("banda");
            assert_eq!((hero.left(), hero.size.width), (px(0.), px(width)));
            let cast = cx.debug_bounds("movie-cast").expect("reparto");
            assert!(cast.top() >= hero.bottom(), "las filas van sobre el fondo");
            shaded(cx, &["sheet-title", "sheet-synopsis"]);
        }

        let series = Title {
            kind: TitleKind::Series,
            name: "Una serie".into(),
            synopsis: "Una sinopsis larga que ocupa varias líneas. ".repeat(8),
            ..title(2)
        };
        cx.update(|window, cx| view.update(cx, |view, cx| view.open(series, window, cx)));
        cx.run_until_parked();
        for (mode, width, height) in screens {
            view.update(cx, |view, cx| {
                view.mode = mode;
                cx.notify();
            });
            cx.simulate_resize(gpui::size(px(width), px(height)));
            cx.run_until_parked();
            fits(cx, width, &["sheet-title"]);
            shaded(cx, &["sheet-title"]);
        }
    }

    struct NoEngine;

    impl application::TorrentEngine for NoEngine {
        fn is_on(&self) -> bool {
            false
        }
        fn turn_on(&self) -> Result<(), application::TorrentError> {
            Ok(())
        }
        fn turn_off(&self) {}
        fn open(
            &self,
            _: &domain::TorrentFile,
        ) -> Result<Box<dyn application::MediaSource>, application::TorrentError> {
            Err(application::TorrentError::Off)
        }
    }
}
