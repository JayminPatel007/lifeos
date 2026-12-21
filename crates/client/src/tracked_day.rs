//! One day's Tracker values in the Focus Zone's End of day section: a
//! compact control per active Tracker, each saving as it changes. Every
//! control paints itself, since the section shows on every frame of the
//! Focus Zone. Only a Number Tracker that is being typed in pays for a
//! real text field.

use std::collections::HashMap;

use chrono::NaiveDate;
use domain::{
    Decimal, DecimalError, ScaleValue, TrackedValue, Tracker, TrackerEntry, TrackerError,
    TrackerId, TrackerKind, TrackerLineup,
};
use egui::accesskit::Role;
use egui::{
    Align2, Color32, Context, FontId, Id, Key, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui,
    WidgetInfo, pos2, vec2,
};

use crate::widgets::{
    COMPACT_SEGMENT_HEIGHT, ERROR_COLOR, compact_segmented, pending_label, row_button,
    row_button_space,
};
use crate::worker::{Command, Worker};

/// Every control is as tall as a text field, so the line stays even.
const CONTROL_HEIGHT: f32 = COMPACT_SEGMENT_HEIGHT;
const NUMBER_WIDTH: f32 = 52.0;
const DOT_RADIUS: f32 = 6.0;
/// The space between two scale dots.
const DOT_GAP: f32 = 5.0;
/// The space between a Tracker's name and its control, and its control and
/// its unit or **×**.
const INNER_GAP: f32 = 6.0;
/// The space between one Tracker and the next.
const TRACKER_GAP: f32 = 18.0;
const NAME_SIZE: f32 = 13.5;
const CLEAR: &str = "×";
/// A recorded value's color: the dots that are on.
const VALUE_COLOR: Color32 = Color32::from_rgb(72, 145, 235);

/// The values of `date` as the server last listed them, with the ones on
/// their way there.
pub struct TrackedDay {
    date: NaiveDate,
    /// The active Trackers in order, as the server last listed them.
    trackers: Vec<Tracker>,
    stored: Stored,
    /// Values sent and not yet answered, by Tracker.
    sending: HashMap<TrackerId, Sending>,
    /// A Number Tracker's field while a value is typed in it.
    typing: Option<Typing>,
    /// Why a Tracker's last value was not stored.
    refused: Option<(TrackerId, String)>,
}

enum Stored {
    Loading,
    Failed(String),
    Loaded(HashMap<TrackerId, TrackedValue>),
}

/// The worker answers in order, so once every save of a Tracker is
/// answered, the stored value is the last one sent.
struct Sending {
    count: u32,
    /// The last value sent, which shows meanwhile. `None` clears.
    latest: Option<TrackedValue>,
}

struct Typing {
    id: TrackerId,
    text: String,
    /// Why the text is not a value of the Tracker.
    error: Option<String>,
}

/// What the user asked of the section this frame.
enum Ask {
    /// Opens the field of a Number Tracker.
    Type(TrackerId),
    /// The field lost focus: saves what it holds.
    Commit,
    CancelTyping,
    Set(TrackerId, Option<TrackedValue>),
}

impl TrackedDay {
    /// Asks for the active Trackers and the values of `today` right away.
    pub fn new(worker: &Worker, today: NaiveDate) -> Self {
        let day = TrackedDay {
            date: today,
            trackers: Vec::new(),
            stored: Stored::Loading,
            sending: HashMap::new(),
            typing: None,
            refused: None,
        };
        day.load(worker);
        day
    }

    fn load(&self, worker: &Worker) {
        worker.send(Command::ListTrackers);
        worker.send(Command::ListValues { on: self.date });
    }

    /// Asks again, since the Trackers may have changed in the Cycles tab.
    /// What shows stays until the answers arrive, unless `today` is
    /// another day, which starts over on that day's values.
    pub fn reload(&mut self, worker: &Worker, today: NaiveDate) {
        if today == self.date {
            self.load(worker);
        } else {
            let trackers = std::mem::take(&mut self.trackers);
            *self = TrackedDay::new(worker, today);
            self.trackers = trackers;
        }
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if let Stored::Failed(_) = self.stored {
            worker.send(Command::ListValues { on: self.date });
        }
    }

