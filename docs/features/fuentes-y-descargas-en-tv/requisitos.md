> Estado: en revisión (la usuaria eligió la dirección de diseño D3 el 2026-12-29; el texto está sin aprobar)
> Última actualización: 2026-12-29
> Modo: new-feature

# Requisitos: fuentes y descargas en televisión

Petición de la usuaria (2026-12-29): el rediseño de «Elegir fuente» y de Descargas tiene demasiada información visual para una persona común que lo mira desde un televisor. Quiere sustituir solo el diseño; el backend se reutiliza. Se dibujaron cinco direcciones y eligió la «Franja inferior» (D3) para televisión, con una ronda de pulido pendiente. El diseño de escritorio se decide aparte (ver `plan.md`).

Todo lo de esta feature vale solo en el modo de pantalla «Televisión» (AD-52, AD-63). En «Escritorio» no cambia nada hasta que se apruebe su diseño.

## Funcionales

### RF-04.18: Elegir fuente desde el sofá

Refines: RF-04
En televisión, la persona debe poder elegir y reproducir una fuente viendo a primera vista solo su calidad, el idioma del audio y los subtítulos. El resto de los datos (tamaño, respuesta, semillas, addon y archivo) debe estar a un paso.
Fuente: petición de la usuaria (2026-12-29), que eligió qué tres datos se ven siempre.

### RF-04.19: Una lista que no se mueve mientras se busca

Refines: RF-04
La lista de fuentes debe mostrarse entera y ordenada de una vez, y lo que llegue después no debe moverla ni mover el foco.
Fuente: la usuaria pidió una pantalla de carga «semi falsa» para mostrar bien las fuentes ya cargadas (2026-12-29); la forma la propuso la orquestadora (AD-229, pendiente de aprobar).

### RF-41.9: Revisar una descarga desde el sofá

Refines: RF-41
En televisión, antes de descargar, la persona debe ver el tamaño, el espacio libre y el destino, y en una serie debe elegir las temporadas, todo con el mando.
Fuente: petición de la usuaria (2026-12-29).

### RF-41.10: Llevar las descargas desde el sofá

Refines: RF-41
En televisión, la Biblioteca debe mostrar cada descarga con su estado y permitir pausarla, reanudarla, reproducirla, cancelarla o borrarla con el mando.
Fuente: petición de la usuaria (2026-12-29).

## No funcionales

Se aplican RNF-06 (paridad de entrada: la franja también se usa con teclado y ratón), RNF-07 (foco visible y contraste) y RNF-08 (superficies). No hay requisitos no funcionales propios. El tamaño mínimo de letra de los criterios (22 px a 1920 × 1080) sale de las maquetas y está pendiente de que la usuaria lo apruebe [inferido].
