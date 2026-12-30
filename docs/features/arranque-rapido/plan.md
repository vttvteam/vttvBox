> Estado: aprobado (la usuaria aprobó todas las historias el 2026-12-30)
> Última actualización: 2026-12-30
> Modo: new-feature

# Plan: arranque rápido

## Orden

1. HU-180: medir primero, para tener la línea base.
2. HU-181: es la mayor ganancia y la de menor coste.
3. HU-182 y HU-183: van en crates distintos y pueden ir en paralelo.
4. HU-184: la pantalla C, sobre las fases que dejan HU-181 a HU-183.

## Riesgos

- Si al medir resulta que predominan las listas con enlaces directos rotos o reabrir el torrent, conviene adelantar las mejoras 4 o 6 del informe de velocidad.
- Las ganancias son estimaciones hasta que se midan.

## Siguiente paso (2026-12-30)

- Las historias HU-180 a HU-184 están aprobadas, pero **la usuaria todavía no ha pedido programarlas**: no se escribe código hasta que lo diga.
- Por error de la orquestadora, un programador empezó HU-180 y HU-181 y se detuvo a medias. Por decisión de la usuaria, esos cambios se quedan sin commit en el árbol de trabajo y se terminarán cuando ella lo pida. Compilan (`cargo check`), pero las pruebas no se han pasado.
  - Archivos nuevos: `crates/ui-gpui/src/timing.rs` y `scripts/tiempos.py`.
  - Archivos tocados: `application/src/{player,streams}.rs`, `infra-player/src/lib.rs`, `ui-gpui/src/{main,movie_view,player/view,screens/sources}.rs`, `movie_view/ficha.rs` y las pruebas `movie_view_{sheet,series}_tests.rs`.
- Al retomar: terminar HU-180 y HU-181 con el encargo de la carpeta de encargos de las maquetas (ignorada por Git), y después HU-182 y HU-183, y por último HU-184.

## Estado (2026-12-30, más tarde)

HU-180 a HU-184 están programadas por encargo de la usuaria y pasan `fmt`, `clippy` y todas las pruebas. Siguen sin commit. Falta la revisión de código (`ponytail-review`) y observar en la aplicación las fases lentas, el fallo y TV.
