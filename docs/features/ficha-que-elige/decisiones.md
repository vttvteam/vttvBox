> Estado: en revisión (AD-234 a AD-236 los propone la orquestadora y esperan la aprobación de la usuaria)
> Última actualización: 2026-12-29
> Modo: new-feature

# Decisiones: ficha que elige

## AD-234: La búsqueda empieza al abrir la ficha

Date: 2026-12-29
Context: hoy la búsqueda, la propuesta y las pruebas de fuentes solo existen con el panel abierto (`sources_open`), y cerrarlo las cancela. La ficha de AD-231 necesita la propuesta sin abrir nada (CA-175.1).
Alternatives considered: buscar al pulsar «Reproducir», lo que obliga a esperar después del clic; buscar al abrir la ficha.
Decision: buscar al abrir la ficha y cancelar al salir de ella. «Buscando» se separa de «panel abierto»: el panel solo decide si se ve la lista.
Consequences: cada ficha abierta pregunta a los addons, aunque la persona no reproduzca. Las pruebas automáticas de fuentes (AD-221) corren igual que con el panel abierto, así que la red se usa más. Las pruebas que abren el panel con `sources::TRIGGER` cambian.
Implementación de HU-175, parte A (Lucas, 2026-12-29):
- `revealed` guarda una copia de la fuente revelada y de sus insignias, no su fila, y se borra al volver a buscar.
- Si la búsqueda acaba sin propuesta, el botón abre el panel. Es provisional hasta HU-177.
- Al salir del reproductor se vuelve a la ficha, no al panel. Si la propuesta falla al reproducir, se abre el panel con el aviso, también de forma provisional hasta CA-177.4.
- Abrir una película relacionada cancela la búsqueda, y al volver se retoma.
- «Otra versión ›» se ve también mientras se busca. El botón principal usa la clave de foco `movie/start`, y «Otra versión» conserva `sources::TRIGGER`.
Implementación de HU-175, parte B (Marta, 2026-12-29):
- `SeriesView` mantiene oculto el `MovieView` del episodio que toca y lo pone en pantalla al pulsar «Reproducir» u «Otra versión».
- El botón dice «Reproducir T1, E1» o «Continuar T1, E3».
- Rechazar el motor de torrents devuelve a la ficha de la serie.
Status: active (pendiente de aprobación)

## AD-235: No hay insignia de canales

Date: 2026-12-29
Context: las maquetas mostraban «5.1», pero no hay ningún dato de canales de audio en `ReadSource` ni en `Source`. La feature reutiliza el backend.
Alternatives considered: leer los canales de las pistas del archivo; inventarlos a partir del nombre del archivo; no mostrarlos.
Decision: no mostrar la insignia de canales.
Consequences: la línea queda con calidad, audio y subtítulos. Si en el futuro hay ese dato, se puede añadir sin cambiar el resto.
Status: active (pendiente de aprobación)

## AD-236: La ficha conoce el modo de pantalla

Date: 2026-12-29
Context: `MovieView` no recibe el modo de pantalla: solo nota el tamaño base del texto. La ficha de TV (HU-178) cambia el foco, los paneles y las medidas.
Alternatives considered: deducirlo del tamaño base del texto; pasarlo desde `CatalogView`.
Decision: pasar el modo desde `CatalogView` al crear la ficha y al cambiarlo.
Implementación de HU-178 (Lucía, 2026-12-29):
- En TV el panel crece 1,475 veces (unos 700 px de ancho).
- Los botones miden 64 px, las insignias y el texto menor 22 px, el resto 26 px, y el título se queda en 80 px.
- En TV, «Descargar» va antes que «+».
- `Spot::toward` admite varias direcciones.
- Quedan por debajo de 22 px, fuera de esta historia: las tarjetas de episodios y relacionadas, el aviso «Agregar a», «ES» del audio sin variante y el panel de temporadas.
Consequences: solo se toca `ui-gpui`, donde vive la composición, y se respeta la dirección de capas.
Status: active (pendiente de aprobación)

