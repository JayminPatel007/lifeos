//! The Trackers view of the Cycles tab: what you record each day, the
//! active Trackers in your order with the archived ones below them, and the
//! form that defines a new one.

use domain::{
    Decimals, Tracker, TrackerError, TrackerId, TrackerKind, TrackerLineup, TrackerName,
    TrackerNameError, TrackerRevision, Unit,
};
use egui::accesskit::Role;
use egui::{
    Align, Button, Color32, Context, Id, Key, Layout, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextEdit, Ui, WidgetInfo, pos2, vec2,
};

use crate::cycles_zone::Notice;
use crate::versioned::{Draft, Edit, Effect, Versioned, Why};
use crate::widgets::{
    ERROR_COLOR, PILL_SIZE, PillStyle, SEGMENT_HEIGHT, pending_label, pill, row_button, row_title,
    segmented,
};
use crate::worker::{Command, SaveError, Worker};

const INTRO: &str = "What you record each day in the Focus Zone's End of day.";
const NAME_HINT: &str = "New tracker";
const NAME_FIELD_WIDTH: f32 = 190.0;
const UNIT_FIELD_WIDTH: f32 = 52.0;
const ROW_HEIGHT: f32 = 34.0;
/// Extra space between the kind pill and the name.
const NAME_GAP: f32 = 6.0;
/// The width of a move arrow's button, and its chevron's.
const ARROW_WIDTH: f32 = 22.0;
const ARROW_SIZE: f32 = 8.0;
/// How strongly an archived Tracker's pill shows, like a completed row's.
pub const ARCHIVED_STRENGTH: f32 = 0.55;
const STALE: &str = "Someone else changed this Tracker, so the change was not saved.";

/// Every Tracker as the server last listed it, with the one change on its
/// way there, and the form that defines a new one.
pub struct TrackersView {
    listed: Listed,
    /// The Tracker changed last, until the list after its save arrives. Its
    /// draft shows the lineup with the change made.
    change: Option<Change>,
    form: TrackerForm,
    renaming: Option<Renaming>,
    notice: Option<Notice>,
}

enum Listed {
    Loading,
    Failed(String),
    Loaded(TrackerLineup),
}

struct Change {
    id: TrackerId,
    draft: Draft<Slot, TrackerEdit>,
    /// The lineup the save in flight would make, which the server makes
    /// too: it runs the same rules.
    sent: Option<TrackerLineup>,
}

/// The lineup as a save of one of its Trackers sees it. The save carries
/// that Tracker's version, and the lineup's rules decide what a change does
/// to the others, such as a move that shifts them.
#[derive(Clone)]
struct Slot {
    lineup: TrackerLineup,
    id: TrackerId,
}

impl Slot {
    fn tracker(&self) -> &Tracker {
        self.lineup
            .get(self.id)
            .expect("a slot is made only for a Tracker its lineup has")
    }
}

impl Versioned for Slot {
    fn version(&self) -> i64 {
        self.tracker().version()
    }
}

/// One change to a Tracker.
#[derive(Clone)]
enum TrackerEdit {
    Rename(TrackerName),
    /// One place toward the top, or toward the bottom.
    Move(Step),
    Archive,
    /// Back among the active Trackers, after the last of them.
    Restore,
}

#[derive(Clone, Copy)]
enum Step {
    Up,
    Down,
}

impl Edit<Slot> for TrackerEdit {
    type Refusal = TrackerError;

    fn apply(&self, slot: &mut Slot) -> Result<(), TrackerError> {
        let tracker = slot.tracker();
        let mut revision = TrackerRevision {
            name: tracker.name().clone(),
            archived: tracker.archived(),
            position: tracker.position().map_or(0, u32::from),
        };
        match self {
            TrackerEdit::Rename(name) => revision.name = name.clone(),
            TrackerEdit::Move(Step::Up) => revision.position = revision.position.saturating_sub(1),
            TrackerEdit::Move(Step::Down) => revision.position += 1,
            TrackerEdit::Archive => revision.archived = true,
            TrackerEdit::Restore if revision.archived => {
                revision.archived = false;
                revision.position = slot.lineup.active().count() as u32;
            }
            TrackerEdit::Restore => {}
        }
        let version = tracker.version();
        slot.lineup.save(slot.id, revision, version).map(drop)
    }
}

