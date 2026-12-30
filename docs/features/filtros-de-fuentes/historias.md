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
