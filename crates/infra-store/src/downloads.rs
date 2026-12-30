//! Las descargas: su lista en SQLite y sus archivos en el disco (HU-141, AD-193).

use crate::SqliteStore;
use application::{
    Download, DownloadError, DownloadState, DownloadStore, DownloadedEpisode, ExternalSubtitle,
    Extras, MediaSource, NewDownload, SavedTitle,
};
use domain::{StreamSource, TitleKind, TorrentFile};
use rusqlite::{Connection, Error, OptionalExtension, Row, types::Type};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Extensión de un archivo incompleto: no es de vídeo (CA-141.11).
const PARTIAL: &str = "part";
/// Largo máximo del nombre de un archivo, sin su extensión, en caracteres.
const MAX_NAME: usize = 120;
/// El póster, junto a la película o común a los episodios.
const POSTER: &str = "poster.jpg";
/// Sus subtítulos externos: los de una película o los de cada episodio.
fn subtitles_name(episode: Option<&DownloadedEpisode>) -> String {
    episode.map_or_else(
        || "subtitulos.json".into(),
        |of| format!("subtitulos-{}.json", episode_code(of)),
    )
}

/// Temporada y número como los escriben los nombres de archivo: ordenan bien (AD-189).
fn episode_code(of: &DownloadedEpisode) -> String {
    format!("S{:02}E{:02}", of.season, of.number)
}

/// La lista en la base de datos y los archivos en `dir`, o donde eligió la persona.
pub struct DiskDownloads {
    store: Arc<SqliteStore>,
    /// Carpeta `download` del modo en uso.
    dir: PathBuf,
    /// La del otro modo: al cambiarlo, las películas no se mueven.
    other: Option<PathBuf>,
}

/// Un subtítulo externo tal como se guarda.
#[derive(Serialize, Deserialize)]
struct SavedSubtitle {
    lang: Option<String>,
    title: Option<String>,
    text: String,
}

/// Un vídeo del disco, que se lee dentro del proceso (AD-194).
struct FileSource {
    file: fs::File,
    size: u64,
}

impl MediaSource for FileSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }

    fn seek(&mut self, offset: u64) -> io::Result<u64> {
        self.file.seek(SeekFrom::Start(offset))
    }

    fn size(&self) -> Option<u64> {
        Some(self.size)
    }

    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        // Leer del disco no espera a nadie.
        Box::new(|| {})
    }
}

/// La fuente tal como se guarda.
#[derive(Serialize, Deserialize)]
enum SavedSource {
    Url(String),
    Torrent {
        info_hash: String,
        file_index: Option<u32>,
        trackers: Vec<String>,
    },
}

impl From<&StreamSource> for SavedSource {
    fn from(source: &StreamSource) -> Self {
        match source {
            StreamSource::Url(url) => Self::Url(url.clone()),
            StreamSource::Torrent(file) => Self::Torrent {
                info_hash: file.info_hash.clone(),
                file_index: file.file_index,
                trackers: file.trackers.clone(),
            },
        }
    }
}

impl From<SavedSource> for StreamSource {
    fn from(source: SavedSource) -> Self {
        match source {
            SavedSource::Url(url) => Self::Url(url),
            SavedSource::Torrent {
                info_hash,
                file_index,
                trackers,
            } => Self::Torrent(TorrentFile {
                info_hash,
                file_index,
                trackers,
            }),
        }
    }
}

impl DiskDownloads {
    /// Con la carpeta `dir` para las que se guardan en la aplicación y, si no están ahí, `other`.
    pub(crate) fn new(store: Arc<SqliteStore>, dir: PathBuf, other: Option<PathBuf>) -> Self {
        Self { store, dir, other }
    }

