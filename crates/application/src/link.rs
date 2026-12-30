//! Calidad de la conexión (AD-25): se mide la descarga de un póster y se complementa con
//! las caídas observadas al consultar a los addons.

use crate::{Connection, MetadataError, StreamError, StreamsReport};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Con esta velocidad o menos la conexión es lenta (RNF-04.1: "15 Mbps o menos").
pub const SLOW_AT_OR_BELOW_MBPS: f64 = 15.0;
/// Máximo de cada descarga de una medición.
pub const SAMPLE_BYTES: u64 = 1024 * 1024;
/// Con menos bytes que estos no hay medida (el póster era pequeño o la lectura falló).
pub const MIN_SAMPLE_BYTES: u64 = 256 * 1024;

/// Lo descargado y lo que tardó, sin contar la espera de la primera respuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedSample {
    /// Bytes leídos.
    pub bytes: u64,
    /// Tiempo de lectura.
    pub elapsed: Duration,
}

impl SpeedSample {
    /// Megabits por segundo, o `None` si no se leyó lo bastante para medir.
    pub fn mbps(&self) -> Option<f64> {
        if self.bytes < MIN_SAMPLE_BYTES {
            return None;
        }
        // Un reloj sin resolución (0 s) es una descarga instantánea, no una división por cero.
        let secs = self.elapsed.as_secs_f64().max(1e-6);
        Some(self.bytes as f64 * 8.0 / secs / 1e6)
    }
}

/// Puerto de la medición: descarga hasta `SAMPLE_BYTES`, alguna vez más en una conexión
/// rápida, de un recurso del proveedor de metadatos, que la aplicación ya contacta (AD-25).
pub trait LinkProbe: Send + Sync {
    /// Mide con el póster `poster` (el de `Title::poster`).
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede descargar la muestra.
    fn sample(&self, poster: &str) -> Result<SpeedSample, MetadataError>;
}

#[derive(Default)]
struct State {
    measured: Connection,
    mbps: Option<f64>,
    dropped: bool,
}

impl State {
    fn current(&self) -> (Connection, Option<f64>) {
        let connection = if self.dropped {
            Connection::Slow
        } else {
            self.measured
        };
        (connection, self.mbps)
    }
}

/// Decide la calidad de la conexión: la medición de velocidad, más las caídas (AD-25 A y C).
pub struct ConnectionMonitor {
    probe: Arc<dyn LinkProbe>,
    state: Mutex<State>,
    /// Ya hay una medición aparte en curso.
    measuring: AtomicBool,
}

impl ConnectionMonitor {
    /// Crea el monitor, que mide con `probe`. Hasta la primera medida la conexión es estable.
    pub fn new(probe: Arc<dyn LinkProbe>) -> Self {
        Self {
            probe,
            state: Mutex::default(),
            measuring: AtomicBool::new(false),
        }
    }

    /// `refresh` en un hilo aparte, de uno en uno: varios a la vez se repartirían el ancho de
    /// banda y medirían de menos (AD-242).
    pub(crate) fn refresh_apart(self: &Arc<Self>, poster: String) {
        if self.measuring.swap(true, Ordering::SeqCst) {
            return;
        }
        let monitor = self.clone();
        let spawned = std::thread::Builder::new()
            .name("link-probe".into())
            .spawn(move || {
                monitor.refresh(Some(&poster));
                monitor.measuring.store(false, Ordering::SeqCst);
            });
        // Sin hilo no hay medición nueva y la anterior sigue valiendo.
        if spawned.is_err() {
            self.measuring.store(false, Ordering::SeqCst);
        }
    }

