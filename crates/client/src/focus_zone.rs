use std::collections::{HashMap, HashSet};

use chrono::{Days, NaiveDate};
use domain::{
    Action, ActionId, ActionLink, DailyEntry, FocusView, LinkTitles, NotableItem, Priority,
    Project, ProjectId, RoutineId, Timing, Title, Topic, TopicSet, TrackedValue, TrackerEntry,
    TrackerId, TrackerLineup,
};
use egui::accesskit::Role;
use egui::{
    Align, Color32, ComboBox, Context, Frame, Id, Key, Layout, Margin, Panel, Popup, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, vec2,
};

use crate::daily_entry::{STAR_SIZE, Star, TodayEntry, star_button};
use crate::notables::{NotableAsk, NotableState, Notables, marked_title};
use crate::topic_chips::{RowTopics, TopicsAsk, row_topics};
use crate::tracked_day::TrackedDay;
use crate::widgets::{ERROR_COLOR, PILL_SIZE, PillStyle, pending_label, pill, row_button};
use crate::worker::{Command, SaveError, Worker};

/// In Focus Zone sort order, which is also the order of the Priority menu.
const PRIORITIES: [Priority; 8] = [
    Priority::Urgent,
    Priority::Scheduled,
    Priority::P1,
    Priority::P2,
    Priority::P3,
    Priority::P4,
    Priority::Quick,
    Priority::Reminder,
];
const DEFAULT_PRIORITY: Priority = Priority::P2;
const ROW_HEIGHT: f32 = 34.0;
const PRIORITY_MENU_WIDTH: f32 = 100.0;
const PROJECT_MENU_WIDTH: f32 = 150.0;
/// What the form row keeps free beside the New Action field for the
/// Priority and Project labels and menus, and the Add button.
const FORM_CONTROLS_WIDTH: f32 = 413.0;
/// The narrowest a row's Link menu gets, so short project names still
/// make a comfortable target.
const LINK_MENU_MIN_WIDTH: f32 = 160.0;
const NO_PROJECT: &str = "No project";
/// The side of a row's completion checkbox.
const CHECK_BOX_SIZE: f32 = 16.0;
/// Extra space between the checkbox and the priority pill.
const CHECK_GAP: f32 = 4.0;
/// Extra space between the star and the priority pill.
const STAR_GAP: f32 = 2.0;
/// Extra space between the priority pill and the title.
const TITLE_GAP: f32 = 6.0;
/// Fits "YYYY-MM-DD" in the row's Move to field.
const DATE_FIELD_WIDTH: f32 = 96.0;
/// The widest a row's Topic chips get, so the title keeps its room.
const CHIPS_MAX_WIDTH: f32 = 150.0;

/// The daily dashboard: what would make today a success, a form that creates
/// an Action for today, then today's open Actions and the ones completed
/// today, as the server last listed them, and the end-of-day reflection.
pub struct FocusZone {
    draft: Draft,
    list: List,
    /// Actions sent to the server that no list from it contains yet.
    saving: Vec<Action>,
    /// Rows that are changing their Action. A row without an entry is at
    /// rest and shows its controls.
    changes: HashMap<ActionId, Change>,
    /// The Active Projects by title, for the Project and Link menus.
    projects: Vec<Project>,
    routine_actions: RoutineActions,
    /// Today's daily entry: the stars, the strip, and the reflection.
    entry: TodayEntry,
    /// Today's Tracker values, under the reflection.
    values: TrackedDay,
}

/// The Do Dates of the listed Actions that belong to a Routine. A Routine
/// has at most one Action a day, so this tells whether **Add today** has
/// already made today's.
#[derive(Default)]
pub struct RoutineActions(HashSet<(RoutineId, NaiveDate)>);

impl RoutineActions {
    fn from_view(view: &FocusView) -> Self {
        let open = view.open.iter().map(|(action, _)| action);
        let actions = open.chain(&view.completed_today);
        RoutineActions(
            actions
                .filter_map(|action| match action.link() {
                    ActionLink::Routine(id) => Some((id, action.do_date())),
                    ActionLink::None | ActionLink::Project(_) => None,
                })
                .collect(),
        )
    }

    /// True when the Focus Zone lists an Action of `routine` due `on`.
    pub fn has(&self, routine: RoutineId, on: NaiveDate) -> bool {
        self.0.contains(&(routine, on))
    }
}