/// The New tracker form.
struct TrackerForm {
    /// Goes with every try, so a retried define lands once.
    id: TrackerId,
    name: String,
    kind: KindChoice,
    unit: String,
    decimals: u8,
    error: Option<String>,
    /// A define is in flight.
    defining: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KindChoice {
    Number,
    Scale,
    YesNo,
}

/// A Tracker's name field while it is being renamed.
struct Renaming {
    id: TrackerId,
    text: String,
    error: Option<String>,
}

/// What the user asked of the view this frame.
enum Event {
    Define,
    StartRename(TrackerId),
    CommitRename,
    CancelRename,
    Edit(TrackerId, TrackerEdit),
}

/// What a row's controls show.
enum RowState<'a> {
    AtRest,
    Renaming(&'a mut Renaming),
    Saving,
}

impl TrackersView {
    pub fn new() -> Self {
        TrackersView {
            listed: Listed::Loading,
            change: None,
            form: TrackerForm::new(KindChoice::Number, 0),
            renaming: None,
            notice: None,
        }
    }

    /// Asks for every Tracker. What shows stays until the answer arrives.
    pub fn load(&self, worker: &Worker) {
        worker.send(Command::ListTrackers);
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if let Listed::Failed(_) = self.listed {
            self.load(worker);
        }
    }

    /// A rename being typed is dropped when the view goes.
    pub fn leave(&mut self) {
        self.renaming = None;
    }

    /// How many Trackers are active, once they are listed.
    pub fn active_count(&self) -> Option<usize> {
        self.lineup().map(|lineup| lineup.active().count())
    }

    /// A list after the last change's save ends it. A list while it is
    /// saving gives its draft the newer lineup, which a stale save applies
    /// its change to again.
    pub fn listed(&mut self, result: Result<TrackerLineup, String>, worker: &Worker) {
        let mut effects = Vec::new();
        match result {
            Ok(lineup) => {
                if let Some(change) = &mut self.change {
                    if change.draft.is_saving() && lineup.get(change.id).is_some() {
                        let slot = Slot {
                            lineup: lineup.clone(),
                            id: change.id,
                        };
                        effects = change.draft.read(Ok(slot));
                    } else {
                        self.change = None;
                    }
                }
                self.listed = Listed::Loaded(lineup);
            }
            Err(message) => {
                if let Some(change) = &mut self.change {
                    effects = change.draft.read(Err(message.clone()));
                }
                if !matches!(self.listed, Listed::Loaded(_)) {
                    self.listed = Listed::Failed(message);
                }
            }
        }
        self.run(effects, worker);
    }

    pub fn defined(&mut self, id: TrackerId, result: Result<Tracker, String>, worker: &Worker) {
        if self.form.id != id {
            return;
        }
        match result {
            Ok(_) => {
                // Ready for the next one, of the same kind.
                self.form = TrackerForm::new(self.form.kind, self.form.decimals);
                self.load(worker);
            }
            Err(message) => {
                self.form.defining = false;
                self.form.error = Some(message);
            }
        }
    }

    /// Every save moves the versions of the Trackers it shifts, so the
    /// lineup is listed again after it.
    pub fn saved(&mut self, id: TrackerId, result: Result<Tracker, SaveError>, worker: &Worker) {
        let Some(change) = self.change.as_mut().filter(|c| c.id == id) else {
            return;
        };
        let Some(sent) = change.sent.take() else {
            return;
        };
        let relist = !matches!(result, Err(SaveError::Stale));
        let result = result.map(|tracker| Slot {
            lineup: with_tracker(&sent, tracker),
            id,
        });
        let effects = change.draft.saved(result);
        self.run(effects, worker);
        if relist {
            self.load(worker);
        }
    }