## AD-237: «Otra versión» es una lista agrupada por idioma, sin tabla

Date: 2026-12-29
Context: HU-176 convierte el panel «Elegir fuente» en una capa secundaria.
Alternatives considered: conservar la tabla de cinco columnas; una lista agrupada por idioma con una línea de datos para la fila señalada.
Decision: lista agrupada por idioma con cabecera de bandera. Cada fila lleva calidad y subtítulos, y ✓ en la fuente revelada en la ficha. Implementado por Pablo (2026-12-29):
- La línea de datos (tamaño, semillas, respuesta, addon, archivo y «Torrent») va dentro del alto de la fila, porque si la fila crecía las demás saltaban y un clic caía en otra acción.
- El «+1» del audio múltiple ya no se ve.
- «Al final del grupo» (CA-176.4) solo vale con el panel abierto mientras se busca. En el resto rige el orden de CA-45.1. **Contradicción registrada:** CA-176.4 frente a CA-45.1.
- Textos nuevos de Pablo: «Ninguna fuente está lista» y «Elige otra en «Otra versión».». «Ir a Catálogo» con un título no reconocido sale de la ficha.
- Dos textos de Configuración que nombraban «Elegir fuente» se actualizaron.
Arreglos de la revisión (Pablo, 2026-12-29):
- La propuesta guardada caduca como `upcoming::URL_LIFE` y se vuelve a buscar.
- Lo que llega tarde con el panel abierto se añade al final de su grupo.
- El foco inicial cae en la fila del ✓.
- Sin calidad conocida se ve «—», y sin datos de subtítulos, «Sin comprobar».
- `Found` guarda las dos últimas tablas, para no rehacerlas en cada fotograma.
- Sin reproductor, la ficha dice «No se puede reproducir», con «Reintentar».
- Pendiente: si ya se ve un fallo, una propuesta caducada no se vuelve a buscar sola. Y la fuente destacada todavía puede subir dentro de su grupo aunque llegue tarde.
Consequences: sustituye la presentación de AD-90 (tabla y fuente destacada). Al resolverse un idioma, una fila puede cambiar de grupo.
Status: active (pendiente de aprobación)

## AD-238: Pulido del corte 1 (calidad sin indicar, «Comprobando…» y nombres de idioma)

Date: 2026-12-29
Context: la pasada de pulido con `better-interface` (Sara) y la revisión de TV (Diego) dejaron hallazgos de interfaz. Algunos cambian criterios anteriores.
Alternatives considered: ocultar la calidad cuando no se conoce o mostrarla como desconocida; conservar los huecos de carga por columna o pasar a texto.
Decision: la orquestadora eligió, y Pablo lo implementó el 2026-12-29:
- La ficha muestra «Calidad sin indicar», en texto secundario, cuando la calidad no se conoce.
- Mientras se comprueban los subtítulos, la fila dice «Comprobando…».
- Desaparece el bloque de la columna «Respuesta», que ya no existe. **Cambia CA-158.8** en esa parte.
- «España» pasa a llamarse «Castellano» también en los filtros.
- En TV, las filas son de unos 96 px, con la calidad grande, y la línea de datos solo aparece en la fila enfocada.
- Fundido de 150 ms al revelar las insignias, sin él con «Reducir movimiento».
- En TV, la flecha izquierda desde «+» vuelve a la fila de botones.
Consequences: la línea de datos de TV ocupa una sola línea y puede cortarse.
Status: active (pendiente de aprobación)

## AD-239: La ficha y «Otra versión» siguen la maqueta, con la identidad de la app