/// What the user is typing into the New Action form.
struct Draft {
    title: String,
    priority: Priority,
    project: Option<ProjectId>,
    error: Option<String>,
}

enum List {
    Loading,
    Loaded(FocusView, LinkTitles),
    Failed(String),
}

/// Where one row is in changing its Action. A row changes one thing at a time.
enum Change {
    /// The Move to field is open with what the user typed.
    EditingDate { text: String, error: Option<String> },
    /// Sent to the server. The row shows as pending.
    Sent(Request),
    /// The server stored it. The row stays pending until the list that
    /// shows it arrives.
    Stored(Request),
    /// The server refused it or could not be reached.
    Failed(String),
}

/// What a row asked the server to do with its Action.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Move,
    Complete,
    Reopen,
    Link,
    Topics,
}

impl Change {
    fn pending(&self) -> Option<Request> {
        match self {
            Change::Sent(request) | Change::Stored(request) => Some(*request),
            Change::EditingDate { .. } | Change::Failed(_) => None,
        }
    }
}

impl Request {
    fn pending_text(self) -> &'static str {
        match self {
            Request::Move => "Moving…",
            Request::Complete => "Completing…",
            Request::Reopen => "Reopening…",
            Request::Link => "Linking…",
            Request::Topics => "Saving…",
        }
    }
}

/// How one row shows its Action.
enum RowState<'a> {
    Open {
        timing: Timing,
        change: Option<&'a mut Change>,
    },
    Done {
        change: Option<&'a Change>,
    },
    Saving,
}

/// What the user asked of a row this frame.
enum RowEvent {
    Tomorrow,
    OpenMoveTo,
    MoveTo,
    CancelMoveTo,
    Complete,
    Reopen,
    /// Link the Action to this Project, or unlink it.
    Link(Option<ProjectId>),
    SetTopics(TopicSet),
    ToggleStar,
    Notable(NotableAsk),
}

impl FocusZone {
    /// Asks the server for today's list, the Active Projects, today's daily
    /// entry, and today's Tracker values right away.
    pub fn new(worker: &Worker, today: NaiveDate) -> Self {
        let zone = FocusZone {
            draft: Draft {
                title: String::new(),
                priority: DEFAULT_PRIORITY,
                project: None,
                error: None,
            },
            list: List::Loading,
            saving: Vec::new(),
            changes: HashMap::new(),
            projects: Vec::new(),
            routine_actions: RoutineActions::default(),
            entry: TodayEntry::new(worker, today),
            values: TrackedDay::new(worker, today),
        };
        zone.list(worker, today);
        zone
    }

    /// Asks again for what another zone or client may have changed: a
    /// Project made Active, an Action's Project, today's entry, or the
    /// Trackers. The current list shows until the new one arrives.
    pub fn reload(&mut self, worker: &Worker, today: NaiveDate) {
        self.list(worker, today);
        self.entry.reload(worker, today);
        self.values.reload(worker, today);
    }

    fn list(&self, worker: &Worker, today: NaiveDate) {
        worker.send(Command::ListFocus { today });
        worker.send(Command::ListActiveProjects);
    }

    pub fn daily_entry_loaded(&mut self, result: Result<DailyEntry, String>, worker: &Worker) {
        self.entry.loaded(result, worker);
    }

    pub fn daily_entry_saved(&mut self, result: Result<DailyEntry, SaveError>, worker: &Worker) {
        self.entry.saved(result, worker);
    }

    pub fn trackers_listed(&mut self, result: &Result<TrackerLineup, String>) {
        self.values.trackers_listed(result);
    }

    pub fn values_listed(&mut self, on: NaiveDate, result: Result<Vec<TrackerEntry>, String>) {
        self.values.values_listed(on, result);
    }

    pub fn value_set(
        &mut self,
        id: TrackerId,
        on: NaiveDate,
        result: Result<Option<TrackedValue>, String>,
        worker: &Worker,
    ) {
        self.values.value_set(id, on, result, worker);
    }

    /// Keeps the menus as they were when the Projects cannot be read.
    pub fn projects_listed(&mut self, result: Result<Vec<Project>, String>) {
        let Ok(projects) = result else {
            return;
        };
        if let Some(chosen) = self.draft.project
            && !projects.iter().any(|p| p.id() == chosen)
        {
            self.draft.project = None;
        }
        self.projects = projects;
    }

