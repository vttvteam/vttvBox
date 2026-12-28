> Estado: aprobado (por el usuario el 2026-12-27)
> Última actualización: 2026-12-27
> Modo: new-feature

# Requisitos: descarga de películas

Hoy una película solo se ve con conexión: lo que se reproduce es temporal y se borra al cerrar. Este corte cubre las películas. Las series van después, en `descarga-de-series`.

## Funcionales

### RF-39.1: Elegir qué fuente se descarga

Refines: RF-39
La persona debe poder abrir desde la ficha una lista con las fuentes que responden, de cualquier idioma, y conocer el tamaño exacto antes de descargar.
Fuente: petición del usuario (2026-12-27). Probar las 20 primeras y ofrecer más, y dejar fuera HLS, son propuestas del asistente que el usuario aprobó.

### RF-39.2: Elegir dónde se guarda

Refines: RF-39
La persona debe poder guardar la película dentro de la aplicación o en una carpeta que elija. Dentro de la aplicación, cada película va en su propia carpeta, con su identificador de IMDb, dentro de `download`.
Fuente: petición del usuario (2026-12-27).

### RF-39.3: Controlar la descarga

Refines: RF-39
La persona debe poder ver el avance, pausar, reanudar y cancelar. Al terminar un torrent se deja de compartir.
Fuente: dejar de compartir es propuesta del asistente aprobada por el usuario (2026-12-27). Pausar, reanudar y cancelar los propuso el asistente en la misma lista. [inferido: el detalle de cada estado]

### RF-39.4: Ver lo descargado sin internet

Refines: RF-39
Lo guardado dentro de la aplicación debe poder reproducirse desde Biblioteca sin conexión y verse en todos los perfiles.
Fuente: petición del usuario (2026-12-27). Que valga para todos los perfiles lo propuso el asistente y lo aprobó el usuario.

### RF-39.5: Ver mientras se descarga

Refines: RF-39
La persona debe poder reproducir una película que todavía se está descargando, tras saber que eso puede alargar la descarga y empeorar la reproducción.
Fuente: petición del usuario (2026-12-27).
