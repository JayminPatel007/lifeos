use std::collections::HashMap;

use chrono::{Days, NaiveDate};
use domain::{Action, ActionId, FocusView, Priority, Timing, Title};
use egui::accesskit::Role;
use egui::{
    Align, Align2, Color32, ComboBox, Context, FontId, Id, Key, Label, Layout, Response, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, Vec2, WidgetInfo, vec2,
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
/// Fits "YYYY-MM-DD" in the row's Move to field.
const DATE_FIELD_WIDTH: f32 = 96.0;

/// The daily dashboard: a form that creates an Action for today, and today's
/// open Actions as the server last listed them.
pub struct FocusZone {
    draft: Draft,
    list: List,
    /// Actions sent to the server that no list from it contains yet.
    saving: Vec<Action>,
    /// Rows that are moving their Action to another day. A row without an
    /// entry shows its Tomorrow and Move to buttons.
    moves: HashMap<ActionId, Move>,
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

/// Where one row is in moving its Action to another day.
enum Move {
    /// The Move to field is open with what the user typed.
    Editing { text: String, error: Option<String> },
    /// Sent to the server. The row shows as pending.
    Sent,
    /// The server stored it. The row stays pending until the list that
    /// shows the new day arrives.
    Stored,
    /// The server refused it or could not be reached.
    Failed(String),
}

/// How one row shows its Action.
enum RowState<'a> {
    Stored {
        timing: Timing,
        moving: Option<&'a mut Move>,
    },
    Saving,
}

/// What the user asked of a row this frame.
enum RowEvent {
    Tomorrow,
    OpenMoveTo,
    MoveTo,
    CancelMoveTo,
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
            moves: HashMap::new(),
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

    pub fn action_rescheduled(
        &mut self,
        id: ActionId,
        result: Result<(), String>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        match result {
            Ok(()) => {
                self.moves.insert(id, Move::Stored);
                worker.send(Command::ListFocus { today });
            }
            Err(message) => {
                self.moves.insert(id, Move::Failed(message));
            }
        }
    }

    pub fn focus_listed(&mut self, result: Result<FocusView, String>) {
        self.list = match result {
            Ok(view) => {
                let listed = |id: ActionId| view.open.iter().any(|(a, _)| a.id() == id);
                self.saving.retain(|s| !listed(s.id()));
                // The worker answers in order, so this list already shows
                // every move the server stored.
                self.moves
                    .retain(|id, m| !matches!(m, Move::Stored) && listed(*id));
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
        self.rows(ui, worker, today);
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

    fn rows(&mut self, ui: &mut Ui, worker: &Worker, today: NaiveDate) {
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
        let (saving, moves) = (&self.saving, &mut self.moves);
        let mut asked = None;
        ScrollArea::vertical()
            .auto_shrink(false)
            .show_rows(ui, ROW_HEIGHT, total, |ui, range| {
                for i in range {
                    match open.get(i) {
                        Some((action, timing)) => {
                            let state = RowState::Stored {
                                timing: *timing,
                                moving: moves.get_mut(&action.id()),
                            };
                            if let Some(event) = row(ui, action, state) {
                                asked = Some((action.id(), event));
                            }
                        }
                        None => {
                            row(ui, &saving[i - open.len()], RowState::Saving);
                        }
                    }
                }
            });
        if let Some((id, event)) = asked {
            self.row_event(ui.ctx(), id, event, worker, today);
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
        let to = match event {
            RowEvent::Tomorrow => today + Days::new(1),
            RowEvent::OpenMoveTo => {
                // One Move to field at a time keeps the list calm.
                self.moves.retain(|_, m| !matches!(m, Move::Editing { .. }));
                self.moves.insert(
                    id,
                    Move::Editing {
                        text: String::new(),
                        error: None,
                    },
                );
                ctx.memory_mut(|m| m.request_focus(move_field_id(id)));
                return;
            }
            RowEvent::CancelMoveTo => {
                self.moves.remove(&id);
                return;
            }
            RowEvent::MoveTo => {
                let Some(Move::Editing { text, error }) = self.moves.get_mut(&id) else {
                    return;
                };
                match NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d") {
                    Ok(to) => to,
                    Err(_) => {
                        *error = Some("Not a date".to_owned());
                        return;
                    }
                }
            }
        };
        self.moves.insert(id, Move::Sent);
        worker.send(Command::RescheduleAction { id, to });
    }
}

/// Lays out one row and returns what the user asked of it this frame.
fn row(ui: &mut Ui, action: &Action, state: RowState<'_>) -> Option<RowEvent> {
    let mut asked = None;
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    // Right to left first, so the title gets whatever width the controls
    // leave. Each nested layout costs about 0.6 µs a frame, so the row
    // keeps to two.
    let rect = ui
        .allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            let pending = match state {
                RowState::Saving => {
                    pending_label(ui, "Saving…");
                    true
                }
                RowState::Stored { timing, moving } => {
                    let pending = matches!(moving, Some(Move::Sent | Move::Stored));
                    asked = move_controls(ui, action, moving);
                    if timing == Timing::Backlog {
                        ui.add_space(4.0);
                        let color = ui.visuals().warn_fg_color;
                        pill(ui, "Backlog", color, PillStyle::Outlined);
                    }
                    pending
                }
            };
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let priority = action.priority();
                pill(
                    ui,
                    priority_label(priority),
                    priority_color(priority),
                    PillStyle::Filled,
                );
                ui.add_space(6.0);
                let title = RichText::new(action.title().as_str()).size(15.0);
                let title = if pending {
                    title.weak()
                } else {
                    title.strong()
                };
                ui.add(Label::new(title).truncate());
            });
        })
        .response
        .rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    asked
}

