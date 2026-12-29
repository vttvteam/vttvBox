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

## AD-223: La lista sigue todos los idiomas del perfil

Date: 2026-12-29
Context: el perfil guarda una lista ordenada de audios (AD-181), pero la lista de fuentes solo usaba el primero. Además, al aplicar un idioma una vez, esa selección mandaba siempre sobre el perfil, sin forma de volver.
Alternatives considered:
- A) Seguir todos los idiomas del perfil, con un interruptor en los filtros.
- B) Una casilla «Los del perfil» junto a «Todos». Parece un idioma más.
- C) Además, pasar a seguir el perfil las selecciones guardadas que coinciden con su primer idioma. Pisaría a quien eligió solo ese a propósito.
Decision: A, aprobada por el usuario sobre maqueta (2026-12-29).
Consequences: cambia de AD-181 que el filtro sea independiente del perfil. Quien ya tenía idiomas elegidos enciende el interruptor una vez. El orden entre idiomas solo vale siguiendo el perfil: una selección propia no expresa preferencia. No hace falta migrar: no guardar selección ya significaba seguir el perfil.
Status: active

## AD-224: El español sin precisar va en un grupo que se puede ocultar

Date: 2026-12-29
Context: al filtrar por «Latino» salían fuentes que solo dicen «español» entre las latinas, porque el orden por rapidez deshacía el de CA-66.3. El usuario las tomaba por castellanas y no quiere verlas mezcladas.
Alternatives considered:
- A) Un grupo aparte al final, que se puede ocultar, igual que «No dicen su idioma».
- B) Dejarlas detrás de las exactas dentro de cada grupo de rapidez. Seguirían mezcladas.
- C) No mostrarlas. Muchas traen varios idiomas y sí pueden traer latino.
Decision: A, elegida por el usuario sobre maqueta (2026-12-29).
Consequences: sustituye la parte de AD-111 por la que cuentan en las dos variantes. Con una variante del español elegida, una fuente con «español» e inglés va en ese grupo aunque se haya elegido también inglés, para que la lista no vuelva a mezclarlas. Los dos grupos se guardan por perfil junto a los idiomas elegidos. La propuesta va la primera de su grupo y no de toda la lista: si subiera, habría una dudosa entre las latinas. «La más rápida» se sigue diciendo de la más rápida de todas, aunque la propuesta sea otra.
Status: active
