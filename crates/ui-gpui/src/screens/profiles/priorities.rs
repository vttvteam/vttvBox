//! Edición local de las prioridades y búsqueda de idiomas de un perfil (HU-133).

use super::{ProfilesView, modal};
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::{
    button::{button, confirm_button, icon_button, icon_text_button},
    collection_name::{actions, card},
    icon, language_flag,
    text_field::{Submit, TextField},
};
use domain::{AudioPreference, AudioPriority, Language, Preferences};
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FontWeight, ScrollHandle, SharedString, div,
    point, prelude::*, px, relative, rems,
};

pub(super) const EDITOR: &str = "profiles-priority";
pub(super) const PICKER: &str = "profiles-languages";
const ADD: &str = "profiles/priorities/add";
const SEARCH: &str = "profiles/languages/search";
const APPLY: &str = "profiles/priority/apply";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Audio,
    Subtitles,
    Alternative,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Subtitles => "Subtítulos",
            Self::Alternative => "Subtítulos alternativos",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Audio => "profiles/priority/audio",
            Self::Subtitles => "profiles/priority/subtitles",
            Self::Alternative => "profiles/priority/alternative",
        }
    }
}

struct Edit {
    index: usize,
    audio: Option<AudioPreference>,
    subtitles: Option<Language>,
    alternative: Option<Language>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Original,
    Language(Language),
    None,
}

impl Choice {
    fn label(self, field: Field) -> &'static str {
        match self {
            Self::Original => "Idioma original",
            Self::Language(language) => language.name().unwrap_or("Idioma sin nombre"),
            Self::None if field == Field::Alternative => "Sin alternativa",
            Self::None => "Sin subtítulos",
        }
    }

    fn flag(self) -> Option<impl IntoElement> {
        match self {
            Self::Language(language) => Some(language_flag(language)),
            _ => None,
        }
    }

    fn language(self) -> Option<Language> {
        match self {
            Self::Language(language) => Some(language),
            _ => None,
        }
    }

    fn key(self) -> String {
        let code = match self {
            Self::Original => "original",
            Self::Language(language) => language.code(),
            Self::None => "none",
        };
        format!("profiles/languages/{code}")
    }
}

impl From<AudioPreference> for Choice {
    fn from(audio: AudioPreference) -> Self {
        match audio {
            AudioPreference::Original => Self::Original,
            AudioPreference::Language(language) => Self::Language(language),
        }
    }
}

impl From<Option<Language>> for Choice {
    fn from(language: Option<Language>) -> Self {
        language.map_or(Self::None, Self::Language)
    }
}

pub(super) struct PriorityForm {
    edit: Option<Edit>,
    field: Option<Field>,
    query: Entity<TextField>,
    rows: ScrollHandle,
    results: ScrollHandle,
    keyboard: bool,
}

impl PriorityForm {
    pub(super) fn new(cx: &mut Context<ProfilesView>) -> Self {
        let query = cx.new(|cx| {
            let mut field = TextField::new(SEARCH, "Ej. Inglés", cx);
            field.dialog = Some(PICKER);
            field.initial = true;
            field
        });
        cx.observe(&query, |view, _, cx| {
            reset_scroll(&view.priorities.results);
            cx.notify();
        })
        .detach();
        cx.subscribe(&query, |view, _, _: &Submit, cx| {
            if let Some(field) = view.priorities.field
                && let Some(choice) = view.matching_choices(field, cx).into_iter().next()
            {
                view.select_language(choice, cx);
            }
        })
        .detach();
        Self {
            edit: None,
            field: None,
            query,
            rows: ScrollHandle::new(),
            results: ScrollHandle::new(),
            keyboard: false,
        }
    }

    pub(super) fn reset(&mut self) {
        self.edit = None;
        self.field = None;
        self.keyboard = false;
        reset_scroll(&self.rows);
    }
}

fn reset_scroll(scroll: &ScrollHandle) {
    scroll.set_offset(point(px(0.), px(0.)));
}

/// Copia las filas para editar su orden. Las preferencias de perfiles sin audio se
/// conservan intactas hasta que se cambia su lista.
fn rows(preferences: &Preferences) -> Vec<AudioPriority> {
    preferences
        .audio
        .map(|audio| AudioPriority {
            audio,
            subtitles: preferences.subtitles,
            alternative: preferences.alternative,
        })
        .into_iter()
        .chain(preferences.additional.iter().cloned())
        .collect()
}

