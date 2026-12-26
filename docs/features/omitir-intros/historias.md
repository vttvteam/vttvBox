> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-26
> Modo: new-feature

# Historias de usuario: omitir intros

## HU-101: Omitir la intro

Cubre: RF-32.1 y RNF-18.1.

**Historia.** Como espectador, quiero saltar la intro de una película o de un episodio con un botón, para no buscar su final a mano.

**Criterios de aceptación.**

1. CA-101.1: En un episodio con intro conocida, el botón «Omitir intro» sale abajo a la derecha al empezar la intro y se va al terminar. Tiene el diseño de la píldora «Siguiente episodio» y se llena según pasa la intro. Sin controles está en la esquina, a 24 px de los bordes; con ellos sube a 24 px por encima de la banda y pasa a marfil. Al pulsarlo, el vídeo salta al final de la intro. Durante los primeros 500 ms tras salir los controles, un clic donde estaba también cuenta.
2. CA-101.2: En una película con intro conocida ocurre lo mismo.
3. CA-101.3: Enter y el botón principal del mando también la omiten. Espacio sigue pausando. Esc o «Atrás» quitan el botón sin salir del reproductor. Con el panel de pistas abierto no hay botón y las teclas son del panel.
4. CA-101.4: Si no hay intro conocida, no sale nada y el vídeo se ve como siempre.
5. CA-101.5: Si la API falla, tarda o no hay conexión con ella, el vídeo sigue sin pausas ni avisos en pantalla. El terminal muestra una nota corta, sin el título ni la dirección consultada.
6. CA-101.6: Al cambiar de episodio o de fuente no queda el botón del vídeo anterior.

**Estado.** por verificar (2026-12-24): faltan los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-145](decisiones.md#ad-145-theintrodb-da-los-tiempos-de-las-intros).

## HU-102: Apagar el botón de omitir intros

Cubre: RF-32.2.

**Historia.** Como espectador, quiero apagar esta función, para que no se consulte otro servicio con lo que veo.

**Criterios de aceptación.**

1. CA-102.1: En Configuración → General hay un interruptor «Omitir intros», encendido por defecto. Debajo dice que también rige el aviso del siguiente episodio al empezar los créditos (HU-125) y que los tiempos se consultan en TheIntroDB con el ID de IMDb del título.
2. CA-102.2: Apagado, no se consulta TheIntroDB ni sale el botón, y el aviso del siguiente episodio sale en los últimos 15 segundos (CA-80.1). La elección se recuerda al volver a abrir.

**Estado.** por verificar (2026-12-24): faltan los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-145](decisiones.md#ad-145-theintrodb-da-los-tiempos-de-las-intros).

## HU-125: Pasar de episodio al empezar los créditos

Cubre: RF-32.3 y RF-32.4. Petición del usuario del 2026-12-26.

**Historia.** Como espectador de una serie, quiero que «Siguiente episodio» y «Ver créditos» salgan en cuanto empiezan los créditos, para no esperar a los últimos segundos.

**Criterios de aceptación.**

1. CA-125.1: En un episodio con siguiente y con créditos conocidos, la tarjeta con «Siguiente episodio» y «Ver créditos» sale al empezar los créditos, aunque no se vean los controles, y dice cuánto falta para el final del vídeo. Antes de los créditos no sale nada.
2. CA-125.2: Si hay una escena tras los créditos, el aviso se va mientras dura y vuelve como píldora en los últimos 15 segundos (CA-80.1).
3. CA-125.3: «Ver créditos» y Esc quitan el aviso para ese episodio. Enter pasa al siguiente. Si no se toca nada, se pasa solo al terminar el vídeo, nunca antes (CA-80.3).
4. CA-125.4: Pasar al siguiente durante los créditos deja el episodio como visto, aunque no llegue al 90 %.
5. CA-125.5: Los créditos que empiezan antes de la mitad del vídeo o después de su final se descartan. Sin créditos conocidos, el aviso sale como en CA-80.1.
6. CA-125.6: Configuración → Acerca de nombra a TheIntroDB con su dirección, en «Intros y créditos».
7. CA-125.7: Con créditos conocidos, el siguiente episodio se busca 3 minutos antes de que empiecen, con las reglas de CA-81.1.

**Estado.** por verificar (2026-12-26): faltan los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-172](decisiones.md#ad-172-el-aviso-del-siguiente-episodio-sale-con-los-créditos).
