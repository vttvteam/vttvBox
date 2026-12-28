> Estado: aprobado (por el usuario el 2026-12-27)
> Última actualización: 2026-12-27
> Modo: new-feature

# Historias de usuario: descarga de películas

## HU-133: Elegir qué fuente descargar

Cubre: RF-39.1.

**Historia.** Como espectador, quiero ver solo las fuentes que funcionan y cuánto pesan, para no empezar una descarga que no avanza o que no me cabe.

**Criterios de aceptación.**

1. CA-133.1: La ficha de una película tiene un botón con icono de descarga junto al `+`. Funciona con ratón, teclado y mando. La ficha de una serie no lo tiene en este corte.
2. CA-133.2: El botón abre un panel con el aspecto del de Reproducir y el título «Descargar». No tiene menú de idiomas ni filtra por idioma: salen fuentes de todos, y cada fila dice el suyo si se conoce. Las que coinciden con un idioma preferente (los elegidos en «Elegir fuente» y el audio del perfil) van siempre primero, y detrás las demás. En cada grupo van de la más rápida a la más lenta.
3. CA-133.3: Al abrirse se prueban las 20 primeras fuentes, aunque «Probar conexión automáticamente» esté apagado. Cada fuente aparece solo cuando responde; las que no responden no aparecen. Mientras tanto se ve cuántas faltan por probar.
4. CA-133.4: Si quedan fuentes sin probar, «Probar más» prueba las 20 siguientes. Si ninguna responde, el panel lo dice y ofrece «Probar más» o «Reintentar».
5. CA-133.5: En la parte superior se ve el tamaño de la fuente enfocada o bajo el puntero y el espacio libre del disco. El tamaño es el del archivo que declara el torrent o el servidor, no el del texto del addon, y coincide con el del archivo terminado. Si el servidor no lo declara, dice «Tamaño desconocido».
6. CA-133.6: Las fuentes HLS no aparecen. Si se apartó alguna, el panel dice cuántas y que no se pueden descargar.
7. CA-133.7: Con el motor de torrents apagado, el panel ofrece activarlo, con el mismo aviso de siempre. No lo enciende solo. Las fuentes directas se prueban igual.
8. CA-133.8: Cerrar el panel cancela las pruebas pendientes.

**Estado.** implementada, sin verificar (2026-12-27): falta observar los criterios `blocked` de `docs/04-calidad.md`.

## HU-134: Guardar la película

Cubre: RF-39.2, RF-39.3.

**Historia.** Como espectador, quiero elegir dónde se guarda y controlar la descarga, para usar mi disco y mi conexión cuando me convenga.

**Criterios de aceptación.**

1. CA-134.1: Al elegir una fuente se ofrecen «En la aplicación» y «Elegir carpeta…». La segunda abre el selector de carpetas del sistema; cancelarlo vuelve al panel sin descargar. Las dos opciones van una al lado de la otra, y una X arriba a la derecha cierra el diálogo.
2. CA-134.2: «En la aplicación» guarda en `download`, dentro de la carpeta de datos de la aplicación, en una carpeta con el identificador de IMDb. En Windows, por ejemplo, `%LOCALAPPDATA%\vttvBox\download\tt0063350`. En modo portable, `download` va dentro de la carpeta portable.
3. CA-134.3: «Elegir carpeta…» guarda solo el vídeo, con el título y el año como nombre. Si ya existe un archivo con ese nombre, no lo sobrescribe: añade un número.
4. CA-134.4: Si la película no cabe dejando 1 GB libre, no empieza y dice cuánto espacio falta. Si el disco se llena durante la descarga, esta se pausa y lo dice.
5. CA-134.5: Biblioteca tiene la pestaña «Descargas». Cada descarga en curso muestra porcentaje, tamaño descargado y total, y velocidad, con botones para pausar o reanudar y cancelar. Con tamaño desconocido solo muestra lo descargado y la velocidad.
6. CA-134.6: Se descarga una película a la vez; las demás esperan en orden y dicen «En espera».
7. CA-134.7: Se puede seguir usando la aplicación y reproducir otro título mientras se descarga.
8. CA-134.8: Al cerrar la aplicación, apagar el motor o cambiar de perfil con un torrent en curso, la descarga queda en pausa y conserva lo recibido. Reanudarla continúa desde ahí. Una fuente directa que no permite continuar avisa y empieza de cero.
9. CA-134.9: Si la fuente deja de responder, la descarga queda detenida con el motivo y ofrece reintentar o cancelar.
10. CA-134.10: Cancelar pide confirmación y borra lo recibido de esa descarga, y nada más.
11. CA-134.11: Mientras no termina, el archivo no tiene extensión de vídeo. Uno incompleto nunca aparece como listo para ver.
12. CA-134.12: Al terminar un torrent se deja de compartir y de conectar con él. El aviso del motor dice que las descargas también comparten mientras duran.
13. CA-134.13: Lo descargado sigue en su sitio tras apagar el motor, cerrar la aplicación y volver a abrirla, y tras cambiar la carpeta de archivos temporales. La descripción del modo portable dice que las películas descargadas no se transfieren.
14. CA-134.14: De un torrent solo se guarda el vídeo elegido; ningún otro archivo suyo llega al disco.