    /// The lineup on screen: the listed one, or the last change's.
    fn lineup(&self) -> Option<&TrackerLineup> {
        let changed = self.change.as_ref().and_then(|c| c.draft.shown());
        match (changed, &self.listed) {
            (Some(slot), _) => Some(&slot.lineup),
            (None, Listed::Loaded(lineup)) => Some(lineup),
            (None, Listed::Loading | Listed::Failed(_)) => None,
        }
    }

    fn run(&mut self, effects: Vec<Effect<Slot, TrackerEdit>>, worker: &Worker) {
        for effect in effects {
            match effect {
                Effect::Save {
                    next,
                    expected_version,
                } => {
                    let tracker = next.tracker().clone();
                    if let Some(change) = &mut self.change {
                        change.sent = Some(next.lineup);
                    }
                    worker.send(Command::SaveTracker {
                        tracker,
                        expected_version,
                    });
                }
                Effect::Read => self.load(worker),
                Effect::Dropped(TrackerEdit::Rename(name), Why::Refused(e)) => {
                    // The name goes back into its field, so it is not lost.
                    if let Some(change) = &self.change {
                        self.renaming = Some(Renaming {
                            id: change.id,
                            text: name.as_str().to_owned(),
                            error: Some(refusal(&e)),
                        });
                    }
                }
                Effect::Dropped(_, why) => {
                    self.notice = Some(match why {
                        Why::Refused(e) => Notice::warn(&refusal(&e)),
                        Why::Stale => Notice::warn(STALE),
                        Why::Failed(message) => Notice::error(message),
                    });
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker) {
        let mut events = Vec::new();
        ui.label(RichText::new(INTRO).weak());
        ui.add_space(4.0);
        self.form.ui(ui, &mut events);
        if let Some(notice) = &self.notice {
            notice.ui(ui);
        }
        ui.add_space(10.0);
        ui.separator();
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| self.rows(ui, &mut events));
        for event in events {
            self.handle(event, ui.ctx(), worker);
        }
    }

    fn handle(&mut self, event: Event, ctx: &Context, worker: &Worker) {
        match event {
            Event::Define => self.define(worker),
            Event::StartRename(id) => {
                if let Some(tracker) = self.lineup().and_then(|l| l.get(id)) {
                    self.renaming = Some(Renaming {
                        id,
                        text: tracker.name().as_str().to_owned(),
                        error: None,
                    });
                    // Opens focused, so the name can be typed right away.
                    ctx.memory_mut(|m| m.request_focus(rename_id(id)));
                }
            }
            Event::CancelRename => self.renaming = None,
            Event::CommitRename => {
                let Some(renaming) = &mut self.renaming else {
                    return;
                };
                match TrackerName::parse(&renaming.text) {
                    Err(e) => renaming.error = Some(name_error(e)),
                    Ok(name) => {
                        let id = renaming.id;
                        self.renaming = None;
                        self.edit(id, TrackerEdit::Rename(name), worker);
                    }
                }
            }
            Event::Edit(id, edit) => self.edit(id, edit, worker),
        }
    }

    /// One Tracker changes at a time. A change to another while one saves
    /// is dropped: the row that saves says so.
    fn edit(&mut self, id: TrackerId, edit: TrackerEdit, worker: &Worker) {
        self.notice = None;
        let busy = self.change.as_ref().filter(|c| c.draft.is_saving());
        if busy.is_some_and(|c| c.id != id) {
            return;
        }
        if busy.is_none() {
            let Some(lineup) = self.lineup().filter(|l| l.get(id).is_some()) else {
                return;
            };
            let slot = Slot {
                lineup: lineup.clone(),
                id,
            };
            self.change = Some(Change {
                id,
                draft: Draft::loaded(slot),
                sent: None,
            });
        }
        let Some(change) = &mut self.change else {
            return;
        };
        let effects = change.draft.edit(edit);
        self.run(effects, worker);
    }

    /// Checks the form against the lineup here, so a mistake shows without
    /// a round trip. The server checks again and has the last word.
    fn define(&mut self, worker: &Worker) {
        let lineup = self.lineup().cloned();
        let form = &mut self.form;
        let parsed = form.parse().and_then(|(name, kind)| {
            if let Some(mut lineup) = lineup {
                lineup
                    .define(form.id, name.clone(), kind.clone())
                    .map_err(|e| refusal(&e))?;
            }
            Ok((name, kind))
        });
        match parsed {
            Err(message) => form.error = Some(message),
            Ok((name, kind)) => {
                form.error = None;
                form.defining = true;
                worker.send(Command::DefineTracker {
                    id: form.id,
                    name,
                    kind,
                });
            }
        }
    }

    fn rows(&mut self, ui: &mut Ui, events: &mut Vec<Event>) {
        let changed = self.change.as_ref().and_then(|c| c.draft.shown());
        let lineup = match (changed, &self.listed) {
            (Some(slot), _) => &slot.lineup,
            (None, Listed::Loaded(lineup)) => lineup,
            (None, Listed::Loading) => {
                ui.add_space(8.0);
                pending_label(ui, "Loading…");
                return;
            }
            (None, Listed::Failed(message)) => {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Could not load the Trackers. {message}"))
                        .color(ERROR_COLOR),
                );
                return;
            }
        };
        if lineup.trackers().is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("No Trackers yet.").weak());
            return;
        }
        let saving = self
            .change
            .as_ref()
            .filter(|c| c.draft.is_saving())
            .map(|c| c.id);
        let active: Vec<&Tracker> = lineup.active().collect();
        let archived: Vec<&Tracker> = lineup.trackers().iter().filter(|t| t.archived()).collect();
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, tracker) in active.iter().enumerate() {
            let moves = Moves {
                up: i > 0,
                down: i + 1 < active.len(),
            };
            let state = row_state(&mut self.renaming, saving, tracker.id());
            row(ui, tracker, moves, state, events);
        }
        if !archived.is_empty() {
            archived_heading(ui, archived.len());
            for tracker in &archived {
                let moves = Moves {
                    up: false,
                    down: false,
                };
                let state = row_state(&mut self.renaming, saving, tracker.id());
                row(ui, tracker, moves, state, events);
            }
        }
    }
}