Date: 2026-12-29
Context: la primera implementación añadió insignias a la ficha de siempre y conservó el panel lateral con su cabecera técnica. Al verla, la usuaria dijo que no se parece a las maquetas (2026-12-29) y pidió que sea «como los mockups, pero utilizando ya cosas de nuestra identidad».
Alternatives considered: conservar la disposición actual y añadir insignias (lo implementado); copiar la maqueta entera, con su barra de navegación de texto y sus fondos de CSS; disposición de la maqueta con la identidad de la app.
Decision: disposición de la maqueta con la identidad de la app.
- **De la maqueta:**
  - la cabecera alta con el contenido anclado abajo;
  - el orden título, datos, sinopsis, insignias, botones;
  - «Relacionadas» justo debajo y el «Reparto» después;
  - en PC, «Otra versión» como tarjeta flotante centrada y compacta; en TV, como panel lateral grande;
  - sin cabecera técnica a la vista.
- **De la app:**
  - la barra de navegación con iconos;
  - las fotos de TMDB con su velo (AD-70);
  - Inter y el tema (`theme.rs`);
  - los botones marfil y de cristal;
  - las banderas (AD-233) y el anillo de foco (AD-187).
- **Excepciones registradas, por no perder funciones:**
  - «+» (Agregar a) se queda como botón de icono después de «Descargar»;
  - «Volver» se queda como flecha de icono discreta.
  - La usuaria puede pedir quitarlos.
- La línea «Dirección» y los géneros largos salen de la ficha: se deja un solo género, como en la maqueta.
Implementación (Elena y Tomás, 2026-12-29):
- `domain::TitleDetails` gana `recommendation_backdrops`, la imagen apaisada de cada recomendado. El adaptador de TMDB la rellena con la URL validada, y su prueba de contrato lo comprueba. Es el único dato nuevo de la feature.
- La sinopsis se recorta a dos líneas sin «Leer más» (ficha más fiel a pc-02b, 2026-12-29). El texto completo sale en la ayuda al pasar el ratón y en el nombre accesible. Pendiente: con teclado o mando no se puede leer entera en PC. En TV sigue «Leer más».
- En las series, las pestañas pasan a «Episodios · Relacionadas · Reparto», y «Más como esta» pasa a llamarse «Relacionadas». **Contradicción registrada** con el texto de HU-16, HU-20 y HU-47.
Consequences: sustituye la disposición de cabecera de AD-70 y AD-71 en la ficha, y la presentación de AD-237 en PC. Los contadores, los filtros y el estado de las pruebas solo se ven al abrir «Filtros y orden».
Status: active

## AD-248: Arreglos de las críticas de usuarios (2026-12-30)

Date: 2026-12-30
Context: tres críticas de diseño hechas con modelos (usuaria común en PC, usuario común en TV y usuario técnico; capturas en el scratchpad de la sesión) señalaron incoherencias y solapes.
Alternatives considered: aplicar todo; aplicar solo lo que no contradice decisiones de la usuaria (AD-244, CA-175.2, la barra con iconos y la línea técnica en la fila enfocada).
Decision: lo segundo. Elena lo implementó el 2026-12-30:
- en las filas sin calidad conocida, «Sin indicar»;
- en filtros, nada se solapa (opciones de 40 px y tarjeta de hasta el 83 % del alto) y el contador dice «Comprobadas: N de M»;
- en TV, el subtítulo del panel ocupa dos líneas, y la línea de datos de la fila enfocada también;
- en TV, el destino activo de la barra va sin marfil mientras el foco no está en ella;
- los huecos de las insignias llevan un borde tenue.
Revisión del commit d7a951a, aplicada por Nico y Pablo: el foco nunca queda fuera del área visible; un solo marfil en la barra de TV (el destino activo solo va en marfil con el foco encima); el pie dice «Respondieron: N de M», que cuenta respuestas útiles (AD-211). Cambia CA-158.9.
Consequences: en TV, con orden por semillas o tamaño, las opciones de filtros no caben y se desplazan con el borde difuminado. Riesgo: en TV, con la ventana mínima de 960×600, las opciones quedan muy justas; hay que observarlo. Cambia en TV el aspecto del destino activo de AD-63 y el lugar del contador (CA-158.9); la usuaria aceptó los dos cambios el 2026-12-30.
Status: active

