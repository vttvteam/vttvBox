> Estado: aprobado por adelantado (la usuaria, 2026-12-29: «haces las historias, las apruebo todas y ya lo discutimos»)
> Última actualización: 2026-12-29
> Modo: new-feature

# Historias: ficha que elige

Las maquetas aprobadas no se versionan (AD-156). Están en la carpeta de maquetas de elegir-fuente, en `ficha/PC/` y `ficha/TV/`, que Git ignora: las pantallas 01, 02 y 02b (insignias con bandera), 06 y 07. Lo aprobado se describe aquí con texto. Las pruebas usan el addon de prueba propio (`experiments/test-addon/`) y títulos de licencia libre.

Ninguna historia cambia el orden, los filtros, la elección de la propuesta, las pruebas de fuentes ni el consentimiento del motor de torrents: cambia dónde y cuándo se ven. Sustituyen en los dos modos a HU-169 y HU-171 de `fuentes-y-descargas-en-tv`, que no se implementan (AD-231).

**Cómo es la ficha aprobada:**
- La foto a sangre y el título, como hoy (AD-70).
- Bajo la sinopsis, una línea de **insignias**: texto pequeño con un borde fino de 1 px, sin relleno y con las esquinas redondeadas. De izquierda a derecha:
  - la calidad («1080p»);
  - el audio: bandera e idioma («🇲🇽 Latino»), con la bandera de `widgets/flags.rs`;
  - los subtítulos: icono de subtítulos y bandera, o «ES» sin marco propio (AD-225, AD-233), o «Sin subtítulos».
- Tras un separador fino va el enlace **«Otra versión ›»**.
- Debajo, el botón principal en marfil y «Descargar» como botón de cristal.

## HU-175: Ver en la ficha qué se va a reproducir (PC)

Cubre: RF-04.20. En Escritorio sustituye a la apertura del panel desde «Reproducir» (AD-90) y a la fila destacada de HU-147 y HU-161.

**Historia.** Como espectador en el PC, quiero saber qué voy a ver y darle a Reproducir sin elegir entre una lista.

**Criterios de aceptación.**

1. CA-175.1: Al abrir la ficha de una película, la búsqueda de fuentes empieza sola y no se abre ningún panel. Al salir de la ficha, la búsqueda se cancela.
2. CA-175.2: Mientras busca, cada insignia es un hueco gris del mismo tamaño que tendrá. El botón principal muestra solo un anillo que gira, centrado, sin texto ni recuento y sin cambiar de tamaño, con el nombre accesible «Cargando» (cambiado a petición de la usuaria el 2026-12-29: más minimalista). Pulsarlo no reproduce enseguida: deja la petición guardada, el texto se desvanece y en el centro del botón queda solo el anillo, sin que el botón cambie de tamaño, y la propuesta se reproduce en cuanto se revela. Abrir «Otra versión», «Descargar» u otro diálogo cancela la petición (cambiado a petición de la usuaria el 2026-12-29). «Descargar» se ve atenuado.
3. CA-175.3: Cuando han respondido todos los addons, o pasan 4 s desde que empezó la búsqueda y ya hay propuesta, las insignias de la propuesta aparecen de una vez. El botón pasa a «▶ Reproducir», o a «Continuar» si hay progreso. La fuente recordada puede aparecer antes, en cuanto se conoce. No hay insignia de canales (AD-235).
4. CA-175.4: Una vez visibles, las insignias y la fuente que reproduce el botón no cambian aunque lleguen más fuentes.
5. CA-175.5: «▶ Reproducir» reproduce la propuesta igual que si se eligiera hoy en el panel. Si es un torrent con el motor apagado, abre el aviso de consentimiento que ya existe. Solo su confirmación enciende el motor, y al aceptarlo se reproduce.
6. CA-175.6: Con ratón, el botón cambia de tono bajo el puntero y un clic reproduce. Con teclado, el foco inicial está en el botón (anillo marfil, AD-187) e Intro reproduce.
7. CA-175.7: En una serie, la ficha muestra las insignias del episodio que toca («Reproducir T1, E1» o «Continuar T1, E3») y el botón lo reproduce, con las mismas reglas.
8. CA-175.8: (Sustituido el 2026-12-30 por CA-184.3, AD-240.) Si el botón lleva más de 3 s pulsado, bajo la fila de botones aparece «Preparando la reproducción…» en texto secundario, con un fundido de 150 ms (sin fundido con «Reducir movimiento»). No mueve nada y desaparece al abrirse el reproductor (a petición de la usuaria, 2026-12-30).
9. CA-175.9: Abrir y cerrar «Descargar» o «Otra versión» no hace olvidar las fuentes que no respondieron: la ficha no pasa a ofrecer «▶ Reproducir» con una de ellas.
10. CA-175.10: Lo mismo si el panel se cierra antes de que termine la nueva prueba.
11. CA-175.11: Con el panel de «Descargar» abierto, la ficha detrás sigue diciendo que ninguna fuente está lista.
12. CA-175.12: Una fuente que respondió al repetir la prueba no se da por caída al cerrar el panel.
13. CA-175.13: Una fuente que no respondió, también al probarla desde un panel o antes de recargar la lista, no vuelve a proponerse hasta que responda.