impl TrackerForm {
    fn new(kind: KindChoice, decimals: u8) -> Self {
        TrackerForm {
            id: TrackerId::new(),
            name: String::new(),
            kind,
            unit: String::new(),
            decimals,
            error: None,
            defining: false,
        }
    }

    fn parse(&self) -> Result<(TrackerName, TrackerKind), String> {
        let name = TrackerName::parse(&self.name).map_err(name_error)?;
        let kind = match self.kind {
            KindChoice::Number => TrackerKind::Number {
                unit: Unit::parse(&self.unit)
                    .map_err(|_| format!("A unit is at most {} characters.", Unit::MAX_CHARS))?,
                decimals: Decimals::new(self.decimals.into()).map_err(|e| e.to_string())?,
            },
            KindChoice::Scale => TrackerKind::Scale,
            KindChoice::YesNo => TrackerKind::YesNo,
        };
        Ok((name, kind))
    }

    /// The name, the kind, and for a Number its unit and decimal places, on
    /// one line with **Create**.
    fn ui(&mut self, ui: &mut Ui, events: &mut Vec<Event>) {
        ui.horizontal(|ui| {
            ui.set_min_height(SEGMENT_HEIGHT);
            let field = ui
                .add(
                    TextEdit::singleline(&mut self.name)
                        .hint_text(NAME_HINT)
                        .char_limit(TrackerName::MAX_CHARS)
                        .desired_width(NAME_FIELD_WIDTH),
                )
                .accessible_name("New tracker name");
            if field.changed() {
                self.error = None;
            }
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let kinds = [
                (KindChoice::Number, "Number"),
                (KindChoice::Scale, "Scale"),
                (KindChoice::YesNo, "Yes/No"),
            ];
            if let Some(kind) = segmented(ui, &kinds, self.kind, Role::RadioButton, str::to_owned) {
                self.kind = kind;
            }
            if self.kind == KindChoice::Number {
                ui.add(
                    TextEdit::singleline(&mut self.unit)
                        .hint_text("Unit")
                        .char_limit(Unit::MAX_CHARS)
                        .desired_width(UNIT_FIELD_WIDTH),
                )
                .accessible_name("Unit");
                let places = [(0, "1"), (1, "0.1"), (2, "0.01")];
                if let Some(decimals) =
                    segmented(ui, &places, self.decimals, Role::RadioButton, places_name)
                {
                    self.decimals = decimals;
                }
            }
            let create = ui.add_enabled(!self.defining, Button::new("Create"));
            if self.defining {
                pending_label(ui, "Saving…");
            }
            if create.clicked() || entered {
                field.request_focus();
                events.push(Event::Define);
            }
        });
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(ERROR_COLOR));
        }
    }
}

