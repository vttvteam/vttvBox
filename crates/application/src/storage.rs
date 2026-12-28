//! Dónde se guardan los archivos y cómo cambiarlo (AD-142, AD-143).

use crate::ImageSpace;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Dónde está cada cosa ahora y qué cambia al volver a abrir la aplicación.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// Carpeta de los perfiles, la biblioteca, el progreso y los addons.
    pub data: PathBuf,
    /// Carpeta de las imágenes y el vídeo temporal.
    pub downloads: PathBuf,
    /// Los datos están junto a la aplicación.
    pub portable: bool,
    /// Si lo estarán la próxima vez.
    pub portable_next: bool,
    /// Por qué sigue pendiente un cambio de modo que ya se pidió.
    pub stalled: Option<Stalled>,
    /// Carpeta elegida para lo descargado; `None` es la predeterminada.
    pub downloads_chosen: Option<PathBuf>,
    /// Se eligió otra y falta volver a abrir.
    pub downloads_changed: bool,
    /// La elegida no estaba al abrir y se usa la predeterminada.
    pub downloads_missing: bool,
    /// Carpeta del otro modo, si quedan en ella datos sin usar.
    pub left: Option<PathBuf>,
    /// Carpetas con archivos temporales que ahora no se alcanzan, por un disco desconectado.
    pub away: Vec<PathBuf>,
    /// Qué quedó sin borrar al abrir, si se pidió borrar todo y no se pudo.
    pub unwiped: Option<Unwiped>,
}

/// Lo que no se pudo borrar tras pedir el borrado de todos los datos (AD-184).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwiped {
    /// La base de datos estaba en uso: no se borró nada.
    Everything,
    /// Se borró lo demás y quedan estos archivos o carpetas.
    Files(Vec<PathBuf>),
}

/// Cuánto ocupa la aplicación en el equipo, en bytes. `None` es lo que no se pudo medir.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    /// El programa y la biblioteca del reproductor que lo acompaña.
    pub app: Option<u64>,
    /// Las imágenes de catálogo guardadas.
    pub images: Option<u64>,
    /// El vídeo temporal de los torrents.
    pub video: Option<u64>,
    /// Las películas y series descargadas dentro de la aplicación, también sin terminar.
    pub films: Option<u64>,
    /// La base de datos, sus copias y el último Inicio.
    pub data: Option<u64>,
    /// Qué hay en la base de datos.
    pub contents: Option<Contents>,
    /// Los discos donde hay algo de la aplicación.
    pub disks: Vec<Disk>,
}

/// Un disco con archivos de la aplicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// Como lo llama el sistema: `C:`, `/` o `/media/usb`.
    pub name: String,
    /// Lo que ocupa en él la aplicación, en bytes.
    pub ours: u64,
    /// Capacidad y espacio libre, en bytes; `None` si no se pudo leer.
    pub space: Option<(u64, u64)>,
}

/// Cuántas cosas hay guardadas entre todos los perfiles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Contents {
    /// Perfiles creados.
    pub profiles: u32,
    /// Addons instalados.
    pub addons: u32,
    /// Películas distintas en bibliotecas, colecciones y progreso.
    pub movies: u32,
    /// Series distintas en bibliotecas, colecciones y progreso.
    pub series: u32,
}

/// Por qué no se ha hecho un cambio de modo al abrir la aplicación (AD-144).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stalled {
    /// Falló la copia de los datos. Se reintenta al volver a abrir.
    CopyFailed,
    /// Se pidió en otro equipo y se hará al abrirla allí.
    OtherComputer,
}

/// Error al cambiar dónde se guardan los archivos.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StorageError {
    /// No se puede escribir en esa carpeta.
    #[error("no se puede escribir en esa carpeta")]
    NotWritable,
    /// Ya hay ahí una carpeta con el nombre que usa la aplicación, y no es suya.
    #[error("la carpeta no la creó la aplicación")]
    Taken,
    /// Falló el almacenamiento del dispositivo. Lleva el motivo.
    #[error("no se pudo cambiar dónde se guardan los archivos: {0}")]
    Storage(String),
}

/// Puerto de las carpetas de la aplicación. Los cambios se aplican al volver a abrirla.
pub trait StoragePlaces: Send + Sync {
    /// Las carpetas en uso y las elegidas.
    fn places(&self) -> Places;
    /// Mide lo que ocupa la aplicación. Recorre el disco: puede tardar.
    fn usage(&self) -> Usage;
    /// Pide guardar los datos junto a la aplicación, o en la carpeta del sistema.
    ///
    /// # Errors
    ///
    /// [`StorageError::NotWritable`] si no se puede escribir junto a la aplicación.
    fn set_portable(&self, on: bool) -> Result<(), StorageError>;
    /// Elige dónde va lo descargado; `None` es la carpeta predeterminada.
    ///
    /// # Errors
    ///
    /// [`StorageError::NotWritable`] si no se puede escribir en `dir`, [`StorageError::Taken`] si
    /// ya tiene una carpeta ajena con ese nombre y [`StorageError::Storage`] si no se puede
    /// guardar la elección.
    fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError>;
    /// Bytes libres en el disco de los datos, si se sabe.
    fn free_space(&self) -> Option<u64> {
        None
    }
    /// Pide borrar todos los datos al volver a abrir, sin cambiar de modo. Con `films`, también
    /// las películas y series descargadas en la aplicación.
    ///
    /// # Errors
    ///
    /// [`StorageError::NotWritable`] si no se puede cancelar un cambio de modo pedido y
    /// [`StorageError::Storage`] si no se puede anotar la petición.
    fn request_wipe(&self, films: bool) -> Result<(), StorageError>;
}

