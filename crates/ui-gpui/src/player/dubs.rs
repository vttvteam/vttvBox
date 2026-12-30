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
pub(crate) struct Changing {
    /// El idioma al que se pasa; `None` es la vuelta a la anterior.
    pub language: Option<Language>,
    /// Segundo en que debe continuar el medio.
    pub at: f64,
    /// Inicio del plazo de esta fase.
    pub since: Instant,
    /// Identificador del intento en la ficha.
    pub attempt: u64,
    /// Huella que se guarda al confirmar el cambio.
    pub source: Option<String>,
    /// Pista manual que debe recuperar la fuente anterior.
    pub audio: Option<u32>,
    /// Carga que debe confirmar esta fase.
    pub load_id: Option<u64>,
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

    /// Conserva la última muestra de la fuente que se veía y devuelve el punto de cambio.
    pub(crate) fn change_point(&mut self) -> f64 {
        let saved = self.progress.as_mut().and_then(|progress| {
            progress.finish(Some(&self.info));
            progress.position()
        });
        self.info.position_secs.or(saved).unwrap_or(0.)
    }

    /// Asocia la fase con la carga que aceptó el puerto.
    pub(crate) fn expect_change_load(&mut self, id: u64) {
        if let Some(changing) = &mut self.changing {
            changing.load_id = Some(id);
        }
    }

    pub(super) fn pick_dub(&mut self, index: usize, cx: &mut Context<Self>) {
        cx.emit(PlayerAction::Dub(index));
    }

    /// Detiene los efectos de reproducción hasta que la carga correcta llegue al destino.
    pub(super) fn settle_change(
        &mut self,
        info: Option<&PlaybackInfo>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(changing) = &self.changing else {
            return false;
        };
        let info = info.filter(|info| Some(info.load_id) == changing.load_id);
        let now = cx.background_executor().now();
        let late = now.saturating_duration_since(changing.since) >= CHANGE_TIMEOUT;
        let failed = info.is_some_and(|info| {
            matches!(info.state, PlaybackState::Failed(_) | PlaybackState::Ended)
        });
        if failed || late {
            self.fail_change(cx);
            return true;
        }
        let Some(info) = info.filter(|info| {
            matches!(info.state, PlaybackState::Playing | PlaybackState::Paused)
                && info.buffering.is_none()
                && info
                    .position_secs
                    .is_some_and(|at| (at - changing.at).abs() <= 2.)
        }) else {
            return true;
        };
        if let Some(id) = changing.audio
            && !info
                .audio_tracks
                .iter()
                .any(|track| track.id == id && track.selected)
        {
            if info.audio_tracks.iter().any(|track| track.id == id) {
                self.player.select_audio(id);
            }
            return true;
        }
        if let Some(changing) = self.changing.take() {
            self.manual_audio = changing.audio;
            if let Some(progress) = &mut self.progress {
                progress.change_source(changing.source);
                progress.restart(now);
            }
            self.started = true;
            cx.emit(PlayerAction::Changed(changing.attempt));
            cx.notify();
        }
        false
    }

    pub(super) fn fail_change(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(changing) = self.changing.take() else {
            return false;
        };
        self.waiting_for_source = true;
        cx.emit(PlayerAction::ChangeFailed(changing.attempt));
        true
    }

    /// El aviso sobre el vídeo mientras se cambia (CA-190.2).
    pub(super) fn changing_notice(&self, cx: &Context<Self>) -> Option<Div> {
        let changing = self.changing.as_ref()?;
        let text = changing.language.map_or_else(
            || "Volviendo a la versión anterior…".to_owned(),
            |language| {
                format!(
                    "Cambiando a la versión en {}…",
                    labels::short(language).to_lowercase()
                )
            },
        );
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
