//! Your Purpose and Pillars at the top of the Alignment Zone, and the form
//! that edits them as one set.

use domain::{PillarText, PillarTextError, PillarsAndPurpose, PillarsError};
use egui::accesskit::Role;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, RichText, Sense,
    TextEdit, Ui, WidgetInfo, vec2,
};

use crate::widgets::{ERROR_COLOR, pending_label, row_button, title_label};
use crate::worker::{Command, Worker};

const PILLAR_COLOR: Color32 = Color32::from_rgb(170, 140, 225);
const PILL_HEIGHT: f32 = 24.0;
const PILL_PADDING: f32 = 12.0;
/// A long Pillar is cut short with "…" past this width, and shows in full on hover.
const PILL_MAX_TEXT_WIDTH: f32 = 220.0;
/// The form's "Purpose" and "Pillars" labels, left of the fields.
const FORM_LABEL_WIDTH: f32 = 64.0;
const COLUMN_GAP: f32 = 16.0;
const HINT: &str = "PPV Pro suggests two to six Pillars.";
const STALE: &str = "Someone else changed these. Reload to see them.";
const DUPLICATE: &str = "Already a Pillar";

/// The Pillars and Purpose as the server stored them.
#[derive(Debug, Clone)]
pub struct StoredPillars {
    pub set: PillarsAndPurpose,
    /// The server's hint that there are fewer than two Pillars.
    pub needs_more_pillars: bool,
}

pub enum SaveError {
    /// Someone saved since the form read its set, so the server kept theirs.
    Stale,
    /// The server refused the save or could not be reached. A message for the user.
    Refused(String),
}

pub struct Pillars {
    stored: Stored,
    /// Open while the user edits the set. The summary hides meanwhile.
    form: Option<Form>,
}

enum Stored {
    Loading,
    Loaded(StoredPillars),
    Failed(String),
}

struct Form {
    /// The set the form was filled from. Its version goes with the save.
    base: PillarsAndPurpose,
    purpose: String,
    pillars: Vec<Field>,
    status: Status,
}

#[derive(Default)]
struct Field {
    text: String,
    error: Option<String>,
}

enum Status {
    Editing,
    Saving,
    /// The server refused the save or could not be reached.
    Refused(String),
    /// The server holds a newer set than `base`. The edits stay until Reload.
    Stale,
    /// Asked the server for its newer set, to fill the form with it.
    Reloading,
}

/// What the user asked of the section this frame.
enum Event {
    Edit,
    AddPillar,
    Remove(usize),
    Save,
    Cancel,
    Reload,
}

impl Pillars {
    /// Asks the server for the set right away.
    pub fn new(worker: &Worker) -> Self {
        worker.send(Command::GetPillars);
        Pillars {
            stored: Stored::Loading,
            form: None,
        }
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if let Stored::Failed(_) = self.stored {
            worker.send(Command::GetPillars);
        }
    }

    pub fn loaded(&mut self, result: Result<StoredPillars, String>) {
        if let Some(form) = &mut self.form
            && let Status::Reloading = form.status
        {
            match &result {
                Ok(stored) => *form = Form::fill(&stored.set),
                Err(message) => form.status = Status::Refused(message.clone()),
            }
        }
        self.stored = match result {
            Ok(stored) => Stored::Loaded(stored),
            Err(message) => Stored::Failed(message),
        };
    }

    pub fn saved(&mut self, result: Result<StoredPillars, SaveError>) {
        match result {
            Ok(stored) => {
                self.form = None;
                self.stored = Stored::Loaded(stored);
            }
            Err(error) => {
                if let Some(form) = &mut self.form {
                    form.status = match error {
                        SaveError::Stale => Status::Stale,
                        SaveError::Refused(message) => Status::Refused(message),
                    };
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker) {
        let (stored, form) = (&self.stored, &mut self.form);
        let event = Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                match form {
                    Some(form) => form.ui(ui),
                    None => summary(ui, stored),
                }
            })
            .inner;
        if let Some(event) = event {
            self.handle(ui, event, worker);
        }
    }

    fn handle(&mut self, ui: &Ui, event: Event, worker: &Worker) {
        match (event, &mut self.form) {
            (Event::Edit, None) => {
                if let Stored::Loaded(stored) = &self.stored {
                    self.form = Some(Form::fill(&stored.set));
                    ui.memory_mut(|m| m.request_focus(purpose_id()));
                }
            }
            (Event::AddPillar, Some(form)) => {
                form.pillars.push(Field::default());
                let index = form.pillars.len() - 1;
                ui.memory_mut(|m| m.request_focus(pillar_id(index)));
            }
            (Event::Remove(index), Some(form)) => {
                form.pillars.remove(index);
                form.edited();
            }
            (Event::Save, Some(form)) => form.submit(worker),
            (Event::Cancel, Some(_)) => self.form = None,
            (Event::Reload, Some(form)) => {
                form.status = Status::Reloading;
                worker.send(Command::GetPillars);
            }
            _ => {}
        }
    }
}

/// The Purpose, the Pillars as pills, and Edit.
fn summary(ui: &mut Ui, stored: &Stored) -> Option<Event> {
    let stored = match stored {
        Stored::Loading => {
            pending_label(ui, "Loading…");
            return None;
        }
        Stored::Failed(message) => {
            ui.label(
                RichText::new(format!("Could not load the Pillars. {message}")).color(ERROR_COLOR),
            );
            return None;
        }
        Stored::Loaded(stored) => stored,
    };
    let mut edit = false;
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::right_to_left(Align::Center),
        |ui| {
            edit = row_button(ui, "Edit", || "Edit Pillars and Purpose".to_owned()).clicked();
            let width = ui.available_width();
            let purpose = stored.set.purpose();
            if purpose.is_empty() {
                title_label(
                    ui,
                    RichText::new("No Purpose yet.").size(16.0).weak().italics(),
                    width,
                    Role::Label,
                );
            } else {
                title_label(ui, RichText::new(purpose).size(16.0), width, Role::Label);
            }
        },
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if stored.set.pillars().is_empty() {
            ui.label(RichText::new("No Pillars yet.").weak().italics());
            ui.add_space(4.0);
        }
        for pillar in stored.set.pillars() {
            pillar_pill(ui, pillar.as_str());
        }
        if stored.needs_more_pillars {
            ui.add_space(4.0);
            ui.label(RichText::new(HINT).color(ui.visuals().warn_fg_color));
        }
    });
    edit.then_some(Event::Edit)
}

