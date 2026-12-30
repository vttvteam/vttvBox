//! La mascota de una pantalla sin catálogo (HU-146): asoma entre pósteres vacíos y su cara dice qué
//! pasa. Cada gesto se ve una vez; quieta no pide fotogramas.

use crate::widgets::motion::ease;
use gpui::{
    Bounds, ContentMask, Corners, IntoElement, Pixels, RenderImage, Styled, Window, canvas, fill,
    point, px, rems, rgb, size,
};
use image::{Frame, Rgba, RgbaImage};
use smallvec::smallvec;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::Instant;

macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../../../../assets/icons/mango/", $name)).as_slice()
    };
}

/// Opacidad desde la que un punto del icono es dibujo: el suyo nunca llega al máximo.
const SOLID: u8 = 250;
/// Color de los ojos.
const CREAM: [u8; 3] = [0xFF, 0xF6, 0xE8];
/// Fondo de su póster, despierta y dormida.
const DAY: [f32; 3] = [251., 183., 47.];
const NIGHT: [f32; 3] = [64., 64., 64.];
/// Lo que se apagan los ojos cerrados.
const DIM: f32 = 0.5;

/// La fila de pósteres en la que asoma. Las medidas van en rem.
#[derive(Clone, Copy)]
pub(crate) struct Stage {
    /// Ancho, alto y color de cada póster. El del medio es el suyo y lleva su propio color.
    posters: &'static [(f32, f32, u32)],
    gap: f32,
    width: f32,
    height: f32,
    /// Lado de la mascota. Sobresale de su póster, que la recorta.
    size: f32,
    /// Cuánto baja respecto al centro de su póster.
    drop: f32,
    /// Radio de las esquinas, en píxeles.
    radius: f32,
    /// Su póster se apaga cuando duerme.
    darkens: bool,
}

/// El de la pantalla sin catálogo (HU-146).
pub(crate) const CATALOG: Stage = Stage {
    posters: &[
        (5.5, 8.25, 0x1A1A1A),
        (7., 10.5, 0x222222),
        (9., 13.5, 0),
        (7., 10.5, 0x222222),
        (5.5, 8.25, 0x1A1A1A),
    ],
    gap: 0.75,
    width: 37.,
    height: 13.5,
    size: 10.5,
    drop: 0.,
    radius: 8.,
    darkens: true,
};

/// El del panel sin fuentes (HU-150): tres pósteres y el suyo siempre amarillo.
pub(crate) const PANEL: Stage = Stage {
    posters: &[
        (3.75, 5.375, 0x202020),
        (6.5, 9.25, 0),
        (3.75, 5.375, 0x202020),
    ],
    gap: 0.75,
    width: 15.5,
    height: 9.25,
    size: 8.,
    drop: 2.,
    radius: 14.,
    darkens: false,
};

/// Altura de los ojos en el dibujo: el parpadeo cierra hacia ahí.
const EYES_AT: f32 = 0.45;

/// Qué está pasando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scene {
    /// Falta algo que hacer.
    Waiting,
    /// Se escribe en el campo; lleva cuántos caracteres.
    Typing(usize),
    /// Se comprueba lo escrito.
    Checking,
    /// Lo escrito no vale.
    Refused,
    /// Lo escrito vale.
    Accepted,
    /// No hay a quién preguntar.
    Asleep,
}

impl Scene {
    fn face(self) -> Face {
        match self {
            Self::Waiting | Self::Typing(_) | Self::Checking => Face::Wink,
            Self::Refused => Face::Naughty,
            Self::Accepted => Face::Love,
            Self::Asleep => Face::Asleep,
        }
    }

    /// Escribir más no es otra escena.
    fn same(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }

    /// Hacia dónde mira, en rem.
    fn look(self) -> [f32; 2] {
        match self {
            // Sigue lo escrito, que es lo que mide una clave.
            Self::Typing(typed) => [(typed.min(32) as f32 / 32. - 0.5) * 0.6, 0.45],
            _ => [0., 0.],
        }
    }

    /// Cuándo acaba su gesto, en milisegundos.
    fn length(self, first: bool) -> f32 {
        match self {
            Self::Waiting if first => 2900.,
            Self::Checking => 2100.,
            Self::Accepted | Self::Refused => 450.,
            Self::Asleep => SLEEP + 400.,
            Self::Waiting | Self::Typing(_) => 250.,
        }
    }
}

/// Lo que tarda en dormirse desde que se ve.
const SLEEP: f32 = 700.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Wink,
    Star,
    Love,
    Naughty,
    Asleep,
}

/// El cuerpo y los ojos de cada cara, en capas que se mueven por separado.
struct Layers {
    body: Arc<RenderImage>,
    eyes: [Arc<RenderImage>; 5],
}

