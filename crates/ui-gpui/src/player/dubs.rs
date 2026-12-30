//! Pasar a otra fuente desde el menú Audio sin perder el minuto (HU-190, AD-247).

use super::view::{PlayerAction, PlayerView};
use crate::movie_view::ficha::waiting_ring;
use crate::movie_view::labels;
use crate::theme;
use application::{PlaybackInfo, PlaybackState};
use domain::{Language, Stream};
use gpui::{Context, Div, FontWeight, accesskit::Role, div, prelude::*, px, rems};
use std::time::{Duration, Instant};

/// Cuánto se espera a la fuente nueva antes de volver a la anterior (CA-190.3).
pub(super) const CHANGE_TIMEOUT: Duration = Duration::from_secs(30);

/// Un idioma que ofrece otra fuente ya encontrada, con la mejor de ellas.
pub(crate) struct Dub {
    /// El idioma.
    pub language: Language,
    /// Su calidad, si la dice.
    pub quality: Option<String>,
    /// La fuente.
    pub stream: Stream,
}

/// La carga de otra fuente en curso.
pub(super) struct Changing {
    /// El idioma al que se pasa; `None` es la vuelta a la anterior.
    language: Option<Language>,
    at: f64,
    since: Instant,
}

impl PlayerView {
    /// Los idiomas de las otras fuentes y el original del título, para el menú Audio.
    pub(crate) fn offer_dubs(&mut self, dubs: Vec<Dub>, original: Option<Language>) {
        (self.dubs, self.original) = (dubs, original);
    }

    /// La fuente del idioma `index` del menú.
    pub(crate) fn dub(&self, index: usize) -> Option<&Dub> {
        self.dubs.get(index)
    }

    /// Lo siguiente que se cargue continúa en `at`, sin pantalla de apertura.
    pub(crate) fn begin_change(
        &mut self,
        language: Option<Language>,
        at: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        self.changing = Some(Changing {
            language,
            at: at.unwrap_or(0.),
            since: cx.background_executor().now(),
        });
    }

    /// El avance se sigue guardando, ya con la fuente nueva.
    pub(crate) fn change_source(&mut self, source: Option<String>) {
        if let Some(progress) = &mut self.progress {
            progress.change_source(source);
        }
    }

    pub(super) fn pick_dub(&mut self, index: usize, cx: &mut Context<Self>) {
        cx.emit(PlayerAction::Dub(index));
    }

    /// Da el cambio por hecho o por fallido con lo que dice el reproductor; `None` mientras la
    /// fuente aún se abre. Devuelve `true` si hay que volver a la anterior.
    pub(super) fn settle_change(
        &mut self,
        info: Option<&PlaybackInfo>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(changing) = &self.changing else {
            return false;
        };
        let now = cx.background_executor().now();
        let failed = info.is_some_and(|info| matches!(info.state, PlaybackState::Failed(_)));
        let late = now.saturating_duration_since(changing.since) >= CHANGE_TIMEOUT;
        let playing = info.is_some_and(|info| {
            matches!(
                info.state,
                PlaybackState::Playing | PlaybackState::Paused | PlaybackState::Ended
            )
        });
        if changing.language.is_some() && (failed || late) {
            self.changing = None;
            cx.emit(PlayerAction::ChangeFailed);
            return true;
        }
        if playing || failed {
            self.changing = None;
            // Con vídeo no vuelve la pantalla de apertura aunque el fotograma tarde.
            self.started |= playing;
            cx.emit(PlayerAction::Changed);
            cx.notify();
        }
        false
    }

    /// El aviso sobre el vídeo mientras se cambia (CA-190.2).
    pub(super) fn changing_notice(&self, cx: &Context<Self>) -> Option<Div> {
        let changing = self.changing.as_ref()?;
        let language = labels::short(changing.language?).to_lowercase();
        let text = format!("Cambiando a la versión en {language}…");
        let at = changing.at as u64;
        let at = format!("{:02}:{:02}:{:02}", at / 3600, at / 60 % 60, at % 60);
        let size = if self.television { 1.5 } else { 0.875 };
        let pill = div()
            .id("player-changing")
            .debug_selector(|| "player-changing".into())
            .role(Role::Status)
            .aria_label(format!("{text} {at}"))
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_3()
            .rounded_full()
            .border_1()
            .border_color(theme::border())
            .bg(theme::glass_panel())
            .text_size(rems(size))
            .font_weight(FontWeight::SEMIBOLD)
            .child(waiting_ring(
                "player-changing-ring",
                size + 0.25,
                theme::ivory(),
                cx.reduce_motion(),
            ))
            .child(text)
            .child(div().text_color(theme::text_secondary()).child(at));
        let line = div().absolute().top(px(96.)).left_0().w_full().flex();
        Some(line.justify_center().child(pill))
    }
}
