> Estado: aprobado por delegación (la usuaria, 2026-12-30: «Termines todos los pendientes y los sin empezar, completamente todos»); queda pendiente su revisión al volver
> Última actualización: 2026-12-30
> Modo: new-feature

# Decisiones: descargar de un toque

## AD-245: Descargar usa el destino por defecto y el panel de antes queda para «Otra versión»

Date: 2026-12-30
Context: AD-232 decide descargar al instante. Hace falta saber adónde va la descarga sin preguntar.
Alternatives considered: preguntar siempre el destino; usar el último destino elegido y, si no hay, «En la aplicación».
Decision: el último destino elegido y, si no hay, «En la aplicación». Para elegir otra fuente y descargarla se usa «Otra versión».
Consequences: el panel «Descargar» de HU-160 deja de abrirse desde la ficha.
Implementación (Marta, 2026-12-30):
- La carpeta elegida se guarda en un ajuste nuevo, y volver a «En la aplicación» solo se puede desde el panel de fuentes. Ese panel se abre si no hay propuesta o si la descarga falla.
- «Descargar temporada» sustituye al diálogo de varias temporadas y a la confirmación del lote. **Contradicción registrada con CA-144.1 y CA-144.2**, que la usuaria revisará.
- El detalle «1080p · Latino» de «Actividad» no sobrevive a un reinicio.
- Con el motor apagado y solo torrents, el menú de un episodio termina en «Ninguna fuente está lista».
Status: active
