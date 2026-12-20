use chrono::NaiveDate;
use domain::{
    AspirationDashboard, GoalId, LifeAspiration, LifeAspirationId, ProjectId, RoutineId, Title,
    Topic,
};
use egui::accesskit::Role;
use egui::{
    Align, Align2, FontId, Id, Key, Layout, RichText, ScrollArea, Sense, Shape, TextEdit, Ui,
    UiBuilder, WidgetInfo, vec2,
};

use crate::aspiration_dashboard::{Dashboard, Item, activity_pill};
use crate::focus_zone::RoutineActions;
use crate::pillars::{Pillars, StoredPillars};
use crate::notables::Notables;
use crate::widgets::{ERROR_COLOR, PillStyle, pill, title_label};
use crate::worker::{Command, SaveError, Worker};

const ROW_HEIGHT: f32 = 56.0;
/// Space inside a row at either end.
const ROW_PADDING: f32 = 10.0;
/// What the New aspiration row keeps free beside its two fields for Create.
const FORM_BUTTON_WIDTH: f32 = 70.0;
const TITLE_FIELD_SHARE: f32 = 0.4;

/// The dashboard for direction: the Pillars and Purpose above the Life
/// Aspirations, or one aspiration's dashboard in their place.
pub struct AlignmentZone {
    pillars: Pillars,
    list: List,
    draft: Draft,
    /// Aspirations sent to the server that no list from it contains yet.
    saving: Vec<LifeAspiration>,
    /// The aspiration whose dashboard shows instead of the list.
    open: Option<Dashboard>,
}

enum List {
    Loading,
    Loaded(Vec<LifeAspiration>),
    Failed(String),
}

/// What the user is typing into the New aspiration form.
#[derive(Default)]
struct Draft {
    title: String,
    why: String,
    error: Option<String>,
}

impl AlignmentZone {
    /// Asks the server for the Pillars and the aspirations right away, so
    /// the zone is ready the first time the user opens it.
    pub fn new(worker: &Worker) -> Self {
        let pillars = Pillars::new(worker);
        worker.send(Command::ListAspirations);
        AlignmentZone {
            pillars,
            list: List::Loading,
            draft: Draft::default(),
            saving: Vec::new(),
            open: None,
        }
    }

    pub fn aspiration_created(
        &mut self,
        id: LifeAspirationId,
        result: Result<(), String>,
        worker: &Worker,
    ) {
        match result {
            Ok(()) => worker.send(Command::ListAspirations),
            Err(message) => {
                let Some(at) = self.saving.iter().position(|a| a.id() == id) else {
                    return;
                };
                let failed = self.saving.remove(at);
                if self.draft.title.is_empty() {
                    self.draft.title = failed.title().as_str().to_owned();
                    self.draft.why = failed.why().to_owned();
                }
                self.draft.error = Some(message);
            }
        }
    }

    pub fn aspirations_listed(&mut self, result: Result<Vec<LifeAspiration>, String>) {
        self.list = match result {
            Ok(aspirations) => {
                self.saving
                    .retain(|s| !aspirations.iter().any(|a| a.id() == s.id()));
                List::Loaded(aspirations)
            }
            Err(message) => List::Failed(message),
        };
    }

    pub fn pillars_loaded(&mut self, result: Result<StoredPillars, String>) {
        self.pillars.loaded(result);
    }

    pub fn pillars_saved(&mut self, result: Result<StoredPillars, SaveError>) {
        self.pillars.saved(result);
    }

    /// Retries the Pillars, the list, or a dashboard that failed, such as
    /// one asked for before the server was up.
    pub fn reload_if_failed(&self, worker: &Worker) {
        self.pillars.reload_if_failed(worker);
        if let List::Failed(_) = self.list {
            worker.send(Command::ListAspirations);
        }
        if let Some(dashboard) = &self.open {
            dashboard.reload_if_failed(worker);
        }
    }

    /// Asks again for the open dashboard, whose Projects' open Actions may
    /// have changed in the Focus Zone.
    pub fn reload_dashboard(&self, worker: &Worker) {
        if let Some(dashboard) = &self.open {
            dashboard.reload(worker);
        }
    }

    /// Replies for a dashboard the user has left are dropped with it.
    fn dashboard(&mut self, id: Option<LifeAspirationId>) -> Option<&mut Dashboard> {
        self.open
            .as_mut()
            .filter(|d| id.is_none_or(|id| d.id() == id))
    }

    pub fn dashboard_loaded(
        &mut self,
        id: LifeAspirationId,
        result: Result<AspirationDashboard, String>,
    ) {
        if let Some(dashboard) = self.dashboard(Some(id)) {
            dashboard.dashboard_loaded(result);
        }
    }

    pub fn goal_created(&mut self, id: GoalId, result: Result<(), String>, worker: &Worker) {
        if let Some(dashboard) = self.dashboard(None) {
            dashboard.goal_created(id, result, worker);
        }
    }

    pub fn project_created(&mut self, id: ProjectId, result: Result<(), String>, worker: &Worker) {
        if let Some(dashboard) = self.dashboard(None) {
            dashboard.project_created(id, result, worker);
        }
    }

    pub fn routine_created(&mut self, id: RoutineId, result: Result<(), String>, worker: &Worker) {
        if let Some(dashboard) = self.dashboard(None) {
            dashboard.routine_created(id, result, worker);
        }
    }

