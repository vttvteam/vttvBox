> Estado: en curso (falta volver a observar HU-163 y HU-164 tras la fusión)
> Última actualización: 2026-12-29
> Modo: new-feature

# Plan: acierto de idioma

1. HU-163: combinar pista y texto al leer (`application`). Aprovecha datos que ya se tienen, sin usar más red.
2. HU-164: más formas de escribir el idioma y el nombre del archivo (`domain`). Deja menos fuentes por comprobar.
3. HU-165: lector común en `infra-media` y lectura por partes en `infra-addons`. Usa el mismo estado de comprobación que los torrents.
4. HU-166: hasta 20 torrents (`ui-gpui`).

## Cómo quedó

- `ReadSource::languages` cambia un español sin precisar por la variante que diga el texto. La base de datos sigue guardando lo que declara el vídeo.
- Del nombre del archivo solo se lee lo que sigue a un año, un episodio o una resolución, y solo si el texto no dice ningún idioma. Para precisar un español se lee entero (AD-219).
- Un enlace directo pide bloques de 64 KiB, 64 como mucho, y solo si su texto no aclara el idioma. En una lista HLS se leen sus líneas `#EXT-X-MEDIA`.
- La cola que ya existía deja 5 comprobaciones a la vez, así que ampliar el límite a 20 no necesitó código de tandas.

## Mejoras posibles

Sin aprobar; el usuario prefirió dejarlo así el 2026-12-29.

- Corregir a mano el idioma de una fuente y recordarlo.
- Usar el idioma de un episodio para los demás del mismo torrent.
- Recordar el idioma de los enlaces directos al cerrar la aplicación.
- Reconocer grupos que publican siempre en la misma variante.