## AD-254: Recordar las fuentes que no respondieron hasta que respondan
Date: 2026-12-31
Context: abrir, cerrar o recargar la lista de fuentes olvidaba las que no habían respondido, y la ficha las devolvía aparte. De ahí salieron los fallos de CA-175.9 a CA-175.12.
Options:
- A) Un estado de fuentes para la ficha y otro para cada panel. Duplica las pruebas en curso y obliga a juntar los dos al cerrar.
- B) Que las comprobaciones guarden las caídas y solo salga de ahí la que responda.
Decision: B.
Consequences:
- Una fuente que no respondió sigue en ese grupo mientras se prueba otra vez, también en los paneles y tras «Reintentar».
- Lo que falla al probar en «Descargar» cuenta también para la ficha.
- Se olvidan al salir de la ficha.
Status: active

## AD-255: Volver a la tabla de fuentes en PC
Date: 2026-12-31
Context: la usuaria no aceptó las maquetas nuevas del panel, vio la tabla anterior en la aplicación y pidió recuperarla, conservando lo demás.
Options:
- A) Volver al panel anterior entero. Pierde la elección automática, la memoria de fuentes caídas y la tarjeta.
- B) Recuperar solo la tabla dentro de la tarjeta actual.
- C) Dejar los grupos por idioma de AD-239.
Decision: B.
Consequences:
- En PC, el idioma de cada fuente va en la columna «Audio»; las cabeceras de idioma quedan solo en Televisión, que no cambia porque la tabla no cabe en sus 24 rem.
- La línea de datos ya no repite tamaño, semillas, respuesta ni «Torrent».
- La fila baja de 3 a 2,75 rem para que, con los títulos de columna, sigan cabiendo cuatro fuentes a 1280 × 720.
- La marca ✓ y el icono de reproducir comparten hueco: en la fuente de la ficha se ve el ✓.
Status: active

## AD-256: Probar la conexión de partida
Date: 2026-12-31
Context: AD-164 dejó la prueba apagada porque el servidor de cada enlace ve la dirección del equipo. La usuaria pidió que esté activa desde el principio. «Comprobar el idioma de las fuentes» ya lo estaba.
Options:
- A) Seguir apagada hasta que se encienda.
- B) Encendida hasta que se apague.
Decision: B. Sustituye en AD-164 el valor de partida.
Consequences:
- Al abrir una ficha, la aplicación conecta con las fuentes aunque no se elijan. El texto del interruptor ya lo dice.
- Los torrents siguen sin probarse mientras el motor está apagado, y el motor sigue apagado de partida (AD-34).
- Quien nunca tocó el interruptor pasa a tenerlo encendido; quien lo apagó lo conserva apagado.
Status: active

## AD-257: Proponer solo lo que ya respondió
Date: 2026-12-31
Context: la ficha proponía la última fuente usada o un torrent sin probar, aunque no hubieran respondido, y no miraba subtítulos ni calidad.
Options:
- A) Exigir además idioma, subtítulos y calidad. Muchas fuentes no dicen sus subtítulos y la ficha quedaría vacía.
- B) Exigir solo que respondiera y ordenar por lo demás.
Decision: B. Orden: última usada, idioma, subtítulos, calidad y rapidez. Se espera 8 s a la que cumpla todo.
Consequences:
- Con el motor apagado los torrents no se pueden probar: ya no se proponen y la ficha pide activarlo. El motor sigue apagado de partida (AD-34).
- La ficha puede tardar más en ofrecer «Reproducir».
- Si en los filtros se elige un orden, entre las que respondieron manda ese orden.
- «Responder» es entregar los primeros datos, no garantiza toda la película.
Status: active

