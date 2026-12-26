//! Pure-Rust USB PD / e-marker decoding and macOS port snapshot parsing.

pub mod log;
pub mod model;
pub mod parse;
pub mod pd;
pub mod provider;
pub mod verdict;
pub mod vendors;

pub use model::*;
pub use provider::PortProvider;
pub use verdict::{compute_verdict, ClaimedWattage, Verdict, VerdictResult};