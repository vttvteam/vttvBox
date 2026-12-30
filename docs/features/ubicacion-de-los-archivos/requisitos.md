> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-28
> Modo: new-feature

# Requisitos: ubicación de los archivos

## Funcionales

### RF-31: Ver y elegir dónde se guardan los archivos

Configuración debe mostrar dónde se guardan los datos y dónde lo descargado, y permitir elegir otra carpeta para lo descargado, con una ruta por defecto a la que se puede volver.
Fuente: declaración del usuario (2026-12-24): la aplicación debe mostrar dónde se almacenan las cosas, con cada opción opcional y una ruta por defecto.

### RF-39: Borrar los datos guardados

Configuración debe permitir devolver el perfil activo a sus valores predeterminados y borrar todos los datos de la aplicación, en modo normal o portable y en cualquier sistema.
Fuente: petición del usuario (2026-12-28), que aprobó las dos acciones por separado.

### RF-40: Mostrar lo que ocupa la aplicación

Configuración debe mostrar cuánto espacio ocupa la aplicación en el equipo y en qué se reparte.
Fuente: petición del usuario (2026-12-28): un gráfico en Almacenamiento para saber cuánto consume la aplicación, con perfiles, addons, películas y series.

## No funcionales

### RNF-11.3: La carpeta elegida no pierde archivos ajenos

Refines: RNF-11
Característica ISO/IEC 25010: seguridad física (operación restringida).
La aplicación solo debe borrar archivos dentro de una subcarpeta creada por ella.
Fuente: el motor de torrents borra su carpeta entera al arrancar y al apagarse (AD-34). [inferido]
