> Estado: aprobado (el usuario aprobó las maquetas y pidió implementarlas el 2026-12-28; el texto de los criterios queda para su revisión)
> Última actualización: 2026-12-28
> Modo: new-feature

# Historias: elegir fuente

Los criterios describen las maquetas aprobadas. Lo que un criterio anterior decía de otra forma queda sustituido como indica cada historia.

## HU-147: Comparar fuentes sin saturación

CA-147.1 y CA-147.5 cambian de forma con HU-157 (`filtros-de-fuentes`, 2026-12-28).

Cubre: RF-04.5. Sustituye CA-52.2, CA-52.5, CA-70.5 y la parte de CA-66.10 sobre códigos e iconos en la fila. Cambia CA-52.3 (ahora la tarjeta y cinco filas), CA-45.2 (sin tocar nada, el foco está en la tarjeta) y CA-75.4 (la recordada con 0 semillas solo se señala en el pie).

**Historia.** Como espectador, quiero comparar las fuentes de un vistazo y reproducir la más probable sin buscarla.

**Criterios de aceptación.**

1. CA-147.1: Arriba hay una tarjeta con una fuente: la última usada («Última usada»), la del episodio anterior («Misma que el episodio anterior»), la que antes respondió («Respuesta más rápida») o, sin nada de eso, la primera («Primera de la lista»). Resume calidad, audio, subtítulos, tamaño y respuesta, tiene el foco al abrir y su botón dice «Reproducir» o, con un torrent y el motor apagado, «Activar motor y reproducir». Esa fuente no se repite en la tabla.
2. CA-147.2: La tabla tiene las columnas Calidad, Audio, Subtítulos, Tamaño, Tipo y Respuesta, con títulos y datos centrados y una línea por fuente. Con el motor encendido no está la columna Tipo.
3. CA-147.3: El audio es la bandera y un nombre corto («Latino», «Inglés +1»). Los subtítulos son códigos separados por comas, dos como mucho y «+N». Los tamaños y tiempos usan coma decimal. Lo que no se sabe es «—».
4. CA-147.4: Con audio desconocido la celda es solo un icono de interrogación. Si se puede comprobar, es el botón «Comprobar idioma del audio», con ese texto al pasar el puntero; al comprobar lo dice y, si falla, se puede repetir.
5. CA-147.5: Al pie, fijo, se leen el archivo, el audio y los subtítulos enteros y el addon, semillas y tipo de la fuente enfocada o bajo el puntero o, sin ninguna, de la de la tarjeta; el texto completo del addon se alcanza desplazando.
6. CA-147.6: A 1280×720 en modo Escritorio se ven la tarjeta y al menos cinco filas sin desplazar, y la tabla difumina su borde de abajo mientras quede algo.
7. CA-147.7: La que no respondió va bajo «No respondieron», con «Probar de nuevo» en la columna Respuesta.
8. CA-147.8: Un lector de pantalla oye en cada fila la acción, la calidad, el audio y los subtítulos enteros, el tamaño, las semillas, la respuesta, el addon y la versión.

**Estado.** en curso.

## HU-148: Filtrar por resolución e idioma

Cubre: RF-04.6. Sustituye el botón de CA-66.1 y el orden de su lista.

Sus tres criterios quedan sustituidos por HU-156 (`filtros-de-fuentes`, 2026-12-28).

**Historia.** Como espectador, quiero quedarme con la resolución y el idioma que me sirven.

**Criterios de aceptación.**

1. CA-148.1: Con dos o más resoluciones hay botones «Todas» y uno por resolución presente. Se elige uno y manda en la tarjeta y en la tabla. No se recuerda al cerrar. Las resoluciones menores de 720 comparten «SD» (CA-155.1, AD-206).
2. CA-148.2: A la derecha, el botón de idiomas muestra la bandera y el nombre corto del primero elegido y «+N» con los demás, o «Idiomas» si no hay ninguno. Su nombre accesible los dice enteros.
3. CA-148.3: La lista de idiomas pone primero «Todos los idiomas», destacado y con su cuenta; debajo, bajo «Por idioma», cada uno con casilla, bandera, nombre y cuenta; «Listo» queda abajo. Elegir «Todos» desmarca los demás.

