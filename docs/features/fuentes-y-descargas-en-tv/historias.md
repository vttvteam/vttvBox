> Estado: sustituido (2026-12-29) por la dirección de AD-231; ver `docs/features/ficha-que-elige/`
> Última actualización: 2026-12-29
> Modo: new-feature

# Historias: fuentes y descargas en televisión

Las maquetas no se versionan (AD-156). Están en `tv/D3-franja-inferior/`, en la carpeta de maquetas de elegir-fuente, ignorada por Git. Lo aprobado se describe aquí con texto. Las pruebas usan el addon de prueba propio (`experiments/test-addon/`) y títulos de licencia libre o inventados.

Todas las historias valen solo en el modo «Televisión». Se observan a 1920 × 1080 con mando, y también con teclado y ratón (RNF-06). Ninguna cambia los datos ni las reglas de orden, propuesta, pruebas o consentimiento del motor que ya existen: solo su presentación.

**Cómo es la franja (D3), según las maquetas elegidas.** La ficha del título sigue visible y atenuada en la parte de arriba. Abajo, una banda opaca ocupa el ancho completo. Lleva el título de la superficie a la izquierda y, a la derecha, «Filtros y orden» y «Cerrar». Debajo van hasta tres tarjetas del mismo ancho. Cada tarjeta tiene tres líneas, por ejemplo «4K», «Audio en inglés +9» y «Subtítulos en español +25». Al final de la banda hay un contador, «Fuente 1 de 12». La tarjeta enfocada es crema y añade «▶ Reproducir». Una flecha a un lado indica que hay más tarjetas hacia ese lado. Bajo la tarjeta enfocada aparece «Ver detalles».

## HU-169: Elegir una fuente desde la franja

Cubre: RF-04.18. En televisión sustituye la presentación de HU-147 y HU-161 (tabla y fila destacada).

**Historia.** Como espectador en el sofá, quiero ver pocas fuentes grandes con lo que me importa, para elegir con el mando sin leer una tabla.

**Criterios de aceptación.**

1. CA-169.1: En televisión, «Elegir fuente» se abre como una franja en la parte inferior. El título y el año de la ficha siguen visibles encima.
2. CA-169.2: Se ven a la vez hasta tres fuentes, y cada una muestra solo tres líneas: calidad, «Audio en …» y «Subtítulos en …». Cuando hay más pistas se añade «+N». Si falta un dato se escribe «Calidad desconocida», «Audio sin identificar» o «Subtítulos sin comprobar», y la ausencia comprobada de subtítulos se escribe «Sin subtítulos». No se ven el tamaño, la respuesta, las semillas, el addon ni el archivo.
3. CA-169.3: Al abrirse, el foco está en la fuente propuesta (la última usada o la primera según el orden), con el relleno crema y «▶ Reproducir». Es el único elemento crema de la pantalla.
4. CA-169.4: Izquierda y derecha mueven el foco de fuente en fuente, en el orden de la lista, y la banda se desplaza para que la enfocada se vea entera. Hay una flecha en el lado donde quedan más fuentes, y no la hay donde no quedan. «Fuente N de M» indica la posición.
5. CA-169.5: Aceptar sobre una fuente la reproduce, igual que hoy desde la tabla. Arriba lleva a «Filtros y orden» y «Cerrar». Volver cierra la franja y devuelve el foco a la ficha.
6. CA-169.6: Con ratón, un clic en una tarjeta la reproduce y la rueda o las flechas desplazan la banda. Con teclado se comporta igual que con mando.
7. CA-169.7: Ningún texto de la franja mide menos de 22 px a 1920 × 1080 [inferido, pendiente de aprobar].

**Estado.** sustituida (2026-12-29) por la dirección de AD-231: no se implementa. Lo que sirve pasa a `ficha-que-elige` y a los cortes siguientes de su `plan.md`.

## HU-170: Esperar la búsqueda sin que la lista se mueva

Cubre: RF-04.19. En televisión cambia la presentación de AD-80 (AD-229).

