//! Dónde guarda la aplicación cada cosa: la única fuente de sus rutas (AD-141 a AD-144).

use crate::downloads::{Unfinished, checked};
use crate::{DiskDownloads, SqliteStore, profiles};
use application::{Disk, Places, Stalled, StorageError, StoragePlaces, Unwiped, Usage};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Carpeta de la aplicación dentro de las del sistema.
pub(crate) const APP_DIR: &str = "vttvBox";
/// Archivo de la base de datos.
pub(crate) const DB_FILE: &str = "vttvbox.db";
/// Carpeta junto al ejecutable: si existe, la aplicación es portable.
const PORTABLE_DIR: &str = "vttvBox-datos";
/// Dentro de la carpeta portable: no usarla, aunque exista.
const OFF: &str = "no-portable";
/// El próximo arranque trae los datos del otro sitio. Está en la carpeta portable y en la de datos
/// del equipo, con el mismo texto: si no coinciden, se pidió en otro equipo (AD-144).
const BRING: &str = "traer-datos";
/// Subcarpeta que se crea en la carpeta elegida para lo descargado.
const DOWNLOADS_DIR: &str = "vttvBox-descargas";
/// Señala que esa subcarpeta la creó la aplicación. Sin él no se usa: su contenido se borra solo.
const OURS: &str = "vttvBox.txt";
const OURS_TEXT: &str =
    "vttvBox guarda aquí imágenes y vídeo temporal, y los borra solo. No guardes nada aquí.\n";
const IMAGES: &str = "images";
/// Películas que la persona pidió guardar. Va con los datos: no se borra sola (AD-193).
const FILMS: &str = "download";
const TORRENTS: &str = "torrents";
/// Carpeta elegida para lo descargado, en la tabla de preferencias.
const DOWNLOADS_KEY: &str = "downloads_dir";
/// Última carpeta de torrents usada, en la tabla de preferencias.
const TORRENTS_KEY: &str = "torrents_dir";
/// En la tabla de preferencias: el próximo arranque borra todo antes de abrir nada. Guarda la
/// carpeta de lo descargado que estaba en uso, y desaparece con la base de datos (AD-184).
const WIPE_KEY: &str = "wipe_downloads";
/// Si ese borrado incluye las películas y series descargadas. Se escribe en cada petición.
const WIPE_FILMS_KEY: &str = "wipe_films";

/// Las carpetas que ofrece el equipo. No crea ni lee nada hasta [`Locations::prepare`].
#[derive(Clone)]
pub struct Locations {
    data: Option<PathBuf>,
    cache: Option<PathBuf>,
    /// La carpeta portable, exista o no.
    portable: Option<PathBuf>,
}

/// Las carpetas que se usan en esta sesión.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// Carpeta de la base de datos.
    data: PathBuf,
    /// Carpeta por defecto de lo que se puede volver a descargar.
    cache: PathBuf,
    portable: bool,
    /// No se pudieron traer los datos y se usan los de antes.
    copy_failed: bool,
    /// Lo que quedó sin borrar de un borrado pedido.
    unwiped: Option<Unwiped>,
}

/// Cambio de modo pedido y sin terminar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    No,
    Here,
    /// Se pidió en otro equipo, y espera a que se abra allí.
    Elsewhere,
}

impl Session {
    /// Archivo de la base de datos.
    pub fn database(&self) -> PathBuf {
        self.data.join(DB_FILE)
    }

    /// Carpeta del último Inicio.
    pub fn homes(&self) -> PathBuf {
        self.cache.clone()
    }

    /// Carpeta de los torrents si no se pudo leer la elegida.
    pub fn default_torrents(&self) -> PathBuf {
        self.cache.join(TORRENTS)
    }
}

impl Locations {
    /// Las de este equipo: `%LOCALAPPDATA%` en Windows, `~/Library` en macOS y las de XDG en el
    /// resto.
    pub fn detect() -> Self {
        let env = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let (data, cache) = system_dirs(std::env::consts::OS, env);
        // shortcut: dentro de un .app o de un AppImage no se puede escribir junto al ejecutable;
        // usar la carpeta que contiene el paquete cuando se publique alguno.
        let portable = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.join(PORTABLE_DIR)));
        Self {
            data,
            cache,
            portable,
        }
    }

    fn system(&self) -> Option<Session> {
        Some(Session {
            data: self.data.clone()?,
            cache: self.cache.clone()?,
            portable: false,
            copy_failed: false,
            unwiped: None,
        })
    }

    fn beside(&self) -> Option<Session> {
        let dir = self.portable.clone()?;
        Some(Session {
            data: dir.clone(),
            cache: dir,
            portable: true,
            copy_failed: false,
            unwiped: None,
        })
    }

    fn pending(&self) -> Pending {
        let Some(mark) = self.portable.as_ref().map(|dir| dir.join(BRING)) else {
            return Pending::No;
        };
        if !mark.exists() {
            return Pending::No;
        }
        let read = |path: &Path| fs::read_to_string(path).ok();
        let here = self.data.as_ref().and_then(|dir| read(&dir.join(BRING)));
        if here.is_some() && here == read(&mark) {
            Pending::Here
        } else {
            Pending::Elsewhere
        }
    }

    /// Si el próximo arranque en este equipo será portable.
    fn portable_next(&self) -> bool {
        let asked = self
            .portable
            .as_ref()
            .is_some_and(|dir| dir.is_dir() && !dir.join(OFF).exists());
        // Lo pedido en otro equipo no se aplica aquí: sigue el modo de antes.
        asked != (self.pending() == Pending::Elsewhere)
    }

    /// Quita la marca del equipo, y su carpeta si solo tenía eso.
    fn forget_request(&self) {
        if let Some(dir) = &self.data {
            let _ = remove(&dir.join(BRING));
            let _ = fs::remove_dir(dir);
        }
    }

    /// Decide las carpetas de esta sesión y termina el cambio que se hubiera pedido. Hay que
    /// llamarla antes de abrir la base de datos. `None` si el sistema no da ninguna.
    pub fn prepare(&self) -> Option<Session> {
        let (chosen, other) = if self.portable_next() {
            (self.beside(), self.system())
        } else {
            (self.system(), self.beside())
        };
        let mark = self.portable.as_ref().map(|dir| dir.join(BRING));
        let mark = mark.filter(|_| self.pending() == Pending::Here);
        let mut session = match (mark, chosen, other) {
            (Some(mark), Some(to), Some(from)) => {
                match bring(&from.database(), &to.database(), &mark) {
                    Ok(()) => {
                        self.forget_request();
                        to
                    }
                    // Mejor los datos de siempre que ninguno; se reintenta al volver a abrir.
                    Err(error) => {
                        tracing::error!(%error, "no se pudieron traer los datos");
                        Session {
                            copy_failed: true,
                            ..from
                        }
                    }
                }
            }
            (_, chosen, _) => chosen?,
        };
        session.unwiped = self.wipe(&session);
        // El último Inicio del proveedor que se retiró (AD-168).
        for dir in [&session.data, &session.cache] {
            let _ = fs::remove_file(dir.join("home-cinemeta.json"));
        }
        if session.data != session.cache {
            split(&session);
        }
        Some(session)
    }

    /// Borra todos los datos de `session` si se pidió. Devuelve lo que no se pudo borrar.
    fn wipe(&self, session: &Session) -> Option<Unwiped> {
        let db = session.database();
        let conn = db.exists().then(|| open(&db).ok()).flatten()?;
        let saved = |key| saved_dir(&conn, key);
        let used = saved(WIPE_KEY)?;
        let (chosen, torrents) = (saved(DOWNLOADS_KEY), saved(TORRENTS_KEY));
        let films = saved(WIPE_FILMS_KEY).is_some();
        let unfinished = Unfinished::read(&conn);
        drop(conn);
        if let Err(error) = set_aside(&db, &session.data.join(format!("{DB_FILE}.tmp"))) {
            tracing::error!(%error, "no se pudieron borrar los datos");
            // La petición no se queda: en otro arranque borraría datos nuevos.
            let forgotten = open(&db).and_then(|conn| {
                conn.execute("DELETE FROM settings WHERE key = ?1", [WIPE_KEY])
                    .map_err(failed)
            });
            if let Err(error) = forgotten {
                tracing::error!(%error, "no se pudo retirar la petición de borrado");
            }
            return Some(Unwiped::Everything);
        }
        let mut left = Vec::new();
        let mut check = |path: PathBuf, result: io::Result<()>| {
            if let Err(error) = result
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(%error, "quedó un archivo sin borrar");
                left.push(path);
            }
        };
        let mut dirs = vec![&session.data];
        if session.cache != session.data {
            dirs.push(&session.cache);
        }
        for dir in dirs {
            for path in entries_in(dir, is_ours) {
                let done = remove(&path);
                check(path, done);
            }
            for path in [dir.join(IMAGES), dir.join(TORRENTS)] {
                let done = fs::remove_dir_all(&path);
                check(path, done);
            }
        }
        // Sin la lista, lo que quedó a medias no se puede continuar ni ver.
        for (path, done) in unfinished.remove(&session.data.join(FILMS)) {
            check(path, done);
        }
        if films {
            let dir = session.data.join(FILMS);
            for path in entries_in(&dir, |name| checked(name).is_ok()) {
                let done = fs::remove_dir_all(&path);
                check(path, done);
            }
            // Con algo dentro, la carpeta se queda.
            let _ = fs::remove_dir(&dir);
        }
        // La elegida puede ser otra que la que estaba en uso, si aún no se había reiniciado.
        let chosen = chosen.map(|dir| dir.join(DOWNLOADS_DIR));
        for dir in chosen
            .into_iter()
            .chain([used])
            .filter(|dir| is_downloads(dir))
        {
            for path in [dir.join(IMAGES), dir.join(TORRENTS)] {
                let done = fs::remove_dir_all(&path);
                check(path, done);
            }
            // Con archivos ajenos dentro, la carpeta se queda como está.
            if fs::read_dir(&dir).is_ok_and(|entries| entries.count() == 1) {
                let done = remove(&dir.join(OURS)).and_then(|()| fs::remove_dir(&dir));
                check(dir, done);
            }
        }
        if let Some(old) = torrents.filter(|old| self.owns_torrents(old)) {
            let done = fs::remove_dir_all(&old);
            check(old, done);
        }
        left.dedup();
        (!left.is_empty()).then_some(Unwiped::Files(left))
    }

    /// Si `torrents` es una carpeta de vídeo temporal de la aplicación.
    fn owns_torrents(&self, torrents: &Path) -> bool {
        let Some(dir) = torrents.parent().filter(|_| torrents.ends_with(TORRENTS)) else {
            return false;
        };
        let known = [&self.cache, &self.portable];
        known.into_iter().flatten().any(|known| known == dir) || is_downloads(dir)
    }
}

