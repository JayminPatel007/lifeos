use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::clock::Clock;
use crate::worker::{Command, Reply, ServerAddr, Worker};

/// How often the client pings the server to keep the status line current.
const PING_INTERVAL: Duration = Duration::from_secs(1);

/// What the client knows about its link to the server.
enum Connection {
    Connecting,
    Connected { server_version: String },
    Unreachable,
}

/// When the next Ping goes out. One Ping is in flight at a time, so a slow
/// server never builds a queue of them.
enum Heartbeat {
    InFlight,
    Due(Instant),
}

pub struct App {
    worker: Worker,
    connection: Connection,
    heartbeat: Heartbeat,
    #[expect(
        dead_code,
        reason = "the Focus Zone reads today's date from it in P1.3"
    )]
    clock: Arc<dyn Clock>,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        server: ServerAddr,
        clock: Arc<dyn Clock>,
    ) -> Self {
        App {
            worker: Worker::spawn(server, cc.egui_ctx.clone()),
            connection: Connection::Connecting,
            heartbeat: Heartbeat::Due(Instant::now()),
            clock,
        }
    }

    fn receive_replies(&mut self) {
        while let Some(reply) = self.worker.try_recv() {
            match reply {
                Reply::Ping(version) => {
                    self.connection = match version {
                        Some(server_version) => Connection::Connected { server_version },
                        None => Connection::Unreachable,
                    };
                    self.heartbeat = Heartbeat::Due(Instant::now() + PING_INTERVAL);
                }
            }
        }
    }

    fn ping_when_due(&mut self, ctx: &egui::Context) {
        let Heartbeat::Due(at) = self.heartbeat else {
            return;
        };
        let now = Instant::now();
        if now < at {
            ctx.request_repaint_after(at - now);
            return;
        }
        self.worker.send(Command::Ping);
        self.heartbeat = Heartbeat::InFlight;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.receive_replies();
        self.ping_when_due(ui.ctx());
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.label(status_text(&self.connection));
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("LifeOS");
        });
    }
}

fn status_text(connection: &Connection) -> String {
    match connection {
        Connection::Connecting => "Connecting to server…".to_owned(),
        Connection::Connected { server_version } => {
            format!("Connected to server v{server_version}")
        }
        Connection::Unreachable => "Server unreachable".to_owned(),
    }
}