/// The row of `id` shows its name's field while it is renamed, and says
/// "Saving…" while its change saves.
fn row_state(
    renaming: &mut Option<Renaming>,
    saving: Option<TrackerId>,
    id: TrackerId,
) -> RowState<'_> {
    match renaming {
        Some(renaming) if renaming.id == id => RowState::Renaming(renaming),
        _ if saving == Some(id) => RowState::Saving,
        _ => RowState::AtRest,
    }
}

/// Which way an active Tracker can move.
struct Moves {
    up: bool,
    down: bool,
}

/// One Tracker: its kind, its name with what it records, and its controls
/// at the right. An archived one recedes and offers only **Restore**.
fn row(ui: &mut Ui, tracker: &Tracker, moves: Moves, state: RowState<'_>, events: &mut Vec<Event>) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let name = tracker.name().as_str();
    let id = tracker.id();
    let strength = if tracker.archived() {
        ARCHIVED_STRENGTH
    } else {
        1.0
    };
    let rect = ui
        .allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            let renaming = match state {
                RowState::Saving => {
                    pending_label(ui, "Saving…");
                    None
                }
                RowState::Renaming(renaming) => Some(renaming),
                RowState::AtRest if tracker.archived() => {
                    if row_button(ui, "Restore", || format!("Restore {name}")).clicked() {
                        events.push(Event::Edit(id, TrackerEdit::Restore));
                    }
                    None
                }
                RowState::AtRest => {
                    if move_button(ui, Step::Down, moves.down, || format!("Move {name} down")) {
                        events.push(Event::Edit(id, TrackerEdit::Move(Step::Down)));
                    }
                    if move_button(ui, Step::Up, moves.up, || format!("Move {name} up")) {
                        events.push(Event::Edit(id, TrackerEdit::Move(Step::Up)));
                    }
                    if row_button(ui, "Archive", || format!("Archive {name}")).clicked() {
                        events.push(Event::Edit(id, TrackerEdit::Archive));
                    }
                    if row_button(ui, "Rename", || format!("Rename {name}")).clicked() {
                        events.push(Event::StartRename(id));
                    }
                    None
                }
            };
            let gap = ui.spacing().item_spacing.x;
            let width = ui.available_width() - PILL_SIZE.x - NAME_GAP - gap;
            match renaming {
                Some(renaming) => rename_field(ui, renaming, name, width, events),
                None => {
                    let text = RichText::new(name).size(15.0);
                    let text = if tracker.archived() {
                        text.weak()
                    } else {
                        text.strong()
                    };
                    let note = kind_note(tracker.kind());
                    row_title(ui, text, Some(&note), width, Role::Label, 0.0);
                }
            }
            ui.add_space(NAME_GAP);
            let (label, color) = kind_pill(tracker.kind());
            pill(ui, label, color.gamma_multiply(strength), PillStyle::Filled);
        })
        .response
        .rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
}