/// Caso de uso de las carpetas de la aplicación.
#[derive(Clone)]
pub struct ManageStorage {
    places: Arc<dyn StoragePlaces>,
    images: ImageSpace,
}

impl ManageStorage {
    /// Crea el caso de uso. `images` son las guardadas en la carpeta en uso.
    pub fn new(places: Arc<dyn StoragePlaces>, images: ImageSpace) -> Self {
        Self { places, images }
    }

    /// Las carpetas en uso y las elegidas.
    pub fn places(&self) -> Places {
        self.places.places()
    }

    /// Bytes libres en el disco de los datos, si se sabe.
    pub fn free_space(&self) -> Option<u64> {
        self.places.free_space()
    }

    /// Mide lo que ocupa la aplicación (HU-137). Recorre el disco: puede tardar.
    pub fn usage(&self) -> Usage {
        self.places.usage()
    }

    /// Activa o quita el modo portable al volver a abrir.
    ///
    /// # Errors
    ///
    /// Los de [`StoragePlaces::set_portable`].
    pub fn set_portable(&self, on: bool) -> Result<(), StorageError> {
        self.places.set_portable(on)?;
        self.keep_or_drop_images();
        Ok(())
    }

    /// Elige dónde irá lo descargado al volver a abrir; `None` es la carpeta predeterminada.
    ///
    /// # Errors
    ///
    /// Los de [`StoragePlaces::set_downloads`].
    pub fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError> {
        self.places.set_downloads(dir)?;
        self.keep_or_drop_images();
        Ok(())
    }

    /// Pide borrar todos los datos al volver a abrir (HU-136), y con `films` lo descargado.
    ///
    /// # Errors
    ///
    /// Los de [`StoragePlaces::request_wipe`].
    pub fn request_wipe(&self, films: bool) -> Result<(), StorageError> {
        self.places.request_wipe(films)
    }

    /// Las imágenes de una carpeta que se va a dejar no se quedan ocupando sitio.
    fn keep_or_drop_images(&self) {
        let places = self.places();
        let leaving = places.downloads_changed
            || (places.portable != places.portable_next && places.downloads_chosen.is_none());
        if leaving {
            self.images.clear();
        } else {
            self.images.apply();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImageCache, ManageSettings, settings::tests::MemoryStore};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake(Mutex<Places>);

    impl StoragePlaces for Fake {
        fn places(&self) -> Places {
            self.0.lock().unwrap().clone()
        }
        fn usage(&self) -> Usage {
            Usage {
                data: Some(7),
                ..Usage::default()
            }
        }
        fn set_portable(&self, on: bool) -> Result<(), StorageError> {
            self.0.lock().unwrap().portable_next = on;
            Ok(())
        }
        fn set_downloads(&self, dir: Option<&Path>) -> Result<(), StorageError> {
            if dir == Some(Path::new("ajena")) {
                return Err(StorageError::Taken);
            }
            let mut places = self.0.lock().unwrap();
            places.downloads_changed = dir.is_some();
            places.downloads_chosen = dir.map(Path::to_path_buf);
            Ok(())
        }
        fn request_wipe(&self, _: bool) -> Result<(), StorageError> {
            Err(StorageError::NotWritable)
        }
    }

    #[derive(Default)]
    struct Limit(Mutex<u64>);

    impl ImageCache for Limit {
        fn get(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn put(&self, _: &str, _: &[u8]) {}
        fn set_limit(&self, bytes: u64) {
            *self.0.lock().unwrap() = bytes;
        }
    }

    #[test]
    fn images_are_dropped_only_when_their_folder_is_going_to_change() {
        let cache = Arc::new(Limit::default());
        let settings = ManageSettings::new(Arc::new(MemoryStore::default()));
        let images = ImageSpace::new(cache.clone(), settings);
        let limit = || *cache.0.lock().unwrap();
        let full = limit();
        assert!(full > 0);
        let storage = ManageStorage::new(Arc::new(Fake::default()), images);

        storage.set_portable(true).unwrap();
        assert_eq!(limit(), 0);
        storage.set_portable(false).unwrap();
        assert_eq!(limit(), full);

        storage.set_downloads(Some(Path::new("disco"))).unwrap();
        assert_eq!(limit(), 0);
        storage.set_downloads(None).unwrap();
        assert_eq!(limit(), full);

        assert_eq!(storage.usage().data, Some(7));
        assert_eq!(storage.request_wipe(false), Err(StorageError::NotWritable));
        let refused = storage.set_downloads(Some(Path::new("ajena")));
        assert_eq!(refused, Err(StorageError::Taken));
        assert_eq!(limit(), full);
    }
}