## AD-258: La calidad preferida según la gráfica
Date: 2026-12-31
Context: la usuaria pidió preferir 4K o 1080p según el equipo tenga gráfica dedicada o integrada.
Options:
- A) Un ajuste más en Configuración.
- B) Preguntar a Windows la memoria de vídeo propia de cada tarjeta.
- C) Usar el nombre de la tarjeta con que dibuja la interfaz, que en un portátil con dos puede ser la integrada.
Decision: B, con `D3DKMTEnumAdapters2`. Dedicada es una tarjeta con 1,8 GiB propios o más.
Consequences:
- Una integrada a la que la BIOS reserve 2 GiB cuenta como dedicada, y una dedicada de 1 GiB como integrada.
- Fuera de Windows se prefiere 1080p.
Status: active

## AD-259: Descartar por el nombre la de otra película y dejar al final la grabada en cine
Date: 2026-12-31
Context: en una prueba con los addons de la usuaria, la ficha de una película de 1968 propuso un archivo de 2026 grabado en cine.
Options:
- A) Confiar en lo que entrega el addon.
- B) Dejar las dos al final: si no responde otra, se propondría otra película.
- C) No proponer la de otro año y dejar al final la grabada en cine.
Decision: C, solo en la propuesta de la ficha. La usuaria pidió después que el idioma mande sobre la copia (2026-12-31): la grabada en cine va detrás solo entre fuentes del mismo idioma y subtítulos. Se lee el nombre del archivo, la descripción y el nombre del stream, sin las palabras del título ni las líneas de semillas y tamaño.
Consequences:
- Una fuente bien etiquetada con un año equivocado no se propone; sigue en «Otra versión».
- Un nombre sin año ni marca de cine pasa aunque sea otra película.
- En series no se mira el año; la marca de cine sí.
Status: active

## AD-260: La propuesta mejora si responde una mejor
Date: 2026-12-31
Context: con un título real, una fuente en latino respondió después de que la ficha fijara otra sin idioma, y la ficha no cambió. La usuaria pidió que no se quede con la primera.
Options:
- A) No cambiar nunca (lo aprobado en AD-257).
- B) Esperar a que terminen todas las pruebas antes de enseñar.
- C) Enseñar como ahora y cambiar si llega una mejor.
Decision: C. Sustituye «no cambia» de AD-257. Por rapidez no cambia. Deja de cambiar al reproducir o elegir otra.
Consequences:
- Las insignias pueden cambiar a la vista, y quien pulse justo entonces reproduce la nueva.
Status: active

## AD-261: Una sola pantalla de apertura
Date: 2026-12-31
Context: al pulsar «Reproducir» se esperaba sobre la ficha y al elegir en «Otra versión» en la pantalla del reproductor. La usuaria pidió la segunda para todo.
Options:
- A) Mantener las dos (AD-240).
- B) La pantalla del reproductor siempre que haya fuente elegida.
Decision: B. Sustituye AD-240 desde que hay fuente elegida.
Consequences:
- Al pulsar antes de que haya propuesta, la ficha sigue diciendo «Buscando fuentes…» y después pasa a la pantalla del reproductor.
- Un fallo antes del primer fotograma sigue volviendo a la ficha (CA-184.5).
Status: active

## AD-262: Los datos de la fuente van al pie de la tabla
Date: 2027-01-01
Context: la línea con el addon y el archivo iba dentro de la fila señalada y la cargaba. La usuaria pidió ponerla en otro lado, sin decir dónde.
Options:
- A) Un pie fijo bajo la tabla.
- B) Bajo el título de la tarjeta.
- C) Un globo al pasar el puntero, que con mando o teclado tapa filas.
Decision: A. Solo en Escritorio; Televisión no cambia.
Consequences:
- El pie mide 1,25 rem y va pegado a la tabla, sin el hueco entre partes de la tarjeta.
- Para que sigan cabiendo las filas de CA-161.8 y CA-147.6, las filas de la tabla de Escritorio bajan de 2,75 rem (44 px) a 2,5 rem (40 px). Sin ese cambio, a 1280 × 720 cabían 5 filas en lugar de 6, y con idioma 3 en lugar de 4.
Status: active