    /// Keeps the Trackers it has when they cannot be read.
    pub fn trackers_listed(&mut self, result: &Result<TrackerLineup, String>) {
        let Ok(lineup) = result else {
            return;
        };
        self.trackers = lineup.active().cloned().collect();
        let active = |id: TrackerId| self.trackers.iter().any(|t| t.id() == id);
        if self.typing.as_ref().is_some_and(|t| !active(t.id)) {
            self.typing = None;
        }
    }

    /// A list of another day is dropped. A failed one keeps the values
    /// shown.
    pub fn values_listed(&mut self, on: NaiveDate, result: Result<Vec<TrackerEntry>, String>) {
        if on != self.date {
            return;
        }
        match result {
            Ok(entries) => {
                let values = entries.iter().map(|e| (e.tracker(), e.value())).collect();
                self.stored = Stored::Loaded(values);
            }
            Err(message) => {
                if !matches!(self.stored, Stored::Loaded(_)) {
                    self.stored = Stored::Failed(message);
                }
            }
        }
    }

    /// A refused value shows why after its control, and the Trackers are
    /// listed again in case it was archived elsewhere.
    pub fn value_set(
        &mut self,
        id: TrackerId,
        on: NaiveDate,
        result: Result<Option<TrackedValue>, String>,
        worker: &Worker,
    ) {
        if on != self.date {
            return;
        }
        if let Some(sending) = self.sending.get_mut(&id) {
            sending.count -= 1;
            if sending.count == 0 {
                self.sending.remove(&id);
            }
        }
        match result {
            Ok(value) => {
                if let Stored::Loaded(values) = &mut self.stored {
                    match value {
                        Some(value) => values.insert(id, value),
                        None => values.remove(&id),
                    };
                }
            }
            Err(message) => {
                self.refused = Some((id, message));
                worker.send(Command::ListTrackers);
            }
        }
    }

    /// One line of controls, wrapped when the Trackers do not fit, or
    /// nothing while no Tracker is active.
    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker, today: NaiveDate) {
        if today != self.date {
            self.reload(worker, today);
        }
        if self.trackers.is_empty() {
            return;
        }
        let mut asked = None;
        let (stored, sending) = (&self.stored, &self.sending);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = INNER_GAP;
            for (i, tracker) in self.trackers.iter().enumerate() {
                if i > 0 {
                    ui.add_space(TRACKER_GAP - INNER_GAP);
                }
                let value = shown(stored, sending, tracker.id());
                let typing = self.typing.as_mut().filter(|t| t.id == tracker.id());
                if let Some(ask) = control(ui, tracker, value, typing) {
                    asked = Some(ask);
                }
                if let Some((refused, message)) = &self.refused
                    && *refused == tracker.id()
                {
                    error_note(ui, message);
                }
            }
            if !sending.is_empty() {
                ui.add_space(TRACKER_GAP - INNER_GAP);
                pending_label(ui, "Saving…");
            }
            if let Stored::Failed(message) = stored {
                ui.add_space(TRACKER_GAP - INNER_GAP);
                error_note(ui, &format!("Could not load today's values. {message}"));
            }
        });
        if let Some(ask) = asked {
            self.ask(ask, ui.ctx(), worker, today);
        }
    }

    fn ask(&mut self, ask: Ask, ctx: &Context, worker: &Worker, today: NaiveDate) {
        match ask {
            Ask::Type(id) => {
                let value = shown(&self.stored, &self.sending, id);
                let text = match value {
                    Some(TrackedValue::Number(number)) => number.to_string(),
                    _ => String::new(),
                };
                self.typing = Some(Typing {
                    id,
                    text,
                    error: None,
                });
                ctx.memory_mut(|m| m.request_focus(number_id(id)));
            }
            Ask::CancelTyping => self.typing = None,
            Ask::Commit => {
                let Some(typing) = &mut self.typing else {
                    return;
                };
                let Some(tracker) = self.trackers.iter().find(|t| t.id() == typing.id) else {
                    self.typing = None;
                    return;
                };
                match read_number(tracker, &typing.text, self.date, today) {
                    Err(message) => typing.error = Some(message),
                    Ok(value) => {
                        let id = typing.id;
                        self.typing = None;
                        self.set(id, value, worker, today);
                    }
                }
            }
            Ask::Set(id, value) => self.set(id, value, worker, today),
        }
    }

    /// Sends `value` unless it already shows.
    fn set(
        &mut self,
        id: TrackerId,
        value: Option<TrackedValue>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        if self.refused.as_ref().is_some_and(|(r, _)| *r == id) {
            self.refused = None;
        }
        if shown(&self.stored, &self.sending, id) == value {
            return;
        }
        let sending = self.sending.entry(id).or_insert(Sending {
            count: 0,
            latest: None,
        });
        sending.count += 1;
        sending.latest = value;
        worker.send(Command::SetValue {
            tracker: id,
            on: self.date,
            value,
            today,
        });
    }
}

