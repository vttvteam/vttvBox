//! Adaptador SQLite del almacén de perfiles locales.

use crate::SqliteStore;
use application::{MAX_PROFILES, ProfileError, ProfileStore};
use domain::{AudioPreference, AudioPriority, Language, Preferences, Profile, ProfileId};
use rusqlite::{Connection, Error, OptionalExtension, Row, ffi::SQLITE_CONSTRAINT_UNIQUE};
use serde::{Deserialize, Serialize};
use unicase::UniCase;

/// Añade a la conexión la comparación de nombres sin distinguir mayúsculas, que usan los índices de
/// perfiles y colecciones.
pub(super) fn register_name_collation(conn: &Connection) -> rusqlite::Result<()> {
    conn.create_collation("PROFILE_NAME", |left, right| {
        UniCase::unicode(left).cmp(&UniCase::unicode(right))
    })
}

impl ProfileStore for SqliteStore {
    fn list(&self) -> Result<Vec<Profile>, ProfileError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, language, subtitles, subtitle_alternative, audio_priorities
                 FROM profiles ORDER BY id",
            )
            .map_err(sql_error)?;
        let rows = stmt.query_map([], read_profile).map_err(sql_error)?;
        rows.collect::<Result<_, _>>().map_err(sql_error)
    }

    fn insert(&self, name: &str) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "INSERT INTO profiles (name) VALUES (?1)
                 RETURNING id, name, language, subtitles, subtitle_alternative, audio_priorities",
                [name],
                read_profile,
            )
            .map_err(sql_error)
    }

    fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "UPDATE profiles SET name = ?1 WHERE id = ?2
                 RETURNING id, name, language, subtitles, subtitle_alternative, audio_priorities",
                (name, id.0),
                read_profile,
            )
            .optional()
            .map_err(sql_error)?
            .ok_or(ProfileError::NotFound)
    }

    fn set_preferences(
        &self,
        id: ProfileId,
        preferences: Preferences,
    ) -> Result<Profile, ProfileError> {
        let additional = encode_priorities(&preferences.additional)?;
        self.conn()
            .map_err(storage)?
            .query_row(
                "UPDATE profiles SET language = ?1, subtitles = ?2, subtitle_alternative = ?3,
                                     audio_priorities = ?4 WHERE id = ?5
                 RETURNING id, name, language, subtitles, subtitle_alternative, audio_priorities",
                (
                    preferences.audio.map(audio_code),
                    preferences.subtitles.map(Language::code),
                    preferences.alternative.map(Language::code),
                    additional,
                    id.0,
                ),
                read_profile,
            )
            .optional()
            .map_err(sql_error)?
            .ok_or(ProfileError::NotFound)
    }

    fn save_form(
        &self,
        id: Option<ProfileId>,
        name: &str,
        preferences: Preferences,
    ) -> Result<Profile, ProfileError> {
        let audio = preferences.audio.map(audio_code);
        let subtitles = preferences.subtitles.map(Language::code);
        let alternative = preferences.alternative.map(Language::code);
        let additional = encode_priorities(&preferences.additional)?;
        let conn = self.conn().map_err(storage)?;
        match id {
            Some(id) => conn
                .query_row(
                    "UPDATE profiles SET name = ?1, language = ?2, subtitles = ?3,
                                         subtitle_alternative = ?4, audio_priorities = ?5
                     WHERE id = ?6
                     RETURNING id, name, language, subtitles, subtitle_alternative, audio_priorities",
                    (name, audio, subtitles, alternative, additional, id.0),
                    read_profile,
                )
                .optional()
                .map_err(sql_error)?
                .ok_or(ProfileError::NotFound),
            None => conn
                .query_row(
                    "INSERT INTO profiles (name, language, subtitles, subtitle_alternative, audio_priorities)
                     SELECT ?1, ?2, ?3, ?4, ?5 WHERE (SELECT count(*) FROM profiles) < ?6
                     RETURNING id, name, language, subtitles, subtitle_alternative, audio_priorities",
                    (name, audio, subtitles, alternative, additional, MAX_PROFILES as i64),
                    read_profile,
                )
                .optional()
                .map_err(sql_error)?
                .ok_or(ProfileError::TooMany),
        }
    }

    fn delete(&self, id: ProfileId) -> Result<(), ProfileError> {
        let deleted = self
            .conn()
            .map_err(storage)?
            .execute("DELETE FROM profiles WHERE id = ?1", [id.0])
            .map_err(sql_error)?;
        if deleted == 0 {
            return Err(ProfileError::NotFound);
        }
        Ok(())
    }

    fn reset(&self, id: ProfileId) -> Result<(), ProfileError> {
        let mut conn = self.conn().map_err(storage)?;
        // Sin `commit`, la transacción se deshace al soltarla.
        let tx = conn.transaction().map_err(sql_error)?;
        let found = tx
            .execute(
                "UPDATE profiles SET language = NULL, subtitles = NULL,
                        subtitle_alternative = NULL, audio_priorities = '[]',
                        source_prefs = NULL, playback_settings = NULL
                 WHERE id = ?1",
                [id.0],
            )
            .map_err(sql_error)?;
        if found == 0 {
            return Err(ProfileError::NotFound);
        }
        for sql in [
            "DELETE FROM library_entries WHERE profile_id = ?1",
            "DELETE FROM playback_progress WHERE profile_id = ?1",
            // Sus títulos se van con ellas.
            "DELETE FROM collections WHERE profile_id = ?1",
        ] {
            tx.execute(sql, [id.0]).map_err(sql_error)?;
        }
        tx.commit().map_err(sql_error)
    }
}

