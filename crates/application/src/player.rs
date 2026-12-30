//! Puerto del reproductor (HU-03, HU-18). Sin dependencias de interfaz ni de libmpv.

use domain::{AudioPreference, Language, Preferences, is_commentary, is_forced, is_sdh};
use std::time::Instant;

/// Error del reproductor, sin detalles del backend concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlayerError {
    /// El reproductor no se pudo iniciar. Lleva el motivo.
    #[error("el reproductor no está disponible: {0}")]
    Unavailable(String),
    /// Falta la biblioteca nativa del reproductor.
    #[error("no se encontró la biblioteca del reproductor")]
    MissingLibrary,
    /// La dirección no es `http` ni `https`. Lleva el motivo, sin la dirección completa.
    #[error("dirección no admitida: {0}")]
    UnsupportedUrl(String),
    /// El reproductor no aceptó la orden. Lleva el motivo.
    #[error("el reproductor rechazó la orden: {0}")]
    Rejected(String),
}

/// Fotograma listo para dibujar: píxeles BGRA opacos, `width * height * 4` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    /// Ancho en píxeles.
    pub width: u32,
    /// Alto en píxeles.
    pub height: u32,
    /// Píxeles por filas, cuatro bytes cada uno: azul, verde, rojo y alfa.
    pub bgra: Vec<u8>,
}

/// En qué punto está la reproducción.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PlaybackState {
    /// No hay ningún medio.
    #[default]
    Idle,
    /// Se está abriendo el medio.
    Loading,
    /// Se reproduce.
    Playing,
    /// En pausa.
    Paused,
    /// Llegó al final.
    Ended,
    /// No se pudo reproducir. Lleva el motivo.
    Failed(String),
}

/// Salida de audio en uso y su reloj, para comprobar que suena (CA-03.2 a CA-03.4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioInfo {
    /// Nombre del controlador de salida (por ejemplo `wasapi`).
    pub output: String,
    /// Posición del audio entregado a la salida, en segundos.
    pub clock_secs: Option<f64>,
}

/// Pista de audio o de subtítulos del medio en reproducción (HU-04, HU-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Identificador que se pasa a `select_audio` o `select_subtitle`.
    pub id: u32,
    /// Idioma que declara el medio (por ejemplo `spa`).
    pub lang: Option<String>,
    /// Título que declara el medio.
    pub title: Option<String>,
    /// Es la pista que suena o que se muestra ahora.
    pub selected: bool,
    /// Viene de un archivo aparte (subtítulo de un addon) y no del medio.
    pub external: bool,
    /// El medio marca el subtítulo como forzado.
    pub forced: bool,
    /// El medio marca el subtítulo como para personas sordas.
    pub hearing_impaired: bool,
    /// El medio marca la pista como para personas ciegas: en audio, una audiodescripción.
    pub visual_impaired: bool,
}

/// Título con que se añaden los subtítulos del servicio de respaldo, que dice su origen (AD-74).
pub const FALLBACK_ORIGIN: &str = "OpenSubtitles";

/// El subtítulo de `tracks` que mejor sirve a `language` (CA-60.3): primero el idioma, después
/// los completos antes que los de personas sordas, y después los del medio, los del addon y los
/// del respaldo, en el orden en que se añadieron. Nunca forzados ni comentarios.
pub fn preferred_subtitle(tracks: &[Track], language: Language) -> Option<u32> {
    matching_subtitle(tracks, language, 3)
}

fn matching_subtitle(tracks: &[Track], language: Language, limit: u8) -> Option<u32> {
    tracks
        .iter()
        .filter_map(|track| {
            let title = track.title.as_deref().unwrap_or_default();
            if track.forced || is_forced(title) || is_commentary(title) {
                return None;
            }
            let found = Language::of_track(track.lang.as_deref(), track.title.as_deref());
            let distance = language.distance(found.as_slice());
            let origin = match (track.external, title) {
                (false, _) => 0,
                (true, FALLBACK_ORIGIN) => 2,
                (true, _) => 1,
            };
            let sdh = track.hearing_impaired || is_sdh(title);
            (distance < limit).then_some((distance, sdh, origin, track.id))
        })
        .min()
        .map(|(.., id)| id)
}