/// The value that shows: the last one sent, or else the stored one.
fn shown(
    stored: &Stored,
    sending: &HashMap<TrackerId, Sending>,
    id: TrackerId,
) -> Option<TrackedValue> {
    match (sending.get(&id), stored) {
        (Some(sending), _) => sending.latest,
        (None, Stored::Loaded(values)) => values.get(&id).copied(),
        (None, Stored::Loading | Stored::Failed(_)) => None,
    }
}

/// The Tracker's name, its control, and **×** once it has a value.
fn control(
    ui: &mut Ui,
    tracker: &Tracker,
    value: Option<TrackedValue>,
    typing: Option<&mut Typing>,
) -> Option<Ask> {
    let name = tracker.name().as_str();
    let id = tracker.id();
    name_label(ui, name);
    let mut asked = None;
    let mut error = None;
    match tracker.kind() {
        TrackerKind::Number { unit, .. } => {
            let number = match value {
                Some(TrackedValue::Number(number)) => Some(number),
                _ => None,
            };
            match typing {
                Some(typing) => {
                    asked = number_field(ui, id, name, typing);
                    error = typing.error.clone();
                }
                None => {
                    if number_box(ui, name, number) {
                        asked = Some(Ask::Type(id));
                    }
                }
            }
            if !unit.as_str().is_empty() {
                unit_label(ui, unit.as_str());
            }
        }
        TrackerKind::Scale => {
            let point = match value {
                Some(TrackedValue::Scale(point)) => Some(point.get()),
                _ => None,
            };
            if let Some(point) = scale_dots(ui, id, name, point) {
                let point = ScaleValue::new(point.into()).expect("a dot is a point from 1 to 5");
                asked = Some(Ask::Set(id, Some(TrackedValue::Scale(point))));
            }
        }
        TrackerKind::YesNo => {
            let yes = match value {
                Some(TrackedValue::YesNo(yes)) => Some(yes),
                _ => None,
            };
            let options = [(Some(true), "Yes"), (Some(false), "No")];
            let chosen = compact_segmented(ui, &options, yes, Role::RadioButton, |label| {
                format!("{name} {}", label.to_lowercase())
            });
            if let Some(Some(yes)) = chosen {
                asked = Some(Ask::Set(id, Some(TrackedValue::YesNo(yes))));
            }
        }
    }
    // Keeps the next Tracker still when a value comes or goes.
    if value.is_some() {
        let clear = row_button(ui, CLEAR, || format!("Clear {name}")).on_hover_text("Clear");
        if clear.clicked() {
            asked = Some(Ask::Set(id, None));
        }
    } else {
        row_button_space(ui, CLEAR);
    }
    // After the unit and **×**, so they keep their place beside the field.
    if let Some(error) = error {
        error_note(ui, &error);
    }
    asked
}