**Estado.** en progreso: implementada; criterios en `blocked` o `pass` en `docs/04-calidad.md` (2026-12-29).

## HU-176: Elegir otra versión (PC)

Cubre: RF-04.21. Reutiliza el panel lateral de AD-90 como capa secundaria.

**Historia.** Como espectador al que no le sirve la propuesta, quiero ver las demás fuentes por idioma y elegir otra.

**Criterios de aceptación.**

1. CA-176.1: Junto a las insignias está «Otra versión ›». Un clic, o Intro con el foco encima, abre el panel lateral «Otra versión», con el título de la película debajo.
2. CA-176.2: El panel agrupa las fuentes por idioma del audio, con el nombre del grupo y su bandera. En cada fila van la calidad y los subtítulos. La propuesta lleva ✓. Están los filtros y el orden de hoy, con «Filtros y orden».
3. CA-176.3: Elegir una fila la reproduce, con las mismas reglas que CA-175.5. Esc, o «✕», cierra el panel y devuelve el foco a «Otra versión ›».
4. CA-176.4: Si se abre mientras se busca, el panel enseña lo que ya ha llegado y «Buscando en N addons más». Lo que llega después se añade al final del grupo que le toca, sin mover la fila enfocada.
5. CA-176.5: El tamaño, las semillas, la respuesta, el addon y el archivo de una fuente se ven al pasar el ratón sobre su fila o al enfocarla, en una línea secundaria, y no en la ficha.

**Estado.** en progreso: implementada; criterios en `blocked` o `pass` en `docs/04-calidad.md` (2026-12-29).

## HU-177: Saber qué pasa si no hay fuentes o algo falla (PC)

Cubre: RF-04.20.

**Historia.** Como espectador, quiero entender en la propia ficha por qué no puedo reproducir y qué puedo hacer.

**Criterios de aceptación.**

1. CA-177.1: Si la búsqueda termina sin fuentes, no hay insignias. En su lugar se lee «No hay fuentes» y «N addons respondieron. Ninguno tiene esta película.» («este episodio» en una serie). El botón principal pasa a «Reintentar» y aparece «Ir a Fuentes».
2. CA-177.2: Sin addons, sin conexión, sin clave de TMDB o con un título no reconocido, la ficha muestra en el mismo sitio los textos que hoy usa el panel (`messages.rs`), con su acción («Reintentar», «Ir a Fuentes» o «Ir a Catálogo»).
3. CA-177.3: Si los filtros guardados dejan la lista vacía pero hay fuentes, se lee «Ninguna fuente coincide con tus filtros» y el botón principal pasa a «Otra versión».
4. CA-177.4: Si la propuesta falla al reproducir, la ficha muestra «La fuente no respondió» y ofrece «Otra versión». No elige otra sola.