    pub fn action_created(
        &mut self,
        id: ActionId,
        result: Result<(), String>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        match result {
            Ok(()) => worker.send(Command::ListFocus { today }),
            Err(message) => {
                let Some(at) = self.saving.iter().position(|a| a.id() == id) else {
                    return;
                };
                let failed = self.saving.remove(at);
                if self.draft.title.is_empty() {
                    self.draft.title = failed.title().as_str().to_owned();
                    self.draft.priority = failed.priority();
                    self.draft.project = match failed.link() {
                        ActionLink::None | ActionLink::Routine(_) => None,
                        ActionLink::Project(id) => Some(id),
                    };
                }
                self.draft.error = Some(message);
            }
        }
    }

    /// The server's answer to a row's reschedule, completion, reopen, or
    /// link. A reschedule takes the Action's star away on the server, so
    /// today's entry is read again with the list.
    pub fn action_changed(
        &mut self,
        id: ActionId,
        result: Result<(), String>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        match result {
            Ok(()) => {
                if let Some(Change::Sent(request)) = self.changes.get(&id) {
                    let request = *request;
                    self.changes.insert(id, Change::Stored(request));
                    if request == Request::Move {
                        self.entry.reload(worker, today);
                    }
                }
                worker.send(Command::ListFocus { today });
            }
            Err(message) => {
                self.changes.insert(id, Change::Failed(message));
            }
        }
    }

    pub fn focus_listed(&mut self, result: Result<(FocusView, LinkTitles), String>) {
        self.list = match result {
            Ok((view, titles)) => {
                let open = |id: ActionId| view.open.iter().any(|(a, _)| a.id() == id);
                let listed =
                    |id: ActionId| open(id) || view.completed_today.iter().any(|a| a.id() == id);
                self.saving.retain(|s| !open(s.id()));
                // The worker answers in order, so this list already shows
                // every change the server stored.
                self.changes
                    .retain(|id, c| !matches!(c, Change::Stored(_)) && listed(*id));
                self.routine_actions = RoutineActions::from_view(&view);
                List::Loaded(view, titles)
            }
            Err(message) => List::Failed(message),
        };
    }

    /// What the last list says about each Routine's Actions. A list that
    /// failed keeps the one before it.
    pub fn routine_actions(&self) -> &RoutineActions {
        &self.routine_actions
    }

    /// Retries a list that failed, such as one sent before the server was
    /// up, and the Projects with it.
    pub fn reload_if_failed(&self, worker: &Worker, today: NaiveDate) {
        if let List::Failed(_) = self.list {
            self.list(worker, today);
        }
        self.entry.reload_if_failed(worker);
        self.values.reload_if_failed(worker);
    }