/// Qué hacer con el audio al empezar un medio para que suene en el idioma del perfil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferredAudio {
    /// Ya suena la mejor pista.
    Playing,
    /// Hay que cambiar a esta pista con `Player::select_audio`.
    Switch(u32),
    /// Todas las pistas declaran idioma y ninguna sirve (CA-64.7).
    Unavailable,
    /// Ninguna sirve, pero alguna no declara idioma o aún no hay pistas.
    Unknown,
}

/// La pista de `tracks` que mejor sirve a `language` (CA-64.6). El reproductor la elige al abrir
/// el medio y la pantalla la usa una sola vez, al empezar, para avisar si falta: después manda lo
/// que elija la persona.
pub fn preferred_audio(tracks: &[Track], language: Language) -> PreferredAudio {
    matching_audio(tracks, language, 3)
}

fn matching_audio(tracks: &[Track], language: Language, limit: u8) -> PreferredAudio {
    let found = |track: &Track| Language::of_track(track.lang.as_deref(), track.title.as_deref());
    let distance = |track: &Track| language.distance(found(track).as_slice());
    // Unos comentarios no son la película, aunque estén en el idioma: solo valen si no hay más.
    // La audiodescripción puede venir solo en la bandera del archivo, sin decirlo el nombre.
    let commentary =
        |track: &Track| track.visual_impaired || track.title.as_deref().is_some_and(is_commentary);
    let best = tracks
        .iter()
        .min_by_key(|&track| (commentary(track), distance(track), !track.selected));
    match best {
        Some(track) if distance(track) < limit => {
            if track.selected {
                PreferredAudio::Playing
            } else {
                PreferredAudio::Switch(track.id)
            }
        }
        Some(_) if tracks.iter().all(|track| found(track).is_some()) => PreferredAudio::Unavailable,
        _ => PreferredAudio::Unknown,
    }
}

/// Subtítulos automáticos asociados a la pista de audio elegida.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubtitlePreference(Option<Language>, Option<Language>);

impl SubtitlePreference {
    /// Idioma principal, cuando se muestra texto automáticamente.
    pub fn primary(self) -> Option<Language> {
        self.0
    }

    /// El primer idioma disponible, distinguiendo las variantes si hay una alternativa.
    pub fn select(self, tracks: &[Track]) -> Option<u32> {
        self.select_primary(tracks).or_else(|| {
            let language = self.1?;
            matching_subtitle(tracks, language, match_limit(language, true))
        })
    }

    /// Mejor pista para el idioma principal, si está disponible.
    pub fn select_primary(self, tracks: &[Track]) -> Option<u32> {
        let language = self.0?;
        matching_subtitle(tracks, language, match_limit(language, self.1.is_some()))
    }

    /// Indica si el subtítulo descargado cumple el idioma principal.
    pub fn accepts_primary(self, lang: &str) -> bool {
        let found = Language::of_track(Some(lang), None);
        self.0.is_none_or(|language| {
            language.distance(found.as_slice()) < match_limit(language, self.1.is_some())
        })
    }
}

fn match_limit(language: Language, distinguish: bool) -> u8 {
    if distinguish && matches!(language, Language::SpanishLatam | Language::SpanishSpain) {
        2
    } else {
        3
    }
}

/// Prioridades del perfil resueltas con el idioma original del título.
#[derive(Debug, Clone, Default)]
pub struct TrackPreferences {
    rows: Vec<(Language, SubtitlePreference)>,
    without_audio: SubtitlePreference,
    requested_subtitles: Option<SubtitlePreference>,
    ordered: bool,
}

impl TrackPreferences {
    /// Traduce «Original» al idioma del título si se conoce.
    pub fn new(preferences: &Preferences, original: Option<Language>) -> Self {
        let resolve = |audio| match audio {
            AudioPreference::Language(language) => Some(language),
            AudioPreference::Original => original,
        };
        let first = SubtitlePreference(preferences.subtitles, preferences.alternative);
        let rows = preferences
            .audio
            .and_then(resolve)
            .map(|language| (language, first))
            .into_iter()
            .chain(preferences.additional.iter().filter_map(|row| {
                Some((
                    resolve(row.audio)?,
                    SubtitlePreference(row.subtitles, row.alternative),
                ))
            }))
            .collect();
        let ordered = !preferences.additional.is_empty();
        Self {
            rows,
            ordered,
            requested_subtitles: None,
            without_audio: if preferences.audio.is_none()
                || (!ordered && preferences.alternative.is_none())
            {
                first
            } else {
                SubtitlePreference::default()
            },
        }
    }