fn save_rows(preferences: &mut Preferences, rows: Vec<AudioPriority>) {
    let mut rows = rows.into_iter();
    let first = rows.next();
    preferences.audio = first.as_ref().map(|row| row.audio);
    preferences.subtitles = first.as_ref().and_then(|row| row.subtitles);
    preferences.alternative = first.and_then(|row| row.alternative);
    preferences.additional = rows.collect();
}

fn search_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            _ => letter,
        })
        .collect()
}

fn language_matches(language: Language, query: &str) -> bool {
    if language.code().eq_ignore_ascii_case(query) {
        return true;
    }
    match language {
        Language::SpanishSpain => "castellano".starts_with(query),
        Language::SpanishLatam => "latinoamericano".starts_with(query),
        _ => false,
    }
}

fn value(choice: Choice, field: Field) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .children(choice.flag())
        .child(choice.label(field))
}

fn editor_spot(key: impl Into<SharedString>) -> Spot {
    Spot::new(key).in_dialog(EDITOR)
}

fn picker_spot(key: impl Into<SharedString>) -> Spot {
    Spot::new(key).in_dialog(PICKER)
}

fn row_key(audio: AudioPreference, action: &str) -> String {
    let code = match audio {
        AudioPreference::Original => "original",
        AudioPreference::Language(language) => language.code(),
    };
    format!("profiles/priorities/{code}/{action}")
}

impl ProfilesView {
    fn open_priority_editor(&mut self, index: usize, cx: &mut Context<Self>) {
        let current = rows(&self.preferences);
        let existing = current.get(index);
        self.priorities.edit = Some(Edit {
            index,
            audio: existing.map(|row| row.audio),
            subtitles: existing.and_then(|row| row.subtitles),
            alternative: existing.and_then(|row| row.alternative),
        });
        input::open_dialog(EDITOR, cx);
        if existing.is_none() {
            self.open_language_picker(Field::Audio, cx);
        }
        cx.notify();
    }

    pub(super) fn close_priority_editor(&mut self, cx: &mut Context<Self>) {
        self.priorities.edit = None;
        input::close_dialog(EDITOR, cx);
        cx.notify();
    }

    fn open_language_picker(&mut self, field: Field, cx: &mut Context<Self>) {
        self.priorities.field = Some(field);
        self.priorities.keyboard = false;
        self.priorities
            .query
            .update(cx, |query, cx| query.set_text("", cx));
        reset_scroll(&self.priorities.results);
        input::open_dialog(PICKER, cx);
        cx.notify();
    }

    pub(super) fn close_language_picker(&mut self, cx: &mut Context<Self>) {
        let field = self.priorities.field.take();
        input::close_dialog(PICKER, cx);
        if let Some(field) = field {
            input::refocus(field.key(), cx);
        }
        cx.notify();
    }

    fn select_language(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let (Some(field), Some(edit)) = (self.priorities.field, &mut self.priorities.edit) else {
            return;
        };
        match field {
            Field::Audio => {
                edit.audio = match choice {
                    Choice::Original => Some(AudioPreference::Original),
                    Choice::Language(language) => Some(AudioPreference::Language(language)),
                    Choice::None => None,
                };
            }
            Field::Subtitles => {
                edit.subtitles = choice.language();
                if edit.subtitles.is_none() || edit.subtitles == edit.alternative {
                    edit.alternative = None;
                }
            }
            Field::Alternative => edit.alternative = choice.language(),
        }
        self.close_language_picker(cx);
    }

    fn commit_rows(&mut self, rows: Vec<AudioPriority>, cx: &mut Context<Self>) {
        let mut next = self.preferences.clone();
        save_rows(&mut next, rows);
        if let Some(id) = self.settings_profile {
            let saved = self
                .service
                .as_ref()
                .ok()
                .and_then(|service| service.set_preferences(id, next.clone()).ok());
            if saved.is_none() {
                self.error = Some("No se guardaron los idiomas. Vuelve a intentarlo.".into());
                return;
            }
            use crate::screens::library::ActiveLibrary;
            if cx.has_global::<ActiveLibrary>()
                && let Some(session) = cx.global_mut::<ActiveLibrary>().0.as_mut()
                && session.profile == id
            {
                session.preferences = next.clone();
            }
            self.error = None;
        }
        self.preferences = next;
    }

