//! Lo que tarda cada paso hasta el primer fotograma (HU-180). `scripts/tiempos.py` lee estas líneas.
//! Solo nombres de paso y milisegundos: nunca direcciones, títulos, hashes ni datos del perfil.

use std::time::Instant;

/// El único destino que el registro deja pasar en DEBUG.
pub(crate) const TARGET: &str = "vttvbox::timing";

/// Los relojes de un intento de reproducir.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timing {
    /// Cuándo se abrió la ficha.
    pub(crate) opened: Instant,
    /// El clic del intento en curso.
    pub(crate) click: Option<Instant>,
    /// Ya se anotó la primera fuente válida; se hace una vez por ficha.
    pub(crate) valid: bool,
    /// Ya se anotó la propuesta.
    pub(crate) proposal: bool,
}

impl Timing {
    /// Relojes de una ficha recién abierta.
    pub(crate) fn new(opened: Instant) -> Self {
        Self {
            opened,
            click: None,
            valid: false,
            proposal: false,
        }
    }

    /// Anota que `step` ocurrió en `at`. Antes del clic, `ms_desde_clic` va como `-`.
    pub(crate) fn line(&self, step: &'static str, at: Instant) {
        let opened = at.saturating_duration_since(self.opened).as_millis();
        let click = (self
            .click
            .and_then(|click| at.checked_duration_since(click)))
        .map_or_else(|| "-".to_owned(), |after| after.as_millis().to_string());
        tracing::debug!(target: TARGET, paso = step, ms_desde_ficha = %opened, ms_desde_clic = %click);
    }
}
