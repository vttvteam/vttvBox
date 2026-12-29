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
Status: active

## AD-200: Se quita el aviso del motor de la cabecera

Date: 2026-12-28
Context: CA-52.5 pedía un aviso con «Activar» sobre la lista. Las maquetas lo dicen en la columna Tipo y en el botón de la tarjeta.
Alternatives considered:
- A) Quitarlo. Elegir un torrent sigue pidiendo el consentimiento (AD-34).
- B) Mantenerlo. Vuelve la saturación que se quiere quitar.
Decision: A, aprobada con las maquetas. Con el motor apagado, el icono de audio desconocido no es un botón (CA-65.2).
Consequences: si la tarjeta es una fuente directa, el motor se activa al elegir un torrent o en Configuración; mientras se activa lo dice la cabecera y el botón de la tarjeta no cambia.
Status: active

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
Status: active

## AD-212: Un globo para el idioma sin bandera

Date: 2026-12-28
Context: el usuario notó que algunos idiomas pierden su icono. Les pasa al «Español» sin precisar, a «Otro» y a 16 idiomas con nombre pero sin bandera entre los recursos.
Alternatives considered:
- A) Un globo del mismo ancho.
- B) La bandera de España para el español sin precisar. Diría que es castellano cuando no se sabe.
- C) Añadir las 16 banderas. No resuelve el español ni «Otro», y varios de esos idiomas no son de un solo país.
Decision: A, propuesta del asistente, aprobada por el usuario (2026-12-28).
Consequences: los nombres quedan alineados. El inglés sigue con la bandera de Estados Unidos.
Status: active
