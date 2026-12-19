use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::clock::Clock;
use crate::focus_zone::FocusZone;
use crate::worker::{Command, Reply, ServerAddr, Worker};

/// The main window's size, which also fits the Focus Zone's list.
pub const WINDOW_SIZE: [f32; 2] = [720.0, 520.0];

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
    clock: Arc<dyn Clock>,
    focus_zone: FocusZone,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        server: ServerAddr,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let worker = Worker::spawn(server, cc.egui_ctx.clone());
        let focus_zone = FocusZone::new(&worker, clock.today());
        App {
            worker,
            connection: Connection::Connecting,
            heartbeat: Heartbeat::Due(Instant::now()),
            clock,
            focus_zone,
        }
    }

    fn receive_replies(&mut self) {
        while let Some(reply) = self.worker.try_recv() {
            match reply {
                Reply::Ping(version) => {
                    self.connection = match version {
                        Some(server_version) => {
                            self.focus_zone
                                .reload_if_failed(&self.worker, self.clock.today());
                            Connection::Connected { server_version }
                        }
                        None => Connection::Unreachable,
                    };
                    self.heartbeat = Heartbeat::Due(Instant::now() + PING_INTERVAL);
                }
                Reply::ActionCreated(id, result) => {
                    self.focus_zone
                        .action_created(id, result, &self.worker, self.clock.today());
                }
                Reply::ActionRescheduled(id, result) => {
                    self.focus_zone.action_rescheduled(
                        id,
                        result,
                        &self.worker,
                        self.clock.today(),
                    );
                }
                Reply::Focus(result) => self.focus_zone.focus_listed(result),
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
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(20))
            .show(ui, |ui| {
                self.focus_zone.ui(ui, &self.worker, self.clock.today());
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
