use std::collections::HashMap;

use chrono::NaiveDate;
use domain::{
    ActionId, Activity, AspirationDashboard, Goal, GoalId, GoalSection, GoalStatus, LifeAspiration,
    LifeAspirationId, NotableItem, Priority, Project, ProjectHealth, ProjectId, ProjectStatus,
    Routine, RoutineDays, RoutineId, RoutineStatus, Title, Topic, TopicSet,
};
use egui::accesskit::Role;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::focus_zone::RoutineActions;
use crate::notables::{NotableAsk, NotableState, Notables, marked_title};
use crate::topic_chips::{RowTopics, TopicsAsk, row_topics};
use crate::widgets::{
    ERROR_COLOR, PILL_SIZE, PillStyle, back_link, pending_label, pill, row_button,
    row_button_space, title_label,
};
use crate::worker::{Command, Worker};

/// A Goal row's first line, which its Topics line follows.
const GOAL_TITLE_LINE_HEIGHT: f32 = 36.0;
const TOPICS_LINE_HEIGHT: f32 = 20.0;
/// The title line, the Topics line, and space under them.
const GOAL_ROW_HEIGHT: f32 = GOAL_TITLE_LINE_HEIGHT + TOPICS_LINE_HEIGHT + 8.0;
/// A Goal still saving, which has no Topics line yet.
const SAVING_GOAL_ROW_HEIGHT: f32 = 40.0;
/// The height of a Project or Routine row.
const PROJECT_ROW_HEIGHT: f32 = 30.0;
/// How far a Goal's Projects and Routines sit to the right of the Goal.
const PROJECT_INDENT: f32 = 28.0;
/// Space inside a row at either end.
const ROW_PADDING: f32 = 10.0;
/// Extra space between a status pill and the title beside it.
const TITLE_GAP: f32 = 6.0;
/// Space between one Goal's section and the next.
const SECTION_GAP: f32 = 12.0;
/// Fits "Target 30 Sep 2027", so every row's target lines up on the right.
const TARGET_WIDTH: f32 = 124.0;
/// Fits "YYYY-MM-DD" in a target field.
const DATE_FIELD_WIDTH: f32 = 96.0;
/// What the Add goal row keeps free beside the New goal field for the
/// Target label, the target field, and the button.
const GOAL_FORM_CONTROLS_WIDTH: f32 = 225.0;
pub const ACTIVE_COLOR: Color32 = Color32::from_rgb(76, 175, 110);
pub const COMPLETED_COLOR: Color32 = Color32::from_rgb(72, 145, 235);
const IDLE_COLOR: Color32 = Color32::from_rgb(140, 140, 140);
const ON_HOLD_COLOR: Color32 = Color32::from_rgb(230, 145, 56);
const DROPPED_COLOR: Color32 = Color32::from_rgb(190, 120, 110);
/// The text of a Project row's Notable button, whose space a Routine row keeps.
const NOTABLE: &str = "Notable";
/// The priority of the Action that **Add today** makes, the Focus Zone's default.
const ROUTINE_PRIORITY: Priority = Priority::P2;

/// One aspiration with its Goals and each Goal's Projects and Routines, as
/// the server last sent them, with the forms that add to them.
pub struct Dashboard {
    /// The aspiration as the list showed it. The heading uses it until the
    /// dashboard arrives.
    aspiration: LifeAspiration,
    view: View,
    goal_draft: Draft,
    /// Goals sent to the server that no dashboard from it contains yet.
    saving_goals: Vec<Goal>,
    /// The Add project or Add routine form, open under one Goal at a time.
    child_form: Option<ChildForm>,
    /// Projects sent to the server that no dashboard from it contains yet.
    saving_projects: Vec<Project>,
    /// Routines sent to the server that no dashboard from it contains yet.
    saving_routines: Vec<Routine>,
    /// Rows that are changing. A row without an entry is at rest and shows
    /// its controls.
    changes: HashMap<Item, Change>,
}

/// A row of the tree that the user can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    Goal(GoalId),
    Project(ProjectId),
    Routine(RoutineId),
}

/// A status a row asked for.
#[derive(Clone, Copy)]
enum StatusChange {
    Goal(GoalId, GoalStatus),
    Project(ProjectId, ProjectStatus),
    Routine(RoutineId, RoutineStatus),
}

impl StatusChange {
    fn item(self) -> Item {
        match self {
            StatusChange::Goal(id, _) => Item::Goal(id),
            StatusChange::Project(id, _) => Item::Project(id),
            StatusChange::Routine(id, _) => Item::Routine(id),
        }
    }

    fn command(self, today: NaiveDate) -> Command {
        match self {
            StatusChange::Goal(id, to) => Command::SetGoalStatus { id, to, today },
            StatusChange::Project(id, to) => Command::SetProjectStatus { id, to },
            StatusChange::Routine(id, to) => Command::SetRoutineStatus { id, to },
        }
    }
}

