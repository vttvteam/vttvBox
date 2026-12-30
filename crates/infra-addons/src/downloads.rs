//! Descarga de un enlace directo a un archivo, con continuación (HU-141, AD-191).

use crate::{ATTEMPTS, FIRST_BACKOFF, StremioAddons, client, whole_size};
use application::{DownloadError, LinkDownloader, Progress};
use http::StatusCode;
use reqwest::blocking::Response;
use reqwest::header::{CONTENT_RANGE, CONTENT_TYPE, RANGE, USER_AGENT};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant};

/// Cada cuánto se mira, mientras se espera para reintentar, si se pidió parar.
const STOP_POLL: Duration = Duration::from_millis(100);
/// Lo que se lee de una vez.
const CHUNK: usize = 256 * 1024;

/// Un fallo, y si vale la pena volver a pedir lo que falta.
type Failure = (DownloadError, bool);

impl LinkDownloader for StremioAddons {
    fn download(&self, url: &str, to: &Path, progress: &Progress) -> Result<(), DownloadError> {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(to)
            .map_err(storage)?;
        let mut have = file.seek(SeekFrom::End(0)).map_err(storage)?;
        progress.begin(have, None);
        let (mut failures, mut backoff) = (0, FIRST_BACKOFF);
        loop {
            let before = have;
            match receive(url, &mut file, &mut have, progress) {
                Ok(()) => return file.sync_all().map_err(storage),
                Err((error, false)) => return Err(error),
                Err((error, true)) => {
                    // Los intentos se cuentan desde la última vez que llegó algo.
                    if have != before {
                        (failures, backoff) = (0, FIRST_BACKOFF);
                    }
                    failures += 1;
                    if failures >= ATTEMPTS {
                        return Err(error);
                    }
                    tracing::warn!(failures, %error, "se cortó una descarga; se reintenta");
                    wait(backoff, progress)?;
                    backoff *= 4;
                }
            }
        }
    }
}

/// Pide lo que falta desde `have` y lo escribe hasta el final.
fn receive(url: &str, file: &mut File, have: &mut u64, progress: &Progress) -> Result<(), Failure> {
    let client = client().map_err(|e| (DownloadError::Source(e.to_string()), false))?;
    // Sin plazo propio: rige el del cliente, que es por cada lectura y no por el total.
    let mut response = client
        .get(url)
        .header(RANGE, format!("bytes={have}-"))
        // La del reproductor: hay servidores que rechazan una petición sin ella.
        .header(USER_AGENT, "libmpv")
        .send()
        .map_err(|error| {
            let error = if error.is_timeout() {
                DownloadError::NoAnswer
            } else {
                DownloadError::Source(error.without_url().to_string())
            };
            (error, true)
        })?;
    let total = match start(&response, *have, progress.size())? {
        Start::Complete => return Ok(()),
        Start::Continue(total) => total,
        Start::Again(total) => {
            if *have > 0 {
                progress.restart();
            }
            file.set_len(0).map_err(broken)?;
            *have = 0;
            total
        }
    };
    file.seek(SeekFrom::Start(*have)).map_err(broken)?;
    progress.begin(*have, total);
    let mut buf = vec![0; CHUNK];
    loop {
        if progress.stopped() {
            return Err((DownloadError::Stopped, false));
        }
        let read = match response.read(&mut buf) {
            Ok(0) => break,
            Ok(read) => read,
            Err(_) => return Err((DownloadError::NoAnswer, true)),
        };
        file.write_all(&buf[..read]).map_err(broken)?;
        *have += read as u64;
        progress.advance(*have);
    }
    match total {
        Some(total) if *have < total => Err((DownloadError::NoAnswer, true)),
        // Nada es un vídeo vacío.
        _ if *have == 0 => Err((DownloadError::Source("no envió nada".into()), false)),
        _ => Ok(()),
    }
}

/// Desde dónde manda el servidor.
enum Start {
    /// Desde donde se le pidió. Lleva el tamaño entero, si lo dice.
    Continue(Option<u64>),
    /// Desde el principio, o es otro archivo: lo recibido no sirve.
    Again(Option<u64>),
    /// Ya estaba entero.
    Complete,
}

fn start(response: &Response, have: u64, known: Option<u64>) -> Result<Start, Failure> {
    let status = response.status();
    let header = |name| response.headers().get(name)?.to_str().ok();
    let range: Option<&str> = header(CONTENT_RANGE);
    let whole = range.and_then(whole_size);
    if status == StatusCode::RANGE_NOT_SATISFIABLE && have > 0 {
        return match whole {
            Some(whole) if whole == have => Ok(Start::Complete),
            // Con otro tamaño, el archivo del servidor ya no es el mismo.
            _ => Err((
                DownloadError::Source("la fuente cambió mientras se descargaba".into()),
                false,
            )),
        };
    }
    if !status.is_success() {
        let again = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
        let reason = format!("estado HTTP {}", status.as_u16());
        return Err((DownloadError::Source(reason), again));
    }
    if header(CONTENT_TYPE).is_some_and(|kind| kind.starts_with("text/html")) {
        let reason = "respondió una página web en lugar de un vídeo";
        return Err((DownloadError::Source(reason.into()), false));
    }
    if status != StatusCode::PARTIAL_CONTENT {
        return Ok(Start::Again(response.content_length()));
    }
    let from = range.and_then(first_byte);
    let same = have == 0 || known.is_none() || whole.is_none() || known == whole;
    if from == Some(have) && same {
        return Ok(Start::Continue(whole));
    }
    // Un trozo que no es el pedido no se puede unir a lo que hay ni empezar por él.
    Err((
        DownloadError::Source("la fuente cambió mientras se descargaba".into()),
        false,
    ))
}

/// El primer byte de un `Content-Range` (`bytes 100-199/1234`).
fn first_byte(range: &str) -> Option<u64> {
    let (from, _) = range.trim().strip_prefix("bytes ")?.split_once('-')?;
    from.trim().parse().ok()
}

fn wait(time: Duration, progress: &Progress) -> Result<(), DownloadError> {
    let until = Instant::now() + time;
    while Instant::now() < until {
        if progress.stopped() {
            return Err(DownloadError::Stopped);
        }
        progress.advance(progress.received());
        std::thread::sleep(STOP_POLL);
    }
    Ok(())
}

fn storage(error: std::io::Error) -> DownloadError {
    DownloadError::Storage(error.to_string())
}

fn broken(error: std::io::Error) -> Failure {
    (storage(error), false)
}