**Estado.** implementada, sin verificar (2026-12-27): falta observar los criterios `blocked` de `docs/04-calidad.md`.

## HU-135: Ver las películas descargadas sin internet

Cubre: RF-39.4.

**Historia.** Como espectador, quiero abrir desde Biblioteca lo que descargué, para verlo sin conexión.

**Criterios de aceptación.**

1. CA-135.1: Sin conexión, la aplicación abre y «Descargas» muestra las películas terminadas con póster, título, año y tamaño, y el espacio total que ocupan.
2. CA-135.2: Sin conexión, elegir una la reproduce, con salto a cualquier punto y con sus pistas de audio y de subtítulos.
3. CA-135.3: Los subtítulos externos que se ofrecerían al reproducirla con conexión se guardan con la película y se pueden elegir sin ella. Si no se pudieron obtener, la película se guarda igual.
4. CA-135.4: El progreso se guarda por perfil, y al volver a abrirla ofrece continuar.
5. CA-135.5: Las descargas terminadas y en curso se ven en todos los perfiles.
6. CA-135.6: En la ficha de una película ya descargada, el botón de descarga aparece marcado y lleva a «Descargas». Reproducir sigue abriendo las fuentes.
7. CA-135.7: «Borrar descarga» pide confirmación, dice cuánto espacio libera y borra solo la carpeta de esa película. No quita su progreso ni sus listas.
8. CA-135.8: Si el archivo ya no está en el disco, la película lo dice y ofrece quitarla de la lista. La aplicación sigue funcionando.
9. CA-135.9: Lo guardado con «Elegir carpeta…» sale de «Descargas» al terminar, tras decir en qué carpeta quedó: se quita con «Quitar de la lista» o al cerrar la aplicación, sin tocar el archivo.
10. CA-135.10: Cada descarga terminada tiene «Abrir carpeta», que abre su carpeta en el explorador del sistema.

**Estado.** implementada, sin verificar (2026-12-27): falta observar los criterios `blocked` de `docs/04-calidad.md`.

## HU-136: Ver una película mientras se descarga

Cubre: RF-39.5.

**Historia.** Como espectador, quiero empezar a ver la película sin esperar a que termine la descarga, para no perder tiempo.

**Criterios de aceptación.**

1. CA-136.1: En «Descargas», una película en curso tiene «Reproducir». Antes de empezar avisa de que la descarga puede tardar más y la reproducción puede ir peor, con pausas o cortes. Ofrece «Reproducir» y «Cancelar».
2. CA-136.2: Al aceptar, la película se reproduce desde lo que se está descargando, sin bajarla por segunda vez, y la descarga continúa. Al cerrar el reproductor, la descarga sigue.
3. CA-136.3: Si la reproducción alcanza lo recibido, espera con el indicador de carga de siempre y continúa sola cuando llegan más datos.
4. CA-136.4: En un torrent se puede saltar a una parte no recibida: esa parte se pide primero. En una fuente directa solo se salta dentro de lo recibido, y la aplicación lo dice.
5. CA-136.5: Si el archivo no se puede abrir hasta estar completo, la aplicación lo dice y la descarga sigue.
6. CA-136.6: Si la descarga está en pausa, detenida o en espera, «Reproducir» no aparece hasta que vuelva a estar en curso.
7. CA-136.7: Si la descarga termina durante la reproducción, esta sigue sin cortes y el archivo queda completo.

**Estado.** implementada, sin verificar (2026-12-27): falta observar los criterios `blocked` de `docs/04-calidad.md`.
