> Estado: borrador (ampliación del alcance aprobado el 2026-12-24)
> Última actualización: 2026-12-27
> Modo: new-feature

# Requisitos: auditoría de seguridad

Una revisión manual con la skill `cloudflare/security-audit-skill` antes de la primera versión. Sus hallazgos son pistas que hay que confirmar.

## Alcance de la auditoría

Evaluar Windows, Linux, macOS, Android y Android TV por separado. Excluir iOS y iPadOS. El alcance incluye la aplicación y el tratamiento de contenido externo, desde la recepción hasta la reproducción, el almacenamiento y la eliminación de temporales.

Cubrir addons, metadatos e imágenes, subtítulos, torrents, importaciones JSON y vídeo. Incluir las referencias secundarias de listas HLS y las pistas integradas. Aplicar el [modelo de amenazas](../../threat-model.md) a cada entrada.

## No funcionales

[RNF-17 — Sin vulnerabilidades graves conocidas al publicar](../../02-requisitos.md#rnf-17-sin-vulnerabilidades-graves-conocidas-al-publicar)

Característica ISO/IEC 25010: seguridad (resistencia).
Una versión no debe publicarse con vulnerabilidades confirmadas de gravedad alta o crítica sin corregir. Recogido en `docs/02-requisitos.md`.
Fuente: propuesta del asistente a partir de la skill que pidió el usuario (2026-12-24).

### RNF-17.1: Cobertura del aislamiento por plataforma

Característica ISO/IEC 25010: seguridad (confidencialidad, integridad y resistencia).
El informe debe identificar, por plataforma y entrada, qué componente procesa los datos, con qué permisos y qué controles se pudieron observar. Distinguir la protección del equipo de la protección de perfiles, historial y credenciales dentro de la aplicación. Registrar por separado los límites de recursos y el efecto de un fallo sobre la interfaz.

Fuente: solicitud del usuario del 2026-12-27. Esta ampliación cubre la evaluación y la recomendación. La implementación del aislamiento requiere otra aprobación.
