> Estado: borrador
> Última actualización: 2026-12-27
> Modo: new-feature

# Decisiones de auditoría de seguridad

## AD-173: Evaluar el aislamiento de la reproducción por plataforma
Date: 2026-12-27
Context: el usuario pide proteger el equipo frente a medios externos. AD-11 y AD-34 mantienen la reproducción y los torrents dentro de la aplicación. Un fallo del decodificador podría afectar a la interfaz y a los datos del mismo proceso. HU-90 documenta la exposición, sin confirmar una vulnerabilidad.
Options:
- A) Mantener el proceso actual y reforzar la validación. Conserva la integración gráfica, pero comparte memoria y permisos.
- B) Restringir toda la aplicación en un proceso. Reduce el acceso al equipo, pero el decodificador sigue compartiendo los datos de la sesión.
- C) Limitar la aplicación y separar la reproducción con permisos propios. Permite reiniciar el reproductor y denegarle el acceso a perfiles y claves.
Decision: se propone evaluar C en Windows, Linux, macOS, Android y Android TV. Permite separar los permisos que necesita la interfaz de los que necesita el decodificador. Comparar con A y B en cada sistema antes de elegir. Siguen vigentes AD-11 y AD-34. Separar libmpv exige revisar la ejecución en un solo proceso. Evaluar el motor de torrents por separado, incluso si permanece junto a la interfaz.
Consequences:
- La auditoría distinguirá los permisos de la aplicación frente al sistema de los que tiene el reproductor frente a la aplicación. Evaluar las siguientes opciones sin adoptar dependencias todavía (referencias consultadas el 2026-12-27).
  - Windows: [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) y [Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects). Revisar permisos y límites de recursos con vídeo acelerado.
  - Linux: [Bubblewrap](https://github.com/containers/bubblewrap), espacios de nombres y seccomp. Registrar qué ocurre cuando la distribución restringe los espacios de nombres de usuario.
  - macOS: [servicio XPC](https://developer.apple.com/documentation/XPC) con permisos propios de App Sandbox. Revisar qué archivos y recursos gráficos se comparten.
  - Android: [servicio aislado](https://developer.android.com/guide/topics/manifest/service-element) y Binder. Revisar los datos y descriptores que entrega la aplicación.
  - Android TV: evaluar el servicio aislado en un televisor por separado, incluido el acceso al decodificador de hardware y la recuperación al volver del segundo plano.
- iOS y iPadOS quedan fuera. La comprobación de compilación del núcleo en iOS se mantiene independiente de la reproducción.
- Probar con archivos señuelo que el reproductor no pueda leer perfiles ni escribir fuera del espacio autorizado. Comprobar que al terminarlo la interfaz siga operativa y permita reproducir de nuevo.
- Medir reproducción HLS, MKV, MP4, subtítulos, búsqueda en torrents y vídeo acelerado. Evaluar cómo entregar datos sin exponer credenciales ni abrir puertos. Si falla el aislamiento, detener la reproducción y avisar.
Status: proposed

## AD-180: Limitar la excepción de zbus a 30 días
Date: 2026-12-27
Context: RUSTSEC-2026-0724 afecta la disponibilidad de D-Bus. En Linux GPUI usa zbus 5.19.0 mediante ashpd y AccessKit. Un interlocutor local autorizado podría interrumpir esas conexiones. La versión 5 carece de una actualización compatible. Se actualiza la rama 6 a 6.9.0 con sus dependencias transitivas, incluido zoter.
Options:
- A) Mantener un parche propio o esperar con la CI bloqueada.
- B) Aceptar temporalmente el riesgo residual de la rama 5 en CI.
Decision: B, aprobada por el usuario para HU-132. La excepción solo cubre RUSTSEC-2026-0724 con las versiones revisadas. Mantener los controles restantes.
Consequences:
- Mostrar el aviso en cada ejecución. Desde el 2027-01-26 UTC bloquear la CI hasta revisión explícita. Sin renovación automática.
- Revisar las versiones publicadas y retirar la excepción al poder eliminar zbus 5.19.0. Las auditorías locales ordinarias siguen mostrando el problema.
- Fuente: aviso de RustSec consultado mediante cargo audit 0.23.0 el 2026-12-27 y [corrección original](https://github.com/z-galaxy/zbus/pull/2251).
Status: superseded by AD-251

## AD-251: Retirar la excepción de zbus al actualizar a versiones corregidas
Date: 2026-12-31
Context: la CI del 2026-12-31 falló con dos avisos nuevos: RUSTSEC-2026-0740 en zbus 5.19.0 y 6.9.0, y RUSTSEC-2026-0741 en zvariant 5.15.1. Según rustsec.org (consultado el 2026-12-31), 0740 se corrige en `^5.19.2` y `>=6.10.0`, 0741 en `>=5.15.2`, y RUSTSEC-2026-0724 ya está corregido en `^5.19.1`.
Options:
- A) Añadir los dos avisos nuevos a la excepción de AD-180.
- B) Actualizar en `Cargo.lock` zbus a 5.19.2 y 6.10.0 y zvariant a 5.15.2, y retirar la excepción.
Decision: B. Con las versiones corregidas ya no queda riesgo que excusar, y AD-180 pedía retirar la excepción en cuanto se pudiera dejar zbus 5.19.0.
Consequences:
- La CI vuelve a ejecutar `cargo audit` y `cargo deny check advisories bans sources` sin excepciones. Se borran `check_supply_chain.py` y `test_zbus.py`.
- Solo cambia `Cargo.lock`. Las dependencias transitivas suben y se añade `zocket`, que solo se usa en Linux.
- HU-132 deja de aplicarse: no queda ninguna excepción que acotar.
Status: active