    /// `topics` is every Topic by title, for the rows' Topics… menus.
    /// `notables` marks the rows and holds their Link… menus' Notable entry.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        today: NaiveDate,
        topics: &[Topic],
        notables: &mut Notables,
    ) {
        ui.label(RichText::new("Focus Zone").size(26.0).strong());
        ui.label(RichText::new(today.format("%A, %-d %B %Y").to_string()).weak());
        ui.add_space(10.0);
        let view = match &self.list {
            List::Loaded(view, _) => Some(view),
            List::Loading | List::Failed(_) => None,
        };
        self.entry.strip(ui, view);
        ui.add_space(12.0);
        self.form(ui, worker, today);
        ui.add_space(10.0);
        ui.separator();
        Panel::bottom("end_of_day")
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin {
                top: 8,
                ..Margin::ZERO
            }))
            .show(ui, |ui| {
                self.entry.end_of_day(ui, worker);
                self.values.ui(ui, worker, today);
            });
        self.rows(ui, worker, today, topics, notables);
    }

    fn form(&mut self, ui: &mut Ui, worker: &Worker, today: NaiveDate) {
        let submitted = ui
            .horizontal(|ui| {
                let field = ui
                    .add(
                        TextEdit::singleline(&mut self.draft.title)
                            .hint_text("New Action")
                            .desired_width(ui.available_width() - FORM_CONTROLS_WIDTH),
                    )
                    .accessible_name("New Action");
                if field.changed() {
                    self.draft.error = None;
                }
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let label = ui.label("Priority");
                ComboBox::from_id_salt("priority")
                    .selected_text(priority_label(self.draft.priority))
                    .width(PRIORITY_MENU_WIDTH)
                    .show_ui(ui, |ui| {
                        for priority in PRIORITIES {
                            ui.selectable_value(
                                &mut self.draft.priority,
                                priority,
                                priority_label(priority),
                            );
                        }
                    })
                    .response
                    .labelled_by(label.id);
                let label = ui.label("Project");
                let chosen = self
                    .draft
                    .project
                    .and_then(|id| project_title(&self.projects, id))
                    .unwrap_or(NO_PROJECT);
                ComboBox::from_id_salt("project")
                    .selected_text(chosen)
                    .width(PROJECT_MENU_WIDTH)
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.draft.project, None, NO_PROJECT);
                        for project in &self.projects {
                            ui.selectable_value(
                                &mut self.draft.project,
                                Some(project.id()),
                                project.title().as_str(),
                            );
                        }
                    })
                    .response
                    .labelled_by(label.id);
                let clicked = ui.button("Add").clicked();
                if entered || clicked {
                    // Ready for the next Action.
                    field.request_focus();
                }
                entered || clicked
            })
            .inner;
        if submitted {
            self.submit(worker, today);
        }
        if let Some(error) = &self.draft.error {
            ui.label(RichText::new(error).color(ERROR_COLOR));
        }
    }

    /// Parses the title here so an empty one fails without a round trip.
    /// The server parses it again and has the last word.
    fn submit(&mut self, worker: &Worker, today: NaiveDate) {
        match Title::parse(&self.draft.title) {
            Err(e) => self.draft.error = Some(e.to_string()),
            Ok(title) => {
                let link = match self.draft.project {
                    None => ActionLink::None,
                    Some(id) => ActionLink::Project(id),
                };
                let action =
                    Action::create(ActionId::new(), title, today, self.draft.priority, link);
                self.saving.push(action.clone());
                worker.send(Command::CreateAction(action));
                self.draft.title.clear();
                self.draft.error = None;
            }
        }
    }

    fn rows(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        today: NaiveDate,
        topics: &[Topic],
        notables: &mut Notables,
    ) {
        let no_titles = LinkTitles::new();
        let (open, completed, titles) = match &self.list {
            List::Loading => (&[][..], &[][..], &no_titles),
            List::Loaded(view, titles) => (&view.open[..], &view.completed_today[..], titles),
            List::Failed(message) => {
                ui.label(
                    RichText::new(format!("Could not load today's Actions. {message}"))
                        .color(ERROR_COLOR),
                );
                (&[][..], &[][..], &no_titles)
            }
        };
        let active = open.len() + self.saving.len();
        if active == 0 && matches!(self.list, List::Loaded(..)) {
            ui.add_space(8.0);
            let text = if completed.is_empty() {
                "Nothing planned for today."
            } else {
                "All done for today."
            };
            ui.label(RichText::new(text).weak());
        }
        // Completed today shows only when it has Actions, under a heading
        // that takes one row.
        let done_rows = if completed.is_empty() {
            0
        } else {
            completed.len() + 1
        };
        let total = active + done_rows;
        if total == 0 {
            return;
        }
        let (saving, changes, projects, entry, marks) = (
            &self.saving,
            &mut self.changes,
            &self.projects[..],
            &self.entry,
            &*notables,
        );
        let mut asked = None;
        ScrollArea::vertical()
            .auto_shrink(false)
            .show_rows(ui, ROW_HEIGHT, total, |ui, range| {
                for i in range {
                    let (action, state) = if let Some((action, timing)) = open.get(i) {
                        let change = changes.get_mut(&action.id());
                        let state = RowState::Open {
                            timing: *timing,
                            change,
                        };
                        (action, state)
                    } else if i < active {
                        (&saving[i - open.len()], RowState::Saving)
                    } else if i == active {
                        completed_heading(ui, completed.len());
                        continue;
                    } else {
                        let action = &completed[i - active - 1];
                        let change = changes.get(&action.id());
                        (action, RowState::Done { change })
                    };
                    // A saving row has no list titles yet, so it names its
                    // Project from the menu it was chosen in. A listed row
                    // names its Project or Routine. A Routine's Action takes
                    // the Routine's title, so repeating it would read as a
                    // typo: such a row says "Routine" instead.
                    let project = match (&state, action.link()) {
                        (_, ActionLink::None) => None,
                        (RowState::Saving, ActionLink::Project(id)) => project_title(projects, id),
                        (_, link @ ActionLink::Routine(_)) => titles.get(&link).map(|t| {
                            if t == action.title() {
                                ROUTINE_TAG
                            } else {
                                t.as_str()
                            }
                        }),
                        (_, link) => titles.get(&link).map(Title::as_str),
                    };
                    let (star, notable) = match state {
                        RowState::Saving => (Star::None, NotableState::AtRest(None)),
                        RowState::Open { .. } | RowState::Done { .. } => (
                            entry.star(action),
                            marks.state(NotableItem::Action(action.id())),
                        ),
                    };
                    let row_view = RowView {
                        action,
                        project,
                        projects,
                        topics,
                        star,
                        notable,
                        notables: marks,
                    };
                    if let Some(event) = row(ui, row_view, state) {
                        asked = Some((action.id(), event));
                    }
                }
            });
        match asked {
            Some((_, RowEvent::Notable(ask))) => notables.ask(ask, ui.ctx(), worker),
            Some((id, event)) => self.row_event(ui.ctx(), id, event, worker, today),
            None => {}
        }
    }

    fn row_event(
        &mut self,
        ctx: &Context,
        id: ActionId,
        event: RowEvent,
        worker: &Worker,
        today: NaiveDate,
    ) {
        let (request, command) = match event {
            RowEvent::Tomorrow => (
                Request::Move,
                Command::RescheduleAction {
                    id,
                    to: today + Days::new(1),
                    today,
                },
            ),
            RowEvent::OpenMoveTo => {
                // One Move to field at a time keeps the list calm.
                self.changes
                    .retain(|_, c| !matches!(c, Change::EditingDate { .. }));
                self.changes.insert(
                    id,
                    Change::EditingDate {
                        text: String::new(),
                        error: None,
                    },
                );
                ctx.memory_mut(|m| m.request_focus(move_field_id(id)));
                return;
            }
            RowEvent::CancelMoveTo => {
                self.changes.remove(&id);
                return;
            }
            RowEvent::MoveTo => {
                let Some(Change::EditingDate { text, error }) = self.changes.get_mut(&id) else {
                    return;
                };
                match NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d") {
                    Ok(to) => (Request::Move, Command::RescheduleAction { id, to, today }),
                    Err(_) => {
                        *error = Some("Not a date".to_owned());
                        return;
                    }
                }
            }
            RowEvent::Complete => (Request::Complete, Command::CompleteAction { id, on: today }),
            RowEvent::Reopen => (Request::Reopen, Command::ReopenAction(id)),
            RowEvent::Link(project) => (Request::Link, Command::LinkAction { id, project }),
            RowEvent::SetTopics(topics) => {
                (Request::Topics, Command::SetActionTopics { id, topics })
            }
            RowEvent::Notable(_) => return,
            RowEvent::ToggleStar => {
                if let List::Loaded(view, _) = &self.list {
                    let open = view.open.iter().map(|(action, _)| action);
                    if let Some(action) = open.chain(&view.completed_today).find(|a| a.id() == id) {
                        self.entry.toggle_star(action, worker);
                    }
                }
                return;
            }
        };
        self.changes.insert(id, Change::Sent(request));
        worker.send(command);
    }
}

