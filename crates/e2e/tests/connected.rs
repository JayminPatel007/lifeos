//! The `connected` scenario: the client's status line follows the real server
//! process as it comes up and goes away.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, shot, wait_for_label};
use egui_kittest::Harness;

const SCENARIO: &str = "connected";

#[test]
fn status_line_follows_the_server() {
    let mut stack = Stack::start();
    let server = stack.addr().into();
    let clock = Arc::new(FixedClock(NaiveDate::from_ymd_opt(2027, 1, 11).unwrap()));
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, clock));

    // Case 1: the client reaches the server and shows its version.
    wait_for_label(
        &mut harness,
        "Connected to server v",
        Duration::from_secs(10),
    );
    shot(&mut harness, SCENARIO, "connected");

    // Case 2: once the server is gone, the status line says so within 2 seconds.
    stack.stop_server();
    wait_for_label(&mut harness, "Server unreachable", Duration::from_secs(2));
    shot(&mut harness, SCENARIO, "unreachable");
}
