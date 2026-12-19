use std::collections::HashMap;

use chrono::NaiveDate;
use domain::{
    Activity, AspirationDashboard, Goal, GoalId, GoalSection, GoalStatus, LifeAspiration,
    LifeAspirationId, Project, ProjectHealth, ProjectId, ProjectStatus, Title,
};
use egui::accesskit::Role;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Key, Layout, Margin, Rect,
    Response, RichText, ScrollArea, Sense, Stroke, TextEdit, TextStyle, Ui, WidgetInfo, vec2,
};

use crate::widgets::{
    ERROR_COLOR, PILL_SIZE, PillStyle, pending_label, pill, row_button, title_label,
};
use crate::worker::{Command, Worker};

const GOAL_ROW_HEIGHT: f32 = 40.0;
const PROJECT_ROW_HEIGHT: f32 = 30.0;
/// How far a Goal's Projects sit to the right of the Goal.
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
const ACTIVE_COLOR: Color32 = Color32::from_rgb(76, 175, 110);
const COMPLETED_COLOR: Color32 = Color32::from_rgb(72, 145, 235);
const IDLE_COLOR: Color32 = Color32::from_rgb(140, 140, 140);

/// One aspiration with its Goals and each Goal's Projects, as the server
/// last sent them, with the forms that add to them.
pub struct Dashboard {
    /// The aspiration as the list showed it. The heading uses it until the
    /// dashboard arrives.
    aspiration: LifeAspiration,
    view: View,
    goal_draft: Draft,
    /// Goals sent to the server that no dashboard from it contains yet.
    saving_goals: Vec<Goal>,
    /// The Add project form, open under one Goal at a time.
    project_form: Option<(GoalId, Draft)>,
    /// Projects sent to the server that no dashboard from it contains yet.
    saving_projects: Vec<Project>,
    /// Goals whose status is changing. A Goal without an entry is at rest
    /// and shows its status controls.
    changes: HashMap<GoalId, Change>,
}

enum View {
    Loading,
    Loaded(AspirationDashboard),
    Failed(String),
}

/// What the user is typing into an Add goal or Add project form.
#[derive(Default)]
struct Draft {
    title: String,
    target: String,
    error: Option<String>,
}

/// Where a Goal's status change is.
enum Change {
    Sent,
    /// The server stored it. The Goal stays pending until the dashboard
    /// that shows it arrives.
    Stored,
    /// The server refused it or could not be reached.
    Failed(String),
}

/// What the user asked of the dashboard this frame.
enum Event {
    Back,
    AddGoal,
    SetStatus(GoalId, GoalStatus),
    OpenProjectForm(GoalId),
    CloseProjectForm,
    AddProject,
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

    fn clear(&mut self) {
        *self = Draft::default();
    }

    /// Puts a create the server refused back into the form, unless the user
    /// has started typing the next one.
    fn refused(&mut self, title: &Title, target: NaiveDate, message: String) {
        if self.title.is_empty() {
            self.title = title.as_str().to_owned();
            self.target = target.format("%Y-%m-%d").to_string();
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
            project_form: None,
            saving_projects: Vec::new(),
            changes: HashMap::new(),
        }
    }

    pub fn id(&self) -> LifeAspirationId {
        self.aspiration.id()
    }

    pub fn dashboard_loaded(&mut self, result: Result<AspirationDashboard, String>) {
        self.view = match result {
            Ok(dashboard) => {
                let goal_listed = |id: GoalId| {
                    dashboard
                        .goals
                        .iter()
                        .any(|section| section.goal.id() == id)
                };
                let project_listed = |project: &Project| {
                    dashboard
                        .goals
                        .iter()
                        .any(|section| section.projects.iter().any(|(p, _)| p.id() == project.id()))
                };
                self.saving_goals.retain(|g| !goal_listed(g.id()));
                self.saving_projects.retain(|p| !project_listed(p));
                // The worker answers in order, so this dashboard already
                // shows every change the server stored.
                self.changes
                    .retain(|id, c| !matches!(c, Change::Stored) && goal_listed(*id));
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
                    .refused(failed.title(), failed.target(), message);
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
                // Reopens the form under the Project's Goal if the user
                // closed it or moved it to another Goal meanwhile.
                let draft = match &mut self.project_form {
                    Some((goal, draft)) if *goal == failed.goal() => draft,
                    form => &mut form.insert((failed.goal(), Draft::default())).1,
                };
                draft.refused(failed.title(), failed.target(), message);
            }
        }
    }

