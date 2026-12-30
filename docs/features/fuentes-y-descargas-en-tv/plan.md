> Estado: en revisión
> Última actualización: 2026-12-29
> Modo: new-feature

# Plan: fuentes y descargas en televisión

## Siguiente paso

1. Pulir las maquetas D3 con la usuaria. Ella dirá qué pulir, y cada cambio se refleja en `historias.md`.
2. Que la usuaria apruebe requisitos, historias y las decisiones AD-229 (carga retenida y 4 s) y AD-230 (el modo elige la disposición).
3. Sin esa aprobación no se escribe código.

## Orden

1. HU-170: la carga retenida es la base sobre la que se muestran las demás.
2. HU-169: la franja con las fuentes.
3. HU-171: detalle y filtros, que dependen de la franja.
4. HU-174: estados, sobre la franja y la carga.
5. HU-172: revisar la descarga y elegir temporadas, que reutiliza la franja.
6. HU-173: Biblioteca › Descargas, independiente de las anteriores.

## Dependencias

- HU-169, HU-171, HU-172 y HU-174 dependen de AD-230 (que el modo elija la disposición).
- HU-170 depende de AD-229.

## Riesgos

- Recorrer en horizontal cientos de fuentes es lento. Si en la observación resulta pesado, habría que dar más peso a «Filtros y orden».
- Es posible que 22 px no se lea bien a 3 m. Solo se sabrá en un televisor: CA-169.7 queda `blocked` hasta entonces.
- Mantener dos presentaciones (AD-230) duplica las pruebas de interfaz.

## Fuera de esta feature

- **Diseño de escritorio (PC).** Pedido el 2026-12-29. Andrés (Codex Astra) propone 4 direcciones en un archivo de ideas de la carpeta de maquetas de elegir-fuente, que Git ignora. Está por decidir si en PC se ve el tamaño como cuarto dato. Irá en su propia feature cuando la usuaria elija.
