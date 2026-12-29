> Estado: aprobado (por el usuario el 2026-12-27)
> Última actualización: 2026-12-28
> Modo: new-feature

# Decisiones: descarga de películas

Todas las propuso el asistente y las aprobó el usuario el 2026-12-27, a partir de los requisitos aprobados y del código. Ninguna añade dependencias. [AD-190](../streams-por-torrent/decisiones.md#ad-190-las-descargas-que-pide-la-persona-se-conservan-al-cerrar-el-torrent), ya aprobada, permite conservar los torrents que se piden descargar.

## AD-191: La cola vive en `application` y cada adaptador descarga lo suyo

Date: 2026-12-27
Context: hay dos formas de descargar, torrent y enlace directo, y una sola cola con pausa, espacio y avance.
Alternatives considered:
- A) Un caso de uso `ManageDownloads` en `application`, con la cola y sus estados. `infra-streaming` descarga torrents, `infra-addons` descarga enlaces directos (ya tiene el cliente HTTP y sus reintentos) e `infra-store` guarda el estado y gestiona las carpetas.
- B) Un crate nuevo, `infra-downloads`, con las dos formas. Tendría que compartir el motor de torrents ya encendido o abrir otro, y repetir el cliente HTTP.
- C) Que descargue libmpv (`stream-record`). Va a la velocidad de la reproducción y no sabe continuar.
Decision: A.
Consequences: la cola se prueba sin red ni disco. Crece el puerto de torrents, y los enlaces directos tienen el suyo, `LinkDownloader`, en lugar de ampliar el de streams. La descarga usa un hilo propio, sin ocupar los de imágenes y fichas.
Status: active

## AD-192: Cada torrent que se descarga va en una sesión aparte y a un archivo completo

Date: 2026-12-27
Context: el motor reproduce con una ventana que olvida piezas (AD-78), y `librqbit` comparte un mismo torrent por hash dentro de una sesión. Ver y descargar la misma película chocarían.
Alternatives considered:
- A) Una tercera sesión dentro del mismo motor, como la de las comprobaciones, con un almacenamiento que escribe solo el vídeo elegido en su archivo.
- B) La sesión de reproducción con la caché ampliada al tamaño del vídeo. Quien la reproduzca y la cierre borraría la descarga, y viceversa.
- C) Otro motor. Duplica hilos, y habría que encender y apagar los dos a la vez para respetar el consentimiento.
Decision: A.
- Al continuar se vuelve a leer lo guardado y se comprueba su hash. No se guarda estado del torrent, así que un archivo tocado o a medio escribir se detecta. Las dos piezas de los extremos se pueden volver a pedir.
- Al terminar se quita el torrent de la sesión, con lo que deja de compartir.
- Apagar el motor cierra esta sesión sin borrar sus archivos. La carpeta `torrents` se sigue borrando.
Consequences: continuar una descarga grande tarda lo que se tarde en leer lo ya guardado. Mientras se ve un título y se descarga otro, las dos sesiones se reparten la conexión y los 2 hilos del motor.
Comprobado (2026-12-27, en el equipo de desarrollo, Windows 11 y NTFS): escribir 1 MiB a 2 GB del principio de un archivo normal tardó 21,5 s y ocupó 2 GB de golpe; en un archivo disperso, a 8 GB del principio, tardó 10 ms y ocupó 1 MB. El archivo de la descarga se marca como disperso antes de escribir. Lo hace el almacenamiento en disco de `librqbit`, que ya es público: la descarga lo usa con la ruta del vídeo y descarta lo demás. Al implementarlo (2026-12-27) no hizo falta ampliar el parche de `vendor/`, como se había previsto, e `infra-streaming` sigue sin `unsafe`.
Status: active

## AD-193: El estado va en la base de datos y el vídeo en `download`