    /// Los idiomas de subtítulos del perfil, en orden y sin repetir.
    pub fn subtitle_languages(&self) -> Vec<Language> {
        let mut languages = Vec::new();
        for SubtitlePreference(primary, alternative) in self.subtitles() {
            for language in [primary, alternative].into_iter().flatten() {
                if !languages.contains(&language) {
                    languages.push(language);
                }
            }
        }
        languages
    }

    /// Prioriza el audio pedido con los subtítulos asociados en el perfil.
    pub fn prioritize(mut self, language: Language) -> Self {
        if let Some(index) = self.rows.iter().position(|row| row.0 == language) {
            self.requested_subtitles = Some(self.rows[index].1);
            self.rows[..=index].rotate_right(1);
        } else {
            self.rows.insert(0, (language, self.without_audio));
        }
        self
    }

    /// Primera preferencia de audio resuelta.
    pub fn first_audio(&self) -> Option<Language> {
        self.rows.first().map(|&(language, _)| language)
    }

    /// Los audios resueltos, en orden y sin repetir.
    pub fn audios(&self) -> Vec<Language> {
        let mut audios = Vec::new();
        for &(language, _) in &self.rows {
            if !audios.contains(&language) {
                audios.push(language);
            }
        }
        audios
    }

    /// Los subtítulos que puede pedir cualquiera de los audios, en orden.
    pub fn subtitles(&self) -> Vec<SubtitlePreference> {
        (self.rows.iter().map(|&(_, subtitles)| subtitles))
            .chain([self.without_audio])
            .filter(|subtitles| subtitles.primary().is_some())
            .collect()
    }

    /// Si algún audio tiene subtítulos relacionados, incluidos los de perfiles anteriores.
    pub fn wants_subtitles(&self) -> bool {
        self.without_audio.primary().is_some()
            || self
                .rows
                .iter()
                .any(|(_, subtitles)| subtitles.primary().is_some())
    }

    /// El primer audio disponible y sus subtítulos. Si falta, se deja el audio predeterminado.
    pub fn select(&self, tracks: &[Track]) -> (PreferredAudio, SubtitlePreference) {
        let mut known = true;
        for &(language, subtitles) in &self.rows {
            match matching_audio(tracks, language, match_limit(language, self.ordered)) {
                found @ (PreferredAudio::Playing | PreferredAudio::Switch(_)) => {
                    return (found, subtitles);
                }
                PreferredAudio::Unknown => known = false,
                PreferredAudio::Unavailable => {}
            }
        }
        let audio = if known && !self.rows.is_empty() {
            PreferredAudio::Unavailable
        } else {
            PreferredAudio::Unknown
        };
        (
            audio,
            self.requested_subtitles.unwrap_or(self.without_audio),
        )
    }
}

/// Subtítulo externo ya descargado (por ejemplo, el de un addon), que se añade al medio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalSubtitle {
    /// Contenido del archivo de subtítulos (SRT, WebVTT…), en UTF-8.
    pub text: String,
    /// Idioma, si se conoce.
    pub lang: Option<String>,
    /// Texto con el que se distingue en la lista de pistas.
    pub title: Option<String>,
}

/// Estado del reproductor en un momento dado.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackInfo {
    /// Identificador de la carga que produjo esta muestra.
    pub load_id: u64,
    /// En qué punto está.
    pub state: PlaybackState,
    /// Posición actual en segundos, si se conoce.
    pub position_secs: Option<f64>,
    /// Duración en segundos, si se conoce.
    pub duration_secs: Option<f64>,
    /// Volumen de 0 a 100, independiente del silencio. `None` hasta conocerlo.
    pub volume_percent: Option<f64>,
    /// Está silenciado.
    pub muted: bool,
    /// `None` si el medio no tiene audio o la salida aún no se abrió.
    pub audio: Option<AudioInfo>,
    /// Pistas de audio del medio, vacío mientras no se sepan.
    pub audio_tracks: Vec<Track>,
    /// Pistas de subtítulos, las del medio y las externas añadidas. Ninguna seleccionada
    /// quiere decir que no se muestra texto.
    pub subtitle_tracks: Vec<Track>,
    /// Ya se vio texto de algún subtítulo en este medio. Los de imagen (PGS) no lo dan.
    pub subtitle_shown: bool,
    /// `Some` mientras el reproductor espera datos, a mitad de la reproducción o tras un salto:
    /// porcentaje (0 a 100) del búfer que necesita para seguir. `state` no cambia.
    pub buffering: Option<u8>,
    /// Cuándo se abrió el medio actual (HU-180).
    pub loaded_at: Option<Instant>,
}

