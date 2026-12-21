//! The LifeOS desktop client: an eframe `App` plus a gRPC worker thread.

mod alignment_zone;
mod app;
mod aspiration_dashboard;
mod clock;
mod cycles_zone;
mod daily_entry;
mod focus_zone;
mod knowledge_zone;
mod nav;
mod neurobits;
mod notables;
mod people;
mod pillars;
mod remembrance;
mod topic_chips;
mod topic_page;
mod tracked_day;
mod tracker_rollup;
mod trackers;
mod versioned;
mod widgets;
mod worker;
mod year_review;

pub use app::{App, WINDOW_SIZE};
pub use clock::{Clock, FixedClock, SystemClock};
pub use worker::ServerAddr;
