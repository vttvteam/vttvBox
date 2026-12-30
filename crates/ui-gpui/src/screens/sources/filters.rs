//! Lo que se ve y en qué orden (HU-156): el panel «Filtros y orden», que trabaja sobre un borrador hasta «Aplicar» (AD-207).

use super::{
    DIALOG, FILTERS, Panel, SD, language_name, look, resolution_label, secondary, tab_key,
};
use crate::input::{self, Spot, nav::Dir};
use crate::movie_view::MovieView;
use crate::movie_view::labels;
use crate::settings::switch_at;
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::button::{focus_hint, named};
use crate::widgets::icon::{self, glyph};
use crate::widgets::language_flag;
use crate::widgets::side_panel::{fading_list, header_button};
use application::{ReadSource, SourceTab};
use domain::{Language, StreamSource};
use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, prelude::*};

/// Volver a ver todo lo que hay, desde el panel sin coincidencias.
pub(crate) const SHOW_ALL: &str = "sources/filters/show-all";
/// El interruptor «Usar idiomas del perfil».
pub(crate) const PROFILE: &str = "sources/filters/profile";
/// La fila que abre la lista entera de idiomas.
pub(crate) const ALL_LANGUAGES: &str = "sources/filters/languages";
/// «Quitar filtros».
pub(crate) const CLEAR: &str = "sources/filters/clear";
/// «Aplicar».
pub(crate) const APPLY: &str = "sources/filters/apply";
/// Idiomas que el panel ofrece sin abrir la lista entera, además de «Todos».
const NEAR: usize = 3;

/// El orden elegido (CA-156.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Order {
    /// El de siempre, o por rapidez con la prueba encendida.
    #[default]
    Default,
    /// De más semillas a menos.
    MostSeeds,
    /// De menos semillas a más.
    FewestSeeds,
    /// De mayor tamaño a menor.
    Largest,
    /// De menor tamaño a mayor.
    Smallest,
}

impl Order {
    /// Si se ordena por semillas, en cualquiera de los dos sentidos.
    pub(crate) const fn by_seeds(self) -> bool {
        matches!(self, Self::MostSeeds | Self::FewestSeeds)
    }

    const fn by_size(self) -> bool {
        matches!(self, Self::Largest | Self::Smallest)
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Default => "Predeterminado",
            Self::MostSeeds => "Más semillas",
            Self::FewestSeeds => "Menos semillas",
            Self::Largest => "Mayor tamaño",
            Self::Smallest => "Menor tamaño",
        }
    }

    /// Puesto de una fuente; las que no dicen el dato van al final en los dos sentidos.
    pub(super) fn rank(self, source: &ReadSource) -> (bool, u64) {
        let torrent = matches!(source.stream.source, StreamSource::Torrent(_));
        let value = match self {
            Self::Default => Some(0),
            Self::MostSeeds | Self::FewestSeeds => {
                source.seeders.filter(|_| torrent).map(u64::from)
            }
            Self::Largest | Self::Smallest => source.size,
        };
        let down = matches!(self, Self::MostSeeds | Self::Largest);
        value.map_or((true, 0), |value| {
            (false, if down { u64::MAX - value } else { value })
        })
    }
}

/// Lo elegido en el panel, sin aplicar todavía.
#[derive(Clone)]
pub(crate) struct Draft {
    /// Calidades elegidas, en grupos de `bucket`; ninguna son todas.
    pub qualities: Vec<u16>,
    /// Idiomas elegidos.
    pub tab: SourceTab,
    /// Orden elegido.
    pub order: Order,
    /// Sigue los idiomas del perfil (CA-167.3).
    pub follows: bool,
    /// La persona marcó idiomas: solo entonces se guardan en el perfil (AD-208).
    pub languages_changed: bool,
    /// Se ve la lista entera de idiomas en lugar del panel.
    pub all_languages: bool,
}

/// Foco de la opción de una calidad; 0 es «Sin indicar».
pub(crate) fn quality_key(lines: u16) -> String {
    format!("sources/filters/quality/{lines}")
}