/// Cómo se está mostrando el vídeo, para el monitor de recursos (HU-119).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoStats {
    /// Ancho del vídeo en píxeles, tal como viene.
    pub width: u32,
    /// Alto del vídeo en píxeles, tal como viene.
    pub height: u32,
    /// Fotogramas por segundo, si se conocen.
    pub fps: Option<f64>,
    /// Códec, con el nombre corto del reproductor (por ejemplo `hevc`).
    pub codec: Option<String>,
    /// Método de la tarjeta gráfica que decodifica (por ejemplo `d3d11va`); `None` si es la CPU.
    pub decoder: Option<String>,
    /// Fotogramas perdidos desde que se abrió el medio.
    pub lost: u64,
}

/// Medio que se lee por partes desde la propia aplicación, sin dirección de red: por ejemplo,
/// el archivo de un torrent (AD-34). Los métodos pueden bloquear mientras faltan datos.
pub trait MediaSource: Send {
    /// Control opcional de la transferencia del medio.
    fn transfer(&self) -> Option<std::sync::Arc<dyn Transfer>> {
        None
    }
    /// Lee hasta `buf.len()` bytes desde la posición actual; `0` es el final.
    ///
    /// # Errors
    ///
    /// El error de la fuente si la lectura falla o se cancela.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize>;
    /// Va a la posición absoluta `offset` y la devuelve.
    ///
    /// # Errors
    ///
    /// El error de la fuente si no puede ir a esa posición.
    fn seek(&mut self, offset: u64) -> std::io::Result<u64>;
    /// Tamaño total en bytes, si se conoce.
    fn size(&self) -> Option<u64>;
    /// Función que dice si algún dato de la fuente llegó dañado y se descartó (HU-42).
    fn damage_probe(&self) -> Box<dyn Fn() -> bool + Send + Sync> {
        Box::new(|| false)
    }
    /// Función que, llamada desde otro hilo, hace que una lectura en espera termine con error.
    fn canceller(&self) -> Box<dyn Fn() + Send + Sync>;
}

/// Reproductor de un stream a la vez. Los métodos no bloquean.
pub trait Player: Send + Sync {
    /// Preferencias para el próximo medio.
    fn defaults(&self, _prefs: crate::PlaybackDefaults) {}
    /// Últimos datos técnicos y ajustes efectivos.
    fn menu(&self) -> MediaMenu {
        MediaMenu::default()
    }
    /// Activa la consulta de propiedades mientras se ve el menú.
    fn watch_menu(&self, _open: bool) {}
    /// Solicita un cambio en la reproducción actual.
    fn adjust(&self, _choice: Adjustment) {}
    /// Control opcional de la transferencia del medio.
    fn transfer(&self) -> Option<std::sync::Arc<dyn Transfer>> {
        None
    }
    /// Empieza a reproducir `url` (`http` o `https`), reemplazando lo que hubiera. Los
    /// subtítulos se eligen con las prioridades del perfil o con `select_subtitle`.
    ///
    /// # Errors
    ///
    /// [`PlayerError`] si el reproductor no está disponible, la dirección no se admite o rechaza la
    /// orden.
    fn load(&self, url: &str) -> Result<(), PlayerError> {
        self.load_at(url, None).map(|_| ())
    }

    /// Abre la dirección en la posición indicada y devuelve el identificador de carga.
    ///
    /// # Errors
    ///
    /// Devuelve un error si la dirección o la posición no se admiten.
    fn load_at(&self, url: &str, at: Option<f64>) -> Result<u64, PlayerError>;
    /// Como `load`, pero leyendo de `source` dentro del proceso, sin red ni puertos (AD-34).
    ///
    /// # Errors
    ///
    /// [`PlayerError`] si el reproductor no está disponible o rechaza la orden.
    fn load_source(&self, source: Box<dyn MediaSource>) -> Result<(), PlayerError> {
        self.load_source_at(source, None).map(|_| ())
    }

