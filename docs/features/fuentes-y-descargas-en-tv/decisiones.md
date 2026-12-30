> Estado: en revisión (AD-227 y AD-228 son elecciones de la usuaria; AD-229 y AD-230 esperan su aprobación)
> Última actualización: 2026-12-29
> Modo: new-feature

# Decisiones: fuentes y descargas en televisión

## AD-227: En televisión, fuentes y descargas van en una franja inferior

Date: 2026-12-29
Context: el rediseño de «Elegir fuente» y de Descargas (tabla de 5 columnas, fila destacada, pie con el archivo) se consideró demasiado cargado para una persona común que mira la pantalla a 3 m con el mando.
Alternatives considered:
- D1, lista lateral: un panel a la derecha con filas de dos líneas. Era la más madura, pero se parece al panel actual.
- D2, una propuesta: un diálogo con una sola fuente y «Cambiar fuente». Era la más ligera, pero cambiar de idioma cuesta más pasos.
- D3, franja inferior: hasta tres tarjetas que se recorren de izquierda a derecha, con la ficha visible encima, y la Biblioteca con pósteres.
- D4, índice de audio: una columna de idiomas y una lista a pantalla completa. Era la que menos simplificaba.
- D5, cara a cara: la propuesta fija junto a una alternativa. No se dibujó, porque exige aprender más.
Decision: D3, elegida por la usuaria (2026-12-29: «me encanta la D3, para televisión, falta pulirla un poco»). Las ideas están en `docs/features/elegir-fuente/mockups/ideas-tv.md` y las maquetas en `…/mockups/tv/D3-franja-inferior/`, que Git ignora (AD-156).
Consequences: en televisión sustituye a AD-90 (panel lateral de filas cortas) y a la presentación en tabla de HU-147 y HU-161. Recorrer cientos de fuentes en horizontal es lento, así que «Filtros y orden» debe quedar a una pulsación y se añade «Fuente N de M». Queda una ronda de pulido antes de aprobar las historias.
Status: superseded by AD-231 (2026-12-29: la usuaria eligió la ficha que elige sola para PC y TV)

## AD-228: Cada fuente muestra solo calidad, audio y subtítulos

Date: 2026-12-29
Context: había que decidir qué datos de cada fuente se ven sin abrir el detalle.
Alternatives considered: los cinco de la tabla actual; calidad, audio y subtítulos; calidad, audio y tamaño.
Decision: calidad, idioma del audio y subtítulos, elegidos por la usuaria (2026-12-29). Tamaño, respuesta, semillas, addon y archivo pasan a «Ver detalles» y, al descargar, a «Revisar descarga».
Consequences: dos fuentes con el mismo resumen solo se distinguen abriendo el detalle. Vale para televisión. En escritorio está por decidir si se añade el tamaño (`plan.md`).
Status: active

## AD-229: La lista de fuentes se retiene hasta mostrarla entera

Date: 2026-12-29
Context: las fuentes aparecen addon a addon (AD-80) y la lista cambia mientras se mira. En televisión eso lleva a aceptar una fila que se acaba de mover. La usuaria pidió una pantalla de carga «semi falsa» que muestre bien lo ya cargado, y dejó la forma en manos de la orquestadora.
Alternatives considered:
- A) Mostrar las fuentes según llegan, como hoy, aunque sin reordenarlas. Se descartó porque el orden final queda mal: la mejor fuente puede llegar la última.
- B) Esperar siempre a todos los addons. Se descartó porque un addon lento hace esperar hasta su límite.
- C) Retener la lista con una carga breve y mostrarla entera cuando respondan todos o a los 4 s, añadiendo al final, sin mover el foco, lo que llegue después.
Decision: C, propuesta por la orquestadora y pendiente de que la usuaria la apruebe, incluido el valor de 4 s.
Consequences: en la presentación de televisión cambia AD-80 (sin tocar el reparto de tareas por addon, que se conserva). Las fuentes tardías quedan al final aunque sean mejores. Durante la carga solo se puede cerrar o activar el motor.
Status: active (pendiente de aprobación)

## AD-230: El modo de pantalla elige también la disposición