    /// Carpeta de una descarga: la que eligió la persona o la suya dentro de la aplicación.
    fn folder(&self, download: &Download) -> Result<PathBuf, DownloadError> {
        if let Some(folder) = &download.folder {
            return Ok(folder.clone());
        }
        let imdb = checked(&download.imdb)?;
        let name = match download.state {
            DownloadState::Done => download.file.clone(),
            _ => partial_name(&download.file),
        };
        let mut places = [Some(&self.dir), self.other.as_ref()].into_iter().flatten();
        Ok(places
            .find(|dir| dir.join(imdb).join(&name).is_file())
            .unwrap_or(&self.dir)
            .join(imdb))
    }
}

impl DiskDownloads {
    fn remove_row(&self, id: i64) -> Result<(), DownloadError> {
        let conn = self.store.conn().map_err(storage)?;
        conn.execute("DELETE FROM downloads WHERE id = ?1", [id])
            .map_err(storage)?;
        Ok(())
    }

    /// Si queda algún otro episodio de la misma serie dentro de la aplicación.
    fn shared(&self, download: &Download) -> Result<bool, DownloadError> {
        let conn = self.store.conn().map_err(storage)?;
        conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM downloads
             WHERE imdb = ?1 AND id != ?2 AND folder IS NULL)",
            (&download.imdb, download.id),
            |row| row.get(0),
        )
        .map_err(storage)
    }
}