/// What an inline form under a Goal adds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Child {
    Project,
    Routine,
}

/// The Add project or Add routine form under one Goal.
struct ChildForm {
    goal: GoalId,
    child: Child,
    /// A Routine has no target, so its form leaves `draft.target` empty.
    draft: Draft,
}

enum View {
    Loading,
    Loaded(AspirationDashboard),
    Failed(String),
}

/// What the user is typing into an Add goal, Add project or Add routine form.
#[derive(Default)]
struct Draft {
    title: String,
    target: String,
    error: Option<String>,
}

/// Where a row's change is. A row changes one thing at a time.
enum Change {
    Sent(Request),
    /// The server stored it. The row stays pending until the dashboard that
    /// shows it arrives.
    Stored(Request),
    /// The server refused it or could not be reached.
    Failed(String),
}

/// What a row asked the server to do.
#[derive(Clone, Copy)]
enum Request {
    Status,
    /// Make today's Action from a Routine.
    AddToday,
    /// Set a Goal's Topics.
    Topics,
}

impl Request {
    fn pending_text(self) -> &'static str {
        match self {
            Request::Status => "Updating…",
            Request::AddToday => "Adding…",
            Request::Topics => "Saving…",
        }
    }
}

/// What the user asked of the dashboard this frame.
enum Event {
    Back,
    AddGoal,
    SetStatus(StatusChange),
    SetTopics(GoalId, TopicSet),
    AddToday(RoutineId),
    OpenForm(GoalId, Child),
    CloseForm,
    /// Submits the open Add project or Add routine form.
    AddChild,
    Notable(NotableAsk),
}

impl Draft {
    /// Parses the title and the target here so a blank title or a bad date
    /// fails without a round trip. The server parses both again and has the
    /// last word.
    fn parse(&mut self) -> Option<(Title, NaiveDate)> {
        let parsed = Title::parse(&self.title)
            .map_err(|e| e.to_string())
            .and_then(|title| {
                NaiveDate::parse_from_str(self.target.trim(), "%Y-%m-%d")
                    .map(|target| (title, target))
                    .map_err(|_| "Not a date".to_owned())
            });
        match parsed {
            Ok(parsed) => Some(parsed),
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    /// Like `parse`, for a form with no target.
    fn parse_title(&mut self) -> Option<Title> {
        Title::parse(&self.title)
            .map_err(|e| self.error = Some(e.to_string()))
            .ok()
    }

    fn clear(&mut self) {
        *self = Draft::default();
    }

    /// Puts a create the server refused back into the form, unless the user
    /// has started typing the next one.
    fn refused(&mut self, title: &Title, target: Option<NaiveDate>, message: String) {
        if self.title.is_empty() {
            self.title = title.as_str().to_owned();
            self.target = target
                .map(|t| t.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
        }
        self.error = Some(message);
    }
}

impl Dashboard {
    /// Asks the server for the dashboard right away.
    pub fn open(aspiration: LifeAspiration, worker: &Worker) -> Self {
        worker.send(Command::GetAspirationDashboard(aspiration.id()));
        Dashboard {
            aspiration,
            view: View::Loading,
            goal_draft: Draft::default(),
            saving_goals: Vec::new(),
            child_form: None,
            saving_projects: Vec::new(),
            saving_routines: Vec::new(),
            changes: HashMap::new(),
        }
    }

    pub fn id(&self) -> LifeAspirationId {
        self.aspiration.id()
    }

    pub fn dashboard_loaded(&mut self, result: Result<AspirationDashboard, String>) {
        self.view = match result {
            Ok(dashboard) => {
                let listed = |item: Item| {
                    dashboard.goals.iter().any(|section| match item {
                        Item::Goal(id) => section.goal.id() == id,
                        Item::Project(id) => section.projects.iter().any(|(p, _)| p.id() == id),
                        Item::Routine(id) => section.routines.iter().any(|r| r.id() == id),
                    })
                };
                self.saving_goals.retain(|g| !listed(Item::Goal(g.id())));
                self.saving_projects
                    .retain(|p| !listed(Item::Project(p.id())));
                self.saving_routines
                    .retain(|r| !listed(Item::Routine(r.id())));
                // The worker answers in order, so this dashboard already
                // shows every change the server stored, and the Focus Zone
                // already lists the Action an **Add today** stored.
                self.changes
                    .retain(|item, c| !matches!(c, Change::Stored(_)) && listed(*item));
                self.aspiration = dashboard.aspiration.clone();
                View::Loaded(dashboard)
            }
            Err(message) => View::Failed(message),
        };
    }

    /// Retries a dashboard that failed, such as one asked for while the
    /// server was down.
    pub fn reload_if_failed(&self, worker: &Worker) {
        if let View::Failed(_) = self.view {
            self.reload(worker);
        }
    }

    pub fn reload(&self, worker: &Worker) {
        worker.send(Command::GetAspirationDashboard(self.id()));
    }

    pub fn goal_created(&mut self, id: GoalId, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => self.reload(worker),
            Err(message) => {
                let Some(at) = self.saving_goals.iter().position(|g| g.id() == id) else {
                    return;
                };
                let failed = self.saving_goals.remove(at);
                self.goal_draft
                    .refused(failed.title(), Some(failed.target()), message);
            }
        }
    }

    pub fn project_created(&mut self, id: ProjectId, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => self.reload(worker),
            Err(message) => {
                let Some(at) = self.saving_projects.iter().position(|p| p.id() == id) else {
                    return;
                };
                let failed = self.saving_projects.remove(at);
                self.form_for(failed.goal(), Child::Project).refused(
                    failed.title(),
                    Some(failed.target()),
                    message,
                );
            }
        }
    }

    pub fn routine_created(&mut self, id: RoutineId, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => self.reload(worker),
            Err(message) => {
                let Some(at) = self.saving_routines.iter().position(|r| r.id() == id) else {
                    return;
                };
                let failed = self.saving_routines.remove(at);
                self.form_for(failed.goal(), Child::Routine)
                    .refused(failed.title(), None, message);
            }
        }
    }

