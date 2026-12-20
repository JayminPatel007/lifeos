//! The LifeOS desktop client: an eframe `App` plus a gRPC worker thread.

mod alignment_zone;
mod app;
mod aspiration_dashboard;
mod clock;
mod cycles_zone;
mod daily_entry;
mod focus_zone;
mod nav;
mod pillars;
mod versioned;
mod widgets;
mod worker;

pub use app::{App, WINDOW_SIZE};
pub use clock::{Clock, FixedClock, SystemClock};
pub use worker::ServerAddr;