**Estado.** en progreso: implementada; criterios en `blocked` o `pass` en `docs/04-calidad.md` (2026-12-29).

## HU-178: La ficha que elige en televisión

Cubre: RF-04.20 y RF-04.21. Lleva HU-175 a HU-177 al modo «Televisión» y sustituye allí a la franja D3 (AD-227).

**Historia.** Como espectador en el sofá, quiero la misma ficha que en el PC, grande y manejable con el mando.

**Criterios de aceptación.**

1. CA-178.1: En modo «Televisión», la ficha cumple CA-175.1 a CA-177.4 con la escala de TV. Los títulos de 80 px o más, el texto de 26 px, ningún texto por debajo de 22 px y los botones de 64 px de alto, a 1920 × 1080 [inferido].
2. CA-178.2: Al abrirse, el foco del mando está en el botón principal y hay un solo elemento crema en la pantalla. Izquierda y derecha pasan por «Reproducir», «Descargar» y «Otra versión». Abajo baja a los episodios o a las relacionadas.
3. CA-178.3: «Otra versión» es un panel lateral derecho, de filas grandes. Arriba y abajo recorren las filas, aceptar reproduce y volver cierra el panel y devuelve el foco a «Otra versión».
4. CA-178.4: Las insignias llevan las banderas al tamaño de TV (de 24 a 28 px de ancho) y no se cortan.

**Estado.** en progreso: implementada; criterios en `blocked` o `pass` en `docs/04-calidad.md` (2026-12-29).

## HU-179: La ficha y «Otra versión» como en la maqueta

Cubre: RF-04.20 y RF-04.21. Disposición de AD-239. Las maquetas de referencia son `PC/pc-02b-bandera`, `PC/pc-06-otra-version`, `TV/tv-02b-bandera` y `TV/tv-06-otra-version`.

**Historia.** Como espectador, quiero una ficha limpia, con la imagen como protagonista, que se parezca a lo aprobado y siga siendo vttvBox.

**Criterios de aceptación.**

1. CA-179.1: En PC (1600 × 900) y en TV (1920 × 1080), la foto ocupa la cabecera y el bloque de texto queda anclado abajo a la izquierda, con su borde inferior en el último tercio de la ventana. El orden es: título, la línea «año · un género · duración», la sinopsis (como mucho dos líneas en PC y tres en TV), las insignias con «Otra versión ›» y la fila de botones.
2. CA-179.2: En la ficha no aparecen la línea «Dirección» ni la lista de géneros. «Volver» es una flecha de icono sin texto y «+» es un botón de icono después de «Descargar» (AD-239).
3. CA-179.3: Justo debajo de la cabecera va la fila «Relacionadas», con tarjetas horizontales. El «Reparto» va después.
4. CA-179.4: En PC, «Otra versión» se abre como una tarjeta centrada sobre la ficha atenuada, de unos 520 px de ancho y como mucho el 70 % del alto, con el título «Otra versión», el subtítulo «Título · N fuentes» y «✕». Dentro van solo los grupos por idioma, con cabecera de bandera y nombre, y sus filas con calidad, subtítulos y ✓ en la propuesta. Al pasar el ratón o con el foco, la fila muestra «Elegir» a la derecha y su línea de datos.
5. CA-179.5: En PC, «Filtros y orden» es un botón de icono en la cabecera de la tarjeta. Al abrirlo se ven los filtros, el orden, el número de fuentes y el estado de las pruebas, que no aparecen en la lista.
6. CA-179.6: En TV, «Otra versión» es un panel lateral derecho de la altura de la ventana, con las filas grandes de AD-238 y la misma cabecera que en PC.
7. CA-179.7: Se mantienen la barra de navegación de la app, las fotos de TMDB con su velo, Inter, los botones marfil y de cristal, las banderas y el anillo de foco.

