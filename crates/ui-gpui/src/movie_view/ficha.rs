//! La ficha de una película, o la del episodio que toca en una serie, busca sola y enseña qué va
//! a reproducir (HU-175, AD-234).

use super::{MovieView, Watch, upcoming::URL_LIFE};
use crate::input::{self, Dir, Spot};
use crate::screens::movie::{Curtain, veil};
use crate::screens::sources::{self, Badges, Nothing, StreamsState, Subbed};
use crate::theme;
use crate::timing;
use crate::widgets::{
    badge::{badge, badge_ghost},
    badge_flag,
    button::{
        PLAY, RING_ROOM, SHEET_HEIGHT, SHEET_ICON, glass_button_sized, primary_button,
        primary_pressed, primary_with, sheet_glyph, sheet_primary, tall,
    },
    icon, language_flag,
};
use domain::{Language, Stream, StreamSource};
use gpui::{
    Animation, AnimationExt, AnyElement, Context, EventEmitter, FontWeight, IntoElement,
    SharedString, Task, Transformation, Window, accesskit::Role, div, ease_out_quint, percentage,
    prelude::*, rems, svg,
};
use std::time::{Duration, Instant};

use crate::movie_view::checks::Link;
use crate::screens::library::TestSources;
use crate::torrent_panel::Engine;

/// Lo que se espera a los addons antes de proponer con lo que haya (CA-175.3).
const PROPOSAL_WAIT: Duration = Duration::from_secs(8);
/// Lo que tardan las insignias en aparecer al revelarse.
const FADE: Duration = Duration::from_millis(150);
/// Lo que tarda en despejarse la ficha al pulsar (CA-184.1) y en volver (CA-184.5).
const CLEAR: Duration = Duration::from_millis(150);
const BACK: Duration = Duration::from_millis(120);
/// Desde cuándo se dice cuántas fuentes respondieron y cómo salir (CA-184.3).
const ANSWERS_AFTER: Duration = Duration::from_secs(5);
const BACK_AFTER: Duration = Duration::from_secs(10);
const OTHER_AFTER: Duration = Duration::from_secs(20);
/// Una tecla mantenida no activa la flecha al entrar.
const ARROW_DEAF: Duration = Duration::from_millis(600);
/// Una vuelta del anillo de espera.
const TURN: Duration = Duration::from_secs(1);

/// Foco del botón principal; `sources::TRIGGER` es de «Otra versión».
pub(crate) const START: &str = "movie/start";
/// Alto de la línea de insignias (rem), que la ficha reserva mientras llega.
pub(crate) const fn line_height(television: bool) -> f32 {
    if television { TV_BADGE } else { 1.5 }
}
/// En Televisión, el texto menor de la ficha (rem): 22 px a 1920 × 1080 (CA-178.1).
const TV_SMALL: f32 = 1.1;
/// Y el alto de sus insignias (rem).
const TV_BADGE: f32 = 2.;

/// El botón principal pulsado: la ficha se despeja y espera el primer fotograma (HU-184).
pub(super) struct Pressed {
    at: Instant,
    /// Foco del botón pulsado, al que se vuelve.
    pub(super) key: &'static str,
    /// Soltarlo cancela los avisos.
    _timer: Task<()>,
}

/// La fuente que la ficha enseña y reproduce, copiada: la lista puede cambiar debajo.
pub(super) struct Proposal {
    stream: Stream,
    badges: Badges,
    /// Cuándo se pidió la lista de la que salió: una dirección directa caduca (CA-81.1).
    at: Instant,
    /// Cuándo se reveló, para el fundido; `None` si la persona ya la eligió o la reprodujo: desde
    /// entonces no cambia.
    shown: Option<Instant>,
}

/// Lo que la ficha de serie pide a la vista del episodio que toca: que ocupe la pantalla y actúe.
#[derive(Clone, Copy)]
pub(crate) enum Stage {
    /// El botón principal.
    Play,
    /// «Otra versión».
    Other,
    /// «Ir a Catálogo» de un título que no se puede buscar.
    Leave,
    /// Elegir a mano qué se descarga, si no hay propuesta o no se deja.
    Download,
}

/// Lo que hace el botón principal cuando no puede reproducir (HU-177).
#[derive(Clone, Copy)]
enum Remedy {
    Retry,
    Addons,
    Key,
    Catalog,
    Other,
    Engine,
}

impl Remedy {
    const fn label(self) -> &'static str {
        match self {
            Self::Retry => "Reintentar",
            Self::Addons => "Ir a Fuentes",
            Self::Key | Self::Catalog => "Ir a Catálogo",
            Self::Other => "Otra versión",
            Self::Engine => "Activar motor",
        }
    }

    const fn icon(self) -> &'static [u8] {
        match self {
            Self::Retry => icon::ROTATE_CW,
            Self::Addons => icon::PUZZLE,
            Self::Key | Self::Catalog | Self::Other => icon::LAYOUT_GRID,
            Self::Engine => icon::DOWNLOAD,
        }
    }
}