Date: 2026-12-27
Context: la descarga debe sobrevivir al cierre. El enlace directo hace falta para continuar y puede contener claves.
Alternatives considered:
- A) Una tabla `downloads` en SQLite (migración 18; la 17 es de los idiomas por perfil, AD-181), sin perfil, con IMDb, título, año, tamaños, destino, estado y fuente. El vídeo, el póster y los subtítulos van en `download/<IMDb>/`.
- B) Un archivo JSON en cada carpeta. Sobrevive a perder la base de datos, pero deja el enlace a la vista en una carpeta que la persona puede copiar o compartir.
Decision: A.
- La fuente se borra de la tabla al terminar o cancelar, y nunca se escribe en el registro.
- La tabla no guarda la pausa ni la espera: al abrir la aplicación, una descarga sin terminar siempre está en pausa. Está completa cuando ya no tiene fuente.
- La extensión final se decide por el contenido del archivo: ni el torrent ni el servidor la aseguran.
- El archivo se llama `.part` hasta estar completo, y entonces se renombra.
- `download` va en la carpeta de datos, no en la de temporales. En Linux y macOS tampoco va en la caché, que el sistema puede limpiar.
- Junto al vídeo van `poster.jpg` y `subtitulos.json`, que lleva el texto, el idioma y el origen de cada subtítulo externo. Se piden al añadir la descarga, cuando hay conexión, y no se reintentan. Se pregunta al servicio de respaldo si falta el idioma de subtítulos de cualquiera de los audios del perfil (AD-181): hasta reproducir no se sabe qué audio trae el vídeo. Lo que va a una carpeta elegida no los lleva.
- «Borrar descarga» quita la carpeta entera. Si el vídeo ya no está en ella, solo se quitan el póster, los subtítulos y la fila: puede que la persona lo haya renombrado ahí mismo.
- Al borrar solo se admite una carpeta con forma de identificador de IMDb (`tt` y cifras) directamente dentro de `download`.
- Al cambiar el modo portable no se mueven las películas, que pueden ocupar cientos de GB: se buscan en la carpeta en uso y, si no están, en la del otro modo.
Consequences: si se pierde la base de datos, los archivos quedan en el disco pero no aparecen en «Descargas». Lo mismo pasa con «Borrar todos los datos» (HU-136) si no se marca borrar también las descargas (AD-184). «Espacio en disco» la cuenta en «Descargas» (CA-137.8), y las que no terminaron se borran siempre (CA-136.10). En un equipo distinto, el modo portable solo ve las películas que están junto a la aplicación.
Status: active

## AD-194: El reproductor lee los archivos locales a través de la aplicación

Date: 2026-12-27
Context: libmpv solo acepta `http` y `https`, a propósito: `file://` permitiría a un contenido externo abrir archivos personales.
Alternatives considered:
- A) Una fuente de lectura (`MediaSource`) sobre el archivo, por el mismo camino que ya usan los torrents.
- B) Admitir `file://` en libmpv. Es menos código, pero abre la puerta que hoy está cerrada.
Decision: A.
- Mientras se descarga, la misma fuente lee del `.part` y espera por lo que falta. En un torrent, la posición de lectura decide qué piezas se piden primero. En un enlace directo, la descarga es seguida y solo se puede leer hasta lo recibido.
- Al completarse, la fuente sigue leyendo del archivo sin depender del torrent. Así se deja de compartir aunque se esté viendo.
- Los subtítulos guardados se añaden como los externos de hoy.
- En un enlace directo, los saltos llegan hasta 15 segundos antes de lo recibido, calculado por tamaño. La proporción entre bytes y minutos no es exacta, y sin ese margen un salto podría quedarse esperando.
- Un MP4 con el índice detrás del vídeo no se abre hasta terminar: se sabe leyendo sus primeras cajas.
- Un MKV guarda su índice al final, y el reproductor lo busca al cambiar de pista. Si aún no ha llegado, la última quincuagésima parte del archivo se lee como vacía: el reproductor sigue sin índice y salta leyendo el archivo. Esperarla dejaba el vídeo parado hasta el final de la descarga (visto el 2026-12-27).
Consequences: no cambia la lista de protocolos de libmpv. Comprobado (2026-12-27, Windows 11): un archivo abierto para leer y escribir se puede renombrar, y la lectura abierta sigue, si todas las aperturas comparten el borrado, que es lo que hace `std::fs::File`. Se renombra al terminar, aunque se esté viendo.
Status: active

