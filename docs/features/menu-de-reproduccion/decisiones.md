> Estado: aprobado
> Última actualización: 2026-12-27
> Modo: new-feature

# Decisiones: menú de reproducción

## AD-175: Centralizar el monitor en Estadísticas

Date: 2026-12-27
Context: CA-119.2 exigía un botón independiente junto a las pistas. La maqueta aprobada reúne ambos accesos en el engranaje.
Alternatives considered:
- A) Conservar el botón además del menú.
- B) Abrir el monitor solo desde Estadísticas.
Decision: B, confirmada por el usuario el 2026-12-27.
Consequences:
- Se sustituye el acceso de CA-119.2. La medición sigue apagada por defecto y se activa en Rendimiento. Se conserva el panel del monitor y se verificará el acceso con ratón, teclado y mando.
Status: active

## AD-176: Ajustes del medio activo mediante Player

Date: 2026-12-27
Context: HU-127 a HU-129 necesitan información técnica aunque el monitor opcional esté apagado.
Alternatives considered:
- A) Ampliar Player con consultas del medio y operaciones tipadas. Reutilizar los selectores de pistas y el monitor en GPUI.
- B) Consultar libmpv desde los controles.
Decision: El usuario aprobó A para mantener la separación entre interfaz y adaptadores sin añadir dependencias.
Consequences:
- Obtener datos del medio no activa el muestreo de CPU y GPU. El adaptador informa de las variantes seleccionables y el valor efectivo. La interfaz no deduce las calidades de la extensión ni inventa valores.
- Probar la conmutación HLS en el motor real antes de declarar CA-129.2 verificado.
- En la prueba local con libmpv del 2026-12-27, una lista HLS de dos resoluciones solo expuso una pista de vídeo y dos ediciones. El adaptador usa las ediciones cuando faltan pistas alternativas y solo ofrece las que tienen identificador y resolución reconocibles. Automática devuelve la elección al motor.
Status: active

## AD-177: Control de transferencia por reproducción

Date: 2026-12-27
Context: HU-130 debe aislar la transferencia del vídeo de las sondas de fuentes y del episodio siguiente.
Alternatives considered:
- A) Cambiar los límites de la sesión completa.
- B) Exponer desde MediaSource un control opcional del torrent activo, independiente de las lecturas bloqueantes.
Decision: El usuario aprobó B. La sesión compartida también sirve a las sondas.
Consequences:
- El adaptador de streaming obtiene las estadísticas del torrent y la ocupación del almacenamiento. El tiempo reproducible procede del reproductor. Los valores ausentes quedan sin dato.
- El limitador individual es privado en la copia local de librqbit. Exponer en ella solo las operaciones necesarias para actualizar ambos límites en vivo. Restaurarlos al soltar el control y probar el aislamiento con dos transferencias.
- No se añaden dependencias, persistencia ni puertos de red.
Status: active

## AD-179: Valores de reproducción del perfil

Date: 2026-12-27
Context: HU-131 extiende AD-177 con límites iniciales sin cambiar su duración temporal en el reproductor.
Alternatives considered:
- A) Compartir los valores en el dispositivo.
- B) Guardarlos en la fila SQLite del perfil, reutilizar sus idiomas y aplicar los valores al abrir cada medio.
Decision: B, aprobada por el usuario. La calidad se guarda por altura. Los límites se expresan en MB/s decimales y se guardan en bytes por segundo.
Consequences:
- La cuota debe admitir un bloque completo (16 384 bytes) y un intervalo de al menos un nanosegundo por byte. Se validan de 0,016384 a 1000 MB/s. Referencias locales comprobadas el 2026-12-27: librqbit-core 9.1.0 (CHUNK_SIZE) y governor 0.10.4 (Quota::per_second).
- El monitor, la caché y el consentimiento no cambian. Espacio sigue eligiendo filas de acuerdo con CA-18.8. El botón de pausa se admite también con el menú abierto.
Status: active

## AD-182: Mostrar un selector por ajuste de vídeo

Date: 2026-12-28
Context: En HU-131, cinco grupos de botones ocupaban varias filas y obligaban a recorrer todas las opciones para cambiar de ajuste.
Alternatives considered:
- A) Mantener todos los valores visibles.
- B) Reutilizar el selector y el panel de opciones de Catálogos.
- C) Desplegar las opciones junto al control, sin panel lateral.
Decision: C, por solicitud del usuario. Se conserva el botón de Catálogos. El menú aparece debajo y cambia al lado superior si falta espacio. Escape o un clic fuera conservan el valor anterior.
Consequences:
- Ratón, teclado y mando comparten el mismo recorrido. La salida de vídeo conserva las explicaciones de cada modo.
Status: active

## AD-183: Compactar los límites de transferencia

Date: 2026-12-28
Context: HU-131 y CA-131.3. El estado «Sin límite» aparecía dos veces por dirección y se mostraban controles de edición sin usarlos.
Alternatives considered:
- A) Mantener los campos siempre visibles.
- B) Mostrar un selector por dirección y editar valores personalizados bajo demanda.
Decision: B. Reutilizar el desplegable de AD-182. Ofrecer Sin límite, valores frecuentes y Personalizar. El límite activo se mantiene hasta confirmar un valor válido.
Consequences:
- Se conservan las unidades decimales, el intervalo admitido y los límites independientes por perfil.
Status: active