/// What one row shows besides its state.
struct RowView<'a> {
    action: &'a Action,
    /// The title of the Project or Routine the Action belongs to.
    project: Option<&'a str>,
    /// The Active Projects the Link menu offers.
    projects: &'a [Project],
    /// Every Topic, which the Topics… menu offers.
    topics: &'a [Topic],
    star: Star,
    /// The Action's Notable and whether it is changing.
    notable: NotableState<'a>,
    /// Where the Link… menu's Notable entry marks and unmarks.
    notables: &'a Notables,
}

/// Lays out one row and returns what the user asked of it this frame.
fn row(ui: &mut Ui, view: RowView<'_>, state: RowState<'_>) -> Option<RowEvent> {
    let action = view.action;
    let mut asked = None;
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let title = action.title().as_str();
    // A completed row recedes behind the open ones.
    let pill_strength = match state {
        RowState::Done { .. } => 0.55,
        RowState::Open { .. } | RowState::Saving => 1.0,
    };
    // One right-to-left layout for the whole row: the controls, then the
    // title, the priority pill and the checkbox, so the title gets whatever
    // width the controls leave. A nested layout costs about 0.6 µs a frame
    // on every visible row, so the row has none.
    let rect = ui
        .allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            // What the checkbox shows, and the event a click on it asks for.
            let (check, title_text) = match state {
                RowState::Saving => {
                    pending_label(ui, "Saving…");
                    (
                        Check {
                            checked: false,
                            click: None,
                        },
                        RichText::new(title).weak(),
                    )
                }
                RowState::Open { timing, change } => {
                    let pending = change.as_deref().and_then(Change::pending);
                    let notable_pending = matches!(view.notable, NotableState::Pending(_));
                    let at_rest = matches!(change.as_deref(), None | Some(Change::Failed(_)))
                        && !notable_pending;
                    asked = controls(ui, &view, change);
                    if let Some(set) = topics_control(ui, &view, at_rest) {
                        asked = Some(RowEvent::SetTopics(set));
                    }
                    if timing == Timing::Backlog {
                        ui.add_space(4.0);
                        let color = ui.visuals().warn_fg_color;
                        pill(ui, "Backlog", color, PillStyle::Outlined);
                    }
                    match pending {
                        Some(request) => (
                            Check {
                                checked: request == Request::Complete,
                                click: None,
                            },
                            RichText::new(title).weak(),
                        ),
                        None => (
                            Check {
                                checked: false,
                                click: Some(RowEvent::Complete),
                            },
                            RichText::new(title).strong(),
                        ),
                    }
                }
                RowState::Done { change } => {
                    let reopen = Check {
                        checked: true,
                        click: Some(RowEvent::Reopen),
                    };
                    let check = match change {
                        Some(Change::Sent(request) | Change::Stored(request)) => {
                            pending_label(ui, request.pending_text());
                            Check {
                                checked: *request != Request::Reopen,
                                click: None,
                            }
                        }
                        Some(Change::Failed(message)) => {
                            ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
                            reopen
                        }
                        Some(Change::EditingDate { .. }) | None => {
                            if let Some(event) = notable_controls(ui, &view, LinkOffer::Notable) {
                                asked = Some(event);
                            }
                            reopen
                        }
                    };
                    topics_control(ui, &view, false);
                    (check, RichText::new(title).weak().strikethrough())
                }
            };
            let gap = ui.spacing().item_spacing.x;
            let fixed = CHECK_BOX_SIZE
                + CHECK_GAP
                + STAR_SIZE
                + STAR_GAP
                + PILL_SIZE.x
                + TITLE_GAP
                + 3.0 * gap;
            let width = ui.available_width() - fixed;
            let notable = match view.notable {
                NotableState::AtRest(notable) | NotableState::Failed(notable, _) => notable,
                NotableState::Pending(_) => None,
            };
            marked_title(
                ui,
                title_text.size(15.0),
                view.project,
                width,
                Role::Label,
                notable,
            );
            ui.add_space(TITLE_GAP);
            let priority = action.priority();
            pill(
                ui,
                priority_label(priority),
                priority_color(priority).gamma_multiply(pill_strength),
                PillStyle::Filled,
            );
            ui.add_space(STAR_GAP);
            match view.star {
                // Keeps the pills of all rows in line.
                Star::None => ui.add_space(STAR_SIZE + gap),
                Star::Off | Star::On => {
                    if star_button(ui, view.star == Star::On, title, pill_strength) {
                        asked = Some(RowEvent::ToggleStar);
                    }
                }
            }
            ui.add_space(CHECK_GAP);
            if let Some(event) = check_box(ui, check, title) {
                asked = Some(event);
            }
        })
        .response
        .rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    asked
}

