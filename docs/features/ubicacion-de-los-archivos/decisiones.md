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
- Un cambio de modo pedido y sin aplicar se cancela.
- La clave de TMDB se quita al confirmar, antes de reiniciar. Es una sola por cuenta del sistema: también deja de estar para otra copia de vttvBox del mismo equipo.
- Lo descargado en un disco que no está conectado se queda en él, y el diálogo lo dice.
- Restablecer un perfil es una transacción de la base de datos y no necesita reiniciar. Los datos comunes a los perfiles, como los idiomas comprobados de cada fuente, se conservan.
Status: active
