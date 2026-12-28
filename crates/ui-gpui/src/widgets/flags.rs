//! Banderas locales de flag-icons 7.10.0 (licencia en assets/flags/LICENSE).
use gpui::{Image, ImageFormat, img, prelude::*, px};
use std::sync::{Arc, LazyLock};

// Cada recurso se decodifica bajo demanda y se reutiliza al buscar o reordenar.
macro_rules! flag {
    ($country:literal) => {{
        static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
            let bytes = include_bytes!(concat!("../../../../assets/flags/", $country, ".svg"));
            Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
        });
        IMAGE.clone()
    }};
}

/// La etiqueta de idioma acompaña siempre al icono.
pub(crate) fn language_flag(language: domain::Language) -> impl IntoElement {
    let image = match language.code() {
        "es-419" => flag!("mx"),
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
        "hi" | "te" | "ta" => flag!("in"),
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
        _ => return gpui::div().into_any_element(),
    };
    img(image)
        .w(px(24.))
        .h(px(18.))
        .flex_none()
        .into_any_element()
}
