> Estado: en revisión (diseño aprobado el 2026-12-28; el texto, sin revisar)
> Última actualización: 2026-12-28
> Modo: new-feature

# Historias: filtros de fuentes

## HU-156: Filtrar y ordenar desde un solo panel

Cubre: RF-04.11. Sustituye CA-148.1 a CA-148.3 y CA-155.2.

**Historia.** Como espectador, quiero elegir calidad, idiomas y orden en un sitio, para quedarme con las fuentes que me sirven.

**Criterios de aceptación.**

1. CA-156.1: Sobre la tabla están el botón «Filtros y orden», «N de M» y una etiqueta por cada filtro u orden puesto; sin ninguno, no hay etiquetas. El ✕ de una etiqueta lo quita al momento, con ratón, teclado o mando, sin borrar los idiomas guardados en el perfil.
2. CA-156.2: El panel ofrece las calidades presentes y «Sin indicar»; se eligen varias y ninguna son todas. Las elegidas se distinguen por su relleno.
3. CA-156.3: El panel ofrece «Todos», hasta tres idiomas (todos los marcados, si son más) y «Ver todos los idiomas», cada idioma con su casilla.
4. CA-156.4: El orden es «Predeterminado», semillas o tamaño; los dos últimos, en los dos sentidos. Las fuentes sin ese dato van al final. Con semillas, la columna «Tipo» pasa a «Semillas».
5. CA-156.5: Nada cambia en la lista ni se guarda hasta «Aplicar», que dice cuántas fuentes quedarán. Volver, Esc o el mando descartan.
6. CA-156.6: «Quitar filtros» es un icono cuyo nombre sale con el ratón encima o con el foco. Quita calidad e idiomas sin borrar los idiomas guardados en el perfil.
7. CA-156.7: Sin ninguna fuente con los filtros, se dice y «Ver las M fuentes» las muestra sin borrar los idiomas guardados.
8. CA-156.8: Con dos idiomas, la etiqueta escribe el segundo en minúscula, salvo «España»: «Latino y España», «Latino e inglés».

**Estado.** verificada (2026-12-28). CA-156.8 se añade como corrección (2026-12-29).

## HU-157: Leer los datos sin que se amontonen

Cubre: RF-04.12. Cambia la forma de CA-147.1 y CA-147.5. HU-161 (`elegir-fuente`, 2026-12-29) quita la tarjeta y sustituye CA-157.1.

**Historia.** Como espectador, quiero reconocer cada dato de una fuente de un vistazo.

**Criterios de aceptación.**

1. CA-157.1 (sustituido por HU-161): La tarjeta titula con el motivo («Última usada», «Respuesta más rápida») o con calidad y audio; debajo da subtítulos, tamaño y semillas o respuesta, separados y cada uno reconocible sin rótulo («Subtítulos ES», «9,9 GB», «274 semillas»). El botón va a su lado.
2. CA-157.2: El pie da en dos renglones lo que la tabla no dice: el archivo y, debajo, el addon y las semillas. Desplazándolo se leen, con su nombre, el audio y los subtítulos enteros. Cambiado a petición del usuario (2026-12-29): repetía los idiomas de la fila y de la tarjeta.

**Estado.** verificada (2026-12-28).

## HU-167: Ver primero los idiomas del perfil

Cubre: RF-04.16. Amplía CA-66.6, CA-156.1, CA-156.3 y CA-160.2, que solo miraban el primer idioma.

**Historia.** Como espectador con varios idiomas en mi perfil, quiero que la lista los use en su orden, para no marcarlos en cada título.

**Criterios de aceptación.**