**Estado.** pendiente (aprobada por adelantado: la usuaria pidió esta disposición el 2026-12-29).

## HU-194: La tabla de fuentes en PC y la prueba de conexión encendida

Cubre: RF-04.20 y RF-04.21. Pedida por la usuaria el 2026-12-31. Sustituye en PC a CA-176.2 (grupos por idioma), a CA-176.5 (línea de datos) y a esa parte de CA-179.4 (AD-255), y en CA-122.1 el valor de partida (AD-256).

**Historia.** Como espectador, quiero comparar las fuentes en una tabla, con sus datos en columnas, y que la conexión se pruebe sin tener que encenderlo.

**Criterios de aceptación.**

1. CA-194.1: En PC, «Otra versión» y «Descargar» muestran bajo los títulos «Calidad», «Audio», «Subtítulos», «Tamaño», «Tipo» o «Semillas», y «Respuesta» una fila por fuente. No hay cabeceras de idioma: el idioma va en «Audio». «Tipo» solo está con el motor apagado y sin ordenar por semillas. Lo que no se sabe lleva «—».
2. CA-194.2: La fila enfocada o bajo el puntero va en marfil con el icono de reproducir o de descargar. Un pie bajo la tabla dice el motivo, el addon y el archivo de esa fila o, sin ninguna, de la propuesta, sin cambiar el alto de las filas. La fuente de la ficha lleva ✓.
3. CA-194.3: Se conservan los grupos «No respondieron», «Sin indicar» y el de español sin precisar, «Filtros y orden», los botones de comprobar y de probar de nuevo, y el panel de Televisión no cambia.
4. CA-194.4: Sin nada guardado, «Probar conexión automáticamente» está encendido. Apagarlo se conserva al reabrir.

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-31).

## HU-195: La ficha solo enseña una fuente que respondió

Cubre: RF-04.20. Pedida y aprobada por la usuaria el 2026-12-31. Sustituye la parte de CA-175.3 (4 s), CA-175.5 (torrent con el motor apagado), CA-161.1 (qué se propone) y CA-75.1 en la ficha (AD-257).

**Historia.** Como espectador, quiero que la fuente de la ficha sea una que ya respondió y que se acerque a mi idioma, mis subtítulos y la calidad que mi equipo aprovecha.

**Criterios de aceptación.**

1. CA-195.1: La ficha nunca enseña las insignias ni reproduce una fuente que no ha respondido, tampoco la última usada ni un torrent sin probar.
2. CA-195.2: Entre las que respondieron van primero la última usada y, después, por idioma de audio, subtítulos del perfil, calidad y rapidez. Si ninguna lo cumple todo, sale la que más se acerca.
3. CA-195.3: Con gráfica dedicada la calidad preferida es 4K, 1080p y 720p; con gráfica integrada, 1080p, 4K y 720p.
4. CA-195.4: La que cumple todo se enseña al responder. Si no, se espera hasta 8 s y sale la mejor que haya respondido; si aún no hay ninguna, la primera que responda. Si después responde la última usada o una mejor en idioma, subtítulos, copia o calidad, la ficha cambia a esa, mientras no se haya reproducido ni elegido otra. La última usada solo se espera mientras falta algún addon o se está probando.
5. CA-195.5: Si no hay propuesta, hay torrents y el motor está apagado, la ficha dice «Activa el motor de torrents» con un botón que abre el consentimiento. Con el motor encendido y la prueba apagada, dice que están sin comprobar y lleva a Fuentes.
6. CA-195.6: En una película, la ficha no propone una fuente cuyo nombre solo trae años que difieren en más de 1 del suyo. Una grabada en cine (CAM, TS) va detrás de otra con el mismo idioma y subtítulos. La última usada se respeta en los dos casos.

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-31).
