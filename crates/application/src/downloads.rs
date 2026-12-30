//! Películas y episodios que la persona pide descargar (HU-141, HU-138, AD-191): la cola, sus
//! estados y los puertos.

use crate::{ExternalSubtitle, MediaSource, SavedTitle, TorrentError, Torrents};
use domain::StreamSource;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// Lo que se deja libre en el disco (CA-141.4).
pub const DOWNLOAD_RESERVE: u64 = 1_000_000_000;
/// Con menos que esto libre, un fallo al escribir es que el disco se llenó.
const DISK_FULL: u64 = 64_000_000;
/// Cada cuánto se calcula la velocidad.
const PACE: Duration = Duration::from_secs(1);
/// Cada cuánto se guarda lo recibido, por si la aplicación se cierra.
const SAVE_EVERY: Duration = Duration::from_secs(5);
/// Cada cuánto mira una lectura si ya llegó lo que espera.
const ARRIVAL: Duration = Duration::from_millis(50);

/// Por qué no se guarda una película.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    /// Se pidió parar.
    #[error("la descarga se detuvo")]
    Stopped,
    /// El motor de torrents está apagado.
    #[error("el motor de torrents está apagado")]
    EngineOff,
    /// Nadie entrega el contenido.
    #[error("la fuente no responde")]
    NoAnswer,
    /// La fuente contestó con un error. Lleva el motivo, sin la dirección.
    #[error("la fuente falló: {0}")]
    Source(String),
    /// No cabe dejando [`DOWNLOAD_RESERVE`] libre.
    #[error("faltan {missing} bytes libres")]
    NoSpace {
        /// Cuántos bytes faltan.
        missing: u64,
    },
    /// El disco se llenó mientras se descargaba.
    #[error("el disco está lleno")]
    DiskFull,
    /// Ya está en la lista con el mismo destino.
    #[error("la película ya está en la lista")]
    Duplicate,
    /// No se puede ver hasta que termine.
    #[error("no se puede abrir hasta que termine")]
    NotYet,
    /// No se pudo leer o escribir en el dispositivo. Lleva el motivo.
    #[error("no se pudo guardar: {0}")]
    Storage(String),
}

impl From<TorrentError> for DownloadError {
    fn from(error: TorrentError) -> Self {
        match error {
            TorrentError::Off => Self::EngineOff,
            TorrentError::NotFound => Self::NoAnswer,
            error => Self::Source(error.to_string()),
        }
    }
}

/// Qué episodio es una descarga de una serie (AD-189).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DownloadedEpisode {
    /// Número de la temporada.
    pub season: u16,
    /// Número del episodio dentro de la temporada.
    pub number: u16,
    /// Su nombre; puede venir vacío.
    pub name: String,
}

/// Lo que se pide descargar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDownload {
    /// Identificador de IMDb.
    pub imdb: String,
    /// La película o la serie.
    pub title: SavedTitle,
    /// El episodio, si es de una serie.
    pub episode: Option<DownloadedEpisode>,
    /// Calidad y audio de la fuente elegida, si se conocen.
    pub detail: Option<String>,
    /// Su año, si se sabe.
    pub year: Option<u16>,
    /// Tamaño que declaró la fuente al probarla.
    pub size: Option<u64>,
    /// De dónde se baja. Puede llevar claves: no se registra ni se muestra.
    pub source: StreamSource,
    /// Carpeta que eligió la persona; `None` es dentro de la aplicación.
    pub folder: Option<PathBuf>,
}

/// En qué punto está una descarga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadState {
    /// Espera a que terminen las anteriores.
    Waiting,
    /// En curso.
    Active,
    /// En pausa. Con un motivo si no la pidió la persona.
    Paused(Option<DownloadError>),
    /// La fuente falló: se puede reintentar.
    Failed(DownloadError),
    /// Se canceló y falta soltar el archivo para borrarlo.
    Removing,
    /// Completa.
    Done,
}

/// Una descarga guardada, sin su fuente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    /// Con qué se identifica.
    pub id: i64,
    /// Identificador de IMDb.
    pub imdb: String,
    /// La película o la serie.
    pub title: SavedTitle,
    /// El episodio, si es de una serie.
    pub episode: Option<DownloadedEpisode>,
    /// Calidad y audio de la fuente elegida, si se conocen.
    pub detail: Option<String>,
    /// Su año, si se sabe.
    pub year: Option<u16>,
    /// Tamaño del vídeo, si se sabe.
    pub size: Option<u64>,
    /// Bytes recibidos.
    pub received: u64,
    /// Carpeta que eligió la persona; `None` es dentro de la aplicación.
    pub folder: Option<PathBuf>,
    /// Nombre del archivo: sin extensión mientras no termina.
    pub file: String,
    /// En qué punto está.
    pub state: DownloadState,
}

/// Una descarga con lo que se sabe de ella mientras está en curso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadStatus {
    /// La descarga, con lo recibido hasta ahora.
    pub download: Download,
    /// Bytes por segundo.
    pub speed: u64,
    /// Se está comprobando lo que ya había en el disco.
    pub checking: bool,
    /// La fuente no permitió continuar y empezó de cero.
    pub restarted: bool,
}

/// Lo que acompaña a una película para verla sin internet (CA-142.1, CA-142.3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Extras {
    /// Imagen del póster.
    pub poster: Option<Vec<u8>>,
    /// Subtítulos externos.
    pub subtitles: Vec<ExternalSubtitle>,
}

/// Puerto donde se guardan las descargas: su lista y sus archivos (AD-193).
pub trait DownloadStore: Send + Sync {
    /// Las guardadas, en el orden en que se pidieron: completas o en pausa. Olvida las completas
    /// que fueron a una carpeta de la persona.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si falla el almacenamiento.
    fn list(&self) -> Result<Vec<Download>, DownloadError>;
    /// Reserva su archivo, sin usar el nombre de otro, y la guarda.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede escribir en la carpeta o guardar.
    fn add(&self, new: &NewDownload) -> Result<Download, DownloadError>;
    /// De dónde se baja.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si falla el almacenamiento o ya no la tiene.
    fn source(&self, id: i64) -> Result<StreamSource, DownloadError>;
    /// El archivo incompleto. Crea su carpeta si es de la aplicación.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede usar su carpeta.
    fn partial(&self, download: &Download) -> Result<PathBuf, DownloadError>;
    /// Guarda lo recibido y el tamaño.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si falla el almacenamiento.
    fn save(&self, id: i64, received: u64, size: Option<u64>) -> Result<(), DownloadError>;
    /// Da al archivo su nombre definitivo, olvida la fuente y devuelve ese nombre y su tamaño.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede renombrar o guardar: sigue incompleta.
    fn finish(&self, download: &Download) -> Result<(String, u64), DownloadError>;
    /// Borra lo recibido de una descarga sin terminar y la quita de la lista. Nada más.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede borrar: sigue en la lista.
    fn discard(&self, download: &Download) -> Result<(), DownloadError>;
    /// Borra la carpeta de una película terminada dentro de la aplicación y la quita de la lista.
    /// Si su archivo ya no está, no borra más que [`DownloadStore::discard`].
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede borrar: sigue en la lista.
    fn delete(&self, download: &Download) -> Result<(), DownloadError>;
    /// El vídeo de una descarga terminada, si sigue en el disco.
    fn file(&self, download: &Download) -> Option<PathBuf>;
    /// Abre para leer el vídeo de una descarga, también si está incompleto (AD-194).
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no está o no se puede leer.
    fn open(&self, download: &Download) -> Result<Box<dyn MediaSource>, DownloadError>;
    /// Guarda junto a la película lo que haga falta sin internet.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede escribir.
    fn keep(&self, download: &Download, extras: &Extras) -> Result<(), DownloadError>;
    /// Lo guardado con [`DownloadStore::keep`]. Vacío si no hay nada o no se puede leer.
    fn extras(&self, download: &Download) -> Extras;
    /// Bytes libres en el disco de `folder`, o en el de la aplicación, si se sabe.
    fn free_space(&self, folder: Option<&Path>) -> Option<u64>;

