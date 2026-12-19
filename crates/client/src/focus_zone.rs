use chrono::NaiveDate;
use domain::{Action, ActionId, FocusView, Priority, Timing, Title};
use egui::accesskit::Role;
use egui::{
    Align, Align2, Color32, ComboBox, FontId, Key, Label, Layout, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, vec2,
};

use crate::worker::{Command, Worker};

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
/// Softer than egui's pure red, and readable on both themes.
const ERROR_COLOR: Color32 = Color32::from_rgb(235, 87, 80);
const ROW_HEIGHT: f32 = 34.0;
const PILL_SIZE: Vec2 = vec2(76.0, 20.0);
const PRIORITY_MENU_WIDTH: f32 = 100.0;
/// What the form row keeps free beside the New Action field for the
/// Priority label, the Priority menu, and the Add button.
const FORM_CONTROLS_WIDTH: f32 = 220.0;

/// The daily dashboard: a form that creates an Action for today, and today's
/// open Actions as the server last listed them.
pub struct FocusZone {
    draft: Draft,
    list: List,
    /// Actions sent to the server that no list from it contains yet.
    saving: Vec<Action>,
}

/// What the user is typing into the New Action form.
struct Draft {
    title: String,
    priority: Priority,
    error: Option<String>,
}

enum List {
    Loading,
    Loaded(FocusView),
    Failed(String),
}

/// How one row shows its Action.
#[derive(Clone, Copy)]
enum RowState {
    Stored(Timing),
    Saving,
}

impl FocusZone {
    /// Asks the server for today's list right away.
    pub fn new(worker: &Worker, today: NaiveDate) -> Self {
        worker.send(Command::ListFocus { today });
        FocusZone {
            draft: Draft {
                title: String::new(),
                priority: DEFAULT_PRIORITY,
                error: None,
            },
            list: List::Loading,
            saving: Vec::new(),
        }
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
                }
                self.draft.error = Some(message);
            }
        }
    }

    pub fn focus_listed(&mut self, result: Result<FocusView, String>) {
        self.list = match result {
            Ok(view) => {
                self.saving
                    .retain(|s| !view.open.iter().any(|(a, _)| a.id() == s.id()));
                List::Loaded(view)
            }
            Err(message) => List::Failed(message),
        };
    }

    /// Retries a list that failed, such as one sent before the server was up.
    pub fn reload_if_failed(&self, worker: &Worker, today: NaiveDate) {
        if let List::Failed(_) = self.list {
            worker.send(Command::ListFocus { today });
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker, today: NaiveDate) {
        ui.label(RichText::new("Focus Zone").size(26.0).strong());
        ui.label(RichText::new(today.format("%A, %-d %B %Y").to_string()).weak());
        ui.add_space(14.0);
        self.form(ui, worker, today);
        ui.add_space(10.0);
        ui.separator();
        self.rows(ui);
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
                let action = Action::create(ActionId::new(), title, today, self.draft.priority);
                self.saving.push(action.clone());
                worker.send(Command::CreateAction(action));
                self.draft.title.clear();
                self.draft.error = None;
            }
        }
    }

    fn rows(&self, ui: &mut Ui) {
        let open: &[(Action, Timing)] = match &self.list {
            List::Loading => &[],
            List::Loaded(view) => &view.open,
            List::Failed(message) => {
                ui.label(
                    RichText::new(format!("Could not load today's Actions. {message}"))
                        .color(ERROR_COLOR),
                );
                &[]
            }
        };
        let total = open.len() + self.saving.len();
        if total == 0 {
            if let List::Loaded(_) = self.list {
                ui.add_space(8.0);
                ui.label(RichText::new("Nothing planned for today.").weak());
            }
            return;
        }
        ScrollArea::vertical()
            .auto_shrink(false)
            .show_rows(ui, ROW_HEIGHT, total, |ui, range| {
                for i in range {
                    match open.get(i) {
                        Some((action, timing)) => row(ui, action, RowState::Stored(*timing)),
                        None => row(ui, &self.saving[i - open.len()], RowState::Saving),
                    }
                }
            });
    }
}

fn row(ui: &mut Ui, action: &Action, state: RowState) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let rect = ui
        .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(size);
            let priority = action.priority();
            pill(
                ui,
                priority_label(priority),
                priority_color(priority),
                PillStyle::Filled,
            );
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                match state {
                    RowState::Saving => {
                        ui.label(RichText::new("Saving…").weak().italics());
                    }
                    RowState::Stored(Timing::Backlog) => {
                        let color = ui.visuals().warn_fg_color;
                        pill(ui, "Backlog", color, PillStyle::Outlined);
                    }
                    RowState::Stored(Timing::Today | Timing::Future) => {}
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let title = RichText::new(action.title().as_str()).size(15.0);
                    let title = match state {
                        RowState::Saving => title.weak(),
                        RowState::Stored(_) => title.strong(),
                    };
                    ui.add(Label::new(title).truncate());
                });
            });
        })
        .response
        .rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
}

enum PillStyle {
    Filled,
    Outlined,
}

/// A small fixed-size tag such as a priority chip. It reads as a label to
/// accessibility tools.
fn pill(ui: &mut Ui, text: &str, color: Color32, style: PillStyle) {
    let (rect, response) = ui.allocate_exact_size(PILL_SIZE, Sense::hover());
    let painter = ui.painter();
    let (fill, stroke) = match style {
        PillStyle::Filled => (color.gamma_multiply(0.18), Stroke::NONE),
        PillStyle::Outlined => (Color32::TRANSPARENT, Stroke::new(1.0, color)),
    };
    painter.rect(rect, 5.0, fill, stroke, StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.0),
        color,
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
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
