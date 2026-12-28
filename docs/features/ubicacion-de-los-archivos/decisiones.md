> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-28
> Modo: new-feature

# Decisiones: ubicación de los archivos

## AD-143: Lo descargado va siempre en una subcarpeta propia y marcada
Date: 2026-12-24
Context: el motor de torrents borra su carpeta entera y la caché de imágenes borra lo que no reconoce. En una carpeta elegida por la persona, eso borraría archivos suyos.
Options:
- A) Usar siempre `vttvBox-descargas` dentro de la carpeta elegida, con un archivo que la identifica. Sin ese archivo no se usa.
- B) Aceptar solo carpetas vacías. Más tarde se podrían guardar otros archivos en ella.
- C) Cambiar el motor y la caché para que borren archivo por archivo. Es más código y un fallo volvería a borrar archivos ajenos.
Decision: A (elegida por el asistente con el trabajo delegado por el usuario).
Consequences: la elección se guarda en la base de datos y se aplica al volver a abrir. El último Inicio, que ocupa unos KB, se queda en la carpeta por defecto. Las imágenes de la carpeta anterior se borran al cambiar y se vuelven a descargar.
Status: active

## AD-146: El espacio para imágenes se elige en Almacenamiento
Date: 2026-12-24
Context: HU-49 puso el control en Catálogo cuando no existía la sección Almacenamiento. El usuario pidió moverlo.
Decision: el control vive solo en Almacenamiento, en el grupo de archivos temporales. El caso de uso, las opciones y la clave guardada no cambian.
Consequences: sustituye la ubicación de CA-49.5. Lo elegido antes se conserva.
Status: active

## AD-184: El borrado total se hace al arrancar y una sola vez
Date: 2026-12-28
Context: con la aplicación abierta, la base de datos, las imágenes y el vídeo temporal están en uso, y en Windows un archivo abierto no se puede borrar.
Options:
- A) Anotar la petición en la base de datos, reiniciar y borrar antes de abrir nada, como el cambio de modo (AD-142).
- B) Vaciar las tablas con la aplicación abierta. Quedarían los archivos, las copias anteriores y el estado en memoria.
- C) Borrar la carpeta entera. Se llevaría archivos ajenos que alguien guardara en ella (RNF-11.3).
Decision: A (propuesta por el asistente y aprobada por el usuario el 2026-12-28).
Consequences:
- La petición desaparece con la base de datos, o se retira si esta no se puede borrar. Un fallo no puede repetir el borrado en otro arranque sobre datos nuevos; hay que pedirlo otra vez. Con un archivo aparte, uno que no se dejara quitar lo repetiría.
- La base de datos se borra primero. Si no se puede, no se toca nada más.
- Se borran solo los nombres de archivo y carpeta que crea la aplicación. Los que no se dejen borrar se nombran en Almacenamiento, porque sus rutas ya no constan en ningún sitio para reintentarlo.
- En Linux y macOS otra ventana abierta no impide borrar: lo que esa ventana guarde después se pierde.
- Revisión del 2026-12-28, pedida por el usuario: la lista de descargas sin terminar se lee antes de borrar la base de datos, y sus archivos se borran siempre. Lo terminado solo se borra si se marca la casilla.
- Un cambio de modo pedido y sin aplicar se cancela.
- La clave de TMDB se quita al confirmar, antes de reiniciar. Es una sola por cuenta del sistema: también deja de estar para otra copia de vttvBox del mismo equipo.
- Lo descargado en un disco que no está conectado se queda en él, y el diálogo lo dice.
- Las películas y series descargadas (AD-193) se conservan salvo que se marque su casilla, que empieza siempre sin marcar porque pueden costar horas de descarga (pedido por el usuario el 2026-12-28). Al marcarla se borran las carpetas con un id de IMDb dentro de `download`, con todo su contenido, también las que ya no estén en la lista. Las guardadas en una carpeta elegida y las del otro modo no se borran nunca.
- Restablecer un perfil es una transacción de la base de datos y no necesita reiniciar. Los datos comunes a los perfiles, como los idiomas comprobados de cada fuente, se conservan.
Status: active

## AD-185: El espacio se mide por archivos y lo guardado se cuenta
Date: 2026-12-28
Context: el usuario pidió ver cuánto consumen perfiles, addons, películas y series. La aplicación no guarda películas ni series, solo sus imágenes y el vídeo temporal de los torrents. Los perfiles, los addons, la biblioteca y el progreso comparten una base de datos de unos KB.
Options:
- A) Medir los archivos en cuatro partes (aplicación, imágenes, vídeo temporal y datos) y mostrar perfiles, addons, películas y series como cantidades.
- B) Repartir el peso de la base de datos entre sus tablas. Serían partes de unos KB, invisibles junto a los MB del resto.
- C) Separar las imágenes de películas y de series. Exige cambiar cómo se guardan y volver a descargar las que hay.
Decision: A (propuesta por el asistente y aprobada por el usuario el 2026-12-28 con la maqueta).
Consequences:
- «Aplicación» son el ejecutable y la biblioteca del reproductor si está junto a él. La biblioteca instalada en el sistema no cuenta.
- «Datos» incluye las copias anteriores de la base de datos, el último Inicio y los datos que queden en la carpeta del otro modo. Las cantidades son solo de los datos en uso.
- Los archivos ajenos no cuentan, ni unas marcas propias de unos bytes.
- Se mide recorriendo el disco al entrar, no de forma continua.
- Los tamaños usan 1 MB = 1024 KB, como el límite de imágenes.
- Cambia lo que el plan dejaba fuera: «Mostrar cuánto ocupa cada carpeta».
- Revisión del 2026-12-28, pedida por el usuario: desde RF-41 la aplicación sí guarda películas y series, y «Descargas» es una quinta parte. Suma las carpetas con identificador de IMDb de los dos modos, porque la lista enseña las de ambos.
Status: active

## AD-186: Cada disco se lee con fs4 y se distingue por el sistema
Date: 2026-12-28
Context: el total de la aplicación necesita la capacidad del disco como referencia, y el programa, los datos y los archivos temporales pueden estar en discos distintos. La biblioteca estándar no da la capacidad.
Options:
- A) `fs4`, que ya usa el motor de torrents para el espacio libre (AD-78), también en `infra-store`.
- B) `sysinfo`, que lista todos los discos. Es más grande y no hace falta: solo interesan los que usa la aplicación.
- C) Llamar al sistema directamente. Exige `unsafe`, que no se permite en ese crate.
Decision: A (elegida por el asistente para una petición directa del usuario).
Consequences:
- No entra ninguna biblioteca nueva en la aplicación.
- En Windows el disco se nombra por su letra o su recurso compartido; en Linux y macOS, por la carpeta donde está montado. En macOS las partes del disco del sistema se muestran como `/`.
- «Libre» es lo disponible para la cuenta que usa la aplicación, y «Otros archivos», lo que resta de la capacidad.
Status: active
