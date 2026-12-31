//! Comprobación del idioma de las fuentes por torrent de la lista abierta (HU-65, AD-106) y prueba
//! de la conexión de las primeras (HU-122, AD-164).

use super::MovieView;
use crate::player::view::PlayerView;
use crate::screens::library::{Languages, TestCount, TestSources};
use crate::screens::sources::{self, Candidate, Order, StreamsState};
use crate::torrent_panel::{Engine, category};
use application::{
    HiddenGroups, SourceLanguages, SourceProbe, SourceTab, TorrentError, Torrents, Track,
    TrackInfo, Tracks, source_codes,
};
use domain::{Language, Stream, StreamSource, TorrentFile};
use futures::channel::oneshot;
use gpui::{App, ClickEvent, Context, Entity, Task};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Comprobaciones y pruebas a la vez; las demás esperan turno aquí, porque en el motor la espera les
/// gastaría el plazo.
const AT_ONCE: usize = 5;
/// Cuántas se comprueban solas al abrir las fuentes (CA-166.1).
const AUTOMATIC: usize = 20;
/// Con cuántos torrents se intenta como mucho, si no se piden más (CA-158.1).
const ATTEMPTS: usize = 40;
/// Cuántos enlaces directos se comprueban siempre (CA-152.1).
const DIRECT: usize = 20;

/// Un archivo de un torrent: lo que se comprueba y se recuerda.
pub(crate) type FileKey = (String, Option<u32>);

/// Comprobación del idioma de una fuente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Check {
    /// En curso.
    Checking,
    /// Terminada, con los idiomas encontrados.
    Known(SourceLanguages),
    /// No se pudo leer el archivo.
    Failed,
}

/// Con qué se reconoce una fuente probada: varios addons pueden dar la misma.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum LinkKey {
    /// Un archivo de un torrent.
    File(FileKey),
    /// Una dirección directa.
    Url(String),
}

impl From<&StreamSource> for LinkKey {
    fn from(source: &StreamSource) -> Self {
        match source {
            StreamSource::Torrent(file) => Self::File(key_of(file)),
            StreamSource::Url(url) => Self::Url(url.clone()),
        }
    }
}

/// Prueba de la conexión de una fuente (HU-122).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Link {
    /// En curso o esperando turno. Con `again` ya había fallado, y no se mueve hasta que responda.
    Testing {
        /// Es un reintento.
        again: bool,
    },
    /// Entregó sus primeros datos en este tiempo.
    Alive(Duration),
    /// No entregó nada.
    Silent,
}

impl Link {
    /// Si va en el grupo de las que no respondieron.
    pub(crate) const fn failed(self) -> bool {
        matches!(self, Self::Silent | Self::Testing { again: true })
    }

    /// En qué queda si se cancela su prueba.
    const fn cancelled(self) -> Option<Self> {
        match self {
            Self::Testing { again: false } => None,
            Self::Testing { again: true } => Some(Self::Silent),
            done => Some(done),
        }
    }
}

/// En qué quedó la prueba de una fuente.
enum Tested {
    /// Respondió: cuánto tardó, qué es y, si se pidieron y se leyeron, sus idiomas.
    Alive(Duration, SourceProbe, Option<SourceLanguages>),
    Silent,
    /// No se pudo probar por algo que no es de la fuente.
    Untested,
}

/// Una comprobación en su propio hilo. Al soltarla se cancela y su resultado no llega.
struct Job {
    cancelled: Arc<AtomicBool>,
    _task: Task<()>,
}

impl Job {
    /// Hace `work` en un hilo y entrega su resultado a `done`, o `None` si el hilo no se pudo crear.
    fn start<T: Send + 'static>(
        work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
        done: impl FnOnce(&mut MovieView, Option<T>, &mut Context<MovieView>) + 'static,
        cx: &mut Context<MovieView>,
    ) -> Self {
        let none = |_: &mut MovieView, (): (), _: &mut Context<MovieView>| {};
        Self::start_in_two(move |flag, _| work(flag), none, done, cx)
    }

    /// Como `start`, y `work` puede adelantar algo, que llega a `early` antes que el resultado.
    fn start_in_two<E: Send + 'static, T: Send + 'static>(
        work: impl FnOnce(&AtomicBool, oneshot::Sender<E>) -> T + Send + 'static,
        early: impl FnOnce(&mut MovieView, E, &mut Context<MovieView>) + 'static,
        done: impl FnOnce(&mut MovieView, Option<T>, &mut Context<MovieView>) + 'static,
        cx: &mut Context<MovieView>,
    ) -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (send, receive) = oneshot::channel();
        let (first, first_received) = oneshot::channel();
        let flag = cancelled.clone();
        // Hilo propio: puede bloquear decenas de segundos y no debe quitar sitio a imágenes y fichas.
        // Si no se puede crear, `send` se suelta.
        let spawned = std::thread::Builder::new()
            .name("source-check".into())
            .spawn(move || {
                send.send(work(&flag, first)).ok();
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "no se pudo comprobar una fuente");
        }
        let task = cx.spawn(async move |this, cx| {
            if let Ok(value) = first_received.await {
                this.update(cx, |view, cx| early(view, value, cx)).ok();
            }
            let result = receive.await.ok();
            this.update(cx, |view, cx| done(view, result, cx)).ok();
        });
        Self {
            cancelled,
            _task: task,
        }
    }
}