**Historia.** Como espectador en el sofá, quiero que la lista aparezca entera y quieta, para no aceptar por error una fuente que acaba de moverse bajo el foco.

**Criterios de aceptación.**

1. CA-170.1: Mientras se busca, el hueco de las tarjetas muestra un indicador de actividad, «Buscando fuentes» y, debajo, el número encontrado («12 encontradas»), que sube a medida que llegan. No se ven tarjetas, filas de relleno ni el desglose por addon. Lo único enfocable es «Cerrar», más «Activar» si el motor está apagado (CA-174.3).
2. CA-170.2: La lista aparece de una vez, ordenada y con el foco en la propuesta, cuando han respondido todos los addons o cuando pasan 4 s desde que empezó la búsqueda, lo que ocurra antes [valor pendiente de aprobar, AD-229]. Si en ese momento no hay ninguna fuente, la carga sigue hasta que llegue la primera o termine la búsqueda.
3. CA-170.3: Mientras queden addons por responder después de mostrar la lista, la cabecera dice «Buscando en N addon(s) más». Lo que llega se añade al final de la lista, sin reordenarla ni mover el foco, y la cabecera pasa a «+N nuevas».
4. CA-170.4: Con la lista ya visible, ninguna fuente cambia de sitio ni de contenido bajo el foco mientras se busca.

**Estado.** sustituida (2026-12-29) por la dirección de AD-231: no se implementa. Lo que sirve pasa a `ficha-que-elige` y a los cortes siguientes de su `plan.md`.

## HU-171: Ver los detalles y filtrar desde la franja

Cubre: RF-04.18.

**Historia.** Como espectador que quiere saber más de una fuente, quiero abrir sus datos completos o filtrar la lista sin salir de la franja.

**Criterios de aceptación.**

1. CA-171.1: Abajo desde una fuente abre «Ver detalles», una banda más alta con el resumen de la fuente («4K · Inglés +9») y los datos con su etiqueta: «Propuesta» (el motivo: «Última usada» o «Primera según tu orden», solo en la propuesta), «Audio», «Subtítulos» (con la lista completa de idiomas), «Tamaño», «Respuesta», «Semillas», «Addon» y «Archivo», partido en varias líneas si no cabe. Los campos que no se aplican no aparecen. No hay líneas separadoras entre datos.
2. CA-171.2: En «Ver detalles», «▶ Reproducir» reproduce esa fuente y «Volver» devuelve el foco a su tarjeta.
3. CA-171.3: «Filtros y orden» abre «Calidad», «Idioma del audio» y «Ordenar por» con las opciones que existen hoy, más «Aplicar», «Quitar filtros» y «Volver». Cada opción elegida lleva ✓ y el foco es crema. Las dos marcas no se confunden.
4. CA-171.4: Al aplicar, la franja muestra la lista filtrada con el foco en la propuesta. Si los filtros la dejan vacía, se ve «Ninguna fuente coincide con los filtros» y «Ver las N fuentes».

**Estado.** sustituida (2026-12-29) por la dirección de AD-231: no se implementa. Lo que sirve pasa a `ficha-que-elige` y a los cortes siguientes de su `plan.md`.

## HU-172: Revisar una descarga y elegir temporadas desde la franja

Cubre: RF-41.9. En televisión cambia la presentación de HU-140, HU-144 y HU-160.

**Historia.** Como espectador en el sofá, quiero ver cuánto ocupa lo que voy a descargar y dónde irá antes de confirmarlo.

**Criterios de aceptación.**