/// The row's controls for moving its Action, laid out right to left. Each
/// one is named after the Action so a screen reader can tell rows apart.
fn move_controls(ui: &mut Ui, action: &Action, moving: Option<&mut Move>) -> Option<RowEvent> {
    let title = action.title().as_str();
    match moving {
        Some(Move::Sent | Move::Stored) => {
            pending_label(ui, "Moving…");
            None
        }
        Some(Move::Editing { text, error }) => {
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
        Some(Move::Failed(_)) | None => {
            let move_to =
                row_button(ui, "Move to…", || format!("Move {title} to a date")).clicked();
            let tomorrow =
                row_button(ui, "Tomorrow", || format!("Move {title} to tomorrow")).clicked();
            if let Some(Move::Failed(message)) = moving {
                ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
            }
            if tomorrow {
                Some(RowEvent::Tomorrow)
            } else if move_to {
                Some(RowEvent::OpenMoveTo)
            } else {
                None
            }
        }
    }
}

/// A weak text button that shows its frame only under the pointer or focus,
/// so a list of rows reads as Actions first and controls second. It paints
/// itself, like `pill`, because `egui::Button` costs about 1.4 µs a frame
/// and every visible row has two. `name` is what a screen reader says.
fn row_button(ui: &mut Ui, text: &str, name: impl Fn() -> String) -> Response {
    let font = TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    let size = galley.size() + 2.0 * ui.spacing().button_padding;
    let size = vec2(size.x, size.y.max(ui.spacing().interact_size.y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name()));
    if ui.is_rect_visible(rect) {
        let color = if response.hovered() || response.has_focus() {
            let visuals = ui.style().interact(&response);
            ui.painter().rect(
                rect,
                visuals.corner_radius,
                visuals.weak_bg_fill,
                visuals.bg_stroke,
                StrokeKind::Inside,
            );
            visuals.text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        let top_left = rect.center() - galley.size() / 2.0;
        ui.painter().galley(top_left, galley, color);
    }
    response
}

fn pending_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).weak().italics());
}

fn move_field_id(id: ActionId) -> Id {
    Id::unique(("move_to", id))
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
