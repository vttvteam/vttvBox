> Estado: aprobado (por el usuario el 2026-12-29)
> Última actualización: 2026-12-29
> Modo: new-feature

# Historias: acierto de idioma

Medir el acierto con una muestra se propuso y se retiró el 2026-12-29 antes de hacerse: el usuario no lo necesita.

## HU-163: No perder la variante del español

Cubre: RF-04.14. Cambia CA-65.5 y CA-62.4 solo para el español sin precisar del audio.

**Historia.** Como espectador, quiero que una fuente que dice «Latino» lo siga diciendo después de comprobarla, para no perder un dato que ya tenía.

**Criterios de aceptación.**

1. CA-163.1: Si el texto dice «Latino» y la única pista de español no precisa variante, la fila dice latino. Lo mismo con «Castellano».
2. CA-163.2: Si la pista precisa la variante, manda la pista, aunque el texto diga la otra.
3. CA-163.3: Si las pistas no traen español, la fila no lo dice, aunque el texto lo diga.
4. CA-163.4: Si el texto solo dice «Español» y la pista tampoco precisa, la fila dice «Español», con la bandera partida de AD-214.
5. CA-163.5: Los demás idiomas de las pistas se conservan: «Latino» con pistas de español e inglés muestra latino e inglés.
6. CA-163.6: La etiqueta, el filtro y las cuentas de idiomas dan el mismo idioma para la misma fuente.
7. CA-163.7: Lo comprobado antes de actualizar sigue sirviendo sin volver a comprobarlo.
8. CA-163.8: Si dos addons ofrecen el mismo torrent, uno con «Español» y otro con «Latino», la fila dice latino.

**Estado.** implementada (2026-12-29); pendiente de los criterios `blocked` de `docs/04-calidad.md`.

## HU-164: Leer mejor el texto y el nombre del archivo

Cubre: RF-04.14.

**Historia.** Como espectador, quiero que se reconozca el idioma escrito de cualquier forma habitual, para que menos fuentes queden sin idioma.

**Criterios de aceptación.**

1. CA-164.1: `LATAM`, `Latinoamérica` y `Latinoamericano` en el texto de una fuente se leen como latino.
2. CA-164.2: Las banderas de los países americanos donde se habla español se leen como latino, igual que hoy la de México.
3. CA-164.3: Un código con cualquiera de esos países, como `es-VE`, se lee como latino.
4. CA-164.4: Una fuente cuyo texto no dice el idioma muestra el que diga el nombre de archivo declarado por el addon.
5. CA-164.5: En el nombre del archivo solo cuenta lo que va detrás del año, del episodio o de la resolución. `The.Spanish.Lighthouse.mkv` no dice ningún idioma.
6. CA-164.6: Los subtítulos nombrados en el archivo no cuentan como audio.

**Estado.** implementada (2026-12-29); pendiente de los criterios `blocked` de `docs/04-calidad.md`.

## HU-165: Comprobar el idioma de los enlaces directos

Cubre: RF-04.15.

**Historia.** Como espectador, quiero que los enlaces directos digan su idioma real, como los torrents.

**Criterios de aceptación.**

1. CA-165.1: Un enlace directo a un MKV o MP4 que no dice su idioma, o que dice «multi audio» o «Español», muestra el de sus pistas tras comprobarse.
2. CA-165.2: Una lista HLS que declara sus audios muestra esos idiomas.
3. CA-165.3: Leer las pistas descarga como máximo 4 MiB por enlace y termina en 10 segundos como máximo.
4. CA-165.4: Si el servidor no admite leer por partes o el archivo no se entiende, la fuente conserva lo que dice su texto y no se marca como caída.
5. CA-165.5: Solo se leen los enlaces que ya se comprueban hoy (CA-152.1), y ninguno con «Idioma de audio y subtítulos» apagado.
6. CA-165.6: Cerrar el panel cancela las lecturas pendientes.
7. CA-165.7: Ni los registros ni los datos guardados contienen la dirección del enlace.

**Estado.** implementada (2026-12-29); pendiente de los criterios `blocked` de `docs/04-calidad.md`.

## HU-166: Comprobar más torrents sin saturar la conexión

Cubre: RF-04.15. Cambia CA-65.1.

**Historia.** Como espectador, quiero que se averigüe el idioma de más fuentes sin pulsar nada en cada una.

**Criterios de aceptación.**

1. CA-166.1: Se comprueban solos hasta 20 torrents por lista, de 5 en 5 y empezando por los de más semillas.
2. CA-166.2: Entran los que no dicen su idioma, los «multi audio» y los que solo dicen «Español». Los de 0 semillas no.
3. CA-166.3: Nunca hay más de 5 comprobaciones y pruebas a la vez.
4. CA-166.4: Un torrent ya comprobado no se repite ni gasta uno de los 20.
5. CA-166.5: Con el motor o la comprobación automática apagados no se comprueba ninguno.
6. CA-166.6: Reproducir o cerrar el panel cancela las tandas pendientes, y un resultado no mueve las filas bajo la persona.
7. CA-166.7: El ajuste dice que se comprueban hasta 20 torrents, y el aviso del motor, que se conecta a fuentes que no se reproducen.

**Estado.** implementada (2026-12-29); pendiente de los criterios `blocked` de `docs/04-calidad.md`.