/// `None` si algún dibujo no se pudo leer: entonces quedan solo los pósteres.
static LAYERS: LazyLock<Option<Layers>> = LazyLock::new(|| {
    let wink = icon!("original/redondo/256.png");
    let eyes = |png| layer(png, eye);
    Some(Layers {
        body: layer(wink, body)?,
        eyes: [
            eyes(wink)?,
            eyes(icon!("estrella/redondo/192.png"))?,
            eyes(icon!("amor/redondo/192.png"))?,
            eyes(icon!("traviesa/redondo/192.png"))?,
            layer(icon!("dormida/redondo/192.png"), |pixel| {
                let Rgba([r, g, b, a]) = eye(pixel);
                Rgba([r, g, b].map(|c| (f32::from(c) * DIM) as u8).into_rgba(a))
            })?,
        ],
    })
});

trait WithAlpha {
    fn into_rgba(self, a: u8) -> [u8; 4];
}

impl WithAlpha for [u8; 3] {
    fn into_rgba(self, a: u8) -> [u8; 4] {
        [self[0], self[1], self[2], a]
    }
}

/// Cuánto hay, de 0 a 255, entre `low` y `low + span`.
fn part(value: f32, low: f32, span: f32) -> u8 {
    (((value - low) / span).clamp(0., 1.) * 255.).round() as u8
}

/// Lo que no es fondo: el dibujo solo tiene negro, crema y ámbar, y el ámbar no tiene azul.
fn body(Rgba([r, _, b, a]): Rgba<u8>) -> Rgba<u8> {
    let amber = part(f32::from(r) - f32::from(b), 30., 160.);
    let solid = if a < SOLID { 0 } else { 255 - amber };
    Rgba([0, 0, 0, solid])
}

/// Los ojos.
fn eye(Rgba([_, _, b, a]): Rgba<u8>) -> Rgba<u8> {
    let alpha = if a < SOLID {
        0
    } else {
        part(b.into(), 60., 170.)
    };
    Rgba(CREAM.into_rgba(alpha))
}

fn layer(png: &[u8], pick: impl Fn(Rgba<u8>) -> Rgba<u8>) -> Option<Arc<RenderImage>> {
    let mut pixels: RgbaImage = image::load_from_memory(png).ok()?.into_rgba8();
    for pixel in pixels.pixels_mut() {
        let Rgba([r, g, b, a]) = pick(*pixel);
        // GPUI dibuja en BGRA.
        *pixel = Rgba([b, g, r, a]);
    }
    Some(Arc::new(RenderImage::new(smallvec![Frame::new(pixels)])))
}

/// Un instante de la mascota. Las distancias van en rem.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    face: Face,
    /// Cuánto están abiertos los ojos, de 0 a 1.
    lid: f32,
    look: [f32; 2],
    /// Cuánto se aparta de su sitio.
    shift: [f32; 2],
    /// De 0, de día, a 1, apagada.
    night: f32,
    /// Lo que falta para que cada par de pósteres esté en su sitio, de 0 a 1: el de fuera y el de
    /// dentro.
    posters: [f32; 2],
}

/// Lo que la mascota hace, desde cuándo y de dónde viene.
#[derive(Debug)]
pub(crate) struct Mascot {
    scene: Scene,
    entered: Instant,
    since: Instant,
    /// La cara y la mirada que tenía al empezar.
    face: Face,
    look: [f32; 2],
    looking: Instant,
}

/// Curva de lo que entra o cambia de sitio.
fn settle(t: f32) -> f32 {
    ease(0.2, 0.)(t.clamp(0., 1.))
}

/// `from` en 0 y `to` en 1.
fn mix(from: f32, to: f32, t: f32) -> f32 {
    from * (1. - t) + to * t
}

/// Cierra los ojos con una cara y los abre con otra, en 240 ms.
fn blink(t: f32, from: Face, to: Face) -> (Face, f32) {
    match t {
        _ if from == to => (to, 1.),
        ..0. => (from, 1.),
        ..90. => (from, mix(1., 0.05, settle(t / 90.))),
        _ => (to, mix(0.05, 1., settle((t - 90.) / 150.))),
    }
}

/// Un salto de 420 ms.
fn hop(t: f32) -> f32 {
    let up = match t {
        ..0. => 0.,
        ..168. => settle(t / 168.),
        _ => 1. - settle((t - 168.) / 252.),
    };
    -0.875 * up
}

/// Los puntos de `stops`, cada uno a `every` milisegundos del anterior, en línea recta.
fn along(t: f32, every: f32, stops: &[f32]) -> f32 {
    let at = (t / every).max(0.);
    let i = at as usize;
    match (stops.get(i), stops.get(i + 1)) {
        (Some(from), Some(to)) => mix(*from, *to, at.fract()),
        _ => 0.,
    }
}

