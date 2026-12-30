> Estado: aprobado el 2026-12-27
> Última actualización: 2026-12-27
> Modo: new-feature

# Historias de idiomas por perfil

## HU-133: Crear y editar el perfil

Cubre: RF-19.3.

**Historia.** Como espectador nuevo, quiero identificar mi nombre y ordenar mis idiomas sin tener que probar una película.

**Criterios de aceptación**

1. CA-133.1: Al crear o editar se ven el avatar, «Nombre del perfil», una ayuda sobre el orden, filas numeradas y los botones de guardar y cancelar o volver. Basta el nombre. No aparece el simulador.
2. CA-133.2: Se puede buscar entre las 41 opciones aportadas y el inglés, con iconos de bandera sin emojis y nombres completos. Se permite añadir, editar, quitar y reordenar con ratón, teclado y mando sin repetir audio.
3. CA-133.3: Cada audio muestra sus subtítulos o «Sin subtítulos». Se puede elegir una segunda opción distinta de la primera. Cancelar descarta los cambios.

## HU-134: Aplicar las prioridades del perfil

Cubre: RF-19.3.

**Historia.** Como espectador, quiero oír el primer audio disponible con sus propios subtítulos.

**Criterios de aceptación**

1. CA-134.1: Tras reiniciar se conservan el orden y las dos opciones de subtítulos por audio. Los perfiles anteriores conservan sus preferencias, incluso sin audio elegido.
2. CA-134.2: Con latino sin subtítulos antes de inglés con subtítulos latinos y luego castellanos, gana el audio latino si está disponible. Si solo hay inglés se usa la primera de esas pistas de subtítulos disponible.
3. CA-134.3: Sin ambos subtítulos se mantiene el audio seleccionado. Sin audio coincidente se conserva el predeterminado. La selección manual sigue disponible.