**Estado.** en curso.

## HU-149: Saber que se está buscando

Cubre: RF-04.7. Sustituye el texto «Buscando más fuentes…» de CA-45.1.

**Historia.** Como espectador, quiero saber cuánto falta mientras llegan las fuentes.

**Criterios de aceptación.**

1. CA-149.1: Sin ninguna respuesta, en el sitio de la tarjeta hay ondas, «Buscando fuentes», «0 de N addons respondieron» y una barra con un tramo por addon; debajo, los títulos de la tabla y filas de carga.
2. CA-149.2: Con las primeras fuentes, la cabecera dice «Buscando: X de N addons» y las filas reales van encima de las de carga.
3. CA-149.3: Mientras se busca, la tarjeta solo muestra la fuente recordada; sin ella sigue la espera, para que el botón no cambie bajo el puntero.
4. CA-149.4: Con movimiento reducido las ondas y las filas de carga no se mueven.

**Estado.** en curso.

## HU-150: Entender por qué no hay fuentes

Cubre: RF-04.7.

**Historia.** Como espectador, quiero saber por qué no hay fuentes y qué puedo hacer.

**Criterios de aceptación.**

1. CA-150.1: Sin fuentes, el panel muestra la mascota entre dos pósteres vacíos, sobre un póster amarillo en los tres casos, centrada, con un título, una frase y sus botones.
2. CA-150.2: Si los addons respondieron: «No hay fuentes», cuántos respondieron y que ninguno tiene la película o el episodio, con «Reintentar» e «Ir a Fuentes».
3. CA-150.3: Si ninguno respondió: «Los addons no respondieron», «Revisa tu conexión y vuelve a intentarlo.» y «Reintentar».
4. CA-150.4: Sin addons: «Aún no tienes addons», su explicación y «Ir a Fuentes».

**Estado.** en curso.

## HU-151: Resolver un fallo de la búsqueda

Cubre: RF-04.7. Maqueta aprobada el 2026-12-28.

**Historia.** Como espectador, quiero saber por qué no se pudo buscar y resolverlo desde el panel.

**Criterios de aceptación.**

1. CA-151.1: Sin clave de TMDB, con la clave rechazada o si no se puede leer, el panel dice cuál de las tres cosas pasa con la mascota, un título y una frase, e «Ir a Catálogo» abre Configuración → Catálogo.
2. CA-151.2: Sin conexión u otro fallo al cargar, dice cuál y ofrece «Reintentar», que vuelve a buscar. Si reintentar no sirve, ofrece «Cerrar».
3. CA-151.3: Si los addons no pueden buscar el título: «Título no reconocido», con «Cerrar».

**Estado.** en curso.

## HU-159: Reconocer el idioma y saber si hay subtítulos

Cubre: RF-04.5. Precisa CA-147.3.

**Historia.** Como espectador, quiero que cada idioma tenga su icono y que la tabla distinga «no tiene subtítulos» de «no se sabe».

**Criterios de aceptación.**

1. CA-159.1: Todo audio conocido lleva un icono del mismo ancho antes de su nombre: su bandera o, en un «Español» sin precisar, en «Otro» y en los idiomas sin bandera, un globo. Vale en la tabla, en los filtros y en las prioridades de idioma.
2. CA-159.2: Las banderas se dibujan al tamaño al que se ven: la de Estados Unidos, que es la del inglés, conserva sus franjas y un cantón con estrellas.
3. CA-159.3: Si se comprobó el archivo y no trae subtítulos, la celda dice «No» y la tarjeta «Sin subtítulos»; un lector de pantalla oye «sin subtítulos en el archivo». Si no se sabe, la celda sigue en «—» y no se dice nada (CA-62.5).

**Estado.** aprobada por el usuario (2026-12-28); en curso: CA-159.1 y CA-159.2 implementados (2026-12-28); CA-159.3, pendiente. Decisión [AD-212](decisiones.md#ad-212-un-globo-para-el-idioma-sin-bandera).
