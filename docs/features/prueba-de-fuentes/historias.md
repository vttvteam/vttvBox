> Estado: propuesto (el usuario eligió el comportamiento el 2026-12-24; falta que apruebe los documentos)
> Última actualización: 2026-12-28
> Modo: new-feature

# Historias de usuario: prueba de fuentes

## HU-122: Saber qué fuentes funcionan antes de elegir

Cubre: RF-35.1, RF-35.2.

**Historia.** Como espectador, quiero que la lista me diga qué fuentes responden, para no probarlas una por una.

**Criterios de aceptación.**

1. CA-122.1: Configuración → Fuentes tiene, en el grupo Addons, «Probar conexión automáticamente» con una explicación breve. Está encendido por defecto (AD-256), rige al volver a abrir las fuentes y se conserva al reabrir la aplicación.
2. CA-122.2 (sustituido por HU-158): Encendido, cuando terminan de responder los addons se prueban solas las primeras fuentes en el orden de la lista, tantas como diga CA-122.10. Al cerrar el menú de idiomas con otra elección, se prueban las primeras de la lista nueva que falten.
3. CA-122.3: Cada fila probada dice «Probando…» y después cuánto tardó en entregar los primeros datos. Con dos o más que respondieron y ninguna prueba pendiente, la más rápida lo dice.
4. CA-122.4: La fuente que no entrega nada a tiempo, o que falla antes, pasa al final, bajo el título «No respondieron», salvo que se elija otra cosa (HU-124). El plazo de un torrent es de 20 segundos si nadie da su contenido y de 45 en total si es lento; el de un enlace directo, 30. Se puede reproducir igual y tiene un botón «Probar de nuevo». Si entonces responde, vuelve a la lista en el puesto que le da su rapidez.
5. CA-122.5: En cada grupo van primero las que respondieron, de la más rápida a la más lenta, y después las que no se probaron, en el orden de los filtros. La última que se usó sigue la primera (CA-75.1). La fila que se está mirando no se mueve al llegar un resultado. Cuando una fila se aparta, la lista no salta hasta ella, y si tenía el foco, este pasa a la fila vecina.
6. CA-122.6: Probar lee solo el principio del vídeo. En un torrent que no dice su idioma, la misma prueba lo averigua, y no se vuelve a comprobar aparte.
7. CA-122.7: Los torrents solo se prueban con el motor encendido. Apagarlo cancela sus pruebas y no las cuenta como fallo.
8. CA-122.8: Reproducir o cerrar el panel cancela las pruebas pendientes.
9. CA-122.9: Apagado, no se prueba ninguna fuente y la lista queda como antes. Los enlaces directos se comprueban igual (CA-152.1, AD-203).
10. CA-122.10: Con la opción encendida, debajo aparece cuántas fuentes se prueban: un campo que solo admite de 1 a 99 y un botón «Default» que lo pone en 10. Empieza en 10, rige al volver a abrir las fuentes y se conserva al reabrir la aplicación. Con el campo vacío sigue valiendo el número anterior.

**Estado.** implementada, sin verificar (2026-12-24): falta observar los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-164](decisiones.md#ad-164-probar-una-fuente-es-recibir-su-principio).

## HU-124: Elegir adónde van las fuentes que no cargan

Cubre: RF-35.3.

**Historia.** Como espectador, quiero decidir si las fuentes que no cargan se descartan o se quedan cerca, para no perderlas al fondo de una lista de cientos.

**Criterios de aceptación.**

1. CA-124.1: Con «Probar conexión automáticamente» encendido, debajo de «Fuentes que se prueban» aparece «Descartar las fuentes que no carguen» con una explicación breve. Empieza encendido, rige al volver a abrir las fuentes y se conserva al reabrir la aplicación.
2. CA-124.2: Encendido, las que no responden van al final de toda la lista, bajo «No respondieron» (CA-122.4).
3. CA-124.3: Apagado, las que no responden quedan en su grupo de idioma, detrás de las que respondieron y de las que aún se prueban, y antes de las que no se probaron, en el orden de los filtros. No sale el título «No respondieron»; cada fila dice «No respondió» y conserva «Probar de nuevo».
4. CA-124.4: Apagado, la última que se usó no va la primera si no responde. Si la fila que falla tenía el foco, este pasa a la vecina y la lista no salta.

**Estado.** implementada, sin verificar (2026-12-26): falta observar los criterios `blocked` de `docs/04-calidad.md`. Comportamiento aprobado por el usuario el 2026-12-26. Decisión [AD-170](decisiones.md#ad-170-las-que-no-cargan-se-pueden-quedar-tras-las-probadas).

## HU-158: Ver tiempos en las fuentes que miro

Cubre: RF-35.4. Sustituye CA-122.2 y cambia CA-122.10 (qué cuenta el número) y CA-157.1 (la tarjeta).

**Historia.** Como espectador, quiero que se busquen fuentes que funcionen entre las que veo, para no encontrar la tabla llena de «—».

**Criterios de aceptación.**

1. CA-158.1: Con la prueba encendida, desde el primer addon que responde (AD-226) se prueban fuentes de la lista hasta que respondan tantas como diga el ajuste (10 al empezar), hasta 40 intentos con torrents (o el número elegido, si es mayor) o hasta que no queden. Nunca hay más de 5 pruebas a la vez.
2. CA-158.2: Los enlaces directos se comprueban como dice CA-152.1. No gastan intentos, y los que responden cuentan entre las que se buscan.
3. CA-158.3: Con el orden predeterminado se prueban primero las de los idiomas elegidos con más semillas. Un «español» sin precisar cuenta igual que la variante elegida. Las que declaran 0 semillas van al final. Ese orden solo decide qué se prueba: entre las que se prueban, las filas conservan el de la lista.
4. CA-158.4: Con orden por semillas o tamaño, se prueban en el orden en que se ven.
5. CA-158.5: Al cambiar idiomas, calidad u orden, o al pulsar «Ver las M fuentes», se elige de nuevo sobre la lista que queda. Las ya probadas conservan su resultado y cuentan; las que esperaban turno y ya no tocan se cancelan.
6. CA-158.6 (sustituido por HU-161: la propuesta es una fila y su tiempo va en Respuesta): Si la fuente de la tarjeta respondió, la tarjeta dice siempre cuánto tardó, también mientras quedan pruebas. Sin respuesta, dice sus semillas.
7. CA-158.7: En Configuración → Fuentes, el número se llama «Fuentes que deben responder» y su texto dice el máximo de intentos.
8. CA-158.8: En la tabla, la fuente que se está probando y las siguientes que tocan, tantas como respuestas falten, llevan un bloque de carga en Respuesta y, si es un torrent sin subtítulos conocidos, en Subtítulos. Con el orden predeterminado van justo después de las que respondieron, para que se vean. Al terminar queda el dato, o «—» si se miró y no se sabe. Las que no se han probado dejan esas dos celdas vacías, sin «—». Con movimiento reducido el bloque no late.
9. CA-158.9: Con la prueba y el motor encendidos, mientras se prueba, el pie de «Filtros y orden» de «Otra versión» dice «Respondieron: X de N» (cambiado el 2026-12-30 por AD-239 y AD-248: la cabecera técnica dejó de verse).

**Estado.** aprobada por el usuario (2026-12-28); implementada (2026-12-28), en verificación. CA-158.8 y CA-158.9, pedidos por el usuario (2026-12-29). Decisión [AD-211](decisiones.md#ad-211-el-número-elegido-son-respuestas-y-no-intentos).
