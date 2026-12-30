//! Banderas locales de flag-icons 7.10.0 (licencia en assets/flags/LICENSE).
use super::icon;
use gpui::{FontWeight, Image, ImageFormat, Rgba, div, img, prelude::*, px};
use std::sync::{Arc, LazyLock};

// Cada recurso se decodifica bajo demanda y se reutiliza al buscar o reordenar.
macro_rules! flag {
    ($country:literal) => {{
        static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
            let svg = include_str!(concat!("../../../../assets/flags/", $country, ".svg"));
            Arc::new(Image::from_bytes(ImageFormat::Svg, sized(svg).into_bytes()))
        });
        IMAGE.clone()
    }};
}

/// Con el tamaño al que se ve. Sin él, GPUI la dibuja a 1280 × 960 y al reducirla se pierden
/// estrellas y franjas (CA-159.2).
fn sized(svg: &str) -> String {
    svg.replacen("<svg ", r#"<svg width="24" height="18" "#, 1)
}

/// Lo que acompaña al nombre de un idioma.
enum Mark {
    Flag(Arc<Image>),
    /// Un idioma conocido sin saber de qué país (AD-225).
    Letters(&'static str),
    /// No se sabe qué idioma es.
    Globe,
}

fn mark(language: domain::Language) -> Mark {
    Mark::Flag(match language.code() {
        "es-419" => flag!("mx"),
        "es" => return Mark::Letters("ES"),
        "es-ES" => flag!("es"),
        "en" => flag!("us"),
        "ja" => flag!("jp"),
        "fr" => flag!("fr"),
        "it" => flag!("it"),
        "de" => flag!("de"),
        "pt" => flag!("pt"),
        "ko" => flag!("kr"),
        "zh" => flag!("cn"),
        "ru" => flag!("ru"),
        "hi" | "te" | "ta" | "kn" | "ml" | "mr" => flag!("in"),
        "nan" => flag!("tw"),
        "nl" => flag!("nl"),
        "pl" => flag!("pl"),
        "lt" => flag!("lt"),
        "lv" => flag!("lv"),
        "et" => flag!("ee"),
        "cs" => flag!("cz"),
        "sk" => flag!("sk"),
        "sl" => flag!("si"),
        "hu" => flag!("hu"),
        "ro" => flag!("ro"),
        "bg" => flag!("bg"),
        "sr" => flag!("rs"),
        "hr" => flag!("hr"),
        "uk" => flag!("ua"),
        "el" => flag!("gr"),
        "da" => flag!("dk"),
        "fi" => flag!("fi"),
        "sv" => flag!("se"),
        "no" => flag!("no"),
        "tr" => flag!("tr"),
        "ar" => flag!("sa"),
        "fa" => flag!("ir"),
        "he" => flag!("il"),
        "vi" => flag!("vn"),
        "id" => flag!("id"),
        "ms" => flag!("my"),
        "th" => flag!("th"),
        "bn" => flag!("bd"),
        "ca" => flag!("es-ct"),
        "eu" => flag!("es-pv"),
        "gl" => flag!("es-ga"),
        "is" => flag!("is"),
        "hy" => flag!("am"),
        "ka" => flag!("ge"),
        "kk" => flag!("kz"),
        "mk" => flag!("mk"),
        "sq" => flag!("al"),
        "sw" => flag!("tz"),
        "tl" => flag!("ph"),
        "ur" => flag!("pk"),
        _ => return Mark::Globe,
    })
}

/// La etiqueta de idioma acompaña siempre al icono: su bandera, «ES» en un español sin precisar o
/// un globo, todos del mismo ancho (CA-159.1). Lo que no es bandera va en `ink`, el color del
/// texto de al lado.
pub(crate) fn language_flag(language: domain::Language, ink: Rgba) -> impl IntoElement {
    sized_flag(language, ink, (24., 18., 0.))
}

/// La de una insignia de la ficha en Escritorio: 16 × 12 con esquinas de 2.
pub(crate) fn badge_flag(language: domain::Language, ink: Rgba) -> impl IntoElement {
    sized_flag(language, ink, (16., 12., 2.))
}

fn sized_flag(
    language: domain::Language,
    ink: Rgba,
    (width, height, radius): (f32, f32, f32),
) -> impl IntoElement {
    let space = div()
        .w(px(24.))
        .h(px(18.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center();
    match mark(language) {
        Mark::Flag(image) => img(image)
            .w(px(width))
            .h(px(height))
            .rounded(px(radius))
            .flex_none()
            .into_any_element(),
        Mark::Letters(letters) => space
            .rounded(px(3.))
            .border_1()
            .border_color(ink)
            .text_color(ink)
            .text_size(px(10.))
            .line_height(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(letters)
            .into_any_element(),
        Mark::Globe => space
            .child(icon::glyph(icon::GLOBE, ink))
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Mark, mark, sized};
    use domain::Language;
    use std::sync::Arc;

    #[test]
    fn a_flag_is_drawn_at_the_size_it_is_seen() {
        let flag = sized(include_str!("../../../../assets/flags/us.svg"));
        assert!(flag.starts_with(r#"<svg width="24" height="18" "#));
        assert!(flag.contains(r#"viewBox="0 0 640 480""#));
    }

    /// AD-225: sin saber si es latino o de España no lleva la bandera de ninguno.
    #[test]
    fn a_plain_spanish_has_no_flag_and_differs_from_its_variants() {
        assert!(matches!(mark(Language::Spanish), Mark::Letters("ES")));
        assert!(matches!(mark(Language::OTHER), Mark::Globe));
        let [Mark::Flag(latam), Mark::Flag(spain)] = Language::SPANISH_VARIANTS.map(mark) else {
            panic!("las dos variantes llevan bandera");
        };
        assert!(!Arc::ptr_eq(&latam, &spain));
    }
}
