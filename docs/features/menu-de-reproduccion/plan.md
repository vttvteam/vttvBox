> Estado: aprobado el 2026-12-27
> Última actualización: 2026-12-27
> Modo: new-feature

# Plan: menú de reproducción

## Orden

1. HU-127 y HU-128. Comprobar navegación, pistas, estadísticas y convivencia con intro y siguiente episodio.
2. HU-129. Probar con vídeo de una sola calidad, patrón de imagen y HLS multivariante autorizado.
3. HU-130. Comparar transferencia y caché con una fuente controlada y consentimiento explícito. Probar también fuentes directas.

El selector de fuente de la maqueta sirve para pruebas. La aplicación toma la fuente en reproducción. Quedan para otra entrega los ajustes globales avanzados de red y la ventana flotante.

## Siguiente paso

Requisitos e historias aprobados el 2026-12-27. Arquitectura aprobada. Implementación local. Las cuatro historias siguen abiertas.

- HU-127 y HU-128. En la aplicación, revisar con el usuario la apariencia y recorrer con mando y teclado el menú completo en ventana pequeña. Probar una serie con pistas internas y subtítulos externos, intro y siguiente episodio.
- HU-129. Contrastar la tarjeta con un vídeo HDR y otro SDR, comprobar el recorte con una carta de ajuste y cotejar las etiquetas de velocidad y calidad con los cambios ya observados en libmpv.
- HU-130. En una red de prueba con dos torrents distintos, medir caudal sostenido por dirección, ocupación de caché y segundos de búfer después de buscar. Cambiar a una fuente directa y comprobar que el motor no arranca.
- Ejecutar las puertas de seguridad con cargo-deny y cargo-audit, ausentes en este equipo. No se han realizado pruebas de cobertura.

## Pruebas de HU-131

Se comprobaron dos perfiles tras reabrir SQLite y el inicio del medio siguiente con libmpv. Falta revisar los idiomas, los límites en ambos formularios, el foco y la presentación de Torrent en la aplicación. Para volver al ejecutable anterior hay que conservar una copia de la base previa a la migración 16.