/// La carpeta de datos del modo que no usa `session`.
fn other_dir<'a>(locations: &'a Locations, session: &Session) -> Option<&'a PathBuf> {
    if session.portable {
        locations.data.as_ref()
    } else {
        locations.portable.as_ref()
    }
}

/// Si `dir` es una subcarpeta de lo descargado que creó la aplicación.
fn is_downloads(dir: &Path) -> bool {
    dir.ends_with(DOWNLOADS_DIR) && dir.join(OURS).is_file()
}

/// Una carpeta anotada en las preferencias.
fn saved_dir(conn: &Connection, key: &str) -> Option<PathBuf> {
    let text: String = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .ok()?;
    (!text.is_empty()).then(|| text.into())
}

/// Aparta la base de datos con su diario, o deja las dos cosas como estaban: un diario suelto se
/// aplicaría a la base nueva.
fn set_aside(db: &Path, aside: &Path) -> io::Result<()> {
    remove(aside)?;
    fs::rename(db, aside)?;
    remove(&db.with_file_name(format!("{DB_FILE}-journal"))).inspect_err(|_| {
        let _ = fs::rename(aside, db);
    })
}

/// Lo que hay en `dir` con un nombre que cumple `ours`.
fn entries_in(dir: &Path, ours: fn(&str) -> bool) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.file_name().to_str().is_some_and(ours))
        .map(|entry| entry.path())
        .collect()
}

/// Si `name` es la base de datos apartada, una copia anterior o el último Inicio. Los diarios de
/// SQLite se llaman como su base.
fn is_ours(name: &str) -> bool {
    let name = name.strip_suffix("-journal").unwrap_or(name);
    let number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let between = |start, end| {
        name.strip_prefix(start)
            .and_then(|rest: &str| rest.strip_suffix(end))
            .is_some_and(number)
    };
    name.strip_suffix(".tmp") == Some(DB_FILE)
        || name == "home-tmdb.json"
        || between("vttvbox-anterior-", ".db")
        || between("home-tmdb.", ".tmp")
}

/// Carpeta de datos y carpeta de caché de la aplicación en el sistema `os`.
fn system_dirs(
    os: &str,
    env: impl Fn(&str) -> Option<PathBuf>,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let home = |path: &str| env("HOME").map(|home| home.join(path));
    let (data, cache) = match os {
        "windows" => (env("LOCALAPPDATA"), env("LOCALAPPDATA")),
        "macos" => (home("Library/Application Support"), home("Library/Caches")),
        _ => (
            env("XDG_DATA_HOME").or_else(|| home(".local/share")),
            env("XDG_CACHE_HOME").or_else(|| home(".cache")),
        ),
    };
    let ours = |dir: Option<PathBuf>| dir.map(|dir| dir.join(APP_DIR));
    (ours(data), ours(cache))
}

/// Pasa a la caché lo que las versiones anteriores dejaban junto a los datos. Lo que no se pueda
/// mover se vuelve a descargar.
fn split(session: &Session) {
    for name in [IMAGES, TORRENTS, "home-tmdb.json"] {
        let (old, new) = (session.data.join(name), session.cache.join(name));
        if old.exists() && !new.exists() && fs::create_dir_all(&session.cache).is_ok() {
            let _ = fs::rename(old, new);
        }
    }
}

/// Copia la base de datos `from` a `to` y quita `mark`. Lo que hubiera en `to` se conserva con
/// otro nombre. Si falla, `to` queda como estaba.
fn bring(from: &Path, to: &Path, mark: &Path) -> Result<(), StorageError> {
    if !from.exists() {
        return fs::remove_file(mark).map_err(failed);
    }
    let dir = to.parent().ok_or_else(|| failed("sin carpeta"))?;
    fs::create_dir_all(dir).map_err(failed)?;
    let partial = dir.join(format!("{DB_FILE}.tmp"));
    if partial.exists() {
        fs::remove_file(&partial).map_err(failed)?;
    }
    let target = partial
        .to_str()
        .ok_or_else(|| failed("la ruta no es texto"))?;
    // Una copia completa y coherente, aunque otra ventana tenga abiertos los datos.
    open(from)?
        .execute("VACUUM INTO ?1", [target])
        .map_err(failed)?;

    let mut aside = None;
    if to.exists() {
        // Un cierre a medias deja un diario que SQLite aplicaría a la base nueva.
        let journal = dir.join(format!("{DB_FILE}-journal"));
        if journal.exists() {
            open(to)?
                .query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
                .map_err(failed)?;
            if journal.exists() {
                return Err(failed("hay una escritura sin terminar"));
            }
        }
        let kept = (1..)
            .map(|n| dir.join(format!("vttvbox-anterior-{n}.db")))
            .find(|path| !path.exists())
            .ok_or_else(|| failed("sin nombre libre"))?;
        fs::rename(to, &kept).map_err(failed)?;
        aside = Some(kept);
    }
    let done = fs::rename(&partial, to).and_then(|()| fs::remove_file(mark));
    if let Err(error) = done {
        // Con la marca puesta, el próximo arranque volvería a copiar encima de lo nuevo.
        let _ = fs::remove_file(to);
        if let Some(kept) = aside {
            let _ = fs::rename(kept, to);
        }
        return Err(failed(error));
    }
    Ok(())
}

