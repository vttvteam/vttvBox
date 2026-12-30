> Estado: aprobado (la usuaria aprobó todas las historias el 2026-12-30)
> Última actualización: 2026-12-30
> Modo: new-feature

# Requisitos: arranque rápido

Petición de la usuaria (2026-12-30): «un usuario no quiere esperar tanto». Ha pedido una pantalla de carga que muestre que se están comprobando las mejores fuentes, combinada con la carga de la película, y que probar las fuentes sea mucho más rápido. Eligió la dirección C del archivo de ideas de carga de la carpeta de maquetas de elegir-fuente, que Git ignora, y las mejoras 1, 2 y 3 del informe de velocidad, empezando por medir.

## Funcionales

### RF-04.22: Empezar a ver lo antes posible

Refines: RF-04
Desde que se pulsa «Reproducir», la app debe empezar a reproducir una fuente válida del idioma preferido en cuanto haya una, sin esperar a las demás. Durante la espera debe mostrar en qué fase está.
Fuente: petición de la usuaria (2026-12-30).

### RF-04.23: Saber cuánto se tarda

Refines: RF-04
La app debe registrar localmente cuánto dura cada paso, desde que se abre la ficha hasta el primer fotograma, para poder comparar los tiempos antes y después de cada mejora.
Fuente: recomendación del informe de velocidad, aceptada por la usuaria (2026-12-30).

## No funcionales

Se aplican RNF-04 (tiempo de espera a un addon: se conservan los 45 s por addon mientras se busca) y RNF-09 (capacidad de respuesta). Los registros no llevan URL, credenciales, hashes ni datos del perfil (AGENTS.md).
