> Estado: propuesto (el usuario eligió el comportamiento el 2026-12-24; falta que apruebe los documentos)
> Última actualización: 2026-12-28
> Modo: new-feature

# Decisiones: prueba de fuentes

## AD-164: Probar una fuente es recibir su principio
Date: 2026-12-24
Context: el usuario pidió probar las 10 primeras fuentes descargando 15 MB de cada una y quitar de la lista las que no entreguen nada. También pidió que se le preguntara antes si había otra forma.
Options:
- A) Recibir los primeros datos, con un plazo.
- B) Descargar 15 MB. Da una idea de la velocidad, pero gasta hasta 150 MB por lista, y una fuente lenta y válida puede no llegar a tiempo.
Decision: A, elegida por el usuario entre las opciones del asistente. También eligió que las que fallan pasen a un grupo al final en lugar de desaparecer y que la opción empiece apagada.
Consequences:
- Orden: el usuario eligió primero conservar el de los filtros y, al verlo en uso el mismo día, pidió ir de la más rápida a la más lenta. La rapidez pesa más que las semillas y que la variante exacta del español, pero no saca una fuente de su grupo de idioma.
- En un torrent se usa la sesión aparte de AD-106 y la misma lectura da el idioma. Las pruebas y las comprobaciones de idioma comparten las 5 a la vez, porque en el motor la espera gastaría el plazo. Lo mínimo que entrega un torrent es una pieza entera.
- En un enlace directo se pide solo el principio (`Range`) y se lee el primer trozo. Hasta ahora los enlaces directos no se tocaban antes de elegirlos: su servidor ve la dirección IP del equipo, y por eso la opción empieza apagada y su texto lo dice.
- El aviso del motor de torrents menciona también esta prueba.
- Plazos: empezó en 15 segundos y el usuario vio que algunas fuentes lentas se daban por muertas. Ahora un torrent del que nadie da el contenido se descarta a los 20 segundos, y el que lo da tiene hasta 45 en total. Así las muertas no ocupan turno tanto como las lentas. Un enlace directo tiene 30.
- Recursos: las comprobaciones abren como mucho 50 conexiones por torrent en lugar de 128, también las de idioma, y las pistas se esperan 10 segundos como mucho tras la respuesta. Buscar el contenido del torrent sigue abriendo hasta 128: ese tope es fijo en `librqbit`. No se ha medido el ahorro.
- La cantidad la elige la persona, hasta 99 (petición del usuario del mismo día). Van de 5 en 5, así que 99 fuentes que no respondan tardan unos 7 minutos. Con el mando no se puede escribir en el campo; «Default» sí se alcanza.
- El resultado no se guarda en el dispositivo: una fuente que hoy no responde puede hacerlo mañana.
Status: active

## AD-170: Las que no cargan se pueden quedar tras las probadas
Date: 2026-12-26
Context: el usuario pidió una opción para que las fuentes que no cargan no acaben al final de una lista de cientos.
Options:
- A) Apagada, van detrás de las probadas y antes de las que no se probaron.
- B) Apagada, van al final de su grupo de idioma. Con «Todas», ese final es el de la lista entera.
- C) Apagada, no se mueven. Estorban entre las que sí cargan.
- D) Encendida, se ocultan. Se pierden las que solo iban lentas.
Decision: A, y encendida conserva lo de AD-164, sin ocultarlas. Lo eligió el usuario entre las opciones del asistente. Que empiece encendida y el nombre corto los propuso el asistente y el usuario los aceptó.
Consequences:
- Nadie nota un cambio al actualizar.
- Apagada, la última fuente usada pierde el primer puesto si no responde: ahí iría el foco y no arrancaría.
- Mientras quedan pruebas, las que se están probando van antes que las que fallaron.
Status: active

## AD-211: El número elegido son respuestas y no intentos
Date: 2026-12-28
Context: el usuario vio la tabla sin tiempos ni subtítulos. Observado en su aplicación, con el motor encendido y sus addons: de 457 fuentes en latino se probaron 10, casi todas con pocas semillas, y respondieron 2. Una de 258 semillas que solo dice «español» no se probó. Al ordenar por semillas no se eligió de nuevo.
Options:
- A) Probar hasta que respondan las pedidas, con un máximo de 40 intentos, empezando por las de más semillas.
- B) Subir el número de 10 a 40. Contacta siempre con 40 torrents, aunque los primeros respondan.
- C) Probar solo las filas a la vista. Al desplazar se abrirían pruebas sin fin.
Decision: A, aprobada por el usuario (2026-12-28).
Consequences:
- Si casi nada responde se contacta con hasta 40 torrents en lugar de 10. A 5 a la vez y 20 segundos por torrent muerto, son hasta unos 3 minutos.
- Mientras ninguna falle, se prueban justo las que faltan. Desde el primer fallo se prueban 5 a la vez, y pueden responder hasta 4 más de las pedidas.
- Lo elegido hasta ahora en el ajuste se conserva y pasa a contar respuestas.
- Las que se prueban suben bajo las que respondieron (2026-12-29). En la aplicación del usuario quedaban fuera de la vista y la tabla solo mostraba «—».
- Lo que no se ha probado queda vacío (2026-12-29). Al usuario le confundía el «—» junto a los bloques de carga. Se descartó un icono: se repetiría en cientos de filas.
Status: active