## AD-195: La prueba de una fuente dice también su tamaño y si es HLS

Date: 2026-12-27
Context: HU-140 pide el tamaño exacto y apartar HLS. La prueba de HU-122 ya abre cada fuente, pero solo devuelve cuánto tardó.
Alternatives considered:
- A) Ampliar esa prueba. En un torrent, el tamaño es el del archivo elegido. En un enlace directo, el de `Content-Range` o `Content-Length`. HLS se reconoce por el tipo de contenido o por `#EXTM3U` al principio.
- B) Una segunda petición solo para el tamaño. Gasta otra petición por fuente, y algunos servicios las limitan.
- C) El tamaño del texto del addon. No es exacto.
Decision: A.
Consequences: cambia el resultado de `answers` en los dos puertos y quien lo usa hoy, la lista de Reproducir, que no cambia para la persona. El panel de descarga comparte las filas y la prueba con el de Reproducir.
Status: active

## AD-213: La descarga usa el panel de «Elegir fuente» con filtros propios

Date: 2026-12-28
Context: el usuario pidió que descargar reutilice «Elegir fuente». Observado en su aplicación: de las 20 primeras de la lista general respondieron 7 y ninguna tenía audio en español. El rediseño quitó además el botón «Activar» que pide CA-140.7.
Alternatives considered:
- A) El mismo panel, con todos los idiomas al empezar y filtros que se olvidan al cerrar.
- B) El mismo panel con los filtros guardados del perfil. Oculta alternativas, y filtrar una descarga cambiaría la próxima reproducción.
- C) Dejar el panel de descarga aparte. Es lo que el usuario pidió cambiar.
Decision: A, aprobada por el usuario (2026-12-28).
Consequences: cambia CA-140.2, que no tenía filtro de idioma. La lista sigue mostrando solo las que responden (cambiado por AD-226).
Status: active

## AD-226: «Descargar» muestra la lista entera y reutiliza lo que ya se sabe

Date: 2026-12-29
Context: el usuario encontró «Descargar» demasiado lento frente a «Elegir fuente». Observado en la aplicación con sus addons: a los 40 segundos el panel seguía vacío, porque escondía cada fuente hasta que respondía, esperaba a todos los addons antes de probar y repetía la búsqueda y las pruebas en cada apertura.
Alternatives considered:
- A) Mostrar todas, probar desde el primer addon y conservar en memoria la lista y las pruebas buenas mientras se siga en la ficha.
- B) Seguir escondiendo las que no han respondido y solo conservar lo ya probado. La primera apertura seguiría vacía.
- C) Guardar además los resultados en disco. Las direcciones directas caducan y las semillas cambian.
Decision: A, aprobada por el usuario (2026-12-29).
Consequences: «Probar más» desaparece (el usuario, 2026-12-29): quedaba tras cientos de filas y ya no hace falta para elegir. Cambia CA-140.3, CA-140.4, CA-160.4, CA-160.5 y CA-160.7, y de CA-158.1 que se espere a todos los addons, también en «Elegir fuente». Se puede elegir una fuente que después no responda: un enlace directo se comprueba al guardarlo y un torrent falla en la cola. De un torrent sin probar, el tamaño real se conoce al empezar; antes se usa el que anuncia el addon para saber si cabe. Lo conservado vale 10 minutos, el mismo plazo que una dirección ya encontrada (CA-81.1), y se pierde al salir de la ficha.
Status: active