    fn apply_priority(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &self.priorities.edit else {
            return;
        };
        let Some(audio) = edit.audio else { return };
        let mut current = rows(&self.preferences);
        if current
            .iter()
            .enumerate()
            .any(|(i, row)| i != edit.index && row.audio == audio)
        {
            return;
        }
        let row = AudioPriority {
            audio,
            subtitles: edit.subtitles,
            alternative: edit.alternative,
        };
        if let Some(previous) = current.get_mut(edit.index) {
            *previous = row;
        } else {
            current.push(row);
        }
        self.commit_rows(current, cx);
        self.close_priority_editor(cx);
        input::refocus(row_key(audio, "edit"), cx);
    }

    fn move_priority(&mut self, index: usize, destination: Option<usize>, cx: &mut Context<Self>) {
        let mut current = rows(&self.preferences);
        let Some(row) = current.get(index) else {
            return;
        };
        let audio = row.audio;
        let focus = if let Some(destination) = destination {
            if destination >= current.len() {
                return;
            }
            current.swap(index, destination);
            let continuable = if destination < index {
                destination > 0
            } else {
                destination + 1 < current.len()
            };
            let action = if !continuable {
                "edit"
            } else if destination < index {
                "up"
            } else {
                "down"
            };
            row_key(audio, action)
        } else {
            current.remove(index);
            current
                .get(index)
                .or_else(|| current.last())
                .map_or_else(|| ADD.to_owned(), |row| row_key(row.audio, "edit"))
        };
        self.commit_rows(current, cx);
        input::refocus(focus, cx);
        cx.notify();
    }

