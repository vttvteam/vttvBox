//! Descargar desde la ficha de serie, sin paneles (HU-187): el menú «…» de cada episodio y
//! «Descargar temporada».

use super::{Load, SeriesView};
use crate::input::{self, Dir, Spot, actions::GoBack};
use crate::movie_view::download::{Order, pending_order, status_of};
use crate::movie_view::{OpenActivity, OpenDownloads};
use crate::theme;
use crate::widgets::button::{icon_button, icon_text_button, tall};
use crate::widgets::icon;
use application::{DownloadState, ProgressEntry, SavedTitle};
use domain::Episode;
use gpui::{
    Anchor, AnyElement, Context, FontWeight, Stateful, Window, accesskit::Role, anchored, div,
    prelude::*, rems,
};
use std::time::{SystemTime, UNIX_EPOCH};

/// Foco del «Descargar» de la ficha, el del episodio que toca.
pub(crate) const TRIGGER: &str = "series/download";
/// Menú «…» de un episodio.
const MENU: &str = "episode-menu";
/// Foco de «Descargar temporada» y de lo que se dice en su lugar.
const SEASON: &str = "series/season-download";
const ORDER: &str = "series/order";

/// La clave de foco del «…» del episodio en la posición `i`.
pub(super) fn more_key(i: usize) -> String {
    format!("series/episode/{i}/more")
}

impl SeriesView {
    /// El «…» de la tarjeta `i` y, abierto, su menú (CA-187.1).
    pub(super) fn episode_more(
        &self,
        i: usize,
        episode: &Episode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = format!("Más acciones del episodio {}", episode.number);
        let key = more_key(i);
        let dots = icon_button(
            ("episode-more", i),
            icon::ELLIPSIS,
            name,
            Some(&key),
            theme::text(),
        )
        .size(rems(2.))
        .debug_selector(move || format!("episode-more-{i}"))
        // Encima de la tarjeta: no la abre.
        .occlude();
        let mut spot = Spot::new(key)
            .in_list(&self.episodes_scroll, i)
            .toward(Dir::Up, format!("series/episode/{i}"))
            .toward(Dir::Right, format!("series/episode/{}", i + 1));
        spot = spot.toward(Dir::Left, format!("series/episode/{i}"));
        let dots = input::clickable(dots, spot, cx, move |view, _, _, cx| {
            cx.stop_propagation();
            view.menu = Some(i);
            input::open_dialog(MENU, cx);
            cx.notify();
        });
        let menu = (self.menu == Some(i)).then(|| self.episode_menu(i, episode, cx));
        div()
            .absolute()
            .right_1()
            .bottom_0()
            .children(menu)
            .child(dots)
            .into_any_element()
    }

