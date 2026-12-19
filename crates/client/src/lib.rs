//! The LifeOS desktop client: an eframe `App` plus a gRPC worker thread.

mod app;
mod clock;
mod focus_zone;
mod worker;

pub use app::{App, WINDOW_SIZE};
pub use clock::{Clock, FixedClock, SystemClock};
pub use worker::ServerAddr;
