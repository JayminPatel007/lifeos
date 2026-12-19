use std::process::ExitCode;
use std::sync::Arc;

use client::{App, ServerAddr, SystemClock, WINDOW_SIZE};

const DEFAULT_SERVER: &str = "127.0.0.1:50051";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let server = match parse_server(&args) {
        Ok(server) => server,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let result = eframe::run_native(
        "LifeOS",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size(WINDOW_SIZE),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(App::new(cc, server, Arc::new(SystemClock))))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_server(args: &[String]) -> Result<ServerAddr, String> {
    let value = match args {
        [] => DEFAULT_SERVER,
        [flag, value] if flag == "--server" => value,
        _ => return Err("usage: client [--server <ip:port>]".into()),
    };
    value.parse().map_err(|e| {
        format!("--server {value:?} is not an IP address and port such as {DEFAULT_SERVER}: {e}")
    })
}