impl DownloadStore for DiskDownloads {
    fn list(&self) -> Result<Vec<Download>, DownloadError> {
        let conn = self.store.conn().map_err(storage)?;
        conn.execute(
            "DELETE FROM downloads WHERE source IS NULL AND folder IS NOT NULL",
            [],
        )
        .map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, imdb, title_id, name, year, poster, folder, file, size, received,
                        source IS NULL, season, episode, episode_name, detail
                 FROM downloads ORDER BY id",
            )
            .map_err(storage)?;
        let rows = stmt.query_map([], read).map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }

    fn add(&self, new: &NewDownload) -> Result<Download, DownloadError> {
        let folder = match &new.folder {
            Some(folder) => {
                if !folder.is_absolute() || !folder.metadata().is_ok_and(|of| of.is_dir()) {
                    return Err(storage("la carpeta de destino no está disponible"));
                }
                folder.clone()
            }
            None => {
                let folder = self.dir.join(checked(&new.imdb)?);
                fs::create_dir_all(&folder).map_err(storage)?;
                folder
            }
        };
        let text = new.folder.as_ref().map(|folder| {
            folder
                .to_str()
                .ok_or_else(|| storage("la ruta de la carpeta no es texto"))
        });
        let text = text.transpose()?;
        let source = serde_json::to_string(&SavedSource::from(&new.source)).map_err(storage)?;
        let mut name = file_name(&new.title.name, new.year);
        if let Some(episode) = &new.episode {
            name = format!("{name} {}", episode_code(episode));
        }
        let file = free_name(&folder, &name, "")?;
        let partial = folder.join(partial_name(&file));
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
            .map_err(storage)?;
        let saved = self.store.conn().map_err(storage).and_then(|conn| {
            conn.execute(
                "INSERT INTO downloads
                    (imdb, title_id, name, year, poster, folder, file, size, source,
                     season, episode, episode_name, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                (
                    &new.imdb,
                    new.title.id.to_string(),
                    &new.title.name,
                    new.year,
                    &new.title.poster,
                    text,
                    &file,
                    new.size.and_then(|size| i64::try_from(size).ok()),
                    source,
                    new.episode.as_ref().map(|of| of.season),
                    new.episode.as_ref().map(|of| of.number),
                    new.episode.as_ref().map(|of| &of.name),
                    &new.detail,
                ),
            )
            .map_err(storage)?;
            Ok(conn.last_insert_rowid())
        });
        let id = saved.inspect_err(|_| {
            // Se acaba de crear, vacío.
            let _ = fs::remove_file(&partial);
        })?;
        Ok(Download {
            id,
            imdb: new.imdb.clone(),
            title: new.title.clone(),
            episode: new.episode.clone(),
            detail: new.detail.clone(),
            year: new.year,
            size: new.size,
            received: 0,
            folder: new.folder.clone(),
            file,
            state: DownloadState::Paused(None),
        })
    }

    fn source(&self, id: i64) -> Result<StreamSource, DownloadError> {
        let conn = self.store.conn().map_err(storage)?;
        let json: Option<String> = conn
            .query_row("SELECT source FROM downloads WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(storage)?
            .flatten();
        let json = json.ok_or_else(|| storage("la descarga ya no tiene fuente"))?;
        // El error de serde puede citar el texto, y la fuente puede llevar claves.
        serde_json::from_str::<SavedSource>(&json)
            .map(StreamSource::from)
            .map_err(|_| storage("la fuente guardada no se entiende"))
    }

    fn partial(&self, download: &Download) -> Result<PathBuf, DownloadError> {
        let folder = self.folder(download)?;
        if download.folder.is_none() {
            fs::create_dir_all(&folder).map_err(storage)?;
        }
        Ok(folder.join(partial_name(&download.file)))
    }

    fn save(&self, id: i64, received: u64, size: Option<u64>) -> Result<(), DownloadError> {
        let number = |bytes| i64::try_from(bytes).unwrap_or(i64::MAX);
        self.store
            .conn()
            .map_err(storage)?
            .execute(
                "UPDATE downloads SET received = ?2, size = ?3 WHERE id = ?1",
                (id, number(received), size.map(number)),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn finish(&self, download: &Download) -> Result<(String, u64), DownloadError> {
        let folder = self.folder(download)?;
        let partial = folder.join(partial_name(&download.file));
        let size = fs::metadata(&partial).map_err(storage)?.len();
        let extension = extension_of(&partial).map_err(storage)?;
        let stem = free_name(&folder, &download.file, PARTIAL)?;
        let name = format!("{stem}.{extension}");
        let done = folder.join(&name);
        fs::rename(&partial, &done).map_err(storage)?;
        let saved = self.store.conn().map_err(storage).and_then(|conn| {
            let bytes = i64::try_from(size).unwrap_or(i64::MAX);
            conn.execute(
                "UPDATE downloads SET file = ?2, size = ?3, received = ?3, source = NULL
                 WHERE id = ?1",
                (download.id, &name, bytes),
            )
            .map_err(storage)
        });
        if let Err(error) = saved {
            // Sigue incompleta: al reintentar se busca con su nombre de antes.
            let _ = fs::rename(&done, &partial);
            return Err(error);
        }
        Ok((name, size))
    }

    fn discard(&self, download: &Download) -> Result<(), DownloadError> {
        let folder = self.folder(download)?;
        if download.state != DownloadState::Done {
            absent(fs::remove_file(folder.join(partial_name(&download.file))))?;
        }
        if download.folder.is_none() {
            let subtitles = subtitles_name(download.episode.as_ref());
            absent(fs::remove_file(folder.join(subtitles)))?;
            if !self.shared(download)? {
                absent(fs::remove_file(folder.join(POSTER)))?;
            }
            // Solo si queda vacía.
            let _ = fs::remove_dir(&folder);
        }
        self.remove_row(download.id)
    }

    fn delete(&self, download: &Download) -> Result<(), DownloadError> {
        // `folder` solo da una carpeta con un id de IMDb dentro de `download`.
        if download.folder.is_some() || self.file(download).is_none() {
            return self.discard(download);
        }
        if download.episode.is_some() {
            // La carpeta es de toda la serie.
            absent(fs::remove_file(self.folder(download)?.join(&download.file)))?;
            return self.discard(download);
        }
        absent(fs::remove_dir_all(self.folder(download)?))?;
        self.remove_row(download.id)
    }

    fn file(&self, download: &Download) -> Option<PathBuf> {
        if download.state != DownloadState::Done {
            return None;
        }
        let file = self.folder(download).ok()?.join(&download.file);
        file.is_file().then_some(file)
    }

    fn open(&self, download: &Download) -> Result<Box<dyn MediaSource>, DownloadError> {
        let name = match download.state {
            DownloadState::Done => download.file.clone(),
            _ => partial_name(&download.file),
        };
        let path = self.folder(download)?.join(name);
        // `File` comparte también el cambio de nombre: al terminar, la lectura sigue (AD-194).
        let file = fs::File::open(path).map_err(storage)?;
        let size = file.metadata().map_err(storage)?.len();
        Ok(Box::new(FileSource { file, size }))
    }

    fn keep(&self, download: &Download, extras: &Extras) -> Result<(), DownloadError> {
        let folder = self.folder(download)?;
        if let Some(poster) = &extras.poster {
            fs::write(folder.join(POSTER), poster).map_err(storage)?;
        }
        if !extras.subtitles.is_empty() {
            let saved: Vec<_> = (extras.subtitles.iter().cloned())
                .map(|ExternalSubtitle { text, lang, title }| SavedSubtitle { lang, title, text })
                .collect();
            let json = serde_json::to_vec(&saved).map_err(storage)?;
            fs::write(folder.join(subtitles_name(download.episode.as_ref())), json)
                .map_err(storage)?;
        }
        Ok(())
    }

    fn extras(&self, download: &Download) -> Extras {
        let Ok(folder) = self.folder(download) else {
            return Extras::default();
        };
        if download.folder.is_some() {
            return Extras::default();
        }
        let saved: Vec<SavedSubtitle> =
            fs::read(folder.join(subtitles_name(download.episode.as_ref())))
                .ok()
                .and_then(|json| {
                    serde_json::from_slice(&json)
                        .inspect_err(
                            |error| tracing::warn!(%error, "subtítulos guardados ilegibles"),
                        )
                        .ok()
                })
                .unwrap_or_default();
        Extras {
            poster: fs::read(folder.join(POSTER)).ok(),
            subtitles: (saved.into_iter())
                .map(|SavedSubtitle { lang, title, text }| ExternalSubtitle { text, lang, title })
                .collect(),
        }
    }

    fn same_volume(&self, first: Option<&Path>, second: Option<&Path>) -> bool {
        if first == second {
            return true;
        }
        let volume = |folder: Option<&Path>| {
            let dir = folder.or_else(|| self.dir.parent())?;
            crate::locations::disk_of(dir).ok().map(|(id, _)| id)
        };
        let (first, second) = (volume(first), volume(second));
        first.is_some() && first == second
    }

    fn free_space(&self, folder: Option<&Path>) -> Option<u64> {
        // `download` puede no existir todavía: su carpeta sí.
        let dir = folder.or_else(|| self.dir.parent())?;
        fs4::available_space(dir)
            .inspect_err(|error| tracing::warn!(%error, "no se pudo saber el espacio libre"))
            .ok()
    }
}

/// Las descargas sin terminar que había en la lista antes de borrar todos los datos.
pub(crate) struct Unfinished(Vec<UnfinishedFile>);

struct UnfinishedFile {
    imdb: String,
    /// Carpeta que eligió la persona.
    folder: Option<PathBuf>,
    file: String,
}

impl Unfinished {
    /// Sin poder leerla, o en una base anterior a las descargas, es como si estuviera vacía.
    pub(crate) fn read(conn: &Connection) -> Self {
        let read = || -> rusqlite::Result<Vec<UnfinishedFile>> {
            let mut stmt =
                conn.prepare("SELECT imdb, folder, file FROM downloads WHERE source IS NOT NULL")?;
            let rows = stmt.query_map([], |row| {
                Ok(UnfinishedFile {
                    imdb: row.get(0)?,
                    folder: row.get::<_, Option<String>>(1)?.map(PathBuf::from),
                    file: row.get(2)?,
                })
            })?;
            rows.collect()
        };
        Self(read().unwrap_or_default())
    }

    /// Borra sus archivos, en la carpeta elegida o dentro de `films`. Devuelve qué pasó con cada
    /// uno.
    pub(crate) fn remove(&self, films: &Path) -> Vec<(PathBuf, io::Result<()>)> {
        let mut gone = Vec::new();
        let plain = |file: &str| Path::new(file).file_name() == Some(file.as_ref());
        for of in self.0.iter().filter(|of| plain(&of.file)) {
            let ours = checked(&of.imdb).ok().map(|imdb| films.join(imdb));
            let Some(dir) = of.folder.as_ref().or(ours.as_ref()) else {
                continue;
            };
            let path = dir.join(partial_name(&of.file));
            let done = fs::remove_file(&path);
            gone.push((path, done));
            if of.folder.is_none() {
                drop_extras(dir);
            }
        }
        gone
    }
}

/// Si en `dir` solo queda lo que se guarda junto a un vídeo, lo borra con la carpeta.
fn drop_extras(dir: &Path) {
    let extra =
        |name: &str| name == POSTER || (name.starts_with("subtitulos") && name.ends_with(".json"));
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let names: Vec<_> = entries.flatten().map(|entry| entry.file_name()).collect();
    if names.iter().all(|name| name.to_str().is_some_and(extra)) {
        for name in names {
            let _ = fs::remove_file(dir.join(name));
        }
        // Solo si quedó vacía.
        let _ = fs::remove_dir(dir);
    }
}

/// Lee una fila de `list`.
fn read(row: &Row<'_>) -> rusqlite::Result<Download> {
    let id: String = row.get(2)?;
    let bytes = |value: i64| u64::try_from(value).unwrap_or(0);
    let done: bool = row.get(10)?;
    let episode = match (row.get(11)?, row.get(12)?) {
        (Some(season), Some(number)) => Some(DownloadedEpisode {
            season,
            number,
            name: row.get::<_, Option<String>>(13)?.unwrap_or_default(),
        }),
        _ => None,
    };
    Ok(Download {
        id: row.get(0)?,
        imdb: row.get(1)?,
        title: SavedTitle {
            kind: match episode {
                Some(_) => TitleKind::Series,
                None => TitleKind::Movie,
            },
            id: id
                .parse()
                .map_err(|error| Error::FromSqlConversionFailure(2, Type::Text, Box::new(error)))?,
            name: row.get(3)?,
            poster: row.get(5)?,
        },
        episode,
        detail: row.get(14)?,
        year: row.get(4)?,
        folder: row.get::<_, Option<String>>(6)?.map(PathBuf::from),
        file: row.get(7)?,
        size: row.get::<_, Option<i64>>(8)?.map(bytes),
        received: bytes(row.get(9)?),
        state: if done {
            DownloadState::Done
        } else {
            DownloadState::Paused(None)
        },
    })
}

/// El id de IMDb nombra una carpeta: solo `tt` y cifras.
pub(crate) fn checked(imdb: &str) -> Result<&str, DownloadError> {
    let digits = imdb.strip_prefix("tt").unwrap_or_default();
    if (1..=20).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) {
        Ok(imdb)
    } else {
        Err(storage("el identificador de IMDb no es válido"))
    }
}

/// Título y año, sin lo que algún sistema no admite en un nombre de archivo.
fn file_name(title: &str, year: Option<u16>) -> String {
    let clean: String = title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let words: Vec<_> = clean.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(MAX_NAME).collect();
    let name = name.trim_matches(['.', ' ']);
    let name = if name.is_empty() { "Película" } else { name };
    match year {
        Some(year) => format!("{name} ({year})"),
        None => name.to_owned(),
    }
}

fn partial_name(file: &str) -> String {
    format!("{file}.{PARTIAL}")
}

/// `name`, o con un número si en `dir` ya hay un archivo que se llama así, con la extensión que
/// sea (CA-141.3). Los que tengan la extensión `except` no cuentan.
fn free_name(dir: &Path, name: &str, except: &str) -> Result<String, DownloadError> {
    let mut taken = Vec::new();
    for entry in fs::read_dir(dir).map_err(storage)? {
        let path = PathBuf::from(entry.map_err(storage)?.file_name());
        let skip = !except.is_empty() && path.extension().is_some_and(|of| of == except);
        if let Some(stem) = path.file_stem().filter(|_| !skip) {
            // Windows y macOS no distinguen mayúsculas.
            taken.push(stem.to_string_lossy().to_lowercase());
        }
    }
    (1..)
        .map(|n| match n {
            1 => name.to_owned(),
            n => format!("{name} ({n})"),
        })
        .find(|name| !taken.contains(&name.to_lowercase()))
        .ok_or_else(|| storage("sin nombre libre"))
}

/// La extensión que corresponde a lo que hay dentro: ni el torrent ni el servidor la aseguran.
fn extension_of(path: &Path) -> std::io::Result<&'static str> {
    let mut start = Vec::new();
    fs::File::open(path)?.take(200).read_to_end(&mut start)?;
    let sync = |at: usize| start.get(at) == Some(&0x47);
    Ok(match start.as_slice() {
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "mp4",
        [b'R', b'I', b'F', b'F', ..] => "avi",
        _ if sync(0) && sync(188) => "ts",
        _ if sync(4) && sync(196) => "m2ts",
        // También el de Matroska y WebM. El reproductor mira el contenido, no el nombre.
        _ => "mkv",
    })
}

/// Que ya no estuviera lo que se borra no es un fallo.
fn absent(removed: io::Result<()>) -> Result<(), DownloadError> {
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(storage(error)),
        _ => Ok(()),
    }
}

