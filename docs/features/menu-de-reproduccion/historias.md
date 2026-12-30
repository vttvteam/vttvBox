> Estado: aprobado el 2026-12-27
> Última actualización: 2026-12-27
> Modo: new-feature

# Historias de usuario: menú de reproducción

## HU-127: Consultar los ajustes sin salir del vídeo

Cubre: RF-36.1, RNF-07 y RNF-10.

**Historia.** Como espectador, quiero ver los ajustes en un solo menú para encontrar cada control sin detener el vídeo.

**Criterios de aceptación**

1. CA-127.1: Un engranaje sustituye los botones de pistas y monitor. Al abrirlo, el vídeo sigue y aparece sobre la barra un panel oscuro alineado a la derecha, con acento marfil, resumen superior, iconos a la izquierda y valores a la derecha. El panel deja 12 px libres sobre la barra y se alinea con el extremo derecho de la línea de progreso. El botón de pausa permite pausar y reanudar sin cerrar el menú. El botón de cerrar o volver precede al título, ambos alineados a la izquierda. El usuario revisa el resultado visual.
2. CA-127.2: Con ratón, teclado y mando se alcanza cada fila incluso en ventana pequeña. El foco se distingue y los controles siguen visibles. Atrás o Esc vuelve a la fila de origen y desde la raíz cierra el menú y devuelve el foco al engranaje.
3. CA-127.3: Con el monitor desactivado por defecto, Estadísticas no inicia mediciones de recursos. Al activarlo en Rendimiento se accede desde esa fila a los datos de HU-119 sin otro botón en la barra.
4. CA-127.4: Con el menú abierto, aceptar una opción no omite la intro ni cambia de episodio. Al cerrarlo vuelven a funcionar los atajos del reproductor.

## HU-128: Elegir audio y subtítulos

Cubre: RF-36.1, RF-06, RF-07 y RF-21.

**Historia.** Como espectador, quiero cambiar las pistas y comprobar cuál está activa.

**Criterios de aceptación**

1. CA-128.1: Al elegir otra pista de audio cambia el sonido y la fila refleja la pista activa. Dos pistas del mismo idioma se distinguen por sus datos disponibles. Si falta el idioma preferido, «Elegir otra fuente» aparece en un pie separado de las pistas dentro de Audio.
2. CA-128.2: Se pueden elegir subtítulos internos y externos disponibles, ajustar su presentación y sincronización y desactivarlos. El texto en pantalla y la selección coinciden.
3. CA-128.3: Si falta una pista, no aparece una selección ficticia. Tras cambiar de episodio, las filas reflejan las pistas del nuevo episodio.

## HU-129: Ajustar la imagen y el ritmo

Cubre: RF-36.1 y RF-36.2.

**Historia.** Como espectador, quiero ajustar el vídeo según la fuente y mi pantalla.

**Criterios de aceptación**

1. CA-129.1: El resumen muestra resolución, fotogramas por segundo redondeados a dos decimales como máximo, HDR, códec, tasa de bits y audio cuando se conocen. Un vídeo SDR no muestra HDR.
2. CA-129.2: En HLS con variantes seleccionables se puede cambiar de calidad y volver a Automática. Se comprueba la resolución reproducida tras el cambio. Con una única calidad se muestra información sin selector.
3. CA-129.3: A 0,5×, 1×, 1,25×, 1,5× y 2× cambia el avance del reloj respecto al tiempo real y la fila indica la velocidad efectiva.
4. CA-129.4: Con un patrón de prueba, Ajustar conserva la imagen completa, Rellenar cubre el área con recorte y 16:9 y 4:3 aplican la proporción elegida. Volver a Ajustar restaura la imagen.

## HU-130: Controlar la transferencia del torrent

Cubre: RF-37.1 y RF-11.

**Historia.** Como espectador, quiero saber si tengo vídeo suficiente por delante y limitar la red que consume la reproducción.

**Criterios de aceptación**

1. CA-130.1: Torrent aparece únicamente con un torrent activo. Abrir el menú sobre HLS o MP4 directo no inicia el motor.
2. CA-130.2: En una transferencia controlada se contrastan las velocidades de subida y descarga, pares conectados, segundos reproducibles por delante y espacio ocupado frente al límite de caché. Tras adelantar, el búfer refleja la nueva posición. Un dato desconocido no se presenta como cero.
3. CA-130.3: Con capacidad suficiente se observa por separado el efecto de limitar descarga y subida y de volver a Sin límite sin reabrir el vídeo. Al abrir otro vídeo se recuperan los límites anteriores a la sesión.

## HU-131: Reproducción por perfil

Cubre: RF-38.1.

**Historia.** Como espectador quiero elegir una vez cómo reproducir todos mis vídeos sin cambiar los ajustes de los demás.

1. CA-131.1: Tras reiniciar, dos perfiles conservan valores distintos en Vídeo y Fuentes. Perfiles comparte el editor de prioridades con la creación y edición de perfiles. Sustituye la pestaña Reproducción por acuerdo del 2026-12-28 (AD-181).
2. CA-131.2: Cada vídeo nuevo recupera los ajustes del perfil. Si la calidad elegida no existe se usa Automática. El engranaje solo cambia el vídeo en curso.
3. CA-131.3: En Configuración y en Torrent se admiten límites personalizados con coma o punto, se rechazan entradas inválidas y se puede volver a Sin límite.
4. CA-131.4: Torrent separa velocidades, pares, búfer y caché de los límites. El título sigue legible con el puntero sobre Volver.