    /// The draft of the `child` form under `goal`. Reopens that form if the
    /// user closed it or opened another meanwhile.
    fn form_for(&mut self, goal: GoalId, child: Child) -> &mut Draft {
        let open = |f: &ChildForm| f.goal == goal && f.child == child;
        if !self.child_form.as_ref().is_some_and(open) {
            self.child_form = None;
        }
        &mut self
            .child_form
            .get_or_insert_with(|| ChildForm {
                goal,
                child,
                draft: Draft::default(),
            })
            .draft
    }

    /// The server's answer to a row's status change or **Add today**.
    pub fn change_answered(&mut self, item: Item, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => {
                if let Some(Change::Sent(request)) = self.changes.get(&item) {
                    let request = *request;
                    self.changes.insert(item, Change::Stored(request));
                }
                self.reload(worker);
            }
            Err(message) => {
                self.changes.insert(item, Change::Failed(message));
            }
        }
    }

    /// Returns true when the user asked to go back to the list. `routine_actions`
    /// tells which Routines already have an Action on `today`. `topics` is
    /// every Topic by title, for the Goals' Topics… menus. `notables` marks
    /// the Goals and Projects.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        today: NaiveDate,
        routine_actions: &RoutineActions,
        topics: &[Topic],
        notables: &mut Notables,
    ) -> bool {
        let mut asked = None;
        if back_link(ui, "Alignment Zone").clicked() {
            asked = Some(Event::Back);
        }
        ui.add_space(4.0);
        self.header(ui);
        ui.add_space(12.0);
        if let Some(event) = self.goal_form(ui) {
            asked = Some(event);
        }
        ui.add_space(8.0);
        ui.separator();
        if let Some(event) = self.goals(ui, today, routine_actions, topics, notables) {
            asked = Some(event);
        }
        match asked {
            Some(Event::Back) => return true,
            Some(Event::Notable(ask)) => notables.ask(ask, ui.ctx(), worker),
            Some(event) => self.handle(ui, event, worker, today),
            None => {}
        }
        false
    }

    fn header(&self, ui: &mut Ui) {
        let aspiration = &self.aspiration;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(aspiration.title().as_str())
                    .size(26.0)
                    .strong(),
            );
            ui.add_space(6.0);
            activity_pill(ui, aspiration.activity());
        });
        if !aspiration.why().is_empty() {
            ui.label(RichText::new(aspiration.why()).size(15.0).weak().italics());
        }
        match &self.view {
            View::Loading => {}
            View::Loaded(dashboard) => {
                if dashboard.needs_active_goal {
                    ui.add_space(12.0);
                    no_active_goal_prompt(ui);
                }
            }
            View::Failed(message) => {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Could not load this aspiration. {message}"))
                        .color(ERROR_COLOR),
                );
            }
        }
    }

    fn goal_form(&mut self, ui: &mut Ui) -> Option<Event> {
        let draft = &mut self.goal_draft;
        let submitted = ui
            .horizontal(|ui| {
                let title = ui
                    .add(
                        TextEdit::singleline(&mut draft.title)
                            .id(Id::unique("new_goal"))
                            .hint_text("New goal")
                            .desired_width(ui.available_width() - GOAL_FORM_CONTROLS_WIDTH),
                    )
                    .accessible_name("New goal");
                ui.label("Target");
                let target = ui
                    .add(
                        TextEdit::singleline(&mut draft.target)
                            .hint_text("YYYY-MM-DD")
                            .desired_width(DATE_FIELD_WIDTH),
                    )
                    .accessible_name("Target of the new goal");
                if title.changed() || target.changed() {
                    draft.error = None;
                }
                let entered = (title.lost_focus() || target.lost_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter));
                ui.button("Add goal").clicked() || entered
            })
            .inner;
        if let Some(error) = &draft.error {
            ui.label(RichText::new(error).color(ERROR_COLOR));
        }
        submitted.then_some(Event::AddGoal)
    }

    fn goals(
        &mut self,
        ui: &mut Ui,
        today: NaiveDate,
        routine_actions: &RoutineActions,
        topics: &[Topic],
        notables: &Notables,
    ) -> Option<Event> {
        let goals: &[GoalSection] = match &self.view {
            View::Loaded(dashboard) => &dashboard.goals,
            View::Loading | View::Failed(_) => &[],
        };
        if goals.is_empty() && self.saving_goals.is_empty() {
            if let View::Loaded(_) = self.view {
                ui.add_space(8.0);
                ui.label(RichText::new("No goals yet. Add the first one above.").weak());
            }
            return None;
        }
        let (form, saving_projects, saving_routines, changes) = (
            &mut self.child_form,
            &self.saving_projects,
            &self.saving_routines,
            &self.changes,
        );
        let mut asked = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for GoalSection {
                goal,
                projects,
                routines,
            } in goals
            {
                ui.add_space(SECTION_GAP);
                let mut form = form.as_mut().filter(|f| f.goal == goal.id());
                let open = form.as_ref().map(|f| f.child);
                let change = changes.get(&Item::Goal(goal.id()));
                if let Some(event) = goal_row(ui, goal, change, open, topics, notables) {
                    asked = Some(event);
                }
                for (project, health) in projects {
                    let change = changes.get(&Item::Project(project.id()));
                    let row = ProjectRow {
                        project,
                        health: *health,
                        change,
                        notables,
                    };
                    if let Some(event) = project_row(ui, row) {
                        asked = Some(event);
                    }
                }
                let saving = saving_projects.iter().filter(|p| p.goal() == goal.id());
                let mut saving_any = false;
                for project in saving {
                    saving_any = true;
                    saving_project_row(ui, project);
                }
                match form.as_deref_mut() {
                    Some(ChildForm {
                        child: Child::Project,
                        draft,
                        ..
                    }) => {
                        if let Some(event) = child_form(ui, goal, Child::Project, draft) {
                            asked = Some(event);
                        }
                    }
                    _ if projects.is_empty() && !saving_any => no_projects_row(ui),
                    _ => {}
                }
                for routine in routines {
                    let row = RoutineRow {
                        routine,
                        change: changes.get(&Item::Routine(routine.id())),
                        added_today: routine_actions.has(routine.id(), today),
                    };
                    if let Some(event) = routine_row(ui, row) {
                        asked = Some(event);
                    }
                }
                for routine in saving_routines.iter().filter(|r| r.goal() == goal.id()) {
                    saving_routine_row(ui, routine);
                }
                if let Some(ChildForm {
                    child: Child::Routine,
                    draft,
                    ..
                }) = form
                    && let Some(event) = child_form(ui, goal, Child::Routine, draft)
                {
                    asked = Some(event);
                }
            }
            for goal in &self.saving_goals {
                ui.add_space(SECTION_GAP);
                saving_goal_row(ui, goal);
            }
            ui.add_space(SECTION_GAP);
        });
        asked
    }

    fn handle(&mut self, ui: &Ui, event: Event, worker: &Worker, today: NaiveDate) {
        match event {
            Event::Back | Event::Notable(_) => {}
            Event::AddGoal => {
                let Some((title, target)) = self.goal_draft.parse() else {
                    return;
                };
                let goal = Goal::create(GoalId::new(), self.id(), title, target, today);
                self.saving_goals.push(goal.clone());
                worker.send(Command::CreateGoal(goal));
                self.goal_draft.clear();
                // Ready for the next Goal.
                ui.memory_mut(|m| m.request_focus(Id::unique("new_goal")));
            }
            Event::SetStatus(change) => {
                self.changes
                    .insert(change.item(), Change::Sent(Request::Status));
                worker.send(change.command(today));
            }
            Event::SetTopics(goal, topics) => {
                self.changes
                    .insert(Item::Goal(goal), Change::Sent(Request::Topics));
                worker.send(Command::SetGoalTopics { id: goal, topics });
            }
            Event::AddToday(routine) => {
                self.changes
                    .insert(Item::Routine(routine), Change::Sent(Request::AddToday));
                worker.send(Command::AddRoutineToday {
                    routine,
                    action: ActionId::new(),
                    today,
                    priority: ROUTINE_PRIORITY,
                });
            }
            Event::OpenForm(goal, child) => {
                self.child_form = Some(ChildForm {
                    goal,
                    child,
                    draft: Draft::default(),
                });
                ui.memory_mut(|m| m.request_focus(child_title_id(goal, child)));
            }
            Event::CloseForm => self.child_form = None,
            Event::AddChild => {
                let Some(ChildForm { goal, child, draft }) = &mut self.child_form else {
                    return;
                };
                let goal = *goal;
                match child {
                    Child::Project => {
                        let Some((title, target)) = draft.parse() else {
                            return;
                        };
                        let project = Project::create(ProjectId::new(), goal, title, target);
                        self.saving_projects.push(project.clone());
                        worker.send(Command::CreateProject(project));
                    }
                    Child::Routine => {
                        let Some(title) = draft.parse_title() else {
                            return;
                        };
                        let routine = Routine::create(
                            RoutineId::new(),
                            goal,
                            title,
                            RoutineDays::NONE,
                            None,
                            today,
                        );
                        self.saving_routines.push(routine.clone());
                        worker.send(Command::CreateRoutine(routine));
                    }
                }
                draft.clear();
                // Ready for the next one under the same Goal.
                let id = child_title_id(goal, *child);
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
    }
}

/// Active or Inactive, as the aspiration list and the dashboard show it.
pub fn activity_pill(ui: &mut Ui, activity: Activity) {
    match activity {
        Activity::Active => pill(ui, "Active", ACTIVE_COLOR, PillStyle::Filled),
        Activity::Inactive => pill(ui, "Inactive", IDLE_COLOR, PillStyle::Outlined),
    }
}

/// A gentle nudge rather than an error: PPV Pro asks each active aspiration
/// for at least one active Goal.
fn no_active_goal_prompt(ui: &mut Ui) {
    let color = ui.visuals().warn_fg_color;
    Frame::new()
        .fill(color.gamma_multiply(0.08))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("This aspiration has no active goal")
                    .color(color)
                    .strong(),
            );
            ui.label(RichText::new("Activate one of its Goals, or add one below.").weak());
        });
}