    /// Si ambos destinos comparten el espacio disponible.
    fn same_volume(&self, first: Option<&Path>, second: Option<&Path>) -> bool {
        first == second
    }
}

/// Puerto que baja un enlace directo.
pub trait LinkDownloader: Send + Sync {
    /// Baja `url` a `to` y sigue desde lo que ya tenga si el servidor lo permite; si no, empieza
    /// de cero y lo dice en `progress`. Bloquea hasta terminar.
    ///
    /// # Errors
    ///
    /// [`DownloadError`] si se pide parar, la fuente falla o no se puede escribir.
    fn download(&self, url: &str, to: &Path, progress: &Progress) -> Result<(), DownloadError>;
}

/// Velocidad de una descarga, medida entre dos momentos.
struct Pace {
    since: Instant,
    from: u64,
    speed: u64,
    saved: Instant,
}

/// Lo que comparten la cola y quien descarga: el avance y la petición de parar.
pub struct Progress {
    stop: AtomicBool,
    received: AtomicU64,
    /// 0 mientras no se sabe.
    size: AtomicU64,
    checking: AtomicBool,
    restarted: AtomicBool,
    pace: Mutex<Pace>,
    save: Box<dyn Fn(u64, Option<u64>) + Send + Sync>,
    /// Ya está entero en su archivo.
    complete: AtomicBool,
    /// Terminó, bien o mal: no llegará nada más.
    ended: AtomicBool,
    /// Con qué leer cualquier parte y pedirla primero. Solo lo dan los torrents.
    live: Mutex<Option<LiveReader>>,
}

/// Abre una lectura de lo que se está descargando.
pub type LiveReader = Box<dyn Fn() -> io::Result<Box<dyn MediaSource>> + Send + Sync>;

impl Progress {
    /// Empieza con lo ya recibido. `save` recibe de vez en cuando el avance y el tamaño.
    pub fn new(
        received: u64,
        size: Option<u64>,
        save: impl Fn(u64, Option<u64>) + Send + Sync + 'static,
    ) -> Self {
        let now = Instant::now();
        Self {
            stop: AtomicBool::new(false),
            received: AtomicU64::new(received),
            size: AtomicU64::new(size.unwrap_or(0)),
            checking: AtomicBool::new(false),
            restarted: AtomicBool::new(false),
            pace: Mutex::new(Pace {
                since: now,
                from: received,
                speed: 0,
                saved: now,
            }),
            save: Box::new(save),
            complete: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            live: Mutex::default(),
        }
    }

    /// El archivo ya está entero: quien lo lea deja de depender de la fuente.
    pub fn complete(&self) {
        self.complete.store(true, Ordering::SeqCst);
    }

    /// Ofrece leer lo que se descarga en cualquier orden.
    pub fn lend(&self, reader: LiveReader) {
        *lock(&self.live) = Some(reader);
    }

    /// Terminó: ya no se espera por lo que falte.
    fn end(&self, complete: bool) {
        if complete {
            self.complete();
        }
        self.ended.store(true, Ordering::SeqCst);
        *lock(&self.live) = None;
    }

    /// Parte recibida, de 0 a 1.
    fn portion(&self) -> f64 {
        if self.complete.load(Ordering::SeqCst) {
            return 1.;
        }
        self.size()
            .map_or(0., |size| self.received() as f64 / size as f64)
    }

    /// Pide parar.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// La petición de parar.
    pub fn stop_flag(&self) -> &AtomicBool {
        &self.stop
    }

    /// Si se pidió parar.
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Se está comprobando lo que ya había.
    pub fn check(&self) {
        self.checking.store(true, Ordering::Relaxed);
    }

    /// Se empieza a recibir desde `received`: lo anterior no cuenta para la velocidad.
    pub fn begin(&self, received: u64, size: Option<u64>) {
        self.received.store(received, Ordering::Relaxed);
        if let Some(size) = size {
            self.size.store(size, Ordering::Relaxed);
        }
        let mut pace = lock(&self.pace);
        (pace.since, pace.from, pace.speed) = (Instant::now(), received, 0);
        self.checking.store(false, Ordering::Relaxed);
    }

    /// La fuente no permite continuar: se vuelve a empezar.
    pub fn restart(&self) {
        self.restarted.store(true, Ordering::Relaxed);
    }

    /// Anota lo recibido en total. Hay que llamarla también cuando no llega nada.
    pub fn advance(&self, received: u64) {
        self.advance_at(received, Instant::now());
    }

    fn advance_at(&self, received: u64, now: Instant) {
        self.received.store(received, Ordering::Relaxed);
        let mut pace = lock(&self.pace);
        let elapsed = now.saturating_duration_since(pace.since);
        if elapsed < PACE {
            return;
        }
        let bytes = received.saturating_sub(pace.from) as f64;
        pace.speed = (bytes / elapsed.as_secs_f64()) as u64;
        (pace.since, pace.from) = (now, received);
        let save = now.saturating_duration_since(pace.saved) >= SAVE_EVERY;
        if save {
            pace.saved = now;
        }
        drop(pace);
        if save {
            (self.save)(received, self.size());
        }
    }

    /// Bytes recibidos.
    pub fn received(&self) -> u64 {
        self.received.load(Ordering::Relaxed)
    }

    /// Tamaño del vídeo, si se sabe.
    pub fn size(&self) -> Option<u64> {
        Some(self.size.load(Ordering::Relaxed)).filter(|&size| size > 0)
    }

    /// Bytes por segundo. Una lectura que lleva varios segundos sin avisar es que no llega nada.
    fn speed(&self) -> u64 {
        let pace = lock(&self.pace);
        if pace.since.elapsed() > PACE * 4 {
            0
        } else {
            pace.speed
        }
    }
}

/// Toma el candado aunque otro hilo entrara en pánico con él.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Queue {
    items: Vec<Download>,
    /// La que está en curso. Se queda hasta soltar su archivo, aunque ya se pidiera pararla.
    running: Option<(i64, Arc<Progress>)>,
    /// Hay un hilo atendiendo la cola.
    working: bool,
}

impl Queue {
    fn get(&mut self, id: i64) -> Option<&mut Download> {
        self.items.iter_mut().find(|download| download.id == id)
    }

