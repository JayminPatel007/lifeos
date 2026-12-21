use std::sync::Arc;
use std::time::{Duration, Instant};

use domain::Topic;

use crate::alignment_zone::AlignmentZone;
use crate::aspiration_dashboard::Item;
use crate::clock::Clock;
use crate::cycles_zone::CyclesZone;
use crate::focus_zone::FocusZone;
use crate::knowledge_zone::KnowledgeZone;
use crate::nav::{self, Zone};
use crate::notables::Notables;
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
    /// The zone on screen. Each zone keeps its state while the other shows.
    zone: Zone,
    focus_zone: FocusZone,
    alignment_zone: AlignmentZone,
    cycles_zone: CyclesZone,
    knowledge_zone: KnowledgeZone,
    /// Every Topic by title, as the server last listed them, for the
    /// Topics… menus and the forms that link to Topics.
    topics: Vec<Topic>,
    /// Every Notable, for the markers and Notable controls in every zone
    /// and for Remembrance.
    notables: Notables,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        server: ServerAddr,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let worker = Worker::spawn(server, cc.egui_ctx.clone());
        let focus_zone = FocusZone::new(&worker, clock.today());
        let alignment_zone = AlignmentZone::new(&worker);
        let cycles_zone = CyclesZone::new(&worker, clock.today());
        let knowledge_zone = KnowledgeZone::new(&worker, clock.today());
        let notables = Notables::new(&worker);
        App {
            worker,
            connection: Connection::Connecting,
            heartbeat: Heartbeat::Due(Instant::now()),
            clock,
            zone: Zone::Focus,
            focus_zone,
            alignment_zone,
            cycles_zone,
            knowledge_zone,
            topics: Vec::new(),
            notables,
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
                            self.alignment_zone.reload_if_failed(&self.worker);
                            self.cycles_zone
                                .reload_if_failed(&self.worker, self.clock.today());
                            self.knowledge_zone
                                .reload_if_failed(&self.worker, self.clock.today());
                            self.notables.reload_if_failed(&self.worker);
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
                Reply::ActionChanged(id, result) => {
                    self.focus_zone
                        .action_changed(id, result, &self.worker, self.clock.today());
                }
                Reply::Focus(result) => self.focus_zone.focus_listed(result),
                Reply::ActiveProjects(result) => self.focus_zone.projects_listed(result),
                Reply::AspirationCreated(id, result) => {
                    self.alignment_zone
                        .aspiration_created(id, result, &self.worker);
                }
                Reply::Aspirations(result) => self.alignment_zone.aspirations_listed(result),
                Reply::Dashboard(id, result) => self.alignment_zone.dashboard_loaded(id, result),
                Reply::GoalCreated(id, result) => {
                    self.alignment_zone.goal_created(id, result, &self.worker);
                }
                Reply::ProjectCreated(id, result) => {
                    self.alignment_zone
                        .project_created(id, result, &self.worker);
                }
                Reply::Pillars(result) => self.alignment_zone.pillars_loaded(result),
                Reply::PillarsSaved(result) => self.alignment_zone.pillars_saved(result),
                Reply::DailyEntry(result) => {
                    self.focus_zone.daily_entry_loaded(result, &self.worker);
                }
                Reply::DailyEntrySaved(result) => {
                    self.focus_zone.daily_entry_saved(result, &self.worker);
                }
                Reply::WeeklyReview(week, result) => {
                    self.cycles_zone.review_loaded(week, result, &self.worker);
                }
                Reply::WeeklyReviewSaved(week, result) => {
                    self.cycles_zone.review_saved(week, result, &self.worker);
                }
                Reply::AnnualReview(year, result) => {
                    self.cycles_zone.year_loaded(year, result, &self.worker);
                }
                Reply::AnnualReviewSaved(year, result) => {
                    self.cycles_zone.year_saved(year, result, &self.worker);
                }
                Reply::CurrentDuoCycle(result) => {
                    self.cycles_zone
                        .duo_loaded(result, &self.worker, self.clock.today());
                }
                Reply::DuoCycleCreated(result) => {
                    self.cycles_zone.duo_created(result, self.clock.today());
                }
                Reply::DuoCycleSaved(result) => {
                    self.cycles_zone
                        .duo_saved(result, &self.worker, self.clock.today());
                }
                Reply::Goals(result) => self.cycles_zone.goals_listed(result),
                Reply::Trackers(result) => {
                    self.focus_zone.trackers_listed(&result);
                    self.cycles_zone.trackers_listed(result, &self.worker);
                }
                Reply::TrackerDefined(id, result) => {
                    self.cycles_zone.tracker_defined(id, result, &self.worker);
                }
                Reply::TrackerSaved(id, result) => {
                    self.cycles_zone.tracker_saved(id, result, &self.worker);
                }
                Reply::TrackedValues(on, result) => self.focus_zone.values_listed(on, result),
                Reply::ValueSet(id, on, result) => {
                    self.focus_zone.value_set(id, on, result, &self.worker);
                }
                Reply::RoutineCreated(id, result) => {
                    self.alignment_zone
                        .routine_created(id, result, &self.worker);
                }
                Reply::ItemChanged(item, result) => {
                    self.alignment_zone
                        .change_answered(item, result, &self.worker);
                }
                Reply::Topics(result) => {
                    // A failed read keeps the Topics already shown.
                    if let Ok(listed) = &result {
                        self.topics = listed.iter().map(|(t, _)| t.clone()).collect();
                    }
                    self.knowledge_zone.topics_listed(result);
                }
                Reply::TopicCreated(id, result) => {
                    self.knowledge_zone.topic_created(id, result, &self.worker);
                }
                Reply::TopicPage(id, result) => self.knowledge_zone.page_loaded(id, result),
                Reply::NeuroBits(result) => {
                    self.knowledge_zone.neurobits_listed(result, &self.worker);
                }
                Reply::NeuroBitCreated(id, result) => {
                    self.knowledge_zone
                        .neurobit_created(id, result, &self.worker);
                }
                Reply::NeuroBitSaved(id, result) => {
                    self.knowledge_zone.neurobit_saved(id, result, &self.worker);
                }
                Reply::People(result) => self.knowledge_zone.people_listed(result),
                Reply::PersonCreated(id, result) => {
                    self.knowledge_zone.person_created(id, result, &self.worker);
                }
                Reply::PersonPage(id, result) => {
                    self.knowledge_zone.person_loaded(id, result, &self.worker);
                }
                Reply::PersonSaved(id, result) => {
                    self.knowledge_zone.person_saved(id, result, &self.worker);
                }
                Reply::InteractionSaved(person, id, result) => {
                    self.knowledge_zone
                        .interaction_saved(person, id, result, &self.worker);
                }
                Reply::Notables(result) => self.notables.listed(result),
                Reply::NotableChanged(item, result) => {
                    self.notables.changed(item, result, &self.worker);
                }
                Reply::RoutineAddedToday(id, result) => {
                    // Asks for the list before the dashboard, so the Routine
                    // reads "Added for today" once the dashboard arrives.
                    if result.is_ok() {
                        self.focus_zone.reload(&self.worker, self.clock.today());
                    }
                    self.alignment_zone
                        .change_answered(Item::Routine(id), result, &self.worker);
                }
            }
        }
    }

    /// Each zone shows what the other changed, such as an Action completed
    /// in the Focus Zone on its Project in the Alignment Zone.
    fn switched_from(&mut self, shown: Zone) {
        if shown == Zone::Cycles {
            self.cycles_zone.leave(&self.worker);
        }
        // A Topic made in the Knowledge tab shows in the other zones'
        // menus. The Knowledge tab asks for its own Topics.
        if self.zone != Zone::Knowledge {
            self.worker.send(Command::ListTopics);
        }
        // An item's title, or another client's mark, may have changed.
        self.notables.reload(&self.worker);
        let today = self.clock.today();
        match self.zone {
            Zone::Focus => self.focus_zone.reload(&self.worker, today),
            Zone::Alignment => self.alignment_zone.reload_dashboard(&self.worker),
            Zone::Cycles => self.cycles_zone.reload(&self.worker, today),
            Zone::Knowledge => self.knowledge_zone.reload(&self.worker, today),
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
        let shown = self.zone;
        egui::Panel::top("zones")
            .frame(
                egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 0)),
            )
            .show(ui, |ui| nav::tabs(ui, &mut self.zone));
        if self.zone != shown {
            self.switched_from(shown);
        }
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.label(status_text(&self.connection));
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(20))
            .show(ui, |ui| {
                let (worker, today, topics) = (&self.worker, self.clock.today(), &self.topics[..]);
                let notables = &mut self.notables;
                let mut remembrance = None;
                match self.zone {
                    Zone::Focus => self.focus_zone.ui(ui, worker, today, topics, notables),
                    Zone::Alignment => {
                        let routine_actions = self.focus_zone.routine_actions();
                        self.alignment_zone.ui(
                            ui,
                            worker,
                            today,
                            routine_actions,
                            topics,
                            notables,
                        );
                    }
                    Zone::Cycles => remembrance = self.cycles_zone.ui(ui, worker, today),
                    Zone::Knowledge => {
                        self.knowledge_zone.ui(ui, worker, topics, notables, today);
                    }
                }
                // A Notable count in the Year view opens its year's
                // Remembrance.
                if let Some(year) = remembrance {
                    self.knowledge_zone.show_remembrance(year);
                    self.zone = Zone::Knowledge;
                    self.switched_from(Zone::Cycles);
                }
            });
        self.notables
            .note_popup(ui.ctx(), &self.worker, self.clock.today());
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