/// Reads what was typed in a Number Tracker's field: the value to record,
/// or `None` to clear it when the field is empty. The domain decides what a
/// value of this Tracker is.
fn read_number(
    tracker: &Tracker,
    text: &str,
    on: NaiveDate,
    today: NaiveDate,
) -> Result<Option<TrackedValue>, String> {
    let allowed = match tracker.kind() {
        TrackerKind::Number { decimals, .. } => decimals.get(),
        TrackerKind::Scale | TrackerKind::YesNo => 0,
    };
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let number = Decimal::parse(text).map_err(|e| match e {
        DecimalError::Invalid => "Not a number".to_owned(),
        DecimalError::TooManyPlaces => places_error(allowed),
        DecimalError::TooLarge => "Too large".to_owned(),
    })?;
    let entry = tracker
        .entry(on, TrackedValue::Number(number), today)
        .map_err(|e| match e {
            TrackerError::TooManyDecimals { allowed } => places_error(allowed),
            other => other.to_string(),
        })?;
    Ok(Some(entry.value()))
}

fn places_error(allowed: u8) -> String {
    match allowed {
        0 => "A whole number".to_owned(),
        1 => "At most 1 decimal place".to_owned(),
        n => format!("At most {n} decimal places"),
    }
}

fn name_label(ui: &mut Ui, name: &str) {
    let color = ui.visuals().text_color();
    let galley =
        ui.painter()
            .layout_no_wrap(name.to_owned(), FontId::proportional(NAME_SIZE), color);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x, CONTROL_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(pos2(rect.left(), top), galley, color);
}

fn unit_label(ui: &mut Ui, unit: &str) {
    let color = ui.visuals().weak_text_color();
    let galley =
        ui.painter()
            .layout_no_wrap(unit.to_owned(), FontId::proportional(NAME_SIZE), color);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x, CONTROL_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, unit));
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(pos2(rect.left(), top), galley, color);
}

fn error_note(ui: &mut Ui, text: &str) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), FontId::proportional(12.5), ERROR_COLOR);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x, CONTROL_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(pos2(rect.left(), top), galley, ERROR_COLOR);
}

/// A Number Tracker's value in a box drawn like a text field, read as a
/// text field named `name`. A click opens the real field in its place.
/// Returns whether it was clicked.
fn number_box(ui: &mut Ui, name: &str, number: Option<Decimal>) -> bool {
    let text = number.map(|n| n.to_string());
    let (rect, response) =
        ui.allocate_exact_size(vec2(NUMBER_WIDTH, CONTROL_HEIGHT), Sense::click());
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::TextInput, true, name);
        info.current_text_value = Some(text.clone().unwrap_or_default());
        info
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        let painter = ui.painter();
        painter.rect(
            rect,
            visuals.corner_radius,
            ui.visuals().text_edit_bg_color(),
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
        let (shown, color) = match &text {
            Some(text) => (text.as_str(), ui.visuals().strong_text_color()),
            None => ("–", ui.visuals().weak_text_color()),
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            shown,
            FontId::proportional(NAME_SIZE),
            color,
        );
    }
    response.clicked()
}

/// The real field, in the box's place. Enter or a click elsewhere saves
/// it, and Escape puts the value back. Why the text is no value shows
/// after the control.
fn number_field(ui: &mut Ui, id: TrackerId, name: &str, typing: &mut Typing) -> Option<Ask> {
    let response = ui
        .add(
            TextEdit::singleline(&mut typing.text)
                .id(number_id(id))
                .char_limit(16)
                .desired_width(NUMBER_WIDTH)
                .min_size(vec2(NUMBER_WIDTH, CONTROL_HEIGHT))
                .align(Align2::CENTER_CENTER),
        )
        .accessible_name(name);
    if response.changed() {
        typing.error = None;
    }
    if !response.lost_focus() {
        return None;
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        Some(Ask::CancelTyping)
    } else {
        Some(Ask::Commit)
    }
}