/// Por qué no hay qué reproducir: lo que la ficha dice en el sitio de las insignias.
pub(super) struct Trouble {
    selector: &'static str,
    pub(super) title: &'static str,
    pub(super) text: String,
    remedy: Remedy,
    /// Además del botón principal, «Ir a Fuentes» (CA-177.1).
    addons_too: bool,
    /// El botón principal no es «Otra versión»: va aparte, para no perder la lista.
    other_too: bool,
    /// No hay ninguna fuente: tampoco qué descargar.
    pub(super) no_sources: bool,
}

impl EventEmitter<Stage> for MovieView {}

impl MovieView {
    /// Busca las fuentes sin abrir el panel, o retoma la búsqueda soltada.
    pub(crate) fn search(&mut self, cx: &mut Context<Self>) {
        if self.has_sheet() && !self.search_live && !self.resume_sources(cx) {
            self.load_sources(cx);
        }
    }

    /// Si su botón se enseña en una ficha: la de la película o la de la serie.
    fn has_sheet(&self) -> bool {
        self.preview || matches!(self.watch, Watch::Movie(_))
    }

    /// Pasa a dar el botón y las insignias a la ficha de la serie.
    pub(crate) fn preview(&mut self) {
        self.preview = true;
        self.reload_resume();
    }

    /// Busca si aún no hay propuesta: una ya revelada no se vuelve a buscar (CA-175.4).
    pub(crate) fn keep_searching(&mut self, cx: &mut Context<Self>) {
        if self.revealed.is_none() {
            self.search(cx);
        }
    }

    /// El botón principal y las insignias, para la ficha de la serie.
    pub(crate) fn sheet_action(
        &mut self,
        label: String,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>, Option<AnyElement>) {
        self.reveal(cx);
        let (play, badges, _) = self.main_action(label, key, cx);
        (play, badges, self.wait_note(cx))
    }

    /// Ocupa la pantalla y hace lo que se pulsó en la ficha de la serie.
    pub(crate) fn stage(&mut self, stage: Stage, window: &mut Window, cx: &mut Context<Self>) {
        self.preview = false;
        match stage {
            Stage::Play => self.play_revealed(window, cx),
            Stage::Other => self.open_sources(cx),
            Stage::Download => self.open_download(cx),
            // La serie sale de su ficha sin pasar por aquí.
            Stage::Leave => {}
        }
    }