/// The row's completion checkbox. While the row is busy, it shows where its
/// Action is heading and has no `click`.
struct Check {
    checked: bool,
    /// What a click on it asks for.
    click: Option<RowEvent>,
}

/// Named "Complete <title>" on every row, so a screen reader says whether
/// the Action is done through the checkbox's checked state. It paints itself,
/// like `row_button`, because `egui::Checkbox` costs about 1 µs a frame on
/// every visible row.
fn check_box(ui: &mut Ui, check: Check, title: &str) -> Option<RowEvent> {
    let Check { checked, click } = check;
    let sense = if click.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(CHECK_BOX_SIZE), sense);
    response.widget_info(|| {
        WidgetInfo::selected(
            Role::CheckBox,
            click.is_some(),
            checked,
            format!("Complete {title}"),
        )
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let (fill, frame, mark) = if click.is_some() {
            (visuals.bg_fill, visuals.bg_stroke, visuals.fg_stroke)
        } else {
            let fade = ui.visuals().disabled_alpha();
            let fade =
                |stroke: Stroke| Stroke::new(stroke.width, stroke.color.gamma_multiply(fade));
            (
                visuals
                    .bg_fill
                    .gamma_multiply(ui.visuals().disabled_alpha()),
                fade(visuals.bg_stroke),
                fade(visuals.fg_stroke),
            )
        };
        let painter = ui.painter();
        painter.rect(rect, 4.0, fill, frame, StrokeKind::Inside);
        if checked {
            let mark_rect = rect.shrink(4.0);
            painter.line(
                vec![
                    mark_rect.left_center(),
                    mark_rect.center_bottom(),
                    mark_rect.right_top(),
                ],
                Stroke::new(1.6, mark.color),
            );
        }
    }
    if response.clicked() { click } else { None }
}

