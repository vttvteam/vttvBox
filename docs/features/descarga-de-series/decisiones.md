> Estado: aprobado (el usuario delegó la aprobación en el agente el 2026-12-27)
> Última actualización: 2026-12-27
> Modo: new-feature

# Decisiones: descarga de series

Las tomó el asistente el 2026-12-27 por delegación del usuario. Ninguna añade dependencias.

## AD-188: La fuente de cada episodio se decide en `application` antes de descargar

Date: 2026-12-27
Context: la persona elige una fuente y hay que encontrar la de los demás episodios, decir cuánto suman y cuáles faltan.
Alternatives considered:
- A) Una función de `application`, `plan_series`, que recorre los episodios, ordena las fuentes de cada uno por parecido con la elegida y prueba hasta encontrar una que responda. Con el plan completo se añade todo a la cola.
- B) Añadir los episodios sin fuente y buscarla al llegar su turno. Empieza antes, pero no se puede decir el tamaño total ni los que faltan, y la cola tendría que preguntar a los addons.
- C) Descargar solo paquetes de temporada. Deja fuera las series que se ofrecen episodio a episodio.
Decision: A.
- El orden es: la continuación de AD-128, después el mismo idioma, después la resolución más cercana y, a igualdad, el orden de siempre. Se prueban como mucho 6 por episodio y se preparan 3 episodios a la vez.
- Dos episodios no pueden usar el mismo archivo: un torrent sin índice de archivo daría siempre el vídeo más grande.
Consequences: preparar una serie larga tarda y hace muchas preguntas a los addons. Se ve el avance y se puede cancelar.
Status: active

## AD-189: Un episodio es una descarga más, con su temporada y su número

Date: 2026-12-27
Context: la cola, la pausa, la reanudación y la lectura mientras se descarga ya existen para las películas.
Alternatives considered:
- A) Cada episodio es una fila de `downloads` con temporada, número y nombre (migración 19). La serie es solo una forma de agruparlas al enseñarlas.
- B) Una descarga por serie con varios archivos. Obliga a rehacer la cola, el progreso y la lectura.
Decision: A.
- Los archivos se llaman `Título (año) S01E02`, que ordena bien y reconocen otros reproductores. Los subtítulos de cada episodio van en `subtitulos-S01E02.json` y el póster es común.
- Borrar un episodio quita su vídeo y sus subtítulos. El póster y la carpeta se quitan con el último.
- Los episodios se añaden juntos: el espacio se comprueba con la suma, contando lo que falta por bajar de los demás.
- Al ver un episodio descargado, el anterior y el siguiente salen de la lista de descargas y no del catálogo.
Consequences: las películas no cambian. Una serie de cien episodios son cien filas en la base de datos.
Status: active