    /// Abre un medio interno en la posición indicada y devuelve el identificador de carga.
    ///
    /// # Errors
    ///
    /// Devuelve un error si la posición no se admite.
    fn load_source_at(
        &self,
        source: Box<dyn MediaSource>,
        at: Option<f64>,
    ) -> Result<u64, PlayerError>;
    /// Idioma de audio con el que empieza cada medio que se cargue después, si lo trae (CA-66.9);
    /// `None` deja la pista que marque el medio. No cambia el que ya suena.
    fn prefer_audio(&self, _language: Option<Language>) {}
    /// Prioridades de pistas para el siguiente medio.
    fn prefer_tracks(&self, preferences: TrackPreferences) {
        self.prefer_audio(preferences.first_audio());
    }
    /// Añade un subtítulo al medio en reproducción, sin seleccionarlo. Si el medio aún no
    /// terminó de cargar, se añade al terminar. El reproductor no accede a la red por él.
    fn add_subtitle(&self, subtitle: ExternalSubtitle);
    /// Cambia a la pista de audio `id` sin reiniciar la reproducción.
    fn select_audio(&self, id: u32);
    /// Muestra el subtítulo `id`, o no muestra ninguno con `None`.
    fn select_subtitle(&self, id: Option<u32>);
    /// Pausa o reanuda. No hace nada si no hay reproducción.
    fn set_paused(&self, paused: bool);
    /// Salta a `position_secs` desde el inicio, si el medio admite saltos.
    /// Ignora valores negativos o no finitos. También ignora el salto si no hay medio
    /// activo, mientras carga o en `PlaybackState::Ended`.
    fn seek_to(&self, position_secs: f64);
    /// Salta desde la posición actual del reproductor, si el medio lo admite.
    /// Un valor negativo retrocede. Ignora valores no finitos y aplica las mismas
    /// restricciones de estado que `seek_to`.
    fn seek_by(&self, offset_secs: f64);
    /// Ajusta el volumen entre 0 y 100. Limita los valores finitos al rango e ignora el resto.
    fn set_volume(&self, percent: f64);
    /// Activa o desactiva el silencio conservando el volumen.
    fn set_muted(&self, muted: bool);
    /// Detiene y descarta el medio actual.
    fn stop(&self);
    /// Estado actual: posición, volumen y pistas.
    fn info(&self) -> PlaybackInfo;
    /// Pide, o deja de pedir, que se lea [`VideoStats`] cada segundo.
    fn watch_stats(&self, _on: bool) {}
    /// La última lectura; `None` si no se pidió o no hay vídeo.
    fn stats(&self) -> Option<VideoStats> {
        None
    }
    /// Último fotograma dibujado desde la anterior llamada, si hay uno nuevo.
    fn take_frame(&self) -> Option<VideoFrame>;
    /// El reproductor pone la imagen por su cuenta debajo de la ventana (AD-158): `take_frame` no
    /// da nada, y la interfaz debe dejar ver lo que hay detrás.
    fn shows_itself(&self) -> bool {
        false
    }
    /// Tamaño en píxeles de la zona que ocupa el vídeo, para el que pone la imagen por su cuenta.
    fn resize(&self, _width: u32, _height: u32) {}
    /// Registra el aviso de que hay un fotograma nuevo. Se llama desde un hilo del
    /// reproductor y debe ser rápido; el dibujo se sincroniza con él, no con un
    /// temporizador (AD-11).
    fn on_frame(&self, notify: Box<dyn Fn() + Send + Sync>);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// Proporción del vídeo.
pub enum Aspect {
    #[default]
    /// Ajusta sin recortar.
    Fit,
    /// Cubre la superficie.
    Fill,
    /// Fuerza 16:9.
    Wide,
    /// Fuerza 4:3.
    Standard,
}
#[derive(Clone, Copy, Debug)]
/// Cambio solicitado al reproductor.
pub enum Adjustment {
    /// Factor de velocidad.
    Speed(f64),
    /// Encuadre.
    Aspect(Aspect),
    /// Identificador de pista o selección automática.
    Video(Option<u32>),
    /// Desfase en segundos.
    SubtitleDelay(f64),
    /// Factor de tamaño.
    SubtitleScale(f64),
}
#[derive(Clone, Default)]
/// Propiedades disponibles al abrir el menú.
pub struct MediaMenu {
    /// Formato y resolución.
    pub video: Option<VideoStats>,
    /// Transferencia de alto rango dinámico.
    pub hdr: Option<String>,
    /// Bits de vídeo por segundo.
    pub bitrate: Option<f64>,
    /// Formato y canales.
    pub audio: Option<String>,
    /// Factor de reproducción.
    pub speed: Option<f64>,
    /// Encuadre efectivo.
    pub aspect: Aspect,
    /// Segundos disponibles por delante.
    pub buffer: Option<f64>,
    /// Identificador y altura de cada variante.
    pub variants: Vec<(u32, u32)>,
    /// Las variantes corresponden a ediciones completas del medio.
    pub editions: bool,
    /// Pista de vídeo seleccionada.
    pub selected: Option<u32>,
    /// Desfase de subtítulos en segundos.
    pub delay: Option<f64>,
    /// Escala de subtítulos.
    pub scale: Option<f64>,
}
#[derive(Default)]
/// Estado del torrent en reproducción.
pub struct TransferStats {
    /// Descarga y subida en MB/s y pares activos.
    pub rates: Option<(f64, f64, u32)>,
    /// Bytes ocupados y capacidad.
    pub cache: Option<(u64, u64)>,
    /// Descarga y subida en bytes por segundo.
    pub limits: [Option<u32>; 2],
}
/// Acceso independiente de las lecturas de vídeo.
pub trait Transfer: Send + Sync {
    /// Consulta las métricas disponibles.
    fn snapshot(&self) -> TransferStats;
    /// Cambia un límite en bytes por segundo o lo elimina.
    fn limit(&self, upload: bool, bytes: Option<std::num::NonZeroU32>);
}

#[cfg(test)]
mod tests {
    use super::PreferredAudio::{Playing, Switch, Unavailable, Unknown};
    use super::{FALLBACK_ORIGIN, Track, preferred_audio, preferred_subtitle};
    use domain::Language::{self, English, Spanish, SpanishLatam, SpanishSpain};