/// A Goal's heading row: its status, title with the Notable marker, status
/// controls, Add project, Add routine, and target. A second line under the
/// title shows the Goal's Topics, or **Topics…**, whose menu sets them and
/// marks the Goal Notable: the first line has no room left for them beside
/// a title. `open` is the form open under the Goal, whose button hides.
/// Returns what the user asked of it this frame.
fn goal_row(
    ui: &mut Ui,
    goal: &Goal,
    change: Option<&Change>,
    open: Option<Child>,
    topics: &[Topic],
    notables: &Notables,
) -> Option<Event> {
    let item = NotableItem::Goal(goal.id());
    let size = vec2(ui.available_width(), GOAL_ROW_HEIGHT);
    if skip_hidden_row(ui, size) {
        return None;
    }
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, 6.0, ui.visuals().faint_bg_color);
    let title = goal.title().as_str();
    let mut asked = None;
    let title_line = Rect::from_min_size(rect.min, vec2(rect.width(), GOAL_TITLE_LINE_HEIGHT));
    let mut line = ui.new_child(
        UiBuilder::new()
            .max_rect(title_line)
            .layout(Layout::right_to_left(Align::Center)),
    );
    line.add_space(ROW_PADDING);
    target_text(&mut line, goal.target());
    // Right to left, so Add project ends up left of Add routine.
    for child in [Child::Routine, Child::Project] {
        if open == Some(child) {
            continue;
        }
        let (text, noun) = match child {
            Child::Project => ("Add project", "project"),
            Child::Routine => ("Add routine", "routine"),
        };
        if row_button(&mut line, text, || format!("Add {noun} to {title}")).clicked() {
            asked = Some(Event::OpenForm(goal.id(), child));
        }
    }
    line.add_space(8.0);
    let next = goal.status().allowed_next();
    if let Some(to) = status_controls(&mut line, title, change, next, goal_verb) {
        asked = Some(Event::SetStatus(StatusChange::Goal(goal.id(), to)));
    }
    let gap = line.spacing().item_spacing.x;
    let width = line.available_width() - (ROW_PADDING + PILL_SIZE.x + TITLE_GAP + 2.0 * gap);
    marked_title(
        &mut line,
        RichText::new(title).size(16.0).strong(),
        None,
        width,
        Role::Heading,
        notables.of(item),
    );
    // Right to left, the cursor now ends where the title starts.
    let title_left = line.cursor().max.x + gap;
    line.add_space(TITLE_GAP);
    let (text, color) = goal_status_look(goal.status());
    pill(&mut line, text, color, PillStyle::Filled);
    let topics_line = Rect::from_min_max(
        pos2(title_left, title_line.bottom()),
        pos2(
            rect.right() - ROW_PADDING,
            title_line.bottom() + TOPICS_LINE_HEIGHT,
        ),
    );
    let mut line = ui.new_child(
        UiBuilder::new()
            .max_rect(topics_line)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let chosen = row_topics(
        &mut line,
        RowTopics {
            all: topics,
            set: goal.topics(),
            title,
            noun: "A Goal",
            max_width: topics_line.width(),
            enabled: matches!(change, None | Some(Change::Failed(_))),
            notable: Some((notables, item)),
        },
    );
    match chosen {
        Some(TopicsAsk::Set(set)) if &set != goal.topics() => {
            asked = Some(Event::SetTopics(goal.id(), set));
        }
        Some(TopicsAsk::Notable(ask)) => asked = Some(Event::Notable(ask)),
        Some(TopicsAsk::Set(_)) | None => {}
    }
    // After the chips, what the Goal's Notable is doing.
    match notables.state(item) {
        NotableState::AtRest(_) => {}
        NotableState::Pending(text) => {
            line.add_space(8.0);
            pending_label(&mut line, text);
        }
        NotableState::Failed(_, message) => {
            line.add_space(8.0);
            line.label(RichText::new(message).color(ERROR_COLOR));
        }
    }
    asked
}