    /// Si ya está con el mismo destino. No cuenta lo que ya salió a una carpeta de la persona.
    fn holds(&self, new: &NewDownload) -> bool {
        let number = |of: &Option<DownloadedEpisode>| of.as_ref().map(|of| (of.season, of.number));
        self.items.iter().any(|of| {
            let gone = of.folder.is_some() && of.state == DownloadState::Done;
            let same = of.imdb == new.imdb && number(&of.episode) == number(&new.episode);
            same && of.folder == new.folder && !gone
        })
    }

    fn pause(&mut self, id: i64) {
        if let Some(download) = self.get(id)
            && matches!(
                download.state,
                DownloadState::Active | DownloadState::Waiting
            )
        {
            download.state = DownloadState::Paused(None);
            self.halt(id);
        }
    }
}

struct Inner {
    store: Arc<dyn DownloadStore>,
    links: Arc<dyn LinkDownloader>,
    /// Se conoce después de abrir los datos.
    torrents: OnceLock<Torrents>,
    queue: Mutex<Queue>,
    /// Se están creando archivos: dos pulsaciones seguidas no añaden lo mismo dos veces. Va aparte
    /// de la cola, y siempre antes, para que la interfaz pueda leerla mientras tanto.
    adding: Mutex<()>,
}

/// Dice qué parte del vídeo se recibió, de 0 a 1.
pub type Received = Arc<dyn Fn() -> f64 + Send + Sync>;

/// Una película abierta para verla.
pub struct OpenFilm {
    /// El vídeo.
    pub source: Box<dyn MediaSource>,
    /// Los subtítulos que se guardaron con ella.
    pub subtitles: Vec<ExternalSubtitle>,
    /// Hasta dónde se puede saltar, si llega en orden y aún no terminó (CA-143.4).
    pub received: Option<Received>,
}

/// Un vídeo que se lee mientras se descarga (AD-194). Lo que falta se espera; al completarse se
/// lee solo del archivo.
struct Arriving {
    file: Box<dyn MediaSource>,
    /// La lectura del torrent; sin ella el archivo llega en orden.
    live: Option<Box<dyn MediaSource>>,
    progress: Arc<Progress>,
    at: u64,
    cancelled: Arc<AtomicBool>,
}

impl MediaSource for Arriving {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.cancelled.load(Ordering::SeqCst) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelada"));
            }
            let size = self.progress.size();
            if buf.is_empty() || size.is_some_and(|size| self.at >= size) {
                return Ok(0);
            }
            let complete = self.progress.complete.load(Ordering::SeqCst);
            if let Some(live) = self.live.as_mut().filter(|_| !complete) {
                match live.read(buf) {
                    Ok(read) => {
                        self.at += read as u64;
                        return Ok(read);
                    }
                    // Terminó mientras se leía: lo que falta está en el archivo.
                    Err(_) if self.progress.complete.load(Ordering::SeqCst) => continue,
                    Err(error) => return Err(error),
                }
            }
            // Suelta el torrent en cuanto deja de hacer falta.
            self.live = None;
            let received = self.progress.received();
            let ready = received.saturating_sub(self.at);
            let most = if complete { u64::MAX } else { ready };
            let most = usize::try_from(most).unwrap_or(usize::MAX).min(buf.len());
            if most > 0 {
                self.file.seek(self.at)?;
                let read = self.file.read(&mut buf[..most])?;
                if read > 0 || complete {
                    self.at += read as u64;
                    return Ok(read);
                }
            }
            if !complete && size.is_some_and(|size| index_ahead(self.at, received, size)) {
                return Ok(0);
            }
            if self.progress.ended.load(Ordering::SeqCst) && !complete {
                return Err(io::Error::other("la descarga se detuvo"));
            }
            std::thread::sleep(ARRIVAL);
        }
    }

    fn seek(&mut self, offset: u64) -> io::Result<u64> {
        if let Some(live) = &mut self.live
            && let Err(error) = live.seek(offset)
        {
            if !self.progress.complete.load(Ordering::SeqCst) {
                return Err(error);
            }
            self.live = None;
        }
        self.at = offset;
        Ok(offset)
    }

    fn size(&self) -> Option<u64> {
        self.progress.size()
    }

    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        let live = self.live.as_ref().map(|live| live.canceller());
        let cancelled = self.cancelled.clone();
        Box::new(move || {
            cancelled.store(true, Ordering::SeqCst);
            if let Some(live) = &live {
                live();
            }
        })
    }
}

/// Si se pide la cola de un archivo que llega en orden y aún no la tiene. Ahí guarda un MKV su índice,
/// y el reproductor lo busca al cambiar de pista: esperarlo pararía el vídeo hasta el final de la
/// descarga. Sin él, el reproductor avanza leyendo el archivo.
const fn index_ahead(at: u64, received: u64, size: u64) -> bool {
    at > received && size.saturating_sub(at) <= size / 50
}

/// Si un archivo que llega en orden se puede abrir con sus primeros `received` bytes. Un MP4 con el
/// índice detrás del vídeo, no (CA-143.5).
fn opens_early(file: &mut dyn MediaSource, received: u64) -> io::Result<bool> {
    let mut at = 0_u64;
    loop {
        let mut head = [0; 16];
        if at.saturating_add(head.len() as u64) > received {
            return Ok(false);
        }
        file.seek(at)?;
        let mut filled = 0;
        while filled < head.len() {
            match file.read(&mut head[filled..])? {
                0 => return Ok(false),
                read => filled += read,
            }
        }
        let [a, b, c, d, kind @ .., _, _, _, _, _, _, _, _] = head;
        if at == 0 && &kind != b"ftyp" {
            // No es un MP4: los demás se abren por el principio.
            return Ok(true);
        }
        match &kind {
            b"moov" => return Ok(true),
            b"mdat" => return Ok(false),
            _ => {}
        }
        let long = u64::from_be_bytes([
            head[8], head[9], head[10], head[11], head[12], head[13], head[14], head[15],
        ]);
        let length = match u32::from_be_bytes([a, b, c, d]) {
            1 => long,
            length => length.into(),
        };
        if length < 8 {
            // Dañado o hasta el final: que lo diga el reproductor cuando esté entero.
            return Ok(false);
        }
        at = at.saturating_add(length);
    }
}

/// Caso de uso de las descargas: una a la vez y las demás en orden (CA-141.6).
#[derive(Clone)]
pub struct ManageDownloads(Arc<Inner>);

impl ManageDownloads {
    /// Lee las guardadas. Las que no terminaron quedan en pausa (CA-141.8).
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede leer la lista.
    pub fn new(
        store: Arc<dyn DownloadStore>,
        links: Arc<dyn LinkDownloader>,
    ) -> Result<Self, DownloadError> {
        let queue = Queue {
            items: store.list()?,
            ..Queue::default()
        };
        Ok(Self(Arc::new(Inner {
            store,
            links,
            torrents: OnceLock::new(),
            queue: Mutex::new(queue),
            adding: Mutex::default(),
        })))
    }

    /// Con qué motor se bajan los torrents. Solo cuenta la primera vez.
    pub fn use_torrents(&self, torrents: Torrents) {
        // Al cambiar de perfil llega el mismo motor.
        let _ = self.0.torrents.set(torrents);
    }

