> Estado: en revisión (diseño aprobado el 2026-12-28; el texto, sin revisar)
> Última actualización: 2026-12-28
> Modo: new-feature

# Decisiones: filtros de fuentes

## AD-207: Un panel con borrador en lugar de botones de calidad y menú de idiomas

Date: 2026-12-28
Context: un botón por calidad no cabía y «Todas» competía con reproducir; se pidió además ordenar.
Alternatives considered:
- A) Tres botones con su lista cada uno.
- B) Calidades a la vista y orden en las cabeceras de la tabla.
- C) Un botón «Filtros y orden» con un panel que se aplica al final.
Decision: C, elegida por el usuario (2026-12-28).
Consequences: un cambio pequeño abre el panel. Sustituye AD-201. Los idiomas ya no se guardan al marcarlos sino al aplicar. Con más de tres marcados, el panel los muestra todos para que ninguno quede elegido sin verse.
Status: active

## AD-208: Quitar filtros no borra los idiomas del perfil

Date: 2026-12-28
Context: los idiomas se guardan en el perfil y la calidad no.
Alternatives considered:
- A) Mostrar todo solo en esta vez.
- B) Guardar «Todos» en el perfil.
Decision: A, aprobada por el usuario (2026-12-28).
Consequences: al volver a abrir las fuentes vuelven los idiomas guardados.
Status: active

## AD-209: Calidad y orden no se guardan; el orden manda sobre la rapidez

Date: 2026-12-28
Context: con un orden elegido, reordenar además por rapidez lo desharía.
Alternatives considered:
- A) Con orden elegido no se ordena por rapidez ni se ofrece «Respuesta más rápida».
- B) Ordenar primero por rapidez y desempatar con lo elegido. El orden apenas se notaría.
Decision: A.
Consequences: las que no responden siguen al final. Calidad y orden se olvidan al cerrar las fuentes.
Status: active

## AD-210: Solo se nombra lo que está puesto y la tarjeta va en una fila

Date: 2026-12-28
Context: dos rejillas iguales de nombre y valor, la de los filtros y la de la tarjeta, saturaban la parte de arriba.
Alternatives considered:
- A) Etiquetas solo de lo puesto y la tarjeta con el botón debajo.
- B) El botón con el número de filtros y la tarjeta en dos líneas.
- C) Etiquetas solo de lo puesto y la tarjeta con el botón al lado.
- D) Un bloque que es a la vez botón y resumen de los tres valores.
Decision: C, elegida por el usuario sobre maquetas (2026-12-28).
Consequences: no se lee qué está sin filtrar. «Activar motor y reproducir» ocupa dos líneas. Los datos de la tarjeta pierden su rótulo.
Status: active; la parte de la tarjeta, superseded by AD-215 (2026-12-29)
