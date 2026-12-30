//! Persistencia local en SQLite, en el directorio de datos del usuario (AD-21).

mod backup;
mod collections;
mod downloads;
mod home;
mod images;
mod languages;
mod library;
mod locations;
mod migrations;
mod profiles;
mod progress;
mod settings;

pub use backup::JsonAddons;
pub use downloads::DiskDownloads;
pub use home::DiskHome;
pub use images::DiskImages;
pub use locations::{DiskPlaces, Locations, Session};

use application::{AddonError, AddonStore, Contents};
use domain::Addon;
use rusqlite::Connection;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

/// Almacén SQLite. La conexión va tras un `Mutex` porque `Connection` no es `Sync`.
pub struct SqliteStore {
    /// Conexión única.
    conn: Mutex<Connection>,
}

impl SqliteStore {
    /// Abre (o crea) la base de datos en `path`, con su directorio.
    ///
    /// # Errors
    ///
    /// [`AddonError::NewerDatabase`] si la base de datos es de una versión posterior y
    /// [`AddonError::Storage`] si no se puede crear, abrir o actualizar.
    pub fn open(path: &Path) -> Result<Self, AddonError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(storage)?;
        }
        let mut conn = Connection::open(path).map_err(storage)?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(storage)?;
        profiles::register_name_collation(&conn).map_err(storage)?;
        migrations::migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Cuenta lo guardado entre todos los perfiles. Un título repetido cuenta una vez.
    fn contents(&self) -> Result<Contents, AddonError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "WITH titles AS (
                    SELECT title_kind, title_id FROM library_entries
                    UNION SELECT title_kind, title_id FROM collection_titles
                    UNION SELECT title_kind, title_id FROM playback_progress)
                 SELECT (SELECT count(*) FROM profiles), (SELECT count(*) FROM addons),
                    (SELECT count(*) FROM titles WHERE title_kind = 'movie'),
                    (SELECT count(*) FROM titles WHERE title_kind = 'series')",
                [],
                |row| {
                    Ok(Contents {
                        profiles: row.get(0)?,
                        addons: row.get(1)?,
                        movies: row.get(2)?,
                        series: row.get(3)?,
                    })
                },
            )
            .map_err(storage)
    }

    /// Toma la conexión. Falla solo si otro hilo entró en pánico mientras la usaba.
    fn conn(&self) -> Result<MutexGuard<'_, Connection>, &'static str> {
        self.conn
            .lock()
            .map_err(|_| "la conexión quedó inutilizable")
    }
}

/// Convierte un fallo de disco o de SQLite en error del puerto de addons.
fn storage(error: impl std::fmt::Display) -> AddonError {
    AddonError::Storage(error.to_string())
}

/// Clave de `settings`: se aceptó el aviso de los addons.
const ADDONS_ACCEPTED: &str = "addons_warning_accepted";

impl AddonStore for SqliteStore {
    fn warning_accepted(&self) -> Result<bool, AddonError> {
        let saved = self.text(ADDONS_ACCEPTED).map_err(storage)?;
        Ok(saved.as_deref() == Some("1"))
    }

    fn accept_warning(&self) -> Result<(), AddonError> {
        self.save_setting(ADDONS_ACCEPTED, "1").map_err(storage)
    }

