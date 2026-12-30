//! Catálogo que no se puede mostrar (HU-145): qué pasa y la acción que lo resuelve.

use super::catalog::CatalogView;
use super::mascot::{CATALOG, Scene, mascot};
use crate::input::{self, Spot};
use crate::movie_view::download::Downloads;
use crate::shell::Destination;
use crate::theme;
use crate::widgets::button::{glass_button, ivory_button};
use application::DownloadState;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, ScrollHandle, accesskit::Role, div, prelude::*, rems,
};

/// Por qué no hay catálogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outage {
    /// Nadie puso una clave.
    NoKey,
    /// No se pudo leer la guardada.
    Vault,
    /// TMDB no acepta la que hay.
    Rejected,
    Offline,
    /// TMDB no responde, o cualquier motivo sin pantalla propia.
    Silent,
    /// Lo mismo, con el catálogo de un addon.
    AddonSilent,
}

impl Outage {
    /// La situación que describe un mensaje de `crate::messages`.
    pub(super) fn of(message: &str) -> Self {
        match message {
            crate::messages::NO_KEY => Self::NoKey,
            crate::messages::VAULT => Self::Vault,
            crate::messages::TMDB => Self::Rejected,
            crate::messages::OFFLINE => Self::Offline,
            _ => Self::Silent,
        }
    }

    /// Se resuelve poniendo una clave.
    pub(super) fn wants_key(self) -> bool {
        matches!(self, Self::NoKey | Self::Vault | Self::Rejected)
    }

    const fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::NoKey => (
                "Añade tu clave de TMDB",
                "Con ella vttvBox muestra películas y series. Es gratuita.",
            ),
            Self::Vault => (
                "No se pudo leer tu clave de TMDB",
                "El almacén de credenciales del sistema no responde. Vuelve a escribirla.",
            ),
            Self::Rejected => (
                "TMDB rechazó la clave",
                "Escribe otra para volver a ver el catálogo.",
            ),
            Self::Offline => (
                "Sin conexión",
                "Revisa tu red. Tu biblioteca sigue disponible.",
            ),
            Self::Silent => ("TMDB no responde", "Inténtalo de nuevo en unos minutos."),
            Self::AddonSilent => (
                "El catálogo no responde",
                "Inténtalo de nuevo en unos minutos o elige otro.",
            ),
        }
    }
}

/// Si hay algo descargado en la aplicación, que se ve sin conexión.
fn downloaded(cx: &App) -> bool {
    Downloads::get(cx).is_some_and(|downloads| {
        (downloads.list().iter().map(|of| &of.download))
            .any(|of| of.state == DownloadState::Done && of.folder.is_none())
    })
}

/// `content` en el centro de lo que queda de pantalla, con desplazamiento si no cabe.
pub(super) fn centered(scroll: &ScrollHandle, content: Div) -> AnyElement {
    let page = div()
        .id("outage")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col();
    input::page(page, scroll, |page| {
        page.child(
            div()
                .flex_grow(1.)
                .flex_shrink_0()
                .flex()
                .flex_col()
                .justify_center()
                .pb_12()
                .child(content),
        )
    })
    .into_any_element()
}

