//! Descarga entera de un vídeo a un archivo de la persona (HU-134, AD-183).
//!
//! Va en una sesión aparte: la de reproducción olvida las piezas ya vistas y comparte los
//! torrents por hash. No se guarda estado: al continuar se comprueba el hash de lo que haya.

use crate::storage::DownloadFactory;
use crate::{OPEN_TIMEOUT, RqbitEngine, bounded, choose, list, lock};
use application::{DownloadError, Progress, TorrentError};
use domain::TorrentFile;
use librqbit::storage::StorageFactoryExt;
use librqbit::{AddTorrent, AddTorrentOptions, ManagedTorrent, Session, SessionOptions};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;

/// Carpeta de la sesión dentro de la del motor. Queda vacía: cada vídeo va a su archivo.
const DIR: &str = "descargas";
/// Cada cuánto se mira el avance.
const POLL: Duration = Duration::from_millis(500);
/// Sin recibir nada durante este tiempo, la descarga se detiene (CA-134.9).
const STALLED: Duration = Duration::from_secs(180);

impl RqbitEngine {
    /// Baja el vídeo de `file` a `to` y espera a que termine.
    pub(crate) fn download_file(
        &self,
        file: &TorrentFile,
        to: &Path,
        progress: &Progress,
    ) -> Result<(), DownloadError> {
        let (runtime, mut stopped, session) = {
            let running = lock(&self.running);
            let running = running.as_ref().ok_or(DownloadError::EngineOff)?;
            (
                running.runtime.handle().clone(),
                running.stop.subscribe(),
                running.downloads.clone(),
            )
        };
        let result = runtime.block_on(async {
            let session = session.get_or_try_init(|| self.start_downloads());
            let limit = Instant::now() + OPEN_TIMEOUT;
            let stop = progress.stop_flag();
            let session = bounded(&mut stopped, stop, limit, session).await??;
            let listed = list(session, file, self.peers());
            let listed = bounded(&mut stopped, stop, limit, listed).await??;
            let files: Vec<_> = listed
                .info
                .iter_file_details()
                .map(|details| (details.filename.to_pathbuf(), details.len))
                .collect();
            let index = choose(&files, file.file_index)?;
            let video = Video {
                index,
                size: files[index].1,
            };
            let added = session
                .add_torrent(
                    AddTorrent::from_bytes(listed.torrent_bytes),
                    Some(AddTorrentOptions {
                        only_files: Some(vec![index]),
                        overwrite: true,
                        initial_peers: Some(listed.seen_peers),
                        trackers: Some(file.trackers.clone()),
                        storage_factory: Some(
                            DownloadFactory {
                                index,
                                to: to.to_path_buf(),
                            }
                            .boxed(),
                        ),
                        ..AddTorrentOptions::default()
                    }),
                )
                .await
                .map_err(|e| DownloadError::Source(format!("{e:#}")))?;
            let handle = added
                .into_handle()
                .ok_or_else(|| DownloadError::Source("el torrent no se añadió".into()))?;
            let received = video.receive(&handle, progress, &mut stopped).await;
            // Con el motor apagándose, la sesión entera se cierra sin tocar el archivo.
            if received != Err(DownloadError::EngineOff) {
                release(session, &handle).await;
            }
            received
        });
        match result {
            // Cancelar una espera se devuelve como fallo al abrir.
            Err(error) if progress.stopped() && error != DownloadError::EngineOff => {
                Err(DownloadError::Stopped)
            }
            result => result,
        }
    }

    async fn start_downloads(&self) -> Result<Arc<Session>, TorrentError> {
        let start = |e: &dyn std::fmt::Display| TorrentError::Start(e.to_string());
        let dir = self.data_dir.join(DIR);
        std::fs::create_dir_all(&dir).map_err(|e| start(&e))?;
        let options: SessionOptions = self.options();
        Session::new_with_opts(dir, options)
            .await
            .map_err(|e| start(&format!("{e:#}")))
    }
}

/// Deja de compartir el torrent y suelta su archivo, sin borrarlo (CA-134.12).
async fn release(session: &Arc<Session>, handle: &Arc<ManagedTorrent>) {
    if session.delete(handle.id().into(), false).await.is_err() {
        tracing::warn!("no se pudo quitar el torrent de una descarga");
    }
}

/// El archivo que se baja, dentro de su torrent.
struct Video {
    index: usize,
    size: u64,
}

impl Video {
    /// Sigue el avance hasta que esté entero.
    async fn receive(
        &self,
        handle: &Arc<ManagedTorrent>,
        progress: &Progress,
        stopped: &mut watch::Receiver<()>,
    ) -> Result<(), DownloadError> {
        progress.check();
        let mut checked = false;
        let (mut seen, mut since) = (0, Instant::now());
        loop {
            if progress.stopped() {
                return Err(DownloadError::Stopped);
            }
            let stats = handle.stats();
            if let Some(error) = stats.error {
                return Err(DownloadError::Source(error));
            }
            // Hasta tener los pares se está comprobando el disco.
            if let Some(live) = &stats.live {
                let received = stats.file_progress.get(self.index).copied().unwrap_or(0);
                if !checked {
                    checked = true;
                    since = Instant::now();
                    progress.begin(received, Some(self.size));
                }
                if stats.finished {
                    progress.advance(self.size);
                    return Ok(());
                }
                progress.advance(received);
                let fetched = live.snapshot.fetched_bytes;
                if fetched != seen {
                    (seen, since) = (fetched, Instant::now());
                } else if since.elapsed() > STALLED {
                    return Err(DownloadError::NoAnswer);
                }
            }
            tokio::select! {
                biased;
                _ = stopped.changed() => return Err(DownloadError::EngineOff),
                () = tokio::time::sleep(POLL) => {}
            }
        }
    }
}