    fn list(&self) -> Result<Vec<Addon>, AddonError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT manifest_url, name, version, resources, types FROM addons ORDER BY rowid",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |row| {
                let list = |column| {
                    let json: String = row.get(column)?;
                    serde_json::from_str(&json).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            column,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })
                };
                Ok(Addon {
                    manifest_url: row.get(0)?,
                    name: row.get(1)?,
                    version: row.get(2)?,
                    resources: list(3)?,
                    types: list(4)?,
                })
            })
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }

    fn save(&self, addon: &Addon) -> Result<(), AddonError> {
        let resources = serde_json::to_string(&addon.resources).map_err(storage)?;
        let types = serde_json::to_string(&addon.types).map_err(storage)?;
        // Con ON CONFLICT el addon conserva su posición en la lista.
        self.conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO addons (manifest_url, name, version, resources, types)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(manifest_url) DO UPDATE SET name = excluded.name,
                    version = excluded.version, resources = excluded.resources, types = excluded.types",
                (&addon.manifest_url, &addon.name, &addon.version, resources, types),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn remove(&self, manifest_url: &str) -> Result<(), AddonError> {
        self.conn()
            .map_err(storage)?
            .execute("DELETE FROM addons WHERE manifest_url = ?1", [manifest_url])
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locations::DB_FILE;
    use application::{ManageProfiles, ProfileError};
    use rusqlite::{Error, ffi::SQLITE_CONSTRAINT_UNIQUE};
    use std::{path::PathBuf, sync::Arc};

    pub(super) fn addon(url: &str, name: &str) -> Addon {
        Addon {
            manifest_url: url.into(),
            name: name.into(),
            version: None,
            resources: Vec::new(),
            types: Vec::new(),
        }
    }

    fn temp_db(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vttvbox-store-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("sub").join(DB_FILE)
    }

    pub(super) fn with_temp_db(name: &str, test: impl FnOnce(&Path)) {
        let path = temp_db(name);
        test(&path);
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    pub(super) fn schema_version(conn: &Connection) -> i32 {
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    /// Recorre el esquema para que una tabla o columna nueva del perfil no se quede sin borrar.
    #[test]
    fn resetting_a_profile_leaves_it_as_new_and_keeps_the_others() {
        with_temp_db("reset", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let profiles = ManageProfiles::new(store.clone());
            let ana = profiles.create("Ana").unwrap();
            let luis = profiles.create("Luis").unwrap();
            let nueva = profiles.create("Nueva").unwrap();
            store.save(&addon("http://a", "A")).unwrap();
            let conn = store.conn().unwrap();
            for id in [ana.id.0, luis.id.0] {
                conn.execute_batch(&format!(
                    "UPDATE profiles SET language = 'en', subtitles = 'es-419',
                        subtitle_alternative = 'es-es', source_prefs = '{{}}',
                        playback_settings = '[]', audio_priorities = '[1]' WHERE id = {id};
                     INSERT INTO library_entries (profile_id, list, title_kind, title_id, name)
                        VALUES ({id}, 'favorites', 'movie', '1', 'Película');
                     INSERT INTO playback_progress (profile_id, title_kind, title_id, name,
                        position_secs, updated_at_ms) VALUES ({id}, 'movie', '1', 'Película', 5, 1);
                     INSERT INTO collections (id, profile_id, name) VALUES ({id}, {id}, 'Lista');
                     INSERT INTO collection_titles (collection_id, title_kind, title_id, name)
                        VALUES ({id}, 'movie', '1', 'Película');"
                ))
                .unwrap();
            }
            let list = |sql: &str| -> Vec<String> {
                let mut query = conn.prepare(sql).unwrap();
                let rows = query.query_map([], |row| row.get(0)).unwrap();
                rows.collect::<Result<_, _>>().unwrap()
            };
            let count =
                |sql: String| -> i64 { conn.query_row(&sql, [], |row| row.get(0)).unwrap() };
            let tables = list(
                "SELECT m.name FROM sqlite_schema m JOIN pragma_table_info(m.name) c
                 WHERE m.type = 'table' AND c.name = 'profile_id'",
            );
            assert_eq!(tables.len(), 3, "{tables:?}");
            let columns = list(
                "SELECT name FROM pragma_table_info('profiles') WHERE name NOT IN ('id', 'name')",
            );
            let same = |a: i64, b: i64, column: &str| {
                count(format!(
                    "SELECT (SELECT {column} FROM profiles WHERE id = {a})
                         IS (SELECT {column} FROM profiles WHERE id = {b})"
                )) == 1
            };
            for column in &columns {
                assert!(!same(ana.id.0, nueva.id.0, column), "{column} sin rellenar");
            }

            let rows_only_of_luis = |id: i64| {
                for table in &tables {
                    let rows = count(format!(
                        "SELECT count(*) FROM {table} WHERE profile_id = {id}"
                    ));
                    assert_eq!(rows, i64::from(id != ana.id.0), "{table}");
                }
            };
            // Otra conexión: la de `store` la tiene la prueba.
            let other = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            other.reset(ana.id).unwrap();
            for column in &columns {
                assert!(same(ana.id.0, nueva.id.0, column), "{column}");
                assert!(!same(luis.id.0, nueva.id.0, column), "{column}");
            }
            rows_only_of_luis(ana.id.0);
            rows_only_of_luis(luis.id.0);
            assert_eq!(count("SELECT count(*) FROM collection_titles".into()), 1);
            assert_eq!(count("SELECT count(*) FROM addons".into()), 1);
            assert_eq!(
                list("SELECT name FROM profiles ORDER BY id"),
                ["Ana", "Luis", "Nueva"]
            );
            assert_eq!(
                other.reset(domain::ProfileId(99)),
                Err(ProfileError::NotFound)
            );
        });
    }

    #[test]
    fn new_database_has_no_addons() {
        let path = temp_db("empty");
        assert!(SqliteStore::open(&path).unwrap().list().unwrap().is_empty());
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn addons_survive_reopening_and_removal_is_persisted() {
        let path = temp_db("persist");
        let updated = Addon {
            version: Some("1.2.3".into()),
            resources: vec!["catalog".into(), "stream".into()],
            types: vec!["movie".into(), "series".into()],
            ..addon("http://127.0.0.1:1/a/manifest.json", "A2")
        };
        {
            let store = SqliteStore::open(&path).unwrap();
            store
                .save(&addon("http://127.0.0.1:1/a/manifest.json", "A"))
                .unwrap();
            store
                .save(&addon("http://127.0.0.1:1/b/manifest.json", "B"))
                .unwrap();
            store.save(&updated).unwrap();
            assert_eq!(store.warning_accepted(), Ok(false));
            store.accept_warning().unwrap();
        }
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.list().unwrap(),
            [updated, addon("http://127.0.0.1:1/b/manifest.json", "B")]
        );
        assert_eq!(store.warning_accepted(), Ok(true));
        store.remove("http://127.0.0.1:1/a/manifest.json").unwrap();
        drop(store);
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.list().unwrap(),
            [addon("http://127.0.0.1:1/b/manifest.json", "B")]
        );
        drop(store);
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn new_database_has_the_current_version_and_no_profiles() {
        with_temp_db("profile-schema", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            assert_eq!(schema_version(&store.conn().unwrap()), 20);
            assert!(ManageProfiles::new(store).list().unwrap().is_empty());
        });
    }

    #[test]
    fn migrates_the_legacy_database_without_changing_addon_rows_or_order() {
        with_temp_db("legacy", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            legacy.execute_batch(
                "CREATE TABLE addons (manifest_url TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL);
                 INSERT INTO addons VALUES ('https://example.com/z', 'Z'),
                                           ('https://example.com/a', 'A');",
            ).unwrap();
            assert_eq!(schema_version(&legacy), 0);
            drop(legacy);

            for _ in 0..2 {
                let store = SqliteStore::open(path).unwrap();
                assert_eq!(schema_version(&store.conn().unwrap()), 20);
                assert_eq!(
                    store.list().unwrap(),
                    [
                        addon("https://example.com/z", "Z"),
                        addon("https://example.com/a", "A"),
                    ]
                );
            }
        });
    }

    #[test]
    fn rejects_future_database_version_without_migrating() {
        with_temp_db("future-schema", |path| {
            let store = SqliteStore::open(path).unwrap();
            store
                .conn()
                .unwrap()
                .pragma_update(None, "user_version", 21)
                .unwrap();
            drop(store);

            assert!(matches!(
                SqliteStore::open(path),
                Err(AddonError::NewerDatabase(21))
            ));
            assert_eq!(schema_version(&Connection::open(path).unwrap()), 21);
        });
    }

    #[test]
    fn failed_migration_rolls_back_schema_and_version() {
        with_temp_db("migration-error", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let conn = Connection::open(path).unwrap();
            conn.execute_batch("CREATE VIEW profiles AS SELECT 1")
                .unwrap();

            assert!(matches!(
                SqliteStore::open(path),
                Err(AddonError::Storage(_))
            ));
            assert_eq!(schema_version(&conn), 0);
            let tables: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(tables, 0);
        });
    }

    #[test]
    fn profiles_persist_in_creation_order_and_deleted_ids_are_not_reused() {
        with_temp_db("profile-persistence", |path| {
            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            let ana = manage.create("Ana").unwrap();
            let luis = manage.create("Luis").unwrap();
            let renamed = manage.rename(ana.id, "Zoé").unwrap();
            drop(manage);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.list().unwrap(), [renamed.clone(), luis.clone()]);
            assert_eq!(manage.choose(ana.id).unwrap(), renamed);
            manage.delete(luis.id).unwrap();
            assert_eq!(manage.choose(luis.id), Err(ProfileError::NotFound));
            assert_eq!(manage.rename(luis.id, "Luis"), Err(ProfileError::NotFound));
            assert_eq!(manage.delete(luis.id), Err(ProfileError::NotFound));
            drop(manage);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.list().unwrap(), [renamed]);
            assert!(manage.create("Luis").unwrap().id.0 > luis.id.0);
        });
    }

    #[test]
    fn audio_priorities_persist_in_order_after_reopening() {
        use domain::{AudioPreference::Language as Audio, AudioPriority, Language, Preferences};

        with_temp_db("profile-priorities", |path| {
            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            let ana = manage.create("Ana").unwrap();
            let luis = manage.create("Luis").unwrap();
            let preferences = Preferences {
                audio: Some(Audio(Language::SpanishLatam)),
                subtitles: Some(Language::English),
                alternative: Some(Language::SpanishSpain),
                additional: vec![
                    AudioPriority {
                        audio: Audio(Language::English),
                        subtitles: Some(Language::SpanishLatam),
                        alternative: Some(Language::SpanishSpain),
                    },
                    AudioPriority {
                        audio: Audio(Language::Japanese),
                        subtitles: None,
                        alternative: None,
                    },
                ],
            };
            manage.set_preferences(ana.id, preferences.clone()).unwrap();
            drop(manage);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.choose(ana.id).unwrap().preferences, preferences);
            assert_eq!(
                manage.rename(ana.id, "Zoé").unwrap().preferences,
                preferences
            );
            assert_eq!(manage.choose(luis.id).unwrap(), luis);

            let mut reordered = preferences;
            reordered.additional.reverse();
            reordered.alternative = None;
            manage.set_preferences(ana.id, reordered.clone()).unwrap();
            drop(manage);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.choose(ana.id).unwrap().preferences, reordered);
        });
    }

    #[test]
    fn a_failed_form_save_rolls_back_profile_creation_and_edits() {
        use domain::{AudioPreference, Language, Preferences};

        with_temp_db("profile-form-rollback", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            let initial = Preferences {
                audio: Some(AudioPreference::Original),
                subtitles: Some(Language::English),
                ..Preferences::default()
            };
            let ana = manage.save_form(None, "  Ana ", initial.clone()).unwrap();
            assert_eq!(ana.name, "Ana");
            assert_eq!(ana.preferences, initial);
            store
                .conn()
                .unwrap()
                .execute_batch(
                    "CREATE TEMP TRIGGER refuse_profile_update AFTER UPDATE ON profiles
                     BEGIN SELECT RAISE(ABORT, 'fallo al actualizar'); END;
                     CREATE TEMP TRIGGER refuse_profile_insert AFTER INSERT ON profiles
                     BEGIN SELECT RAISE(ABORT, 'fallo al crear'); END;",
                )
                .unwrap();
            let replacement = Preferences {
                audio: Some(AudioPreference::Language(Language::SpanishLatam)),
                ..Preferences::default()
            };
            assert!(matches!(
                manage.save_form(Some(ana.id), "Zoé", replacement.clone()),
                Err(ProfileError::Storage(_))
            ));
            assert!(matches!(
                manage.save_form(None, "Luis", replacement),
                Err(ProfileError::Storage(_))
            ));
            drop(manage);
            drop(store);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.list().unwrap(), [ana]);
        });
    }

    #[test]
    fn the_profile_languages_persist_and_an_unknown_value_reads_as_none() {
        use domain::{AudioPreference, Language, Preferences};

        with_temp_db("profile-language", |path| {
            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            let ana = manage.create("Ana").unwrap();
            let chosen = Preferences {
                audio: Some(AudioPreference::Original),
                subtitles: Some(Language::SpanishLatam),
                ..Preferences::default()
            };
            let saved = manage.set_preferences(ana.id, chosen.clone()).unwrap();
            assert_eq!(saved.preferences, chosen);
            drop(manage);

            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            assert_eq!(manage.choose(ana.id).unwrap().preferences, chosen);
            assert_eq!(manage.rename(ana.id, "Zoé").unwrap().preferences, chosen);
            // Lo que no se conoce, o no se ofrece en ese ajuste, es sin preferencia.
            for (audio, subtitles) in [("xx", "xx"), ("zzz", "zzz"), ("other", "es")] {
                store
                    .conn()
                    .unwrap()
                    .execute(
                        "UPDATE profiles SET language = ?1, subtitles = ?2",
                        (audio, subtitles),
                    )
                    .unwrap();
                assert_eq!(
                    manage.choose(ana.id).unwrap().preferences,
                    Preferences::default()
                );
            }
            manage.delete(ana.id).unwrap();
            assert_eq!(
                manage.set_preferences(ana.id, chosen),
                Err(ProfileError::NotFound)
            );
        });
    }

    #[test]
    fn database_enforces_unicode_case_insensitive_names_on_insert_and_rename() {
        with_temp_db("profile-unique", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            let alvaro = manage.create("Álvaro").unwrap();
            let ana = manage.create("Ana").unwrap();

            let raw_insert = store
                .conn()
                .unwrap()
                .execute("INSERT INTO profiles (name) VALUES ('álvaro')", []);
            assert!(
                matches!(raw_insert, Err(Error::SqliteFailure(code, _)) if code.extended_code.get() == SQLITE_CONSTRAINT_UNIQUE)
            );
            assert_eq!(manage.create("álvaro"), Err(ProfileError::DuplicateName));
            assert_eq!(
                manage.rename(ana.id, "ÁLVARO"),
                Err(ProfileError::DuplicateName)
            );
            assert_eq!(manage.choose(ana.id).unwrap(), ana);
            assert_eq!(manage.rename(alvaro.id, "ÁLVARO").unwrap().name, "ÁLVARO");
            manage.create("Straße").unwrap();
            assert_eq!(manage.create("STRASSE"), Err(ProfileError::DuplicateName));
        });
    }
}
