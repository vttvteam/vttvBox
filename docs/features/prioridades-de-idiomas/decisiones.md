> Estado: aprobado el 2026-12-27
> Última actualización: 2026-12-27
> Modo: new-feature

# Decisiones de idiomas por perfil

## AD-181: Ordenar audios con subtítulos propios

Date: 2026-12-27
Context: CA-64.1 y CA-66.8 ofrecían un audio y una selección limitada.
Alternatives considered:
- A) Una lista global de subtítulos.
- B) Una pareja de subtítulos opcionales por audio.
Decision: B, aprobada el 2026-12-27. La lista ordenada sustituye la elección única y «Más idiomas». El simulador solo pertenece a la maqueta.
Consequences:
- Se conserva la primera preferencia anterior y se amplía el almacenamiento local. La selección depende de las pistas disponibles. El filtro manual de fuentes permanece independiente.
- El puerto del reproductor recibe las preferencias antes de abrir el medio. Se usa el punto de selección de AD-100. Si hay dos variantes de español explícitas se respeta el orden y se acepta una etiqueta genérica.
- SQLite mantiene las columnas del primer audio y sus subtítulos. Una columna guarda la alternativa y otra guarda las filas adicionales como JSON tipado. Una sola sentencia guarda el nombre y los cuatro campos para que un fallo no deje un alta o cambio de nombre parcial.
- Revisión de HU-131 y HU-133. La ubicación de CA-131.1 se sustituye por las secciones existentes. Perfiles comparte el editor de prioridades y guarda cada cambio del perfil activo. Fuentes agrupa límites y motor. Vídeo contiene los valores de reproducción en todos los sistemas. Solo Windows muestra la ruta de vídeo de CA-120.6. Se conserva el interruptor global de General.
- Los iconos locales proceden de [flag-icons 7.10.0](https://github.com/lipis/flag-icons/tree/v7.10.0) con licencia MIT incluida. México representa el español latino como en la maqueta. La etiqueta «Taiwanés» corresponde a nan, sin equipararla a todo el chino de Taiwán.
- El primer perfil sigue siendo la pantalla inicial obligatoria (CA-23.1). Cancelar o volver se ofrece cuando existe una pantalla anterior.
- Revisión de HU-133 con la captura del usuario. La fila reutiliza los botones de icono del historial, con lápiz, flechas y papelera. Solo se ofrecen movimientos posibles. El nombre del idioma tiene mayor peso que los subtítulos.
- HU-133. Subtítulos y alternativa ocupan filas con etiquetas alineadas. Añadir idioma es una acción secundaria de la lista. Crear y entrar cierra el formulario a la derecha.
- HU-133, a petición del usuario el 2026-12-28. La búsqueda de idiomas usa el teclado en pantalla de Buscar (AD-66), sin «123», en lugar de uno propio. La lista tiene alto fijo: si el diálogo encogiera al filtrar, las teclas se moverían bajo el puntero.
Status: active