fn ms(from: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(from).as_secs_f32() * 1000.
}

impl Mascot {
    fn new(scene: Scene, now: Instant) -> Self {
        Self {
            scene,
            entered: now,
            since: now,
            face: Face::Wink,
            look: [0., 0.],
            looking: now,
        }
    }

    /// Pasa a `scene` desde lo que se ve ahora.
    fn turn(&mut self, scene: Scene, now: Instant) {
        if scene == self.scene {
            return;
        }
        let pose = self.pose(now);
        if !scene.same(self.scene) {
            self.face = pose.face;
            self.since = now;
        }
        if scene.look() != pose.look {
            (self.look, self.looking) = (pose.look, now);
        }
        self.scene = scene;
    }

    /// Aún no se ha movido de la primera escena.
    fn first(&self) -> bool {
        self.since == self.entered
    }

    /// Si queda algo por animar.
    fn moving(&self, now: Instant) -> bool {
        ms(self.since, now) < self.scene.length(self.first())
            || ms(self.entered, now) < 500.
            || ms(self.looking, now) < 250.
    }

    /// Como queda al acabar el gesto. Es lo único que se ve con el movimiento reducido.
    fn rest(&self) -> Pose {
        Pose {
            face: self.scene.face(),
            lid: 1.,
            look: [0., 0.],
            shift: [0., 0.],
            night: f32::from(self.scene == Scene::Asleep),
            posters: [0., 0.],
        }
    }

    fn pose(&self, now: Instant) -> Pose {
        let (t, entered) = (ms(self.since, now), ms(self.entered, now));
        let mut pose = self.rest();
        let turned = settle(ms(self.looking, now) / 250.);
        let target = self.scene.look();
        pose.look = [0, 1].map(|i| mix(self.look[i], target[i], turned));
        (pose.face, pose.lid) = blink(t, self.face, pose.face);
        match self.scene {
            Scene::Waiting if self.first() => {
                (pose.face, pose.lid) = if t < 2600. {
                    blink(t - 1100., Face::Wink, Face::Star)
                } else {
                    blink(t - 2600., Face::Star, Face::Wink)
                };
                pose.shift[1] = hop(t - 1100.);
            }
            Scene::Checking => {
                pose.look[0] += along(t, 420., &[0., -0.55, 0.55, -0.55, 0.55, 0.]);
            }
            Scene::Refused => {
                pose.shift[0] = along(t, 76., &[0., -0.44, 0.375, -0.25, 0.125, 0.]);
            }
            Scene::Accepted => pose.shift[1] = hop(t),
            Scene::Asleep => {
                (pose.face, pose.lid) = blink(t - SLEEP, self.face, Face::Asleep);
                pose.night = settle((t - SLEEP) / 400.);
            }
            Scene::Waiting | Scene::Typing(_) => {}
        }
        pose.shift[1] += CATALOG.height * (1. - settle(entered / 450.));
        pose.posters = [200., 100.].map(|delay| 1. - settle((entered - delay) / 300.));
        pose
    }
}

/// La fila de pósteres con la mascota en `scene`. `state` recuerda qué hacía.
pub(crate) fn mascot(
    state: Rc<RefCell<Option<Mascot>>>,
    scene: Scene,
    stage: Stage,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let now = cx.background_executor().now();
            let mut state = state.borrow_mut();
            let mascot = state.get_or_insert_with(|| Mascot::new(scene, now));
            mascot.turn(scene, now);
            let pose = if cx.reduce_motion() {
                mascot.rest()
            } else {
                if mascot.moving(now) {
                    window.request_animation_frame();
                }
                mascot.pose(now)
            };
            paint(bounds, &pose, &stage, window);
        },
    )
    .flex_none()
    .w(rems(stage.width))
    .h(rems(stage.height))
}

