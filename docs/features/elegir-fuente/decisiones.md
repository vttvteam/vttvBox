> Estado: aprobado (el usuario aprobó las maquetas y pidió implementarlas el 2026-12-28)
> Última actualización: 2026-12-28
> Modo: new-feature

# Decisiones: elegir fuente

Ninguna añade dependencias.

## AD-199: La fuente destacada es una fila más con forma de tarjeta

Date: 2026-12-28
Context: las maquetas sacan una fuente de la tabla y la ponen arriba.
Alternatives considered:
- A) La tarjeta usa la misma fila, con su misma clave de foco, fuera de la lista que se desplaza. El foco, la comprobación y la protección contra clics recién movidas las filas siguen valiendo.
- B) Un botón aparte que repite una fila. Repite datos y duplica el comportamiento.
Decision: A. El orden de la tabla no cambia (CA-122.5, CA-66.3); la tarjeta solo se lleva una.
Consequences: cuando cambia la tarjeta, la fuente anterior vuelve a la tabla. Si la tarjeta toma una fila al terminar la búsqueda, la enfocada puede subir una fila (cambia CA-45.2 y CA-66.5).
Status: superseded by AD-215 (2026-12-29)

## AD-200: Se quita el aviso del motor de la cabecera

Date: 2026-12-28
Context: CA-52.5 pedía un aviso con «Activar» sobre la lista. Las maquetas lo dicen en la columna Tipo y en el botón de la tarjeta.
Alternatives considered:
- A) Quitarlo. Elegir un torrent sigue pidiendo el consentimiento (AD-34).
- B) Mantenerlo. Vuelve la saturación que se quiere quitar.
Decision: A, aprobada con las maquetas. Con el motor apagado, el icono de audio desconocido no es un botón (CA-65.2).
Consequences: si la tarjeta es una fuente directa, el motor se activa al elegir un torrent o en Configuración; mientras se activa lo dice la cabecera y el botón de la tarjeta no cambia.
Status: superseded by AD-215 (2026-12-29)

## AD-201: El filtro de resolución no se guarda y sus botones pueden pasar de línea

Status: superseded by AD-207 (2026-12-28).

Date: 2026-12-28
Context: las maquetas muestran cuatro botones; un título puede traer más resoluciones.
Alternatives considered:
- A) La fila pasa de línea cuando no caben.
- B) Un botón «Resolución» con su lista a partir de cierto número. Otra pantalla para un caso raro.
Decision: A.
Consequences: con muchas resoluciones la tabla empieza más abajo.
Status: active

## AD-202: Con la ventana baja, el botón de la tarjeta va al lado

Date: 2026-12-28
Context: en Televisión a 1280×720 aparece además la barra de teclas, que la maqueta no dibuja. Con la tarjeta entera queda una sola fuente completa a la vista, y CA-64.3 pide tres a 1600×900 con escala de 125 %.
Alternatives considered:
- A) Por debajo de 40 rem de alto, el botón va junto al texto y el pie es más bajo. Se aparta de la maqueta de Televisión.
- B) La tarjeta de la maqueta. Se ven menos filas.
- C) Cambiar la forma al aparecer la barra de teclas. La lista saltaría con la primera tecla.
Decision: A, pendiente de que el usuario la confirme.
Consequences: en esas pantallas la tarjeta no es la de la maqueta.
Status: superseded by AD-215 (2026-12-29)

## AD-212: Un globo para el idioma sin bandera

Date: 2026-12-28
Context: el usuario notó que algunos idiomas pierden su icono. Les pasa al «Español» sin precisar, a «Otro» y a 16 idiomas con nombre pero sin bandera entre los recursos.
Alternatives considered:
- A) Un globo del mismo ancho.
- B) La bandera de España para el español sin precisar. Diría que es castellano cuando no se sabe.
- C) Añadir las 16 banderas. No resuelve el español ni «Otro», y varios de esos idiomas no son de un solo país.
Decision: A, propuesta del asistente, aprobada por el usuario (2026-12-28).
Consequences: los nombres quedan alineados. El inglés sigue con la bandera de Estados Unidos.
Status: superseded by AD-214

## AD-214: Bandera partida para el español sin precisar