1. CA-167.1: Sin selección propia guardada, la lista muestra las fuentes de todos los audios del perfil, sin repetir. «Original» es el idioma original del título; si no se conoce, no cuenta. Sin ninguno, se ven todas.
2. CA-167.2: Siguiendo el perfil y con el orden «Predeterminado», van primero las del primer idioma, luego las del segundo, y así; dentro de cada idioma, por rapidez. Una fuente con varios sale una vez, con el primero. La propuesta y las pruebas automáticas siguen ese orden, salvo los enlaces directos, que se comprueban todos los de CA-152.1; mientras quede por probar un torrent de un idioma, las respuestas de los siguientes no cuentan para dejar de probar; la fuente recordada sigue yendo la primera. Con otro orden manda ese orden.
3. CA-167.3: «Filtros y orden» tiene el interruptor «Usar idiomas del perfil», con ratón, teclado y mando. Encendido, marca los del perfil; apagarlo marca «Todos»; marcar o desmarcar un idioma lo apaga y conserva los demás. Si el perfil no tiene ningún idioma que usar, no sale.
4. CA-167.4: Al aplicar, se guarda en el perfil si se siguen sus idiomas o cuáles se eligieron, también si los idiomas son los mismos y solo cambió el interruptor. Siguiendo el perfil, un cambio de sus idiomas se nota al volver a abrir la lista. Lo guardado antes de este cambio se respeta.
5. CA-167.5: La etiqueta de los idiomas del perfil lleva el icono de perfiles, y su nombre accesible lo dice; la de una selección propia, no. Su ✕ los quita solo esta vez (AD-208).
6. CA-167.6: Al descargar se ven todos los idiomas, y van primero los del perfil y los guardados, en su orden. El interruptor vale solo hasta cerrar el panel (CA-160.3). La propuesta no cambia una vez puesta (CA-160.6), aunque después responda una de un idioma anterior.

**Estado.** aprobada por el usuario sobre maqueta (2026-12-29); implementada; criterios en `blocked` hasta observar lo que falta, en `docs/04-calidad.md`. Decisión [AD-223](decisiones.md#ad-223-la-lista-sigue-todos-los-idiomas-del-perfil).

## HU-168: Separar el español sin precisar

Cubre: RF-04.17. Sustituye en CA-66.3 dónde va un «Español» sin precisar, en CA-66.4 que no haya nada que pulsar y en CA-158.3 a CA-158.5 que ese español se pruebe como la variante elegida.

**Historia.** Como espectador que busca latino, quiero ver solo latino, sin castellano ni fuentes dudosas en medio.

**Criterios de aceptación.**

1. CA-168.1: Con «Latino» o «España» entre los idiomas elegidos, las fuentes que solo dicen «español» van en su propio grupo, «Español sin precisar», detrás de todas las de los idiomas elegidos y con cualquier orden. Vale también con las dos variantes elegidas, y si además traen otro idioma elegido: la fila dice entonces «Español +1». Filtrando solo por otro idioma, como inglés, la fuente sale con las de ese idioma.
2. CA-168.2: Filtrando por «Latino» no sale en el primer grupo ninguna fuente sin audio latino, y al revés con «España». La excepción es la fuente recordada: si es de un grupo que se ve, va la primera; si su grupo está oculto o no trae ningún idioma elegido, no.
3. CA-168.3: No se propone ni se prueba sola una de ese grupo antes que las del primero. Si el primero no tiene ninguna que sirva, se propone la primera del siguiente grupo que se vea, sin sacarla de él. Los enlaces directos se comprueban todos los de CA-152.1, pero su respuesta no vale por las del primer grupo mientras quede en él un torrent por probar.
4. CA-168.4: Los títulos «Español sin precisar» y «No dicen su idioma» dicen cuántas fuentes tienen y, al pulsarlos con ratón, teclado o mando, ocultan o muestran las suyas. Un lector de pantalla oye si el grupo está abierto. El foco se queda en el título; si el grupo desaparece, pasa a la fila o al título que ocupa su sitio. Con todo oculto siguen los títulos, sin «No hay fuentes con estos filtros».
5. CA-168.5: Cada perfil recuerda qué grupos ocultó. Al principio se ven los dos.
6. CA-168.6: Las ocultas no se prueban solas, y las que esperaban prueba se cancelan; no se proponen y no cuentan en «N de M» ni en «Aplicar». Su idioma se sigue comprobando: si resulta ser uno elegido, la fuente pasa al primer grupo.
7. CA-168.7: La cuenta de cada idioma no incluye en latino ni en España las que solo dicen «español»; sus demás idiomas se cuentan igual.

**Estado.** aprobada por el usuario sobre maqueta (2026-12-29); implementada; criterios en `blocked` hasta observar lo que falta, en `docs/04-calidad.md`. Decisión [AD-224](decisiones.md#ad-224-el-español-sin-precisar-va-en-un-grupo-que-se-puede-ocultar).