fn paint(bounds: Bounds<Pixels>, pose: &Pose, stage: &Stage, window: &mut Window) {
    let rem = window.rem_size();
    let night = if stage.darkens { pose.night } else { 0. };
    let day = [0, 1, 2].map(|i| mix(DAY[i], NIGHT[i], night) / 255.);
    let amber = gpui::Rgba {
        r: day[0],
        g: day[1],
        b: day[2],
        a: 1.,
    };
    let mut x = bounds.left();
    let mut middle = bounds;
    let center = stage.posters.len() / 2;
    for (i, &(width, height, color)) in stage.posters.iter().enumerate() {
        // El par de fuera y el de dentro entran a destiempo.
        let missing = match i.abs_diff(center) {
            0 => 0.,
            1 => pose.posters[1],
            _ => pose.posters[0],
        };
        let area = size(rem * width, rem * height);
        let top = bounds.top() + (bounds.size.height - area.height) / 2. + rem * (missing * 0.75);
        let poster = Bounds::new(point(x, top), area);
        let mut color = rgb(color);
        color.a = 1. - missing;
        if i == center {
            (middle, color) = (poster, amber);
        }
        window.paint_quad(fill(poster, color).corner_radii(px(stage.radius)));
        x += area.width + rem * stage.gap;
    }
    let Some(layers) = LAYERS.as_ref() else {
        return;
    };
    let side = rem * stage.size;
    let corner = middle.center() - point(side / 2., side / 2.)
        + point(rem * pose.shift[0], rem * (pose.shift[1] + stage.drop));
    let whole = Bounds::new(corner, size(side, side));
    let eyes = Bounds::new(
        corner
            + point(
                rem * pose.look[0],
                rem * pose.look[1] + side * (EYES_AT * (1. - pose.lid)),
            ),
        size(side, side * pose.lid),
    );
    window.with_content_mask(Some(ContentMask { bounds: middle }), |window| {
        let face = &layers.eyes[pose.face as usize];
        for (at, image) in [(whole, &layers.body), (eyes, face)] {
            let painted = window.paint_image(at, at, Corners::default(), image.clone(), 0, false);
            if let Err(error) = painted {
                tracing::warn!(%error, "no se pudo dibujar la mascota");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// CA-146.1 y CA-146.6: entra una vez, hace su gesto y se queda quieta.
    #[test]
    fn it_peeks_in_greets_once_and_rests() {
        let start = Instant::now();
        let mascot = Mascot::new(Scene::Waiting, start);
        let pose = mascot.pose(start);
        assert_eq!(pose.shift[1], CATALOG.height, "empieza debajo de su póster");
        assert_eq!(pose.posters, [1., 1.]);
        assert_eq!(mascot.pose(after(start, 1500)).face, Face::Star);
        assert!(mascot.moving(after(start, 2800)));
        let end = after(start, 2900);
        assert!(!mascot.moving(end));
        assert_eq!(mascot.pose(end), mascot.rest());
    }

    /// Cada escena acaba quieta y en su cara, y ninguna salta al empezar.
    #[test]
    fn every_scene_starts_where_the_last_one_was_and_ends_at_rest() {
        let scenes = [
            Scene::Typing(3),
            Scene::Typing(32),
            Scene::Checking,
            Scene::Refused,
            Scene::Typing(1),
            Scene::Checking,
            Scene::Accepted,
            Scene::Asleep,
            Scene::Waiting,
        ];
        // También cambiando a medio gesto.
        for step in [3000, 130] {
            let mut now = Instant::now();
            let mut mascot = Mascot::new(Scene::Waiting, now);
            now = after(now, 3000);
            for scene in scenes {
                let before = mascot.pose(now);
                mascot.turn(scene, now);
                let first = mascot.pose(now);
                assert_eq!(first.face, before.face, "{scene:?}");
                for i in 0..2 {
                    assert!((first.look[i] - before.look[i]).abs() < 0.6, "{scene:?}");
                }
                now = after(now, step);
                if step == 3000 {
                    assert!(!mascot.moving(now), "{scene:?}");
                    let rest = Pose {
                        look: scene.look(),
                        ..mascot.rest()
                    };
                    assert_eq!(mascot.pose(now), rest, "{scene:?}");
                }
            }
        }
    }

    /// CA-146.4: se duerme una vez; volver a pintarla no lo repite.
    #[test]
    fn it_falls_asleep_once() {
        let start = Instant::now();
        let mut mascot = Mascot::new(Scene::Asleep, start);
        assert_eq!(mascot.pose(after(start, 500)).face, Face::Wink);
        let later = after(start, 5000);
        mascot.turn(Scene::Asleep, later);
        assert!(!mascot.moving(later));
        let pose = mascot.pose(later);
        assert_eq!((pose.face, pose.night), (Face::Asleep, 1.));
    }

    /// El cuerpo y los ojos salen del icono sin su fondo.
    #[test]
    fn the_layers_leave_the_background_out() {
        let layers = LAYERS.as_ref().unwrap();
        let alpha = |image: &RenderImage, x: usize, y: usize| {
            let side = usize::try_from(image.size(0).width.0).unwrap();
            image.as_bytes(0).unwrap()[(y * side + x) * 4 + 3]
        };
        assert_eq!(alpha(&layers.body, 80, 160), 255);
        for (x, y) in [(0, 0), (128, 6)] {
            assert_eq!(alpha(&layers.body, x, y), 0);
        }
        for eyes in &layers.eyes {
            let bytes = eyes.as_bytes(0).unwrap();
            let shown = bytes.chunks(4).filter(|pixel| pixel[3] > 128).count();
            assert!((200..4000).contains(&shown), "{shown}");
            assert_eq!(alpha(eyes, 0, 0), 0);
        }
    }
}