    /// Todas, en el orden en que se pidieron.
    pub fn list(&self) -> Vec<DownloadStatus> {
        let queue = lock(&self.0.queue);
        let live = |id| (queue.running.as_ref()).filter(|(of, _)| *of == id);
        let status = |download: &Download| {
            let mut download = download.clone();
            let progress = live(download.id).map(|(_, progress)| progress);
            if let Some(progress) = progress {
                download.received = progress.received();
                download.size = progress.size().or(download.size);
            }
            let active = progress.filter(|_| download.state == DownloadState::Active);
            DownloadStatus {
                download,
                speed: active.map_or(0, |progress| progress.speed()),
                checking: active.is_some_and(|p| p.checking.load(Ordering::Relaxed)),
                restarted: active.is_some_and(|p| p.restarted.load(Ordering::Relaxed)),
            }
        };
        queue.items.iter().map(status).collect()
    }

    /// Añade una descarga al final de la cola y devuelve su id. Bloquea mientras crea su archivo.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Duplicate`] si ya está en ese destino, [`DownloadError::NoSpace`] si no
    /// cabe y [`DownloadError::Storage`] si no se puede escribir.
    pub fn add(&self, new: &NewDownload) -> Result<i64, DownloadError> {
        let _adding = lock(&self.0.adding);
        if lock(&self.0.queue).holds(new) {
            return Err(DownloadError::Duplicate);
        }
        self.0
            .admission_room(new.folder.as_deref(), new.size.unwrap_or(0))?;
        let mut download = self.0.store.add(new)?;
        download.state = DownloadState::Waiting;
        let id = download.id;
        let mut queue = lock(&self.0.queue);
        queue.items.push(download);
        self.work(queue)?;
        Ok(id)
    }

    /// Añade los episodios que no estén ya, en su orden, o ninguno (CA-138.2, CA-138.7). Devuelve
    /// el id de cada uno, y `None` para los que ya estaban. Bloquea mientras crea sus archivos.
    ///
    /// # Errors
    ///
    /// [`DownloadError::NoSpace`] si no caben junto a lo que falta de la cola y
    /// [`DownloadError::Storage`] si no se puede escribir.
    pub fn add_episodes(&self, all: &[NewDownload]) -> Result<Vec<Option<i64>>, DownloadError> {
        let _adding = lock(&self.0.adding);
        // Van todos al mismo sitio.
        let folder = all.first().and_then(|new| new.folder.as_deref());
        let (needed, held) = {
            let queue = lock(&self.0.queue);
            let held: Vec<bool> = all.iter().map(|new| queue.holds(new)).collect();
            let new = all.iter().zip(&held).filter(|(_, held)| !**held);
            let needed = new.fold(0u64, |total, (new, _)| {
                total.saturating_add(new.size.unwrap_or(0))
            });
            (needed, held)
        };
        if held.iter().all(|held| *held) {
            return Ok(vec![None; all.len()]);
        }
        self.0.admission_room(folder, needed)?;
        // Aparte hasta tenerlos todos: nada empieza si alguno falla.
        let mut fresh = Queue::default();
        let mut added = Vec::new();
        for (new, held) in all.iter().zip(held) {
            if held || fresh.holds(new) {
                added.push(None);
                continue;
            }
            match self.0.store.add(new) {
                Ok(mut download) => {
                    download.state = DownloadState::Waiting;
                    added.push(Some(download.id));
                    fresh.items.push(download);
                }
                Err(error) => {
                    // Se acaban de crear, vacíos. Uno que no se pueda quitar sigue en la lista.
                    (fresh.items).retain(|of| self.0.store.discard(of).is_err());
                    lock(&self.0.queue).items.append(&mut fresh.items);
                    return Err(error);
                }
            }
        }
        let mut queue = lock(&self.0.queue);
        queue.items.append(&mut fresh.items);
        self.work(queue)?;
        Ok(added)
    }

    /// Deja en pausa una descarga en curso o en espera, y conserva lo recibido.
    pub fn pause(&self, id: i64) {
        self.pause_all(&[id]);
    }

    /// Lo mismo con varias a la vez: al parar una no empieza otra de ellas (CA-138.5).
    pub fn pause_all(&self, ids: &[i64]) {
        let mut queue = lock(&self.0.queue);
        for &id in ids {
            queue.pause(id);
        }
    }

    /// Quita una serie: borra sus episodios terminados y cancela los demás (CA-138.6). Intenta
    /// todos aunque uno falle.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si alguno no se puede borrar: sigue en la lista.
    pub fn remove_all(&self, ids: &[i64]) -> Result<(), DownloadError> {
        self.pause_all(ids);
        let mut result = Ok(());
        for &id in ids {
            // Cada una solo actúa en su caso: terminada o sin terminar.
            result = result.and(self.delete(id)).and(self.cancel(id));
        }
        result
    }

    /// Reanuda desde Actividad, avisando primero si el motor necesita consentimiento.
    ///
    /// # Errors
    /// Devuelve el motivo si el motor está apagado o no se puede leer o reanudar la descarga.
    pub fn resume_with_consent(&self, id: i64) -> Result<(), DownloadError> {
        let on = self.0.torrents.get().is_some_and(Torrents::is_on);
        let stopped = lock(&self.0.queue).items.iter().any(|of| {
            of.id == id
                && matches!(
                    of.state,
                    DownloadState::Paused(_) | DownloadState::Failed(_)
                )
        });
        if !on && stopped && matches!(self.0.store.source(id)?, StreamSource::Torrent(_)) {
            return Err(DownloadError::EngineOff);
        }
        self.resume(id)
    }

    /// Reanuda o reintenta: vuelve a la cola.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si el sistema no da un hilo.
    pub fn resume(&self, id: i64) -> Result<(), DownloadError> {
        let mut queue = lock(&self.0.queue);
        if let Some(download) = queue.get(id)
            && matches!(
                download.state,
                DownloadState::Paused(_) | DownloadState::Failed(_)
            )
        {
            download.state = DownloadState::Waiting;
        }
        self.work(queue)
    }

    /// Cancela una sin terminar y borra lo recibido. Si está en curso, lo borra al soltarla.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede borrar: sigue en la lista.
    pub fn cancel(&self, id: i64) -> Result<(), DownloadError> {
        let mut queue = lock(&self.0.queue);
        let Some(download) = queue.get(id) else {
            return Ok(());
        };
        if download.state == DownloadState::Done {
            return Ok(());
        }
        if queue.halt(id) {
            if let Some(download) = queue.get(id) {
                download.state = DownloadState::Removing;
            }
            return Ok(());
        }
        let download = download_of(&queue, id)?;
        self.0.store.discard(&download)?;
        queue.items.retain(|download| download.id != id);
        Ok(())
    }

    /// Borra una película terminada dentro de la aplicación, con su carpeta (CA-142.7).
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede borrar: sigue en la lista.
    pub fn delete(&self, id: i64) -> Result<(), DownloadError> {
        self.drop_done(id, |store, download| match download.folder {
            // La carpeta es de la persona.
            Some(_) => store.discard(download),
            None => store.delete(download),
        })
    }