    /// CA-167.1: en orden y sin repetir; un «Original» que no se conoce no cuenta.
    #[test]
    fn the_audios_of_a_profile_are_resolved_in_order() {
        use super::TrackPreferences;
        use domain::{AudioPreference, AudioPriority, Preferences};
        let row = |audio| AudioPriority {
            audio,
            subtitles: None,
            alternative: None,
        };
        let preferences = Preferences {
            audio: Some(AudioPreference::Original),
            additional: vec![
                row(AudioPreference::Language(SpanishLatam)),
                row(AudioPreference::Language(English)),
            ],
            ..Default::default()
        };
        let audios = |original| TrackPreferences::new(&preferences, original).audios();
        assert_eq!(audios(None), [SpanishLatam, English]);
        assert_eq!(audios(Some(English)), [English, SpanishLatam]);
    }

    #[test]
    fn choosing_another_audio_keeps_its_subtitles_and_the_full_profile() {
        use super::TrackPreferences;
        use domain::{AudioPreference, AudioPriority, Preferences};
        let preferences = Preferences {
            audio: Some(AudioPreference::Language(English)),
            subtitles: Some(English),
            alternative: None,
            additional: vec![AudioPriority {
                audio: AudioPreference::Language(SpanishLatam),
                subtitles: Some(Spanish),
                alternative: Some(SpanishLatam),
            }],
        };
        let chosen = TrackPreferences::new(&preferences, None).prioritize(SpanishLatam);
        let (audio, subtitles) = chosen.select(&tracks(&[("eng", ""), ("es-419", "")]));
        assert_eq!(audio, Switch(2));
        assert_eq!(subtitles.primary(), Some(Spanish));
        assert_eq!(
            chosen.select(&tracks(&[("und", "")])).1.primary(),
            Some(Spanish)
        );
        assert_eq!(
            chosen.subtitle_languages(),
            [Spanish, SpanishLatam, English]
        );
    }

    /// Pistas `(lang, nombre)` numeradas desde 1; suena la primera.
    fn tracks(list: &[(&str, &str)]) -> Vec<Track> {
        (1..)
            .zip(list)
            .map(|(id, &(lang, title))| Track {
                id,
                lang: Some(lang.to_owned()),
                title: Some(title.to_owned()),
                selected: id == 1,
                external: false,
                forced: false,
                hearing_impaired: false,
                visual_impaired: false,
            })
            .collect()
    }

    /// Subtítulo `(lang, nombre, externo)`.
    fn subtitle(id: u32, lang: &str, title: &str, external: bool) -> Track {
        Track {
            id,
            lang: Some(lang.to_owned()),
            title: Some(title.to_owned()).filter(|title| !title.is_empty()),
            selected: false,
            external,
            forced: false,
            hearing_impaired: false,
            visual_impaired: false,
        }
    }

