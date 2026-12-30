> Estado: aprobado por delegación (la usuaria, 2026-12-30: «Termines todos los pendientes y los sin empezar, completamente todos»); queda pendiente su revisión al volver
> Última actualización: 2026-12-30
> Modo: new-feature

# Historias: el idioma en el reproductor

## HU-190: Elegir un idioma de otra fuente desde el reproductor

Cubre: RF-36.3.

**Historia.** Como espectador, quiero cambiar de idioma desde el reproductor sin volver a la ficha a buscar otra versión.

**Criterios de aceptación.**

1. CA-190.1: El menú Audio del reproductor muestra primero las pistas del archivo actual. Un punto marca la que suena, y la original lleva «· original». Debajo, tras un separador, van los idiomas que solo están en otras fuentes ya encontradas para ese título, uno por idioma. Bajo cada uno, en texto secundario, se lee «Otra fuente · 1080p» (la calidad de la mejor fuente de ese idioma, según el orden de siempre).
2. CA-190.2: Elegir uno de otra fuente muestra sobre el vídeo «Cambiando a la versión en latino… HH:MM:SS», con un anillo. La reproducción pasa a esa fuente en la misma posición, con un margen de 2 s como mucho. Si es un torrent con el motor apagado, antes se pide el consentimiento.
3. CA-190.3: Si la fuente nueva no responde, se vuelve a la anterior en la misma posición y se lee «No se pudo cambiar. Sigues en la versión anterior.».
4. CA-190.4: Si no hay otras fuentes ya encontradas (por ejemplo, al reproducir una descarga sin conexión), solo se ven las pistas del archivo.
5. CA-190.5: Se maneja con ratón, teclado y mando. En TV es el panel lateral de opciones grandes.

**Estado.** en progreso: implementada (Lucas, 2026-12-30); criterios en `docs/04-calidad.md`.

## HU-191: El menú Subtítulos como en la maqueta

Cubre: RF-36.3.

**Historia.** Como espectador, quiero un menú de subtítulos corto, con lo habitual a mano.

**Criterios de aceptación.**

1. CA-191.1: El menú Subtítulos muestra «Desactivados», los idiomas del perfil que trae el archivo o el servicio de subtítulos, «Más idiomas ›» con el resto, y «Estilo ›» con el estilo actual debajo («Predeterminado»). Un punto marca el elegido.
2. CA-191.2: Las funciones que ya existen (buscar subtítulos, retraso, estilo) siguen accesibles dentro de «Más idiomas ›» y «Estilo ›».

**Estado.** en progreso: implementada (Lucas, 2026-12-30); criterios en `docs/04-calidad.md`.