    /// Quita de la lista una terminada, sin borrar su vídeo si aparece (CA-142.8, CA-142.9).
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si falla el almacenamiento: sigue en la lista.
    pub fn forget(&self, id: i64) -> Result<(), DownloadError> {
        self.drop_done(id, |store, download| store.discard(download))
    }

    fn drop_done(
        &self,
        id: i64,
        remove: impl Fn(&dyn DownloadStore, &Download) -> Result<(), DownloadError>,
    ) -> Result<(), DownloadError> {
        let mut queue = lock(&self.0.queue);
        let done = |of: &&mut Download| of.state == DownloadState::Done;
        if let Some(download) = queue.get(id).filter(done) {
            remove(self.0.store.as_ref(), download)?;
            queue.items.retain(|download| download.id != id);
        }
        Ok(())
    }

    /// El vídeo de una terminada, si sigue en el disco.
    pub fn file(&self, id: i64) -> Option<PathBuf> {
        let download = download_of(&lock(&self.0.queue), id).ok()?;
        self.0.store.file(&download)
    }

    /// Las terminadas cuyo archivo ya no está (CA-142.8). Toca el disco.
    pub fn missing(&self) -> Vec<i64> {
        let mut done = lock(&self.0.queue).items.clone();
        done.retain(|of| of.state == DownloadState::Done && self.0.store.file(of).is_none());
        done.into_iter().map(|download| download.id).collect()
    }

    /// Abre una terminada o en curso, con los subtítulos que se guardaron con ella. Puede tardar.
    ///
    /// # Errors
    ///
    /// [`DownloadError::NotYet`] si no se puede ver sin terminar y [`DownloadError::Storage`] si el
    /// archivo no está o no se puede leer.
    pub fn open(&self, id: i64) -> Result<OpenFilm, DownloadError> {
        let (download, mut file, progress) = {
            // Con el candado: al terminar, el archivo cambia de nombre.
            let queue = lock(&self.0.queue);
            let download = download_of(&queue, id)?;
            let running = queue.running.as_ref().filter(|(of, _)| *of == id);
            let progress = running.map(|(_, progress)| progress.clone());
            if download.state != DownloadState::Done && progress.is_none() {
                return Err(DownloadError::NotYet);
            }
            let file = self.0.store.open(&download)?;
            (download, file, progress)
        };
        let subtitles = self.0.store.extras(&download).subtitles;
        let Some(progress) = progress.filter(|_| download.state != DownloadState::Done) else {
            return Ok(OpenFilm {
                source: file,
                subtitles,
                received: None,
            });
        };
        let failed = |error: io::Error| DownloadError::Storage(error.to_string());
        let live = (lock(&progress.live).as_ref().map(|open| open()))
            .transpose()
            .map_err(failed)?;
        let mut received: Option<Received> = None;
        if live.is_none() && !progress.complete.load(Ordering::SeqCst) {
            // Un torrent sin lectura propia aún comprueba el disco, y lo suyo no llega en orden.
            let ordered = matches!(self.0.store.source(id)?, StreamSource::Url(_));
            if !ordered || !opens_early(file.as_mut(), progress.received()).map_err(failed)? {
                return Err(DownloadError::NotYet);
            }
            let progress = progress.clone();
            received = Some(Arc::new(move || progress.portion()));
        }
        Ok(OpenFilm {
            source: Box::new(Arriving {
                file,
                live,
                progress,
                at: 0,
                cancelled: Arc::default(),
            }),
            subtitles,
            received,
        })
    }

    /// Guarda junto a la película lo que haga falta sin internet, si sigue en la lista y dentro de
    /// la aplicación.
    ///
    /// # Errors
    ///
    /// [`DownloadError::Storage`] si no se puede escribir.
    pub fn keep(&self, id: i64, extras: &Extras) -> Result<(), DownloadError> {
        // Con el candado: al cancelar se borra también lo que se guarde aquí.
        let queue = lock(&self.0.queue);
        match queue.items.iter().find(|download| download.id == id) {
            Some(download) if download.folder.is_none() => self.0.store.keep(download, extras),
            _ => Ok(()),
        }
    }

    /// El póster guardado con la película, si lo hay. Toca el disco.
    pub fn poster(&self, id: i64) -> Option<Vec<u8>> {
        let download = download_of(&lock(&self.0.queue), id).ok()?;
        self.0.store.extras(&download).poster
    }

    /// Atiende la cola en un hilo propio, si no lo hay ya.
    fn work(&self, mut queue: MutexGuard<'_, Queue>) -> Result<(), DownloadError> {
        let waiting = |download: &Download| download.state == DownloadState::Waiting;
        if queue.working || !queue.items.iter().any(waiting) {
            return Ok(());
        }
        let inner = self.0.clone();
        std::thread::Builder::new()
            .name("vttvbox-downloads".into())
            .spawn(move || while inner.next() {})
            .map_err(|error| DownloadError::Storage(error.to_string()))?;
        queue.working = true;
        Ok(())
    }
}

fn download_of(queue: &Queue, id: i64) -> Result<Download, DownloadError> {
    (queue.items.iter())
        .find(|download| download.id == id)
        .cloned()
        .ok_or_else(|| DownloadError::Storage("ya no está en la lista".into()))
}

impl Queue {
    /// Pide parar la que está en curso, si es esa.
    fn halt(&self, id: i64) -> bool {
        let running = self.running.as_ref().filter(|(of, _)| *of == id);
        if let Some((_, progress)) = running {
            progress.stop();
        }
        running.is_some()
    }
}

impl Inner {
    /// Comprueba una admisión con los bytes aún comprometidos en el mismo volumen.
    fn admission_room(&self, folder: Option<&Path>, incoming: u64) -> Result<(), DownloadError> {
        let pending = {
            let queue = lock(&self.queue);
            queue
                .items
                .iter()
                .filter(|of| !matches!(of.state, DownloadState::Done | DownloadState::Removing))
                .map(|of| {
                    let running = queue.running.as_ref().filter(|(id, _)| *id == of.id);
                    let (size, received) = running
                        .map_or((of.size, of.received), |(_, progress)| {
                            (progress.size().or(of.size), progress.received())
                        });
                    (
                        of.folder.clone(),
                        size.unwrap_or(0).saturating_sub(received),
                    )
                })
                .collect::<Vec<_>>()
        };
        let needed = pending
            .into_iter()
            .filter(|(other, _)| self.store.same_volume(folder, other.as_deref()))
            .fold(incoming, |total, (_, left)| total.saturating_add(left));
        self.room(folder, Some(needed), 0)
    }

    /// Si cabe lo que falta dejando la reserva libre. Sin saber el tamaño, basta la reserva.
    fn room(
        &self,
        folder: Option<&Path>,
        size: Option<u64>,
        received: u64,
    ) -> Result<(), DownloadError> {
        let left = size.unwrap_or(0).saturating_sub(received);
        let needed = left.saturating_add(DOWNLOAD_RESERVE);
        match self.store.free_space(folder) {
            Some(free) if free < needed => Err(DownloadError::NoSpace {
                missing: needed - free,
            }),
            _ => Ok(()),
        }
    }

