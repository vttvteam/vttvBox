//! Banderas locales de flag-icons 7.10.0 (licencia en assets/flags/LICENSE).
use super::icon;
use crate::theme;
use gpui::{Image, ImageFormat, div, img, prelude::*, px};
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

/// México arriba a la izquierda y España abajo a la derecha: español sin saber cuál (AD-214).
static SPANISH: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let mexico = include_str!("../../../../assets/flags/mx.svg");
    let spain = include_str!("../../../../assets/flags/es.svg");
    let svg = format!(
        r##"<svg width="24" height="18" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 480"><defs><clipPath id="half"><path d="M0 0H640L0 480z"/></clipPath></defs>{spain}<g clip-path="url(#half)">{mexico}</g><path stroke="#1c1c1c" stroke-width="36" d="M0 480L640 0"/></svg>"##
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
});

/// La etiqueta de idioma acompaña siempre al icono. Sin saber qué idioma es, lleva un globo del
/// mismo ancho (CA-159.1).
pub(crate) fn language_flag(language: domain::Language) -> impl IntoElement {
    let image = match language.code() {
        "es-419" => flag!("mx"),
        "es" => SPANISH.clone(),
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
        _ => {
            return div()
                .w(px(24.))
                .h(px(18.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .child(icon::glyph(icon::GLOBE, theme::text_secondary()))
                .into_any_element();
        }
    };
    img(image)
        .w(px(24.))
        .h(px(18.))
        .flex_none()
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::sized;

    #[test]
    fn a_flag_is_drawn_at_the_size_it_is_seen() {
        let flag = sized(include_str!("../../../../assets/flags/us.svg"));
        assert!(flag.starts_with(r#"<svg width="24" height="18" "#));
        assert!(flag.contains(r#"viewBox="0 0 640 480""#));
    }
}