    #[test]
    fn the_subtitle_follows_language_then_complete_then_origin() {
        let embedded = |id, lang, title| subtitle(id, lang, title, false);
        let addon = |id, lang| subtitle(id, lang, "", true);
        let fallback = |id, lang| subtitle(id, lang, FALLBACK_ORIGIN, true);
        let marked_forced = Track {
            forced: true,
            ..embedded(1, "spa", "")
        };
        let marked_sdh = Track {
            hearing_impaired: true,
            ..embedded(1, "spa", "")
        };
        let cases: [(Vec<Track>, Language, Option<u32>); 14] = [
            (vec![], SpanishLatam, None),
            // La variante exacta, después sin precisar y después la otra.
            (
                vec![
                    embedded(1, "spa", "Castellano"),
                    embedded(2, "spa", ""),
                    fallback(3, "es-419"),
                ],
                SpanishLatam,
                Some(3),
            ),
            (
                vec![embedded(1, "spa", "Latino"), fallback(2, "es")],
                SpanishSpain,
                Some(2),
            ),
            (vec![embedded(1, "spa", "Latino")], SpanishSpain, Some(1)),
            // Completos antes que SDH, aunque vengan de fuera.
            (
                vec![marked_sdh.clone(), fallback(2, "es")],
                Spanish,
                Some(2),
            ),
            (
                vec![embedded(1, "eng", "SDH"), embedded(2, "eng", "")],
                English,
                Some(2),
            ),
            (vec![marked_sdh], Spanish, Some(1)),
            // Del medio, del addon y del respaldo, por ese orden.
            (
                vec![fallback(1, "es"), addon(2, "spa"), embedded(3, "spa", "")],
                Spanish,
                Some(3),
            ),
            (vec![fallback(1, "es"), addon(2, "spa")], Spanish, Some(2)),
            (vec![fallback(2, "es"), fallback(1, "es")], Spanish, Some(1)),
            // Forzados y comentarios, nunca.
            (vec![marked_forced, embedded(2, "eng", "")], Spanish, None),
            (
                vec![
                    embedded(1, "spa", "Forzados"),
                    embedded(2, "spa", "Signs"),
                    embedded(3, "spa", "Comentarios"),
                ],
                Spanish,
                None,
            ),
            (vec![embedded(1, "eng", "")], Spanish, None),
            (
                vec![embedded(1, "und", ""), embedded(2, "en", "")],
                English,
                Some(2),
            ),
        ];
        for (list, language, expected) in cases {
            assert_eq!(
                preferred_subtitle(&list, language),
                expected,
                "{list:?} {language:?}"
            );
        }
    }

    /// CA-59.2: la audiodescripción marcada solo por la bandera tampoco cuenta.
    #[test]
    fn an_audio_description_flagged_by_the_file_is_not_chosen() {
        let mut list = tracks(&[("eng", ""), ("spa", "Español Latino"), ("spa", "Español")]);
        list[1].visual_impaired = true;
        assert_eq!(preferred_audio(&list, SpanishLatam), Switch(3));
    }

    #[test]
    fn the_audio_follows_the_language_of_the_profile() {
        let eng = ("eng", "");
        let spain = ("spa", "Castellano");
        let latin = ("spa", "Latino");
        let commentary = ("spa", "Latino (comentarios)");
        let cases: [(&[(&str, &str)], Language, _); 13] = [
            (&[eng, spain, latin], SpanishLatam, Switch(3)),
            (&[eng, spain, latin], SpanishSpain, Switch(2)),
            (&[eng, spain, latin], English, Playing),
            (&[eng, spain], SpanishLatam, Switch(2)),
            (&[("spa", ""), ("spa", "")], SpanishLatam, Playing),
            (&[eng, commentary, latin], SpanishLatam, Switch(3)),
            (&[eng, spain, commentary], SpanishLatam, Switch(2)),
            (&[eng, commentary], SpanishLatam, Unavailable),
            (&[commentary, latin], SpanishLatam, Switch(2)),
            (&[eng, ("fre", "")], SpanishLatam, Unavailable),
            (&[spain, latin], English, Unavailable),
            (&[eng, ("und", "")], SpanishLatam, Unknown),
            (&[], SpanishLatam, Unknown),
        ];
        for (list, language, expected) in cases {
            assert_eq!(
                preferred_audio(&tracks(list), language),
                expected,
                "{list:?} {language:?}"
            );
        }
    }
}