/// A Goal sent to the server and not yet in a dashboard from it.
fn saving_goal_row(ui: &mut Ui, goal: &Goal) {
    let size = vec2(ui.available_width(), SAVING_GOAL_ROW_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        target_text(ui, goal.target());
        pending_label(ui, "Saving…");
        let fixed = ROW_PADDING + PILL_SIZE.x + TITLE_GAP + 2.0 * ui.spacing().item_spacing.x;
        title_label(
            ui,
            RichText::new(goal.title().as_str()).size(16.0).weak(),
            ui.available_width() - fixed,
            Role::Label,
        );
        ui.add_space(TITLE_GAP);
        let (text, color) = goal_status_look(goal.status());
        pill(ui, text, color.gamma_multiply(0.5), PillStyle::Filled);
    });
}

/// A row's status buttons, one for each status in `next`, or what its
/// change is doing. Laid out right to left, so the first status ends up
/// leftmost. Each button is named "<verb> <title>". Returns the status the
/// user chose.
fn status_controls<S>(
    ui: &mut Ui,
    title: &str,
    change: Option<&Change>,
    next: impl DoubleEndedIterator<Item = S>,
    verb: fn(S) -> &'static str,
) -> Option<S>
where
    S: Copy,
{
    if let Some(Change::Sent(request) | Change::Stored(request)) = change {
        pending_label(ui, request.pending_text());
        return None;
    }
    let mut chosen = None;
    for to in next.rev() {
        let verb = verb(to);
        if row_button(ui, verb, || format!("{verb} {title}")).clicked() {
            chosen = Some(to);
        }
    }
    if let Some(Change::Failed(message)) = change {
        ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
    }
    chosen
}

