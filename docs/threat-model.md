> Estado: borrador
> Última actualización: 2026-12-27
> Modo: new-feature

# Threat model: vttvBox
<!-- threat-model-format: 1 -->

## System

HU-90 · 2026-12-27 · revisión documental de `9c8568a`.
vttvBox reproduce contenido de terceros en el escritorio. Primer destino: Windows x86_64.
GPUI, el núcleo, libmpv y el motor opcional de torrents comparten proceso (AD-11 y AD-34).
Los controles citados describen el código. Su eficacia en ejecución queda por comprobar.

## Principals

- P1 Persona local. Elige archivos, proveedores y contenido y autoriza los torrents.
- P2 Proveedor externo o par remoto. Controla respuestas, enlaces y bytes. No recibe autoridad sobre el equipo.
- P3 Autor de un archivo importado. Elegir su archivo no implica confiar en sus instrucciones.

## Assets

- A1 Archivos personales, perfiles, historial y claves de acceso.
- A2 Integridad del equipo y de la instalación, acceso a servicios locales y de red.
- A3 Disponibilidad de la interfaz, memoria, CPU y disco.

## Wanted

- W1 Lecturas, escrituras, ejecución o conexiones ajenas a la operación elegida. Where: S1–S6. Why: proteger A1 y A2.
- W2 Pérdida de control de la aplicación o consumo sin límite por contenido externo. Where: S1–S6. Why: proteger A3.

## Not wanted

- N1 Administración interna de proveedores y equipos de terceros. Reason: la revisión cubre el cliente y sus intercambios. Source: `docs/01-alcance.md`.
- N2 Compromiso previo del sistema operativo por un administrador local. Reason: supuesto de partida de HU-90. Se incluye cualquier efecto causado por el contenido recibido.

## Validation

- V1 Registrar revisión, entrada, autorización esperada, operación observada y activo afectado. Una opción de configuración por sí sola no demuestra contención ni una vulnerabilidad.
- V2 Usar datos sintéticos, archivos señuelo y servicios de prueba en un entorno desechable. Observar recursos y accesos del proceso. Mantener los detalles sensibles en el informe privado (HU-91).

## Surfaces

### S1 Addons
- paths: `crates/infra-addons/**`, `crates/application/src/addons.rs`
- reached by: P2
- input: manifiestos y respuestas de fuentes.
- invariants:
  - I1 Limitar el cuerpo leído a 1 MiB. Enforced: `crates/infra-addons/src/lib.rs` `MAX_BODY`.
- sinks: consultas externas y análisis de respuestas que consumen memoria (A2, A3).

### S2 Metadatos
- paths: `crates/infra-meta/**`
- reached by: P2
- input: fichas y tiempos de reproducción.
- invariants:
  - I2 Limitar a 2 MiB el cuerpo que lee el cliente HTTP de metadatos. Enforced: `crates/infra-meta/src/http.rs` `MAX_BODY`.
- sinks: consultas autenticadas y carga del catálogo en memoria (A1, A3).

### S3 Subtítulos
- paths: `crates/infra-player/**`, `crates/infra-addons/**`
- reached by: P2
- input: direcciones y pistas de texto externas.
- invariants:
  - I3 Desactivar la búsqueda automática de archivos vecinos. Enforced: `crates/infra-player/src/lib.rs` `OPTIONS` (sub-auto).
- sinks: apertura y renderizado de pistas en libmpv, con riesgo para archivos locales y disponibilidad (A1, A3).

### S4 Torrents
- paths: `crates/infra-streaming/**`, `crates/infra-media/**`, `crates/application/src/torrents.rs`
- reached by: P2
- input: pares, metadatos y bloques de archivos.
- invariants:
  - I4 Desactivar el descubrimiento de servicios locales. Enforced: `crates/infra-streaming/src/lib.rs` `session_options` (disable_local_service_discovery).
- sinks: tráfico de red y almacenamiento de bloques (A2, A3).

### S5 Archivos importados
- paths: `crates/infra-store/src/backup.rs`, `crates/application/src/addons.rs`
- reached by: P1, P3
- input: lista JSON de addons elegida por la persona.
- invariants:
  - I5 Comprobar consentimiento y rechazar archivos de más de 1 MiB. Enforced: `crates/application/src/addons.rs` `import` y `crates/infra-store/src/backup.rs` `JsonAddons::read`.
- sinks: persistencia de proveedores y consultas a sus direcciones, que pueden contener claves (A1, A2).

### S6 Vídeo
- paths: `crates/infra-player/**`, `crates/ui-gpui/**`
- reached by: P2
- input: listas HLS, segmentos, contenedores y pistas audiovisuales.
- invariants:
  - I6 Desactivar la carga automática de scripts y configuración personal. Enforced: `crates/infra-player/src/lib.rs` `OPTIONS` (load-scripts, config).
- sinks: apertura de medios y decodificación nativa en el proceso que gestiona los perfiles (A1, A2, A3).
