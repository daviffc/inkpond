//! Platform-independent core of inkpond: simulation, ASCII composition and
//! software rasterization. Everything here is deterministic and testable
//! without a window system.

pub mod color;
pub mod grid;
pub mod math;
pub mod noise;
pub mod rng;
pub mod time;
