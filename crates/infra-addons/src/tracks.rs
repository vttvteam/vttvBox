//! Pistas de un enlace directo (HU-165, AD-220): lee por partes las cabeceras de un MKV o un MP4, o
//! los audios que declara una lista HLS. La dirección puede llevar credenciales: no sale en errores.

use super::{EnvError, HLS_START, TIMED_OUT, client, retry_within, send, whole_size};
use application::{TrackInfo, Tracks};
use reqwest::StatusCode;
use reqwest::blocking::Response;
use reqwest::header::{CONTENT_RANGE, RANGE, USER_AGENT};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use url::Url;

/// Lo que se pide cada vez.
const BLOCK: u64 = 64 << 10;
/// Peticiones como mucho por enlace: con `BLOCK`, 4 MiB (CA-165.3).
const MAX_BLOCKS: u32 = 64;
/// Pistas que se aceptan de una lista HLS.
const MAX_TRACKS: usize = 64;

/// Las pistas del vídeo de `url`.
pub(crate) fn read(url: Url, wait: Duration, cancelled: &AtomicBool) -> Result<Tracks, EnvError> {
    let mut ranges = ranges(url, wait, cancelled);
    let response = ranges.request(0)?;
    from(ranges, Vec::new(), response)
}

/// Las pistas con la respuesta que ya trajo el principio, `head`, sin pedirlo otra vez (AD-243).
pub(crate) fn resume(
    url: Url,
    head: Vec<u8>,
    response: Response,
    wait: Duration,
    cancelled: &AtomicBool,
) -> Result<Tracks, EnvError> {
    if cancelled.load(Ordering::SeqCst) {
        return Err(EnvError::Other("lectura cancelada".into()));
    }
    let mut ranges = ranges(url, wait, cancelled);
    ranges.left -= 1;
    from(ranges, head, response)
}

fn ranges(url: Url, wait: Duration, cancelled: &AtomicBool) -> Ranges<'_> {
    Ranges {
        url,
        size: 0,
        at: 0,
        start: 0,
        block: Vec::new(),
        left: MAX_BLOCKS,
        deadline: Instant::now() + wait,
        cancelled,
    }
}

/// Lee las pistas a partir de la respuesta del principio del archivo, del que `head` ya se leyó.
fn from(mut ranges: Ranges<'_>, head: Vec<u8>, response: Response) -> Result<Tracks, EnvError> {
    let partial = response.status() == StatusCode::PARTIAL_CONTENT;
    let size =
        (response.headers().get(CONTENT_RANGE)).and_then(|range| whole_size(range.to_str().ok()?));
    // Lo que sigue va directo al servidor final, sin repetir las redirecciones.
    ranges.url = response.url().clone();
    ranges.block = within(ranges.deadline, move || body(head, response))?;
    if ranges.block.starts_with(HLS_START) {
        return playlist(&String::from_utf8_lossy(&ranges.block))
            .ok_or_else(|| EnvError::Other("la lista no declara sus audios".into()));
    }
    let Some(size) = size.filter(|_| partial) else {
        return Err(EnvError::Other(
            "el servidor no deja leer el vídeo por partes".into(),
        ));
    };
    ranges.size = size;
    infra_media::tracks(&mut ranges, size)
        .map_err(|_| EnvError::Other("no se pudieron leer las pistas".into()))
}

/// Lo que dé `read` antes de `deadline`. La respuesta reutilizada trae el plazo de la primera
/// petición, más largo que el de las pistas (CA-183.3), y una lectura parada no se interrumpe: va
/// en otro hilo, que acaba solo al vencer aquel.
fn within(
    deadline: Instant,
    read: impl FnOnce() -> Result<Vec<u8>, EnvError> + Send + 'static,
) -> Result<Vec<u8>, EnvError> {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("tracks-head".into())
        .spawn(move || send.send(read()))
        .map_err(|_| EnvError::Other("no se pudieron leer las pistas".into()))?;
    receive
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| EnvError::Fetch(TIMED_OUT.into()))?
}

/// `data` y lo que queda del cuerpo de una respuesta, sin pasar de `BLOCK` aunque el servidor
/// mande el archivo entero.
fn body(mut data: Vec<u8>, response: Response) -> Result<Vec<u8>, EnvError> {
    let left = BLOCK.saturating_sub(data.len() as u64);
    (response.take(left).read_to_end(&mut data))
        .map_err(|_| EnvError::Fetch("se interrumpió la lectura de la respuesta".into()))?;
    Ok(data)
}

