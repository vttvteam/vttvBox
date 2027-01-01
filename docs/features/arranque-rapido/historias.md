> Estado: aprobado (la usuaria aprobó todas las historias el 2026-12-30)
> Última actualización: 2026-12-30
> Modo: new-feature

# Historias: arranque rápido

Las maquetas aprobadas no se versionan (AD-156). Son las de la dirección C, en la carpeta de maquetas de elegir-fuente, en `carga/PC/` y `carga/TV/` (`c01` a `c06` y `c04b`), que Git ignora. Las pruebas usan addons falsos y el reloj simulado.

## HU-180: Medir cuánto tarda cada paso

Cubre: RF-04.23.

**Historia.** Como responsable del proyecto, quiero saber dónde se va el tiempo para acelerar con datos y no a ciegas.

**Criterios de aceptación.**

1. CA-180.1: Con `tracing`, en nivel `debug`, cada intento de reproducir deja una línea por paso con los milisegundos transcurridos desde que se abrió la ficha y desde el clic. Los pasos son: muestra de conexión, identificador de IMDb, primera respuesta de addon, la última si la búsqueda llega a terminar (al reproducir antes se corta), primera fuente válida, propuesta, clic, apertura (`FileLoaded`) y primer fotograma.
2. CA-180.2: Ninguna de esas líneas contiene URL, hashes, títulos ni datos del perfil. Lo comprueba una prueba.
3. CA-180.3: Hay una forma documentada de sacar la mediana y el percentil 95 de clic a primer fotograma y de ficha a propuesta a partir del registro.

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-30).

## HU-181: Reproducir en cuanto responde una buena

Cubre: RF-04.22. Cambia CA-175.3 solo después de pulsar (AD-241).

**Historia.** Como espectador que ya pulsó «Reproducir», quiero que empiece en cuanto haya una fuente buena, sin esperar a las demás.

**Criterios de aceptación.**

1. CA-181.1: Si se ha pulsado y responde una fuente válida del primer nivel preferido (la recordada si la hay; si no, la del primer idioma del perfil y los filtros guardados), se reproduce sin esperar a que pasen los 4 s ni a los demás addons.
2. CA-181.2: Si solo hay fuentes de niveles peores, se mantiene la regla actual: todos los addons o 4 s.
3. CA-181.3: Al decidir, la fuente y las insignias quedan fijas (CA-175.4). Las fuentes que llegan después no cambian la reproducción y se ven en «Otra versión».
4. CA-181.4: Sin pulsar, la ficha sigue igual que hoy (CA-175.3).

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-30).

## HU-182: No esperar a medir la conexión

Cubre: RF-04.22.

**Historia.** Como espectador, quiero que se pregunte a los addons enseguida, sin esperar a una prueba de velocidad.

**Criterios de aceptación.**

1. CA-182.1: Las preguntas a los addons y la resolución de IMDb empiezan sin esperar a la medición de conexión. Se usa la última medición guardada como provisional y la nueva se hace en paralelo.
2. CA-182.2: Si nunca se ha medido, se usa el valor por defecto que ya existe y la medición corre en paralelo.

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-30).

## HU-183: No repetir el primer bloque de un enlace

Cubre: RF-04.22.

**Historia.** Como espectador, quiero que comprobar un enlace directo no cueste más de una petición.

**Criterios de aceptación.**

1. CA-183.1: Un enlace directo queda «responde» con los primeros bytes de su primera petición. Esa misma conexión se reutiliza para leer las pistas solo si hacen falta para decidir el idioma.
2. CA-183.2: Si las pistas no cambian la elección (el idioma ya se sabe por el texto o el nombre del archivo), no se espera a leerlas para proponer.
3. CA-183.3: Se mantienen el timeout, el límite de tamaño y los filtros de contenido de hoy.

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-30).

## HU-184: Una sola espera que cuenta lo que pasa (dirección C)

Cubre: RF-04.22. Sustituye a CA-175.8 y a la pantalla «Conectando» del reproductor (HU-63, AD-104) al reproducir desde la ficha (AD-240).

**Historia.** Como espectador, quiero ver que la app está eligiendo y abriendo la mejor fuente sin que la espera se sienta larga.

**Criterios de aceptación.**

1. CA-184.1: Al pulsar «Reproducir», en 150 ms se desvanecen la navegación, la sinopsis, «Relacionadas», el año, las insignias y las demás acciones. Quedan solo la foto, la flecha, el título y, en el sitio del botón, un anillo con «Buscando fuentes…» (más minimalista a petición de la usuaria, 2026-12-30).
2. CA-184.2: Mientras se prueban fuentes, el texto dice «Comprobando fuentes…». Si ya hay una elegida, se pasa directamente a la fase siguiente, sin mostrar las anteriores.
3. CA-184.3: Al elegir, el texto pasa a «Conectando», sin insignias. A los 5 s sin elegir, debajo se lee «Ya respondió 1 fuente» o «Ya respondieron N fuentes». A los 10 s aparece abajo a la izquierda, alineada con el título, una fila con una tecla dibujada «Esc» y «Volver» en texto secundario (en TV, el icono del botón Volver del mando y «Volver»). A los 20 s, en la misma fila y a su derecha, aparece «Elegir otra fuente» como botón de cristal.
4. CA-184.4: Con la fuente elegida se ve al instante, sin desvanecer antes la ficha, la pantalla de apertura del reproductor (HU-63), la misma que al elegir en «Otra versión», hasta el primer fotograma (AD-261, pedido el 2026-12-31). La espera en la ficha queda solo para mientras se busca.
5. CA-184.5: Esc, la flecha o Volver cancelan y devuelven la ficha en 120 ms, con el foco en «Reproducir». Si falla, vuelve la ficha con «La fuente no respondió» y el foco en «Otra versión».
6. CA-184.6: Nunca se muestra «N de M», un porcentaje ni segundos estimados. Con «Reducir movimiento» no hay fundidos ni ondas.
7. CA-184.7: En TV, con las medidas de `tv-c01` a `tv-c06`: título de 80 px o más y ningún texto por debajo de 22 px.

**Estado.** en progreso: implementada; criterios en `docs/04-calidad.md` (2026-12-30).

## HU-192: Abrir antes un torrent ya probado

Cubre: RF-04.22. Mejora 6 del informe de velocidad, justificada por la medición (AD-249).

**Historia.** Como espectador, quiero que, al pulsar, un torrent que ya se comprobó empiece antes.

**Criterios de aceptación.**

1. CA-192.1: Si la fuente que se reproduce es un torrent que la prueba de fuentes ya resolvió (metadatos obtenidos), la reproducción reutiliza esos metadatos en lugar de resolverlos otra vez.
2. CA-192.2: Al abrir, se piden primero las piezas del principio del archivo elegido.
3. CA-192.3: Medido con HU-180 en las mismas condiciones, la mediana de clic a primer fotograma con un torrent ya probado baja respecto a la de AD-249.
4. CA-192.4: Se mantienen el consentimiento, el límite de disco (RNF-15) y la regla de no abrir puertos de escucha (RNF-05).

**Estado.** en progreso: implementada (Marta, 2026-12-30, commit 7b818c3); criterios en `docs/04-calidad.md`.
