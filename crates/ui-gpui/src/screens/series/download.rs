//! Elegir las temporadas que se descargan (CA-144.1, CA-144.2). La fuente se elige después, en el
//! panel del primer episodio.

use super::{Load, SeriesView, error_box, season_label};
use crate::input::{self, Spot};
use crate::movie_view::download::Downloads;
use crate::movie_view::download::on_sheet;
use crate::theme;
use crate::widgets::button::{confirm_button, glass_icon_button, sheet_icon};
use crate::widgets::icon;
use crate::widgets::selectable::selectable;
use crate::widgets::side_panel::{SidePanel, fading_list};
use domain::{Episode, Season};
use gpui::{
    AnyElement, App, Context, FontWeight, ScrollHandle, Task, Window,
    accesskit::{Role, Toggled},
    div,
    prelude::*,
};
use std::collections::HashSet;

/// Diálogo de las temporadas que se descargan.
const DIALOG: &str = "download-seasons";
/// Botón que lo abre, al que vuelve el foco.
pub(crate) const TRIGGER: &str = "series/download";

/// Lo marcado mientras el panel está abierto.
pub(super) struct Choice {
    seasons: HashSet<u16>,
    /// Temporada y número de los episodios que ya están en «Descargas».
    listed: HashSet<(u16, u16)>,
    scroll: ScrollHandle,
    /// Se están pidiendo los episodios de lo marcado.
    loading: Option<Task<()>>,
    /// Por qué no se puede seguir.
    message: Option<&'static str>,
}

impl SeriesView {
    pub(super) fn download_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let some = matches!(&self.seasons, Load::Ready(seasons) if !seasons.is_empty());
        some.then(|| {
            let television = self.television();
            // En Televisión dice qué hace.
            let button = if television {
                glass_icon_button("series-download", icon::DOWNLOAD, "Descargar")
            } else {
                sheet_icon("series-download", icon::DOWNLOAD, "Descargar", TRIGGER)
            };
            let (button, spot) = on_sheet(button, TRIGGER, television);
            input::clickable(button, spot, cx, |view, _, _, cx| view.choose_download(cx))
                .into_any_element()
        })
    }

    fn choose_download(&mut self, cx: &mut Context<Self>) {
        let numbers = self.seasons().iter().map(|season| season.number);
        self.download = Some(Choice {
            // Los especiales no son parte de la historia: se marcan a mano.
            seasons: numbers.filter(|&number| number > 0).collect(),
            listed: listed(self.series.id, cx),
            scroll: ScrollHandle::new(),
            loading: None,
            message: None,
        });
        input::open_dialog(DIALOG, cx);
        cx.notify();
    }

    fn close_download(&mut self, cx: &mut Context<Self>) {
        self.download = None;
        input::close_dialog(DIALOG, cx);
        cx.notify();
    }

    fn toggle_season(&mut self, number: u16, cx: &mut Context<Self>) {
        if let Some(choice) = &mut self.download {
            if !choice.seasons.remove(&number) {
                choice.seasons.insert(number);
            }
            (choice.loading, choice.message) = (None, None);
        }
        cx.notify();
    }

    /// Pide los episodios de lo marcado y abre las fuentes del primero que falte.
    fn find_sources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let order: Vec<_> = self.seasons().iter().map(|season| season.number).collect();
        let known = self.known.clone();
        let Some(choice) = (self.download.as_mut()).filter(|choice| choice.loading.is_none())
        else {
            return;
        };
        let wanted: Vec<_> = (order.into_iter())
            .filter(|number| choice.seasons.contains(number))
            .collect();
        if wanted.is_empty() {
            choice.message = Some("Marca al menos una temporada.");
            return cx.notify();
        }
        choice.message = None;
        let (catalog, series) = (self.catalog.clone(), self.series.clone());
        choice.loading = Some(cx.spawn_in(window, async move |this, cx| {
            let episodes = cx
                .background_executor()
                .spawn(async move {
                    let mut all: Vec<Episode> = Vec::new();
                    for number in wanted {
                        match known.get(&number) {
                            Some(episodes) => all.extend(episodes.iter().cloned()),
                            None => all.extend(catalog.episodes(&series, number)?),
                        }
                    }
                    Ok::<_, application::MetadataError>(all)
                })
                .await;
            this.update_in(cx, |view, window, cx| {
                view.episodes_to_download(episodes, window, cx);
            })
            .ok();
        }));
        cx.notify();
    }

    fn episodes_to_download(
        &mut self,
        episodes: Result<Vec<Episode>, application::MetadataError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(choice) = &mut self.download else {
            return;
        };
        choice.loading = None;
        let mut episodes = match episodes {
            Ok(episodes) => episodes,
            Err(error) => {
                tracing::warn!(%error, "no se pudieron pedir los episodios que se descargan");
                choice.message = Some(crate::messages::metadata(
                    &error,
                    "No se pudieron cargar los episodios. Inténtalo de nuevo en unos minutos.",
                ));
                return cx.notify();
            }
        };
        episodes.retain(|of| of.aired && !choice.listed.contains(&(of.season, of.number)));
        let Some(first) = episodes.first().cloned() else {
            choice.message = Some("No hay episodios nuevos que descargar en lo marcado.");
            return cx.notify();
        };
        self.close_download(cx);
        input::open_screen_from(TRIGGER, cx);
        self.show_episode(first, window, cx, |view, cx| view.open_batch(episodes, cx));
    }

    pub(super) fn download_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let choice = self.download.as_ref()?;
        let rows: Vec<_> = (self.seasons().iter().enumerate())
            .map(|(index, season)| season_row(choice, index, season, cx))
            .collect();
        let list = div()
            .id("download-seasons-list")
            .track_scroll(&choice.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1p5()
            .children(rows);
        let label = if choice.loading.is_some() {
            "Cargando episodios…"
        } else {
            "Elegir fuente"
        };
        let next = input::clickable(
            confirm_button("download-next", label)
                .role(Role::Button)
                .flex_shrink_0()
                .text_center(),
            Spot::new("series/download/next")
                .in_dialog(DIALOG)
                .initial(),
            cx,
            |view, _, window, cx| view.find_sources(window, cx),
        );
        let help = "Elige la fuente del primer episodio. Los demás usan la más parecida que \
                    responda.";
        let mut body = vec![
            div()
                .text_color(theme::text_secondary())
                .child(help)
                .into_any_element(),
            fading_list(&choice.scroll, list, cx).into_any_element(),
        ];
        body.extend(choice.message.map(|message| {
            error_box(message.into())
                .debug_selector(|| "download-seasons-message".into())
                .into_any_element()
        }));
        body.push(next.into_any_element());
        let panel = SidePanel {
            width: crate::widgets::side_panel::WIDTH,
            dialog: DIALOG,
            subject: self.series.name.clone(),
            title: "Descargar",
            close_key: "series/download/close",
            note: None,
            below: false,
            inset: false,
            back: false,
            frame: crate::widgets::side_panel::Frame::Side,
            tools: None,
        };
        Some(panel.render(body, Self::close_download, cx))
    }
}