    /// La conexión según lo último que se midió, sin medir (AD-242).
    pub fn current(&self) -> (Connection, Option<f64>) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .current()
    }

    /// Mide de nuevo con `poster` y devuelve la velocidad medida y la conexión que
    /// corresponde. Sin póster, con un error o con menos de `MIN_SAMPLE_BYTES` no hay
    /// medida y vale la anterior, o `Stable` si no la hay; si la última consulta a un addon se agotó (caída),
    /// la conexión es `Slow` aunque la medida sea buena.
    pub fn refresh(&self, poster: Option<&str>) -> (Connection, Option<f64>) {
        // Un error de la medición (ya registrado por el adaptador) equivale a no tener medida.
        let mbps = poster
            .and_then(|poster| self.probe.sample(poster).ok())
            .and_then(|sample| sample.mbps());
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mbps) = mbps {
            state.mbps = Some(mbps);
            state.measured = if mbps <= SLOW_AT_OR_BELOW_MBPS {
                Connection::Slow
            } else {
                Connection::Stable
            };
        }
        state.current()
    }

    /// Anota el resultado de una consulta a los addons. Si alguno agotó su espera, la
    /// siguiente consulta usa la espera de `Slow` (AD-25 C); si ninguno, se limpia.
    pub fn record(&self, report: &StreamsReport) {
        let dropped = report
            .failures()
            .any(|(_, error)| *error == StreamError::TimedOut);
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped = dropped;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AddonStreams, StreamsReport};
    use std::sync::Mutex;

    struct FakeProbe(Mutex<Vec<Result<SpeedSample, MetadataError>>>);

    impl FakeProbe {
        fn monitor(samples: Vec<Result<SpeedSample, MetadataError>>) -> ConnectionMonitor {
            ConnectionMonitor::new(Arc::new(Self(Mutex::new(samples))))
        }
    }

    impl LinkProbe for FakeProbe {
        fn sample(&self, _: &str) -> Result<SpeedSample, MetadataError> {
            self.0.lock().unwrap().remove(0)
        }
    }

    /// `bytes` descargados en `ms` milisegundos.
    fn sample(bytes: u64, ms: u64) -> Result<SpeedSample, MetadataError> {
        Ok(SpeedSample {
            bytes,
            elapsed: Duration::from_millis(ms),
        })
    }

    fn report(results: Vec<Result<(), StreamError>>) -> StreamsReport {
        StreamsReport {
            installed: 1,
            addons: results
                .into_iter()
                .enumerate()
                .map(|(i, result)| AddonStreams {
                    addon: format!("addon {i}"),
                    result: result.map(|()| vec![]),
                })
                .collect(),
            connection: Connection::Stable,
            mbps: None,
        }
    }

    #[test]
    fn mbps_uses_megabits_of_the_bytes_read() {
        // 1 MiB en 1 s son 8,39 Mbps.
        let mbps = sample(SAMPLE_BYTES, 1000).unwrap().mbps().unwrap();
        assert!((mbps - 8.388_608).abs() < 1e-6, "{mbps}");
    }

    #[test]
    fn a_fast_download_is_stable_and_a_slow_one_is_slow() {
        let monitor = FakeProbe::monitor(vec![
            sample(SAMPLE_BYTES, 100),  // 83,9 Mbps
            sample(SAMPLE_BYTES, 1000), // 8,4 Mbps
        ]);
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Stable);
        let (connection, mbps) = monitor.refresh(Some("p"));
        assert_eq!(connection, Connection::Slow);
        assert!(mbps.unwrap() < SLOW_AT_OR_BELOW_MBPS);
    }

    #[test]
    fn exactly_15_mbps_is_slow_and_just_above_is_stable() {
        // 1 875 000 bytes por segundo son exactamente 15 Mbps.
        let monitor = FakeProbe::monitor(vec![sample(1_875_000, 1000), sample(1_875_001, 1000)]);
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Slow);
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Stable);
    }

    #[test]
    fn without_enough_bytes_there_is_no_measure_and_the_connection_is_assumed_stable() {
        let monitor = FakeProbe::monitor(vec![
            sample(MIN_SAMPLE_BYTES - 1, 5000),
            sample(MIN_SAMPLE_BYTES, 5000), // 0,4 Mbps, ya cuenta como medida
        ]);
        assert_eq!(monitor.refresh(Some("p")), (Connection::Stable, None));
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Slow);
    }

    #[test]
    fn a_failed_probe_or_a_movie_without_poster_assume_stable() {
        let monitor = FakeProbe::monitor(vec![Err(MetadataError::Unavailable("x".into()))]);
        assert_eq!(monitor.refresh(Some("p")), (Connection::Stable, None));
        // Sin póster ni siquiera se llama a la medición (la lista de muestras está vacía).
        assert_eq!(monitor.refresh(None), (Connection::Stable, None));
    }

    #[test]
    fn a_timed_out_addon_makes_the_next_query_slow_and_a_clean_one_clears_it() {
        let fast = || sample(SAMPLE_BYTES, 100);
        let monitor = FakeProbe::monitor(vec![fast(), fast(), fast(), fast()]);
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Stable);
        monitor.record(&report(vec![Err(StreamError::TimedOut)]));
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Slow);
        monitor.record(&report(vec![Ok(())]));
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Stable);
        // Un fallo que no es de tiempo no cuenta como caída.
        monitor.record(&report(vec![Err(StreamError::InvalidResponse("x".into()))]));
        assert_eq!(monitor.refresh(Some("p")).0, Connection::Stable);
    }
}
