> Estado: aprobado por delegación (la usuaria, 2026-12-30: «Termines todos los pendientes y los sin empezar, completamente todos»); queda pendiente su revisión al volver
> Última actualización: 2026-12-30
> Modo: new-feature

# Decisiones: el idioma en el reproductor

## AD-247: Cambiar de fuente sin perder el minuto

Date: 2026-12-30
Context: AD-231 pide cambiar de idioma desde el reproductor aunque el archivo no lo tenga, una capacidad nueva.
Alternatives considered: mandar a «Otra versión» desde la ficha; recargar la nueva fuente en mpv con la posición de inicio actual (`loadfile` con `start`).
Decision: recargar en el mismo reproductor con la posición actual. Las fuentes candidatas son las que la ficha ya encontró, sin buscar otra vez. Si falla, se vuelve a la anterior.
Consequences: el cambio corta un momento. Los subtítulos externos y las preferencias se vuelven a aplicar. No funciona sin conexión.
Implementación (Lucas, 2026-12-30):
- El puerto gana `load_at(&self, url: &str, at: Option<f64>) -> Result<u64, PlayerError>` y `load_source_at(source, at)`, que sustituyen al `start_next_at` inicial (revisión de 3a796ba). Cada carga devuelve un identificador y los eventos de cargas viejas se descartan.
- Si en 30 s la nueva fuente no responde, se vuelve a la anterior. La nueva empieza con el audio elegido.
- No se ofrecen fuentes caídas ni sin semillas.
- En TV, el panel ocupa toda la altura.
- El estilo «Predeterminado» es el de Configuración y, si se cambia, «Personalizado».
- Diferencias con la maqueta: sigue el botón «Ajustes», en lugar de botones separados de Audio y Subtítulos; «Más idiomas» se oculta si no queda ninguno; al reproducir una descarga no se ofrecen otras fuentes; durante el cambio el fondo queda negro.
Revisión de 3a796ba (10 hallazgos), aplicada por Nico el 2026-12-30:
- el progreso no cambia hasta confirmar la nueva fuente a ±2 s;
- la vuelta atrás tiene su propio plazo de 30 s y recupera el audio elegido a mano;
- no se pueden lanzar dos cambios a la vez;
- una pista sin etiqueta toma el nombre del idioma que declara la fuente, y ese idioma ya no se ofrece como «otra fuente».
Pendiente: CA-191.2 (no existe una búsqueda manual de subtítulos).
Status: active
