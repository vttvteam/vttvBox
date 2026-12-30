> Estado: aprobado (el usuario delegó la aprobación en el agente el 2026-12-27)
> Última actualización: 2026-12-28
> Modo: new-feature

# Historias de usuario: descarga de series

## HU-144: Elegir qué episodios se descargan y con qué fuente

Cubre: RF-41.6.

**Historia.** Como espectador, quiero elegir la fuente una vez para toda la serie, para no repetirlo en cada episodio.

**Criterios de aceptación.**

1. CA-144.1: La ficha de una serie tiene un botón con icono de descarga junto al `+`. Abre un panel con sus temporadas, todas marcadas menos los especiales. Cada una dice cuántos episodios tiene y cuántos están ya en «Descargas». Funciona con ratón, teclado y mando. **Sustituido (aprobado por la usuaria el 2026-12-30)** por la descarga directa de AD-232 y AD-245 (HU-185 y HU-187): solo se avisa si no cabe.
2. CA-144.2: «Elegir fuente» abre el panel «Descargar» de las películas con las fuentes del primer episodio que falte. Solo cuentan los episodios emitidos que no estén ya en «Descargas». Sin temporadas marcadas, o sin nada que descargar, el panel lo dice y no sigue. **Sustituido (aprobado por la usuaria el 2026-12-30)** por la descarga directa de AD-232 y AD-245 (HU-185 y HU-187): solo se avisa si no cabe.
3. CA-144.3: Al elegir una fuente se busca otra para cada episodio: primero la que continúa la elegida (el mismo torrent o el mismo grupo del addon) y después la más parecida en idioma y resolución. Solo se usa una que responda y no sea HLS. Se ve cuántos episodios van y cuánto suman. **Sustituido (aprobado por la usuaria el 2026-12-30)** por la descarga directa de AD-232 y AD-245 (HU-185 y HU-187): solo se avisa si no cabe.
4. CA-144.4: Al terminar la búsqueda se ven el número de episodios, el tamaño total y el espacio libre. Si faltan episodios, o alguno solo está en otro idioma, se dice cuáles. **Sustituido (aprobado por la usuaria el 2026-12-30)** por la descarga directa de AD-232 y AD-245 (HU-185 y HU-187): solo se avisa si no cabe.
5. CA-144.5: No se descarga nada hasta pulsar «Descargar». Cerrar el diálogo cancela la búsqueda y no deja nada en la lista ni en el disco. **Sustituido (aprobado por la usuaria el 2026-12-30)** por la descarga directa de AD-232 y AD-245 (HU-185 y HU-187): solo se avisa si no cabe.
6. CA-144.6: Dos episodios nunca usan el mismo archivo. Si la única fuente de un episodio es el archivo de otro, ese episodio cuenta como que falta.

**Estado.** implementada, sin verificar (2026-12-28): falta observar los criterios `blocked` de `docs/04-calidad.md`.

## HU-138: Guardar y controlar una serie

Cubre: RF-41.7, RF-41.8.

**Historia.** Como espectador, quiero manejar la serie descargada como una sola cosa, para no buscar sus episodios entre las demás descargas.

**Criterios de aceptación.**

1. CA-138.1: No se ofrece elegir carpeta. Los episodios se guardan en `download`, en una sola carpeta con el identificador de IMDb de la serie, con el título, la temporada y el número en el nombre.
2. CA-138.2: Si la serie no cabe dejando 1 GB libre, no se añade ningún episodio y se dice cuánto espacio falta.
3. CA-138.3: Los episodios se descargan de uno en uno y en orden, en la misma cola que las películas.
4. CA-138.4: En «Descargas», cada serie ocupa una fila con su póster, los episodios terminados y los totales, y lo que ocupan. Al abrirla se ven sus episodios, cada uno con su estado y sus botones.
5. CA-138.5: La fila de la serie pausa o reanuda todos los episodios que falten, también los que fallaron.
6. CA-138.6: Borrar la serie pide confirmación, dice cuánto espacio libera y borra solo su carpeta. Borrar un episodio deja los demás, sus subtítulos y el póster.
7. CA-138.7: Volver a descargar la serie añade solo los episodios que no estén en la lista.

**Estado.** verificada en la aplicación (2026-12-28), con todos sus criterios en `pass`. Falta que la CI ejecute las pruebas para cerrarla.

## HU-139: Ver los episodios descargados sin internet

Cubre: RF-41.8.

**Historia.** Como espectador, quiero ver la serie desde Biblioteca sin conexión, para seguirla en un viaje.

**Criterios de aceptación.**

1. CA-139.1: Sin conexión, un episodio terminado se reproduce desde «Descargas», con sus pistas y con los subtítulos externos que se guardaron para él.
2. CA-139.2: El progreso se guarda por perfil y por episodio, igual que al verlo con conexión, y al volver a abrirlo continúa donde iba.
3. CA-139.3: En el reproductor, los botones de episodio anterior y siguiente llevan a los episodios terminados que tenga la lista. Al acabar uno se ofrece el siguiente descargado. Sin ninguno a ese lado, el botón queda apagado.
4. CA-139.4: Un episodio en curso se puede ver mientras se descarga, con el mismo aviso y los mismos límites que una película.
5. CA-139.5: Si falta el archivo de un episodio, solo ese episodio lo dice y ofrece quitarse de la lista.

**Estado.** verificada en la aplicación (2026-12-28), con todos sus criterios en `pass`. Falta que la CI ejecute las pruebas para cerrarla.
