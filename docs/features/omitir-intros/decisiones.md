> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-26
> Modo: new-feature

# Decisiones: omitir intros

## AD-145: TheIntroDB da los tiempos de las intros
Date: 2026-12-24
Context: hace falta saber dónde empieza y acaba cada intro, en series y en películas. TheIntroDB lo da por HTTP, sin clave, con el identificador de IMDb.
Options:
- A) Consultar TheIntroDB desde el equipo de la persona, detrás de un puerto de `application`, con un botón.
- B) Leer los capítulos del archivo. Muchos no los traen o no dicen cuál es la intro.
- C) Detectarla comparando el audio de varios episodios. No sirve para películas y obliga a descargar otros episodios.
Decision: A. El usuario eligió el servicio; el asistente propuso el botón y que venga encendido; lo aprobó el 2026-12-24.
Consequences:
- Se pregunta una vez por reproducción, cuando se conoce la duración, que sirve para elegir la versión del vídeo. Salen el identificador de IMDb, la temporada, el episodio y la duración. No salen el perfil, la fuente ni el addon.
- El adaptador va en `infra-meta` y no añade dependencias.
- Los tiempos no se guardan en disco: sus términos solo permiten una caché temporal.
- Los términos (2026-09-20) limitan el uso a aplicaciones no comerciales que llamen desde el equipo de la persona. Un uso comercial exige una licencia escrita.
- Un título sin datos (404) no es un fallo y no deja nota. Cualquier otro error deja una nota en el terminal y nada en pantalla.
- Se descartan las intros de menos de 5 segundos o más de 5 minutos, los límites que publica el servicio.
- Ampliada por AD-172 (2026-12-26): también se leen los créditos.
Status: active

## AD-172: El aviso del siguiente episodio sale con los créditos
Date: 2026-12-26
Context: el usuario pidió que «Siguiente episodio» y «Ver créditos» salgan en cuanto empiezan los créditos (HU-125). AD-130 los dejó en los últimos 15 segundos porque la aplicación no sabía dónde empiezan. TheIntroDB lo dice en la misma respuesta que la intro.
Options:
- A) Mostrar el aviso desde el inicio de los créditos y pasar solo al terminar el vídeo.
- B) Mostrarlo igual y pasar solo a los pocos segundos. Cortaría los créditos y las escenas posteriores.
Decision: A. Mantiene la regla de AD-130 de no cortar el final.
Consequences:
- Modifica AD-130: con créditos conocidos, el aviso es siempre la tarjeta con los dos botones. Sin ellos, nada cambia.
- Amplía AD-145: se leen también los créditos, sin otra consulta ni más datos enviados. El interruptor «Omitir intros» rige las dos cosas.
- Los tiempos son de la comunidad: se descartan los que empiezan antes de la mitad del vídeo o después de su final. Si tras los créditos quedan menos de 30 segundos, se toman como créditos hasta el final.
- Pasar al siguiente durante los créditos marca el episodio como visto, aunque no llegue al 90 %.
- La búsqueda del siguiente empieza 3 minutos antes de los créditos.
- Los términos de TheIntroDB piden, sin exigirlo, nombrar el servicio con su dirección. Pueden exigirlo por escrito. «Acerca de» ya lo cumple.
Status: active
