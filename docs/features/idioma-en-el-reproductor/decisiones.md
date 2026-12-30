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
Status: active
