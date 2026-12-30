> Estado: aprobado por delegación (la usuaria, 2026-12-30: «Termines todos los pendientes y los sin empezar, completamente todos»); queda pendiente su revisión al volver
> Última actualización: 2026-12-30
> Modo: new-feature

# Historias: descargas en pósteres

Sustituye en PC y TV la presentación de la pestaña Descargas (HU-138, HU-141 a HU-143, y HU-173 de la franja D3, que no se implementó). Las acciones y los estados de hoy se conservan.

## HU-188: Descargas como pósteres

Cubre: RF-41.14.

**Historia.** Como espectador, quiero ver mis descargas como en una biblioteca, por su póster.

**Criterios de aceptación.**

1. CA-188.1: Biblioteca › Descargas muestra el título «Descargas», con «Biblioteca ›» delante, y dos grupos: «Películas» y «Series», cada uno con sus pósteres en rejilla. Debajo de cada póster va el título y una línea: el año y la duración en una película, «N episodios» en una serie.
2. CA-188.2: Una descarga en curso o en pausa lleva sobre su póster una barra de avance y, debajo, «Descargando · N %» o «En pausa · N %».
3. CA-188.3: Con el foco o con el puntero encima, el póster se resalta con el anillo marfil. Aceptar abre una película (o la reproduce sin conexión si está completa, con las reglas de HU-142 y HU-143) o la página de la serie.
4. CA-188.4: Sin descargas se lee «Aún no hay descargas».

**Estado.** en progreso: implementada (Nico, 2026-12-30); criterios en `docs/04-calidad.md`.

## HU-189: Una serie descargada y quitar episodios

Cubre: RF-41.14.

**Historia.** Como espectador, quiero ver qué episodios de una serie tengo descargados y quitar los que ya vi.

**Criterios de aceptación.**

1. CA-189.1: La página de una serie descargada muestra su póster y, a su lado, el título, «año · Serie · N episodios descargados». Debajo, agrupados por temporada, los episodios en filas, cada una con miniatura, «EPISODIO N», título, duración, estado («Descargado», «Descargando · N %» o «En pausa») y un botón de quitar.
2. CA-189.2: Quitar abre la confirmación «¿Quitar la descarga de “Título”?», con «Se liberan N GB en el disco.» si está completa o «Se detiene y se borra lo recibido.» si aún se descarga (2026-12-30, la cifra cambiaría mientras tanto), «Quitar descarga» y «Cancelar», y el foco empieza en «Cancelar». Al confirmar se borra la descarga, como ya hace la app.
3. CA-189.3: Aceptar sobre una fila descargada la reproduce sin conexión.

**Estado.** en progreso: implementada (Nico, 2026-12-30); criterios en `docs/04-calidad.md`.