    fn hold(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let timer = cx.spawn(async move |this, cx| {
            let mut waited = Duration::ZERO;
            for at in [CLEAR, ANSWERS_AFTER, BACK_AFTER, OTHER_AFTER] {
                cx.background_executor().timer(at - waited).await;
                waited = at;
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        });
        self.returned = None;
        self.pressed = Some(Pressed {
            at: cx.background_executor().now(),
            key,
            _timer: timer,
        });
        // La flecha es lo único que queda con foco.
        input::refocus(
            if key == START {
                "movie/back"
            } else {
                "series/back"
            },
            cx,
        );
    }

    /// Deja de esperar: la ficha vuelve, con el foco en el botón pulsado.
    pub(super) fn release(&mut self, cx: &mut Context<Self>) {
        if let Some(pressed) = self.pressed.take() {
            self.returned = Some(cx.background_executor().now());
            input::refocus(pressed.key, cx);
            cx.notify();
        }
    }

    /// Cancela la espera que aún no abrió el reproductor (CA-184.5). La búsqueda sigue.
    pub(crate) fn cancel_wait(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pressed.is_none() || self.playing.is_some() {
            return false;
        }
        (self.waiting, self.timing.click) = (None, None);
        self.release(cx);
        true
    }

    /// Si la flecha todavía no atiende, por la tecla con la que se pulsó.
    pub(crate) fn arrow_deaf(&self, cx: &Context<Self>) -> bool {
        let now = cx.background_executor().now();
        (self.pressed.as_ref()).is_some_and(|of| now.saturating_duration_since(of.at) < ARROW_DEAF)
    }

    /// Cuánto de la ficha está despejado.
    pub(crate) fn curtain(&self, cx: &gpui::App) -> Curtain {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion();
        match &self.pressed {
            Some(of) => Curtain {
                cleared: true,
                done: still || now.saturating_duration_since(of.at) >= CLEAR,
                returning: false,
                landed: (self.playing.as_ref()).is_some_and(|view| !view.read(cx).loading()),
            },
            None => Curtain {
                returning: !still
                    && (self.returned).is_some_and(|at| now.saturating_duration_since(at) < BACK),
                ..Curtain::default()
            },
        }
    }

    /// Cuántos addons respondieron ya.
    fn answered_addons(&self) -> usize {
        match &self.streams {
            StreamsState::Ready(found) => {
                (found.report.addons.len()).saturating_sub(self.unanswered.len())
            }
            _ => 0,
        }
    }

    /// Bajo la fase: cuántas fuentes respondieron (CA-184.3).
    pub(crate) fn wait_text(&self, cx: &gpui::App) -> Option<String> {
        let pressed = self.pressed.as_ref()?;
        let waited = cx
            .background_executor()
            .now()
            .saturating_duration_since(pressed.at);
        let answered = self.answered_addons();
        let testing = waited >= ANSWERS_AFTER && self.revealed.is_none() && answered > 0;
        testing.then(|| match answered {
            1 => "Ya respondió 1 fuente".into(),
            n => format!("Ya respondieron {n} fuentes"),
        })
    }

    pub(super) fn wait_note(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let text = self.wait_text(cx)?;
        let television = self.television();
        let (indent, size) = if television { (2.5, 1.2) } else { (2.25, 1.) };
        Some(
            div()
                .debug_selector(|| "sheet-wait-note".into())
                .pl(rems(indent))
                .whitespace_nowrap()
                .text_size(rems(size))
                .text_color(theme::text_secondary())
                .child(SharedString::from(text))
                .into_any_element(),
        )
    }

    /// La fila de salidas: «Volver» a los 10 s y «Elegir otra fuente» a los 20 (CA-184.3).
    pub(crate) fn wait_exit(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pressed = self.pressed.as_ref()?;
        let now = cx.background_executor().now();
        let waited = now.saturating_duration_since(pressed.at);
        if waited < BACK_AFTER {
            return None;
        }
        let still = cx.reduce_motion();
        // Solo recién llegado: al abrirse el reproductor la ficha se monta otra vez.
        let fade = |element: gpui::Div, id: &'static str, at: Duration| {
            if still || waited >= at + FADE {
                return element.into_any_element();
            }
            let fade = Animation::new(FADE).with_easing(ease_out_quint());
            element
                .with_animation(id, fade, |element, t| element.opacity(t))
                .into_any_element()
        };
        let television = self.television();
        let key = if television {
            icon::glyph(icon::ARROW_LEFT, theme::text_secondary()).into_any_element()
        } else {
            let border = gpui::Rgba {
                a: 0.42,
                ..theme::text()
            };
            div()
                .debug_selector(|| "sheet-exit-key".into())
                .px(gpui::px(6.))
                .py(gpui::px(2.))
                .border_1()
                .border_color(border)
                .rounded(gpui::px(5.))
                .text_size(rems(0.75))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Esc")
                .into_any_element()
        };
        let back = theme::pointer(div().id("sheet-exit-back"))
            .debug_selector(|| "sheet-exit-back".into())
            .role(Role::Button)
            .aria_label("Volver")
            // La tecla empieza en el borde de la columna, con el título.
            .ml(rems(-0.25))
            .px(rems(0.25))
            .py_1()
            .rounded_md()
            .flex()
            .items_center()
            .gap_2()
            .text_size(rems(if television { TV_SMALL } else { 0.875 }))
            .text_color(theme::text_secondary())
            .child(key)
            .child("Volver");
        let back = input::clickable(
            back,
            Spot::new("wait/back").awake(),
            cx,
            |view, _, window, cx| view.back(window, cx),
        );
        let other = (waited >= OTHER_AFTER).then(|| {
            // 64 px en Televisión y 36 en Escritorio.
            let size = if television {
                (3.2, TV_SMALL)
            } else {
                (2.25, 0.875)
            };
            let other = glass_button_sized("sheet-exit-other", "Elegir otra fuente", size);
            let other = input::clickable(
                other,
                Spot::new("wait/other").awake(),
                cx,
                |view, _, window, cx| view.pick_other(window, cx),
            );
            // 16 px entre las dos, contando el aire del anillo.
            let gap = gpui::px(16. - RING_ROOM);
            fade(div().ml(gap).child(other), "exit-other", OTHER_AFTER)
        });
        Some(
            div()
                .debug_selector(|| "sheet-exit".into())
                .flex()
                .items_center()
                .whitespace_nowrap()
                .child(fade(div().child(back), "exit-back", BACK_AFTER))
                .children(other)
                .into_any_element(),
        )
    }

    /// Deja la espera y abre «Otra versión».
    fn pick_other(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playing.is_some() {
            return self.choose_another(window, cx);
        }
        self.cancel_wait(cx);
        self.other(cx);
    }