/// Abre una base de datos que ya existe, sin crearla ni cambiar su esquema.
fn open(path: &Path) -> Result<Connection, StorageError> {
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(failed)?;
    profiles::register_name_collation(&conn).map_err(failed)?;
    Ok(conn)
}

fn failed(error: impl std::fmt::Display) -> StorageError {
    StorageError::Storage(error.to_string())
}

/// Las rutas de esta sesión y las que se eligen para la próxima.
pub struct DiskPlaces {
    locations: Locations,
    session: Session,
    store: Arc<SqliteStore>,
    /// Donde va lo descargado en esta sesión.
    downloads: PathBuf,
    /// Los archivos del programa.
    app: Vec<PathBuf>,
}

impl DiskPlaces {
    /// Lee de `store` la carpeta elegida para lo descargado. Si falta, por ejemplo por un disco
    /// desconectado, esta sesión usa la predeterminada.
    pub fn new(locations: Locations, session: Session, store: Arc<SqliteStore>) -> Self {
        let downloads = downloads(chosen(&store).as_deref(), &session);
        Self {
            locations,
            session,
            store,
            downloads,
            app: Vec::new(),
        }
    }

    /// Indica los archivos del programa, para medirlos (HU-137).
    pub fn with_app(mut self, files: Vec<PathBuf>) -> Self {
        self.app = files;
        self
    }

    /// Lo que pesan la base de datos, sus copias y el último Inicio en cada carpeta, también en la
    /// del otro modo.
    fn data_sizes(&self) -> io::Result<Vec<(PathBuf, u64)>> {
        let mut dirs = vec![self.session.data.clone(), self.session.cache.clone()];
        dirs.extend(self.places().left);
        dirs.sort();
        dirs.dedup();
        dirs.into_iter()
            .map(|dir| {
                let size = weigh(&dir, &|name| is_ours(name) || is_database(name))?;
                Ok((dir, size))
            })
            .collect()
    }

    /// La carpeta de lo descargado en el otro modo: al cambiarlo, las películas no se mueven.
    fn other_films(&self) -> Option<PathBuf> {
        let other = other_dir(&self.locations, &self.session)?;
        Some(other.join(FILMS))
    }

    /// Lo que pesan las películas descargadas de cada modo. Lo ajeno no cuenta.
    fn film_sizes(&self) -> io::Result<Vec<(PathBuf, u64)>> {
        let dirs = [Some(self.session.data.join(FILMS)), self.other_films()];
        let titles =
            (dirs.iter().flatten()).flat_map(|dir| entries_in(dir, |name| checked(name).is_ok()));
        titles
            .map(|dir| weigh_all(&dir).map(|size| (dir, size)))
            .collect()
    }

    /// Lo que pesa cada archivo del programa.
    fn app_sizes(&self) -> io::Result<Vec<(PathBuf, u64)>> {
        if self.app.is_empty() {
            // Sin la lista no se sabe lo que pesa: no es cero.
            return Err(io::Error::other("sin los archivos del programa"));
        }
        (self.app.iter())
            .map(|path| Ok((path.clone(), file_size(path)?)))
            .collect()
    }

    /// Carpeta de las imágenes en esta sesión. Es solo de la aplicación.
    pub fn images(&self) -> PathBuf {
        self.downloads.join(IMAGES)
    }

    /// Carpeta de los torrents en esta sesión. Es solo de la aplicación.
    pub fn torrents(&self) -> PathBuf {
        self.downloads.join(TORRENTS)
    }

    /// Las películas descargadas: las de este modo y, si no están ahí, las del otro.
    pub fn films(&self) -> DiskDownloads {
        DiskDownloads::new(
            self.store.clone(),
            self.session.data.join(FILMS),
            self.other_films(),
        )
    }

    /// Borra el vídeo temporal que quedara en la carpeta de la vez anterior, si era otra. Hay que
    /// llamarla antes de crear el motor de torrents.
    pub fn drop_old_torrents(&self) {
        let now = self.torrents();
        let old = self.store.text(TORRENTS_KEY).ok().flatten();
        let old = old.map(PathBuf::from).filter(|old| *old != now);
        // Se borra entera: solo si consta que es de la aplicación.
        // shortcut: si su disco no está conectado, se queda; guardar varias si llega a pasar.
        if let Some(old) = old.filter(|old| self.locations.owns_torrents(old))
            && let Err(error) = fs::remove_dir_all(&old)
            && error.kind() != io::ErrorKind::NotFound
        {
            // Sin anotar la nueva, se reintenta al volver a abrir.
            tracing::warn!(%error, "no se pudo borrar el vídeo temporal anterior");
            return;
        }
        if let Some(now) = now.to_str()
            && let Err(error) = self.store.save_setting(TORRENTS_KEY, now)
        {
            tracing::warn!(%error, "no se pudo anotar la carpeta del vídeo temporal");
        }
    }
}

/// Donde va lo descargado con esa elección: la predeterminada si la elegida no está.
fn downloads(chosen: Option<&Path>, session: &Session) -> PathBuf {
    chosen
        .map(|dir| dir.join(DOWNLOADS_DIR))
        .filter(|dir| dir.join(OURS).is_file())
        .unwrap_or_else(|| session.cache.clone())
}

fn chosen(store: &SqliteStore) -> Option<PathBuf> {
    store
        .text(DOWNLOADS_KEY)
        .ok()
        .flatten()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

/// Lo que pesan los archivos de `dir` cuyo nombre acepta `ours`, sin entrar en sus carpetas. Lo que
/// no existe, o se borra mientras se mide, no pesa.
fn weigh(dir: &Path, ours: &dyn Fn(&str) -> bool) -> io::Result<u64> {
    let mut sum = 0;
    for entry in present(fs::read_dir(dir))?.into_iter().flatten() {
        let entry = entry?;
        if entry.file_name().to_str().is_some_and(ours) {
            sum += present(file_size(&entry.path()))?.unwrap_or(0);
        }
    }
    Ok(sum)
}

/// Lo que pesa la carpeta `dir` entera. No sigue enlaces.
fn weigh_all(dir: &Path) -> io::Result<u64> {
    let mut sum = 0;
    for entry in present(fs::read_dir(dir))?.into_iter().flatten() {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            sum += weigh_all(&entry.path())?;
        } else if kind.is_file() {
            sum += present(file_size(&entry.path()))?.unwrap_or(0);
        }
    }
    Ok(sum)
}

/// `DirEntry::metadata` puede traer un tamaño atrasado en Windows.
fn file_size(path: &Path) -> io::Result<u64> {
    fs::metadata(path).map(|meta| meta.len())
}