    /// Descarga la siguiente en espera. `false` si no queda ninguna.
    fn next(self: &Arc<Self>) -> bool {
        let (download, progress) = {
            let mut queue = lock(&self.queue);
            let waiting = |download: &&mut Download| download.state == DownloadState::Waiting;
            let Some(download) = queue.items.iter_mut().find(waiting) else {
                queue.working = false;
                return false;
            };
            download.state = DownloadState::Active;
            let download = download.clone();
            let (store, id) = (self.store.clone(), download.id);
            let progress = Arc::new(Progress::new(
                download.received,
                download.size,
                move |received, size| {
                    // Es solo para enseñarlo tras un cierre: al reanudar se mira el archivo.
                    let _ = store.save(id, received, size);
                },
            ));
            queue.running = Some((id, progress.clone()));
            (download, progress)
        };
        let result = self.fetch(&download, &progress);
        progress.end(result.is_ok());
        let result = result.map_err(|error| {
            let full = || {
                let free = self.store.free_space(download.folder.as_deref());
                free.is_some_and(|free| free < DISK_FULL)
            };
            match error {
                DownloadError::Source(_) | DownloadError::Storage(_) if full() => {
                    DownloadError::DiskFull
                }
                error => error,
            }
        });
        self.settle(&download, &progress, result);
        true
    }

    fn fetch(&self, download: &Download, progress: &Progress) -> Result<(), DownloadError> {
        let source = self.store.source(download.id)?;
        let folder = download.folder.as_deref();
        self.room(folder, download.size, download.received)?;
        let to = self.store.partial(download)?;
        match source {
            StreamSource::Url(url) => self.links.download(&url, &to, progress),
            StreamSource::Torrent(file) => {
                let torrents = self.torrents.get().ok_or(DownloadError::EngineOff)?;
                torrents.download(&file, &to, progress)
            }
        }
    }

