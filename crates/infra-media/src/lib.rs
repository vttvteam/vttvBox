//! Lector de las pistas que declara un archivo multimedia, para los adaptadores que lo
//! necesitan (AD-220).

mod reader;

#[cfg(any(test, feature = "fixtures"))]
pub use reader::fixtures;
pub use reader::{Unreadable, tracks};