    /// En el sitio del botón, el anillo y la fase (CA-184.1 a .3).
    fn wait_status(&self, cx: &Context<Self>) -> AnyElement {
        let phase = if self.revealed.is_some() {
            "Conectando"
        } else if self.answered_addons() == 0 {
            // Sin ninguna respuesta no hay nada que comprobar (CA-184.1).
            "Buscando fuentes…"
        } else {
            "Comprobando fuentes…"
        };
        let television = self.television();
        let (ring, text, gap) = if television {
            (1.4, 1.4, 1.)
        } else {
            (SHEET_ICON, 1.25, 1.125)
        };
        div()
            .id("sheet-wait")
            .debug_selector(|| "sheet-wait".into())
            .role(Role::Status)
            .aria_label(phase)
            .pl(gpui::px(RING_ROOM))
            .map(|row| {
                if television {
                    row.h(rems(3.7))
                } else {
                    // Lo que ocupa el botón, con el aire de su anillo de foco.
                    row.h(rems(SHEET_HEIGHT)).my(gpui::px(RING_ROOM))
                }
            })
            .flex()
            .items_center()
            .gap(rems(gap))
            .whitespace_nowrap()
            .text_size(rems(text))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                div()
                    .debug_selector(|| "sheet-ring".into())
                    .flex()
                    .child(waiting_ring(
                        "movie-pressed",
                        ring,
                        theme::text(),
                        cx.reduce_motion(),
                    )),
            )
            .child(phase)
            .into_any_element()
    }

    /// El botón principal: reproduce la propuesta o resuelve lo que lo impide (CA-177.1 a .4). La
    /// ficha de la serie le cede la pantalla solo para lo que la necesita.
    fn press(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.pressed.is_some() {
            return;
        }
        if self.refresh_stale(cx) {
            self.clicked(cx);
            // La petición queda guardada hasta que se revele la nueva (CA-175.2).
            self.hold(key, cx);
            return;
        }
        let remedy = self.trouble(cx).map(|trouble| trouble.remedy);
        match remedy {
            None if self.revealed.is_some() => {
                self.clicked(cx);
                self.hold(key, cx);
                cx.notify();
                if self.preview {
                    cx.emit(Stage::Play);
                } else {
                    self.play_revealed(window, cx);
                }
            }
            None => {
                self.clicked(cx);
                self.hold(key, cx);
                cx.notify();
                if !self.proposing() {
                    self.search(cx);
                }
            }
            Some(Remedy::Retry) => {
                (self.revealed, self.failed) = (None, None);
                self.load_sources(cx);
            }
            Some(Remedy::Addons) => self.leave_for_addons(cx),
            Some(Remedy::Key) => cx.emit(super::OpenKey),
            Some(Remedy::Catalog) if self.preview => cx.emit(Stage::Leave),
            Some(Remedy::Catalog) => cx.emit(super::Back),
            Some(Remedy::Other) => self.other(cx),
            Some(Remedy::Engine) => self.ask_engine(cx),
        }
    }

    /// Arranca el reloj de un intento de reproducir (HU-180).
    fn clicked(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.timing.click = Some(now);
        self.timing.line("clic", now);
    }

    /// Vuelve a la ficha: busca lo que falte y repone una propuesta caducada.
    pub(crate) fn come_back(&mut self, cx: &mut Context<Self>) {
        if !self.refresh_stale(cx) {
            self.keep_searching(cx);
        }
    }

    /// Si la dirección propuesta caducó, la busca y revela otra vez. Con el fallo a la vista no
    /// hay botón que la reproduzca.
    fn refresh_stale(&mut self, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let stale = self.failed.is_none()
            && self.revealed.as_ref().is_some_and(|of| {
                matches!(of.stream.source, StreamSource::Url(_))
                    && now.saturating_duration_since(of.at) > URL_LIFE
            });
        if stale {
            self.revealed = None;
            self.load_sources(cx);
        }
        stale
    }

    fn other(&mut self, cx: &mut Context<Self>) {
        if self.preview {
            cx.emit(Stage::Other);
        } else {
            self.open_sources(cx);
        }
    }

    fn leave_for_addons(&mut self, cx: &mut Context<Self>) {
        self.upcoming = None;
        cx.emit(super::OpenAddons);
    }

    /// La propuesta que la ficha enseña, si la hay.
    pub(super) fn revealed_stream(&self) -> Option<&Stream> {
        self.revealed.as_ref().map(|of| &of.stream)
    }

    /// Al dejar el reproductor, apunta si la propuesta no respondió (CA-177.4).
    pub(super) fn note_failure(&mut self, cx: &mut Context<Self>) {
        let failed = self
            .playing
            .as_ref()
            .is_some_and(|view| view.read(cx).failed());
        if self.from_sheet && failed {
            self.failed = Some((false, "Puedes probar con otra.".to_owned()));
        }
    }

    /// Lo que impide reproducir desde la ficha, cuando ya no se espera nada.
    pub(super) fn trouble(&mut self, cx: &mut Context<Self>) -> Option<Trouble> {
        if let Some((local, why)) = &self.failed {
            // Sin reproductor o sin motor, otra versión fallaría igual.
            let (title, remedy) = match local {
                true => ("No se puede reproducir", Remedy::Retry),
                false => ("La fuente no respondió", Remedy::Other),
            };
            return Some(Trouble {
                selector: "sheet-failed",
                title,
                text: why.clone(),
                remedy,
                addons_too: false,
                other_too: false,
                no_sources: false,
            });
        }
        let searched = self.search_live || matches!(self.streams, StreamsState::Failed { .. });
        if self.revealed.is_some() || !searched || self.proposing() {
            return None;
        }
        // Detrás del panel de descargar la ficha sigue hablando de reproducir (CA-175.11).
        let downloading = self.download.is_some();
        let mut key = self.table_key_for(false, cx);
        // Una descarga pedida desde la serie no enseña nada: vale como en el panel.
        key.sheet = self.ordered.is_none();
        let engine_on = self.torrents_on(cx).is_some();
        let testing = TestSources::on(cx);
        let subject = self.watch.this();
        let none = |selector, title, text: &str, remedy| Trouble {
            selector,
            title,
            text: text.replace('\n', " "),
            remedy,
            addons_too: false,
            other_too: false,
            no_sources: true,
        };
        Some(match &mut self.streams {
            StreamsState::Loading => return None,
            StreamsState::Failed { message, retryable } => {
                let (_, _, title, text) = sources::failure_texts(message);
                let remedy = if sources::needs_key(message) {
                    Remedy::Key
                } else if *retryable {
                    Remedy::Retry
                } else {
                    Remedy::Catalog
                };
                none("sheet-failure", title, text, remedy)
            }
            StreamsState::Ready(found) => {
                let (tab, qualities) = (key.tab.clone(), key.qualities.clone());
                let table = found.table(key, &self.checks);
                // Con el panel abierto aún no se ha fijado la propuesta, pero la puede haber.
                if downloading && table.lead.is_some() {
                    return None;
                }
                if table.found == 0 {
                    let (kind, title, text) = sources::nothing_texts(&found.report, subject);
                    let remedy = match kind {
                        Nothing::NoAddons => Remedy::Addons,
                        Nothing::Silent | Nothing::Unavailable => Remedy::Retry,
                    };
                    Trouble {
                        addons_too: matches!(kind, Nothing::Unavailable),
                        ..none("sheet-nothing", title, &text, remedy)
                    }
                } else if !table.filtered_out(&qualities, &tab, false)
                    && (!engine_on || !testing)
                    && (table.rows.iter())
                        .any(|row| matches!(row.stream.source, StreamSource::Torrent(_)))
                {
                    // Sin probarlos no se propone ninguno (CA-195.5).
                    let (selector, title, text, remedy) = if engine_on {
                        let text = "Enciende «Probar conexión automáticamente» en Fuentes.";
                        (
                            "sheet-untested",
                            "Fuentes sin comprobar",
                            text,
                            Remedy::Addons,
                        )
                    } else {
                        let text = "Sin él no se pueden comprobar las fuentes.";
                        let title = "Activa el motor de torrents";
                        ("sheet-engine", title, text, Remedy::Engine)
                    };
                    Trouble {
                        no_sources: false,
                        other_too: true,
                        ..none(selector, title, text, remedy)
                    }
                } else {
                    let (selector, title) = if table.filtered_out(&qualities, &tab, false) {
                        ("sheet-filtered", "Ninguna fuente coincide con tus filtros")
                    } else {
                        // Las hay y ninguna sirve para proponerla: sin semillas, caídas u ocultas.
                        ("sheet-unready", "Ninguna fuente está lista")
                    };
                    Trouble {
                        no_sources: false,
                        ..none(selector, title, "Míralas en «Otra versión».", Remedy::Other)
                    }
                }
            }
        })
    }

    /// Cancela lo que se esté preguntando y probando (CA-175.1).
    pub(crate) fn stop_search(&mut self) {
        self.pressed = None;
        self.timing.click = None;
        self.cancel_checks();
        self.lookup.clear();
        self.search_live = false;
    }

    /// Si la lista hace falta: se ve, o la ficha busca. Al retomar sin lista no se prueba nada.
    pub(super) fn wants_sources(&self) -> bool {
        self.sources_open || (self.search_live && self.switch.is_none())
    }

    pub(super) fn await_proposal(&mut self, cx: &mut Context<Self>) {
        self.lookup.push(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PROPOSAL_WAIT).await;
            this.update(cx, |view, cx| {
                view.overdue = true;
                cx.notify();
            })
            .ok();
        }));
    }

    /// Fija la propuesta y la cambia si después responde una mejor (CA-195.4). Si ya se había pulsado, no espera a
    /// los demás por una del primer nivel (CA-181.1) y pide reproducirla: a la ficha de la serie,
    /// o a quien llama si devuelve `true`.
    pub(super) fn reveal(&mut self, cx: &mut Context<Self>) -> bool {
        // La que puso la ficha, y aún nadie usó, admite una mejor.
        let current = (self.revealed.as_ref())
            .filter(|of| of.shown.is_some())
            .map(|of| of.stream.clone());
        if (self.revealed.is_some() && current.is_none())
            || self.download.is_some()
            || !self.search_live
            || self.switch.is_some()
            || !self.has_sheet()
        {
            return false;
        }
        let at = self.asked_at;
        let at = at.unwrap_or_else(|| cx.background_executor().now());
        let mut key = self.table_key(cx);
        // Una descarga pedida desde la serie no enseña nada: vale como en el panel.
        key.sheet = self.ordered.is_none();
        // Mientras faltan addons o pruebas, la tabla solo propone la que lo cumple todo.
        let testing = (self.checks.links.values()).any(|link| matches!(link, Link::Testing { .. }));
        let waiting =
            current.is_none() && (!self.unanswered.is_empty() || testing) && !self.overdue;
        key.searching = waiting;
        // El orden de llegada es del panel: no cambia la propuesta.
        key.late.clear();
        let StreamsState::Ready(found) = &mut self.streams else {
            return false;
        };
        let now = cx.background_executor().now();
        let untimed =
            !self.timing.valid && tracing::enabled!(target: timing::TARGET, tracing::Level::DEBUG);
        let mut table = found.table(key.clone(), &self.checks);
        if let Some(current) = current {
            if let Some((_, id)) = table.lead
                && let Some(new) = table.rows.iter().find(|source| source.id == id)
                && let Some(old) = table.rows.iter().find(|source| source.stream == current)
                && new.improves(old, key.uhd)
            {
                self.revealed = Some(Proposal {
                    stream: new.stream.clone(),
                    badges: new.badges(),
                    at,
                    shown: Some(now),
                });
            }
            return false;
        }
        let mut valid = table.lead.is_some();
        // Esperando, las demás salen de otra tabla, solo si sirve.
        if !valid && waiting && (untimed || self.pressed.is_some()) {
            key.searching = false;
            let early = found.table(key.clone(), &self.checks);
            valid = early.lead.is_some();
            if self.pressed.is_some()
                && early
                    .lead
                    .is_some_and(|(_, id)| early.first_level(id, &key))
            {
                table = early;
            }
        }
        if untimed && valid {
            self.timing.valid = true;
            self.timing.line("primera_valida", now);
        }
        self.revealed = table.lead.and_then(|(_, id)| {
            let source = table.rows.iter().find(|source| source.id == id)?;
            Some(Proposal {
                stream: source.stream.clone(),
                badges: source.badges(),
                at,
                shown: Some(cx.background_executor().now()),
            })
        });
        if !self.timing.proposal && self.revealed.is_some() {
            self.timing.proposal = true;
            self.timing.line("propuesta", now);
        }
        if self.pressed.is_none() || self.revealed.is_none() {
            return false;
        }
        // Con otro diálogo encima ya no se espera que se abra el reproductor.
        if input::top_dialog(cx).is_some() {
            self.release(cx);
            return false;
        }
        if self.preview {
            cx.emit(Stage::Play);
        }
        !self.preview
    }

    /// Calidad y audio de la fuente guardada, para «Actividad».
    pub(super) fn download_traits(&mut self, stream: &Stream, cx: &gpui::App) -> Option<String> {
        let key = self.table_key(cx);
        let StreamsState::Ready(found) = &mut self.streams else {
            return None;
        };
        let table = found.table(key, &self.checks);
        let badges = table
            .rows
            .iter()
            .find(|row| row.stream == *stream)?
            .badges();
        let audio = badges.audio.as_ref().map(|(_, name)| name.to_string());
        let traits: Vec<_> = badges.quality.iter().cloned().chain(audio).collect();
        (!traits.is_empty()).then(|| traits.join(" · "))
    }

    /// La persona eligió otra versión en el panel: pasa a ser la de la ficha.
    pub(super) fn chose(&mut self, stream: &Stream, cx: &mut Context<Self>) {
        (self.from_sheet, self.failed) = (false, None);
        // Lo que no se pudo descargar era de la anterior.
        if !self.sources_open || self.download.is_none() {
            self.saving = None;
        }
        self.clicked(cx);
        let at = self.asked_at;
        let at = at.unwrap_or_else(|| cx.background_executor().now());
        let key = self.table_key(cx);
        if let StreamsState::Ready(found) = &mut self.streams
            && let Some(source) =
                (found.table(key, &self.checks).rows.iter()).find(|source| source.stream == *stream)
        {
            self.revealed = Some(Proposal {
                stream: stream.clone(),
                badges: source.badges(),
                at,
                shown: None,
            });
        }
    }

    /// Reproduce la propuesta igual que al elegirla en el panel (CA-175.5).
    pub(super) fn play_revealed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stream) = self.revealed.as_ref().map(|of| of.stream.clone()) else {
            return;
        };
        self.from_sheet = true;
        if let Some(proposal) = &mut self.revealed {
            proposal.shown = None;
        }
        self.play(&stream, window, cx);
        self.sheet_failed(cx);
    }

    /// El fallo se lee en la ficha, sin probar con otra (CA-177.4).
    pub(super) fn sheet_failed(&mut self, cx: &mut Context<Self>) {
        let Some(why) = self.message.take() else {
            return;
        };
        self.release(cx);
        self.timing.click = None;
        let local = self.player.is_err() || *self.torrents.read(cx).engine() == Engine::Stopping;
        self.failed = Some((local, why));
        // La ficha de un episodio es la de su serie.
        if matches!(self.watch, Watch::Episode(..)) {
            cx.emit(super::Back);
        }
    }

    /// Si aún puede llegar una propuesta. Sin ella y sin nada en marcha, la ficha dice por qué.
    pub(super) fn proposing(&self) -> bool {
        self.revealed.is_none()
            && self.search_live
            && match &self.streams {
                StreamsState::Loading => true,
                StreamsState::Failed { .. } => false,
                StreamsState::Ready(_) => !self.unanswered.is_empty() || self.checks.busy() > 0,
            }
    }

    /// El botón principal, lo que va sobre él (insignias o por qué no se puede) y si todavía no hay
    /// qué descargar.
    pub(super) fn main_action(
        &mut self,
        label: String,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>, bool) {
        // También la ficha de un episodio que ya se está abriendo.
        if !self.has_sheet() && self.pressed.is_none() {
            let play = input::clickable(
                primary_button("movie-play", label).when(self.television(), tall),
                Spot::new(sources::TRIGGER).initial(),
                cx,
                |view, _, _, cx| view.open_sources(cx),
            );
            return (play.into_any_element(), None, false);
        }
        let pending = self.proposing();
        let trouble = self.trouble(cx);
        if trouble.is_some() {
            self.release(cx);
        }
        let television = self.television();
        // En Televisión, la píldora grande; en Escritorio, la de la maqueta.
        let face = |label: String, icon: AnyElement| {
            if television {
                primary_with("movie-play", label, icon)
            } else {
                sheet_primary("movie-play", label, icon)
            }
        };
        if self.pressed.is_some() {
            input::seal(cx);
            let badges = self.badges(pending, key, cx);
            return (self.wait_status(cx), Some(badges), true);
        }
        let button = if pending {
            // Mientras busca, solo el anillo centrado: el texto guarda el ancho sin verse.
            let still = cx.reduce_motion();
            let size = if television { 1.25 } else { SHEET_ICON };
            let icon = waiting_ring("movie-searching-icon", size, theme::on_ivory(), still);
            let ring = waiting_ring("movie-searching", size, theme::on_ivory(), still);
            primary_pressed("movie-play", label.clone(), icon, ring, television, true)
                .aria_label("Cargando")
                .debug_selector(|| "movie-searching".into())
        } else if let Some(Trouble { remedy, .. }) = trouble {
            let glyph = if television {
                icon::glyph(remedy.icon(), theme::on_ivory())
            } else {
                sheet_glyph(remedy.icon(), theme::on_ivory())
            };
            face(remedy.label().into(), glyph.into_any_element())
        } else {
            let play = if television {
                primary_button("movie-play", label)
            } else {
                sheet_primary("movie-play", label, sheet_glyph(PLAY, theme::on_ivory()))
            };
            play.debug_selector(|| "sheet-play".into())
        };
        let mut spot = Spot::new(key).initial();
        // Sin «Descargar» al lado, «Otra versión» es lo que sigue (CA-178.2).
        if television && self.download_key().is_none() {
            spot = spot.toward(Dir::Right, sources::TRIGGER);
        }
        let play = input::clickable(
            button.when(television, tall),
            spot,
            cx,
            move |view, _, window, cx| view.press(key, window, cx),
        );
        let off = pending || trouble.as_ref().is_some_and(|trouble| trouble.no_sources);
        // Mientras llega la ficha solo se guarda su sitio (CA-54.5).
        let badges = if self.detail.waiting() {
            div().h(rems(line_height(television))).into_any_element()
        } else if let Some(trouble) = trouble {
            self.explain(trouble, cx)
        } else {
            self.badges(pending, key, cx)
        };
        (play.into_any_element(), Some(badges), off)
    }

    fn explain(&self, trouble: Trouble, cx: &mut Context<Self>) -> AnyElement {
        let addons = trouble.addons_too.then(|| {
            input::clickable(
                // El texto queda alineado con el de arriba, como «Leer más».
                link("movie-addons", "Ir a Fuentes", self.television()).ml(rems(-0.5)),
                Spot::new("movie/addons"),
                cx,
                |view, _, _, cx| view.leave_for_addons(cx),
            )
        });
        let selector = trouble.selector;
        div()
            .debug_selector(move || selector.into())
            .min_h(rems(line_height(self.television())))
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(trouble.title))
            .child(
                div()
                    .text_sm()
                    .when(self.television(), |text| text.text_size(rems(TV_SMALL)))
                    .text_color(theme::text_secondary())
                    .child(trouble.text),
            )
            .children(addons)
            .children(trouble.other_too.then(|| {
                input::clickable(
                    link(sources::TRIGGER, "Otra versión", self.television()).ml(rems(-0.5)),
                    Spot::new(sources::TRIGGER),
                    cx,
                    |view, _, _, cx| view.other(cx),
                )
            }))
            .into_any_element()
    }

    /// El foco del «Descargar» que hay junto al botón principal, si lo hay.
    fn download_key(&self) -> Option<&'static str> {
        if self.preview {
            Some(crate::screens::series::DOWNLOAD)
        } else {
            matches!(self.watch, Watch::Movie(_)).then_some(super::download::TRIGGER)
        }
    }

    fn badges(&self, pending: bool, play: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let television = self.television();
        let line = div()
            .min_h(rems(line_height(television)))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(rems(if television { 0.6 } else { 0.5 }));
        let tv_badge = |badge: gpui::Div| {
            badge
                .h(rems(TV_BADGE))
                .px(rems(0.7))
                .rounded(rems(0.4))
                .text_size(rems(TV_SMALL))
        };
        let line = match &self.revealed {
            Some(of) => {
                let now = cx.background_executor().now();
                let fresh = !cx.reduce_motion()
                    && (of.shown).is_some_and(|at| now.saturating_duration_since(at) < FADE);
                let chips =
                    chips(&of.badges, television).map(|badge| badge.when(television, tv_badge));
                line.children(chips.enumerate().map(|(i, badge)| {
                    if !fresh {
                        return badge.into_any_element();
                    }
                    let fade = Animation::new(FADE).with_easing(ease_out_quint());
                    badge
                        .with_animation(("badge-reveal", i), fade, |badge, t| badge.opacity(t))
                        .into_any_element()
                }))
            }
            None if pending => line.children(ghost_widths(television).map(|width| {
                badge_ghost(width)
                    .when(television, |ghost| ghost.h(rems(TV_BADGE)))
                    .debug_selector(|| "badge-ghost".into())
            })),
            None => line,
        };
        let curtain = self.curtain(cx);
        let separated = self.revealed.is_some() || pending;
        let other = link("movie-other", "Otra versión", television)
            .debug_selector(|| "sheet-other".into())
            .when(television, |other| {
                other.text_color(theme::text_secondary())
            })
            .child(icon::glyph(icon::CHEVRON_RIGHT, theme::text()).size_4());
        // Se dibuja encima de los botones, pero en el mando va tras «Descargar» (CA-178.2).
        let mut spot = Spot::new(sources::TRIGGER);
        if television {
            spot = spot.toward(Dir::Left, self.download_key().unwrap_or(play));
            if self.preview || matches!(self.watch, Watch::Movie(_)) {
                spot = spot.toward(Dir::Right, crate::widgets::add_to_panel::TRIGGER);
            }
        }
        let rest = div()
            .flex()
            .items_center()
            .gap(rems(if television { 0.6 } else { 0.5 }))
            .children(separated.then(|| {
                div()
                    .w_px()
                    .h(rems(0.875))
                    .mx(rems(0.375))
                    .bg(theme::border())
            }))
            .child(input::clickable(other, spot, cx, |view, _, _, cx| {
                view.other(cx)
            }));
        line.child(veil(rest, "sheet-other-veil", curtain))
            .into_any_element()
    }
}