/// `None` si no existe.
fn present<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Reparte lo medido entre los discos donde está.
fn disks(sizes: impl Iterator<Item = (PathBuf, u64)>) -> Vec<Disk> {
    let mut found: Vec<(DiskId, Disk)> = Vec::new();
    for (path, size) in sizes.filter(|(_, size)| *size > 0) {
        let Some((id, name)) = measured(disk_of(&path)) else {
            continue;
        };
        if let Some((_, disk)) = found.iter_mut().find(|(known, _)| *known == id) {
            disk.ours += size;
            continue;
        }
        let space = measured(fs4::statvfs(&path));
        let disk = Disk {
            name,
            ours: size,
            space: space.map(|space| (space.total_space(), space.available_space())),
        };
        found.push((id, disk));
    }
    found.into_iter().map(|(_, disk)| disk).collect()
}

/// Lo que distingue un disco de otro.
#[cfg(windows)]
pub(crate) type DiskId = String;
/// Lo que distingue un disco de otro.
#[cfg(not(windows))]
pub(crate) type DiskId = u64;

/// El disco de `path` y su nombre: la letra, o el recurso compartido.
#[cfg(windows)]
pub(crate) fn disk_of(path: &Path) -> io::Result<(DiskId, String)> {
    use std::path::{Component, Prefix};
    // Resuelve las carpetas que apuntan a otro disco.
    let real = fs::canonicalize(path)?;
    let name = match real.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::VerbatimDisk(letter) | Prefix::Disk(letter) => {
                format!("{}:", char::from(letter).to_ascii_uppercase())
            }
            Prefix::VerbatimUNC(server, share) | Prefix::UNC(server, share) => format!(
                r"\\{}\{}",
                server.to_string_lossy(),
                share.to_string_lossy()
            ),
            _ => prefix.as_os_str().to_string_lossy().into_owned(),
        },
        _ => return Err(io::Error::other("la ruta no dice su disco")),
    };
    Ok((name.clone(), name))
}

/// El disco de `path` y su nombre: la carpeta donde está montado.
#[cfg(not(windows))]
pub(crate) fn disk_of(path: &Path) -> io::Result<(DiskId, String)> {
    use std::os::unix::fs::MetadataExt;
    let real = fs::canonicalize(path)?;
    let id = fs::metadata(&real)?.dev();
    let mount = (real.ancestors())
        .take_while(|dir| fs::metadata(dir).is_ok_and(|meta| meta.dev() == id))
        .last()
        .unwrap_or(&real);
    // En macOS el disco del sistema se reparte entre `/Users`, `/Applications` y otras.
    let system = cfg!(target_os = "macos") && !mount.starts_with("/Volumes");
    let name = if system { Path::new("/") } else { mount };
    Ok((id, name.display().to_string()))
}

/// Si `name` es la base de datos en uso o su diario.
fn is_database(name: &str) -> bool {
    name.strip_suffix("-journal").unwrap_or(name) == DB_FILE
}

/// La medida, o `None` si falló.
fn measured<T, E: std::fmt::Display>(result: Result<T, E>) -> Option<T> {
    result
        .inspect_err(|error| tracing::warn!(%error, "no se pudo medir lo que ocupa la aplicación"))
        .ok()
}

impl StoragePlaces for DiskPlaces {
    fn usage(&self) -> Usage {
        let whole = |dir: PathBuf| weigh_all(&dir).map(|size| vec![(dir, size)]);
        let parts = [
            measured(self.app_sizes()),
            measured(whole(self.images())),
            measured(whole(self.torrents())),
            measured(self.film_sizes()),
            measured(self.data_sizes()),
        ];
        let [app, images, video, films, data] = parts
            .each_ref()
            .map(|part| Some(part.as_ref()?.iter().map(|(_, size)| size).sum()));
        Usage {
            app,
            images,
            video,
            films,
            data,
            contents: measured(self.store.contents()),
            disks: disks(parts.into_iter().flatten().flatten()),
        }
    }

    fn places(&self) -> Places {
        let chosen = chosen(&self.store);
        let changed = downloads(chosen.as_deref(), &self.session) != self.downloads;
        let portable_next = self.locations.portable_next();
        let other = if self.session.portable {
            &self.locations.data
        } else {
            &self.locations.portable
        };
        let left =
            (other.clone()).filter(|dir| *dir != self.session.data && dir.join(DB_FILE).exists());
        // Donde hay archivos que no se podrían borrar ahora: un disco desconectado.
        let used = (self.downloads.ends_with(DOWNLOADS_DIR)).then(|| self.downloads.clone());
        let mut away: Vec<_> = (chosen.iter().map(|dir| dir.join(DOWNLOADS_DIR)))
            .chain(used)
            .filter(|dir| !is_downloads(dir))
            .collect();
        away.dedup();
        let stalled = if self.locations.pending() == Pending::Elsewhere {
            Some(Stalled::OtherComputer)
        } else if self.session.copy_failed && portable_next != self.session.portable {
            Some(Stalled::CopyFailed)
        } else {
            None
        };
        Places {
            data: self.session.data.clone(),
            downloads: self.downloads.clone(),
            portable: self.session.portable,
            portable_next,
            stalled,
            downloads_changed: changed,
            downloads_missing: chosen.is_some() && !changed && self.downloads == self.session.cache,
            downloads_chosen: chosen,
            left,
            away,
            unwiped: self.session.unwiped.clone(),
        }
    }

    fn free_space(&self) -> Option<u64> {
        fs4::available_space(&self.session.data)
            .inspect_err(|error| tracing::warn!(%error, "no se pudo saber el espacio libre"))
            .ok()
    }

    fn set_portable(&self, on: bool) -> Result<(), StorageError> {
        let dir = self
            .locations
            .portable
            .as_ref()
            .ok_or(StorageError::NotWritable)?;
        let (off, mark) = (dir.join(OFF), dir.join(BRING));
        let unwritable = |_| StorageError::NotWritable;
        if on == self.locations.portable_next() {
            return Ok(());
        }
        if on == self.session.portable {
            // Se arrepintió antes de cerrar: no hay nada que traer.
            remove(&mark).map_err(unwritable)?;
            self.locations.forget_request();
        } else {
            fs::create_dir_all(dir).map_err(unwritable)?;
            let data = self.locations.data.as_ref();
            let data = data.ok_or_else(|| failed("sin carpeta del sistema"))?;
            // Distinta en cada petición: basta para no confundir dos equipos.
            let now = std::time::UNIX_EPOCH.elapsed().map_err(failed)?;
            let request = format!("{}-{}", now.as_nanos(), std::process::id());
            fs::create_dir_all(data)
                .and_then(|()| fs::write(data.join(BRING), &request))
                .map_err(failed)?;
            fs::write(&mark, &request).map_err(unwritable)?;
        }
        if on {
            remove(&off).map_err(unwritable)
        } else if fs::remove_dir(dir).is_ok() {
            // Solo se borra vacía: era la que se creó al activarlo.
            Ok(())
        } else {
            fs::write(&off, "").map_err(unwritable)
        }
    }

    fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError> {
        let Some(dir) = dir else {
            return self.store.save_setting(DOWNLOADS_KEY, "").map_err(failed);
        };
        let text = dir.to_str().ok_or(StorageError::NotWritable)?;
        let ours = dir.join(DOWNLOADS_DIR);
        if ours.exists() && !ours.join(OURS).is_file() {
            return Err(StorageError::Taken);
        }
        fs::create_dir_all(&ours)
            .and_then(|()| fs::write(ours.join(OURS), OURS_TEXT))
            .map_err(|_| StorageError::NotWritable)?;
        self.store.save_setting(DOWNLOADS_KEY, text).map_err(failed)
    }

