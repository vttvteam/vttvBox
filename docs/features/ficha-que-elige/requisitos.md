> Estado: aprobado por adelantado (la usuaria, 2026-12-29: «haces las historias, las apruebo todas y ya lo discutimos»)
> Última actualización: 2026-12-29
> Modo: new-feature

# Requisitos: ficha que elige

Petición de la usuaria (2026-12-29): sustituir el rediseño de «Elegir fuente» por la dirección de AD-231, donde la ficha elige sola. Es el corte 1 de 4. Los otros tres son descargar de un toque, las descargas en pósteres y el idioma en el reproductor (`plan.md`). Primero se hace PC y después TV. El backend se reutiliza.

## Funcionales

### RF-04.20: Reproducir desde la ficha sin elegir fuente

Refines: RF-04
La ficha de una película o de un episodio debe buscar fuentes sola y mostrar, sin abrir ningún panel, qué fuente propone: calidad, idioma del audio y subtítulos. Un solo botón la reproduce.
Fuente: petición de la usuaria (2026-12-29). La dirección está en AD-231 y las insignias con bandera en AD-233.

### RF-04.21: Elegir otra versión cuando la propuesta no sirve

Refines: RF-04
Desde la ficha, la persona debe poder abrir la lista de fuentes, agrupada por idioma y con los filtros y el orden actuales, y reproducir otra.
Fuente: petición de la usuaria (2026-12-29), sobre las maquetas `ficha/*-06-otra-version`.

## No funcionales

Se aplican RNF-06 (paridad de entrada), RNF-07 (foco visible y contraste) y RNF-08 (superficies). En TV, la letra mínima es de 22 px a 1920 × 1080, como en las maquetas de AD-231 [inferido].