/// The name's field with **Save** and **Cancel**, laid out right to left
/// in `width`. Enter saves and Escape cancels.
fn rename_field(
    ui: &mut Ui,
    renaming: &mut Renaming,
    name: &str,
    width: f32,
    events: &mut Vec<Event>,
) {
    let start = ui.available_width();
    if ui
        .button("Cancel")
        .accessible_name(format!("Cancel renaming {name}"))
        .clicked()
    {
        events.push(Event::CancelRename);
    }
    if ui
        .button("Save")
        .accessible_name(format!("Save the name of {name}"))
        .clicked()
    {
        events.push(Event::CommitRename);
    }
    if let Some(error) = &renaming.error {
        ui.label(RichText::new(error).color(ERROR_COLOR));
    }
    let used = start - ui.available_width();
    let field_id = rename_id(renaming.id);
    let field = ui
        .add(
            TextEdit::singleline(&mut renaming.text)
                .id(field_id)
                .char_limit(TrackerName::MAX_CHARS)
                .desired_width((width - used).max(80.0)),
        )
        .accessible_name(format!("Name of {name}"));
    if field.changed() {
        renaming.error = None;
    }
    if field.lost_focus() {
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            events.push(Event::CommitRename);
        } else if ui.input(|i| i.key_pressed(Key::Escape)) {
            events.push(Event::CancelRename);
        }
    }
}

/// A chevron that moves a Tracker up or down, drawn like a `row_button`.
/// On the first or last row it is left out and its space kept, so the
/// arrows of every row line up. Returns whether it was clicked.
fn move_button(ui: &mut Ui, step: Step, shown: bool, name: impl Fn() -> String) -> bool {
    let size = vec2(ARROW_WIDTH, ui.spacing().interact_size.y);
    if !shown {
        ui.allocate_exact_size(size, Sense::hover());
        return false;
    }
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
        let (x, y) = (ARROW_SIZE, ARROW_SIZE / 2.0);
        let tip = match step {
            Step::Up => -y,
            Step::Down => y,
        };
        let c = rect.center();
        ui.painter().line(
            vec![
                pos2(c.x - x / 2.0, c.y - tip / 2.0),
                pos2(c.x, c.y + tip / 2.0),
                pos2(c.x + x / 2.0, c.y - tip / 2.0),
            ],
            Stroke::new(1.4, color),
        );
    }
    response.clicked()
}

/// "Archived" with its count, over the archived Trackers.
fn archived_heading(ui: &mut Ui, count: usize) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Max), |ui| {
        ui.set_min_size(size);
        ui.label(RichText::new("Archived").strong());
        ui.label(RichText::new(count.to_string()).weak());
    });
}

/// The kind's pill text and color.
fn kind_pill(kind: &TrackerKind) -> (&'static str, Color32) {
    let text = match kind {
        TrackerKind::Number { .. } => "Number",
        TrackerKind::Scale => "Scale",
        TrackerKind::YesNo => "Yes/No",
    };
    (text, kind_color(kind))
}

/// The kind's color, on its pill and its bars. Each reads on both themes.
pub fn kind_color(kind: &TrackerKind) -> Color32 {
    match kind {
        TrackerKind::Number { .. } => Color32::from_rgb(72, 145, 235),
        TrackerKind::Scale => Color32::from_rgb(170, 120, 225),
        TrackerKind::YesNo => Color32::from_rgb(76, 175, 110),
    }
}

/// What a Tracker records, after its name: "h, 1 decimal place", "1 to 5",
/// or "yes or no".
fn kind_note(kind: &TrackerKind) -> String {
    match kind {
        TrackerKind::Number { unit, decimals } => {
            let places = match decimals.get() {
                0 => "whole numbers".to_owned(),
                1 => "1 decimal place".to_owned(),
                n => format!("{n} decimal places"),
            };
            if unit.as_str().is_empty() {
                places
            } else {
                format!("{}, {places}", unit.as_str())
            }
        }
        TrackerKind::Scale => "1 to 5".to_owned(),
        TrackerKind::YesNo => "yes or no".to_owned(),
    }
}