/// Prueba un torrent. Lo que falla en este equipo no cuenta contra la fuente.
fn test_torrent(
    torrents: &Torrents,
    file: &TorrentFile,
    languages: bool,
    flag: &AtomicBool,
) -> Tested {
    match torrents.answers(file, languages, flag) {
        Ok((after, size, found)) => {
            let probe = SourceProbe {
                size: Some(size),
                hls: false,
            };
            Tested::Alive(after, probe, found)
        }
        Err(TorrentError::Off | TorrentError::Start(_) | TorrentError::NoSpace) => Tested::Untested,
        Err(error) => {
            // El texto del motor puede traer nombres o direcciones: solo la categoría.
            tracing::warn!(category = category(&error), "una fuente no respondió");
            Tested::Silent
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

/// Comprobaciones de las fuentes de la ficha.
#[derive(Default)]
pub(crate) struct Checks {
    /// Estado de cada fuente. De un enlace directo solo se guarda lo que se supo (CA-165.4).
    pub(crate) states: HashMap<LinkKey, Check>,
    queue: VecDeque<TorrentFile>,
    running: HashMap<FileKey, Job>,
    /// Las que se comprueban solas, elegidas una vez por apertura del panel.
    automatic: Option<Vec<TorrentFile>>,
    /// Cuándo llegó el resultado que quitó el botón de una fila.
    settled: HashMap<FileKey, Instant>,
    /// Pruebas de conexión.
    pub(crate) links: HashMap<LinkKey, Link>,
    /// Las que no respondieron y ya no están en `links`: la lista se abre, se cierra y se recarga
    /// sin olvidarlas. Solo sale de aquí la que responde (AD-254).
    dead: HashSet<LinkKey>,
    /// Tamaño y formato de las que respondieron (AD-195).
    pub(crate) probes: HashMap<LinkKey, SourceProbe>,
    link_queue: VecDeque<StreamSource>,
    link_running: HashMap<LinkKey, Job>,
    /// Las que se prueban solas.
    plan: Option<Plan>,
}

/// De qué depende qué se prueba: idiomas, calidades y orden (CA-158.5).
/// Con ellos, los grupos ocultos y el orden de idiomas del perfil.
type PlanKey = (SourceTab, Vec<u16>, Order, HiddenGroups, Vec<Language>);

/// Las fuentes que se prueban solas, elegidas para una lista (AD-211).
struct Plan {
    key: PlanKey,
    /// En el orden en que se prueban, sin repetir.
    sources: Vec<(LinkKey, StreamSource)>,
    /// El nivel de cada una y si no declara 0 semillas.
    levels: HashMap<LinkKey, ((usize, usize), bool)>,
    /// Las que ya se habían probado con otra lista: no gastan intentos.
    before: HashSet<LinkKey>,
    /// Las que este equipo no pudo probar: no se insiste.
    skipped: HashSet<LinkKey>,
    /// Cuántas deben responder. Al descargar, sin contar las HLS (CA-140.6).
    wanted: usize,
    /// Con cuántos torrents se intenta como mucho.
    attempts: usize,
    download: bool,
    /// Los torrents se pueden probar.
    torrents: bool,
}

impl Plan {
    fn new(
        key: PlanKey,
        candidates: Vec<Candidate>,
        tested: impl Iterator<Item = LinkKey>,
    ) -> Self {
        let mut plan = Self {
            key,
            sources: Vec::new(),
            levels: HashMap::new(),
            before: tested.collect(),
            skipped: HashSet::new(),
            wanted: 0,
            attempts: ATTEMPTS,
            download: false,
            torrents: false,
        };
        plan.choose(candidates, |_| false);
        plan
    }

    /// Cambia la lista por `candidates`. De las que ya no están siguen las `spent`, que cuentan
    /// como respuestas e intentos.
    fn choose(&mut self, candidates: Vec<Candidate>, spent: impl Fn(&LinkKey) -> bool) {
        self.levels.clear();
        let mut seen = HashSet::new();
        let mut sources = Vec::new();
        for Candidate {
            source,
            level,
            seeded,
        } in candidates
        {
            let key = LinkKey::from(&source);
            if seen.insert(key.clone()) {
                self.levels.insert(key.clone(), (level, seeded));
                sources.push((key, source));
            }
        }
        let old = std::mem::take(&mut self.sources);
        sources.extend((old.into_iter()).filter(|(key, _)| spent(key) && !seen.contains(key)));
        self.sources = sources;
    }
}

impl Checks {
    /// Con un plan que busca una respuesta y puede probar torrents.
    #[cfg(test)]
    pub(crate) fn for_test(sources: Vec<StreamSource>) -> Self {
        let candidates = (sources.into_iter())
            .map(|source| Candidate {
                source,
                level: (0, 0),
                seeded: true,
            })
            .collect();
        let mut plan = Plan::new(
            (
                SourceTab::All,
                Vec::new(),
                Order::Default,
                HiddenGroups::default(),
                Vec::new(),
            ),
            candidates,
            std::iter::empty(),
        );
        plan.wanted = 1;
        plan.torrents = true;
        Self {
            plan: Some(plan),
            ..Self::default()
        }
    }

    /// Lo que sigue valiendo al volver a abrir la misma lista: las que respondieron y lo que se
    /// supo de ellas (AD-226).
    pub(super) fn known_good(mut self) -> Self {
        let failed = self.links.iter().filter(|(_, link)| link.failed());
        self.dead.extend(failed.map(|(key, _)| key.clone()));
        // Con las pistas a medio leer se vuelve a probar entera, como en `cancel_links`.
        let states = &self.states;
        self.links.retain(|key, link| {
            matches!(link, Link::Alive(_))
                && !(matches!(key, LinkKey::Url(_)) && states.get(key) == Some(&Check::Checking))
        });
        self.states
            .retain(|_, check| matches!(check, Check::Known(_)));
        Self {
            links: self.links,
            states: self.states,
            probes: self.probes,
            dead: self.dead,
            ..Self::default()
        }
    }

    /// Para una lista pedida de nuevo: nada de la anterior salvo las que no respondieron.
    pub(super) fn restarted(self) -> Self {
        Self {
            dead: self.known_good().dead,
            ..Self::default()
        }
    }

    fn cancel(&mut self) {
        self.cancel_torrents();
        self.cancel_links(|_| true);
    }

    /// Lo que depende del motor de torrents.
    fn cancel_torrents(&mut self) {
        self.queue.clear();
        self.running.clear();
        // Con el motor otra vez encendido se vuelven a intentar; hasta entonces no faltan.
        if let Some(plan) = &mut self.plan {
            plan.torrents = false;
            plan.skipped.clear();
        }
        self.states
            .retain(|key, check| matches!(key, LinkKey::Url(_)) || *check != Check::Checking);
        self.cancel_links(|key| matches!(key, LinkKey::File(_)));
    }

    /// Lo que falta del plan: los enlaces directos y los torrents que se pueden probar, cuántos
    /// torrents más caben y cuántos a la vez.
    fn left(&self) -> (Vec<&StreamSource>, Vec<&StreamSource>, usize, usize) {
        let Some(plan) = &self.plan else {
            return Default::default();
        };
        let direct = |key: &LinkKey| matches!(key, LinkKey::Url(_));
        let fresh = |key: &LinkKey| !self.links.contains_key(key) && !plan.skipped.contains(key);
        let alive = self.alive(plan);
        let (mut testing, mut tried, mut failed, mut links) = (0, 0, false, 0);
        for (key, _) in &plan.sources {
            let link = self.links.get(key);
            let spent = link.is_some() || plan.skipped.contains(key);
            let spent = usize::from(spent && !plan.before.contains(key));
            if direct(key) {
                links += spent;
            } else {
                testing += usize::from(matches!(link, Some(Link::Testing { .. })));
                tried += spent;
                failed |= link.is_some_and(|link| link.failed());
            }
        }
        let urls = (plan.sources.iter())
            .filter(|(key, _)| direct(key))
            .take(DIRECT)
            .filter(|(key, _)| fresh(key))
            // Si la lista cambió al conocerse un idioma, no se prueban más de la cuenta.
            .take(DIRECT.saturating_sub(links))
            .map(|(_, source)| source)
            .collect();
        let missing = plan.wanted.saturating_sub(alive);
        // Si alguna falló se prueban de más, para no esperar a las muertas de una en una.
        let at_once = if failed {
            AT_ONCE
        } else {
            AT_ONCE.min(missing)
        };
        let attempts = match missing {
            0 => 0,
            _ => plan.attempts.saturating_sub(tried),
        };
        let torrents = (plan.sources.iter())
            .filter(|(key, _)| plan.torrents && !direct(key) && fresh(key))
            .map(|(_, source)| source)
            .collect();
        (urls, torrents, attempts, at_once.saturating_sub(testing))
    }

    /// Las que toca probar ya para que respondan las pedidas (CA-158.1). Los enlaces directos no
    /// gastan intentos (CA-158.2).
    pub(super) fn next(&self) -> Vec<StreamSource> {
        let (urls, torrents, attempts, room) = self.left();
        // Un torrent no espera turno: al quedar sitio puede que ya no haga falta (CA-158.1).
        let testing = |link: &&Link| matches!(link, Link::Testing { .. });
        let busy = self.links.values().filter(testing).count() + urls.len();
        let room = room.min(AT_ONCE.saturating_sub(busy));
        let torrents = torrents.into_iter().take(attempts.min(room));
        urls.into_iter().chain(torrents).cloned().collect()
    }

    /// Cuántas quedan por probar como mucho, contando las que están en curso.
    pub(crate) fn pending(&self) -> usize {
        let testing = |link: &&Link| matches!(link, Link::Testing { .. });
        let (urls, torrents, attempts, _) = self.left();
        self.links.values().filter(testing).count() + urls.len() + torrents.len().min(attempts)
    }

    /// Las siguientes en probarse, tantas como respuestas falten (CA-158.8).
    pub(crate) fn upcoming(&self) -> HashSet<LinkKey> {
        let (urls, torrents, attempts, _) = self.left();
        let testing = |link: &&Link| matches!(link, Link::Testing { .. });
        let testing = self.links.values().filter(testing).count();
        let missing = self.answers().map_or(0, |(of, wanted)| wanted - of);
        let missing = missing.saturating_sub(testing);
        let torrents = torrents.into_iter().take(attempts.min(missing));
        (urls.into_iter().chain(torrents))
            .map(LinkKey::from)
            .collect()
    }

    /// Cuántas de las pedidas respondieron ya, y cuántas se piden (CA-158.9). Sin probar
    /// torrents no se busca un número.
    pub(crate) fn answers(&self) -> Option<(usize, usize)> {
        let plan = self.plan.as_ref().filter(|plan| plan.torrents)?;
        Some((self.alive(plan).min(plan.wanted), plan.wanted))
    }

    /// Las de la lista que respondieron; al descargar, sin las HLS. Mientras quede por probar un
    /// torrent de un nivel, las de los siguientes no cuentan (CA-167.2 y CA-168.3).
    fn alive(&self, plan: &Plan) -> usize {
        let unresolved = |key: &LinkKey| match self.links.get(key) {
            None => !plan.skipped.contains(key),
            Some(link) => matches!(link, Link::Testing { .. }),
        };
        let first_left = (plan.levels.iter())
            .filter(|(key, (_, seeded))| {
                plan.torrents && *seeded && matches!(key, LinkKey::File(_)) && unresolved(key)
            })
            .map(|(_, (level, _))| *level)
            .min();
        let counts = |key: &LinkKey| {
            first_left.is_none_or(|left| {
                plan.levels
                    .get(key)
                    .is_some_and(|(level, _)| *level <= left)
            })
        };
        (plan.sources.iter())
            .filter(|(key, _)| counts(key))
            .filter(|(key, _)| {
                let hls = plan.download && self.probes.get(key).is_some_and(|probe| probe.hls);
                matches!(self.links.get(key), Some(Link::Alive(_))) && !hls
            })
            .count()
    }

    fn cancel_links(&mut self, which: impl Fn(&LinkKey) -> bool) {
        self.link_queue.retain(|source| !which(&source.into()));
        self.link_running.retain(|key, _| !which(key));
        self.links.retain(|key, link| {
            if which(key) {
                // Con las pistas a medio leer se vuelve a probar entera.
                if matches!(key, LinkKey::Url(_)) && self.states.get(key) == Some(&Check::Checking)
                {
                    self.states.remove(key);
                    return false;
                }
                let Some(left) = link.cancelled() else {
                    return false;
                };
                *link = left;
            }
            true
        });
    }

    /// Comprobaciones y pruebas en curso.
    pub(crate) fn busy(&self) -> usize {
        self.running.len() + self.link_running.len()
    }

    /// Entregó datos por otra vía: ya no cuenta como que no responde.
    fn answered(&mut self, key: &LinkKey) {
        self.dead.remove(key);
        if self.links.get(key) == Some(&Link::Silent) {
            self.links.remove(key);
        }
    }

    /// Prueba de la conexión de una fuente, si se hizo o está en curso.
    pub(crate) fn link(&self, stream: &Stream) -> Option<Link> {
        self.link_of(&(&stream.source).into())
    }

    fn link_of(&self, key: &LinkKey) -> Option<Link> {
        let dead = || self.dead.contains(key).then_some(Link::Silent);
        self.links.get(key).copied().or_else(dead)
    }

    /// Un clic de ratón sobre una fila que acaba de perder su botón pudo apuntarse a él.
    pub(crate) fn just_settled(&self, stream: &Stream, event: &ClickEvent, now: Instant) -> bool {
        matches!(event, ClickEvent::Mouse(_))
            && file_key(stream)
                .and_then(|key| self.settled.get(&key))
                .is_some_and(|&at| now.duration_since(at) < sources::CLICK_GRACE)
    }
}

fn key_of(file: &TorrentFile) -> FileKey {
    (file.info_hash.clone(), file.file_index)
}

/// Clave del archivo de una fuente de torrent; `None` si es directa.
pub(crate) fn file_key(stream: &Stream) -> Option<FileKey> {
    match &stream.source {
        StreamSource::Torrent(file) => Some(key_of(file)),
        StreamSource::Url(_) => None,
    }
}

/// Comprobación de una fuente, si se hizo o está en curso.
pub(crate) fn state<'a>(states: &'a HashMap<LinkKey, Check>, stream: &Stream) -> Option<&'a Check> {
    states.get(&(&stream.source).into())
}

/// Los idiomas de audio ya comprobados de `stream`.
pub(crate) fn known(states: &HashMap<LinkKey, Check>, stream: &Stream) -> Option<Vec<Language>> {
    match state(states, stream)? {
        Check::Known(found) => Some(found.audio.clone()),
        Check::Checking | Check::Failed => None,
    }
}

impl MovieView {
    pub(super) fn torrents_on(&self, cx: &App) -> Option<Torrents> {
        let panel = self.torrents.read(cx);
        (*panel.engine() == Engine::On)
            .then(|| panel.torrents())
            .flatten()
    }

    /// Trae lo ya comprobado de `streams` antes de pintarlos, para que no cambien después.
    pub(super) fn recall(&mut self, streams: &[Stream], cx: &App) {
        let Some(torrents) = self.torrents.read(cx).torrents() else {
            return;
        };
        let files: Vec<_> = streams
            .iter()
            .filter_map(|stream| match &stream.source {
                StreamSource::Torrent(file) => Some(file.clone()),
                StreamSource::Url(_) => None,
            })
            .collect();
        if files.is_empty() {
            return;
        }
        self.streams.forget();
        match torrents.known_languages(&files) {
            Ok(known) => {
                for (file, found) in files.iter().zip(known) {
                    if let Some(found) = found {
                        self.checks
                            .states
                            .entry(LinkKey::File(key_of(file)))
                            .or_insert(Check::Known(found));
                    }
                }
            }
            Err(error) => tracing::warn!(%error, "no se pudo leer lo ya comprobado"),
        }
    }

    /// Prueba fuentes de la lista, tal como la dejan los filtros, hasta que respondan las pedidas,
    /// desde el primer addon que responde (HU-158). Se llama también con cada respuesta y cada
    /// resultado. Las de torrent, solo con el motor encendido. Para descargar se prueban aunque
    /// el ajuste esté apagado (CA-160.5).
    pub(super) fn auto_test(&mut self, cx: &mut Context<Self>) {
        if !self.wants_sources() || self.filtering.is_some() {
            return;
        }
        let table = self.table_key(cx);
        let download = self.download.is_some();
        let StreamsState::Ready(found) = &mut self.streams else {
            return;
        };
        let wanted = TestCount::get(cx) as usize;
        let key = (
            table.tab.clone(),
            table.qualities.clone(),
            table.order,
            table.hidden,
            table.priority.clone(),
        );
        let candidates = found.candidates(&table, &self.checks);
        if let Some(plan) = self.checks.plan.as_mut().filter(|plan| plan.key == key) {
            // Al conocerse un idioma, una fuente puede entrar en la lista o salir (CA-168.6).
            let skipped = plan.skipped.clone();
            plan.choose(candidates, |key| {
                self.checks.links.contains_key(key) || skipped.contains(key)
            });
        } else {
            // Las que esperaban turno eran de la lista anterior.
            let running: Vec<_> = self.checks.link_running.keys().cloned().collect();
            self.checks.cancel_links(|key| !running.contains(key));
            self.streams.forget();
            let tested = self.checks.links.keys().cloned();
            let mut plan = Plan::new(key, candidates, tested);
            plan.download = download;
            self.checks.plan = Some(plan);
        }
        let torrents = self.torrents_on(cx).is_some() && (download || TestSources::on(cx));
        if let Some(plan) = &mut self.checks.plan {
            plan.torrents = torrents;
            plan.wanted = wanted;
            plan.attempts = ATTEMPTS.max(wanted);
        }
        // Cada vuelta deja sus fuentes probándose u omitidas, así que termina.
        loop {
            let next = self.checks.next();
            if next.is_empty() {
                break;
            }
            for source in next {
                self.test(source, cx);
            }
        }
    }

    /// Prueba la conexión de una fuente. No hace nada si ya se está probando o si es un torrent
    /// con el motor apagado.
    pub(crate) fn test(&mut self, source: StreamSource, cx: &mut Context<Self>) {
        let possible = match &source {
            StreamSource::Torrent(_) => self.torrents_on(cx).is_some(),
            StreamSource::Url(_) => self.service.is_ok(),
        };
        let key = LinkKey::from(&source);
        if !possible && let Some(plan) = &mut self.checks.plan {
            plan.skipped.insert(key.clone());
        }
        let before = self.checks.links.get(&key);
        if !possible || matches!(before, Some(Link::Testing { .. })) {
            return;
        }
        let again = self.checks.link_of(&key) == Some(Link::Silent);
        self.checks.links.insert(key, Link::Testing { again });
        self.streams.forget();
        self.checks.link_queue.push_back(source);
        self.pump(cx);
        cx.notify();
    }

    /// Lanza las pruebas que caben. Van antes que los idiomas, porque ya los averiguan.
    fn pump_links(&mut self, cx: &mut Context<Self>) {
        while self.checks.busy() < AT_ONCE {
            let Some(source) = self.checks.link_queue.pop_front() else {
                break;
            };
            let key = LinkKey::from(&source);
            let (torrents, service) = (self.torrents_on(cx), self.service.clone().ok());
            let stream = match &self.streams {
                StreamsState::Ready(found) => {
                    (found.report.streams()).find(|stream| stream.source == source)
                }
                _ => None,
            };
            let declared = stream.and_then(Stream::size);
            // Si ya se sabe su idioma, no hace falta leer las pistas. Las de un enlace directo
            // cuestan peticiones aparte: solo si el texto no lo dice (CA-165.1).
            let languages = Languages::on(cx)
                && !matches!(self.checks.states.get(&key), Some(Check::Known(_)))
                && (matches!(key, LinkKey::File(_)) || stream.is_some_and(sources::unclear));
            let work = move |flag: &AtomicBool, early: oneshot::Sender<(Duration, SourceProbe)>| {
                match (&source, torrents, service) {
                    (StreamSource::Torrent(file), Some(torrents), _) => {
                        test_torrent(&torrents, file, languages, flag)
                    }
                    (StreamSource::Url(url), _, Some(service)) => {
                        match service.open(url, declared) {
                            Ok((after, probe, tracks)) => {
                                // Ya responde: las pistas siguen con la misma respuesta (HU-183).
                                let found = languages.then(|| {
                                early.send((after, probe)).ok();
                                tracks(flag)
                                    .inspect_err(|error| {
                                        tracing::warn!(%error, "no se leyeron las pistas de una fuente directa");
                                    })
                                    .ok()
                            });
                                Tested::Alive(after, probe, found.flatten())
                            }
                            Err(error) => {
                                tracing::warn!(%error, "una fuente directa no respondió");
                                Tested::Silent
                            }
                        }
                    }
                    _ => Tested::Untested,
                }
            };
            let (first, done) = (key.clone(), key.clone());
            let job = Job::start_in_two(
                work,
                move |view, (after, probe), cx| view.answered_first(first, after, probe, cx),
                move |view, result, cx| {
                    view.tested(done, result.unwrap_or(Tested::Untested), languages, cx);
                },
                cx,
            );
            self.checks.link_running.insert(key, job);
        }
    }

    /// Un enlace directo ya entregó su principio y se siguen leyendo sus pistas (CA-183.1).
    fn answered_first(
        &mut self,
        key: LinkKey,
        after: Duration,
        probe: SourceProbe,
        cx: &mut Context<Self>,
    ) {
        self.checks.dead.remove(&key);
        self.checks.probes.insert(key.clone(), probe);
        self.checks.states.insert(key.clone(), Check::Checking);
        self.checks.links.insert(key, Link::Alive(after));
        self.streams.forget();
        self.auto_test(cx);
        self.pump(cx);
        cx.notify();
    }

    fn tested(&mut self, key: LinkKey, result: Tested, languages: bool, cx: &mut Context<Self>) {
        self.checks.link_running.remove(&key);
        let before = self.checks.links.remove(&key);
        let link = match result {
            Tested::Alive(after, probe, found) => {
                self.checks.dead.remove(&key);
                self.checks.probes.insert(key.clone(), probe);
                let check = found.map(Check::Known);
                match &key {
                    LinkKey::File(file) if languages => {
                        let now = cx.background_executor().now();
                        self.checks.settled.insert(file.clone(), now);
                        let check = check.unwrap_or(Check::Failed);
                        self.checks.states.insert(key.clone(), check);
                    }
                    // Unas pistas ilegibles dejan lo que dice el texto (CA-165.4).
                    _ => match check {
                        Some(check) => {
                            self.checks.states.insert(key.clone(), check);
                        }
                        None if matches!(key, LinkKey::Url(_)) => {
                            self.checks.states.remove(&key);
                        }
                        None => {}
                    },
                }
                Some(Link::Alive(after))
            }
            Tested::Silent => Some(Link::Silent),
            Tested::Untested => {
                if let Some(plan) = &mut self.checks.plan {
                    plan.skipped.insert(key.clone());
                }
                before.and_then(Link::cancelled)
            }
        };
        self.checks.links.extend(link.map(|link| (key, link)));
        self.streams.forget();
        // La propuesta de una descarga se elige con cada respuesta: antes de pintar pueden llegar
        // dos (CA-160.6).
        if self.download.is_some() {
            let table = self.table_key(cx);
            if let StreamsState::Ready(found) = &mut self.streams {
                found.table(table, &self.checks);
            }
        }
        self.auto_check(cx);
        self.pump(cx);
        cx.notify();
    }

    /// Las de más semillas que no dicen del todo su idioma, con todas las respuestas ya recibidas
    /// (CA-166.1, CA-166.2, CA-66.5). Sin motor, con lo del idioma apagado o sin la automática, ninguna.
    pub(super) fn auto_check(&mut self, cx: &mut Context<Self>) {
        self.auto_test(cx);
        // Para descargar, la prueba de conexión ya dice el idioma.
        if self.download.is_some() {
            return;
        }
        let StreamsState::Ready(found) = &self.streams else {
            return;
        };
        if !self.wants_sources() || !self.unanswered.is_empty() || !Languages::on(cx) {
            return;
        }
        // Mientras se prueban fuentes no se sabe a cuáles les tocará (CA-122.6).
        let testing = |link: &Link| matches!(link, Link::Testing { .. });
        if TestSources::on(cx) && self.checks.links.values().any(testing) {
            return;
        }
        if !self
            .torrents_on(cx)
            .is_some_and(|torrents| torrents.auto_check())
        {
            return;
        }
        let (states, links) = (&self.checks.states, &self.checks.links);
        let chosen = self.checks.automatic.get_or_insert_with(|| {
            let mut chosen: Vec<TorrentFile> = Vec::new();
            // En el orden de CA-17.10, no en el del idioma.
            for stream in found.report.streams() {
                if let StreamSource::Torrent(file) = &stream.source
                    && stream.seeders() != Some(0)
                    && sources::unclear(stream)
                    && !states.contains_key(&(&stream.source).into())
                    // Su prueba de conexión ya lo averigua (CA-122.6).
                    && !links.contains_key(&(&stream.source).into())
                    && !chosen.iter().any(|other| key_of(other) == key_of(file))
                    && chosen.len() < AUTOMATIC
                {
                    chosen.push(file.clone());
                }
            }
            chosen
        });
        // Al volver del reproductor, solo las que se cancelaron.
        for file in chosen.clone() {
            if !self
                .checks
                .states
                .contains_key(&LinkKey::File(key_of(&file)))
            {
                self.check(file, cx);
            }
        }
    }

    /// Comprueba el idioma de un archivo. No hace nada con el motor apagado o si ya se está
    /// comprobando.
    pub(crate) fn check(&mut self, file: TorrentFile, cx: &mut Context<Self>) {
        if self.torrents_on(cx).is_none() {
            return;
        }
        let key = LinkKey::File(key_of(&file));
        if self.checks.states.get(&key) == Some(&Check::Checking) {
            return;
        }
        self.checks.states.insert(key, Check::Checking);
        self.streams.forget();
        self.checks.queue.push_back(file);
        self.pump(cx);
        cx.notify();
    }

    fn pump(&mut self, cx: &mut Context<Self>) {
        self.pump_links(cx);
        let Some(torrents) = self.torrents_on(cx) else {
            return;
        };
        while self.checks.busy() < AT_ONCE {
            let Some(file) = self.checks.queue.pop_front() else {
                break;
            };
            let key = key_of(&file);
            let (torrents, done) = (torrents.clone(), key.clone());
            let job = Job::start(
                move |flag| torrents.check_languages(&file, flag),
                move |view, result, cx| {
                    let lost = || Err(TorrentError::Open("sin resultado".into()));
                    view.checked(done, result.unwrap_or_else(lost), cx);
                },
                cx,
            );
            self.checks.running.insert(key, job);
        }
    }

    fn checked(
        &mut self,
        key: FileKey,
        result: Result<SourceLanguages, TorrentError>,
        cx: &mut Context<Self>,
    ) {
        self.checks.running.remove(&key);
        let link = LinkKey::File(key.clone());
        self.streams.forget();
        match result {
            Ok(found) => {
                let now = cx.background_executor().now();
                self.checks.settled.insert(key, now);
                self.checks.answered(&link);
                self.checks.states.insert(link, Check::Known(found));
            }
            // Apagar el motor no es un fallo de la fuente.
            Err(TorrentError::Off) => {
                self.checks.states.remove(&link);
            }
            Err(error) => {
                // El texto del motor puede traer nombres o direcciones: solo la categoría.
                tracing::warn!(
                    category = category(&error),
                    "no se pudo comprobar una fuente"
                );
                self.checks.states.insert(link, Check::Failed);
            }
        }
        self.auto_test(cx);
        self.pump(cx);
        cx.notify();
    }

    pub(super) fn cancel_checks(&mut self) {
        self.checks.cancel();
        self.streams.forget();
    }

    /// Sin el motor siguen las pruebas de los enlaces directos (CA-122.7).
    pub(super) fn cancel_torrent_checks(&mut self, cx: &mut Context<Self>) {
        self.checks.cancel_torrents();
        self.streams.forget();
        self.pump(cx);
    }

    /// Recuerda también los idiomas de lo que se reproduce, a partir de sus pistas (CA-65.6,
    /// CA-62.1). Los subtítulos externos no son del video.
    pub(super) fn remember_tracks(
        &mut self,
        stream: &Stream,
        playback: &Entity<PlayerView>,
        cx: &App,
    ) {
        // Se está viendo: responde.
        self.checks.answered(&(&stream.source).into());
        self.streams.forget();
        let StreamSource::Torrent(file) = &stream.source else {
            return;
        };
        if !Languages::on(cx) {
            return;
        }
        let Some(torrents) = self.torrents.read(cx).torrents() else {
            return;
        };
        let of_video = |tracks: &[Track]| {
            tracks
                .iter()
                .filter(|track| !track.external)
                .map(|track| TrackInfo {
                    lang: track.lang.clone(),
                    title: track.title.clone(),
                    forced: track.forced,
                    hearing_impaired: track.hearing_impaired,
                    commentary: false,
                })
                .collect()
        };
        let info = &playback.read(cx).info;
        let tracks = Tracks {
            audio: of_video(&info.audio_tracks),
            subtitles: of_video(&info.subtitle_tracks),
        };
        if let Err(error) = torrents.remember_languages(file, &tracks) {
            tracing::warn!(%error, "no se pudo recordar el idioma de una fuente");
        }
        self.checks.states.insert(
            LinkKey::File(key_of(file)),
            Check::Known(SourceLanguages::from(&source_codes(&tracks))),
        );
        self.streams.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CA-152.1: si un enlace resulta ser de otro idioma, no entra otro en su lugar.
    #[test]
    fn a_link_that_leaves_the_list_does_not_let_one_more_in() {
        let link = |n| StreamSource::Url(format!("https://example.invalid/{n}"));
        let mut checks = Checks::for_test((0..=DIRECT).map(link).collect());
        let next = checks.next();
        assert_eq!(next.len(), DIRECT);
        for source in &next {
            let alive = Link::Alive(Duration::from_secs(1));
            checks.links.insert(source.into(), alive);
        }
        let left = (1..=DIRECT)
            .map(|n| Candidate {
                source: link(n),
                level: (0, 0),
                seeded: true,
            })
            .collect();
        let plan = checks.plan.as_mut().unwrap();
        plan.choose(left, |key| checks.links.contains_key(key));
        assert!(checks.next().is_empty());
    }
}