/// El anillo de espera; quieto con «Reducir movimiento».
pub(crate) fn waiting_ring(
    id: &'static str,
    size: f32,
    ink: gpui::Rgba,
    still: bool,
) -> AnyElement {
    let ring = svg()
        .data(icon::RING)
        .size(rems(size))
        .flex_none()
        .text_color(ink);
    if still {
        return ring.into_any_element();
    }
    ring.with_animation(id, Animation::new(TURN).repeat(), |ring, turned| {
        ring.with_transformation(Transformation::rotate(percentage(turned)))
    })
    .into_any_element()
}

/// Los huecos, con el ancho de las insignias que suelen llegar (rem).
fn ghost_widths(television: bool) -> [f32; 3] {
    if television {
        [4., 6., 4.5]
    } else {
        [3.25, 5., 3.5]
    }
}

/// Un enlace de la línea de insignias.
fn link(id: &'static str, label: &'static str, television: bool) -> gpui::Stateful<gpui::Div> {
    theme::pointer(div().id(id))
        .role(Role::Button)
        .aria_label(label)
        .px_2()
        // Tan alto como la línea: aparecer no mueve lo de abajo.
        .h(rems(line_height(television)))
        .rounded_md()
        .flex()
        .items_center()
        .gap_1()
        .text_size(rems(if television { 1.2 } else { 0.8125 }))
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            div()
                .debug_selector(move || format!("{id}-label"))
                .child(label),
        )
}

