> Estado: aprobado (por el usuario el 2026-12-27)
> Última actualización: 2026-12-27
> Modo: new-feature

# Plan: descarga de películas

## Orden

1. HU-140: responde la mayor duda, si se puede saber qué responde y cuánto pesa, sin escribir nada en el disco.
2. HU-141: necesita la fuente elegida en HU-140.
3. HU-142: necesita archivos terminados por HU-141.
4. HU-143: añade a la lectura de archivos de HU-142 la espera por lo que aún no llega.
5. HU-160, después de HU-158 (`prueba-de-fuentes`), cuya selección usa.

Después, el corte `descarga-de-series`, ya aprobado en líneas generales por el usuario (2026-12-27): solo dentro de la aplicación, con toda la serie marcada y opción de elegir temporadas, la fuente más parecida que responda en cada episodio con aviso de los que falten, y el peso total. Se documenta al terminar este.

## Dependencias

- [AD-190](../streams-por-torrent/decisiones.md#ad-190-las-descargas-que-pide-la-persona-se-conservan-al-cerrar-el-torrent): permite conservar los torrents que se piden descargar.
- [Decisiones de arquitectura](decisiones.md) AD-191 a AD-195, aprobadas. HU-140 usa AD-195; HU-141, AD-191 a AD-193; HU-142 y HU-143, AD-194.

## Fuera de este corte

- Series, HLS, varias descargas a la vez, límite de velocidad propio y elegir otra ubicación para `download`.

## Pendiente de decidir

- Tras la fusión del 2026-12-28 con HU-137: añadir las descargas a «Espacio en disco», que las contaba como otros archivos. Hecho el 2026-12-28 (CA-137.8).

## Riesgos

- Legal: guardar copias permanentes es más delicado que reproducir. Hay que incluirlo en la consulta previa al primer lanzamiento que exige `AGENTS.md` §6.
- Probar 20 torrents conecta con 20 redes aunque se descargue uno. El aviso del motor debe seguir siendo cierto.
- Ver mientras se descarga cambia el orden de las piezas y puede alargar la descarga. Algunos MP4 llevan el índice al final y, en una fuente directa, no se abren hasta terminar.
- Los enlaces directos pueden caducar mientras la descarga está en pausa.
- Si no responde ninguna fuente, probar 20 tarda unos 80 segundos (5 a la vez, 20 segundos cada una), y más si son lentas. Desde AD-226 la lista no espera a esas pruebas.

## Autorización

Autorizado al agente (2026-12-27): documentar este corte. El usuario aprobó los requisitos, las historias y este plan el 2026-12-27. Después aprobó las decisiones y autorizó a programar, empezando por HU-140, con pruebas y `cargo run`, sin saturar su equipo. Reservado al usuario: el push.