/// Five dots, the ones up to the value filled, read as five radio buttons
/// named "<name> 1" to "<name> 5". Hovering a dot previews it. Returns the
/// point clicked.
fn scale_dots(ui: &mut Ui, id: TrackerId, name: &str, point: Option<u8>) -> Option<u8> {
    let step = 2.0 * DOT_RADIUS + DOT_GAP;
    let count = f32::from(ScaleValue::MAX);
    let width = count * step - DOT_GAP;
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    let left = |p: u8| rect.left() + f32::from(p - 1) * step;
    let mut clicked = None;
    let mut hovered = None;
    for p in ScaleValue::MIN..=ScaleValue::MAX {
        let left = left(p);
        // Each dot's target reaches halfway into the gaps around it.
        let target = Rect::from_min_max(
            pos2(left - DOT_GAP / 2.0, rect.top()),
            pos2(left + 2.0 * DOT_RADIUS + DOT_GAP / 2.0, rect.bottom()),
        );
        let response = ui.interact(target, Id::unique(("scale dot", id, p)), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                point == Some(p),
                format!("{name} {p}"),
            )
        });
        if response.hovered() || response.has_focus() {
            hovered = Some(p);
        }
        if response.clicked() {
            clicked = Some(p);
        }
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let weak = ui.visuals().weak_text_color();
        for p in ScaleValue::MIN..=ScaleValue::MAX {
            let on = point.is_some_and(|v| p <= v);
            let preview = hovered.is_some_and(|h| p <= h);
            let center = pos2(left(p) + DOT_RADIUS, rect.center().y);
            if on {
                painter.circle_filled(center, DOT_RADIUS, VALUE_COLOR);
            } else if preview {
                painter.circle_filled(center, DOT_RADIUS, VALUE_COLOR.gamma_multiply(0.45));
            } else {
                painter.circle_stroke(center, DOT_RADIUS - 0.6, Stroke::new(1.2, weak));
            }
        }
    }
    clicked
}

fn number_id(id: TrackerId) -> Id {
    Id::unique(("tracker number", id))
}

#[cfg(test)]
mod tests {
    use domain::{Decimals, TrackerName, Unit};

    use super::*;

    fn sleep(places: u32) -> Tracker {
        let kind = TrackerKind::Number {
            unit: Unit::parse("h").unwrap(),
            decimals: Decimals::new(places).unwrap(),
        };
        let name = TrackerName::parse("Sleep").unwrap();
        Tracker::restore(TrackerId::new(), name, kind, Some(0), 1)
    }

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, 11).unwrap()
    }

    fn read(tracker: &Tracker, text: &str) -> Result<Option<String>, String> {
        read_number(tracker, text, day(), day()).map(|value| {
            value.map(|v| match v {
                TrackedValue::Number(n) => n.to_string(),
                other => panic!("a Number Tracker read {other:?}"),
            })
        })
    }

    #[test]
    fn a_number_with_more_places_than_the_tracker_allows_is_refused() {
        let tracker = sleep(1);
        assert_eq!(read(&tracker, " 7.5 "), Ok(Some("7.5".to_owned())));
        assert_eq!(
            read(&tracker, "7.55"),
            Err("At most 1 decimal place".to_owned())
        );
        assert_eq!(
            read(&tracker, "7.555"),
            Err("At most 1 decimal place".to_owned())
        );
        assert_eq!(read(&sleep(0), "7.5"), Err("A whole number".to_owned()));
        assert_eq!(read(&sleep(2), "7.25"), Ok(Some("7.25".to_owned())));
    }

    #[test]
    fn an_empty_field_clears_and_text_is_not_a_number() {
        let tracker = sleep(1);
        assert_eq!(read(&tracker, "  "), Ok(None));
        assert_eq!(read(&tracker, "seven"), Err("Not a number".to_owned()));
    }

    #[test]
    fn the_last_value_sent_shows_until_it_is_answered() {
        let id = TrackerId::new();
        let point = |p| TrackedValue::Scale(ScaleValue::new(p).unwrap());
        let stored = Stored::Loaded(HashMap::from([(id, point(2))]));
        let mut sending = HashMap::new();
        assert_eq!(shown(&stored, &sending, id), Some(point(2)));
        sending.insert(
            id,
            Sending {
                count: 2,
                latest: None,
            },
        );
        assert_eq!(shown(&stored, &sending, id), None, "a clear on its way");
    }
}