/// The heading row over the Actions completed today, with their count.
fn completed_heading(ui: &mut Ui, count: usize) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Max), |ui| {
        ui.set_min_size(size);
        ui.label(RichText::new("Completed today").strong());
        ui.label(RichText::new(count.to_string()).weak());
    });
}

/// The row's controls for linking and moving its Action, laid out right to
/// left. Each one is named after the Action so a screen reader can tell rows
/// apart.
fn controls(ui: &mut Ui, view: &RowView<'_>, change: Option<&mut Change>) -> Option<RowEvent> {
    let action = view.action;
    let title = action.title().as_str();
    match change {
        Some(Change::Sent(request) | Change::Stored(request)) => {
            pending_label(ui, request.pending_text());
            None
        }
        Some(Change::EditingDate { text, error }) => {
            let cancel = ui
                .button("Cancel")
                .accessible_name(format!("Cancel moving {title}"))
                .clicked();
            let confirm = ui
                .button("Move")
                .accessible_name(format!("Move {title}"))
                .clicked();
            let field = ui
                .add(
                    TextEdit::singleline(text)
                        .id(move_field_id(action.id()))
                        .hint_text("YYYY-MM-DD")
                        .desired_width(DATE_FIELD_WIDTH),
                )
                .accessible_name(format!("Move {title} to"));
            if field.changed() {
                *error = None;
            }
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if let Some(error) = error {
                ui.label(RichText::new(error.as_str()).color(ERROR_COLOR));
            }
            if cancel {
                Some(RowEvent::CancelMoveTo)
            } else if confirm || entered {
                Some(RowEvent::MoveTo)
            } else {
                None
            }
        }
        Some(Change::Failed(_)) | None => {
            if let NotableState::Pending(text) = view.notable {
                pending_label(ui, text);
                return None;
            }
            let link = notable_controls(ui, view, LinkOffer::ProjectsAndNotable);
            let move_to =
                row_button(ui, "Move to…", || format!("Move {title} to a date")).clicked();
            let tomorrow =
                row_button(ui, "Tomorrow", || format!("Move {title} to tomorrow")).clicked();
            if let Some(Change::Failed(message)) = change {
                ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
            }
            if link.is_some() {
                link
            } else if tomorrow {
                Some(RowEvent::Tomorrow)
            } else if move_to {
                Some(RowEvent::OpenMoveTo)
            } else {
                None
            }
        }
    }
}

/// What a row's **Link…** menu offers besides the Notable entry.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkOffer {
    /// An open row's: "No project" and each Active Project, unless the
    /// Action is a Routine's or there is no Project to choose.
    ProjectsAndNotable,
    /// A done row's: only marking and unmarking.
    Notable,
}

/// **Link…** with the menu it opens, and why the Action's Notable last
/// failed to change, if it did. While the Action's Notable is changing, the
/// row says so in their place.
fn notable_controls(ui: &mut Ui, view: &RowView<'_>, offer: LinkOffer) -> Option<RowEvent> {
    match view.notable {
        NotableState::Pending(text) => {
            pending_label(ui, text);
            None
        }
        NotableState::AtRest(_) => link_menu(ui, view, offer),
        NotableState::Failed(_, message) => {
            let asked = link_menu(ui, view, offer);
            ui.label(RichText::new(message).color(ERROR_COLOR));
            asked
        }
    }
}

