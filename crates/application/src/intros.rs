//! Tiempos de las intros y de los créditos (HU-101, HU-125, AD-145).

use crate::{MetadataError, StreamTarget};

/// Una intro dentro del vídeo, en segundos desde su principio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intro {
    /// Dónde empieza.
    pub start_secs: f64,
    /// Dónde termina.
    pub end_secs: f64,
}

/// Unos créditos dentro del vídeo, en segundos desde su principio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Credits {
    /// Dónde empiezan.
    pub start_secs: f64,
    /// Dónde terminan; `None` si llegan hasta el final del vídeo.
    pub end_secs: Option<f64>,
}

/// Lo que se sabe de un vídeo. Vacío si no se conoce nada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timings {
    /// Sus intros.
    pub intros: Vec<Intro>,
    /// Sus créditos.
    pub credits: Vec<Credits>,
}

/// Puerto del servicio que sabe dónde están las intros y los créditos.
pub trait IntroFinder: Send + Sync {
    /// Tiempos de `target` en la versión que dura `duration_secs`.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar el servicio o su respuesta no se entiende.
    fn find(&self, target: &StreamTarget, duration_secs: f64) -> Result<Timings, MetadataError>;
}
