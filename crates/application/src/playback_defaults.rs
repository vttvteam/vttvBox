//! Valores iniciales de reproducción por perfil (HU-131).
use crate::Aspect;

/// Preferencias independientes de las pistas concretas del medio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackDefaults {
    /// Altura preferida o cero para automática.
    pub height: u32,
    /// Porcentaje de velocidad.
    pub speed: u32,
    /// Encuadre del vídeo.
    pub aspect: Aspect,
    /// Tamaño relativo del texto en porcentaje.
    pub scale: u32,
    /// Desfase en milisegundos.
    pub delay: i32,
    /// Descarga y subida en bytes/s. Cero desactiva el límite.
    pub limits: [u32; 2],
}
impl Default for PlaybackDefaults {
    fn default() -> Self {
        Self {
            height: 0,
            speed: 100,
            aspect: Aspect::Fit,
            scale: 100,
            delay: 0,
            limits: [0; 2],
        }
    }
}
/// Convierte MB/s a bytes/s sin redondear. Cero se reserva para Sin límite.
pub fn parse_limit(text: &str) -> Option<u32> {
    let normalized = text.trim().replace(',', ".");
    let (whole, fraction) = normalized.split_once('.').unwrap_or((&normalized, ""));
    if fraction.len() > 6
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || !whole.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let value = format!("{whole}{fraction:0<6}").parse::<u32>().ok()?;
    // Un bloque completo debe caber en la cuota y el intervalo mínimo es 1 ns.
    (16384..=1000000000).contains(&value).then_some(value)
}
/// MB/s editables con precisión de un byte.
pub fn format_limit(n: u32) -> String {
    format!("{},{:06}", n / 1000000, n % 1000000)
        .trim_end_matches('0')
        .trim_end_matches(',')
        .into()
}
#[test]
fn custom_rates_are_exact() {
    for n in [16384, 125000, 3750000, 1000000000] {
        assert_eq!(parse_limit(&format_limit(n)), Some(n));
    }
    assert_eq!(parse_limit("3.75"), Some(3750000));
    for bad in [
        "",
        "-1",
        "0",
        "0,0000001",
        "0.016383",
        "1000.000001",
        "4295",
        "NaN",
        "1..3",
    ] {
        assert_eq!(parse_limit(bad), None)
    }
}