/// What a screen reader calls each decimal places choice of the form.
fn places_name(label: &str) -> String {
    match label {
        "1" => "Whole numbers".to_owned(),
        "0.1" => "1 decimal place".to_owned(),
        _ => "2 decimal places".to_owned(),
    }
}

fn name_error(e: TrackerNameError) -> String {
    match e {
        TrackerNameError::Empty => "Name the Tracker.".to_owned(),
        TrackerNameError::TooLong => {
            format!("A name is at most {} characters.", TrackerName::MAX_CHARS)
        }
    }
}

/// Why the lineup refuses a change, in the client's words.
fn refusal(e: &TrackerError) -> String {
    match e {
        TrackerError::NameTaken(name) => format!("Another Tracker is named {name}."),
        TrackerError::TooManyActive => format!(
            "{} Trackers are active, the most. Archive one first.",
            TrackerLineup::MAX_ACTIVE
        ),
        TrackerError::PositionOutOfRange { .. } => "That Tracker cannot move further.".to_owned(),
        other => {
            let text = other.to_string();
            let mut chars = text.chars();
            match chars.next() {
                Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
                None => text,
            }
        }
    }
}

/// `lineup` with `tracker` as the server stored it.
fn with_tracker(lineup: &TrackerLineup, tracker: Tracker) -> TrackerLineup {
    let trackers = lineup
        .trackers()
        .iter()
        .map(|t| {
            if t.id() == tracker.id() {
                tracker.clone()
            } else {
                t.clone()
            }
        })
        .collect();
    TrackerLineup::restore(trackers)
}

