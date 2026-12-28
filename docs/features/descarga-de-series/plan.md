> Estado: aprobado (el usuario delegó la aprobación en el agente el 2026-12-27)
> Última actualización: 2026-12-27
> Modo: new-feature

# Plan: descarga de series

## Orden

1. HU-137: responde la mayor duda, si de una fuente elegida se puede llegar a las de los demás episodios, sin escribir nada en el disco.
2. HU-138: necesita los episodios y fuentes que encuentra HU-137.
3. HU-139: necesita archivos terminados por HU-138.

## Dependencias

- La cola, el disco y la lectura de `descarga-de-peliculas` (AD-184 a AD-186, AD-191 y AD-192).
- [AD-128](../interfaz-adaptativa/decisiones.md#ad-128-seguir-con-la-misma-fuente-al-cambiar-de-episodio): la regla que ya decide con qué fuente se sigue en otro episodio.
- [Decisiones de este corte](decisiones.md): AD-188 y AD-189.

## Fuera de este corte

- Descargar un solo episodio, elegir la fuente de cada uno, descargar solos los episodios nuevos y guardar una serie en otra carpeta.

## Riesgos

- Una serie larga tarda en prepararse: cada episodio pregunta a los addons y prueba hasta 6 fuentes, 3 episodios a la vez.
- Los enlaces directos pueden caducar mientras esperan en la cola. Esos episodios quedan detenidos y ofrecen reintentar.
- Si ninguna fuente del primer episodio responde, hay que desmarcar su temporada para seguir con otra.
- La interfaz se revisa con `docs/features/interfaz-adaptativa/diseno.md`. Las skills `product-design-rules` y `better-*` de AD-174 no están instaladas en el equipo donde se hizo este corte.

## Autorización

El usuario delegó las decisiones de este corte en el agente (2026-12-27), con commit y pruebas visuales. Reservado al usuario: el push y la aprobación final de lo delegado.