    pub(super) fn priority_choices(&self, cx: &mut Context<Self>) -> Div {
        let current = rows(&self.preferences);
        let len = current.len();
        let add = input::clickable(
            icon_text_button(
                ADD,
                icon::PLUS,
                "Añadir idioma de audio",
                theme::surface_color(),
                theme::text(),
            )
            .border_0()
            .debug_selector(|| "profiles-add-audio".into()),
            if self.settings_profile.is_some() {
                self.spot(ADD)
            } else if self.asking.is_some() {
                self.spot(ADD)
                    .initial()
                    .toward(input::Dir::Down, "profiles/continue")
            } else {
                self.spot(ADD).toward(input::Dir::Down, "profiles/save")
            },
            cx,
            move |this, _, _, cx| this.open_priority_editor(len, cx),
        );
        let empty = current.is_empty();
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Prioridad de idiomas"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child("Se usa el primer audio disponible, de arriba abajo."),
            )
            .when(empty, |panel| {
                panel.child(
                    div()
                        .text_sm()
                        .text_color(theme::text_secondary())
                        .child("Sin preferencia de audio"),
                )
            })
            .when(!empty, |panel| {
                panel.child(
                    div()
                        .id("profiles-priority-rows")
                        .flex()
                        .flex_col()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.priorities.rows)
                        .children(
                            current
                                .into_iter()
                                .enumerate()
                                .map(|(i, row)| self.priority_row(i, len, row, cx)),
                        ),
                )
            })
            .child(div().flex().flex_none().child(add))
    }

    fn priority_row(
        &self,
        index: usize,
        len: usize,
        row: AudioPriority,
        cx: &mut Context<Self>,
    ) -> Div {
        let audio = Choice::from(row.audio);
        let name = audio.label(Field::Audio);
        let buttons = [
            ("edit", icon::PENCIL, "Editar", true),
            ("up", icon::ARROW_UP, "Subir", index > 0),
            ("down", icon::ARROW_DOWN, "Bajar", index + 1 < len),
            ("remove", icon::TRASH, "Quitar", true),
        ]
        .into_iter()
        .filter(|(_, _, _, available)| *available)
        .map(|(action, glyph, label, _)| {
            let key = row_key(row.audio, action);
            input::clickable(
                icon_button(
                    key.clone(),
                    glyph,
                    format!("{label} {name}"),
                    Some(&key),
                    theme::text_secondary(),
                ),
                {
                    let spot = self.spot(key).in_list(&self.priorities.rows, index);
                    if index + 1 == len {
                        spot.toward(input::Dir::Down, ADD)
                    } else {
                        spot
                    }
                },
                cx,
                move |view, _, _, cx| match action {
                    "up" => view.move_priority(index, Some(index - 1), cx),
                    "down" => view.move_priority(index, Some(index + 1), cx),
                    "remove" => view.move_priority(index, None, cx),
                    _ => view.open_priority_editor(index, cx),
                },
            )
        });
        let caption = |label: &'static str, language: Language| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(div().w(rems(5.)).flex_none().child(label))
                .child(value(Choice::Language(language), Field::Subtitles))
        };
        let subtitles = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_sm()
            .text_color(theme::text_secondary())
            .child(match row.subtitles {
                Some(language) => caption("Subtítulos", language),
                None => div().child("Sin subtítulos"),
            })
            .children(
                row.alternative
                    .map(|language| caption("Alternativa", language)),
            );
        div()
            .flex()
            .flex_wrap()
            .flex_none()
            .items_center()
            .gap_3()
            .py_2()
            .px_1()
            .when(index > 0, |el| {
                el.border_t_1().border_color(theme::border())
            })
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_7()
                    .rounded_full()
                    .bg(theme::surface_2())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child((index + 1).to_string()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(rems(10.))
                    .gap_1()
                    .child(value(audio, Field::Audio).font_weight(FontWeight::SEMIBOLD))
                    .child(subtitles),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .children(buttons),
            )
    }

    pub(super) fn priority_dialogs(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut dialogs = Vec::new();
        if let Some(edit) = &self.priorities.edit {
            let panel = self.priority_editor(edit, cx);
            dialogs.push(input::dialog(EDITOR, modal(panel).py_4(), cx));
        }
        if let Some(field) = self.priorities.field {
            let panel = self.language_picker(field, cx);
            dialogs.push(input::dialog(PICKER, modal(panel).py_4(), cx));
        }
        dialogs
    }

    fn priority_editor(&self, edit: &Edit, cx: &mut Context<Self>) -> Div {
        let controls = [
            (Field::Audio, edit.audio.map(Choice::from), true),
            (Field::Subtitles, Some(edit.subtitles.into()), true),
            (
                Field::Alternative,
                Some(edit.alternative.into()),
                edit.subtitles.is_some(),
            ),
        ]
        .into_iter()
        .map(|(field, choice, enabled)| {
            let label = choice.map_or("Elegir idioma", |choice| choice.label(field));
            let control = div()
                .id(field.key())
                .role(gpui::accesskit::Role::Button)
                .aria_label(format!("{}: {label}", field.label()))
                .flex()
                .items_center()
                .gap_2()
                .min_h_8()
                .rounded_md()
                .px_3()
                .py_2()
                .bg(theme::surface_2())
                .border_1()
                .border_color(theme::border())
                .children(choice.and_then(Choice::flag))
                .child(label);
            let control = if enabled {
                input::clickable(
                    theme::pointer(control),
                    if field == Field::Audio {
                        editor_spot(field.key()).initial()
                    } else {
                        editor_spot(field.key())
                    },
                    cx,
                    move |this, _, _, cx| this.open_language_picker(field, cx),
                )
            } else {
                control.text_color(theme::text_secondary())
            };
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(field.label())
                .child(control)
        });
        let controls = controls.collect::<Vec<_>>();
        let cancel = input::clickable(
            button("profiles/priority/cancel", "Cancelar", theme::surface_2()),
            editor_spot("profiles/priority/cancel"),
            cx,
            |view, _, _, cx| view.close_priority_editor(cx),
        );
        let apply = edit.audio.map(|_| {
            input::clickable(
                confirm_button(APPLY, "Aplicar"),
                editor_spot(APPLY),
                cx,
                |view, _, _, cx| view.apply_priority(cx),
            )
        });
        card()
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(
                if edit.index < rows(&self.preferences).len() {
                    "Editar idioma de audio"
                } else {
                    "Añadir idioma de audio"
                },
            ))
            .children(controls)
            .child(actions().child(cancel).children(apply))
    }

    fn matching_choices(&self, field: Field, cx: &Context<Self>) -> Vec<Choice> {
        let languages = Language::profile_choices();
        let Some(edit) = &self.priorities.edit else {
            return Vec::new();
        };
        let current = rows(&self.preferences);
        let query = search_text(self.priorities.query.read(cx).text().trim());
        let special = if field == Field::Audio {
            Choice::Original
        } else {
            Choice::None
        };
        std::iter::once(special)
            .chain(languages.into_iter().map(Choice::Language))
            .filter(|choice| match field {
                Field::Audio => !current
                    .iter()
                    .enumerate()
                    .any(|(i, row)| i != edit.index && Choice::from(row.audio) == *choice),
                Field::Subtitles => true,
                Field::Alternative => {
                    choice.language().is_none() || choice.language() != edit.subtitles
                }
            })
            .filter(|choice| {
                search_text(choice.label(field)).contains(&query)
                    || choice
                        .language()
                        .is_some_and(|language| language_matches(language, &query))
            })
            .collect()
    }

    fn language_picker(&self, field: Field, cx: &mut Context<Self>) -> Div {
        let matching = self.matching_choices(field, cx);
        let empty = matching.is_empty();
        let options = matching.into_iter().enumerate().map(|(index, choice)| {
            let key = choice.key();
            let option = div()
                .id(key.clone())
                .role(gpui::accesskit::Role::Button)
                .aria_label(choice.label(field))
                .w_full()
                .min_h_9()
                .rounded_md()
                .px_3()
                .py_2()
                .child(value(choice, field));
            input::clickable(
                theme::pointer(option),
                picker_spot(key).in_list(&self.priorities.results, index),
                cx,
                move |view, _: &ClickEvent, _, cx| view.select_language(choice, cx),
            )
        });
        let options = options.collect::<Vec<_>>();
        let keyboard = input::clickable(
            button(
                "profiles/languages/keyboard",
                if self.priorities.keyboard {
                    "Ocultar teclado"
                } else {
                    "Mostrar teclado"
                },
                theme::surface_2(),
            ),
            picker_spot("profiles/languages/keyboard"),
            cx,
            |view, _, _, cx| {
                view.priorities.keyboard = !view.priorities.keyboard;
                cx.notify();
            },
        );
        let cancel = input::clickable(
            button("profiles/languages/cancel", "Volver", theme::surface_2()),
            picker_spot("profiles/languages/cancel"),
            cx,
            |view, _, _, cx| view.close_language_picker(cx),
        );
        let results = div()
            .id("profiles-language-results")
            .debug_selector(|| "profiles-language-results".into())
            .track_scroll(&self.priorities.results)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .min_h_0()
            .max_h(rems(16.))
            .children(options)
            .when(empty, |list| {
                list.child(
                    div()
                        .px_3()
                        .py_2()
                        .text_color(theme::text_secondary())
                        .child("No se encontraron idiomas. Cambia la búsqueda."),
                )
            });
        card()
            .debug_selector(|| "profiles-language-picker".into())
            .max_w(rems(33.))
            .max_h(relative(1.))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child(field.label()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child("Buscar idioma")
                    .child(self.priorities.query.clone()),
            )
            .child(div().flex().flex_none().child(keyboard))
            .children(self.priorities.keyboard.then(|| self.priority_keyboard(cx)))
            .child(results)
            .child(actions().child(cancel))
    }

    /// Permite filtrar la lista con los mismos controles direccionales que seleccionan un idioma.
    fn priority_keyboard(&self, cx: &mut Context<Self>) -> Div {
        let keys = "ABCDEFGHIJKLMNÑOPQRSTUVWXYZ".chars().map(|letter| {
            let key = format!("profiles/languages/key/{letter}");
            let button = button(key.clone(), letter.to_string(), theme::surface_2()).px_2();
            input::clickable(button, picker_spot(key), cx, move |view, _, _, cx| {
                view.priorities
                    .query
                    .update(cx, |field, cx| field.insert(&letter.to_string(), cx));
            })
        });
        let keys = keys.collect::<Vec<_>>();
        let erase = input::clickable(
            button("profiles/languages/erase", "Borrar", theme::surface_2()),
            picker_spot("profiles/languages/erase"),
            cx,
            |view, _, _, cx| {
                view.priorities
                    .query
                    .update(cx, |field, cx| field.backspace(cx));
            },
        );
        let space = input::clickable(
            button("profiles/languages/space", "Espacio", theme::surface_2()),
            picker_spot("profiles/languages/space"),
            cx,
            |view, _, _, cx| {
                view.priorities
                    .query
                    .update(cx, |field, cx| field.insert(" ", cx));
            },
        );
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .children(keys)
            .child(space)
            .child(erase)
    }
}