/// El icono de subtítulos y su idioma, o que no trae (HU-175 y HU-176).
pub(crate) fn subtitles_mark(subbed: Subbed, ink: gpui::Rgba) -> gpui::Div {
    let row = div().flex().items_center().gap_1p5();
    match subbed {
        Subbed::Without => row.child("Sin subtítulos"),
        Subbed::With(language) => row
            .child(icon::glyph(icon::CAPTIONS, ink).size_4())
            .children(language.map(|language| match language {
                // Sin un marco más (AD-225).
                Language::Spanish | Language::SpanishLatam | Language::SpanishSpain => {
                    div().child("ES").into_any_element()
                }
                language => language_flag(language, ink).into_any_element(),
            })),
    }
}

/// Calidad, audio y subtítulos; sin calidad conocida se dice, y lo demás no sale.
fn chips(of: &Badges, television: bool) -> impl Iterator<Item = gpui::Div> {
    let row = || div().flex().items_center().gap_1p5();
    let text = |text: &str| SharedString::from(text.to_owned());
    let quality = match of.quality.as_deref() {
        Some(quality) => badge(text(quality)),
        None => badge("Calidad sin indicar").text_color(theme::text_secondary()),
    };
    let quality = Some(quality.debug_selector(|| "badge-quality".into()));
    let audio = of.audio.as_ref().map(|(language, name)| {
        badge(
            row()
                .child(
                    div()
                        .flex_none()
                        .debug_selector(|| "badge-flag".into())
                        .child(if television {
                            language_flag(*language, theme::text()).into_any_element()
                        } else {
                            badge_flag(*language, theme::text()).into_any_element()
                        }),
                )
                .child(
                    div()
                        .debug_selector(|| "badge-label".into())
                        .child(text(name)),
                ),
        )
        .debug_selector(|| "badge-audio".into())
    });
    let subtitles = of.subtitles.map(|subbed| {
        badge(subtitles_mark(subbed, theme::text())).debug_selector(|| "badge-subtitles".into())
    });
    let border = gpui::Rgba {
        a: 0.42,
        ..theme::text()
    };
    [quality, audio, subtitles]
        .into_iter()
        .flatten()
        .map(move |chip| chip.when(!television, |chip| chip.border_color(border)))
}
