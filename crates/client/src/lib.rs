//! The LifeOS desktop client: an eframe `App` plus a gRPC worker thread.

mod app;
mod clock;
mod worker;

pub use app::App;
pub use clock::{Clock, FixedClock, SystemClock};
pub use worker::ServerAddr;
