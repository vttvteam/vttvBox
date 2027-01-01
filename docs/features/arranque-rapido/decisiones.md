> Estado: aprobado (la usuaria aprobó todas las historias el 2026-12-30)
> Última actualización: 2026-12-30
> Modo: new-feature

# Decisiones: arranque rápido

## AD-240: La ficha se despeja y se convierte en la pantalla de carga
Sustituida en parte por AD-261 (2026-12-31).

Date: 2026-12-30
Context: hoy hay dos esperas: la búsqueda en la ficha y la pantalla «Conectando» del reproductor (AD-104). La usuaria pidió una sola espera con feedback de la comprobación de fuentes.
Alternatives considered: A, ondas sobre la foto sin texto hasta los 5 s; B, un aviso arriba que cuenta lo que pasa; C, la ficha se despeja (en el archivo de ideas de carga de la carpeta de maquetas, que Git ignora).
Decision: C, elegida por la usuaria el 2026-12-30.
Consequences: sustituye a CA-175.8 y a la pantalla de carga del reproductor cuando se reproduce desde la ficha. Hay que revisar HU-63 y AD-104 en ese camino.
Implementación (Elena, 2026-12-30):
- El reproductor es otra vista de la misma ventana y pinta dentro la propia ficha despejada hasta el primer fotograma.
- La flecha ignora las activaciones durante los primeros 600 ms.
- A los 20 s sigue apareciendo «Elegir otra fuente», como antes.
- Desde la ficha ya no se ve «Descargando…».
- La columna se queda a 64 px, en lugar de los 88 de la maqueta, para que el título no salte.
- Sin ondas ni círculo exterior en el anillo: eran opcionales.
- El aviso de 3 s de CA-175.8 se quitó.
Status: active

## AD-241: Tras pulsar, gana la primera fuente válida del nivel preferido

Date: 2026-12-30
Context: el informe de velocidad mostró que la ficha puede retener hasta 4 s una fuente válida, y que un enlace directo pendiente aplaza la propuesta.
Alternatives considered: mantener la espera de 4 s; empezar con cualquiera y cambiar en caliente, desaconsejado porque corta el vídeo y contradice CA-175.4; aceptar la primera válida del nivel preferido solo cuando ya se pulsó.
Decision: la tercera. Sin pulsar no cambia nada.
Consequences: puede llegar tarde una fuente mejor, que queda en «Otra versión». Cambia CA-175.3 solo tras pulsar.
Implementación (Lucas, 2026-12-30):
- Si hay una última fuente usada que aún no ha llegado, las demás esperan como antes.
- Con idiomas elegidos a mano, cuenta el primero de la selección.
- Tres pruebas antiguas se adaptaron porque las fuentes buenas ya no esperan tras pulsar.
- Medición (HU-180): el registro solo deja pasar DEBUG en `vttvbox::timing`. Antes del clic, `ms_desde_clic` sale como `-`. La propuesta y la primera fuente válida se anotan una vez por ficha.
Status: active

## AD-242: La medición de conexión no bloquea la búsqueda

Date: 2026-12-30
Context: `prepare` mide la conexión con hasta 3 descargas de 1 MiB antes de lanzar los addons.
Alternatives considered: medir antes, como hoy; no medir; usar la última medición y medir en paralelo.
Decision: usar la última medición como provisional y medir en paralelo.
Consequences: el primer orden de las fuentes puede usar una medición vieja. Implementación (Marta, 2026-12-30): la medición va en un hilo aparte, y una medición fallida o sin póster ya no borra la anterior. La marca `muestra_de_conexion` de HU-180 ahora indica cuándo se toma la medición guardada, no cuánto se tarda en medir.
Status: active

## AD-243: Un enlace directo se da por bueno con su primer bloque

Date: 2026-12-30
Context: hoy se hace un GET inicial y otra lectura para las pistas, y la propuesta espera a las pistas aunque no cambien nada.
Alternatives considered: HEAD antes del GET, descartado porque no valida el cuerpo ni el HLS; un solo GET reutilizado.
Decision: un solo GET: los primeros bytes dicen si responde, y las pistas se leen con la misma conexión solo si deciden el idioma.
Consequences: se toca `infra-addons` o `infra-media`. Se mantienen el timeout, el límite y los filtros. Implementación (Marta, 2026-12-30):
- Hay un `StreamProvider::open` nuevo, que reutiliza la respuesta para leer las pistas.
- La fila responde antes de leerlas, pero si las pistas deciden el idioma, la propuesta las espera.
- Si la lectura se cancela a medias, el enlace se vuelve a probar.
- La lectura de pistas se corta a los 10 s desde que empieza. El hilo de la primera petición puede seguir vivo hasta sus 30 s.
Status: active

## AD-244: La carga desde la ficha muestra solo el título y la fase, con las salidas abajo

Date: 2026-12-30
Context: la usuaria pidió una carga más minimalista: sin año ni insignias, y un sitio mejor para «Esc para volver» y para «Elegir otra fuente».
Alternatives considered: conservar las insignias (AD-240); dejar las salidas bajo la fase; una fila de salidas abajo a la izquierda.
Decision: durante la carga solo quedan la foto, la flecha, el título y el anillo con la fase. A los 10 s aparece abajo a la izquierda la tecla dibujada «Esc» con «Volver» (la flecha en TV, porque no hay icono del botón Volver del mando), y a los 20 s, en la misma fila, «Elegir otra fuente» como botón de cristal. Lo implementó Pablo el 2026-12-30.
Consequences: cambian CA-184.1 y CA-184.3. Lo que se desvanece deja de recibir el foco desde el primer instante (`input::seal`). Además se corrigieron los hallazgos de la revisión: un enlace no se queda sin idioma, se mide la conexión de una en una, se borró `check_languages` y `reveal()` ya no calcula de más.
Status: active

## AD-249: Las mediciones apuntan a la apertura, no a la búsqueda

Date: 2026-12-30
Context: el plan dejaba las mejoras 4 a 7 del informe de velocidad a lo que dijeran las mediciones de HU-180.
Alternatives considered: hacer todas; ninguna; solo la que ataque el cuello de botella medido.
Decision: en 6 arranques en frío con addons reales, la propuesta llega en una mediana de 178 ms (p95 1,8 s), pero de clic a primer fotograma pasan 5,9 s de mediana (p95 8,7 s), y casi todo ese tiempo es la apertura (de `clic` a `apertura`), con un torrent. Solo se justifica la mejora 6: reutilizar los metadatos del torrent ya probado y pedir antes las primeras piezas. La 4 (competir dentro de los cinco puestos), la 5 (reutilizar consultas) y la 7 (recordar fallos) atacan una búsqueda que ya es rápida, así que se descartan por ahora.
Consequences: la mejora 6 necesita su propia historia (HU-192) y toca `infra-streaming`. Implementación (Marta, 2026-12-30): caché en memoria por cada encendido del motor, con clave hash más trackers; tope de 64 entradas, 64 MiB en total y 8 MiB por entrada (`shortcut:`); una prueba comprueba que la primera pieza pedida es la del inicio. Corrige los 4 hallazgos de la revisión de 7b818c3. Las demás se pueden reabrir si cambian las mediciones.
Status: active
