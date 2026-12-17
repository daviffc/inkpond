//! Platform-independent core of inkpond: simulation, ASCII composition and
//! software rasterization. Everything here is deterministic and testable
//! without a window system.

pub mod color;
pub mod config;
pub mod grid;
pub mod math;
pub mod noise;
pub mod pacing;
pub mod pond;
pub mod rng;
pub mod time;

pub use config::Config;
