> Estado: borrador (ampliación del plan aprobado el 2026-12-24)
> Última actualización: 2026-12-27
> Modo: new-feature

# Plan: auditoría de seguridad

## Orden

1. HU-90 verificada el 2026-12-27. Revisar el [modelo de amenazas](../../threat-model.md) al cambiar el proceso de reproducción (AD-173, propuesta).
2. HU-91 y HU-126 sobre la misma revisión, con el código de la primera versión casi cerrado. Registrar por separado cada sistema y dispositivo. Si falta una compilación, un dispositivo o un entorno aislado, dejar la comprobación en `blocked` e indicar cómo retomarla.
3. Revisar AD-173 con los resultados. Decidir por plataforma qué alternativa merece una prueba de viabilidad. Mantener abierta cualquier garantía pendiente de observación.
4. HU-92 para los hallazgos confirmados. Planificar aparte los cambios de arquitectura y sus pruebas.

## Coste y entorno

- Antes de ejecutar, actualizar la estimación de tiempo y coste de la skill y acordar la cuenta, el uso de agentes y las consultas externas sobre dependencias.
- Preparar entornos desechables con datos ficticios y medios de prueba autorizados. Registrar versión del sistema, arquitectura, dispositivo y backend gráfico. Una revisión de código no demuestra el aislamiento en ejecución.

## Pendiente de decidir

- Quién paga la ejecución y con qué cuenta.
- Dónde se guardan los informes. Propuesta: avisos de seguridad privados de GitHub.

## Autorización

El 2026-12-27 el usuario pidió únicamente redactar la ampliación. Quedan pendientes la autorización de la auditoría, las pruebas de viabilidad y cualquier implementación.