/// What one Project row shows.
struct ProjectRow<'a> {
    project: &'a Project,
    health: ProjectHealth,
    change: Option<&'a Change>,
    notables: &'a Notables,
}

/// A Project under its Goal, with **Notable** beside its target and its
/// status buttons. Its title reads as a list item, so a screen reader hears
/// the Goal's Projects and Routines as a list under the Goal's heading.
fn project_row(ui: &mut Ui, row: ProjectRow<'_>) -> Option<Event> {
    let ProjectRow {
        project,
        health,
        change,
        notables,
    } = row;
    let (text, color) = project_status_look(project.status());
    let title = project.title().as_str();
    let item = NotableItem::Project(project.id());
    let mut asked = None;
    indented_row(ui, PROJECT_ROW_HEIGHT, |ui| {
        target_text(ui, project.target());
        ui.add_space(8.0);
        if let Some(ask) = notables.button(ui, item, title) {
            asked = Some(Event::Notable(ask));
        }
        // New buttons go to the Mac app, which can also undo a drop.
        let next = (project.status().allowed_next()).filter(|to| *to != ProjectStatus::Dropped);
        if let Some(to) = status_controls(ui, title, change, next, project_verb) {
            asked = Some(Event::SetStatus(StatusChange::Project(project.id(), to)));
        }
        ui.add_space(8.0);
        health_text(ui, health);
        let width = child_title_width(ui);
        marked_title(
            ui,
            RichText::new(title).size(14.5),
            None,
            width,
            Role::ListItem,
            notables.of(item),
        );
        ui.add_space(TITLE_GAP);
        pill(ui, text, color, PillStyle::Filled);
    });
    asked
}

/// What one Routine row shows.
struct RoutineRow<'a> {
    routine: &'a Routine,
    change: Option<&'a Change>,
    /// The Routine has an Action on today's date.
    added_today: bool,
}

