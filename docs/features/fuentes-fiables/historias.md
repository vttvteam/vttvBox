> Estado: pendiente de revisión (el usuario aprobó las soluciones el 2026-12-28; no ha revisado el texto de los criterios)
> Última actualización: 2026-12-28
> Modo: new-feature

# Historias: fuentes fiables

## HU-152: No ofrecer un enlace directo que no es un video

Cubre: RF-04.8. Sustituye CA-122.9 para los enlaces directos.

**Historia.** Como espectador, quiero que la fuente que me ofrecen sea un video, para que «Reproducir» funcione.

**Criterios de aceptación.**

1. CA-152.1: Con todos los addons respondidos se comprueban solos los primeros 20 enlaces directos de la lista, también con «Probar conexión automáticamente» apagado. Los torrents siguen como en HU-122.
2. CA-152.2: Si se comprueban los enlaces directos, la tarjeta no lleva uno sin respuesta ni uno que falló, salvo la fuente recordada.
3. CA-152.3: Una respuesta que es una página, un texto, un JSON, un comprimido o un ejecutable cuenta como que no respondió. Una lista HLS sigue valiendo.
4. CA-152.4: Un archivo que pesa menos de la décima parte de lo que anuncia la fuente cuenta como que no respondió.
5. CA-152.5: El texto de «Probar conexión automáticamente» dice que los enlaces directos se comprueban siempre.

**Estado.** en curso.

## HU-153: Ver el audio, la calidad y el archivo correctos

Cubre: RF-04.9.

**Historia.** Como espectador, quiero que cada fila diga su audio, su calidad y su archivo, para distinguirlas.

**Criterios de aceptación.**

1. CA-153.1: Los idiomas tras `💬` son de audio, salvo que el texto de la fuente marque el audio aparte (`🔊`, `🎧`, `🗣`); entonces son subtítulos.
2. CA-153.2: Si el texto no dice la resolución y el nombre de archivo que declara el addon sí, se usa la del archivo.
3. CA-153.3: El nombre de la versión es el del archivo declarado, si lo hay.

**Estado.** verificada.

## HU-154: No ver fuentes repetidas ni inservibles

Cubre: RF-04.10. Cambia CA-40.2 para los archivos comprimidos y las imágenes de disco.

**Historia.** Como espectador, quiero una lista sin repetidos ni archivos que no puedo reproducir.

**Criterios de aceptación.**

1. CA-154.1: El mismo archivo de un torrent ofrecido por dos addons sale una vez, con lo que sepa cualquiera de los dos sobre idiomas, calidad y tamaño.
2. CA-154.2: No sale una fuente cuyo nombre de archivo declarado termina en `.iso`, `.rar`, `.zip` o `.7z`.

**Estado.** verificada.

## HU-155: Filtros de calidad en una línea

Cubre: RF-04.10. Cambia CA-148.1 para las resoluciones menores de 720.

**Historia.** Como espectador, quiero que los filtros no empujen la lista.

**Criterios de aceptación.**

1. CA-155.1: Las resoluciones menores de 720 comparten un botón «SD»; cada fila sigue diciendo la suya.
2. CA-155.2: Con 4K, 1080p, 720p y SD, los botones y el de idiomas caben en una línea. Sustituido por HU-156 (2026-12-28).

**Estado.** verificada.