/// One Pillar as a pill as wide as its text. A screen reader hears the
/// Pillars as a list.
fn pillar_pill(ui: &mut Ui, text: &str) {
    let mut job =
        LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(14.0), PILLAR_COLOR);
    job.wrap = TextWrapping::truncate_at_width(PILL_MAX_TEXT_WIDTH);
    let galley = ui.painter().layout_job(job);
    let size = vec2(galley.size().x + 2.0 * PILL_PADDING, PILL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, text));
    if ui.is_rect_visible(rect) {
        let elided = galley.elided;
        ui.painter()
            .rect_filled(rect, 6.0, PILLAR_COLOR.gamma_multiply(0.16));
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, PILLAR_COLOR);
        if elided {
            response.on_hover_text(text);
        }
    }
}

impl Form {
    /// The form for `set`, with one empty Pillar field when it has none.
    fn fill(set: &PillarsAndPurpose) -> Self {
        let mut pillars: Vec<Field> = set
            .pillars()
            .iter()
            .map(|p| Field {
                text: p.as_str().to_owned(),
                error: None,
            })
            .collect();
        if pillars.is_empty() {
            pillars.push(Field::default());
        }
        Form {
            base: set.clone(),
            purpose: set.purpose().to_owned(),
            pillars,
            status: Status::Editing,
        }
    }

    /// A refusal no longer applies once the user changes the form. A stale
    /// save still does, until Reload.
    fn edited(&mut self) {
        if let Status::Refused(_) = self.status {
            self.status = Status::Editing;
        }
    }

    /// Parses the Pillars and checks the set with the domain here, so an
    /// over-long or repeated Pillar fails without a round trip. The server
    /// checks again and has the last word. Blank Pillar fields are dropped.
    fn submit(&mut self, worker: &Worker) {
        self.pillars.retain(|f| !f.text.trim().is_empty());
        let mut parsed = Vec::with_capacity(self.pillars.len());
        for field in &mut self.pillars {
            match PillarText::parse(&field.text) {
                Ok(pillar) => parsed.push(pillar),
                Err(e) => field.error = Some(pillar_error(e)),
            }
        }
        if parsed.len() < self.pillars.len() {
            return;
        }
        let mut set = self.base.clone();
        match set.replace(&self.purpose, parsed) {
            Ok(()) => {
                self.status = Status::Saving;
                worker.send(Command::SetPillars {
                    set,
                    expected_version: self.base.version(),
                });
            }
            Err(PillarsError::Duplicate { index }) => {
                self.pillars[index].error = Some(DUPLICATE.to_owned());
            }
            Err(e @ PillarsError::TooMany) => self.status = Status::Refused(e.to_string()),
        }
    }

    fn ui(&mut self, ui: &mut Ui) -> Option<Event> {
        let busy = matches!(self.status, Status::Saving | Status::Reloading);
        let (mut asked, entered) = ui
            .add_enabled_ui(!busy, |ui| {
                let purpose = ui
                    .horizontal(|ui| {
                        form_label(ui, "Purpose");
                        ui.add(
                            TextEdit::singleline(&mut self.purpose)
                                .id(purpose_id())
                                .hint_text("What your life is for")
                                .desired_width(ui.available_width()),
                        )
                        .accessible_name("Purpose")
                    })
                    .inner;
                if purpose.changed() {
                    self.edited();
                }
                ui.add_space(4.0);
                let (asked, entered) = self.pillar_fields(ui);
                (asked, entered || submitted(ui, &purpose))
            })
            .inner;
        if entered {
            asked = Some(Event::Save);
        }
        ui.add_space(6.0);
        if let Some(event) = self.message(ui) {
            asked = Some(event);
        }
        if let Some(event) = self.buttons(ui) {
            asked = Some(event);
        }
        asked
    }

