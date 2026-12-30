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
- «Descargar temporada» sustituye al diálogo de varias temporadas y a la confirmación del lote. **Contradicción registrada con CA-144.1 a CA-144.5** (se mantiene la descarga directa por AD-232; si no cabe, se avisa), que la usuaria revisará.
- El detalle «1080p · Latino» de «Actividad» no sobrevive a un reinicio.
- Con el motor apagado y solo torrents, el menú de un episodio termina en «Ninguna fuente está lista».
- Revisión de dd6af5c (12 hallazgos), aplicada por Nico el 2026-12-30, cada uno con su prueba de regresión:
  - las listas HLS ya comprobadas no se guardan como archivo;
  - dos pulsaciones no preparan dos veces la misma descarga;
  - el espacio se reserva por volumen;
  - si falla la carpeta, la temporada conserva su plan y deja reintentar;
  - los episodios con solo torrents y «Reanudar todo» piden el consentimiento;
  - «Actividad» se ve durante la reproducción y devuelve bien el foco;
  - la calidad y el audio elegidos se guardan en SQLite (migración 20, `downloads.detail`, columna nueva que admite nulos).
Status: active
