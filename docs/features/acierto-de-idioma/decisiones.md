> Estado: aprobado (por el usuario el 2026-12-29)
> Última actualización: 2026-12-29
> Modo: new-feature

# Decisiones: acierto de idioma

## AD-217: La pista dice el idioma y el texto precisa la variante

**Fecha** 2026-12-29

**Contexto.** Lo que dice el vídeo sustituye por completo al texto (CA-65.5). Muchas pistas llevan solo `spa`, así que comprobar una fuente «Latino» puede dejarla en «Español».

**Alternativas.**
- A) Combinar al leer: si las pistas dan español sin precisar y el texto dice una variante que las pistas no traen, se usa la del texto.
- B) Combinar antes de guardar. Mezcla lo leído en el vídeo con lo que dice un addon, y un error quedaría guardado.
- C) Puntuar cada señal con pesos. Es más difícil de explicar y de probar, y todavía no hay datos para fijar los pesos.

**Decisión.** A.

**Consecuencias.** No cambia la base de datos y lo ya comprobado mejora solo. Un addon que diga «Latino» sobre una pista castellana con `spa` seguirá mal.

**Estado** Aprobada por el usuario el 2026-12-29. Limita CA-65.5 y AD-106.

## AD-218: El lector de pistas pasa a un crate común

**Fecha** 2026-12-29

**Contexto.** El lector de MKV y MP4 está dentro de `infra-streaming`, y los enlaces directos se leen en `infra-addons`.

**Alternativas.**
- A) Un crate `infra-media` con el lector, que usan los dos adaptadores.
- B) Que `infra-addons` dependa de `infra-streaming`. Une dos adaptadores y arrastra el motor de torrents.
- C) Abrir cada enlace con libmpv. Es más pesado y no permite limitar los bytes leídos.

**Decisión.** A.

**Consecuencias.** Un crate más que mantener, sin dependencias externas nuevas. Los servidores de los enlaces reciben más peticiones que hoy. La prueba de un enlace que no aclara su idioma no termina hasta leer sus pistas, así que la propuesta puede tardar hasta 10 segundos más. Amplía AD-203 y sustituye la parte de AD-106 que excluía los enlaces directos. El resultado vale mientras la aplicación está abierta: guardarlo exigiría una huella estable de cada enlace.

**Estado** Aprobada por el usuario el 2026-12-29.

## AD-219: Hasta 20 torrents, en tandas de 5

**Fecha** 2026-12-29

**Contexto.** AD-106 limitó la comprobación automática a 5 porque cada una conecta el equipo a un torrent y muestra su dirección IP a los demás participantes.

**Alternativas.**
- A) Hasta 20 por lista, de 5 en 5.
- B) Toda la lista. AD-106 lo descartó: puede pasar de 150 torrents.
- C) Seguir en 5. No cuesta nada, pero deja muchas sin saber.

**Decisión.** A. El número 20 lo propuso el asistente, igual al de los enlaces directos (CA-152.1).

**Consecuencias.** Hasta cuatro veces más conexiones a torrents que la persona quizá no elija. Se conservan el consentimiento del motor y el interruptor, y su texto cambia.

**Estado** Aprobada por el usuario el 2026-12-29. Sustituye el límite de AD-106.
