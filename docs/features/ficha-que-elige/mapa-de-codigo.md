> Estado: referencia de trabajo (Bruno, explorador, 2026-12-29). Los números de línea son de la revisión ff97290 y pueden haber cambiado.
> Última actualización: 2026-12-29
> Modo: new-feature

# Mapa de código: ficha que elige

Las rutas son relativas a `crates/`, y `ui/` significa `ui-gpui/src/`.

- **Cabecera de la ficha**, común a película y serie:
  - `ui/screens/movie.rs`: `Detail::render` `:329`, `hero` `:387`, `header` `:695` y `Controls` `:45-61`.
  - Mientras carga la ficha se pinta `primary_blocks` `:765`.
- **Película** (`ui/movie_view.rs`):
  - `render` `:2078`.
  - El botón de reproducir está en `:2207-2220`, con el foco `sources::TRIGGER`. Llama a `open_sources` `:612` → `show_sources` `:618`.
- **Serie** (`ui/screens/series.rs`):
  - `render` `:827`, el botón `series-play` en `:849` y `play_label` `:929`.
  - `open_episode` `:406` → `show_episode(.., MovieView::open_sources)`.
- **Búsqueda**:
  - `load_sources` `:695` → `ListStreams::prepare` (`application/src/streams.rs:1111`). Luego `prepared` `:1050` → `ask_unanswered` `:1076`, con una tarea por addon (AD-80), y `answered` `:1097`.
  - El estado vive en `StreamsState` (`ui/screens/sources.rs:425`).
  - Ha terminado cuando el estado es `Ready` y `unanswered` está vacío. `Loading` también cuenta como buscando. El número de encontradas está en `Table.found` (`sources.rs:561`).
- **Hoy todo depende de `sources_open`**:
  - la tabla `movie_view.rs:2090-2097`;
  - `auto_test` y `auto_check` en `movie_view/checks.rs:545` y `:733`;
  - `close_sources` cancela `:1155`.
- **Propuesta**:
  - `Found::table(key, checks) -> Rc<Table>` (`sources.rs:664`) devuelve `Table.lead: Option<(&str, RowId)>`, y la fila está en `table.rows: Vec<Source>`.
  - `featured()` `:1023` da `None` mientras se busca, salvo que haya una fuente recordada (`pin_last` `:987`).
  - `table_key` está en `movie_view.rs:804`.
  - Para reproducirla sirven de modelo `keep_source` `:1673` y `play` `:1249`.
- **Datos de una fuente**:
  - `ReadSource` (`application/src/streams.rs:316-341`): `audio`, `spanish`, `subtitles`, `resolution`, `size`.
  - **No hay ningún dato de canales.**
  - `Source` (`sources.rs:1098`) tiene campos privados: `resolution`, `heard` y `codes`.
  - Formateadores: `resolution_label` `:2635`, `movie_view/labels.rs` (`audio`, `subtitles`) y `widgets/flags.rs:95 language_flag`.
- **Estados**, en `Panel::render` `sources.rs:1417`:
  - `nothing` `:2431`, `failure` `:2346`, `engine_notice` `:1693` y `filtered_out` `:1513`;
  - los textos están en `ui/messages.rs:134`;
  - el consentimiento está en `torrent_panel.rs:72`, y la respuesta vuelve por `engine_changed` `movie_view.rs:1201`.
- **Modo de pantalla**:
  - `theme::scale`; el modo está en `CatalogView.mode` (`screens/catalog.rs:136`).
  - **`MovieView` no recibe el modo.**
- **Componentes** (`widgets/`):
  - `button.rs`: `primary_button`, `primary_blocks`, `ivory_button`, `glass_button`, `round_icon_button` e `icon_button`;
  - `skeleton.rs`: `pill`, `line`, `on_panel` y `veil`;
  - `side_panel.rs`: `SidePanel` y `fading_list`;
  - `selectable.rs`: `chip`.
  - No hay ningún componente de insignia.
- **Pruebas**:
  - `ui/movie_view_tests.rs` (`movie_page`, `click`, `ready`), `movie_view_check_tests.rs`, `movie_view_lookup_tests.rs`, `movie_view_group_tests.rs`, las de la serie en `series.rs:~1035` y las del panel al final de `sources.rs`.
  - Muchas abren el panel con `click(sources::TRIGGER)`.
- **Descargas**:
  - El botón está en `movie_view.rs:2222` → `open_download` (`movie_view/download.rs:136`), que abre el mismo panel. Luego `choose_source` `:147` → `saving_dialog` `:449`.
  - En series: `screens/series/download.rs:39`.
  - El espacio libre se lee con `Disk.free_space()` y se comprueba en `application/src/downloads.rs:976`.