/// A Routine under its Goal's Projects: **Add today**, or "Added for today"
/// once today's Action exists, and **Pause** or **Resume**. A Paused Routine
/// makes no Actions, so it shows only **Resume**. The column where a Project
/// shows its target reads "Routine".
fn routine_row(ui: &mut Ui, row: RoutineRow<'_>) -> Option<Event> {
    let RoutineRow {
        routine,
        change,
        added_today,
    } = row;
    let (text, color) = routine_status_look(routine.status());
    let title = routine.title().as_str();
    let mut asked = None;
    indented_row(ui, PROJECT_ROW_HEIGHT, |ui| {
        column_text(ui, "Routine");
        ui.add_space(8.0);
        // A Routine cannot be Notable. Its buttons line up with its Goal's
        // Projects' all the same.
        row_button_space(ui, NOTABLE);
        match change {
            Some(Change::Sent(request) | Change::Stored(request)) => {
                pending_label(ui, request.pending_text());
            }
            Some(Change::Failed(_)) | None => {
                let (verb, to) = match routine.status() {
                    RoutineStatus::Active => ("Pause", RoutineStatus::Paused),
                    RoutineStatus::Paused => ("Resume", RoutineStatus::Active),
                };
                if row_button(ui, verb, || format!("{verb} {title}")).clicked() {
                    asked = Some(Event::SetStatus(StatusChange::Routine(routine.id(), to)));
                }
                match (routine.status(), added_today) {
                    (RoutineStatus::Paused, _) => {}
                    // In the Active color, so it reads as done and not as
                    // a button.
                    (RoutineStatus::Active, true) => note_text(ui, "Added for today", ACTIVE_COLOR),
                    (RoutineStatus::Active, false) => {
                        if row_button(ui, "Add today", || format!("Add {title} today")).clicked() {
                            asked = Some(Event::AddToday(routine.id()));
                        }
                    }
                }
                if let Some(Change::Failed(message)) = change {
                    ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
                }
            }
        }
        title_width_label(ui, RichText::new(title), Role::ListItem);
        ui.add_space(TITLE_GAP);
        pill(ui, text, color, PillStyle::Filled);
    });
    asked
}

fn saving_routine_row(ui: &mut Ui, routine: &Routine) {
    let (text, color) = routine_status_look(routine.status());
    indented_row(ui, PROJECT_ROW_HEIGHT, |ui| {
        column_text(ui, "Routine");
        pending_label(ui, "Saving…");
        title_width_label(
            ui,
            RichText::new(routine.title().as_str()).weak(),
            Role::Label,
        );
        ui.add_space(TITLE_GAP);
        pill(ui, text, color.gamma_multiply(0.5), PillStyle::Filled);
    });
}

fn saving_project_row(ui: &mut Ui, project: &Project) {
    let (text, color) = project_status_look(project.status());
    indented_row(ui, PROJECT_ROW_HEIGHT, |ui| {
        target_text(ui, project.target());
        pending_label(ui, "Saving…");
        title_width_label(
            ui,
            RichText::new(project.title().as_str()).weak(),
            Role::Label,
        );
        ui.add_space(TITLE_GAP);
        pill(ui, text, color.gamma_multiply(0.5), PillStyle::Filled);
    });
}

fn no_projects_row(ui: &mut Ui) {
    let size = vec2(ui.available_width(), PROJECT_ROW_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(PROJECT_INDENT + ROW_PADDING);
        ui.label(RichText::new("No projects yet.").weak().italics());
    });
}

/// The Add project form in a row under the Goal's Projects, or the Add
/// routine form, which has no target, under its Routines.
fn child_form(ui: &mut Ui, goal: &Goal, child: Child, draft: &mut Draft) -> Option<Event> {
    let title = goal.title().as_str();
    let (noun, upper) = match child {
        Child::Project => ("project", "Project"),
        Child::Routine => ("routine", "Routine"),
    };
    let mut asked = None;
    let size = vec2(ui.available_width(), PROJECT_ROW_HEIGHT + 4.0);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        let close = ui
            .button("Close")
            .accessible_name(format!("Close adding a {noun} to {title}"))
            .clicked();
        let add = ui
            .button("Add")
            .accessible_name(format!("Add the {noun} to {title}"))
            .clicked();
        let target = (child == Child::Project).then(|| {
            ui.add(
                TextEdit::singleline(&mut draft.target)
                    .hint_text("YYYY-MM-DD")
                    .desired_width(DATE_FIELD_WIDTH),
            )
            .accessible_name(format!("Project target for {title}"))
        });
        if let Some(error) = &draft.error {
            ui.label(RichText::new(error.as_str()).color(ERROR_COLOR));
        }
        let field_width =
            ui.available_width() - PROJECT_INDENT - ROW_PADDING - ui.spacing().item_spacing.x;
        let name = ui
            .add(
                TextEdit::singleline(&mut draft.title)
                    .id(child_title_id(goal.id(), child))
                    .hint_text(format!("New {noun}"))
                    .desired_width(field_width),
            )
            .accessible_name(format!("{upper} title for {title}"));
        let fields = [Some(&name), target.as_ref()];
        if fields.iter().flatten().any(|f| f.changed()) {
            draft.error = None;
        }
        let entered = fields.iter().flatten().any(|f| f.lost_focus())
            && ui.input(|i| i.key_pressed(Key::Enter));
        if close {
            asked = Some(Event::CloseForm);
        } else if add || entered {
            asked = Some(Event::AddChild);
        }
    });
    asked
}

/// A right-to-left row indented under its Goal. `add` lays out the row's
/// content from the right edge.
fn indented_row(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), height);
    if skip_hidden_row(ui, size) {
        return;
    }
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        add(ui);
    });
}