    fn request_wipe(&self, films: bool) -> Result<(), StorageError> {
        if self.locations.portable_next() != self.session.portable {
            self.set_portable(self.session.portable)?;
        }
        // Una ruta que no es texto no se puede anotar: su carpeta se queda.
        let used = self.downloads.to_str().unwrap_or(".");
        let films = if films { "1" } else { "" };
        self.store
            .save_setting(WIPE_FILMS_KEY, films)
            .map_err(failed)?;
        self.store.save_setting(WIPE_KEY, used).map_err(failed)
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::addon;
    use application::{AddonStore, ManageProfiles};

    /// Un equipo inventado: su carpeta de datos, la de caché y la del ejecutable.
    struct Machine(PathBuf);

    impl Machine {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("vttvbox-locations-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("app")).unwrap();
            Self(root)
        }

        fn locations(&self) -> Locations {
            Locations {
                data: Some(self.0.join("sistema")),
                cache: Some(self.0.join("sistema")),
                portable: Some(self.0.join("app").join(PORTABLE_DIR)),
            }
        }

        /// Abre la aplicación, como en cada arranque.
        fn start(&self) -> (DiskPlaces, Arc<SqliteStore>) {
            let locations = self.locations();
            let session = locations.prepare().unwrap();
            let store = Arc::new(SqliteStore::open(&session.database()).unwrap());
            (
                DiskPlaces::new(locations, session, store.clone()),
                store.clone(),
            )
        }

        fn portable(&self) -> PathBuf {
            self.0.join("app").join(PORTABLE_DIR)
        }
    }

    impl Drop for Machine {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(store: &SqliteStore) -> Vec<String> {
        let addons = store.list().unwrap();
        addons.into_iter().map(|addon| addon.name).collect()
    }

    #[test]
    fn each_system_gets_its_own_folders() {
        let env = |name: &str| match name {
            "HOME" => Some(PathBuf::from("/casa")),
            "LOCALAPPDATA" => Some(PathBuf::from("/local")),
            _ => None,
        };
        let dirs = |os| system_dirs(os, env);
        let path = |text: &str| Some(PathBuf::from(text));
        assert_eq!(
            dirs("windows"),
            (path("/local/vttvBox"), path("/local/vttvBox"))
        );
        assert_eq!(
            dirs("macos"),
            (
                path("/casa/Library/Application Support/vttvBox"),
                path("/casa/Library/Caches/vttvBox")
            )
        );
        assert_eq!(
            dirs("linux"),
            (
                path("/casa/.local/share/vttvBox"),
                path("/casa/.cache/vttvBox")
            )
        );
        let xdg = |name: &str| Some(PathBuf::from("/xdg").join(name));
        assert_eq!(
            system_dirs("linux", xdg),
            (
                path("/xdg/XDG_DATA_HOME/vttvBox"),
                path("/xdg/XDG_CACHE_HOME/vttvBox")
            )
        );
        assert_eq!(system_dirs("linux", |_| None), (None, None));
    }

    #[test]
    fn the_old_cache_moves_out_of_the_data_folder_and_the_database_stays() {
        let machine = Machine::new("split");
        let locations = Locations {
            cache: Some(machine.0.join("cache")),
            ..machine.locations()
        };
        let data = machine.0.join("sistema");
        fs::create_dir_all(data.join(IMAGES)).unwrap();
        fs::write(data.join(IMAGES).join("a.img"), "x").unwrap();
        fs::write(data.join(DB_FILE), "").unwrap();
        let session = locations.prepare().unwrap();
        assert!(machine.0.join("cache").join(IMAGES).join("a.img").exists());
        assert!(!data.join(IMAGES).exists());
        assert_eq!(session.database(), data.join(DB_FILE));
        assert!(session.database().exists());
    }

    #[test]
    fn a_folder_beside_the_app_makes_it_portable_and_starts_empty() {
        let machine = Machine::new("beside");
        machine.start().1.save(&addon("http://a", "A")).unwrap();
        fs::create_dir(machine.portable()).unwrap();
        let (places, store) = machine.start();
        assert!(names(&store).is_empty());
        let now = places.places();
        assert!(now.portable && now.portable_next);
        assert_eq!(now.data, machine.portable());
        assert_eq!(places.images(), machine.portable().join(IMAGES));
        assert_eq!(places.torrents(), machine.portable().join(TORRENTS));
        assert_eq!(now.left, Some(machine.0.join("sistema")));
    }

    #[test]
    fn switching_both_ways_brings_the_latest_data_and_deletes_nothing() {
        let machine = Machine::new("switch");
        let (places, store) = machine.start();
        assert!(!places.places().portable_next);
        ManageProfiles::new(store.clone()).create("Ana").unwrap();
        places.set_portable(true).unwrap();
        // Lo que se guarda entre pulsar y cerrar también viaja.
        store.save(&addon("http://a", "A")).unwrap();
        assert!(places.places().portable_next && !places.places().portable);
        drop((places, store));

        let (places, store) = machine.start();
        assert!(places.places().portable);
        assert_eq!(names(&store), ["A"]);
        assert_eq!(ManageProfiles::new(store.clone()).list().unwrap().len(), 1);
        store.save(&addon("http://b", "B")).unwrap();
        places.set_portable(false).unwrap();
        drop((places, store));

        let (places, store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(names(&store), ["A", "B"]);
        // Lo que había en el sistema sigue ahí con otro nombre, y no se vuelve a copiar.
        let kept = machine.0.join("sistema").join("vttvbox-anterior-1.db");
        assert_eq!(names(&SqliteStore::open(&kept).unwrap()), ["A"]);
        store.save(&addon("http://c", "C")).unwrap();
        drop((places, store));
        assert_eq!(names(&machine.start().1), ["A", "B", "C"]);
    }

    #[test]
    fn changing_your_mind_before_closing_leaves_everything_as_it_was() {
        let machine = Machine::new("undo");
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.set_portable(true).unwrap();
        places.set_portable(false).unwrap();
        assert!(!machine.portable().exists());
        places.set_portable(true).unwrap();
        drop((places, store));

        let (places, store) = machine.start();
        places.set_portable(false).unwrap();
        places.set_portable(true).unwrap();
        store.save(&addon("http://b", "B")).unwrap();
        drop((places, store));
        assert_eq!(names(&machine.start().1), ["A", "B"]);
    }

    #[test]
    fn data_that_cannot_be_brought_keeps_the_app_where_it_was() {
        let machine = Machine::new("broken");
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.set_portable(true).unwrap();
        drop((places, store));
        // Una carpeta con el nombre del archivo impide escribir la copia.
        let blocked = machine.portable().join(format!("{DB_FILE}.tmp"));
        fs::create_dir(&blocked).unwrap();
        let (places, store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(places.places().stalled, Some(Stalled::CopyFailed));
        assert_eq!(names(&store), ["A"]);
        // Volver atrás cancela el cambio y deja de avisar.
        places.set_portable(false).unwrap();
        assert_eq!(places.places().stalled, None);
        places.set_portable(true).unwrap();
        drop((places, store));
        fs::remove_dir(&blocked).unwrap();
        let now = machine.start().0.places();
        assert!(now.portable && now.stalled.is_none());
    }

    #[test]
    fn a_switch_asked_on_another_computer_waits_for_it() {
        let machine = Machine::new("elsewhere");
        let system = machine.0.join("sistema");
        // El otro equipo tiene las mismas rutas y otros datos.
        let swap = |from: &str, to: &str| {
            fs::rename(&system, machine.0.join(from)).unwrap();
            let _ = fs::rename(machine.0.join(to), &system);
        };
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.set_portable(true).unwrap();
        drop((places, store));
        swap("equipo-1", "equipo-2");

        let (places, store) = machine.start();
        let now = places.places();
        assert!(!now.portable && !now.portable_next);
        assert_eq!(now.stalled, Some(Stalled::OtherComputer));
        store.save(&addon("http://b", "B")).unwrap();
        drop((places, store));
        swap("equipo-2", "equipo-1");

        // En el primero se termina, y ya vale en los dos.
        let (places, store) = machine.start();
        assert!(places.places().portable && places.places().stalled.is_none());
        assert_eq!(names(&store), ["A"]);
        assert!(!system.join(BRING).exists());
        places.set_portable(false).unwrap();
        drop((places, store));
        swap("equipo-1", "equipo-2");

        // Quitarlo tampoco deja los datos en el equipo equivocado.
        let (places, store) = machine.start();
        assert!(places.places().portable && places.places().portable_next);
        assert_eq!(names(&store), ["A"]);
        assert_eq!(
            names(&SqliteStore::open(&system.join(DB_FILE)).unwrap()),
            ["B"]
        );
        // Pedirlo aquí sustituye a lo pedido en el otro.
        places.set_portable(false).unwrap();
        assert_eq!(places.places().stalled, None);
        drop((places, store));
        let (places, store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(names(&store), ["A"]);
    }

    #[test]
    fn undoing_in_portable_mode_leaves_nothing_on_the_computer() {
        let machine = Machine::new("clean");
        fs::create_dir(machine.portable()).unwrap();
        let (places, _store) = machine.start();
        places.set_portable(false).unwrap();
        assert!(machine.0.join("sistema").exists());
        places.set_portable(true).unwrap();
        assert!(!machine.0.join("sistema").exists());
    }

    #[test]
    fn video_left_in_the_previous_folder_is_deleted_and_nothing_else() {
        let machine = Machine::new("video");
        let open = || {
            let (places, store) = machine.start();
            places.drop_old_torrents();
            (places, store)
        };
        // La aplicación se cierra sin apagar el motor.
        let leave = |places: &DiskPlaces| {
            fs::create_dir_all(places.torrents()).unwrap();
            fs::write(places.torrents().join("video"), "x").unwrap();
            places.torrents()
        };
        let disk = machine.0.join("disco");
        fs::create_dir_all(disk.join(TORRENTS)).unwrap();

        let (places, store) = open();
        let first = leave(&places);
        places.set_downloads(Some(&disk)).unwrap();
        drop((places, store));
        let (places, store) = open();
        assert!(!first.exists());
        let second = leave(&places);
        places.set_downloads(None).unwrap();
        places.set_portable(true).unwrap();
        drop((places, store));
        let (places, store) = open();
        assert!(!second.exists() && disk.join(TORRENTS).exists());
        let third = leave(&places);
        places.set_portable(false).unwrap();
        drop((places, store));
        let (places, store) = open();
        assert!(!third.exists());
        // La de esta sesión la limpia el motor.
        let current = leave(&places);
        places.drop_old_torrents();
        assert!(current.exists());

        // Una ruta que no consta como suya no se toca.
        let foreign = [disk.join(TORRENTS), disk.clone()];
        for path in foreign {
            let text = path.to_str().unwrap();
            store.save_setting(TORRENTS_KEY, text).unwrap();
            places.drop_old_torrents();
            assert!(path.exists());
        }
    }

    #[test]
    fn without_permission_beside_the_app_nothing_changes() {
        let machine = Machine::new("denied");
        let (places, _) = machine.start();
        // Un archivo donde iría la carpeta hace fallar la escritura en todos los sistemas.
        fs::write(machine.portable(), "").unwrap();
        assert_eq!(places.set_portable(true), Err(StorageError::NotWritable));
        assert!(!places.places().portable_next);
    }

    #[test]
    fn downloads_go_to_the_chosen_folder_and_come_back() {
        let machine = Machine::new("downloads");
        let disk = machine.0.join("disco");
        fs::create_dir_all(disk.join(IMAGES)).unwrap();
        fs::write(disk.join(IMAGES).join("vacaciones.jpg"), "mía").unwrap();
        let (places, store) = machine.start();
        places.set_downloads(Some(&disk)).unwrap();
        assert!(places.places().downloads_changed);
        // Hasta volver a abrir no se mueve nada.
        assert_eq!(places.images(), machine.0.join("sistema").join(IMAGES));
        drop((places, store));

        let (places, store) = machine.start();
        assert_eq!(places.images(), disk.join(DOWNLOADS_DIR).join(IMAGES));
        assert_eq!(places.torrents(), disk.join(DOWNLOADS_DIR).join(TORRENTS));
        assert!(!places.places().downloads_changed);
        // El motor borra su carpeta entera y las imágenes, lo que no reconocen.
        fs::create_dir_all(places.torrents()).unwrap();
        fs::remove_dir_all(places.torrents()).unwrap();
        let images = crate::DiskImages::new(places.images());
        use application::ImageCache;
        images.set_limit(0);
        assert!(!images.has("https://a.invalid/x"));
        assert_eq!(
            fs::read_to_string(disk.join(IMAGES).join("vacaciones.jpg")).unwrap(),
            "mía"
        );

        places.set_downloads(None).unwrap();
        drop((places, store));
        let (places, _) = machine.start();
        assert_eq!(places.images(), machine.0.join("sistema").join(IMAGES));
    }

    #[test]
    fn a_folder_of_someone_else_is_refused_and_a_missing_one_is_remembered() {
        let machine = Machine::new("taken");
        let (disk, taken) = (machine.0.join("disco"), machine.0.join("ajena"));
        fs::create_dir_all(taken.join(DOWNLOADS_DIR)).unwrap();
        fs::write(taken.join(DOWNLOADS_DIR).join("mío.txt"), "").unwrap();
        let (places, store) = machine.start();
        assert_eq!(places.set_downloads(Some(&taken)), Err(StorageError::Taken));
        assert_eq!(places.places().downloads_chosen, None);
        places.set_downloads(Some(&disk)).unwrap();
        drop((places, store));
        // El disco se desconecta.
        fs::remove_dir_all(&disk).unwrap();
        let (places, _) = machine.start();
        assert_eq!(places.images(), machine.0.join("sistema").join(IMAGES));
        assert!(places.places().downloads_missing);
        // Volver a elegirla la prepara de nuevo.
        let dir = places.places().downloads_chosen.unwrap();
        fs::create_dir_all(&dir).unwrap();
        places.set_downloads(Some(&dir)).unwrap();
        let next = places.places();
        assert!(next.downloads_changed && !next.downloads_missing);
        assert_eq!(places.places().downloads_chosen, Some(disk));
    }

    /// Llena la carpeta de datos con todo lo que la aplicación guarda, y con un archivo ajeno.
    fn fill(dir: &Path) -> Vec<PathBuf> {
        for name in [IMAGES, TORRENTS] {
            fs::create_dir_all(dir.join(name)).unwrap();
            fs::write(dir.join(name).join("x"), "x").unwrap();
        }
        let files = [
            "vttvbox-anterior-1.db",
            "vttvbox-anterior-12.db-journal",
            "home-tmdb.json",
            "home-tmdb.44.tmp",
            "vttvbox.db.tmp",
        ];
        for name in files {
            fs::write(dir.join(name), "x").unwrap();
        }
        for name in ["vttvbox-anterior-mía.db", "notas.txt"] {
            fs::write(dir.join(name), "mía").unwrap();
        }
        (files.iter().chain(&[IMAGES, TORRENTS]))
            .map(|name| dir.join(name))
            .collect()
    }

    #[test]
    fn wiping_leaves_a_new_app_in_the_same_mode_and_keeps_foreign_files() {
        for portable in [false, true] {
            let machine = Machine::new(&format!("wipe-{portable}"));
            if portable {
                // Los datos de la instalación normal no son de esta.
                machine.start().1.save(&addon("http://n", "N")).unwrap();
                fs::create_dir(machine.portable()).unwrap();
            }
            let disk = machine.0.join("disco");
            fs::create_dir_all(&disk).unwrap();
            let (places, store) = machine.start();
            store.save(&addon("http://a", "A")).unwrap();
            ManageProfiles::new(store.clone()).create("Ana").unwrap();
            places.set_downloads(Some(&disk)).unwrap();
            let data = places.places().data;
            let mut ours = fill(&data);
            let downloads = disk.join(DOWNLOADS_DIR);
            for name in [IMAGES, TORRENTS] {
                fs::create_dir_all(downloads.join(name)).unwrap();
            }
            ours.push(downloads);
            // Un cambio de modo pedido no se aplica al borrar.
            places.set_portable(!portable).unwrap();
            places.request_wipe(false).unwrap();
            drop((places, store));

            let (places, store) = machine.start();
            let now = places.places();
            assert_eq!((now.portable, now.portable_next), (portable, portable));
            assert_eq!((now.unwiped, now.downloads_chosen), (None, None));
            assert!(names(&store).is_empty());
            assert!(
                ManageProfiles::new(store.clone())
                    .list()
                    .unwrap()
                    .is_empty()
            );
            for path in ours {
                assert!(!path.exists(), "{}", path.display());
            }
            assert!(data.join("notas.txt").exists() && disk.exists());
            assert!(data.join("vttvbox-anterior-mía.db").exists());
            // Solo se borra una vez.
            store.save(&addon("http://b", "B")).unwrap();
            drop((places, store));
            let (places, store) = machine.start();
            assert_eq!(names(&store), ["B"]);
            if portable {
                let left = places.places().left.unwrap();
                let left = SqliteStore::open(&left.join(DB_FILE)).unwrap();
                assert_eq!(names(&left), ["N"]);
            }
        }
    }

    /// CA-137.1, CA-137.3 y CA-137.4.
    #[test]
    fn usage_adds_up_our_files_and_says_what_it_could_not_measure() {
        let machine = Machine::new("usage");
        let (places, store) = machine.start();
        let empty = places.usage();
        assert_eq!((empty.images, empty.video), (Some(0), Some(0)));
        assert_eq!(empty.app, None, "sin saber qué archivos son");

        let data = places.places().data;
        fill(&data);
        fs::create_dir_all(places.torrents().join("a")).unwrap();
        fs::write(places.torrents().join("a").join("b"), [0; 100]).unwrap();
        // CA-137.8: las descargas de los dos modos, y nada ajeno.
        for (dir, name, size) in [
            (&data, "tt1", 300),
            (&machine.portable(), "tt2", 70),
            (&data, "Mis vídeos", 9),
        ] {
            let dir = dir.join(FILMS).join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("vídeo.mkv"), vec![0; size]).unwrap();
        }
        // Lo que quedó en la carpeta del otro modo también ocupa.
        fs::create_dir_all(machine.portable()).unwrap();
        fs::write(machine.portable().join(DB_FILE), [0; 1000]).unwrap();
        store.save(&addon("http://a", "A")).unwrap();
        for (name, id) in [("Ana", 1), ("Luis", 2)] {
            ManageProfiles::new(store.clone()).create(name).unwrap();
            let conn = store.conn().unwrap();
            for (kind, title) in [("movie", "m1"), ("series", "s1")] {
                conn.execute(
                    "INSERT INTO library_entries (profile_id, list, title_kind, title_id, name)
                     VALUES (?1, 'favorites', ?2, ?3, 'T')",
                    (id, kind, title),
                )
                .unwrap();
            }
            conn.execute(
                "INSERT INTO playback_progress
                    (profile_id, title_kind, title_id, name, position_secs, updated_at_ms)
                 VALUES (?1, 'movie', ?2, 'T', 1, 1)",
                (id, format!("m{id}")),
            )
            .unwrap();
        }
        let exe = machine.0.join("app").join("vttvbox");
        fs::write(&exe, [0; 50]).unwrap();
        let places = places.with_app(vec![exe.clone()]);
        let usage = places.usage();
        assert_eq!(usage.app, Some(50));
        assert_eq!((usage.images, usage.video), (Some(1), Some(101)));
        assert_eq!(usage.films, Some(370));
        // Cinco archivos sueltos de un byte, la base en uso y la del otro modo; los ajenos, no.
        let db = fs::metadata(data.join(DB_FILE)).unwrap().len();
        assert_eq!(usage.data, Some(db + 5 + 1000));
        let expected = application::Contents {
            profiles: 2,
            addons: 1,
            movies: 2,
            series: 1,
        };
        assert_eq!(usage.contents, Some(expected));
        // CA-137.6: todo está en el mismo disco.
        let [disk] = &usage.disks[..] else {
            panic!("{:?}", usage.disks);
        };
        assert_eq!(disk.ours, 50 + 1 + 101 + 370 + db + 5 + 1000);
        let (total, free) = disk.space.unwrap();
        assert!(total >= free && total > disk.ours);
        assert!(!disk.name.is_empty());
        #[cfg(windows)]
        assert!(disk.name.ends_with(':'), "{}", disk.name);

        // Un archivo donde iba una carpeta no se puede recorrer, y eso no es cero.
        fs::remove_dir_all(places.images()).unwrap();
        fs::write(places.images(), "x").unwrap();
        fs::remove_file(exe).unwrap();
        let broken = places.usage();
        assert_eq!((broken.app, broken.images), (None, None));
        assert_eq!(broken.video, Some(101));
    }

    #[test]
    fn a_downloads_folder_with_foreign_files_stays() {
        let machine = Machine::new("wipe-foreign");
        let disk = machine.0.join("disco");
        let (places, store) = machine.start();
        places.set_downloads(Some(&disk)).unwrap();
        let downloads = disk.join(DOWNLOADS_DIR);
        fs::create_dir_all(downloads.join(IMAGES)).unwrap();
        fs::write(downloads.join("mía.txt"), "mía").unwrap();
        places.request_wipe(false).unwrap();
        drop((places, store));
        assert_eq!(machine.start().0.places().unwiped, None);
        assert!(!downloads.join(IMAGES).exists());
        assert!(downloads.join("mía.txt").exists() && downloads.join(OURS).exists());
    }

    /// CA-136.9: lo descargado se queda salvo que se pida, y nunca se va nada ajeno. Vale la última
    /// petición.
    #[test]
    fn downloaded_films_are_wiped_only_when_asked() {
        for asked in [false, true] {
            let machine = Machine::new(&format!("wipe-films-{asked}"));
            let (places, store) = machine.start();
            let films = machine.0.join("sistema").join(FILMS);
            for name in ["tt0063350", "tt1", "Mis vídeos"] {
                fs::create_dir_all(films.join(name)).unwrap();
                fs::write(films.join(name).join("vídeo.mp4"), "v").unwrap();
            }
            let chosen = machine.0.join("elegida").join("tt0063350");
            fs::create_dir_all(&chosen).unwrap();
            places.request_wipe(!asked).unwrap();
            places.request_wipe(asked).unwrap();
            drop((places, store));
            assert_eq!(machine.start().0.places().unwiped, None);
            for name in ["tt0063350", "tt1"] {
                assert_eq!(films.join(name).exists(), !asked);
            }
            assert!(films.join("Mis vídeos").join("vídeo.mp4").exists() && chosen.exists());
        }
    }

    /// CA-136.10: lo que quedó a medias se borra siempre, también en la carpeta que eligió la
    /// persona, y nada más de ella.
    #[test]
    fn unfinished_downloads_are_always_wiped() {
        let machine = Machine::new("wipe-unfinished");
        let (places, store) = machine.start();
        let films = machine.0.join("sistema").join(FILMS);
        let other = machine.portable().join(FILMS);
        let chosen = machine.0.join("elegida");
        for (dir, files) in [
            // Una terminada y otra a medias de la misma serie.
            (
                films.join("tt1"),
                &["a.mkv", "b.part", "poster.jpg", "subtitulos-S01E02.json"][..],
            ),
            // Solo a medias, con lo que se guarda para verla.
            (
                films.join("tt2"),
                &["c.part", "poster.jpg", "subtitulos.json"],
            ),
            // Lo mismo, con algo ajeno.
            (films.join("tt3"), &["d.part", "mía.txt"]),
            // En el otro modo no se borra nada.
            (other.join("tt4"), &["e.part"]),
            (chosen.clone(), &["f.part", "ajena.part", "poster.jpg"]),
        ] {
            fs::create_dir_all(&dir).unwrap();
            for file in files {
                fs::write(dir.join(file), "x").unwrap();
            }
        }
        let folder = chosen.to_str().unwrap();
        let conn = store.conn().unwrap();
        for (imdb, file, folder, source) in [
            ("tt1", "a.mkv", None, None),
            ("tt1", "b", None, Some("{}")),
            ("tt2", "c", None, Some("{}")),
            ("tt3", "d", None, Some("{}")),
            ("tt4", "e", None, Some("{}")),
            ("tt5", "f", Some(folder), Some("{}")),
            // Una fila dañada no sale de su carpeta.
            ("..", "g", None, Some("{}")),
            ("tt1", "../../ajena", None, Some("{}")),
        ] {
            conn.execute(
                "INSERT INTO downloads (imdb, title_id, name, file, folder, source)
                 VALUES (?1, 'm1', 'T', ?2, ?3, ?4)",
                (imdb, file, folder, source),
            )
            .unwrap();
        }
        fs::write(machine.0.join("sistema").join("ajena.part"), "x").unwrap();
        drop(conn);
        places.request_wipe(false).unwrap();
        drop((places, store));
        assert_eq!(machine.start().0.places().unwiped, None);
        let left = |dir: &Path| {
            let mut names: Vec<_> = (fs::read_dir(dir).into_iter().flatten().flatten())
                .map(|entry| entry.file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        assert_eq!(left(&films), ["tt1", "tt3"]);
        assert_eq!(
            left(&films.join("tt1")),
            ["a.mkv", "poster.jpg", "subtitulos-S01E02.json"]
        );
        assert_eq!(left(&films.join("tt3")), ["mía.txt"]);
        assert_eq!(left(&other.join("tt4")), ["e.part"]);
        assert_eq!(left(&chosen), ["ajena.part", "poster.jpg"]);
        assert!(machine.0.join("sistema").join("ajena.part").exists());
    }

    #[test]
    fn data_that_cannot_be_wiped_is_kept_whole_and_not_retried() {
        let machine = Machine::new("wipe-busy");
        let (places, store) = machine.start();
        store.save(&addon("http://a", "A")).unwrap();
        places.request_wipe(false).unwrap();
        drop((places, store));
        let data = machine.0.join("sistema");
        let ours = fill(&data);
        // Una carpeta con el nombre del archivo impide apartar la base de datos.
        let blocked = data.join(format!("{DB_FILE}.tmp"));
        fs::remove_file(&blocked).unwrap();
        fs::create_dir(&blocked).unwrap();
        let (places, store) = machine.start();
        assert_eq!(places.places().unwiped, Some(Unwiped::Everything));
        assert_eq!(names(&store), ["A"]);
        assert!(ours.iter().all(|path| path.exists()));
        drop((places, store));
        fs::remove_dir(&blocked).unwrap();
        let (places, store) = machine.start();
        assert_eq!(places.places().unwiped, None);
        assert_eq!(names(&store), ["A"]);
    }

    /// En Windows, otra ventana con los datos abiertos impide borrarlos.
    #[cfg(target_os = "windows")]
    #[test]
    fn another_window_with_the_data_open_keeps_them() {
        let machine = Machine::new("wipe-window");
        let (places, other) = machine.start();
        other.save(&addon("http://a", "A")).unwrap();
        places.request_wipe(false).unwrap();
        let (places, store) = machine.start();
        assert_eq!(places.places().unwiped, Some(Unwiped::Everything));
        assert_eq!(names(&store), ["A"]);
    }

    #[test]
    fn data_left_beside_the_app_is_reported_in_normal_mode() {
        let machine = Machine::new("left-beside");
        fs::create_dir(machine.portable()).unwrap();
        let (places, store) = machine.start();
        places.set_portable(false).unwrap();
        drop((places, store));
        let (places, _store) = machine.start();
        assert!(!places.places().portable);
        assert_eq!(places.places().left, Some(machine.portable()));
        // Con el cambio pedido siguen ahí, y borrar todo no las toca (CA-136.3).
        places.set_portable(true).unwrap();
        assert_eq!(places.places().left, Some(machine.portable()));
    }

    #[test]
    fn wiping_after_changing_the_folder_cleans_both() {
        let machine = Machine::new("wipe-both");
        let (first, second) = (machine.0.join("uno"), machine.0.join("dos"));
        let (places, store) = machine.start();
        places.set_downloads(Some(&first)).unwrap();
        drop((places, store));
        let (places, store) = machine.start();
        fs::create_dir_all(places.images()).unwrap();
        places.set_downloads(Some(&second)).unwrap();
        assert!(places.places().away.is_empty());
        places.request_wipe(false).unwrap();
        drop((places, store));
        assert_eq!(machine.start().0.places().unwiped, None);
        assert!(!first.join(DOWNLOADS_DIR).exists() && !second.join(DOWNLOADS_DIR).exists());
    }

    #[test]
    fn a_disk_removed_while_open_is_reported() {
        let machine = Machine::new("away");
        let disk = machine.0.join("disco");
        let (places, store) = machine.start();
        places.set_downloads(Some(&disk)).unwrap();
        drop((places, store));
        let (places, _store) = machine.start();
        assert!(places.places().away.is_empty());
        fs::remove_dir_all(&disk).unwrap();
        assert_eq!(places.places().away, [disk.join(DOWNLOADS_DIR)]);
    }

    /// Como en Linux y macOS, donde los datos y la caché van aparte.
    #[test]
    fn wiping_cleans_the_data_and_the_cache_folders_and_says_what_stays() {
        let machine = Machine::new("wipe-split");
        let (data, cache) = (machine.0.join("sistema"), machine.0.join("cache"));
        let start = || {
            let locations = Locations {
                cache: Some(cache.clone()),
                ..machine.locations()
            };
            let session = locations.prepare().unwrap();
            let store = Arc::new(SqliteStore::open(&session.database()).unwrap());
            (DiskPlaces::new(locations, session, store.clone()), store)
        };
        let (places, store) = start();
        store.save(&addon("http://a", "A")).unwrap();
        let ours = [fill(&data), fill(&cache)].concat();
        // Una carpeta con el nombre de un archivo no se deja borrar como tal.
        let stuck = cache.join("vttvbox-anterior-7.db");
        fs::create_dir(&stuck).unwrap();
        places.request_wipe(false).unwrap();
        drop((places, store));
        let (places, store) = start();
        assert!(names(&store).is_empty());
        assert!(ours.iter().all(|path| !path.exists()));
        assert_eq!(places.places().unwiped, Some(Unwiped::Files(vec![stuck])));
    }
}