fn storage(error: impl std::fmt::Display) -> DownloadError {
    DownloadError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("vttvbox-download-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn shelf(&self) -> DiskDownloads {
            let store = SqliteStore::open(&self.0.join("datos.db")).unwrap();
            DiskDownloads::new(
                Arc::new(store),
                self.0.join("download"),
                Some(self.0.join("portable")),
            )
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn film(folder: Option<PathBuf>) -> NewDownload {
        NewDownload {
            imdb: "tt0063350".into(),
            title: SavedTitle {
                kind: TitleKind::Movie,
                id: 10331,
                name: "El faro: ¿último?".into(),
                poster: Some("cartel".into()),
            },
            episode: None,
            detail: None,
            year: Some(1968),
            size: Some(9),
            source: StreamSource::Url("https://ejemplo.test/v?clave=secreta".into()),
            folder,
        }
    }

    #[test]
    fn a_download_retains_its_source_details_and_rejects_unavailable_folders() {
        let temp = Temp::new("download-details");
        let shelf = temp.shelf();
        let mut movie = film(Some(temp.0.join("desconectada")));
        assert!(matches!(shelf.add(&movie), Err(DownloadError::Storage(_))));
        movie.folder = Some("relativa".into());
        assert!(matches!(shelf.add(&movie), Err(DownloadError::Storage(_))));
        movie.folder = None;
        movie.detail = Some("1080p · Latino".into());
        let saved = shelf.add(&movie).unwrap();
        drop(shelf);
        let reopened = temp.shelf().list().unwrap();
        assert_eq!(reopened[0].id, saved.id);
        assert_eq!(reopened[0].detail, movie.detail);
    }

    /// CA-141.2, CA-141.11 y CA-141.13: carpeta con el id, `.part` hasta el final y sigue ahí al
    /// volver a abrir, sin la fuente.
    #[test]
    fn a_film_stays_partial_until_finished_and_then_forgets_its_source() {
        let temp = Temp::new("finish");
        let shelf = temp.shelf();
        let film = film(None);
        let added = shelf.add(&film).unwrap();
        let folder = temp.0.join("download").join("tt0063350");
        let partial = shelf.partial(&added).unwrap();
        assert_eq!(partial, folder.join("El faro ¿último (1968).part"));
        assert_eq!(shelf.source(added.id).unwrap(), film.source);
        shelf.save(added.id, 4, Some(9)).unwrap();
        assert_eq!(temp.shelf().list().unwrap()[0].received, 4);

        fs::write(&partial, b"\0\0\0 ftyp-").unwrap();
        let (name, size) = shelf.finish(&added).unwrap();
        assert_eq!((name.as_str(), size), ("El faro ¿último (1968).mp4", 9));
        assert!(folder.join(&name).is_file() && !partial.exists());
        assert!(shelf.source(added.id).is_err());
        let saved = &temp.shelf().list().unwrap()[0];
        assert_eq!((&saved.state, &saved.file), (&DownloadState::Done, &name));
    }

    /// CA-142.2, CA-142.3, CA-142.7 y CA-142.8: se abre con lo guardado, borrarla quita solo su
    /// carpeta, y sin su archivo se quita de la lista sin borrar lo demás.
    #[test]
    fn a_finished_film_opens_with_its_extras_and_deletes_only_its_folder() {
        let temp = Temp::new("watch");
        let shelf = temp.shelf();
        let finished = || {
            let mut film = shelf.add(&film(None)).unwrap();
            fs::write(shelf.partial(&film).unwrap(), b"\0\0\0 ftyp-").unwrap();
            let extras = Extras {
                poster: Some(b"foto".to_vec()),
                subtitles: vec![ExternalSubtitle {
                    text: "Hola".into(),
                    lang: Some("spa".into()),
                    title: None,
                }],
            };
            shelf.keep(&film, &extras).unwrap();
            // CA-143.7: una lectura abierta antes de terminar sigue después del cambio de nombre.
            let mut early = shelf.open(&film).unwrap();
            film.file = shelf.finish(&film).unwrap().0;
            film.state = DownloadState::Done;
            assert_eq!(shelf.extras(&film), extras);
            assert_eq!(early.read(&mut [0; 9]).unwrap(), 9);
            film
        };
        let film = finished();
        let mut source = shelf.open(&film).unwrap();
        assert_eq!((source.size(), source.seek(4).unwrap()), (Some(9), 4));
        let mut start = [0; 4];
        assert_eq!(source.read(&mut start).unwrap(), 4);
        assert_eq!(&start, b"ftyp");
        drop(source);

        let other = temp.0.join("download").join("tt1");
        fs::create_dir_all(&other).unwrap();
        let folder = temp.0.join("download").join("tt0063350");
        shelf.delete(&film).unwrap();
        assert!(!folder.exists() && other.is_dir());
        assert!(shelf.list().unwrap().is_empty());

        let film = finished();
        let renamed = folder.join("otro nombre.mp4");
        fs::rename(shelf.file(&film).unwrap(), &renamed).unwrap();
        assert!(shelf.file(&film).is_none() && shelf.open(&film).is_err());
        shelf.delete(&film).unwrap();
        assert!(renamed.is_file() && shelf.list().unwrap().is_empty());
    }

    /// HU-193: quitar una película completa no toca la otra, ni el vídeo de una carpeta propia.
    #[test]
    fn removing_a_film_keeps_the_other_one_and_videos_in_own_folders() {
        let temp = Temp::new("remove-one");
        let shelf = temp.shelf();
        let own = temp.0.join("mias");
        fs::create_dir_all(&own).unwrap();
        let finished = |imdb: &str, folder: Option<PathBuf>| {
            let mut new = film(folder);
            new.imdb = imdb.into();
            let mut added = shelf.add(&new).unwrap();
            fs::write(shelf.partial(&added).unwrap(), b"\0\0\0 ftyp-").unwrap();
            added.file = shelf.finish(&added).unwrap().0;
            added.state = DownloadState::Done;
            added
        };
        let first = finished("tt0063350", None);
        let second = finished("tt0000001", None);
        let kept = finished("tt0000002", Some(own.clone()));
        let video = shelf.file(&kept).unwrap();

        shelf.delete(&first).unwrap();
        assert!(shelf.file(&first).is_none() && shelf.file(&second).is_some());
        shelf.delete(&kept).unwrap();
        assert!(video.is_file());
        let left: Vec<_> = shelf.list().unwrap().into_iter().map(|of| of.id).collect();
        assert_eq!(left, [second.id]);
    }

    /// CA-138.1 y CA-138.6: los episodios comparten carpeta y póster, y borrar uno deja los demás.
    #[test]
    fn deleting_an_episode_leaves_the_others() {
        let temp = Temp::new("series");
        let shelf = temp.shelf();
        let finished = |number| {
            let mut new = film(None);
            new.title.kind = TitleKind::Series;
            new.episode = Some(DownloadedEpisode {
                season: 1,
                number,
                name: format!("Episodio {number}"),
            });
            let mut added = shelf.add(&new).unwrap();
            fs::write(shelf.partial(&added).unwrap(), b"\0\0\0 ftyp-").unwrap();
            let extras = Extras {
                poster: Some(b"foto".to_vec()),
                subtitles: vec![ExternalSubtitle {
                    text: number.to_string(),
                    lang: None,
                    title: None,
                }],
            };
            shelf.keep(&added, &extras).unwrap();
            added.file = shelf.finish(&added).unwrap().0;
            added.state = DownloadState::Done;
            added
        };
        let (first, second) = (finished(1), finished(2));
        assert_eq!(first.file, "El faro ¿último (1968) S01E01.mp4");
        assert_eq!(
            shelf.list().unwrap(),
            [first.clone(), second.clone()].map(|of| Download {
                size: Some(9),
                received: 9,
                ..of
            })
        );
        shelf.delete(&first).unwrap();
        let folder = temp.0.join("download").join("tt0063350");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
        let left = shelf.extras(&second);
        assert_eq!(
            (left.subtitles[0].text.as_str(), left.poster.is_some()),
            ("2", true)
        );
        shelf.delete(&second).unwrap();
        assert!(!folder.exists());
    }

    /// CA-141.3 y CA-141.10: no pisa lo que haya y, al cancelar, borra solo lo suyo.
    #[test]
    fn a_chosen_folder_keeps_every_other_file() {
        let temp = Temp::new("chosen");
        let shelf = temp.shelf();
        let folder = temp.0.join("Mis películas");
        fs::create_dir_all(&folder).unwrap();
        let theirs = folder.join("el faro ¿último (1968).avi");
        fs::write(&theirs, "suyo").unwrap();
        let added = shelf.add(&film(Some(folder.clone()))).unwrap();
        assert_eq!(added.file, "El faro ¿último (1968) (2)");
        shelf.discard(&added).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "suyo");
        assert!(shelf.list().unwrap().is_empty());
    }

    /// AD-193: tras cambiar de modo se encuentra lo que quedó en el otro.
    #[test]
    fn a_film_of_the_other_mode_is_found_where_it_was() {
        let temp = Temp::new("portable");
        let shelf = temp.shelf();
        let added = shelf.add(&film(None)).unwrap();
        fs::rename(temp.0.join("download"), temp.0.join("portable")).unwrap();
        let partial = shelf.partial(&added).unwrap();
        assert!(partial.starts_with(temp.0.join("portable")) && partial.is_file());
    }

    #[test]
    fn only_an_imdb_id_can_name_a_folder() {
        for bad in ["", "tt", "..", "tt1/..", "tt1a", "nm0000001"] {
            assert!(checked(bad).is_err(), "{bad}");
        }
        assert_eq!(checked("tt0063350"), Ok("tt0063350"));
    }
}