/// Foco de la opción de un orden.
pub(crate) fn order_key(order: Order) -> &'static str {
    match order {
        Order::Default => "sources/filters/order/default",
        Order::MostSeeds => "sources/filters/order/most-seeds",
        Order::FewestSeeds => "sources/filters/order/fewest-seeds",
        Order::Largest => "sources/filters/order/largest",
        Order::Smallest => "sources/filters/order/smallest",
    }
}

fn quality_label(lines: u16) -> String {
    match lines {
        SD => "SD".to_owned(),
        lines => resolution_label(lines).unwrap_or_else(|| "Sin indicar".to_owned()),
    }
}

/// Una opción que se marca o se elige: pulsada o no, para el lector de pantalla.
fn option(tile: Stateful<Div>, name: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let selector: SharedString = name.into();
    tile.role(gpui::accesskit::Role::Button)
        .aria_label(selector)
        .aria_toggled(if on {
            gpui::accesskit::Toggled::True
        } else {
            gpui::accesskit::Toggled::False
        })
}

fn title(text: &'static str) -> Div {
    div()
        .px_1()
        .pb_1()
        .text_sm()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text)
}

impl Panel<'_> {
    /// El botón de «Filtros y orden», en la cabecera (CA-179.5).
    pub(super) fn filters_button(&self, cx: &mut Context<MovieView>) -> Stateful<Div> {
        let mut spot = Spot::new(FILTERS).in_dialog(DIALOG);
        if let Some(first) = self.table.entry() {
            spot = spot.toward(Dir::Down, first);
        }
        let button = icon_button(
            FILTERS,
            icon::SLIDERS,
            "Filtros y orden",
            Some(FILTERS),
            theme::text(),
        )
        .debug_selector(|| "sources-filters-open".into());
        input::clickable(header_button(button), spot, cx, |view, _, _, cx| {
            view.open_filters(cx)
        })
    }

    /// Con los filtros no queda ninguna (CA-156.7).
    pub(super) fn nothing_matches(&self, cx: &mut Context<MovieView>) -> AnyElement {
        let total = self.table.total;
        let label = if total == 1 {
            "Ver la fuente".to_owned()
        } else {
            format!("Ver las {total} fuentes")
        };
        let button = look::play(SHOW_ALL.into())
            .debug_selector(|| "sources-show-all".into())
            .role(gpui::accesskit::Role::Button)
            .aria_label(label.clone())
            .px_8()
            .child(label);
        div()
            .debug_selector(|| "sources-nothing-matches".into())
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child("No hay fuentes con estos filtros")
            // CA-66.4: si es por el idioma, se dice cuál falta.
            .children((self.table.none_in(&self.tab, self.searching)).then(|| {
                let names: Vec<_> = (self.tab.languages().iter())
                    .map(|&language| labels::spoken(language))
                    .collect();
                secondary()
                    .debug_selector(|| "sources-no-language".into())
                    .child(format!("Ninguna en {} por ahora.", names.join(" o ")))
            }))
            .child(input::clickable(
                button,
                Spot::new(SHOW_ALL).in_dialog(DIALOG).initial(),
                cx,
                |view, _, _, cx| view.show_every_source(cx),
            ))
            .into_any_element()
    }

    /// El panel «Filtros y orden»: las opciones, con desplazamiento, y el pie fijo.
    pub(super) fn filter_panel(&self, draft: &Draft, cx: &mut Context<MovieView>) -> AnyElement {
        let mut blocks = Vec::new();
        if self.table.present.len() > 1 {
            blocks.push(self.quality_block(draft, blocks.len(), cx));
        }
        if !self.tabs.is_empty() {
            blocks.push(self.language_block(draft, cx));
        }
        blocks.push(self.order_block(draft, blocks.len(), cx));
        // En la tarjeta mide lo que sus opciones; en Televisión, todo el alto del panel.
        let card = !self.television;
        let fit = |of: Div| if card { of.flex_auto() } else { of.flex_1() };
        let options = div()
            .id("sources-filter-options")
            .debug_selector(|| "sources-filter-options".into())
            .track_scroll(self.tabs_scroll)
            .map(|list| {
                if card {
                    list.flex_auto()
                } else {
                    list.flex_1()
                }
            })
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .children(blocks);
        // Si no caben, el borde difuminado dice que hay más.
        let options = fit(fading_list(self.tabs_scroll, options, cx));
        fit(div().debug_selector(|| "sources-filter-panel".into()))
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(options)
            .child(self.filter_footer(cx))
            .into_any_element()
    }

    /// El foco de una opción del panel, que hace visible su bloque.
    fn spot(&self, key: impl Into<SharedString>, block: usize) -> Spot {
        Spot::new(key)
            .in_dialog(DIALOG)
            .in_list(self.tabs_scroll, block)
    }

    fn quality_block(
        &self,
        draft: &Draft,
        block: usize,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let tiles: Vec<_> = (self.table.present.iter())
            .map(|&lines| {
                let key = quality_key(lines);
                let on = draft.qualities.contains(&lines);
                let selector = key.clone();
                let tile = look::tile(key.clone().into(), on)
                    .debug_selector(move || selector.clone())
                    .flex_1()
                    .justify_center()
                    .child(quality_label(lines));
                input::clickable(
                    option(tile, quality_label(lines), on),
                    self.spot(key, block),
                    cx,
                    move |view, _, _, cx| view.toggle_quality(lines, cx),
                )
            })
            .collect();
        div()
            .flex_shrink_0()
            .child(title("Calidad"))
            // En Televisión no caben en un renglón.
            .child(div().flex().flex_wrap().gap_2().children(tiles))
            .into_any_element()
    }

    /// Un idioma o, sin él, «Todos», con su casilla (CA-156.3).
    fn language_tile(
        &self,
        language: Option<Language>,
        draft: &Draft,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let key = tab_key(language);
        let name = language.map_or("Todos", language_name);
        let on = match language {
            Some(language) => draft.tab.languages().contains(&language),
            None => draft.tab.languages().is_empty(),
        };
        let selector = key.clone();
        let tile = look::tile(key.clone().into(), false)
            .debug_selector(move || selector.clone())
            .flex_1()
            .min_w_0()
            .children(language.map(|language| language_flag(language, theme::text())))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(language.map_or("Todos", labels::short)),
            )
            .child(look::checkbox(on));
        input::clickable(
            option(tile, name, on),
            self.language_spot(key),
            cx,
            move |view, _, _, cx| view.choose_tab(language, cx),
        )
        .into_any_element()
    }

    fn language_spot(&self, key: impl Into<SharedString>) -> Spot {
        Spot::new(key)
            .in_dialog(DIALOG)
            .in_list_by_bounds(self.tabs_scroll)
    }

    fn language_block(&self, draft: &Draft, cx: &mut Context<MovieView>) -> AnyElement {
        let offered: Vec<Language> = self.tabs.iter().filter_map(|&(of, _)| of).collect();
        let profile = self.profile.then(|| {
            let name = "Usar idiomas del perfil";
            switch_at(
                self.language_spot(PROFILE),
                PROFILE,
                name,
                div().child(name),
                draft.follows,
                cx,
                |view, on, cx| view.follow_profile(on, cx),
            )
            // El anillo del interruptor también debe quedar dentro del recorte.
            .mx_0()
        });
        // Tres sitios: antes los elegidos y después los demás. Con más de tres elegidos, todos.
        let chosen = draft.tab.languages();
        let spare = NEAR.saturating_sub(offered.iter().filter(|of| chosen.contains(of)).count());
        let others: Vec<Language> = (offered.iter().copied())
            .filter(|of| !chosen.contains(of))
            .take(spare)
            .collect();
        let near: Vec<Language> = (offered.iter().copied())
            .filter(|of| chosen.contains(of) || others.contains(of))
            .collect();
        let tiles: Vec<_> = [None]
            .into_iter()
            .chain(near.iter().copied().map(Some))
            .collect();
        let mut rows = Vec::new();
        for pair in tiles.chunks(2) {
            let mut row = div().flex().gap_2();
            for &language in pair {
                row = row.child(self.language_tile(language, draft, cx));
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1());
            }
            rows.push(row);
        }
        let more = (offered.len() > NEAR).then(|| {
            let row = look::tile(ALL_LANGUAGES.into(), false)
                .debug_selector(|| "sources-all-languages".into())
                .role(gpui::accesskit::Role::Button)
                .aria_label("Ver todos los idiomas")
                .justify_between()
                .child("Ver todos los idiomas")
                .child(glyph(icon::CHEVRON_RIGHT, theme::text_secondary()));
            input::clickable(
                row,
                self.language_spot(ALL_LANGUAGES),
                cx,
                |view, _, _, cx| view.show_all_languages(cx),
            )
        });
        div()
            .flex_shrink_0()
            .child(title("Idiomas"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(profile)
                    .children(rows)
                    .children(more),
            )
            .into_any_element()
    }

    fn segment(
        &self,
        (key, label): (&'static str, &'static str),
        (to, on): (Order, bool),
        block: usize,
        cx: &mut Context<MovieView>,
    ) -> AnyElement {
        let segment = look::segment(key.into(), on)
            .debug_selector(move || key.into())
            .child(label);
        input::clickable(
            option(segment, label, on),
            self.spot(key, block),
            cx,
            move |view, _, _, cx| view.choose_order(to, cx),
        )
        .into_any_element()
    }

    fn order_block(&self, draft: &Draft, block: usize, cx: &mut Context<MovieView>) -> AnyElement {
        let order = draft.order;
        // Cambiar de dato empieza por el mayor; repetir el que está no cambia el sentido.
        let seeds = (!order.by_seeds()).then_some(Order::MostSeeds);
        let size = (!order.by_size()).then_some(Order::Largest);
        let kinds = [
            (
                (order_key(Order::Default), "Predeterminado"),
                (Order::Default, order == Order::Default),
            ),
            (
                ("sources/filters/order/seeds", "Semillas"),
                (seeds.unwrap_or(order), order.by_seeds()),
            ),
            (
                ("sources/filters/order/size", "Tamaño"),
                (size.unwrap_or(order), order.by_size()),
            ),
        ];
        let mut first = look::segmented();
        for (names, to) in kinds {
            first = first.child(self.segment(names, to, block, cx));
        }
        let directions = match order {
            Order::Default => None,
            _ if order.by_seeds() => Some([Order::MostSeeds, Order::FewestSeeds]),
            _ => Some([Order::Largest, Order::Smallest]),
        };
        let directions = directions.map(|pair| {
            let mut row = look::segmented();
            for to in pair {
                let names = (order_key(to), to.label());
                row = row.child(self.segment(names, (to, order == to), block, cx));
            }
            row
        });
        let hint = (order != Order::Default).then(|| {
            secondary()
                .px_1()
                .child("Las fuentes sin ese dato van al final.")
        });
        div()
            .flex_shrink_0()
            .child(title("Orden"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(first)
                    .children(directions)
                    .children(hint),
            )
            .into_any_element()
    }

    fn filter_footer(&self, cx: &mut Context<MovieView>) -> Div {
        let clear = look::circle(CLEAR.into()).child(glyph(icon::FILTER_X, theme::text()).size_5());
        // El nombre va encima: debajo taparía la ayuda del mando.
        let clear = named(clear, "Quitar filtros", None)
            .debug_selector(|| "sources-clear-filters".into())
            .child(focus_hint(CLEAR, "Quitar filtros".into(), Some(Dir::Up)));
        let label = match self.matches {
            _ if self.table.total == 0 => "Aplicar".to_owned(),
            1 => "Aplicar · 1 fuente".to_owned(),
            count => format!("Aplicar · {count} fuentes"),
        };
        let apply = look::play(APPLY.into())
            .debug_selector(|| "sources-apply".into())
            .role(gpui::accesskit::Role::Button)
            .aria_label(label.clone())
            .flex_1()
            .child(label);
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_3()
            .child(input::clickable(
                clear,
                Spot::new(CLEAR).in_dialog(DIALOG),
                cx,
                |view, _, _, cx| view.clear_filters(cx),
            ))
            .child(input::clickable(
                apply,
                Spot::new(APPLY).in_dialog(DIALOG),
                cx,
                |view, _, _, cx| view.apply_filters(cx),
            ))
    }
}