    fn episode_menu(&self, i: usize, episode: &Episode, cx: &mut Context<Self>) -> AnyElement {
        let watched = self
            .saved_episode(episode)
            .is_some_and(|entry| entry.watched);
        let television = self.television();
        let item = |id: &'static str, glyph: &'static [u8], label: &'static str| {
            let row = theme::pointer(div().id(id))
                .debug_selector(move || id.into())
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded_md()
                .whitespace_nowrap()
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon::glyph(glyph, theme::text()).size_5())
                .child(label);
            if television { tall(row) } else { row }
        };
        let spot = |id: &'static str| Spot::new(format!("series/menu/{id}")).in_dialog(MENU);
        let chosen = episode.clone();
        let download: Stateful<_> = item("menu-download", icon::DOWNLOAD, "Descargar")
            .when(!episode.aired, |row| row.opacity(0.4));
        let download = input::clickable(
            download,
            spot("download").initial(),
            cx,
            move |view, _, window, cx| view.download_episode(chosen.clone(), window, cx),
        );
        let chosen = episode.clone();
        let open = input::clickable(
            item("menu-open", icon::ARROW_RIGHT, "Ir al episodio"),
            spot("open"),
            cx,
            move |view, _, window, cx| {
                view.close_menu(cx);
                input::open_screen_from(format!("series/episode/{i}"), cx);
                view.enter_episode(chosen.clone(), window, cx);
            },
        );
        let chosen = episode.clone();
        let label = if watched {
            "Marcar como no visto"
        } else {
            "Marcar como visto"
        };
        let mark = input::clickable(
            item("menu-watched", icon::CHECK, label),
            spot("watched"),
            cx,
            move |view, _, _, cx| view.mark(&chosen, !watched, cx),
        );
        let menu = div()
            .debug_selector(|| "episode-menu".into())
            .p_1()
            .flex()
            .flex_col()
            .rounded_lg()
            .bg(gpui::Rgba {
                a: 1.,
                ..theme::glass_panel()
            })
            .border_1()
            .border_color(theme::border())
            .shadow_lg()
            .text_color(theme::text())
            .child(download)
            .child(open)
            .child(mark)
            .on_mouse_down_out(cx.listener(|view, _, _, cx| view.close_menu(cx)))
            .on_action(cx.listener(|view, _: &GoBack, _, cx| view.close_menu(cx)));
        // Sobre el «…», pegado a su borde derecho y sin salirse de la ventana.
        let place = div().absolute().top_0().right_0().child(
            anchored()
                .anchor(Anchor::BottomRight)
                .snap_to_window()
                .child(menu),
        );
        input::dialog(MENU, place, cx)
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            input::close_dialog(MENU, cx);
            cx.notify();
        }
    }

    /// Lo que ya está en «Descargas» se enseña; lo demás se pide con su propuesta (CA-187.2).
    fn download_episode(&mut self, episode: Episode, window: &mut Window, cx: &mut Context<Self>) {
        if !episode.aired {
            return;
        }
        self.close_menu(cx);
        let at = Some((episode.season, episode.number));
        match status_of(&self.series, at, cx) {
            Some(of) if of.download.state == DownloadState::Done => cx.emit(OpenDownloads),
            Some(_) => cx.emit(OpenActivity),
            None => self.place_order(episode, Order::One, window, cx),
        }
    }

    /// Los emitidos de la temporada a la vista que no estén ya en «Descargas» (CA-187.3).
    fn download_season(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Load::Ready(episodes) = &self.episodes else {
            return;
        };
        let missing: Vec<_> = (episodes.iter())
            .filter(|of| of.aired)
            .filter(|of| status_of(&self.series, Some((of.season, of.number)), cx).is_none())
            .cloned()
            .collect();
        match missing.first().cloned() {
            Some(first) => self.place_order(first, Order::Season(missing), window, cx),
            None => {
                (self.order, self.nothing_new) = (None, true);
                cx.notify();
            }
        }
    }

    /// El aviso del pedido de temporada en la ficha de pruebas.
    #[cfg(test)]
    pub(crate) fn season_note_for_test(&self, cx: &gpui::App) -> Option<String> {
        self.order.as_ref()?.read(cx).batch_notice()?.1
    }

    /// Comprueba dos activaciones en el mismo turno, antes de recibir la propuesta.
    #[cfg(test)]
    pub(crate) fn repeat_season_order_for_test(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.download_season(window, cx);
        let first = self.order.clone();
        self.download_season(window, cx);
        first.is_some() && first == self.order
    }

    /// Una vista del episodio, que no se ve, busca su propuesta y la descarga.
    fn place_order(
        &mut self,
        episode: Episode,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let episodes = match &order {
            Order::One => vec![(episode.season, episode.number)],
            Order::Season(episodes) => episodes.iter().map(|of| (of.season, of.number)).collect(),
        };
        if let Some(view) = pending_order(&self.series, &episodes, cx) {
            if self.order.as_ref() != Some(&view) {
                cx.observe(&view, |_, _, cx| cx.notify()).detach();
                (self.order, self.nothing_new) = (Some(view), false);
                cx.notify();
            }
            return;
        }
        let view = self.episode_view(episode, window, cx);
        cx.observe(&view, |_, _, cx| cx.notify()).detach();
        view.update(cx, |view, cx| view.order(order, cx));
        (self.order, self.nothing_new) = (Some(view), false);
        cx.notify();
    }

    /// Se quita de la pantalla al cambiar de temporada: la descarga sigue.
    pub(super) fn forget_order(&mut self) {
        (self.order, self.nothing_new) = (None, false);
    }

    /// «Descargar temporada» y, debajo de la barra, cómo va lo pedido.
    pub(super) fn season_download(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Load::Ready(episodes) = &self.episodes else {
            return None;
        };
        if !episodes.iter().any(|of| of.aired) {
            return None;
        }
        // Sin caja hasta el puntero, como en la maqueta.
        let clear = gpui::Rgba {
            a: 0.,
            ..theme::surface_2()
        };
        let face = icon_text_button(
            "season-download",
            icon::DOWNLOAD,
            "Descargar temporada",
            clear,
            theme::text(),
        )
        .flex_none();
        let face = if self.television() { tall(face) } else { face };
        let season = input::clickable(face, Spot::new(SEASON), cx, |view, _, window, cx| {
            view.download_season(window, cx);
        })
        .debug_selector(|| "season-download".into());
        let notice = (self.order.as_ref())
            .and_then(|view| view.update(cx, |view, cx| view.download_notice(ORDER, false, cx)));
        let nothing = self.nothing_new.then(|| {
            div()
                .debug_selector(|| "season-nothing".into())
                .text_color(theme::text_secondary())
                .child("No hay episodios nuevos que descargar.")
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(season)
                .children(notice)
                .children(nothing)
                .into_any_element(),
        )
    }

    /// Guarda el episodio como visto, o lo olvida.
    fn mark(&mut self, episode: &Episode, watched: bool, cx: &mut Context<Self>) {
        self.close_menu(cx);
        let Some((progress, profile)) = &self.progress else {
            return;
        };
        let (season, number) = (Some(episode.season), Some(episode.number));
        let result = if watched {
            let saved = self.saved_episode(episode);
            // La posición al final: así tampoco queda en «Continuar viendo».
            let length = saved
                .and_then(|entry| entry.duration_secs)
                .or_else(|| episode.runtime_minutes.map(|of| f64::from(of) * 60.))
                .filter(|&length| length > 0.)
                .unwrap_or(1.);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |of| i64::try_from(of.as_millis()).unwrap_or(i64::MAX));
            progress.save(
                *profile,
                &ProgressEntry {
                    title: SavedTitle::from(&self.series),
                    season,
                    episode: number,
                    position_secs: length,
                    duration_secs: Some(length),
                    updated_at_ms: now,
                    watched: true,
                    source: saved.and_then(|entry| entry.source.clone()),
                },
            )
        } else {
            progress.remove(*profile, self.series.kind, self.series.id, season, number)
        };
        if let Err(error) = result {
            tracing::warn!(%error, "no se pudo marcar el episodio");
        }
        self.reload_progress();
        cx.emit(crate::movie_view::PlaybackChanged);
        cx.notify();
    }
}
