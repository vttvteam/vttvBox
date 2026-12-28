> Estado: aprobado (el usuario delegó la aprobación en el agente el 2026-12-27)
> Última actualización: 2026-12-27
> Modo: new-feature

# Requisitos: descarga de series

Segundo corte de RF-41. Las películas ya se descargan (`descarga-de-peliculas`); aquí van las series, enteras o por temporadas.

## Funcionales

### RF-41.6: Descargar una serie de una vez

Refines: RF-41
La persona debe poder descargar todos los episodios emitidos de una serie, o los de las temporadas que elija, tras elegir la fuente una sola vez. Antes de empezar debe conocer el tamaño total y qué episodios faltan.
Fuente: petición del usuario (2026-12-27). Elegir temporadas, usar en cada episodio la fuente más parecida que responda y avisar de los que falten los propuso el asistente y los aprobó el usuario.

### RF-41.7: Guardar la serie en su carpeta

Refines: RF-41
Una serie solo se guarda dentro de la aplicación. Todos sus episodios van en la carpeta con su identificador de IMDb, dentro de `download`.
Fuente: petición del usuario (2026-12-27).

### RF-41.8: Controlar y ver la serie desde Biblioteca

Refines: RF-41
La persona debe poder ver en Biblioteca el avance de la serie, pausarla, reanudarla y borrarla entera o por episodios, y reproducir sin conexión los episodios terminados.
Fuente: petición del usuario (2026-12-27). [inferido: agrupar los episodios en una fila por serie y pasar al siguiente episodio descargado]