/// Un archivo remoto que se lee por bloques, con tope de peticiones y de tiempo.
struct Ranges<'a> {
    url: Url,
    size: u64,
    /// Dónde sigue la lectura.
    at: u64,
    /// Dónde empieza `block`.
    start: u64,
    /// El último bloque pedido.
    block: Vec<u8>,
    /// Peticiones que quedan.
    left: u32,
    deadline: Instant,
    cancelled: &'a AtomicBool,
}

impl Ranges<'_> {
    /// Pide el bloque que empieza en `at`.
    fn request(&mut self, at: u64) -> Result<Response, EnvError> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(EnvError::Other("lectura cancelada".into()));
        }
        self.left = (self.left.checked_sub(1))
            .ok_or_else(|| EnvError::Other("las pistas piden demasiados datos".into()))?;
        let client = client()?;
        let last = at.saturating_add(BLOCK - 1);
        let budget = self.deadline.saturating_duration_since(Instant::now());
        retry_within(budget, Instant::now, std::thread::sleep, |timeout| {
            let request = client
                .get(self.url.clone())
                .header(RANGE, format!("bytes={at}-{last}"))
                // La del reproductor, como en `first_bytes`.
                .header(USER_AGENT, "libmpv")
                .timeout(timeout);
            send(request)
        })
    }
}

impl Read for Ranges<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.size || buf.is_empty() {
            return Ok(0);
        }
        let end = self.start + self.block.len() as u64;
        if !(self.start..end).contains(&self.at) {
            let response = (self.request(self.at)).map_err(|_| io::Error::other("sin datos"))?;
            // Un 200 traería el principio del archivo y no lo pedido.
            if response.status() != StatusCode::PARTIAL_CONTENT {
                return Err(io::Error::other("sin lectura por partes"));
            }
            self.block = body(Vec::new(), response).map_err(|_| io::Error::other("sin datos"))?;
            self.start = self.at;
        }
        let from = usize::try_from(self.at - self.start).map_err(io::Error::other)?;
        let read = self.block.get(from..).unwrap_or_default().read(buf)?;
        self.at += read as u64;
        Ok(read)
    }
}

impl Seek for Ranges<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => self.size.checked_add_signed(by),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// Los audios y subtítulos de una lista HLS; `None` si no declara ningún audio.
fn playlist(text: &str) -> Option<Tracks> {
    let mut tracks = Tracks::default();
    let media = text
        .lines()
        .filter_map(|line| line.strip_prefix("#EXT-X-MEDIA:"));
    for line in media.take(MAX_TRACKS) {
        let of = |name| attribute(line, name);
        let traits = of("CHARACTERISTICS").unwrap_or_default();
        let track = TrackInfo {
            lang: of("LANGUAGE").map(str::to_owned),
            title: of("NAME").map(str::to_owned),
            forced: of("FORCED") == Some("YES"),
            hearing_impaired: traits.contains("describes-music-and-sound"),
            commentary: traits.contains("describes-video"),
        };
        match of("TYPE") {
            Some("AUDIO") => tracks.audio.push(track),
            Some("SUBTITLES") => tracks.subtitles.push(track),
            _ => {}
        }
    }
    (!tracks.audio.is_empty()).then_some(tracks)
}

/// El valor de `name` en una lista de atributos `A=1,B="x, y"`.
fn attribute<'a>(mut list: &'a str, name: &str) -> Option<&'a str> {
    loop {
        let (key, rest) = list.split_once('=')?;
        let (value, rest) = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"')?,
            None => rest.split_at(rest.find(',').unwrap_or(rest.len())),
        };
        if key.trim() == name {
            return Some(value.trim());
        }
        list = rest.trim_start_matches(',');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Language;

    /// CA-165.2.
    #[test]
    fn a_playlist_declares_its_audio() {
        let text = "#EXTM3U\n\
            #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"Español, Latino\",LANGUAGE=\"es\"\r\n\
            #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",LANGUAGE=\"en\",NAME=\"English\"\n\
            #EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"s\",NAME=\"Forzados\",FORCED=YES,LANGUAGE=\"es\"\n\
            #EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n";
        let found = playlist(text).unwrap();
        let languages: Vec<_> = (found.audio.iter())
            .map(|track| Language::of_track(track.lang.as_deref(), track.title.as_deref()))
            .collect();
        assert_eq!(
            languages,
            [Some(Language::SpanishLatam), Some(Language::English)]
        );
        assert!(found.subtitles[0].forced);
        assert_eq!(playlist("#EXTM3U\n#EXTINF:4,\na.ts\n"), None);
    }

    proptest::proptest! {
        #[test]
        fn any_playlist_is_read_without_panicking(list in "[A-Z=\", ñ]{0,60}") {
            let _ = playlist(&format!("#EXT-X-MEDIA:{list}"));
        }
    }
}