Date: 2026-12-29
Context: el modo «Televisión» solo aumenta la escala (AD-63). La franja de AD-227 no conviene con ratón en un monitor cercano, y la usuaria señaló que a quien usa PC no siempre le gusta la interfaz de TV.
Alternatives considered: el mismo diseño en los dos modos; un ajuste aparte para elegir el diseño; que el modo de pantalla elija la disposición.
Decision: el modo elige la disposición de estas tres superficies: «Televisión» usa la franja y «Escritorio» usará el diseño que se apruebe para PC. No se añade ningún ajuste. Es una propuesta de la orquestadora, pendiente de aprobar.
Consequences: amplía AD-63. Hay dos presentaciones de las mismas superficies sobre los mismos datos, y las pruebas de interfaz deben cubrir las dos. Mientras no haya diseño de escritorio aprobado, «Escritorio» conserva el actual.
Status: active (pendiente de aprobación)

## AD-231: Explorar una ficha que elige sola, con el idioma en el reproductor

Date: 2026-12-29
Context: a la usuaria no la convencieron las cuatro direcciones de escritorio (P1–P4). Pidió buscar referencias y recorrer la app Apple TV. Allí la ficha no pide nada antes de reproducir: muestra unas insignias y los botones «Reproducir» y «Descargar», y el audio y los subtítulos se cambian en el reproductor. La orquestadora propuso llevar eso a vttvBox y la usuaria pidió dibujarlo para PC y TV («sorpréndeme»).
Alternatives considered: seguir con la franja D3 en TV y elegir una de P1–P4 en PC; la dirección Apple TV solo en PC; la dirección Apple TV en los dos modos.
Decision: dibujar maquetas de la dirección Apple TV para los dos modos. Todavía no sustituye a AD-227 ni a ninguna historia: se decidirá al ver las maquetas. Vistas las maquetas (`mockups/ficha/`), la usuaria dijo el 2026-12-29 que la convencen las dos versiones, PC y TV, y pidió conservar la identidad de la aplicación. Falta reescribir las historias y resolver las contradicciones de abajo antes de sustituir a AD-227.
Consequences: **contradicciones, preguntadas y registradas**, que solo se resolverán si se elige esta dirección:
- CA-172.1 y HU-140/HU-160 piden ver el tamaño y el espacio libre antes de descargar. Aquí «Descargar» empieza directamente y el espacio solo se avisa si no cabe.
- AD-90 y AD-227 hacen del panel «Elegir fuente» el paso previo. Aquí pasa a ser secundario («Otra versión»).
- Cambiar de idioma desde el reproductor a otra fuente es una capacidad nueva: cambiar de fuente sin perder la posición. Necesitaría su propia historia.
Status: active (elegida por la usuaria; historias por reescribir)

## AD-232: Descargar empieza al instante y solo avisa si no cabe

Date: 2026-12-29
Context: CA-172.1, HU-140 y HU-160 piden mostrar el tamaño y el espacio libre antes de descargar. En la dirección de AD-231, «Descargar» empieza con la fuente propuesta.
Alternatives considered: revisar siempre antes de descargar; descargar al instante y avisar solo si no cabe.
Decision: descargar al instante y avisar solo si no cabe («Faltan N GB de espacio» con «Elegir carpeta…»). Lo eligió la usuaria el 2026-12-29: «el aviso es muy buena».
Consequences: cuando se reescriban sus historias, deja sin efecto la revisión previa de CA-172.1 y la parte equivalente de HU-140 y HU-160. El tamaño sigue visible en «Actividad» y en «Otra versión».
Status: active

## AD-233: Las insignias de la ficha llevan bandera

Date: 2026-12-29
Context: en la ficha de AD-231, el idioma de la fuente propuesta puede ir en texto («Latino») o con la bandera de la app delante. Se dibujaron las dos variantes en PC y en TV (`mockups/ficha/*-02a-texto` y `*-02b-bandera`).
Alternatives considered: solo texto; bandera en el audio y en los subtítulos; bandera solo en el audio.
Decision: con bandera, elegida por la usuaria el 2026-12-29 (variante `02b`). El audio lleva la bandera y el nombre («Latino»). Los subtítulos llevan el icono de subtítulos y la bandera, o «ES» cuando el español no dice su variante, como manda AD-225.
Consequences: se reutiliza `widgets/flags.rs`. La orquestadora propone quitar el marco propio de «ES» dentro de la insignia de subtítulos, para no poner una caja dentro de otra. Está pendiente de que la usuaria lo apruebe.
Status: active
