//! Rejilla de descargas y páginas de película y serie (HU-188 y HU-189).

use super::{ActiveLibrary, CatalogView, Library, Tab, openable};
use crate::input::{self, Dir, Spot, actions::GoBack};
use crate::movie_view::Watch;
use crate::movie_view::download::{self, Downloads, why_not};
use crate::screens::{movie::runtime, sources::video_size};
use crate::theme;
use crate::widgets::button::{button, icon_button, tall};
use crate::widgets::collection_name::modal;
use crate::widgets::continue_row::progress_text;
use crate::widgets::{
    icon,
    poster_card::{self, Card, Picture},
};
use application::{Download, DownloadState, DownloadStatus};
use domain::Title;
use gpui::{
    Anchor, AnyElement, AnyWindowHandle, App, ClickEvent, Context, Div, FontWeight, Image,
    ObjectFit, ScrollHandle, SharedString, Window, accesskit::Role, anchored, div, img, prelude::*,
    px, relative, rems,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

/// Diálogo que confirma una cancelación o un borrado.
pub(in crate::screens) const DISCARD: &str = "download-discard";
/// Diálogo que avisa antes de ver una película que se está descargando.
pub(in crate::screens) const WATCH: &str = "download-watch";
/// Menú «…» de una película descargada (HU-193).
const FILM_MENU: &str = "download-menu";
/// Cada cuánto se actualiza el avance.
const REFRESH: Duration = Duration::from_secs(1);
/// Aviso cuando la fuente rechaza continuar desde el punto guardado.
const RESTARTED: &str = "La fuente no permite continuar: empezó de cero";

/// Lo que la pestaña recuerda.
#[derive(Default)]
pub(super) struct DownloadsTab {
    /// Hay una tarea que la repinta.
    ticking: bool,
    discard: Option<Discard>,
    /// La película cuyo «…» tiene el menú abierto.
    menu: Option<i64>,
    error: Option<String>,
    /// La que se va a ver sin terminar: su id, su nombre y la ventana del reproductor.
    watch: Option<(i64, String, AnyWindowHandle)>,
    /// Por qué no se hizo lo último que se pidió en la lista.
    notice: Option<String>,
    /// Las terminadas cuyo archivo ya no está.
    missing: HashSet<i64>,
    /// Dónde dejó el perfil cada descarga: posición y duración.
    resumes: HashMap<i64, (f64, Option<f64>)>,
    played_runtimes: HashMap<i64, u16>,
    page: Option<DownloadPage>,
    detail_scroll: ScrollHandle,
    runtimes: HashMap<i64, Option<u16>>,
    episode_requests: VisitRequests<(u64, u16, u16)>,
    episodes: HashMap<(u64, u16, u16), EpisodeArt>,
    cover_requests: VisitRequests<i64>,
    posters: HashMap<i64, Option<Arc<Image>>>,
}

impl DownloadsTab {
    pub(super) fn film_menu_open(&self) -> bool {
        self.menu.is_some()
    }
}

/// Un fallo se puede reintentar en la próxima visita, sin duplicar peticiones en curso.
#[derive(Default)]
struct VisitRequests<K> {
    attempted: HashSet<K>,
    pending: HashSet<K>,
}

impl<K: Copy + Eq + std::hash::Hash> VisitRequests<K> {
    fn start(&mut self, key: K) -> bool {
        !self.pending.contains(&key) && self.attempted.insert(key) && self.pending.insert(key)
    }

    fn finish(&mut self, key: K) {
        self.pending.remove(&key);
    }

    fn new_visit(&mut self) {
        self.attempted.clear();
    }
}

#[derive(Clone)]
enum DownloadPage {
    Movie(i64),
    Series(String),
}

impl DownloadPage {
    fn contains(&self, download: &Download) -> bool {
        match self {
            Self::Movie(id) => download.id == *id,
            Self::Series(imdb) => download.episode.is_some() && download.imdb == *imdb,
        }
    }
}

struct EpisodeArt {
    minutes: Option<u16>,
    thumbnail: Option<Arc<Image>>,
    complete: bool,
}

/// La que se va a cancelar o borrar.
#[derive(Clone)]
struct Discard {
    /// Más de una si es una serie.
    ids: Vec<i64>,
    /// Es la serie entera, aunque solo quede un episodio.
    series: bool,
    /// Se pregunta por «quitar»: un episodio, o una película desde su «…».
    quits: bool,
    /// El vídeo está en una carpeta de la persona: solo sale de la lista.
    keeps: bool,
    name: String,
    /// Lo que ocupa, si está terminada.
    frees: Option<u64>,
}

impl Discard {
    fn single(download: &Download, name: String) -> Self {
        let complete = download.state == DownloadState::Done;
        Self {
            ids: vec![download.id],
            series: false,
            quits: download.episode.is_some(),
            keeps: false,
            name,
            frees: complete.then(|| download.size.unwrap_or(download.received)),
        }
    }

    fn description(&self) -> String {
        if self.keeps {
            return "Se quita de la lista. El vídeo sigue en su carpeta.".to_owned();
        }
        match self.frees {
            Some(size) if self.series => format!(
                "Se borran todos sus episodios y se liberan {}.",
                video_size(size)
            ),
            Some(size) => format!("Se liberan {} en el disco.", video_size(size)),
            None if self.series => {
                "Se detienen las descargas y se borran todos sus episodios.".to_owned()
            }
            None => "Se detiene y se borra lo recibido.".to_owned(),
        }
    }
}

impl Library {
    pub(super) fn render_downloads(
        &mut self,
        window: &Window,
        television: bool,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        self.tick(cx);
        let Some(downloads) = Downloads::get(cx) else {
            return div()
                .text_color(theme::error())
                .child("No se pudieron leer las descargas. Reinicia vttvBox.");
        };
        let list = downloads.list();
        if let Some(page) = self.downloads.page.clone() {
            let mut entries: Vec<_> = list
                .iter()
                .filter(|of| page.contains(&of.download))
                .collect();
            entries.sort_by(|a, b| a.download.episode.cmp(&b.download.episode));
            let viewport = window.viewport_size();
            let rem = window.rem_size();
            let wide = television
                && viewport.width >= rems(54.).to_pixels(rem)
                && viewport.height >= rems(29.).to_pixels(rem);
            return self.download_page(&entries, wide, cx);
        }
        let title = div()
            .flex()
            .items_baseline()
            .gap_2()
            .child(
                div()
                    .text_color(theme::text_secondary())
                    .child("Biblioteca ›"),
            )
            .child(theme::screen_title("Descargas"));
        let body = if list.is_empty() {
            div()
                .debug_selector(|| "downloads-empty".into())
                .text_color(theme::text_secondary())
                .child("Aún no hay descargas")
                .into_any_element()
        } else {
            self.download_grid(&list, television, window, cx)
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(title)
            .children(total_text(&list, &self.downloads.missing).map(|total| {
                div()
                    .debug_selector(|| "downloads-total".into())
                    .flex_none()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(total)
            }))
            .children(self.download_notice())
            .child(body)
    }

    fn download_notice(&self) -> Option<Div> {
        self.downloads.notice.clone().map(|text| {
            div()
                .debug_selector(|| "downloads-notice".into())
                .text_color(theme::error())
                .child(text)
        })
    }

    fn download_grid(
        &mut self,
        list: &[DownloadStatus],
        television: bool,
        window: &Window,
        cx: &mut Context<CatalogView>,
    ) -> gpui::Stateful<Div> {
        let entries = grouped(list);
        let (movies, series): (Vec<_>, Vec<_>) = entries
            .iter()
            .partition(|group| group[0].download.episode.is_none());
        let rem = f32::from(window.rem_size());
        let bounds = self.scroll.bounds().size.width;
        let width = if bounds > px(0.) {
            f32::from(bounds)
        } else {
            f32::from(window.viewport_size().width) - 4. * rem
        };
        let cols = (((width / rem + 1.) / (poster_card::WIDTH + 1.)) as usize).max(1);
        let groups = [
            ("Películas", "movies", movies),
            ("Series", "series", series),
        ];
        let side_by_side =
            groups.iter().all(|(_, _, entries)| !entries.is_empty()) && entries.len() < cols;
        let mut children = Vec::new();
        if side_by_side {
            let sections = groups
                .into_iter()
                .map(|(label, key, group)| {
                    let posters = group
                        .into_iter()
                        .map(|entry| self.download_poster(entry, 0, television, window, cx))
                        .collect::<Vec<_>>();
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(group_heading(label, key))
                        .child(div().flex().gap_4().children(posters))
                })
                .collect::<Vec<_>>();
            children.push(div().flex().gap_8().children(sections));
        } else {
            for (label, key, group) in groups {
                if group.is_empty() {
                    continue;
                }
                children.push(group_heading(label, key));
                for chunk in group.chunks(cols) {
                    let row = children.len();
                    let posters = chunk
                        .iter()
                        .map(|entry| self.download_poster(entry, row, television, window, cx))
                        .collect::<Vec<_>>();
                    children.push(div().flex().gap_4().children(posters));
                }
            }
        }
        div()
            .id("downloads-list")
            .debug_selector(|| "downloads-list".into())
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .children(children)
    }

    fn download_poster(
        &mut self,
        entries: &[&DownloadStatus],
        row: usize,
        television: bool,
        window: &Window,
        cx: &mut Context<CatalogView>,
    ) -> gpui::Stateful<Div> {
        let download = &entries[0].download;
        self.load_cover(download, cx);
        let id = download.id;
        let series = download.episode.is_some();
        let page = if series {
            DownloadPage::Series(download.imdb.clone())
        } else {
            DownloadPage::Movie(id)
        };
        let key = match &page {
            DownloadPage::Movie(id) => format!("library/downloads/{id}/poster"),
            DownloadPage::Series(imdb) => format!("library/downloads/{imdb}/poster"),
        };
        let mut title = openable(&download.title);
        title.year = if series { None } else { download.year };
        let detail = if series {
            Some(episode_count(entries.len()))
        } else {
            self.movie_runtime(download)
        };
        let progress = poster_progress(entries);
        // Aceptar una película completa la reproduce; lo demás abre su página (CA-188.3).
        let play = !series
            && download.state == DownloadState::Done
            && !self.downloads.missing.contains(&id);
        let art = self
            .downloads
            .posters
            .get(&id)
            .cloned()
            .flatten()
            .map_or(Picture::Missing, Picture::Ready);
        // Una película completa lleva su «…» (CA-193.1).
        let more = play.then(|| more_key(id));
        let mut spot = Spot::new(key.clone()).in_list(&self.scroll, row);
        if let Some(more) = &more {
            spot = spot.toward(Dir::Right, more.clone());
        }
        let dots = more.map(|more| {
            let shown = self.downloads.menu == Some(id)
                || input::ring_visible(cx)
                    && (input::is_focused(&key, window, cx)
                        || input::is_focused(&more, window, cx));
            self.film_more(download, key.clone(), shown, television, window, cx)
        });
        let card = poster_card::download_card(
            SharedString::from(format!("download-poster-{id}")),
            Card {
                title: &title,
                genre: detail.as_deref(),
                image: art,
                focused: input::is_focused(&key, window, cx),
                width: poster_card::WIDTH,
            },
            spot,
            dots.is_some(),
            progress.as_ref().map(|part| {
                bar(part.received, part.size.unwrap_or(0))
                    .debug_selector(move || format!("download-progress-{id}"))
            }),
            cx,
            move |view, _, window, cx| {
                if play {
                    return view.play_download(id, key.clone(), window, cx);
                }
                view.library.open_page(page.clone(), key.clone(), cx);
                cx.notify();
            },
        )
        .debug_selector(move || format!("download-poster-{id}"));
        let status = self.poster_status(entries, progress);
        div()
            .id(("download-cell", id as u64))
            .group(FILM_MENU)
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .child(card)
            .children(dots)
            .children(status.map(|text| {
                div()
                    .px_1()
                    .text_xs()
                    .text_color(theme::text_secondary())
                    .child(text)
            }))
    }

    /// El «…» junto al título y, abierto, su menú (CA-193.1 y CA-193.2).
    fn film_more(
        &self,
        download: &Download,
        poster: String,
        shown: bool,
        television: bool,
        window: &Window,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let id = download.id;
        let key = more_key(id);
        let dots = icon_button(
            ("download-more", id as u64),
            icon::ELLIPSIS,
            "Más opciones",
            Some(&key),
            theme::text(),
        )
        .size(rems(2.))
        .bg(theme::surface_2())
        .debug_selector(move || format!("download-more-{id}"))
        .opacity(if shown { 1. } else { 0. })
        .when(!input::ring_visible(cx), |dots| {
            dots.group_hover(FILM_MENU, |style| style.opacity(1.))
        });
        let spot = Spot::new(key.clone())
            .aside()
            .in_list_by_bounds(&self.scroll)
            .toward(Dir::Left, poster.clone())
            .toward(Dir::Up, poster.clone());
        let dots = input::clickable(dots, spot, cx, move |view, event, _, cx| {
            // Invisible no se activa con el puntero: el clic es de la tarjeta.
            if !matches!(event, ClickEvent::Keyboard(_))
                && input::pressed_blind(&[&poster, &key], cx)
            {
                return;
            }
            // Está sobre la tarjeta: no la reproduce.
            cx.stop_propagation();
            view.library.downloads.menu = Some(id);
            input::restore_dialog(FILM_MENU, key.clone(), cx);
            cx.notify();
        });
        let menu = (self.downloads.menu == Some(id))
            .then(|| self.film_menu(download, television, window, cx));
        div()
            .absolute()
            .right_1()
            .top(rems(poster_card::poster_height(poster_card::WIDTH) + 0.5))
            .child(dots)
            .children(menu)
    }

    fn film_menu(
        &self,
        download: &Download,
        television: bool,
        window: &Window,
        cx: &mut Context<CatalogView>,
    ) -> AnyElement {
        let id = download.id;
        let item =
            |key: &'static str, glyph, label: &'static str, cx: &mut Context<CatalogView>| {
                let focus = format!("library/downloads/menu/{key}");
                // El relleno marfil es el indicador de foco (CA-193.2).
                let chosen = input::is_focused(&focus, window, cx);
                let ink = if chosen {
                    theme::on_ivory()
                } else {
                    theme::text()
                };
                let row = div()
                    .id(key)
                    .debug_selector(move || key.into())
                    .cursor_pointer()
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
                    .text_color(ink)
                    .map(|row| {
                        if chosen {
                            row.bg(theme::ivory())
                        } else {
                            row.hover(|row| row.bg(theme::hover()))
                        }
                    })
                    .child(icon::glyph(glyph, ink).size_5())
                    .child(label);
                let row = if television { tall(row) } else { row };
                (row, Spot::new(focus).in_dialog(FILM_MENU).own_ring())
            };
        let (open, spot) = item("menu-folder", icon::FOLDER, "Abrir carpeta", cx);
        let open = input::clickable(open, spot.initial(), cx, move |view, _, _, cx| {
            view.library.close_film_menu(cx);
            open_folder(id, cx);
        });
        let (quit, spot) = item("menu-remove", icon::TRASH, "Quitar descarga", cx);
        let mut discard = Discard::single(download, download.title.name.clone());
        discard.quits = true;
        discard.keeps = download.folder.is_some();
        let quit = input::clickable(quit, spot, cx, move |view, _, _, cx| {
            view.library.close_film_menu(cx);
            let tab = &mut view.library.downloads;
            (tab.discard, tab.error) = (Some(discard.clone()), None);
            input::restore_dialog(DISCARD, more_key(id), cx);
        });
        let menu = div()
            .debug_selector(|| "download-menu".into())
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
            .child(open)
            .child(quit)
            .on_mouse_down_out(cx.listener(|view, _, _, cx| view.library.close_film_menu(cx)))
            .on_action(cx.listener(|view, _: &GoBack, _, cx| view.library.close_film_menu(cx)));
        // Bajo el «…», pegado a su borde derecho y sin salirse de la ventana.
        let place = div().absolute().bottom_0().right_0().child(
            anchored()
                .anchor(Anchor::TopRight)
                .snap_to_window()
                .child(menu),
        );
        input::dialog(FILM_MENU, place, cx)
    }

    fn close_film_menu(&mut self, cx: &mut Context<CatalogView>) {
        if self.downloads.menu.take().is_some() {
            input::close_dialog(FILM_MENU, cx);
            cx.notify();
        }
    }

    /// Sin el archivo o sin la película, el menú ya no se pinta: su diálogo no puede quedar.
    fn drop_film_menu(&mut self, cx: &mut Context<CatalogView>) {
        let Some(id) = self.downloads.menu else {
            return;
        };
        let listed = Downloads::get(cx)
            .is_some_and(|store| store.list().iter().any(|of| of.download.id == id));
        if listed && !self.downloads.missing.contains(&id) {
            return;
        }
        self.close_film_menu(cx);
        if listed {
            input::refocus(format!("library/downloads/{id}/poster"), cx);
        } else {
            input::refocus("library/downloads", cx);
        }
    }

    fn poster_status(
        &self,
        entries: &[&DownloadStatus],
        progress: Option<PosterProgress>,
    ) -> Option<String> {
        let download = &entries[0].download;
        progress.map(|part| part.text()).or_else(|| {
            if entries
                .iter()
                .any(|of| self.downloads.missing.contains(&of.download.id))
            {
                Some("Falta el archivo".into())
            } else if entries
                .iter()
                .any(|of| matches!(of.download.state, DownloadState::Failed(_)))
            {
                Some("Descarga detenida".into())
            } else if entries
                .iter()
                .all(|of| of.download.state == DownloadState::Waiting)
            {
                Some("En espera".into())
            } else if download.episode.is_none() {
                match download.state {
                    DownloadState::Done => download.size.map(video_size),
                    DownloadState::Removing => Some("Borrando…".into()),
                    _ => None,
                }
            } else {
                None
            }
        })
    }

    fn movie_runtime(&self, download: &Download) -> Option<String> {
        self.downloads
            .runtimes
            .get(&download.id)
            .copied()
            .flatten()
            .or_else(|| self.downloads.played_runtimes.get(&download.id).copied())
            .map(runtime)
    }

    /// La página de la película descargada `id`, al volver a su póster.
    pub(in crate::screens) fn open_film_page(&mut self, id: i64, cx: &mut Context<CatalogView>) {
        let key = format!("library/downloads/{id}/poster");
        self.open_page(DownloadPage::Movie(id), key, cx);
    }

    fn open_page(&mut self, page: DownloadPage, from: String, cx: &mut Context<CatalogView>) {
        let tab = &mut self.downloads;
        tab.detail_scroll = ScrollHandle::new();
        tab.cover_requests.new_visit();
        tab.episode_requests.new_visit();
        tab.page = Some(page);
        tab.notice = None;
        input::open_screen_from(from, cx);
    }

    pub(super) fn has_download_page(&self) -> bool {
        self.downloads.page.is_some()
    }

    pub(in crate::screens) fn close_download_page(
        &mut self,
        cx: &mut Context<CatalogView>,
    ) -> bool {
        let Some(page) = self.downloads.page.take() else {
            return false;
        };
        self.downloads.notice = None;
        self.retry_download_covers();
        let exists = Downloads::get(cx)
            .is_some_and(|store| store.list().iter().any(|of| page.contains(&of.download)));
        if exists {
            input::close_screen(cx);
        } else {
            input::forget_screen(cx);
            input::refocus("library/downloads", cx);
        }
        cx.notify();
        true
    }

    pub(in crate::screens) fn leave_download_page(&mut self, cx: &mut Context<CatalogView>) {
        self.retry_download_covers();
        if self.downloads.page.take().is_some() {
            input::forget_screen(cx);
        }
    }

    pub(super) fn retry_download_covers(&mut self) {
        self.downloads.cover_requests.new_visit();
    }

    fn download_page(
        &mut self,
        entries: &[&DownloadStatus],
        wide: bool,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let back = input::clickable(
            button("downloads-back", "‹ Descargas", theme::surface_2()).role(Role::Button),
            Spot::new("library/downloads/back").initial(),
            cx,
            |view, _, _, cx| {
                view.library.close_download_page(cx);
            },
        );
        let mut children = Vec::new();
        let mut side_poster = None;
        if let Some(first) = entries.first() {
            let download = &first.download;
            self.load_cover(download, cx);
            let picture = self
                .downloads
                .posters
                .get(&download.id)
                .and_then(Option::as_ref);
            let details = if download.episode.is_some() {
                let count = entries
                    .iter()
                    .filter(|of| {
                        of.download.state == DownloadState::Done
                            && !self.downloads.missing.contains(&of.download.id)
                    })
                    .count();
                let counted = if count == 1 {
                    "1 episodio descargado".to_owned()
                } else {
                    format!("{count} episodios descargados")
                };
                vec![Some("Serie".to_owned()), Some(counted)]
            } else {
                vec![self.movie_runtime(download)]
            };
            let facts = download
                .year
                .map(|year| year.to_string())
                .into_iter()
                .chain(details.into_iter().flatten())
                .collect::<Vec<_>>()
                .join(" · ");
            let heading = div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .child(download.title.name.clone()),
                )
                .child(div().text_color(theme::text_secondary()).child(facts));
            let side_by_side = wide && download.episode.is_some();
            let width = if side_by_side { 14. } else { 10. };
            let poster = Self::framed(picture)
                .flex_none()
                .w(rems(width))
                .h(rems(poster_card::poster_height(width)));
            let header = div()
                .debug_selector(|| "downloads-detail".into())
                .flex()
                .items_center()
                .gap_5();
            if side_by_side {
                side_poster = Some(poster);
                children.push(header.pt_3().child(heading));
            } else {
                children.push(header.child(poster).child(heading));
            }
            if download.episode.is_some() {
                children.push(self.series_actions(entries, children.len(), cx));
            }
            let mut last_season = None;
            for status in entries {
                if let Some(episode) = &status.download.episode
                    && last_season != Some(episode.season)
                {
                    self.load_season(download, episode.season, entries, cx);
                    last_season = Some(episode.season);
                    let season = episode.season;
                    let title = if season == 0 {
                        "Especiales".to_owned()
                    } else {
                        format!("Temporada {season}")
                    };
                    children.push(
                        div()
                            .debug_selector(move || format!("downloads-season-{season}"))
                            .pt_2()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    );
                }
                children.push(self.download_row(status, children.len(), cx));
            }
        } else {
            children.push(
                div()
                    .text_color(theme::text_secondary())
                    .child("Ya no quedan descargas aquí."),
            );
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_color(theme::text_secondary())
                            .child("Biblioteca ›"),
                    )
                    .child(back),
            )
            .children(self.download_notice())
            .child(
                div()
                    .flex()
                    .items_start()
                    .flex_1()
                    .min_h_0()
                    .gap_6()
                    .children(side_poster)
                    .child(
                        div()
                            .id("download-detail-scroll")
                            .track_scroll(&self.downloads.detail_scroll)
                            .overflow_y_scroll()
                            .flex_1()
                            .h_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .children(children),
                    ),
            )
    }

    fn load_season(
        &mut self,
        download: &Download,
        season: u16,
        entries: &[&DownloadStatus],
        cx: &mut Context<CatalogView>,
    ) {
        let Some(catalog) = ActiveLibrary::session(cx).and_then(|session| session.catalog.clone())
        else {
            return;
        };
        let title = openable(&download.title);
        let numbers: HashSet<_> = entries
            .iter()
            .filter_map(|of| of.download.episode.as_ref())
            .filter(|episode| episode.season == season)
            .map(|episode| episode.number)
            .filter(|&number| {
                let key = (title.id, season, number);
                !self
                    .downloads
                    .episodes
                    .get(&key)
                    .is_some_and(|art| art.complete)
                    && self.downloads.episode_requests.start(key)
            })
            .collect();
        if numbers.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let id = title.id;
            let requested = numbers.clone();
            let episodes = cx
                .background_executor()
                .spawn(async move {
                    catalog
                        .episodes(&title, season)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|episode| numbers.contains(&episode.number))
                        .map(|episode| {
                            let bytes = episode
                                .thumbnail
                                .map(|url| catalog.poster(&url))
                                .transpose();
                            (episode.number, episode.runtime_minutes, bytes)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |view, cx| {
                let tab = &mut view.library.downloads;
                for number in requested {
                    tab.episode_requests.finish((id, season, number));
                }
                for (number, minutes, bytes) in episodes {
                    let complete = bytes.is_ok();
                    let thumbnail = bytes
                        .ok()
                        .flatten()
                        .map(|bytes| Arc::new(crate::widgets::picture(bytes)));
                    tab.episodes.insert(
                        (id, season, number),
                        EpisodeArt {
                            minutes,
                            thumbnail,
                            complete,
                        },
                    );
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Deja «Descargas» como la pestaña que se ve al abrir la biblioteca.
    pub(in crate::screens) fn show_downloads(&mut self) {
        self.tab = Tab::Downloads;
    }

    /// Dice en la lista por qué no se hizo algo.
    pub(in crate::screens) fn download_failed(&mut self, why: String) {
        self.downloads.notice = Some(why);
    }

    /// Lo que se ve con una terminada o en curso y su póster, si ya cargó.
    pub(in crate::screens) fn downloaded(
        &self,
        id: i64,
        cx: &App,
    ) -> Option<(Watch, Option<Arc<Image>>)> {
        let list = Downloads::get(cx)?.list();
        let film = (list.iter().map(|of| &of.download)).find(|of| of.id == id)?;
        let title = Title {
            year: film.year,
            ..openable(&film.title)
        };
        // El de una serie se pide con uno de sus episodios.
        let poster = (list.iter().filter(|of| of.download.imdb == film.imdb))
            .find_map(|of| self.downloads.posters.get(&of.download.id)?.clone());
        let watch = match &film.episode {
            Some(episode) => Watch::Episode(title, download::listed(episode)),
            None => Watch::Movie(title),
        };
        Some((watch, poster))
    }

    /// El póster de una descarga, que se pide si aún no está.
    pub(in crate::screens) fn download_picture(
        &mut self,
        download: &Download,
        cx: &mut Context<CatalogView>,
    ) -> Option<Arc<Image>> {
        self.load_cover(download, cx);
        self.downloads.posters.get(&download.id).cloned().flatten()
    }

    /// Carga el póster guardado o el del catálogo, y la duración de la película.
    fn load_cover(&mut self, download: &Download, cx: &mut Context<CatalogView>) {
        let id = download.id;
        let needs_poster = !self.downloads.posters.contains_key(&id);
        let needs_runtime =
            download.episode.is_none() && !self.downloads.runtimes.contains_key(&id);
        if !(needs_poster || needs_runtime) || !self.downloads.cover_requests.start(id) {
            return;
        }
        let (downloads, url) = (Downloads::get(cx), download.title.poster.clone());
        let catalog = ActiveLibrary::session(cx).and_then(|session| session.catalog.clone());
        let (kind, title_id) = (download.title.kind, download.title.id);
        cx.spawn(async move |this, cx| {
            if needs_poster {
                let artwork = catalog.clone();
                let poster = cx
                    .background_executor()
                    .spawn(async move {
                        let saved = downloads.and_then(|downloads| downloads.poster(id));
                        match (saved, url) {
                            (Some(bytes), _) => Some(Some(bytes)),
                            (None, None) => Some(None),
                            (None, Some(url)) => artwork?.poster(&url).ok().map(Some),
                        }
                    })
                    .await;
                if let Some(bytes) = poster {
                    this.update(cx, |view, cx| {
                        view.library.downloads.posters.insert(
                            id,
                            bytes.map(|bytes| Arc::new(crate::widgets::picture(bytes))),
                        );
                        cx.notify();
                    })
                    .ok();
                }
            }
            let minutes = if let Some(catalog) = catalog.filter(|_| needs_runtime) {
                cx.background_executor()
                    .spawn(async move {
                        catalog
                            .details(kind, title_id)
                            .ok()
                            .map(|details| details.runtime_minutes)
                    })
                    .await
            } else {
                None
            };
            this.update(cx, |view, cx| {
                let tab = &mut view.library.downloads;
                tab.cover_requests.finish(id);
                if let Some(minutes) = minutes {
                    tab.runtimes.insert(id, minutes);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Mira qué archivos faltan y dónde se quedó cada una, y repinta, mientras se vea la pestaña.
    fn tick(&mut self, cx: &mut Context<CatalogView>) {
        if std::mem::replace(&mut self.downloads.ticking, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                let needed = this.update(cx, |view, cx| {
                    let seen = view.library.tab == Tab::Downloads && view.shows_library();
                    let needed = Downloads::get(cx).filter(|_| seen);
                    view.library.downloads.ticking = needed.is_some();
                    needed.map(|downloads| (downloads, view.library.progress()))
                });
                let Ok(Some((downloads, progress))) = needed else {
                    return;
                };
                let look = move || {
                    let missing = downloads.missing().into_iter().collect();
                    let mut resumes = HashMap::new();
                    let mut runtimes = HashMap::new();
                    let Some((service, profile)) = progress else {
                        return (missing, resumes, runtimes);
                    };
                    // Una vez por título: una serie tiene muchos episodios.
                    let mut saved = HashMap::new();
                    for of in downloads.list().into_iter().map(|of| of.download) {
                        let title = (of.title.kind, of.title.id);
                        let entries = saved.entry(title).or_insert_with(|| {
                            (service.for_title(profile, title.0, title.1)).unwrap_or_default()
                        });
                        let episode = of.episode.map(|of| (of.season, of.number));
                        let entry = (entries.iter())
                            .find(|entry| entry.season.zip(entry.episode) == episode);
                        if let Some(entry) = entry {
                            if let Some(seconds) = entry
                                .duration_secs
                                .filter(|seconds| seconds.is_finite() && *seconds >= 30.)
                            {
                                runtimes.insert(of.id, (seconds / 60.).round() as u16);
                            }
                            if !entry.is_watched() {
                                resumes.insert(of.id, (entry.position_secs, entry.duration_secs));
                            }
                        }
                    }
                    (missing, resumes, runtimes)
                };
                let found = cx.background_executor().spawn(async move { look() }).await;
                this.update(cx, |view, cx| {
                    let tab = &mut view.library.downloads;
                    (tab.missing, tab.resumes, tab.played_runtimes) = found;
                    view.library.drop_film_menu(cx);
                    cx.notify();
                })
                .ok();
                cx.background_executor().timer(REFRESH).await;
            }
        })
        .detach();
    }

    fn download_row(
        &self,
        status: &DownloadStatus,
        index: usize,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let download = &status.download;
        let id = download.id;
        let episode = download.episode.as_ref();
        let name = episode.map_or_else(
            || titled(download),
            |of| {
                if of.name.is_empty() {
                    format!("Episodio {}", of.number)
                } else {
                    of.name.clone()
                }
            },
        );
        let done = download.state == DownloadState::Done;
        let missing = done && self.downloads.missing.contains(&id);
        let ready = done && !missing;
        let playable = ready && download.folder.is_none();
        let early = download.state == DownloadState::Active && !status.checking;
        let mut text = if missing {
            "El archivo ya no está en el disco.".to_owned()
        } else if episode.is_some() {
            episode_status_text(status, playable)
        } else {
            status_text(status)
        };
        if let Some(&(at, total)) = self.downloads.resumes.get(&id).filter(|_| playable) {
            text = format!("{text} · {}", progress_text(at, total));
        }
        let running = !matches!(
            download.state,
            DownloadState::Done | DownloadState::Removing
        );
        let failed = missing || matches!(download.state, DownloadState::Failed(_));
        let key = format!("library/downloads/{id}");
        let art = episode.and_then(|of| {
            self.downloads
                .episodes
                .get(&(download.title.id, of.season, of.number))
        });
        let minutes = art
            .and_then(|art| art.minutes)
            .or_else(|| self.downloads.played_runtimes.get(&id).copied());
        if let Some(minutes) = minutes.filter(|_| episode.is_some()) {
            text = format!("{} · {text}", runtime(minutes));
        }
        let caption = info(name.clone(), text, failed, index);
        let caption = if let Some(of) = episode {
            let thumbnail = div()
                .w(rems(8.))
                .h(rems(4.5))
                .rounded_md()
                .overflow_hidden()
                .flex_none()
                .bg(theme::surface_2())
                .children(
                    art.and_then(|art| art.thumbnail.clone())
                        .map(|image| img(image).size_full().object_fit(ObjectFit::Cover)),
                );
            let label = div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("EPISODIO {}", of.number));
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w_0()
                .gap_3()
                .child(thumbnail)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(label)
                        .child(caption),
                )
        } else {
            caption.children(
                download
                    .size
                    .filter(|_| running)
                    .map(|size| bar(download.received, size)),
            )
        };
        let face = div()
            .flex()
            .items_center()
            .gap_3()
            .flex_1()
            .min_w_0()
            .p_2()
            .rounded_md()
            .child(caption);
        let face = if playable || early {
            let spot = Spot::new(play_key(id)).in_list(&self.downloads.detail_scroll, index);
            let film = name.clone();
            input::clickable(
                theme::pointer(face.id(("download-play", index)))
                    .role(Role::Button)
                    .aria_label(format!("Reproducir {name}"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pr_1()
                            .child(icon::glyph(icon::PLAY, theme::text()))
                            .when(episode.is_none(), |action| action.child("Reproducir")),
                    ),
                spot,
                cx,
                move |view, _, window, cx| {
                    if !early {
                        return view.play_download(id, play_key(id), window, cx);
                    }
                    view.library.downloads.watch = Some((id, film.clone(), window.window_handle()));
                    input::open_dialog(WATCH, cx);
                    cx.notify();
                },
            )
            .into_any_element()
        } else {
            face.into_any_element()
        };
        let toggle = match download.state {
            DownloadState::Active | DownloadState::Waiting => Some((icon::PAUSE, "Pausar")),
            DownloadState::Paused(_) => Some((icon::DOWNLOAD, "Reanudar")),
            DownloadState::Failed(_) => Some((icon::ROTATE_CW, "Reintentar")),
            DownloadState::Removing | DownloadState::Done => None,
        }
        .map(|(glyph, action)| {
            input::clickable(
                icon_button(
                    SharedString::from(format!("download-{action}-{index}")),
                    glyph,
                    format!("{action} {name}"),
                    Some(&format!("{key}/toggle")),
                    theme::text(),
                ),
                Spot::new(format!("{key}/toggle")).in_list(&self.downloads.detail_scroll, index),
                cx,
                move |view, _, _, cx| view.library.toggle_download(id, cx),
            )
        });
        let open =
            (ready && episode.is_none()).then(|| self.folder_button(id, &name, &key, index, cx));
        let forget = (done && !playable).then(|| {
            input::clickable(
                button(
                    ("download-forget", index),
                    "Quitar de la lista",
                    theme::surface_2(),
                )
                .role(Role::Button)
                .aria_label(format!("Quitar {name} de la lista")),
                Spot::new(format!("{key}/forget")).in_list(&self.downloads.detail_scroll, index),
                cx,
                move |view, _, _, cx| view.library.forget_download(id, cx),
            )
        });
        let is_episode = episode.is_some();
        let discard = (running || playable).then(|| {
            let action = if is_episode {
                "Quitar"
            } else if playable {
                "Borrar"
            } else {
                "Cancelar"
            };
            let discard = Discard::single(download, name.clone());
            input::clickable(
                icon_button(
                    ("download-cancel", index),
                    icon::TRASH,
                    format!("{action} la descarga de {name}"),
                    Some(&format!("{key}/cancel")),
                    theme::text(),
                ),
                Spot::new(format!("{key}/cancel")).in_list(&self.downloads.detail_scroll, index),
                cx,
                move |view, _, _, cx| {
                    let tab = &mut view.library.downloads;
                    (tab.discard, tab.error) = (Some(discard.clone()), None);
                    input::open_dialog(DISCARD, cx);
                    cx.notify();
                },
            )
        });
        row(face)
            .debug_selector(move || format!("download-detail-row-{id}"))
            .children(toggle)
            .children(open)
            .children(forget)
            .children(discard)
    }

    /// Acciones sobre todos los episodios de la serie (CA-138.4 a CA-138.6).
    fn series_actions(
        &self,
        episodes: &[&DownloadStatus],
        index: usize,
        cx: &mut Context<CatalogView>,
    ) -> Div {
        let first = &episodes[0].download;
        let name = titled(first);
        let ids: Vec<_> = episodes.iter().map(|of| of.download.id).collect();
        let key = format!("library/downloads/{}", first.imdb);
        let state = SeriesState::of(episodes, &self.downloads.missing);
        let summary = info(
            "Descargas de la serie".to_owned(),
            state.text(),
            state.failed > 0,
            index,
        )
        .p_3();
        let toggle = state.unfinished.then(|| {
            let (glyph, action) = if state.runs {
                (icon::PAUSE, "Pausar")
            } else {
                (icon::DOWNLOAD, "Reanudar")
            };
            let ids = ids.clone();
            input::clickable(
                icon_button(
                    SharedString::from(format!("download-{action}-{index}")),
                    glyph,
                    format!("{action} {name}"),
                    Some(&format!("{key}/toggle")),
                    theme::text(),
                ),
                Spot::new(format!("{key}/toggle")).in_list(&self.downloads.detail_scroll, index),
                cx,
                move |view, _, _, cx| view.library.toggle_series(&ids, cx),
            )
        });
        let ready = episodes
            .iter()
            .map(|of| &of.download)
            .find(|of| of.state == DownloadState::Done && !self.downloads.missing.contains(&of.id));
        let folder = ready.map(|of| self.folder_button(of.id, &name, &key, index, cx));
        let discard = input::clickable(
            icon_button(
                ("download-cancel", index),
                icon::TRASH,
                format!("Borrar la descarga de {name}"),
                Some(&format!("{key}/cancel")),
                theme::text(),
            ),
            Spot::new(format!("{key}/cancel")).in_list(&self.downloads.detail_scroll, index),
            cx,
            move |view, _, _, cx| {
                let tab = &mut view.library.downloads;
                let discard = Discard {
                    ids: ids.clone(),
                    series: true,
                    quits: false,
                    keeps: false,
                    name: name.clone(),
                    frees: (!state.unfinished).then_some(state.received),
                };
                (tab.discard, tab.error) = (Some(discard), None);
                input::open_dialog(DISCARD, cx);
                cx.notify();
            },
        );
        row(summary.into_any_element())
            .children(toggle)
            .children(folder)
            .child(discard)
    }

    /// «Abrir carpeta», con el archivo de la descarga `id`.
    fn folder_button(
        &self,
        id: i64,
        name: &str,
        key: &str,
        index: usize,
        cx: &mut Context<CatalogView>,
    ) -> AnyElement {
        input::clickable(
            button(
                ("download-open", index),
                "Abrir carpeta",
                theme::surface_2(),
            )
            .role(Role::Button)
            .aria_label(format!("Abrir la carpeta de {name}")),
            Spot::new(format!("{key}/open")).in_list(&self.downloads.detail_scroll, index),
            cx,
            move |_, _, _, cx| open_folder(id, cx),
        )
        .into_any_element()
    }

    /// Pausa la serie entera o, si nada corre ni espera, la devuelve a la cola en su orden.
    fn toggle_series(&mut self, ids: &[i64], cx: &mut Context<CatalogView>) {
        let Some(downloads) = Downloads::get(cx) else {
            return;
        };
        let runs = (downloads.list().iter())
            .any(|of| ids.contains(&of.download.id) && runs(&of.download.state));
        if runs {
            downloads.pause_all(ids);
        } else if let Err(error) = ids.iter().try_for_each(|&id| downloads.resume(id)) {
            tracing::warn!(%error, "no se pudo reanudar una serie");
        }
        cx.notify();
    }

    /// Quita una terminada de la lista sin borrar su vídeo.
    fn forget_download(&mut self, id: i64, cx: &mut Context<CatalogView>) {
        let Some(downloads) = Downloads::get(cx) else {
            return;
        };
        self.downloads.notice = downloads.forget(id).err().map(|error| {
            tracing::warn!(%error, "no se pudo quitar una descarga de la lista");
            "No se pudo quitar de la lista. Inténtalo de nuevo.".to_owned()
        });
        cx.notify();
    }

    /// Pausa la que corre o espera, y devuelve a la cola las demás.
    fn toggle_download(&mut self, id: i64, cx: &mut Context<CatalogView>) {
        let Some(downloads) = Downloads::get(cx) else {
            return;
        };
        let running = |of: &DownloadStatus| of.download.id == id && runs(&of.download.state);
        if downloads.list().iter().any(running) {
            downloads.pause(id);
        } else if let Err(error) = downloads.resume(id) {
            tracing::warn!(%error, "no se pudo reanudar una descarga");
        }
        cx.notify();
    }

    /// Cierra la confirmación sin cancelar la descarga.
    pub(in crate::screens) fn keep_download(&mut self, cx: &mut Context<CatalogView>) {
        self.downloads.discard = None;
        input::close_dialog(DISCARD, cx);
        cx.notify();
    }

    /// Cierra el aviso sin reproducir.
    pub(in crate::screens) fn leave_watch(&mut self, cx: &mut Context<CatalogView>) {
        self.downloads.watch = None;
        input::close_dialog(WATCH, cx);
        cx.notify();
    }

    /// Avisa de lo que cuesta ver una película mientras se descarga (CA-143.1).
    pub(super) fn watch_dialog(&self, cx: &mut Context<CatalogView>) -> Option<AnyElement> {
        let (id, name, window) = self.downloads.watch.as_ref()?;
        let (id, window) = (*id, *window);
        Some(modal(
            WATCH,
            format!("¿Ver «{name}» mientras se descarga?"),
            div()
                .text_color(theme::text_secondary())
                .child("La descarga puede tardar más y el vídeo puede tener pausas o cortes.")
                .into_any_element(),
            "Reproducir",
            false,
            None,
            move |view: &mut CatalogView, cx| {
                view.library.leave_watch(cx);
                let view = cx.entity();
                cx.defer(move |cx| {
                    let play = |_, window: &mut Window, cx: &mut App| {
                        view.update(cx, |view, cx| {
                            view.play_download(id, play_key(id), window, cx);
                        });
                    };
                    window.update(cx, play).ok();
                });
            },
            |view, cx| view.library.leave_watch(cx),
            cx,
        ))
    }

    fn discard_download(&mut self, cx: &mut Context<CatalogView>) {
        let (Some(chosen), Some(downloads)) = (&self.downloads.discard, Downloads::get(cx)) else {
            return;
        };
        let removed = downloads.remove_all(&chosen.ids);
        let film = chosen.quits && !chosen.series && self.downloads.page.is_none();
        match removed {
            Ok(()) => {
                self.keep_download(cx);
                // Su «…» ya no está.
                if film {
                    input::refocus("library/downloads", cx);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "no se pudo borrar una descarga");
                self.downloads.error = Some("No se pudo borrar. Inténtalo de nuevo.".into());
                cx.notify();
            }
        }
    }

    pub(super) fn discard_dialog(&self, cx: &mut Context<CatalogView>) -> Option<AnyElement> {
        let discard = self.downloads.discard.as_ref()?;
        let name = &discard.name;
        Some(modal(
            DISCARD,
            if discard.quits {
                format!("¿Quitar la descarga de “{name}”?")
            } else {
                format!("¿Borrar la descarga de «{name}»?")
            },
            div()
                .text_color(theme::text_secondary())
                .child(discard.description())
                .into_any_element(),
            if discard.quits {
                "Quitar descarga"
            } else if discard.frees.is_some() {
                "Borrar descarga"
            } else {
                "Borrar"
            },
            true,
            self.downloads.error.as_deref(),
            |view: &mut CatalogView, cx| view.library.discard_download(cx),
            |view, cx| view.library.keep_download(cx),
            cx,
        ))
    }
}

/// El «…» de una película descargada.
fn more_key(id: i64) -> String {
    format!("library/downloads/{id}/more")
}

/// Abre en el sistema la carpeta del archivo de la descarga `id`.
fn open_folder(id: i64, cx: &mut App) {
    let file = Downloads::get(cx).and_then(|downloads| downloads.file(id));
    if let Some(folder) = file.as_deref().and_then(|file| file.parent()) {
        cx.open_with_system(folder);
    }
}

/// El botón de reproducir de una descarga.
pub(in crate::screens) fn play_key(id: i64) -> String {
    format!("library/downloads/{id}/play")
}

/// Título y año de una descarga.
fn titled(download: &Download) -> String {
    match download.year {
        Some(year) => format!("{} ({year})", download.title.name),
        None => download.title.name.clone(),
    }
}

/// Si está en curso o esperando su turno.
const fn runs(state: &DownloadState) -> bool {
    matches!(state, DownloadState::Active | DownloadState::Waiting)
}

/// Marco de una fila, con `card` a la izquierda de sus botones.
fn row(card: AnyElement) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_3()
        .pr_3()
        .rounded_md()
        .bg(theme::surface_color())
        .border_1()
        .border_color(theme::border())
        .child(card)
}

/// Nombre y estado de una fila.
fn info(name: String, text: String, failed: bool, index: usize) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .line_clamp(1)
                .child(name),
        )
        .child(
            div()
                .debug_selector(move || format!("download-status-{index}"))
                .text_sm()
                .text_color(if failed {
                    theme::error()
                } else {
                    theme::text_secondary()
                })
                .child(text),
        )
}

fn bar(received: u64, size: u64) -> Div {
    let part = if size == 0 {
        0.
    } else {
        received as f64 / size as f64
    };
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(theme::progress_track())
        .child(
            div()
                .w(relative(part.clamp(0., 1.) as f32))
                .h_full()
                .rounded_full()
                .bg(theme::ivory()),
        )
}

fn episode_count(count: usize) -> String {
    if count == 1 {
        "1 episodio".to_owned()
    } else {
        format!("{count} episodios")
    }
}

struct PosterProgress {
    active: bool,
    received: u64,
    size: Option<u64>,
}

impl PosterProgress {
    fn text(&self) -> String {
        let label = if self.active {
            "Descargando"
        } else {
            "En pausa"
        };
        self.size.filter(|&size| size > 0).map_or_else(
            || label.to_owned(),
            |size| {
                let percent = (u128::from(self.received) * 100 / u128::from(size)).min(99);
                format!("{label} · {percent} %")
            },
        )
    }
}

fn poster_progress(entries: &[&DownloadStatus]) -> Option<PosterProgress> {
    let active = entries
        .iter()
        .any(|of| of.download.state == DownloadState::Active);
    let paused = entries
        .iter()
        .any(|of| matches!(of.download.state, DownloadState::Paused(_)));
    if !active && !paused {
        return None;
    }
    let received = entries
        .iter()
        .fold(0u64, |total, of| total.saturating_add(of.download.received));
    let size = entries.iter().try_fold(0u64, |total, of| {
        let download = &of.download;
        let size = if download.state == DownloadState::Done {
            download.received.max(download.size.unwrap_or(0))
        } else {
            download.size?
        };
        Some(total.saturating_add(size))
    });
    Some(PosterProgress {
        active,
        received,
        size,
    })
}

fn group_heading(label: &'static str, key: &'static str) -> Div {
    div()
        .debug_selector(move || format!("downloads-{key}"))
        .text_lg()
        .font_weight(FontWeight::BOLD)
        .child(label)
}

/// En orden de alta, con los episodios de cada serie juntos y en orden de temporada.
fn grouped(list: &[DownloadStatus]) -> Vec<Vec<&DownloadStatus>> {
    let mut entries: Vec<Vec<_>> = Vec::new();
    let mut series = HashMap::new();
    for status in list {
        let download = &status.download;
        if download.episode.is_none() {
            entries.push(vec![status]);
            continue;
        }
        let index = *series.entry(&download.imdb).or_insert_with(|| {
            entries.push(Vec::new());
            entries.len() - 1
        });
        entries[index].push(status);
    }
    for entry in &mut entries {
        entry.sort_by(|a, b| a.download.episode.cmp(&b.download.episode));
    }
    entries
}

/// En qué punto está una serie, sumando sus episodios.
struct SeriesState {
    done: usize,
    total: usize,
    failed: usize,
    received: u64,
    size: u64,
    speed: u64,
    /// Alguno corre o espera.
    runs: bool,
    /// Queda alguno sin terminar.
    unfinished: bool,
}

impl SeriesState {
    fn of(episodes: &[&DownloadStatus], missing: &HashSet<i64>) -> Self {
        let mut state = Self {
            done: 0,
            total: episodes.len(),
            failed: 0,
            received: 0,
            size: 0,
            speed: 0,
            runs: false,
            unfinished: false,
        };
        for status in episodes {
            let of = &status.download;
            if missing.contains(&of.id) {
                state.failed += 1;
                continue;
            }
            state.done += usize::from(of.state == DownloadState::Done);
            state.failed += usize::from(matches!(of.state, DownloadState::Failed(_)));
            state.received += of.received;
            state.size += of.size.unwrap_or(of.received);
            state.speed += status.speed;
            state.runs |= runs(&of.state);
            state.unfinished |= of.state != DownloadState::Done;
        }
        state
    }

    fn text(&self) -> String {
        let mut parts = Vec::new();
        if self.unfinished {
            if !self.runs {
                parts.push("En pausa".to_owned());
            }
            parts.push(format!("{} de {}", self.done, episode_count(self.total)));
            let (received, size) = (video_size(self.received), video_size(self.size));
            parts.push(format!("{received} de {size}"));
            if self.runs {
                parts.push(format!("{}/s", video_size(self.speed)));
            }
        } else {
            parts.push(video_size(self.received));
        }
        if self.failed > 0 {
            parts.push(format!("{} con error", self.failed));
        }
        parts.join(" · ")
    }
}

/// Cuántas películas y series hay en la aplicación y cuánto ocupan (CA-142.1).
fn total_text(list: &[DownloadStatus], missing: &HashSet<i64>) -> Option<String> {
    let done: Vec<_> = (list.iter().map(|status| &status.download))
        .filter(|of| of.state == DownloadState::Done && of.folder.is_none())
        .filter(|of| !missing.contains(&of.id))
        .collect();
    let films = done.iter().filter(|of| of.episode.is_none()).count();
    let series: HashSet<_> = (done.iter().filter(|of| of.episode.is_some()))
        .map(|of| &of.imdb)
        .collect();
    let mut parts = Vec::new();
    match films {
        0 => {}
        1 => parts.push("1 película".to_owned()),
        count => parts.push(format!("{count} películas")),
    }
    match series.len() {
        0 => {}
        1 => parts.push("1 serie".to_owned()),
        count => parts.push(format!("{count} series")),
    }
    if parts.is_empty() {
        return None;
    }
    let size = done.iter().filter_map(|of| of.size).sum();
    parts.push(video_size(size));
    Some(format!("Sin conexión: {}", parts.join(" · ")))
}

fn episode_status_text(status: &DownloadStatus, playable: bool) -> String {
    match status.download.state {
        DownloadState::Done if playable => "Descargado".to_owned(),
        DownloadState::Active if status.checking => "Conectando…".to_owned(),
        DownloadState::Active => {
            let progress = PosterProgress {
                active: true,
                received: status.download.received,
                size: status.download.size,
            }
            .text();
            if status.restarted {
                format!("{progress} · {RESTARTED}")
            } else {
                progress
            }
        }
        DownloadState::Paused(None) => "En pausa".to_owned(),
        _ => status_text(status),
    }
}

/// Lo que dice la fila: en qué punto está y cuánto lleva.
fn status_text(status: &DownloadStatus) -> String {
    let download = &status.download;
    let mut parts = Vec::new();
    match &download.state {
        DownloadState::Done => {
            let place = match &download.folder {
                Some(folder) => format!("Guardada en {}", folder.display()),
                None if download.episode.is_some() => "Descargado".to_owned(),
                None => "Descargada".to_owned(),
            };
            parts.push(place);
            parts.extend(download.size.map(video_size));
            return parts.join(" · ");
        }
        DownloadState::Removing => return "Borrando…".to_owned(),
        DownloadState::Waiting => parts.push("En espera".to_owned()),
        DownloadState::Paused(None) => parts.push("En pausa".to_owned()),
        DownloadState::Paused(Some(error)) => parts.push(format!("En pausa. {}", why_not(error))),
        DownloadState::Failed(error) => parts.push(format!("Detenida. {}", why_not(error))),
        DownloadState::Active if status.checking => parts.push("Conectando…".to_owned()),
        DownloadState::Active => {}
    }
    let received = video_size(download.received);
    match download.size {
        Some(size) => {
            // Hacia abajo: 100 % es solo cuando está entera.
            let percent = u128::from(download.received) * 100 / u128::from(size.max(1));
            parts.push(format!("{percent} %"));
            parts.push(format!("{received} de {}", video_size(size)));
        }
        None => parts.push(received),
    }
    if download.state == DownloadState::Active && !status.checking {
        parts.push(format!("{}/s", video_size(status.speed)));
    }
    if status.restarted {
        parts.push(RESTARTED.to_owned());
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{DownloadError, SavedTitle};

    /// CA-141.5 y CA-141.9: qué dice cada estado.
    #[test]
    fn each_state_says_where_the_download_is() {
        let mut status = DownloadStatus {
            download: Download {
                id: 1,
                imdb: "tt1".into(),
                title: SavedTitle {
                    kind: domain::TitleKind::Movie,
                    id: 1,
                    name: "El faro".into(),
                    poster: None,
                },
                episode: None,
                detail: None,
                year: None,
                size: Some(2_000_000_000),
                received: 1_999_000_000,
                folder: None,
                file: "El faro".into(),
                state: DownloadState::Active,
            },
            speed: 4_500_000,
            checking: false,
            restarted: false,
        };
        assert_eq!(status_text(&status), "99 % · 2.0 GB de 2.0 GB · 4.5 MB/s");
        status.download.size = None;
        assert_eq!(status_text(&status), "2.0 GB · 4.5 MB/s");
        status.download.state = DownloadState::Failed(DownloadError::NoAnswer);
        assert_eq!(
            status_text(&status),
            "Detenida. La fuente no responde. · 2.0 GB"
        );
        status.download.state = DownloadState::Done;
        status.download.size = Some(2_000_000_000);
        let list = [status.clone(), status.clone()];
        let total = total_text(&list, &HashSet::new());
        assert_eq!(total.as_deref(), Some("Sin conexión: 2 películas · 4.0 GB"));
        assert_eq!(total_text(&list, &HashSet::from([1])), None);
        status.download.size = None;
        status.download.folder = Some("Cine".into());
        assert_eq!(status_text(&status), "Guardada en Cine");
    }

    #[test]
    fn poster_progress_uses_known_totals_and_preserves_unknown_sizes() {
        let mut status = DownloadStatus {
            download: crate::screens::outage::TestDownloads::film(),
            speed: 0,
            checking: false,
            restarted: false,
        };
        status.download.received /= 2;
        status.download.state = DownloadState::Active;
        assert_eq!(
            poster_progress(&[&status]).unwrap().text(),
            "Descargando · 50 %"
        );
        status.checking = true;
        assert!(episode_status_text(&status, false).starts_with("Conectando…"));
        status.checking = false;
        status.restarted = true;
        assert!(episode_status_text(&status, false).ends_with("empezó de cero"));
        status.download.state = DownloadState::Paused(None);
        assert_eq!(
            poster_progress(&[&status]).unwrap().text(),
            "En pausa · 50 %"
        );
        status.download.size = None;
        assert_eq!(poster_progress(&[&status]).unwrap().text(), "En pausa");
        status.download.state = DownloadState::Done;
        assert!(poster_progress(&[&status]).is_none());
    }

    /// CA-138.4: los episodios van juntos y en orden, y su fila dice lo que suman.
    #[test]
    fn a_series_is_one_row_with_the_sum_of_its_episodes() {
        let status = |id, episode: Option<u16>, state| DownloadStatus {
            download: Download {
                id,
                imdb: if episode.is_some() { "tt2" } else { "tt1" }.into(),
                title: SavedTitle {
                    kind: domain::TitleKind::Series,
                    id: 1,
                    name: "Faros".into(),
                    poster: None,
                },
                episode: episode.map(|number| application::DownloadedEpisode {
                    season: 1,
                    number,
                    name: String::new(),
                }),
                detail: None,
                year: None,
                size: Some(2_000_000_000),
                received: 1_000_000_000,
                folder: None,
                file: String::new(),
                state,
            },
            speed: 0,
            checking: false,
            restarted: false,
        };
        let failed = DownloadState::Failed(DownloadError::NoAnswer);
        let list = [
            status(1, Some(2), failed),
            status(2, None, DownloadState::Done),
            status(3, Some(1), DownloadState::Done),
            status(4, None, DownloadState::Paused(None)),
        ];
        let entries = grouped(&list);
        let ids: Vec<Vec<_>> = (entries.iter())
            .map(|entry| entry.iter().map(|of| of.download.id).collect())
            .collect();
        assert_eq!(ids, [vec![3, 1], vec![2], vec![4]]);
        let state = SeriesState::of(&entries[0], &HashSet::new());
        let text = "En pausa · 1 de 2 episodios · 2.0 GB de 4.0 GB · 1 con error";
        assert_eq!(state.text(), text);
        let total = total_text(&list, &HashSet::new());
        assert_eq!(
            total.as_deref(),
            Some("Sin conexión: 1 película · 1 serie · 4.0 GB")
        );

        let mut episode = list[2].clone();
        let complete = SeriesState::of(&[&episode], &HashSet::new());
        assert_eq!(complete.text(), "1.0 GB");
        let name = episode.download.title.name.clone();
        assert_eq!(
            Discard::single(&episode.download, name.clone()).description(),
            "Se liberan 2.0 GB en el disco."
        );
        // Una completa en otra carpeta también libera su espacio.
        episode.download.folder = Some("Cine".into());
        assert_eq!(
            Discard::single(&episode.download, name.clone()).description(),
            "Se liberan 2.0 GB en el disco."
        );
        episode.download.state = DownloadState::Active;
        assert_eq!(
            Discard::single(&episode.download, name).description(),
            "Se detiene y se borra lo recibido."
        );

        episode.download.state = DownloadState::Waiting;
        let mut other = episode.clone();
        other.download.id += 1;
        let library = Library::new(Err("sin historial".into()), domain::ProfileId(1));
        assert_eq!(
            library.poster_status(&[&episode, &other], None).as_deref(),
            Some("En espera")
        );
    }

    #[test]
    fn metadata_requests_retry_on_the_next_visit_without_overlapping() {
        let mut requests = VisitRequests::default();
        let episode = (1_u64, 2_u16, 3_u16);
        assert!(requests.start(episode));
        requests.finish(episode);
        assert!(!requests.start(episode));
        requests.new_visit();
        assert!(requests.start(episode));
        requests.new_visit();
        assert!(!requests.start(episode));
        requests.finish(episode);
        assert!(requests.start(episode));
    }
}
