//! El indicador de la barra y «Actividad»: lo que se está descargando, en cualquier pantalla
//! (HU-186).

use super::CatalogView;
use crate::input::{self, Spot, actions::GoBack};
use crate::movie_view::download::{Downloads, portion, state_text};
use crate::screens::sources::video_size;
use crate::shell::Destination;
use crate::theme;
use crate::torrent_panel::{Engine, TorrentPanel};
use crate::widgets::button::{RING_ROOM, button, icon_button, named};
use crate::widgets::icon;
use application::{DownloadError, DownloadState, DownloadStatus, NavPlace};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, ScrollHandle, Window, accesskit::Role, div, img,
    prelude::*, px, relative, rems,
};
use std::time::Duration;

/// Diálogo de «Actividad».
pub(super) const ACTIVITY: &str = "activity";
/// El indicador, al que vuelve el foco.
const TRIGGER: &str = "shell/activity";
/// Cada cuánto se mira si cambió alguna descarga.
const REFRESH: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Activity {
    open: bool,
    /// Lo último que se pintó.
    seen: Vec<DownloadStatus>,
    scroll: ScrollHandle,
    resume_after_consent: Vec<i64>,
}

fn running(of: &DownloadStatus) -> bool {
    matches!(
        of.download.state,
        DownloadState::Active | DownloadState::Waiting
    )
}

fn stopped(of: &DownloadStatus) -> bool {
    matches!(
        of.download.state,
        DownloadState::Paused(_) | DownloadState::Failed(_)
    )
}

fn indicator_items(list: &[DownloadStatus]) -> (&'static str, Vec<&DownloadStatus>) {
    let group = |of: &DownloadStatus| match of.download.state {
        DownloadState::Active => Some((0, "Descargando")),
        DownloadState::Waiting => Some((1, "En espera")),
        DownloadState::Paused(_) => Some((2, "En pausa")),
        DownloadState::Failed(_) => Some((3, "Detenidas")),
        _ => None,
    };
    let Some(category) = list.iter().filter_map(group).min() else {
        return ("Actividad", Vec::new());
    };
    let items = list
        .iter()
        .filter(|of| group(of) == Some(category))
        .collect();
    (category.1, items)
}