/// Takes the space of a row of `size` without laying it out when the row is
/// scrolled out of view, and returns true then. A long tree costs only the
/// rows on screen, like the Focus Zone's list, and a screen reader hears
/// only those.
fn skip_hidden_row(ui: &mut Ui, size: Vec2) -> bool {
    if ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size)) {
        return false;
    }
    ui.allocate_space(size);
    true
}

/// A Project's or Routine's title in whatever width the row leaves beside its pill and
/// the indent.
fn title_width_label(ui: &mut Ui, text: RichText, role: Role) {
    let width = child_title_width(ui);
    title_label(ui, text.size(14.5), width, role);
}

/// The width a Project's or Routine's row leaves for its title beside its
/// pill and the indent.
fn child_title_width(ui: &Ui) -> f32 {
    let fixed =
        PROJECT_INDENT + ROW_PADDING + PILL_SIZE.x + TITLE_GAP + 2.0 * ui.spacing().item_spacing.x;
    ui.available_width() - fixed
}

/// "2 open Actions", or "No next Action" in the warning color, a gentle
/// hint that an Active Project is stalled. Nothing for a Project that is
/// not Active.
fn health_text(ui: &mut Ui, health: ProjectHealth) {
    let (text, color) = match health {
        ProjectHealth::NotActive => return,
        ProjectHealth::OpenActions(n) if n.get() == 1 => {
            ("1 open Action".to_owned(), ui.visuals().weak_text_color())
        }
        ProjectHealth::OpenActions(n) => {
            (format!("{n} open Actions"), ui.visuals().weak_text_color())
        }
        ProjectHealth::NoNextAction => ("No next Action".to_owned(), ui.visuals().warn_fg_color),
    };
    note_text(ui, text, color);
}

/// Small text that reads as a label, such as a Project's health.
fn note_text(ui: &mut Ui, text: impl Into<String>, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(13.0), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, galley.text()));
    if ui.is_rect_visible(rect) {
        ui.painter().galley(rect.min, galley, color);
    }
}

/// "Target 30 Jun 2027", right-aligned in a fixed width so the targets of
/// every row line up.
fn target_text(ui: &mut Ui, target: NaiveDate) {
    column_text(ui, &format!("Target {}", target.format("%-d %b %Y")));
}

/// Weak text right-aligned in the column where rows show their target.
pub fn column_text(ui: &mut Ui, text: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(TARGET_WIDTH, PILL_SIZE.y), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            text,
            FontId::proportional(13.0),
            ui.visuals().weak_text_color(),
        );
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
}

fn child_title_id(goal: GoalId, child: Child) -> Id {
    match child {
        Child::Project => Id::unique(("new_project", goal)),
        Child::Routine => Id::unique(("new_routine", goal)),
    }
}

/// The button that moves a Goal to `to`. A screen reader hears it before
/// the Goal's title.
fn goal_verb(to: GoalStatus) -> &'static str {
    match to {
        GoalStatus::Active => "Activate",
        GoalStatus::Completed => "Complete",
        GoalStatus::Dropped => "Drop",
        // No Goal returns to NotStarted, so no button offers it.
        GoalStatus::NotStarted => "Reset",
    }
}

/// The button that moves a Project to `to`. Like a Goal's, the verb names
/// the status it leads to, whatever the Project's status is now.
fn project_verb(to: ProjectStatus) -> &'static str {
    match to {
        ProjectStatus::Active => "Activate",
        ProjectStatus::OnHold => "Hold",
        ProjectStatus::Completed => "Complete",
        // No button offers these two.
        ProjectStatus::Planned => "Plan",
        ProjectStatus::Dropped => "Drop",
    }
}

pub fn goal_status_look(status: GoalStatus) -> (&'static str, Color32) {
    match status {
        GoalStatus::NotStarted => ("Not started", IDLE_COLOR),
        GoalStatus::Active => ("Active", ACTIVE_COLOR),
        GoalStatus::Completed => ("Completed", COMPLETED_COLOR),
        GoalStatus::Dropped => ("Dropped", DROPPED_COLOR),
    }
}

fn project_status_look(status: ProjectStatus) -> (&'static str, Color32) {
    match status {
        ProjectStatus::Planned => ("Planned", Color32::from_rgb(130, 150, 175)),
        ProjectStatus::Active => ("Active", ACTIVE_COLOR),
        ProjectStatus::OnHold => ("On hold", ON_HOLD_COLOR),
        ProjectStatus::Completed => ("Completed", COMPLETED_COLOR),
        ProjectStatus::Dropped => ("Dropped", DROPPED_COLOR),
    }
}

fn routine_status_look(status: RoutineStatus) -> (&'static str, Color32) {
    match status {
        RoutineStatus::Active => ("Active", ACTIVE_COLOR),
        RoutineStatus::Paused => ("Paused", ON_HOLD_COLOR),
    }
}