1. CA-172.1: En una película, elegir una fuente para descargar abre «Revisar descarga» en la franja con el resumen de la fuente, «Tamaño 6,4 GB», «Espacio libre 38 GB», «Guardar en» con «En la aplicación» y «Elegir carpeta…» (el elegido con ✓), «Descargar» y «Volver». Solo «Descargar» empieza la descarga. **Sustituido (aprobado por la usuaria el 2026-12-30)** por la descarga directa de AD-232 y AD-245 (HU-185 y HU-187): solo se avisa si no cabe.
2. CA-172.2: Si no cabe, se ve «Faltan N GB de espacio» y «Descargar» no está disponible. Si se desconoce el tamaño, se ve «Tamaño desconocido».
3. CA-172.3: En una serie, «Elegir episodios» muestra una tarjeta por temporada, con «Temporada 1» y debajo «8 episodios · 2 en Descargas», marcada con ✓. «Especiales» aparece sin marcar. Aceptar marca o desmarca la tarjeta, que dice «Desmarcar» o «Marcar» cuando tiene el foco. El botón inferior dice «Elegir fuente · N episodios», y con nada marcado, «Elige una temporada».
4. CA-172.4: La revisión de una serie muestra el número de episodios, el tamaño total, el espacio libre y los episodios con problemas por su nombre («T1 E5 sin fuente»).

**Estado.** sustituida (2026-12-29) por la dirección de AD-231: no se implementa. Lo que sirve pasa a `ficha-que-elige` y a los cortes siguientes de su `plan.md`.

## HU-173: Llevar las descargas desde la Biblioteca

Cubre: RF-41.10. En televisión cambia la presentación de la pestaña Descargas (HU-138, HU-141 a HU-143).

**Historia.** Como espectador en el sofá, quiero reconocer mis descargas por su póster y manejarlas con el mando.

**Criterios de aceptación.**

1. CA-173.1: En televisión, Descargas muestra dos hileras de pósteres, «En curso y pendientes» y «Disponibles sin conexión». Cada póster lleva debajo el título y una línea de estado («Descargando · 42 %», «En pausa · 18 %», «Disponible sin conexión», «2 de 8 episodios descargados»). Las que avanzan llevan una barra.
2. CA-173.2: Una serie sale una sola vez, en la hilera de lo que le falta, y con el foco dice «Ver episodios».
3. CA-173.3: Aceptar sobre un póster abre la banda de acciones con su título, su estado, «1,2 de 6,4 GB» y las acciones que correspondan al estado («Reanudar» o «Pausar», «Reproducir», «Cancelar descarga» o «Borrar descarga»). El foco empieza en una acción que conserva los datos, y las destructivas van separadas a la derecha.
4. CA-173.4: «Cancelar descarga» pide confirmación con «¿Cancelar la descarga de …?», «Se borrará lo descargado.», «Volver» (enfocado) y «Cancelar descarga». Borrar hace lo mismo con «Se liberarán N GB.».
5. CA-173.5: Arriba y abajo cambian de hilera, y cada hilera recuerda su posición.

**Estado.** sustituida (2026-12-29) por la dirección de AD-231: no se implementa. Lo que sirve pasa a `ficha-que-elige` y a los cortes siguientes de su `plan.md`.

## HU-174: Entender qué pasa cuando algo falla o falta

Cubre: RF-04.18, RF-04.19.

**Historia.** Como espectador en el sofá, quiero saber por qué no hay fuentes y qué puedo hacer, sin leer mensajes técnicos.

**Criterios de aceptación.**

1. CA-174.1: Si la búsqueda termina sin fuentes, la franja dice «No hay fuentes» y «N addons respondieron. Ninguno tiene esta película.» (o «este episodio»), con «Reintentar» enfocado e «Ir a Fuentes».
2. CA-174.2: Sin conexión, la franja dice «Sin conexión» y «Revisa tu conexión y vuelve a intentarlo.», con «Reintentar» enfocado. Los demás fallos de búsqueda usan los textos que ya existen, en el mismo sitio.
3. CA-174.3: Con el motor de torrents apagado, la cabecera de la franja dice «Motor de torrents apagado» con «Activar», también durante la carga. «Activar» abre el aviso de consentimiento que ya existe, y solo su confirmación enciende el motor.
4. CA-174.4: El aviso del motor no usa el triángulo, que en la franja significa «Reproducir».

**Estado.** sustituida (2026-12-29) por la dirección de AD-231: no se implementa. Lo que sirve pasa a `ficha-que-elige` y a los cortes siguientes de su `plan.md`.