impl CatalogView {
    /// Repinta mientras las descargas cambien, para que avancen sus porcentajes.
    pub(super) fn watch_downloads(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                let alive = this.update(cx, |view, cx| {
                    let list = Downloads::get(cx).map(|downloads| downloads.list());
                    let list = list.unwrap_or_default();
                    if list != view.activity.seen {
                        view.activity.seen = list;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    pub(super) fn open_activity(&mut self, cx: &mut Context<Self>) {
        if !self.activity.open {
            self.activity.open = true;
            input::restore_dialog(ACTIVITY, TRIGGER, cx);
            cx.notify();
        }
    }

    pub(super) fn close_activity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.activity.open = false;
        input::close_dialog(ACTIVITY, cx);
        if input::top_dialog(cx).is_none()
            && !Downloads::get(cx)
                .is_some_and(|queue| queue.list().iter().any(|of| running(of) || stopped(of)))
        {
            if let Some(player) = self.current_playback(cx).cloned() {
                let player = player.read(cx);
                let handle = player.playback_focus();
                window.focus(&handle, cx);
            } else {
                input::refocus("shell/avatar", cx);
            }
        }
        cx.notify();
    }

    /// «Descargando N» junto al avatar, solo con algo sin terminar (CA-186.1).
    pub(super) fn activity_indicator(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = Downloads::get(cx)?.list();
        let (state, pending) = indicator_items(&list);
        if pending.is_empty() && !self.activity.open {
            return None;
        }
        let label = if pending.is_empty() {
            "Actividad".into()
        } else {
            format!("{state} {}", pending.len())
        };
        let part = pending.iter().map(|of| portion(&of.download)).sum::<f32>()
            / pending.len().max(1) as f32;
        let side = crate::shell::side(theme::nav(cx));
        // A un lado, un icono suelto como los de la barra, con el avance debajo: con el texto
        // sería más ancho que ella y la empujaría hacia el contenido. El nombre sale al
        // apuntarlo o enfocarlo.
        let pill = match side {
            None => div()
                .h(rems(2.25))
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .rounded_full()
                .whitespace_nowrap()
                .bg(theme::surface_2())
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon::progress_ring(part, 1., theme::text()))
                .child(label.clone()),
            Some(_) => div()
                .relative()
                .size(rems(2.75))
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .when(self.activity.open, |face| face.bg(theme::surface_2()))
                .hover(|face| face.bg(theme::hover()))
                .child(icon::glyph(icon::DOWNLOAD, theme::text()))
                .child(
                    div()
                        .absolute()
                        .left(rems(0.625))
                        .right(rems(0.625))
                        .bottom(px(4.))
                        .h(px(3.))
                        .rounded_full()
                        .bg(theme::progress_track())
                        .child(
                            div()
                                .h_full()
                                .w(relative(part.clamp(0., 1.)))
                                .rounded_full()
                                .bg(theme::ivory()),
                        ),
                ),
        };
        let indicator = named(
            div()
                .id("activity-indicator")
                .debug_selector(|| "activity-indicator".into())
                .p(px(RING_ROOM))
                .map(|el| match side {
                    None => el.rounded_full(),
                    Some(_) => el.rounded(px(8. + RING_ROOM)),
                })
                .cursor_pointer()
                .child(pill),
            label,
            Some(TRIGGER),
        );
        Some(
            input::clickable(
                indicator,
                Spot::new(TRIGGER).in_bar(side),
                cx,
                |view, _, _, cx| view.open_activity(cx),
            )
            .into_any_element(),
        )
    }

    fn resume_activity(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        let Some(downloads) = Downloads::get(cx).filter(|_| !ids.is_empty()) else {
            return;
        };
        let engine_was_on = *self.torrents.read(cx).engine() == Engine::On;
        cx.spawn(async move |this, cx| {
            let waiting = cx
                .background_executor()
                .spawn(async move {
                    let mut waiting = Vec::new();
                    for id in ids {
                        match downloads.resume_with_consent(id) {
                            Err(DownloadError::EngineOff) => waiting.push(id),
                            Err(error) => tracing::warn!(%error, "no se pudo reanudar la descarga"),
                            Ok(()) => {}
                        }
                    }
                    waiting
                })
                .await;
            this.update(cx, |view, cx| {
                if !waiting.is_empty() {
                    if *view.torrents.read(cx).engine() == Engine::On {
                        if !engine_was_on {
                            view.resume_activity(waiting, cx);
                        }
                    } else {
                        view.activity.resume_after_consent.extend(waiting);
                        view.activity.resume_after_consent.sort_unstable();
                        view.activity.resume_after_consent.dedup();
                        view.torrents.update(cx, TorrentPanel::ask);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn activity_engine_changed(
        &mut self,
        panel: gpui::Entity<TorrentPanel>,
        cx: &mut Context<Self>,
    ) {
        match panel.read(cx).engine() {
            Engine::On => {
                let ids = std::mem::take(&mut self.activity.resume_after_consent);
                self.resume_activity(ids, cx);
            }
            Engine::Off | Engine::Failed(_) => self.activity.resume_after_consent.clear(),
            _ => {}
        }
        cx.notify();
    }

    /// La lista, bajo el indicador (CA-186.2).
    pub(super) fn activity_panel(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.activity.open {
            return None;
        }
        let mut list = Downloads::get(cx)?.list();
        list.sort_by_key(|of| of.download.state == DownloadState::Done);
        let close = input::clickable(
            icon_button(
                "activity-close",
                icon::CLOSE,
                "Cerrar",
                Some("activity/close"),
                theme::text(),
            ),
            Spot::new("activity/close").in_dialog(ACTIVITY).initial(),
            cx,
            |view, _, window, cx| view.close_activity(window, cx),
        );
        let rows: Vec<_> = (list.iter().enumerate())
            .map(|(i, of)| self.activity_row(i, of, window, cx))
            .collect();
        let ids: Vec<_> = (list.iter().filter(|of| running(of)))
            .map(|of| of.download.id)
            .collect();
        let halted: Vec<_> = (list.iter().filter(|of| stopped(of)))
            .map(|of| of.download.id)
            .collect();
        let all = (!ids.is_empty() || !halted.is_empty()).then(|| {
            let pause = !ids.is_empty();
            let label = if pause {
                "Pausar todo"
            } else {
                "Reanudar todo"
            };
            let face = button("activity-all", label, theme::surface_2())
                .role(Role::Button)
                .py_2();
            let all = input::clickable(
                face,
                Spot::new("activity/all").in_dialog(ACTIVITY),
                cx,
                move |view, _, _, cx| {
                    let Some(downloads) = Downloads::get(cx) else {
                        return;
                    };
                    if pause {
                        downloads.pause_all(&ids);
                    } else {
                        view.resume_activity(halted.clone(), cx);
                    }
                    cx.notify();
                },
            )
            .debug_selector(move || format!("activity-{}", if pause { "pause" } else { "resume" }));
            div()
                .flex()
                .flex_none()
                .justify_end()
                .px_3()
                .pt_3()
                .border_t_1()
                .border_color(theme::border())
                .child(all)
        });
        let empty = rows.is_empty().then(|| {
            div()
                .px_3()
                .text_color(theme::text_secondary())
                .child("Aún no hay descargas")
        });
        let card = div()
            .debug_selector(|| "activity-panel".into())
            .occlude()
            .w(rems(25.))
            .max_w_full()
            .max_h_full()
            .flex()
            .flex_col()
            .gap_2()
            .py_3()
            .rounded(px(14.))
            .border_1()
            .border_color(theme::border())
            .bg(theme::surface_color())
            .text_color(theme::text())
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .pl_5()
                    .pr_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child("Actividad"),
                    )
                    .child(close),
            )
            .child(
                div()
                    .id("activity-list")
                    .track_scroll(&self.activity.scroll)
                    .overflow_y_scroll()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px_2()
                    .children(rows)
                    .children(empty),
            )
            .children(all);
        let outside = div()
            .id("activity-scrim")
            .debug_selector(|| "activity-scrim".into())
            .absolute()
            .inset_0()
            .on_click(cx.listener(|view, _, window, cx| view.close_activity(window, cx)));
        let place = if self.current_playback(cx).is_some() {
            NavPlace::Top
        } else {
            theme::nav(cx)
        };
        // Bajo el indicador o, con la barra a un lado, junto a ella y centrado en el alto, como
        // la barra.
        let holder = div()
            .absolute()
            .bottom(rems(1.))
            .flex()
            .flex_col()
            .items_start()
            .map(|holder| match place {
                NavPlace::Top => holder.top(rems(4.75)).right(rems(theme::right(cx))),
                NavPlace::Left => holder.top(rems(1.)).justify_center().left(rems(6.)),
                NavPlace::Right => holder.top(rems(1.)).justify_center().right(rems(6.)),
            })
            .child(card);
        let layer = div()
            .absolute()
            .inset_0()
            .on_action(cx.listener(|view, _: &GoBack, window, cx| view.close_activity(window, cx)))
            .child(outside)
            .child(holder);
        Some(input::dialog(ACTIVITY, layer, cx))
    }

    /// Miniatura, título, detalle y estado; al pulsarla se va a «Descargas».
    fn activity_row(
        &mut self,
        i: usize,
        status: &DownloadStatus,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let of = &status.download;
        let id = of.id;
        let picture = self.library.download_picture(of, cx);
        let detail = match &of.episode {
            Some(episode) => format!("Serie · T{} E{}", episode.season, episode.number),
            None => {
                let traits = of.detail.clone().or_else(|| of.size.map(video_size));
                match traits {
                    Some(traits) => format!("Película · {traits}"),
                    None => "Película".into(),
                }
            }
        };
        let state = state_text(of);
        let moving = matches!(of.state, DownloadState::Active | DownloadState::Paused(_));
        let bar = moving.then(|| {
            div()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(theme::progress_track())
                .child(
                    div()
                        .w(relative(portion(of)))
                        .h_full()
                        .rounded_full()
                        .bg(theme::ivory()),
                )
        });
        let name = format!("{}, {detail}, {state}", of.title.name);
        let key = format!("activity/row/{id}");
        let small = || div().text_sm().text_color(theme::text_secondary());
        let row = theme::pointer(div().id(("activity-row", i)))
            .debug_selector(move || format!("activity-row-{id}"))
            .role(Role::Button)
            .aria_label(name)
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .p_2()
            .rounded_md()
            .when(input::is_focused(&key, window, cx), |row| {
                row.bg(theme::hover())
            })
            .child(
                div()
                    .w(rems(5.5))
                    .h(rems(3.125))
                    .flex_none()
                    .rounded_md()
                    .overflow_hidden()
                    .bg(theme::surface_2())
                    .children(
                        picture.map(|image| img(image).size_full().object_fit(ObjectFit::Cover)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(of.title.name.clone()),
                    )
                    .child(small().truncate().child(detail))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(state),
                    )
                    .children(bar),
            );
        input::clickable(
            row,
            Spot::new(key)
                .in_dialog(ACTIVITY)
                .in_list(&self.activity.scroll, i),
            cx,
            |view, _, window, cx| {
                view.close_activity(window, cx);
                view.show_downloads(cx);
            },
        )
        .into_any_element()
    }

    pub(super) fn show_downloads(&mut self, cx: &mut Context<Self>) {
        self.library.show_downloads();
        self.go(Destination::Library, cx);
        input::focus_initial(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::outage::TestDownloads;

    #[test]
    fn the_indicator_only_counts_transfers_that_match_its_label() {
        let status = |state| {
            let mut download = TestDownloads::film();
            download.state = state;
            DownloadStatus {
                download,
                speed: 0,
                restarted: false,
                checking: false,
            }
        };
        let list = [
            status(DownloadState::Active),
            status(DownloadState::Paused(Some(DownloadError::NoSpace {
                missing: 2_000_000_000,
            }))),
            status(DownloadState::Failed(DownloadError::NoAnswer)),
        ];
        assert_eq!(indicator_items(&list), ("Descargando", vec![&list[0]]));
        assert_eq!(indicator_items(&list[1..]), ("En pausa", vec![&list[1]]));
        let warning = state_text(&list[1].download);
        assert!(warning.starts_with("Faltan 2"));
        assert!(warning.contains("reanuda"));
    }
}