fn read_profile(row: &Row<'_>) -> rusqlite::Result<Profile> {
    let additional: String = row.get(5)?;
    let priorities: Vec<StoredPriority<String>> =
        serde_json::from_str(&additional).unwrap_or_default();
    Ok(Profile {
        id: ProfileId(row.get(0)?),
        name: row.get(1)?,
        // Un código que esta versión no conoce cuenta como sin preferencia.
        preferences: Preferences {
            audio: row
                .get::<_, Option<String>>(2)?
                .as_deref()
                .and_then(read_audio),
            subtitles: read_subtitles(row.get::<_, Option<String>>(3)?.as_deref()),
            alternative: read_subtitles(row.get::<_, Option<String>>(4)?.as_deref()),
            additional: priorities
                .into_iter()
                .filter_map(|priority| {
                    Some(AudioPriority {
                        audio: read_audio(&priority.audio)?,
                        subtitles: read_subtitles(priority.subtitles.as_deref()),
                        alternative: read_subtitles(priority.alternative.as_deref()),
                    })
                })
                .collect(),
        },
    })
}

#[derive(Deserialize, Serialize)]
struct StoredPriority<Code> {
    audio: Code,
    subtitles: Option<Code>,
    alternative: Option<Code>,
}

fn encode_priorities(priorities: &[AudioPriority]) -> Result<String, ProfileError> {
    let priorities: Vec<_> = priorities
        .iter()
        .map(|priority| StoredPriority {
            audio: audio_code(priority.audio),
            subtitles: priority.subtitles.map(Language::code),
            alternative: priority.alternative.map(Language::code),
        })
        .collect();
    serde_json::to_string(&priorities).map_err(storage)
}

fn audio_code(audio: AudioPreference) -> &'static str {
    match audio {
        AudioPreference::Original => ORIGINAL,
        AudioPreference::Language(language) => language.code(),
    }
}

fn read_audio(code: &str) -> Option<AudioPreference> {
    match code {
        ORIGINAL => Some(AudioPreference::Original),
        code => Language::from_code(code)
            .filter(|language| language.is_audio_choice())
            .map(AudioPreference::Language),
    }
}

fn read_subtitles(code: Option<&str>) -> Option<Language> {
    code.and_then(Language::from_code)
        .filter(|language| Language::SUBTITLE_CHOICES.contains(language))
}

/// Lo que guarda `language` con el audio en el idioma original.
const ORIGINAL: &str = "original";

fn storage(error: impl std::fmt::Display) -> ProfileError {
    ProfileError::Storage(error.to_string())
}

fn sql_error(error: Error) -> ProfileError {
    match error {
        Error::SqliteFailure(code, _) if code.extended_code.get() == SQLITE_CONSTRAINT_UNIQUE => {
            ProfileError::DuplicateName
        }
        error => storage(error),
    }
}
