//! El botón «Omitir intro» (HU-101) y dónde empiezan los créditos (HU-125).

use super::controls::Command;
use super::next::{EDGE, Motion, NOTICE_SECS, Shape, go_button};
use super::view::PlayerView;
use application::{Intro, Timings};
use gpui::{
    AnyElement, ClickEvent, Context, Window, accesskit::Role, deferred, div, prelude::*, rems,
};

/// Lo que se sabe de las intros y los créditos del medio en curso.
#[derive(Default)]
pub(super) struct IntroSkip {
    /// Ya se avisó de cuánto dura, que es cuando se piden.
    pub asked: bool,
    known: Timings,
    /// La persona quitó el botón: en este medio no vuelve.
    dismissed: bool,
    motion: Motion,
}

impl PlayerView {
    /// Las intros y los créditos de lo que se ve.
    pub(crate) fn offer_timings(&mut self, timings: Timings, cx: &mut Context<Self>) {
        self.intro.known = timings;
        cx.notify();
    }

    /// Los créditos que sirven en este vídeo: dónde empiezan y dónde acaban.
    fn credits(&self) -> impl Iterator<Item = (f64, f64)> {
        let duration = self.duration().unwrap_or(0.);
        (self.intro.known.credits.iter()).filter_map(move |credits| {
            let start = credits.start_secs;
            let end = (credits.end_secs)
                // Si después no queda una escena, el aviso no se quita para volver enseguida.
                .filter(|end| duration - end >= 2. * NOTICE_SECS)
                .unwrap_or(duration);
            // En la primera mitad son de otra versión del vídeo, o los del principio.
            (start >= duration / 2. && start < end).then_some((start, end))
        })
    }

    /// Lo que va del principio de los créditos que se ven al final del vídeo.
    pub(super) fn credits_now(&self) -> Option<f64> {
        let (at, duration) = (self.info.position_secs?, self.duration()?);
        self.credits()
            .find(|&(start, end)| start <= at && at < end)
            .map(|(start, _)| duration - start)
    }

    /// Los créditos ya empezaron o faltan menos de `ahead` segundos.
    pub(super) fn credits_near(&self, ahead: f64) -> bool {
        (self.info.position_secs)
            .is_some_and(|at| self.credits().any(|(start, _)| at >= start - ahead))
    }

    /// La intro que se puede omitir ahora; `None` si no toca enseñar el botón.
    pub(super) fn intro_now(&self) -> Option<Intro> {
        if self.intro.dismissed
            || !self.started
            || self.tracks.open
            || self.message.is_some()
            || !self.can_seek()
            || self.noticing()
        {
            return None;
        }
        let (at, duration) = (self.info.position_secs?, self.duration()?);
        self.intro
            .known
            .intros
            .iter()
            .find(|intro| (intro.start_secs..intro.end_secs).contains(&at))
            // De otra versión más larga: saltaría al final.
            .filter(|intro| intro.end_secs < duration)
            .copied()
    }

    /// Quita el botón sin salir.
    pub(super) fn keep_intro(&mut self, cx: &mut Context<Self>) {
        self.intro.dismissed = true;
        cx.notify();
    }

    /// La píldora del siguiente episodio con otro texto, que se llena según pasa la intro. Va en
    /// la esquina y sube sobre la banda cuando se ven los controles.
    pub(super) fn intro_button(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some((intro, at)) = self.intro_now().zip(self.info.position_secs) else {
            self.intro.motion = Motion::default();
            return None;
        };
        let band = if self.visible {
            self.upnext.band.get() / window.rem_size()
        } else {
            0.
        };
        let shape = self.intro.motion.step(Shape::pill(band), window, cx);
        let done = (at - intro.start_secs) / (intro.end_secs - intro.start_secs);
        let button = go_button(
            "player-skip-intro",
            "Omitir intro",
            self.visible,
            Some(done as f32),
        )
        .w_full()
        .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
            view.perform(Command::SkipIntro, window, cx);
        }));
        let announce = div()
            .id("player-intro-status")
            .role(Role::Status)
            .aria_label("Se puede omitir la intro");
        let place = div()
            .absolute()
            .right(rems(EDGE))
            .bottom(rems(shape.bottom))
            .w(rems(shape.width))
            .opacity(shape.alpha)
            .occlude()
            .child(announce)
            .child(button);
        Some(deferred(place).with_priority(2).into_any_element())
    }
}