/// Una temporada que se marca o desmarca, con sus episodios y los que ya se tienen.
fn season_row(
    choice: &Choice,
    index: usize,
    season: &Season,
    cx: &mut Context<SeriesView>,
) -> AnyElement {
    let number = season.number;
    let on = choice.seasons.contains(&number);
    let have = (choice.listed.iter()).filter(|of| of.0 == number).count();
    let mut count = match season.episode_count {
        1 => "1 episodio".to_owned(),
        count => format!("{count} episodios"),
    };
    if have > 0 {
        count = format!("{count} · {have} en «Descargas»");
    }
    let name = season_label(season);
    let row = selectable(("download-season", usize::from(number)), name.clone(), on)
        .role(Role::CheckBox)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .aria_label(format!("{name}, {count}"))
        .flex()
        .items_center()
        .flex_shrink_0()
        .px_3()
        .py_2()
        .when(on, |row| row.font_weight(FontWeight::SEMIBOLD))
        .when(!on, |row| row.bg(theme::surface_2()))
        .child(
            div()
                .ml_auto()
                .flex_none()
                .font_weight(FontWeight::NORMAL)
                .text_color(theme::text_secondary())
                .child(count),
        );
    let spot = Spot::new(format!("series/download/{number}"))
        .in_dialog(DIALOG)
        .in_list(&choice.scroll, index);
    input::clickable(row, spot, cx, move |view, _, _, cx| {
        view.toggle_season(number, cx);
    })
    .into_any_element()
}

/// Los episodios de esa serie que ya están en «Descargas», terminados o no.
fn listed(series: u64, cx: &App) -> HashSet<(u16, u16)> {
    let list = Downloads::get(cx).map(|downloads| downloads.list());
    (list.into_iter().flatten().map(|of| of.download))
        .filter(|of| of.title.id == series)
        .filter_map(|of| of.episode.map(|of| (of.season, of.number)))
        .collect()
}