    /// The server's answer to a status change, a Goal's Topics, or an
    /// **Add today**.
    pub fn change_answered(&mut self, item: Item, result: Result<(), String>, worker: &Worker) {
        if let Some(dashboard) = self.dashboard(None) {
            dashboard.change_answered(item, result, worker);
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        today: NaiveDate,
        routine_actions: &RoutineActions,
        topics: &[Topic],
        notables: &mut Notables,
    ) {
        if let Some(dashboard) = &mut self.open {
            if dashboard.ui(ui, worker, today, routine_actions, topics, notables) {
                self.open = None;
            }
            return;
        }
        ui.label(RichText::new("Alignment Zone").size(26.0).strong());
        ui.add_space(8.0);
        self.pillars.ui(ui, worker);
        ui.add_space(14.0);
        ui.label(RichText::new("Your Life Aspirations, the why behind your Goals.").weak());
        ui.add_space(4.0);
        self.form(ui, worker);
        ui.add_space(10.0);
        ui.separator();
        if let Some(aspiration) = self.rows(ui) {
            self.open = Some(Dashboard::open(aspiration, worker));
        }
    }

    fn form(&mut self, ui: &mut Ui, worker: &Worker) {
        let draft = &mut self.draft;
        let submitted = ui
            .horizontal(|ui| {
                let fields = ui.available_width() - FORM_BUTTON_WIDTH;
                let title = ui
                    .add(
                        TextEdit::singleline(&mut draft.title)
                            .id(Id::unique("new_aspiration"))
                            .hint_text("New aspiration")
                            .desired_width(fields * TITLE_FIELD_SHARE),
                    )
                    .accessible_name("New aspiration");
                let why = ui
                    .add(
                        TextEdit::singleline(&mut draft.why)
                            .hint_text("Why it matters")
                            .desired_width(fields * (1.0 - TITLE_FIELD_SHARE)),
                    )
                    .accessible_name("Why it matters");
                if title.changed() || why.changed() {
                    draft.error = None;
                }
                let entered = (title.lost_focus() || why.lost_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter));
                ui.button("Create").clicked() || entered
            })
            .inner;
        if submitted {
            self.submit(ui, worker);
        }
        if let Some(error) = &self.draft.error {
            ui.label(RichText::new(error).color(ERROR_COLOR));
        }
    }

    /// Parses the title here so an empty one fails without a round trip.
    /// The server parses it again and has the last word.
    fn submit(&mut self, ui: &Ui, worker: &Worker) {
        match Title::parse(&self.draft.title) {
            Err(e) => self.draft.error = Some(e.to_string()),
            Ok(title) => {
                let aspiration =
                    LifeAspiration::create(LifeAspirationId::new(), title, &self.draft.why);
                self.saving.push(aspiration.clone());
                worker.send(Command::CreateAspiration(aspiration));
                self.draft = Draft::default();
                ui.memory_mut(|m| m.request_focus(Id::unique("new_aspiration")));
            }
        }
    }

    /// Lists the aspirations and returns the one the user opened.
    fn rows(&self, ui: &mut Ui) -> Option<LifeAspiration> {
        let aspirations: &[LifeAspiration] = match &self.list {
            List::Loading => &[],
            List::Loaded(aspirations) => aspirations,
            List::Failed(message) => {
                ui.label(
                    RichText::new(format!("Could not load the aspirations. {message}"))
                        .color(ERROR_COLOR),
                );
                &[]
            }
        };
        if aspirations.is_empty() && self.saving.is_empty() {
            if let List::Loaded(_) = self.list {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("No Life Aspirations yet. Name the first one above.").weak(),
                );
            }
            return None;
        }
        let mut opened = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for aspiration in aspirations {
                if aspiration_row(ui, aspiration, false) {
                    opened = Some(aspiration.clone());
                }
            }
            for aspiration in &self.saving {
                aspiration_row(ui, aspiration, true);
            }
        });
        opened
    }
}

/// One aspiration: its activity, title and why, as one button that opens
/// its dashboard. Returns whether it was clicked. A row still `saving`
/// cannot open yet.
fn aspiration_row(ui: &mut Ui, aspiration: &LifeAspiration, saving: bool) -> bool {
    let title = aspiration.title().as_str();
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let rect = ui.allocate_exact_size(size, Sense::hover()).0;
    // The hover fill goes under the row's text, but the row learns it is
    // hovered only after its content is laid out.
    let fill = ui.painter().add(Shape::Noop);
    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(ROW_PADDING, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    if saving {
        let color = content.visuals().weak_text_color();
        pill(&mut content, "Saving…", color, PillStyle::Outlined);
    } else {
        activity_pill(&mut content, aspiration.activity());
    }
    content.add_space(10.0);
    let width = content.available_width() - 24.0;
    content.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let title_text = RichText::new(title).size(15.5);
        let title_text = if saving {
            title_text.weak()
        } else {
            title_text.strong()
        };
        title_label(ui, title_text, width, Role::Label);
        if !aspiration.why().is_empty() {
            title_label(
                ui,
                RichText::new(aspiration.why()).weak(),
                width,
                Role::Label,
            );
        }
    });
    if saving {
        let line = ui.visuals().widgets.noninteractive.bg_stroke;
        ui.painter().hline(rect.x_range(), rect.bottom(), line);
        return false;
    }
    let response = ui.interact(
        rect,
        Id::unique(("aspiration", aspiration.id())),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Open {title}")));
    let visuals = ui.visuals();
    let highlighted = response.hovered() || response.has_focus();
    if highlighted {
        ui.painter().set(
            fill,
            Shape::rect_filled(rect, 6.0, visuals.widgets.hovered.weak_bg_fill),
        );
    }
    let chevron = if highlighted {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    ui.painter().text(
        rect.right_center() - vec2(ROW_PADDING, 0.0),
        Align2::RIGHT_CENTER,
        "›",
        FontId::proportional(20.0),
        chevron,
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        visuals.widgets.noninteractive.bg_stroke,
    );
    response.clicked()
}