fn rename_id(id: TrackerId) -> Id {
    Id::unique(("rename tracker", id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lineup(names: &[&str]) -> TrackerLineup {
        let mut lineup = TrackerLineup::restore(Vec::new());
        for name in names {
            let name = TrackerName::parse(name).unwrap();
            lineup
                .define(TrackerId::new(), name, TrackerKind::Scale)
                .unwrap();
        }
        lineup
    }

    fn names(lineup: &TrackerLineup) -> Vec<(&str, bool)> {
        lineup
            .trackers()
            .iter()
            .map(|t| (t.name().as_str(), t.archived()))
            .collect()
    }

    fn slot(lineup: &TrackerLineup, at: usize) -> Slot {
        Slot {
            lineup: lineup.clone(),
            id: lineup.trackers()[at].id(),
        }
    }

    #[test]
    fn a_move_shifts_the_neighbour_and_bumps_both_versions() {
        let mut slot = slot(&lineup(&["Sleep", "Energy", "Ran"]), 2);
        TrackerEdit::Move(Step::Up).apply(&mut slot).unwrap();
        assert_eq!(
            names(&slot.lineup),
            [("Sleep", false), ("Ran", false), ("Energy", false)]
        );
        let versions: Vec<i64> = slot
            .lineup
            .trackers()
            .iter()
            .map(Tracker::version)
            .collect();
        assert_eq!(versions, [1, 2, 2]);
    }

    #[test]
    fn the_first_cannot_move_up_and_the_last_cannot_move_down() {
        let lineup = lineup(&["Sleep", "Energy"]);
        let mut first = slot(&lineup, 0);
        TrackerEdit::Move(Step::Up).apply(&mut first).unwrap();
        assert_eq!(first.version(), 1, "nothing changed");
        let mut last = slot(&lineup, 1);
        assert!(matches!(
            TrackerEdit::Move(Step::Down).apply(&mut last),
            Err(TrackerError::PositionOutOfRange { .. })
        ));
    }

    #[test]
    fn archive_then_restore_puts_it_after_the_active_ones() {
        let mut slot = slot(&lineup(&["Sleep", "Energy", "Ran"]), 0);
        TrackerEdit::Archive.apply(&mut slot).unwrap();
        assert_eq!(
            names(&slot.lineup),
            [("Energy", false), ("Ran", false), ("Sleep", true)]
        );
        TrackerEdit::Restore.apply(&mut slot).unwrap();
        assert_eq!(
            names(&slot.lineup),
            [("Energy", false), ("Ran", false), ("Sleep", false)]
        );
    }

    #[test]
    fn a_ninth_active_tracker_cannot_be_restored() {
        let names = ["A", "B", "C", "D", "E", "F", "G", "H"];
        let mut slot = slot(&lineup(&names), 0);
        TrackerEdit::Archive.apply(&mut slot).unwrap();
        let ninth = TrackerName::parse("I").unwrap();
        slot.lineup
            .define(TrackerId::new(), ninth, TrackerKind::YesNo)
            .unwrap();
        assert!(matches!(
            TrackerEdit::Restore.apply(&mut slot),
            Err(TrackerError::TooManyActive)
        ));
    }

    #[test]
    fn a_rename_to_another_trackers_name_is_refused_with_case_ignored() {
        let mut slot = slot(&lineup(&["Sleep", "Energy"]), 1);
        let taken = TrackerName::parse("sleep").unwrap();
        let refused = TrackerEdit::Rename(taken).apply(&mut slot).unwrap_err();
        assert_eq!(refusal(&refused), "Another Tracker is named sleep.");
    }

    /// What a draft's effects send: each save's lineup and expected
    /// version, or a read.
    fn sent(effects: &[Effect<Slot, TrackerEdit>]) -> Vec<String> {
        effects
            .iter()
            .map(|e| match e {
                Effect::Save {
                    next,
                    expected_version,
                } => {
                    let order: Vec<&str> =
                        next.lineup.active().map(|t| t.name().as_str()).collect();
                    format!("save {order:?} at v{expected_version}")
                }
                Effect::Read => "read".to_owned(),
                Effect::Dropped(_, Why::Stale) => "stale".to_owned(),
                Effect::Dropped(..) => "dropped".to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_stale_move_reads_the_lineup_and_moves_again_once() {
        let listed = lineup(&["Sleep", "Energy", "Ran"]);
        let mut draft = Draft::loaded(slot(&listed, 2));
        assert_eq!(
            sent(&draft.edit(TrackerEdit::Move(Step::Up))),
            [r#"save ["Sleep", "Ran", "Energy"] at v1"#]
        );
        // Someone else moved Sleep to the end, which shifted Ran.
        let mut newer = listed.clone();
        let sleep = newer.trackers()[0].clone();
        let to_end = TrackerRevision {
            name: sleep.name().clone(),
            archived: false,
            position: 2,
        };
        newer.save(sleep.id(), to_end, 1).unwrap();
        assert_eq!(sent(&draft.saved(Err(SaveError::Stale))), ["read"]);
        let reread = Slot {
            lineup: newer,
            id: listed.trackers()[2].id(),
        };
        assert_eq!(
            sent(&draft.read(Ok(reread))),
            [r#"save ["Ran", "Energy", "Sleep"] at v2"#],
            "the move applies to the newer lineup with its version"
        );
        assert_eq!(
            sent(&draft.saved(Err(SaveError::Stale))),
            ["stale", "read"],
            "a second stale save gives up"
        );
    }

    #[test]
    fn the_note_says_what_a_tracker_records() {
        let number = |unit: &str, places: u32| TrackerKind::Number {
            unit: Unit::parse(unit).unwrap(),
            decimals: Decimals::new(places).unwrap(),
        };
        assert_eq!(kind_note(&number("h", 1)), "h, 1 decimal place");
        assert_eq!(kind_note(&number("km", 2)), "km, 2 decimal places");
        assert_eq!(kind_note(&number("", 0)), "whole numbers");
        assert_eq!(kind_note(&TrackerKind::Scale), "1 to 5");
    }
}
