> Estado: aprobado por delegación (la usuaria, 2026-12-30: «Termines todos los pendientes y los sin empezar, completamente todos»); queda pendiente su revisión al volver
> Última actualización: 2026-12-30
> Modo: new-feature

# Historias: descargar de un toque

## HU-185: Descargar con un toque desde la ficha

Cubre: RF-41.11. Sustituye en la ficha la revisión previa de CA-172.1, HU-140 y HU-160 (AD-232).

**Historia.** Como espectador, quiero darle a «Descargar» y que empiece, sin elegir nada.

**Criterios de aceptación.**

1. CA-185.1: Con la propuesta revelada, «Descargar» empieza a descargar esa fuente en el destino por defecto («En la aplicación» o el último elegido) y el botón pasa a «Descargando · N %», con un anillo de progreso que avanza. Si es un torrent con el motor apagado, antes se pide el consentimiento que ya existe.
2. CA-185.2: Si no cabe, no empieza. En el sitio del botón se ve «Faltan N GB de espacio» en color de aviso, seguido de «Elegir carpeta…», que abre el selector de carpeta que ya existe y vuelve a intentarlo.
3. CA-185.3: Al terminar, el botón dice «Descargado». Con la descarga en curso, pulsarlo abre «Actividad».
4. CA-185.4: Mientras se busca, «Descargar» sigue atenuado (CA-175.2).
5. CA-185.5: Lo que sustituye a «Descargar» en la ficha mide de alto como los botones de al lado: el aviso y «Elegir otra fuente» no se salen de la fila.

**Estado.** en progreso: implementada (Marta, 2026-12-30); criterios en `docs/04-calidad.md`.

## HU-186: Ver la actividad de las descargas

Cubre: RF-41.12.

**Historia.** Como espectador, quiero saber en cualquier pantalla qué se está descargando.

**Criterios de aceptación.**

1. CA-186.1: Con al menos una descarga en curso, junto al avatar de la barra superior aparece un indicador con un anillo y «Descargando N».
2. CA-186.2: Al pulsarlo se abre «Actividad», un panel bajo el indicador. Por cada descarga se ve una miniatura, el título, el detalle («Película · 1080p · Latino» o «Serie · T1 E1») y el estado, con barra y porcentaje si avanza y «Completada» si terminó. Debajo va «Pausar todo», o «Reanudar todo» si todo está en pausa.
3. CA-186.3: Esc, «✕» o volver lo cierran y devuelven el foco al indicador. Funciona con ratón, teclado y mando.

**Estado.** en progreso: implementada (Marta, 2026-12-30); criterios en `docs/04-calidad.md`.

## HU-187: Descargar episodios desde su menú

Cubre: RF-41.13.

**Historia.** Como espectador de una serie, quiero descargar un episodio o la temporada sin pasar por un panel.

**Criterios de aceptación.**

1. CA-187.1: Cada tarjeta de episodio lleva un botón «…». Al pulsarlo se abre un menú con «Descargar», «Ir al episodio» y «Marcar como visto» («Marcar como no visto» si ya está visto).
2. CA-187.2: «Descargar» descarga ese episodio con su propuesta, con las mismas reglas que CA-185.1 y CA-185.2.
3. CA-187.3: Junto al selector «Temporada N ▾» está «Descargar temporada». Descarga los episodios emitidos de esa temporada que no estén ya descargados, con la elección de fuente que ya hace el lote de hoy (HU-144), y avisa si no caben.
4. CA-187.4: El menú se cierra con Esc o volver y el foco vuelve a «…».

**Estado.** en progreso: implementada (Marta, 2026-12-30); criterios en `docs/04-calidad.md`.