Date: 2026-12-29
Context: en uso, el usuario vio el globo del «Español» como un icono que falta. Es el caso más común en su lista, porque muchos archivos solo dicen «español».
Alternatives considered:
- A) Una bandera partida en diagonal, México y España, las que ya llevan «Latino» y «Español (España)».
- B) Solo la de España o la de México. Diría una variante que no se sabe.
- C) Seguir con el globo (AD-212). Es lo que el usuario pidió cambiar.
Decision: A, propuesta del asistente a partir de la petición del usuario; el dibujo, aprobado por el usuario (2026-12-29).
Consequences: se añaden de flag-icons 7.10.0 las 13 banderas que faltaban para los 16 idiomas con nombre y sin icono. Los de la India comparten la suya, como ya hacían el hindi y el tamil. El suajili lleva la de Tanzania. El globo solo queda en «Otro» y en códigos sin nombre.
Status: superseded by AD-218

## AD-215: La fila señalada es el botón

Date: 2026-12-29
Context: al usuario no le convence la tarjeta. Da en frases los datos que la tabla da en columnas, así que su fuente no se compara con las demás, pierde la bandera y muchas veces no dice por qué está ahí.
Alternatives considered:
- A) La fuente propuesta como primera fila ampliada, con el motivo y el botón debajo. La propuso el revisor externo; conserva la palabra «Reproducir», pero deja una fila de otro alto y un hueco cuando no hay motivo.
- B) Todas las filas iguales y el botón en el pie. Separa la fuente de su acción y pasa de un clic a dos con ratón.
- C) Sin botón: la fila señalada va en marfil. Cada fila ya se reproducía al pulsarla; el botón repetía lo que hacía la primera.
Decision: C, elegida por el usuario sobre maquetas (2026-12-29).
Consequences: sustituye a AD-199, a AD-202 y a la parte de AD-210 sobre la tarjeta. Vuelve el aviso del motor sobre la tabla que quitó AD-200, porque ya no hay botón que lo diga. Como el foco sigue a la propuesta mientras no se toque nada, el medio segundo de gracia que protegía los clics protege también Enter.
Status: active

## AD-218: Insignia «ES» para el español sin precisar

Date: 2026-12-29
Context: en uso, la bandera partida le resulta incómoda al usuario. Además, quien no conoce el detalle ve «Español», «Español +1», «Latino» y «España» sin saber en qué se diferencian.
Alternatives considered:
- A) Una insignia «ES» del tamaño de una bandera y, al señalar la fila, «Puede ser latino o de España» en el pie.
- B) Solo la insignia. Cambia el dibujo, pero no explica la diferencia.
- C) Un bocadillo sin letras. Lo propuso el revisor externo y lo retiró al verlo: parece un botón de comentarios.
- D) La bandera de España o la de la variante del perfil. Dirían algo que no se sabe.
- E) No contar esas fuentes en Latino ni en España. Saldrían de los dos filtros y cambiaría qué fuentes se prueban solas.
Decision: A, elegida por el usuario sobre maquetas (2026-12-29).
Consequences: sustituye a AD-214. El pie muestra un solo aviso, para que quepa el nombre del addon: la nota ocupa el sitio de «Respuesta más rápida», que ya se ve en su columna, y cede ante la fuente recordada. AD-111 sigue igual: esas fuentes cuentan en Latino y en España.
Status: superseded by AD-222

## AD-222: Vuelve la bandera partida, con la nota en el pie

Date: 2026-12-29
Context: AD-214 y AD-218 registran preferencias distintas para el mismo caso. Al unir los dos cambios, el usuario pidió la bandera partida y que al señalar la fila se explique la duda.
Alternatives considered:
- A) La bandera partida de AD-214 y la nota de AD-218, como «Puede ser latino o castellano».
- B) La insignia «ES» de AD-218. El usuario la descartó al unir los cambios.
Decision: A, elegida por el usuario (2026-12-29).
Consequences: sustituye a AD-218 en el dibujo. Lo que AD-218 dice del pie sigue igual: un solo aviso, que cede ante la fuente recordada. La nota dice «castellano», aunque la opción se llama «España» (AD-111).
Status: superseded by AD-225

## AD-225: Vuelve la insignia «ES»

Date: 2026-12-29
Context: con la bandera partida (AD-222), el usuario tomó por castellanas las fuentes que solo dicen «español», porque lleva los colores de España. AD-222 la recuperó al unir dos cambios, después de que él aprobara la insignia (AD-218).
Alternatives considered:
- A) La insignia «ES» de AD-218, con la nota «Puede ser latino o castellano».
- B) Seguir con la bandera partida. Es la que causó la confusión.
Decision: A, aprobada por el usuario sobre maqueta (2026-12-29).
Consequences: sustituye a AD-222 en el dibujo; la nota no cambia. Quien pidió la bandera partida tiene que saberlo antes de volver a cambiarla.
Status: active
