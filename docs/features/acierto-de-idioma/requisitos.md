> Estado: aprobado (por el usuario el 2026-12-29)
> Última actualización: 2026-12-29
> Modo: new-feature

# Requisitos: acierto de idioma

Petición del usuario (2026-12-29): una forma más robusta de acertar el idioma de audio de las fuentes, con atención a distinguir español latino y castellano. El 80 % que mencionó es una idea de cuánto se puede mejorar, no una meta que se mida. Amplía [idioma de las fuentes](../idioma-de-fuentes/historias.md).

## Funcionales

### RF-04.14: Aprovechar todo lo que se sabe de una fuente

Refines: RF-04
El idioma de una fuente debe salir de su texto, su nombre de archivo y sus pistas a la vez, sin que un dato menos preciso borre otro más preciso.
Fuente: petición del usuario (2026-12-29).

### RF-04.15: Comprobar más fuentes

Refines: RF-04
La aplicación debe leer las pistas también en los enlaces directos y en más torrents que hoy, con un límite por lista.
Fuente: petición del usuario (2026-12-29).

## Fuera de este corte

- Medir el porcentaje de acierto con una muestra: el usuario lo descartó el 2026-12-29.
- Reconocer el idioma escuchando el audio: descarga datos de cada fuente, usa mucho procesador y no distingue con fiabilidad latino de castellano [inferido].
- Adivinar la variante cuando nada la dice: se muestra «Español».