    /// Anota cómo acabó `download`, ya con su archivo suelto.
    fn settle(&self, download: &Download, progress: &Progress, result: Result<(), DownloadError>) {
        let mut queue = lock(&self.queue);
        queue.running = None;
        let id = download.id;
        let Some(item) = queue.get(id) else {
            return;
        };
        (item.received, item.size) = (progress.received(), progress.size().or(item.size));
        let state = if item.state == DownloadState::Removing {
            match self.store.discard(item) {
                Ok(()) => {
                    queue.items.retain(|download| download.id != id);
                    return;
                }
                Err(error) => DownloadState::Failed(error),
            }
        } else {
            match result.and_then(|()| self.store.finish(item)) {
                Ok((file, size)) => {
                    (item.file, item.size, item.received) = (file, Some(size), size);
                    DownloadState::Done
                }
                // La persona la paró, y quizá ya la reanudó.
                Err(_) if item.state != DownloadState::Active => item.state.clone(),
                Err(DownloadError::Stopped) => DownloadState::Paused(None),
                Err(
                    error @ (DownloadError::EngineOff
                    | DownloadError::DiskFull
                    | DownloadError::NoSpace { .. }),
                ) => DownloadState::Paused(Some(error)),
                Err(error) => DownloadState::Failed(error),
            }
        };
        item.state = state;
        if item.state != DownloadState::Done {
            // Sin guardarlo, tras cerrar solo se vería un porcentaje más viejo.
            let _ = self.store.save(id, item.received, item.size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::TitleKind;
    use std::sync::mpsc;

    const GB: u64 = 1_000_000_000;

    /// Un disco con sitio para 10 GB y lo que se pidió borrar.
    struct Disk {
        free: AtomicU64,
        next: AtomicU64,
        discarded: Mutex<Vec<i64>>,
        deleted: Mutex<Vec<i64>>,
        source_override: Mutex<Option<StreamSource>>,
        /// Lo que tarda en crear el archivo de «lenta»: avisa y espera a que la prueba siga.
        slow: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
    }

    impl DownloadStore for Disk {
        fn list(&self) -> Result<Vec<Download>, DownloadError> {
            Ok(Vec::new())
        }
        fn add(&self, new: &NewDownload) -> Result<Download, DownloadError> {
            if new.title.name == "falla" {
                return Err(DownloadError::Storage(String::new()));
            }
            if let Some((reached, go)) = self.slow.lock().unwrap().take() {
                reached.send(()).unwrap();
                go.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            Ok(Download {
                id: self.next.fetch_add(1, Ordering::SeqCst) as i64,
                imdb: new.imdb.clone(),
                title: new.title.clone(),
                episode: new.episode.clone(),
                detail: new.detail.clone(),
                year: new.year,
                size: new.size,
                received: 0,
                folder: new.folder.clone(),
                file: new.title.name.clone(),
                state: DownloadState::Paused(None),
            })
        }
        fn source(&self, id: i64) -> Result<StreamSource, DownloadError> {
            Ok(self
                .source_override
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| StreamSource::Url(id.to_string())))
        }
        fn partial(&self, download: &Download) -> Result<PathBuf, DownloadError> {
            Ok(PathBuf::from(&download.file))
        }
        fn save(&self, _: i64, _: u64, _: Option<u64>) -> Result<(), DownloadError> {
            Ok(())
        }
        fn finish(&self, download: &Download) -> Result<(String, u64), DownloadError> {
            Ok((format!("{}.mkv", download.file), GB))
        }
        fn discard(&self, download: &Download) -> Result<(), DownloadError> {
            self.discarded.lock().unwrap().push(download.id);
            Ok(())
        }
        fn delete(&self, download: &Download) -> Result<(), DownloadError> {
            self.deleted.lock().unwrap().push(download.id);
            Ok(())
        }
        fn file(&self, download: &Download) -> Option<PathBuf> {
            Some(PathBuf::from(&download.file))
        }
        fn open(&self, _: &Download) -> Result<Box<dyn MediaSource>, DownloadError> {
            Err(DownloadError::Storage("sin archivo".into()))
        }
        fn keep(&self, _: &Download, _: &Extras) -> Result<(), DownloadError> {
            Ok(())
        }
        fn extras(&self, _: &Download) -> Extras {
            Extras::default()
        }
        fn free_space(&self, _: Option<&Path>) -> Option<u64> {
            Some(self.free.load(Ordering::SeqCst))
        }

        fn same_volume(&self, _: Option<&Path>, _: Option<&Path>) -> bool {
            true
        }
    }

    /// Cada descarga avisa de que empezó y acaba con lo que diga la prueba, o si se le pide parar.
    struct Link {
        started: Mutex<mpsc::Sender<String>>,
        ends: Mutex<mpsc::Receiver<Result<(), DownloadError>>>,
    }

    impl LinkDownloader for Link {
        fn download(&self, url: &str, _: &Path, progress: &Progress) -> Result<(), DownloadError> {
            self.started.lock().unwrap().send(url.to_owned()).unwrap();
            let ends = self.ends.lock().unwrap();
            loop {
                if progress.stopped() {
                    return Err(DownloadError::Stopped);
                }
                if let Ok(end) = ends.recv_timeout(Duration::from_millis(5)) {
                    return end;
                }
            }
        }
    }

    struct Bench {
        queue: ManageDownloads,
        disk: Arc<Disk>,
        started: mpsc::Receiver<String>,
        end: mpsc::Sender<Result<(), DownloadError>>,
    }

    fn bench() -> Bench {
        let disk = Arc::new(Disk {
            free: AtomicU64::new(10 * GB),
            next: AtomicU64::new(0),
            discarded: Mutex::default(),
            deleted: Mutex::default(),
            source_override: Mutex::default(),
            slow: Mutex::default(),
        });
        let (started_tx, started) = mpsc::channel();
        let (end, ends) = mpsc::channel();
        let links = Link {
            started: Mutex::new(started_tx),
            ends: Mutex::new(ends),
        };
        Bench {
            queue: ManageDownloads::new(disk.clone(), Arc::new(links)).unwrap(),
            disk,
            started,
            end,
        }
    }

    fn film(n: u64) -> NewDownload {
        NewDownload {
            imdb: format!("tt{n}"),
            title: SavedTitle {
                kind: TitleKind::Movie,
                id: n,
                name: format!("Película {n}"),
                poster: None,
            },
            episode: None,
            detail: None,
            year: None,
            size: Some(GB),
            source: StreamSource::Url(String::new()),
            folder: None,
        }
    }

    impl Bench {
        fn starts(&self, id: &str) {
            let started = self.started.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(started, id);
        }

        fn states(&self) -> Vec<DownloadState> {
            let list = self.queue.list();
            list.into_iter().map(|of| of.download.state).collect()
        }

        fn until(&self, states: &[DownloadState]) {
            for _ in 0..1000 {
                if self.states() == states {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("se esperaba {states:?} y hay {:?}", self.states());
        }
    }

    /// Regresión: crear los archivos de muchos episodios paraba a quien leía la lista.
    #[test]
    fn the_list_can_be_read_while_files_are_created() {
        let t = bench();
        let (reached_tx, reached) = mpsc::channel();
        let (go, go_rx) = mpsc::channel();
        *t.disk.slow.lock().unwrap() = Some((reached_tx, go_rx));
        let queue = t.queue.clone();
        let adding = std::thread::spawn(move || queue.add_episodes(&[film(0), film(0), film(1)]));
        reached.recv_timeout(Duration::from_secs(5)).unwrap();
        let queue = t.queue.clone();
        let (read_tx, read) = mpsc::channel();
        std::thread::spawn(move || read_tx.send(queue.list().len()));
        assert_eq!(read.recv_timeout(Duration::from_secs(2)), Ok(0));
        go.send(()).unwrap();
        assert_eq!(adding.join().unwrap(), Ok(vec![Some(0), None, Some(1)]));
        t.starts("0");
        t.until(&[DownloadState::Active, DownloadState::Waiting]);
    }

    /// CA-141.6: una a la vez y en orden.
    #[test]
    fn downloads_run_one_at_a_time_in_order() {
        let t = bench();
        t.queue.add(&film(0)).unwrap();
        t.starts("0");
        t.queue.add(&film(1)).unwrap();
        t.until(&[DownloadState::Active, DownloadState::Waiting]);
        t.end.send(Ok(())).unwrap();
        t.starts("1");
        t.until(&[DownloadState::Done, DownloadState::Active]);
        assert_eq!(t.queue.list()[0].download.file, "Película 0.mkv");
        t.end.send(Err(DownloadError::NoAnswer)).unwrap();
        let failed = DownloadState::Failed(DownloadError::NoAnswer);
        t.until(&[DownloadState::Done, failed]);
        t.queue.resume(1).unwrap();
        t.starts("1");
    }

    /// CA-141.8 y CA-141.10: pausar conserva; cancelar borra solo la suya.
    #[test]
    fn pausing_keeps_the_data_and_cancelling_discards_only_that_one() {
        let t = bench();
        t.queue.add(&film(0)).unwrap();
        t.starts("0");
        t.queue.add(&film(1)).unwrap();
        t.queue.pause(0);
        t.starts("1");
        t.until(&[DownloadState::Paused(None), DownloadState::Active]);
        assert!(t.disk.discarded.lock().unwrap().is_empty());
        t.queue.cancel(1).unwrap();
        t.until(&[DownloadState::Paused(None)]);
        t.queue.resume(0).unwrap();
        t.starts("0");
        assert_eq!(*t.disk.discarded.lock().unwrap(), [1]);
    }

    /// CA-142.7 y CA-142.9: borrar solo vale para las terminadas, y nunca en una carpeta ajena.
    #[test]
    fn only_a_finished_film_of_the_app_loses_its_folder() {
        let t = bench();
        let theirs = NewDownload {
            folder: Some("Cine".into()),
            ..film(1)
        };
        t.queue.add(&film(0)).unwrap();
        t.starts("0");
        t.queue.delete(0).unwrap();
        assert!(t.disk.deleted.lock().unwrap().is_empty());
        t.queue.add(&theirs).unwrap();
        t.end.send(Ok(())).unwrap();
        t.starts("1");
        t.end.send(Ok(())).unwrap();
        t.until(&[DownloadState::Done, DownloadState::Done]);
        t.queue.delete(0).unwrap();
        t.queue.delete(1).unwrap();
        assert_eq!(*t.disk.deleted.lock().unwrap(), [0]);
        assert_eq!(*t.disk.discarded.lock().unwrap(), [1]);
        assert!(t.states().is_empty());
    }

    fn episode(n: u16) -> NewDownload {
        NewDownload {
            episode: Some(DownloadedEpisode {
                season: 1,
                number: n,
                name: String::new(),
            }),
            ..film(0)
        }
    }

    /// CA-138.2, CA-138.3 y CA-138.7: se añaden todos o ninguno, sin repetir los que ya están.
    #[test]
    fn a_series_is_added_whole_or_not_at_all() {
        let t = bench();
        let nine: Vec<_> = (1..=9).map(episode).collect();
        assert_eq!(
            t.queue.add_episodes(&nine[..2]).unwrap(),
            [Some(0), Some(1)]
        );
        t.starts("0");
        let again = t.queue.add_episodes(&nine[..3]).unwrap();
        assert_eq!(again, [None, None, Some(2)]);
        // Tres en la cola y siete nuevos de 1 GB no caben en 10 GB dejando uno libre.
        let more: Vec<_> = (4..=10).map(episode).collect();
        let missing = GB;
        let refused = t.queue.add_episodes(&more);
        assert_eq!(refused, Err(DownloadError::NoSpace { missing }));
        assert_eq!(t.states().len(), 3);
    }

    /// CA-138.2: si falla el archivo de un episodio, los anteriores tampoco se quedan.
    #[test]
    fn a_series_that_fails_halfway_leaves_nothing() {
        let t = bench();
        t.queue.add(&film(7)).unwrap();
        let mut broken = episode(3);
        broken.title.name = "falla".into();
        let added = t.queue.add_episodes(&[episode(1), episode(2), broken]);
        assert!(matches!(added, Err(DownloadError::Storage(_))));
        assert_eq!(t.states().len(), 1);
        assert_eq!(*t.disk.discarded.lock().unwrap(), [1, 2]);
    }

    /// CA-138.5 y CA-138.6: parar o quitar la serie no deja empezar el episodio siguiente.
    #[test]
    fn a_series_stops_and_leaves_as_one() {
        let t = bench();
        t.queue.add_episodes(&[episode(1), episode(2)]).unwrap();
        t.queue.add(&film(7)).unwrap();
        t.starts("0");
        t.queue.pause_all(&[0, 1]);
        t.starts("2");
        t.queue.resume(0).unwrap();
        t.end.send(Ok(())).unwrap();
        t.starts("0");
        t.end.send(Ok(())).unwrap();
        let done = DownloadState::Done;
        t.until(&[done.clone(), DownloadState::Paused(None), done.clone()]);
        t.queue.remove_all(&[0, 1]).unwrap();
        t.until(&[done]);
        assert_eq!(*t.disk.deleted.lock().unwrap(), [0]);
        assert_eq!(*t.disk.discarded.lock().unwrap(), [1]);
    }

    /// Un archivo en memoria.
    struct Bytes(io::Cursor<Vec<u8>>);

    impl MediaSource for Bytes {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            io::Read::read(&mut self.0, buf)
        }
        fn seek(&mut self, offset: u64) -> io::Result<u64> {
            self.0.set_position(offset);
            Ok(offset)
        }
        fn size(&self) -> Option<u64> {
            None
        }
        fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
            Box::new(|| {})
        }
    }

    fn bytes(data: &[u8]) -> Box<Bytes> {
        Box::new(Bytes(io::Cursor::new(data.to_vec())))
    }

    /// CA-143.3 y CA-143.7: espera por lo que falta y, al completarse, lee del archivo.
    #[test]
    fn a_film_being_downloaded_waits_for_what_is_missing() {
        let progress = Arc::new(Progress::new(0, Some(6), |_, _| {}));
        progress.begin(3, Some(6));
        let mut film = Arriving {
            file: bytes(b"abcdef"),
            live: None,
            progress: progress.clone(),
            at: 0,
            cancelled: Arc::default(),
        };
        let mut buf = [0; 10];
        assert_eq!(film.read(&mut buf).unwrap(), 3);
        let later = std::thread::spawn(move || {
            std::thread::sleep(ARRIVAL * 2);
            progress.advance(5);
            std::thread::sleep(ARRIVAL * 2);
            progress.end(true);
        });
        let mut rest = Vec::new();
        while let read @ 1.. = film.read(&mut buf).unwrap() {
            rest.extend_from_slice(&buf[..read]);
        }
        assert_eq!(rest, b"def");
        later.join().unwrap();
    }

    /// Regresión: el índice de un MKV va al final, y esperarlo paraba el vídeo hasta tenerlo entero.
    #[test]
    fn the_tail_of_a_film_being_downloaded_is_not_waited_for() {
        let progress = Arc::new(Progress::new(0, Some(200), |_, _| {}));
        progress.begin(100, Some(200));
        let mut film = Arriving {
            file: bytes(&[7; 200]),
            live: None,
            progress: progress.clone(),
            at: 0,
            cancelled: Arc::default(),
        };
        film.seek(197).unwrap();
        assert_eq!(film.read(&mut [0; 4]).unwrap(), 0);
        film.seek(0).unwrap();
        assert_eq!(film.read(&mut [0; 4]).unwrap(), 4);
        // Al llegar a la cola leyendo en orden sí se espera.
        assert!(!index_ahead(197, 197, 200));
        progress.complete();
        film.seek(197).unwrap();
        assert_eq!(film.read(&mut [0; 4]).unwrap(), 3);
    }

    /// Una descarga que se detiene, o cerrar el reproductor, termina la espera.
    #[test]
    fn a_stopped_download_ends_the_wait() {
        let progress = Arc::new(Progress::new(0, Some(6), |_, _| {}));
        let mut film = Arriving {
            file: bytes(b""),
            live: None,
            progress: progress.clone(),
            at: 0,
            cancelled: Arc::default(),
        };
        progress.end(false);
        assert!(film.read(&mut [0; 4]).is_err());
        film.canceller()();
        let error = film.read(&mut [0; 4]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }

    /// CA-143.5: el índice de un MP4 puede ir detrás del vídeo.
    #[test]
    fn an_mp4_with_its_index_at_the_end_does_not_open_early() {
        let mp4 = |second: &[u8; 4]| {
            let mut data = b"\0\0\0\x10ftypisom\0\0\0\0\0\0\0\x20".to_vec();
            data.extend_from_slice(second);
            data.extend_from_slice(&[0; 24]);
            data
        };
        let early = |data: &[u8], received| opens_early(bytes(data).as_mut(), received).unwrap();
        assert!(early(&mp4(b"moov"), 48));
        assert!(!early(&mp4(b"mdat"), 48));
        assert!(!early(&mp4(b"moov"), 20));
        assert!(early(b"\x1a\x45\xdf\xa3 matroska y mas", 16));
    }

    #[test]
    fn a_paused_torrent_remains_paused_when_resume_requires_consent() {
        let t = bench();
        *t.disk.source_override.lock().unwrap() =
            Some(StreamSource::Torrent(domain::TorrentFile {
                info_hash: "0".repeat(40),
                file_index: Some(0),
                trackers: Vec::new(),
            }));
        let id = t.queue.add(&film(0)).unwrap();
        let expected = [DownloadState::Paused(Some(DownloadError::EngineOff))];
        t.until(&expected);
        assert_eq!(
            t.queue.resume_with_consent(id),
            Err(DownloadError::EngineOff)
        );
        assert_eq!(t.states(), expected);
    }

    #[test]
    fn a_second_order_accounts_for_unwritten_bytes_on_the_same_volume() {
        let t = bench();
        let mut first = film(0);
        first.size = Some(6 * GB);
        first.folder = Some("primera".into());
        let id = t.queue.add(&first).unwrap();
        t.starts("0");

        let mut second = episode(1);
        second.size = Some(4 * GB);
        second.folder = Some("segunda".into());
        let missing = DownloadError::NoSpace { missing: GB };
        assert_eq!(t.queue.add(&second), Err(missing.clone()));
        assert_eq!(t.queue.add_episodes(&[second]), Err(missing));
        t.queue.pause(id);
    }

    /// CA-141.4: sin sitio no empieza, y si el disco se llena se pausa.
    #[test]
    fn a_film_that_does_not_fit_is_refused_and_a_full_disk_pauses() {
        let t = bench();
        let big = NewDownload {
            size: Some(12 * GB),
            ..film(0)
        };
        let missing = 3 * GB;
        assert_eq!(t.queue.add(&big), Err(DownloadError::NoSpace { missing }));
        assert!(t.states().is_empty());
        t.queue.add(&film(0)).unwrap();
        assert_eq!(t.queue.add(&film(0)), Err(DownloadError::Duplicate));
        t.starts("0");
        t.disk.free.store(0, Ordering::SeqCst);
        let write = DownloadError::Storage("no se pudo escribir".into());
        t.end.send(Err(write)).unwrap();
        t.until(&[DownloadState::Paused(Some(DownloadError::DiskFull))]);
    }

    #[test]
    fn what_was_already_on_disk_does_not_count_as_speed() {
        let progress = Progress::new(0, None, |_, _| {});
        progress.check();
        progress.begin(500, Some(1000));
        let start = lock(&progress.pace).since;
        progress.advance_at(700, start + Duration::from_secs(2));
        assert_eq!(lock(&progress.pace).speed, 100);
        assert_eq!((progress.received(), progress.size()), (700, Some(1000)));
    }
}
