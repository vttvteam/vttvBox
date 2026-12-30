> Estado: aprobado por delegación (la usuaria, 2026-12-30: «Termines todos los pendientes y los sin empezar, completamente todos»); queda pendiente su revisión al volver
> Última actualización: 2026-12-30
> Modo: new-feature

# Decisiones: descargas en pósteres

## AD-246: Descargas como rejilla de pósteres en los dos modos

Date: 2026-12-30
Context: la dirección de AD-231 muestra Descargas como pósteres agrupados (pantallas 09 y 10).
Alternatives considered: la lista actual; la franja de pósteres de D3, que se descartó; una rejilla agrupada por Películas y Series.
Decision: rejilla agrupada, en PC y en TV.
Consequences: sustituye la lista de la pestaña. Pausar, reanudar y cancelar quedan en la página de la película o de la serie y en «Actividad» (HU-186).
Revisión del commit 8319644 (9 hallazgos), aplicada por Lía y Pablo el 2026-12-30, cada arreglo con su prueba:
- El resumen aclara que cuenta solo lo disponible sin conexión.
- El borrado elimina el archivo y solo el del episodio elegido.
- Una descarga completa en otra carpeta dice «Se liberan N GB».
- Sigue sin confirmación «Quitar de la lista», que es un comportamiento heredado.
Status: active

## AD-250: Un «…» en cada película completa para gestionarla sin conexión

Date: 2026-12-30
Context: con CA-188.3, aceptar sobre una película completa la reproduce, y quitarla o abrir su carpeta quedó solo en la ficha, que necesita internet.
Alternatives considered (comparadas con Andrés, Astra): A, un «…» en el póster; B, solo desde la ficha (sin conexión no se podría quitar); C, un menú al aceptar (obliga a confirmar cada reproducción); D, un modo «Gestionar descargas» (hay que subir a la cabecera y recordar el modo).
Decision: A, elegida por la usuaria sobre las maquetas `*-09c` a `*-09e` el 2026-12-30, con el foco del menú en marfil. El «…» solo aparece con el puntero o el foco encima (HU-193).
Consequences:
- En PC, con el menú abierto, el destino «Biblioteca» de la barra sigue en marfil: CA-193.2 («un solo marfil») no se cumple del todo ahí.
- Los títulos largos se cortan antes, porque dejan sitio al «…».
- Si la película está en una carpeta propia, la confirmación dice «Se quita de la lista. El vídeo sigue en su carpeta.», ya que la app no borra vídeos fuera de su carpeta (comportamiento de antes).
Status: active
