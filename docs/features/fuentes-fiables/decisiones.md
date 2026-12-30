> Estado: aprobado (el usuario aprobó las soluciones el 2026-12-28)
> Última actualización: 2026-12-28
> Modo: new-feature

# Decisiones: fuentes fiables

## AD-203: Los enlaces directos se comprueban siempre

Date: 2026-12-28
Context: los enlaces directos van los primeros de la lista (AD-76) y, sin probarlos, se destacaban páginas web y enlaces caducados. AD-164 dejó la prueba apagada porque el servidor del enlace ve la IP del equipo.
Alternatives considered:
- A) Comprobar siempre los 20 primeros enlaces directos y no destacar ninguno sin comprobar.
- B) Dejar de ponerlos los primeros. No evita que se pulse uno roto.
- C) Encender la prueba entera por defecto. También abriría los torrents.
Decision: A, aprobada por el usuario (2026-12-28).
Consequences: abrir las fuentes contacta los servidores de esos enlaces aunque la prueba esté apagada; cada comprobación pide hasta 64 KB. La tarjeta sigue en espera hasta que responde un primer enlace directo, para no cambiar bajo el puntero. Con la prueba apagada la lista no se reordena por rapidez ni se ofrece «Respuesta más rápida». Sustituye esa parte de AD-164 y CA-122.9.
Status: active

## AD-204: Qué no cuenta como video

Date: 2026-12-28
Context: la prueba daba por buena cualquier respuesta con un byte que no fuera `text/html`.
Alternatives considered:
- A) Rechazar lo que seguro no es video (texto, JSON, marcado, comprimidos, ejecutables) y lo que pesa menos de la décima parte de lo anunciado.
- B) Aceptar solo firmas de formatos conocidos. Daría por muerto un formato que el reproductor sí abre.
Decision: A.
Consequences: un video de aviso que pese parecido a lo anunciado sigue pasando.
Status: active

## AD-205: `💬` es audio salvo que el audio tenga su propia marca

Date: 2026-12-28
Context: AIOStreams escribe el audio tras `💬`; otros addons escriben ahí los subtítulos y marcan el audio con `🔊`.
Alternatives considered:
- A) Decidir por las marcas presentes en el texto.
- B) Reconocer cada addon por su nombre. El usuario puede cambiarlo.
Decision: A.
Consequences: un addon que use `💬` solo para subtítulos, sin marcar el audio, se leerá como audio.
Status: active

## AD-206: Repetidos, comprimidos y «SD»

Date: 2026-12-28
Context: dos addons reparten los mismos torrents; algunos son imágenes de disco o comprimidos; cinco botones de calidad pasaban de línea.
Alternatives considered:
- A) Unir los torrents por hash y archivo, ocultar `.iso`, `.rar`, `.zip` y `.7z`, y juntar lo menor de 720 en «SD».
- B) Dejar la lista como llega.
Decision: A, aprobada por el usuario (2026-12-28).
Consequences: la fila unida dice un solo addon. Un torrent cuyo addon señala un comprimido ya no reproduce el video mayor (CA-40.2); los demás archivos ajenos siguen igual.
Status: active
