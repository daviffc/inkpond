//! Platform-independent core of inkpond: simulation, ASCII composition and
//! software rasterization. Everything here is deterministic and testable
//! without a window system.

pub mod color;
pub mod config;
pub mod engine;
pub mod grid;
pub mod math;
pub mod noise;
pub mod pacing;
pub mod pond;
pub mod raster;
pub mod rng;
pub mod scene;
pub mod time;
pub mod widgets;

pub use config::Config;
pub use engine::Engine;