/// **Link…** and the menu it opens: "No project", then each Active Project,
/// with the Action's own marked, then "Mark notable…" or "Unmark
/// notable". The Notable entry is always there, so the button always shows.
/// A Routine's Action stays its Routine's, so **Add today** still finds it:
/// its menu offers no Projects. Returns what the user chose.
fn link_menu(ui: &mut Ui, view: &RowView<'_>, offer: LinkOffer) -> Option<RowEvent> {
    const LINK: &str = "Link…";
    let current = match view.action.link() {
        ActionLink::None | ActionLink::Routine(_) => None,
        ActionLink::Project(id) => Some(id),
    };
    let projects = offer == LinkOffer::ProjectsAndNotable
        && match view.action.link() {
            ActionLink::Routine(_) => false,
            ActionLink::None => !view.projects.is_empty(),
            ActionLink::Project(_) => true,
        };
    let title = view.action.title().as_str();
    let button = row_button(ui, LINK, || format!("Link {title} to a project"));
    // Only a row whose menu is open pays for the popup.
    if !button.clicked() && !Popup::is_id_open(ui.ctx(), Popup::default_response_id(&button)) {
        return None;
    }
    let mut chosen = current;
    let mut asked = None;
    Popup::menu(&button).show(|ui| {
        ui.set_min_width(LINK_MENU_MIN_WIDTH);
        if projects {
            ui.selectable_value(&mut chosen, None, NO_PROJECT);
            for project in view.projects {
                ui.selectable_value(&mut chosen, Some(project.id()), project.title().as_str());
            }
            ui.separator();
        }
        let item = NotableItem::Action(view.action.id());
        asked = view.notables.menu_entry(ui, item, title, button.rect);
    });
    match asked {
        Some(ask) => Some(RowEvent::Notable(ask)),
        None => (chosen != current).then_some(RowEvent::Link(chosen)),
    }
}

/// The Action's Topics as chips, or **Topics…** when it has none, which
/// open the menu that sets them while the row is `at_rest`. A busy or done
/// row only shows its chips. Returns the Topics the user chose.
fn topics_control(ui: &mut Ui, view: &RowView<'_>, at_rest: bool) -> Option<TopicSet> {
    let chosen = row_topics(
        ui,
        RowTopics {
            all: view.topics,
            set: view.action.topics(),
            title: view.action.title().as_str(),
            noun: "An Action",
            max_width: CHIPS_MAX_WIDTH,
            enabled: at_rest,
            notable: None,
        },
    );
    match chosen {
        Some(TopicsAsk::Set(set)) if &set != view.action.topics() => Some(set),
        Some(TopicsAsk::Set(_) | TopicsAsk::Notable(_)) | None => None,
    }
}

const ROUTINE_TAG: &str = "Routine";

fn project_title(projects: &[Project], id: ProjectId) -> Option<&str> {
    projects
        .iter()
        .find(|p| p.id() == id)
        .map(|p| p.title().as_str())
}

fn move_field_id(id: ActionId) -> Id {
    Id::unique(("move_to", id))
}

fn priority_label(priority: Priority) -> &'static str {
    match priority {
        Priority::Urgent => "Urgent",
        Priority::Scheduled => "Scheduled",
        Priority::P1 => "P1",
        Priority::P2 => "P2",
        Priority::P3 => "P3",
        Priority::P4 => "P4",
        Priority::Quick => "Quick",
        Priority::Reminder => "Reminder",
    }
}

/// Readable on both the dark and the light theme.
fn priority_color(priority: Priority) -> Color32 {
    match priority {
        Priority::Urgent => Color32::from_rgb(229, 83, 75),
        Priority::Scheduled => Color32::from_rgb(230, 145, 56),
        Priority::P1 => Color32::from_rgb(72, 145, 235),
        Priority::P2 => Color32::from_rgb(64, 170, 190),
        Priority::P3 => Color32::from_rgb(130, 150, 175),
        Priority::P4 => Color32::from_rgb(140, 140, 140),
        Priority::Quick => Color32::from_rgb(76, 175, 110),
        Priority::Reminder => Color32::from_rgb(170, 120, 225),
    }
}
