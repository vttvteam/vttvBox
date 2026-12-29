> Estado: aprobado (por el usuario el 2026-12-29)
> Última actualización: 2026-12-29
> Modo: new-feature

# Decisiones: acierto de idioma

Que el texto precise una pista que solo dice «español» se decidió a la vez en otra feature y rige allí: [AD-219](../idioma-de-fuentes/decisiones.md#ad-219-el-texto-precisa-una-pista-que-solo-dice-español).

## AD-220: El lector de pistas pasa a un crate común

**Fecha** 2026-12-29

**Contexto.** El lector de MKV y MP4 está dentro de `infra-streaming`, y los enlaces directos se leen en `infra-addons`.

**Alternativas.**
- A) Un crate `infra-media` con el lector, que usan los dos adaptadores.
- B) Que `infra-addons` dependa de `infra-streaming`. Une dos adaptadores y arrastra el motor de torrents.
- C) Abrir cada enlace con libmpv. Es más pesado y no permite limitar los bytes leídos.

**Decisión.** A.

**Consecuencias.** Un crate más que mantener, sin dependencias externas nuevas. Los servidores de los enlaces reciben más peticiones que hoy. La prueba de un enlace que no aclara su idioma no termina hasta leer sus pistas, así que la propuesta puede tardar hasta 10 segundos más. Amplía AD-203 y sustituye la parte de AD-106 que excluía los enlaces directos. El resultado vale mientras la aplicación está abierta: guardarlo exigiría una huella estable de cada enlace.

**Estado** Aprobada por el usuario el 2026-12-29.

## AD-221: Hasta 20 torrents, en tandas de 5

**Fecha** 2026-12-29

**Contexto.** AD-106 limitó la comprobación automática a 5 porque cada una conecta el equipo a un torrent y muestra su dirección IP a los demás participantes.

**Alternativas.**
- A) Hasta 20 por lista, de 5 en 5.
- B) Toda la lista. AD-106 lo descartó: puede pasar de 150 torrents.
- C) Seguir en 5. No cuesta nada, pero deja muchas sin saber.

**Decisión.** A. El número 20 lo propuso el asistente, igual al de los enlaces directos (CA-152.1).

**Consecuencias.** Hasta cuatro veces más conexiones a torrents que la persona quizá no elija. Se conservan el consentimiento del motor y el interruptor, y su texto cambia.

**Estado** Aprobada por el usuario el 2026-12-29. Sustituye el límite de AD-106.