    pub fn goal_status_set(&mut self, id: GoalId, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => {
                if let Some(change @ Change::Sent) = self.changes.get_mut(&id) {
                    *change = Change::Stored;
                }
                self.reload(worker);
            }
            Err(message) => {
                self.changes.insert(id, Change::Failed(message));
            }
        }
    }

    /// Returns true when the user asked to go back to the list.
    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker) -> bool {
        let mut asked = None;
        if back_link(ui).clicked() {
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
        if let Some(event) = self.goals(ui) {
            asked = Some(event);
        }
        match asked {
            Some(Event::Back) => return true,
            Some(event) => self.handle(ui, event, worker),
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

    fn goals(&mut self, ui: &mut Ui) -> Option<Event> {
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
        let (form, saving_projects, changes) =
            (&mut self.project_form, &self.saving_projects, &self.changes);
        let mut asked = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for GoalSection { goal, projects, .. } in goals {
                ui.add_space(SECTION_GAP);
                let form_open = form.as_ref().is_some_and(|(id, _)| *id == goal.id());
                if let Some(event) = goal_row(ui, goal, changes.get(&goal.id()), form_open) {
                    asked = Some(event);
                }
                for (project, health) in projects {
                    project_row(ui, project, *health);
                }
                let saving = saving_projects.iter().filter(|p| p.goal() == goal.id());
                let mut saving_any = false;
                for project in saving {
                    saving_any = true;
                    saving_project_row(ui, project);
                }
                match form {
                    Some((id, draft)) if *id == goal.id() => {
                        if let Some(event) = project_form(ui, goal, draft) {
                            asked = Some(event);
                        }
                    }
                    _ if projects.is_empty() && !saving_any => no_projects_row(ui),
                    _ => {}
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

    fn handle(&mut self, ui: &Ui, event: Event, worker: &Worker) {
        match event {
            Event::Back => {}
            Event::AddGoal => {
                let Some((title, target)) = self.goal_draft.parse() else {
                    return;
                };
                let goal = Goal::create(GoalId::new(), self.id(), title, target);
                self.saving_goals.push(goal.clone());
                worker.send(Command::CreateGoal(goal));
                self.goal_draft.clear();
                // Ready for the next Goal.
                ui.memory_mut(|m| m.request_focus(Id::unique("new_goal")));
            }
            Event::SetStatus(id, to) => {
                self.changes.insert(id, Change::Sent);
                worker.send(Command::SetGoalStatus { id, to });
            }
            Event::OpenProjectForm(goal) => {
                self.project_form = Some((goal, Draft::default()));
                ui.memory_mut(|m| m.request_focus(project_title_id(goal)));
            }
            Event::CloseProjectForm => self.project_form = None,
            Event::AddProject => {
                let Some((goal, draft)) = &mut self.project_form else {
                    return;
                };
                let Some((title, target)) = draft.parse() else {
                    return;
                };
                let project = Project::create(ProjectId::new(), *goal, title, target);
                self.saving_projects.push(project.clone());
                worker.send(Command::CreateProject(project));
                draft.clear();
                // Ready for the next Project under the same Goal.
                ui.memory_mut(|m| m.request_focus(project_title_id(*goal)));
            }
        }
    }
}

/// "‹ Alignment Zone" in weak text with no padding, so it lines up with the
/// heading under it.
fn back_link(ui: &mut Ui) -> Response {
    let galley = ui.painter().layout_no_wrap(
        "‹ Alignment Zone".to_owned(),
        TextStyle::Button.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let size = vec2(galley.size().x, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, "Back to Alignment Zone"));
    let color = if response.hovered() || response.has_focus() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let top_left = Align2::LEFT_CENTER
        .anchor_size(rect.left_center(), galley.size())
        .min;
    ui.painter().galley(top_left, galley, color);
    response.on_hover_cursor(CursorIcon::PointingHand)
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

/// A Goal's heading row: its status, title, status controls, Add project,
/// and target. Returns what the user asked of it this frame.
fn goal_row(ui: &mut Ui, goal: &Goal, change: Option<&Change>, form_open: bool) -> Option<Event> {
    let size = vec2(ui.available_width(), GOAL_ROW_HEIGHT);
    let rect = Rect::from_min_size(ui.cursor().min, size);
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, 6.0, ui.visuals().faint_bg_color);
    }
    let title = goal.title().as_str();
    let mut asked = None;
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        target_text(ui, goal.target());
        if !form_open
            && row_button(ui, "Add project", || format!("Add project to {title}")).clicked()
        {
            asked = Some(Event::OpenProjectForm(goal.id()));
        }
        ui.add_space(8.0);
        match change {
            Some(Change::Sent | Change::Stored) => pending_label(ui, "Updating…"),
            Some(Change::Failed(_)) | None => {
                let next: Vec<GoalStatus> = goal.status().allowed_next().collect();
                // Right to left, so the first allowed status ends up leftmost.
                for to in next.into_iter().rev() {
                    let verb = status_verb(to);
                    if row_button(ui, verb, || format!("{verb} {title}")).clicked() {
                        asked = Some(Event::SetStatus(goal.id(), to));
                    }
                }
                if let Some(Change::Failed(message)) = change {
                    ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
                }
            }
        }
        let fixed = ROW_PADDING + PILL_SIZE.x + TITLE_GAP + 2.0 * ui.spacing().item_spacing.x;
        title_label(
            ui,
            RichText::new(title).size(16.0).strong(),
            ui.available_width() - fixed,
            Role::Heading,
        );
        ui.add_space(TITLE_GAP);
        let (text, color) = goal_status_look(goal.status());
        pill(ui, text, color, PillStyle::Filled);
    });
    asked
}

/// A Goal sent to the server and not yet in a dashboard from it.
fn saving_goal_row(ui: &mut Ui, goal: &Goal) {
    let size = vec2(ui.available_width(), GOAL_ROW_HEIGHT);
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

/// A Project under its Goal. Its title reads as a list item, so a screen
/// reader hears the Goal's Projects as a list under the Goal's heading.
fn project_row(ui: &mut Ui, project: &Project, health: ProjectHealth) {
    let (text, color) = project_status_look(project.status());
    indented_row(ui, PROJECT_ROW_HEIGHT, |ui| {
        target_text(ui, project.target());
        health_text(ui, health);
        title_width_label(ui, RichText::new(project.title().as_str()), Role::ListItem);
        ui.add_space(TITLE_GAP);
        pill(ui, text, color, PillStyle::Filled);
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

/// The Add project form, in a row under the Goal's Projects.
fn project_form(ui: &mut Ui, goal: &Goal, draft: &mut Draft) -> Option<Event> {
    let title = goal.title().as_str();
    let mut asked = None;
    let size = vec2(ui.available_width(), PROJECT_ROW_HEIGHT + 4.0);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        let close = ui
            .button("Close")
            .accessible_name(format!("Close adding a project to {title}"))
            .clicked();
        let add = ui
            .button("Add")
            .accessible_name(format!("Add the project to {title}"))
            .clicked();
        let target = ui
            .add(
                TextEdit::singleline(&mut draft.target)
                    .hint_text("YYYY-MM-DD")
                    .desired_width(DATE_FIELD_WIDTH),
            )
            .accessible_name(format!("Project target for {title}"));
        if let Some(error) = &draft.error {
            ui.label(RichText::new(error.as_str()).color(ERROR_COLOR));
        }
        let field_width =
            ui.available_width() - PROJECT_INDENT - ROW_PADDING - ui.spacing().item_spacing.x;
        let name = ui
            .add(
                TextEdit::singleline(&mut draft.title)
                    .id(project_title_id(goal.id()))
                    .hint_text("New project")
                    .desired_width(field_width),
            )
            .accessible_name(format!("Project title for {title}"));
        if name.changed() || target.changed() {
            draft.error = None;
        }
        let entered =
            (name.lost_focus() || target.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
        if close {
            asked = Some(Event::CloseProjectForm);
        } else if add || entered {
            asked = Some(Event::AddProject);
        }
    });
    asked
}

/// A right-to-left row indented under its Goal. `add` lays out the row's
/// content from the right edge.
fn indented_row(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        add(ui);
    });
}

/// A Project's title in whatever width the row leaves beside its pill and
/// the indent.
fn title_width_label(ui: &mut Ui, text: RichText, role: Role) {
    let fixed =
        PROJECT_INDENT + ROW_PADDING + PILL_SIZE.x + TITLE_GAP + 2.0 * ui.spacing().item_spacing.x;
    title_label(ui, text.size(14.5), ui.available_width() - fixed, role);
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
    let galley = ui
        .painter()
        .layout_no_wrap(text, FontId::proportional(13.0), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, galley.text()));
    if ui.is_rect_visible(rect) {
        ui.painter().galley(rect.min, galley, color);
    }
}

/// "Target 30 Jun 2027", right-aligned in a fixed width so the targets of
/// every row line up.
fn target_text(ui: &mut Ui, target: NaiveDate) {
    let text = format!("Target {}", target.format("%-d %b %Y"));
    let (rect, response) = ui.allocate_exact_size(vec2(TARGET_WIDTH, PILL_SIZE.y), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            &text,
            FontId::proportional(13.0),
            ui.visuals().weak_text_color(),
        );
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
}

fn project_title_id(goal: GoalId) -> Id {
    Id::unique(("new_project", goal))
}

/// The button that moves a Goal to `to`. A screen reader hears it before
/// the Goal's title.
fn status_verb(to: GoalStatus) -> &'static str {
    match to {
        GoalStatus::Active => "Activate",
        GoalStatus::Completed => "Complete",
        GoalStatus::Dropped => "Drop",
        // No Goal returns to NotStarted, so no button offers it.
        GoalStatus::NotStarted => "Reset",
    }
}

fn goal_status_look(status: GoalStatus) -> (&'static str, Color32) {
    match status {
        GoalStatus::NotStarted => ("Not started", IDLE_COLOR),
        GoalStatus::Active => ("Active", ACTIVE_COLOR),
        GoalStatus::Completed => ("Completed", COMPLETED_COLOR),
        GoalStatus::Dropped => ("Dropped", Color32::from_rgb(190, 120, 110)),
    }
}

fn project_status_look(status: ProjectStatus) -> (&'static str, Color32) {
    match status {
        ProjectStatus::Planned => ("Planned", Color32::from_rgb(130, 150, 175)),
        ProjectStatus::Active => ("Active", ACTIVE_COLOR),
        ProjectStatus::OnHold => ("On hold", Color32::from_rgb(230, 145, 56)),
        ProjectStatus::Completed => ("Completed", COMPLETED_COLOR),
    }
}
