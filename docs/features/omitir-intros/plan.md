> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-26
> Modo: new-feature

# Plan: omitir intros

## Orden

1. HU-101.
2. HU-102: depende de HU-101.
3. HU-125: depende de HU-101 y de HU-80.

## Riesgos

- TheIntroDB puede cambiar sus términos, retirar el permiso o cerrar sin aviso.
- Sus tiempos son de la comunidad. Si no conoce una versión con la duración del vídeo, usa la que más envíos tiene, y el salto puede no coincidir.
- Prohíbe facilitar la piratería. Conviene incluirlo en la consulta legal ya prevista y escribirles antes de la primera descarga pública.

## Ajustes

- 2026-12-24: el usuario probó la función y le gustó cómo funciona. Pidió el diseño de «Siguiente episodio» y que el botón suba y baje con la barra (CA-101.1).

## Fuera de este corte

Omitir resúmenes, un botón para saltar los créditos de una película, saltar sin pulsar nada y enviar tiempos a TheIntroDB.

## Pendiente de verificar

- HU-101: reproducir en la aplicación un episodio y una película con intro conocida, con teclado y mando. Para CA-101.5, repetirlo sin acceso a `api.theintrodb.org` y leer el terminal.
- HU-102: apagar el interruptor, volver a abrir la aplicación y reproducir.
- HU-125: un episodio con escena tras los créditos, pasar en los créditos antes del 90 % y mirar si queda como visto, un episodio sin créditos conocidos, Esc y el mando.

## Autorización

Autorizado al agente (2026-12-24): documentar e implementar. HU-125 (2026-12-26): implementar y probar. Reservado al usuario: revisar este corte, el push y el pull request a `main`.