    /// The Pillar fields in two columns, each with its remove button and
    /// any error under it. Returns what was asked, and whether Enter was
    /// pressed in a field.
    fn pillar_fields(&mut self, ui: &mut Ui) -> (Option<Event>, bool) {
        let mut asked = None;
        let mut entered = false;
        let mut edited = false;
        ui.horizontal_top(|ui| {
            form_label(ui, "Pillars");
            let column = (ui.available_width() - COLUMN_GAP) / 2.0;
            ui.vertical(|ui| {
                for (row, pair) in self.pillars.chunks_mut(2).enumerate() {
                    ui.horizontal_top(|ui| {
                        for (col, field) in pair.iter_mut().enumerate() {
                            let index = 2 * row + col;
                            if col == 1 {
                                ui.add_space(COLUMN_GAP - ui.spacing().item_spacing.x);
                            }
                            ui.allocate_ui_with_layout(
                                vec2(column, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(column);
                                    let (remove, changed, enter) =
                                        pillar_field(ui, index, field, column);
                                    if remove {
                                        asked = Some(Event::Remove(index));
                                    }
                                    edited |= changed;
                                    entered |= enter;
                                },
                            );
                        }
                    });
                }
            });
        });
        if edited {
            self.edited();
        }
        (asked, entered)
    }

    /// The stale-save or refusal message under the fields, with Reload
    /// after a stale save.
    fn message(&self, ui: &mut Ui) -> Option<Event> {
        let mut asked = None;
        if let Status::Editing | Status::Saving = self.status {
            return None;
        }
        ui.horizontal(|ui| {
            ui.add_space(FORM_LABEL_WIDTH + ui.spacing().item_spacing.x);
            match &self.status {
                Status::Editing | Status::Saving => {}
                Status::Refused(message) => {
                    ui.label(RichText::new(message.as_str()).color(ERROR_COLOR));
                }
                Status::Stale => {
                    ui.label(RichText::new(STALE).color(ui.visuals().warn_fg_color));
                    if ui.button("Reload").clicked() {
                        asked = Some(Event::Reload);
                    }
                }
                Status::Reloading => {
                    ui.label(RichText::new(STALE).color(ui.visuals().warn_fg_color));
                    pending_label(ui, "Loading…");
                }
            }
        });
        asked
    }

    /// Add pillar on the left, Cancel and Save on the right. None of them
    /// while a save or a reload is in flight.
    fn buttons(&self, ui: &mut Ui) -> Option<Event> {
        let mut asked = None;
        let height = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), height),
            Layout::right_to_left(Align::Center),
            |ui| {
                match self.status {
                    Status::Saving => return pending_label(ui, "Saving…"),
                    // The message above says it is loading.
                    Status::Reloading => return,
                    Status::Editing | Status::Refused(_) | Status::Stale => {}
                }
                if ui.button("Save").clicked() {
                    asked = Some(Event::Save);
                }
                if ui.button("Cancel").clicked() {
                    asked = Some(Event::Cancel);
                }
                if self.pillars.len() < PillarsAndPurpose::MAX_PILLARS {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add_space(FORM_LABEL_WIDTH + ui.spacing().item_spacing.x - 4.0);
                        if row_button(ui, "+ Add pillar", || "Add pillar".to_owned()).clicked() {
                            asked = Some(Event::AddPillar);
                        }
                    });
                }
            },
        );
        asked
    }
}

/// One Pillar's field and remove button, with its error under them. Returns
/// whether remove was clicked, the text changed, and Enter was pressed.
fn pillar_field(ui: &mut Ui, index: usize, field: &mut Field, width: f32) -> (bool, bool, bool) {
    let name = format!("Pillar {}", index + 1);
    let (remove, changed, entered) = ui
        .horizontal(|ui| {
            let remove_width = 22.0 + ui.spacing().item_spacing.x;
            let response = ui
                .add(
                    TextEdit::singleline(&mut field.text)
                        .id(pillar_id(index))
                        .hint_text("Pillar")
                        .desired_width(width - remove_width),
                )
                .accessible_name(name.as_str());
            let remove = row_button(ui, "×", || format!("Remove {name}")).clicked();
            (remove, response.changed(), submitted(ui, &response))
        })
        .inner;
    if changed {
        field.error = None;
    }
    if let Some(error) = &field.error {
        ui.label(RichText::new(error.as_str()).size(12.5).color(ERROR_COLOR));
    }
    (remove, changed, entered)
}

fn form_label(ui: &mut Ui, text: &str) {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        vec2(FORM_LABEL_WIDTH, height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(FORM_LABEL_WIDTH);
            ui.label(RichText::new(text).weak());
        },
    );
}

fn submitted(ui: &Ui, field: &egui::Response) -> bool {
    field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn pillar_error(e: PillarTextError) -> String {
    match e {
        PillarTextError::Empty => "A Pillar is required".to_owned(),
        PillarTextError::TooLong => format!("Longer than {} characters", PillarText::MAX_CHARS),
    }
}

fn purpose_id() -> Id {
    Id::unique("purpose")
}

fn pillar_id(index: usize) -> Id {
    Id::unique(("pillar", index))
}