impl CatalogView {
    /// Qué pasa con el catálogo y cómo resolverlo. `retry` es el sitio del foco de «Reintentar»
    /// y lo que hace, o `None` si no hay nada que repetir.
    pub(super) fn outage(
        &self,
        outage: Outage,
        retry: Option<(Spot, impl Fn(&mut Self, &mut Context<Self>) + 'static)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (title, mut text) = outage.text();
        let saved = outage == Outage::Offline && downloaded(cx);
        if saved {
            text = "Revisa tu red. Tus descargas siguen disponibles.";
        }
        let scene = if outage.wants_key() {
            self.metadata.read(cx).scene(cx)
        } else {
            Scene::Asleep
        };
        let action = if outage.wants_key() {
            let label = match outage {
                Outage::Rejected => "Cambiar clave",
                _ => "Guardar clave",
            };
            self.metadata
                .update(cx, |panel, cx| panel.inline(label, cx))
        } else {
            div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap_1()
                .children(retry.map(|(spot, retry)| {
                    input::clickable(
                        ivory_button("outage-retry", "Reintentar"),
                        spot,
                        cx,
                        move |this, _, _, cx| retry(this, cx),
                    )
                }))
                .children((outage == Outage::Offline).then(|| {
                    input::clickable(
                        glass_button(
                            "outage-library",
                            if saved {
                                "Ir a Descargas"
                            } else {
                                "Ir a Biblioteca"
                            },
                        ),
                        Spot::new("outage/library"),
                        cx,
                        move |this, _, _, cx| {
                            if saved {
                                this.library.show_downloads();
                            }
                            this.go(Destination::Library, cx);
                            input::focus_initial(cx);
                        },
                    )
                }))
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .child(mascot(self.mascot.clone(), scene, CATALOG))
            .child(
                div()
                    .id("outage-text")
                    .role(Role::Status)
                    .aria_label(format!("{title}. {text}"))
                    .debug_selector(move || format!("outage-{outage:?}"))
                    .pt_10()
                    .pb_5()
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(rems(1.75))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(div().text_color(theme::text_secondary()).child(text)),
            )
            .child(action)
    }
}

/// Almacén de prueba con registro de operaciones y archivos opcionales.
#[cfg(test)]
#[derive(Default)]
pub(super) struct TestDownloads {
    pub(super) entries: Vec<application::Download>,
    pub(super) calls: std::sync::Mutex<Vec<(&'static str, i64)>>,
    pub(super) directory: Option<std::path::PathBuf>,
}

#[cfg(test)]
impl TestDownloads {
    pub(super) fn film() -> application::Download {
        application::Download {
            id: 1,
            imdb: "tt1".into(),
            title: application::SavedTitle {
                kind: domain::TitleKind::Movie,
                id: 1,
                name: "Descargada".into(),
                poster: None,
            },
            episode: None,
            detail: None,
            year: Some(2025),
            size: Some(1_000_000_000),
            received: 1_000_000_000,
            folder: None,
            file: "a.mkv".into(),
            state: DownloadState::Done,
        }
    }
}

#[cfg(test)]
impl application::DownloadStore for TestDownloads {
    fn list(&self) -> Result<Vec<application::Download>, application::DownloadError> {
        Ok(self.entries.clone())
    }
    fn add(
        &self,
        _: &application::NewDownload,
    ) -> Result<application::Download, application::DownloadError> {
        unreachable!()
    }
    fn source(&self, _: i64) -> Result<domain::StreamSource, application::DownloadError> {
        unreachable!()
    }
    fn partial(
        &self,
        _: &application::Download,
    ) -> Result<std::path::PathBuf, application::DownloadError> {
        unreachable!()
    }
    fn save(&self, _: i64, _: u64, _: Option<u64>) -> Result<(), application::DownloadError> {
        Ok(())
    }
    fn finish(
        &self,
        _: &application::Download,
    ) -> Result<(String, u64), application::DownloadError> {
        unreachable!()
    }
    fn discard(&self, of: &application::Download) -> Result<(), application::DownloadError> {
        self.calls.lock().unwrap().push(("discard", of.id));
        Ok(())
    }
    fn delete(&self, of: &application::Download) -> Result<(), application::DownloadError> {
        self.calls.lock().unwrap().push(("delete", of.id));
        if let Some(directory) = &self.directory {
            std::fs::remove_file(directory.join(&of.file))
                .map_err(|error| application::DownloadError::Storage(error.to_string()))?;
        }
        Ok(())
    }
    fn file(&self, of: &application::Download) -> Option<std::path::PathBuf> {
        match &self.directory {
            Some(directory) => {
                let file = directory.join(&of.file);
                file.is_file().then_some(file)
            }
            None => Some(std::path::PathBuf::from(&of.file)),
        }
    }
    fn open(
        &self,
        of: &application::Download,
    ) -> Result<Box<dyn application::MediaSource>, application::DownloadError> {
        self.calls.lock().unwrap().push(("open", of.id));
        let path = self.file(of).ok_or(application::DownloadError::NotYet)?;
        let bytes = std::fs::read(path)
            .map_err(|error| application::DownloadError::Storage(error.to_string()))?;
        Ok(Box::new(TestMedia(std::io::Cursor::new(bytes))))
    }
    fn keep(
        &self,
        _: &application::Download,
        _: &application::Extras,
    ) -> Result<(), application::DownloadError> {
        Ok(())
    }
    fn extras(&self, _: &application::Download) -> application::Extras {
        application::Extras::default()
    }
    fn free_space(&self, _: Option<&std::path::Path>) -> Option<u64> {
        None
    }
}

#[cfg(test)]
struct TestMedia(std::io::Cursor<Vec<u8>>);

#[cfg(test)]
impl application::MediaSource for TestMedia {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::io::Read::read(&mut self.0, buf)
    }

    fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
        std::io::Seek::seek(&mut self.0, std::io::SeekFrom::Start(offset))
    }

    fn size(&self) -> Option<u64> {
        Some(self.0.get_ref().len() as u64)
    }

    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_message_has_its_own_screen_and_the_rest_are_silence() {
        for (message, outage) in [
            (crate::messages::NO_KEY, Outage::NoKey),
            (crate::messages::VAULT, Outage::Vault),
            (crate::messages::TMDB, Outage::Rejected),
            (crate::messages::OFFLINE, Outage::Offline),
            (crate::messages::TITLES, Outage::Silent),
            ("otro motivo", Outage::Silent),
        ] {
            assert_eq!(Outage::of(message), outage);
        }
    }
}
