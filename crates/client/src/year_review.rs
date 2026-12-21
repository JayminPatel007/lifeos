//! The Year view of the Cycles tab: one year's annual review, its three
//! reflection fields and **Complete**, beside the year's roll-up.

use chrono::NaiveDate;
use domain::{
    AnnualReflection, AnnualReview, DuoCycle, NotableKind, ReflectionText, Title, TrackerLineup,
    TrackerYear, Year,
};
use egui::accesskit::Role;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2,
    vec2,
};

use crate::aspiration_dashboard::ACTIVE_COLOR;
use crate::cycles_zone::{COLUMN_GAP, Notice, RIGHT_WIDTH};
use crate::notables::{MARKER_COLOR, paint_spark};
use crate::tracker_rollup::{month_bars_ui, month_initials, summary_row};
use crate::versioned::{Draft, Edit, Effect, Why};
use crate::widgets::{ERROR_COLOR, PillStyle, fitted_label, pending_label, pill, row_button};
use crate::worker::{Command, SaveError, Worker};

const FIELD_ROWS: usize = 3;
const FIELD_GAP: f32 = 14.0;
const TILE_GAP: f32 = 10.0;
const TILE_VALUE_SIZE: f32 = 22.0;
const SECTION_GAP: f32 = 12.0;
/// Sets each DuoCycle's dates apart from the priorities above them.
const CYCLE_GAP: f32 = 6.0;
const ITEM_HEIGHT: f32 = 20.0;
const ITEM_SIZE: f32 = 13.5;
const NOTE_SIZE: f32 = 12.5;
/// The space between an item's text and the weak text at its right end.
const ITEM_GAP: f32 = 8.0;
/// Where a DuoCycle's achieved priority starts, past its check.
const CHECK_WIDTH: f32 = 18.0;
/// The space between one Tracker's bars and the next Tracker's summary.
const TRACKER_GAP: f32 = 6.0;

/// The year's roll-up as the server sends it: the Completed Goals come by
/// title and target date only, and the Trackers by id, with the lineup
/// listed after it, which holds each of them.
pub struct YearRollupView {
    pub actions_completed: u32,
    pub goals_completed: Vec<CompletedGoal>,
    /// By start, each with how many of its priorities are achieved.
    pub duo_cycles: Vec<(DuoCycle, u8)>,
    pub weekly_reviews_completed: u32,
    pub weeks: u32,
    /// In `NotableKind::ALL` order.
    pub notables_by_kind: [(NotableKind, u32); 5],
    pub trackers: Vec<TrackerYear>,
    pub lineup: TrackerLineup,
}

pub struct CompletedGoal {
    pub title: Title,
    pub target: NaiveDate,
}

/// The three prompts of the review, top to bottom.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prompt {
    Highlights,
    Lessons,
    NextFocus,
}

impl Prompt {
    const ALL: [Prompt; 3] = [Prompt::Highlights, Prompt::Lessons, Prompt::NextFocus];

    fn label(self) -> &'static str {
        match self {
            Prompt::Highlights => "Highlights",
            Prompt::Lessons => "Lessons",
            Prompt::NextFocus => "Next year's focus",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Prompt::Highlights => "What went well this year?",
            Prompt::Lessons => "What did this year teach you?",
            Prompt::NextFocus => "What matters most next year?",
        }
    }

    fn text(self, reflection: &AnnualReflection) -> &ReflectionText {
        match self {
            Prompt::Highlights => &reflection.highlights,
            Prompt::Lessons => &reflection.lessons,
            Prompt::NextFocus => &reflection.next_focus,
        }
    }

    fn text_mut(self, reflection: &mut AnnualReflection) -> &mut ReflectionText {
        match self {
            Prompt::Highlights => &mut reflection.highlights,
            Prompt::Lessons => &mut reflection.lessons,
            Prompt::NextFocus => &mut reflection.next_focus,
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn field_id(self) -> Id {
        Id::unique(("annual review field", self.index()))
    }
}

/// One year's review as the server last stored it, with the user's changes
/// on their way there.
pub struct YearReview {
    /// The year on screen. It opens on the year that holds today.
    year: Year,
    review: Draft<AnnualReview, YearEdit>,
    /// The roll-up of `year`, read with its review.
    rollup: Option<YearRollupView>,
    /// Each field while the user writes in it, by `Prompt::index`. `None`
    /// shows the review's text.
    typing: [Option<Typed>; 3],
    notice: Option<Notice>,
}

struct Typed {
    text: String,
    /// The text the field opened with.
    from: String,
}

/// One change to the year's review.
#[derive(Clone)]
enum YearEdit {
    /// `from` is the text the field opened with, so a save never writes
    /// over text someone else saved meanwhile.
    Write {
        prompt: Prompt,
        from: String,
        to: String,
    },
    Complete,
    Reopen,
}

enum YearRefusal {
    Completed,
    Changed(Prompt),
    TooLong(Prompt),
}

impl Edit<AnnualReview> for YearEdit {
    type Refusal = YearRefusal;

    fn apply(&self, review: &mut AnnualReview) -> Result<(), YearRefusal> {
        let mut reflection = review.reflection().clone();
        let completed = match self {
            YearEdit::Write { prompt, from, to } => {
                let now = prompt.text(&reflection).as_str();
                if now != from.trim() && now != to.trim() {
                    return Err(YearRefusal::Changed(*prompt));
                }
                *prompt.text_mut(&mut reflection) =
                    ReflectionText::parse(to).map_err(|_| YearRefusal::TooLong(*prompt))?;
                review.completed()
            }
            YearEdit::Complete => true,
            YearEdit::Reopen => false,
        };
        review
            .replace(reflection, completed)
            .map_err(|_| YearRefusal::Completed)
    }
}

/// What the user asked of the view this frame.
enum Event {
    Edit(YearEdit),
    /// The field lost focus.
    Commit(Prompt),
    Remembrance,
}

impl YearReview {
    pub fn new(today: NaiveDate) -> Self {
        YearReview {
            year: Year::of(today),
            review: Draft::loading(),
            rollup: None,
            typing: Default::default(),
            notice: None,
        }
    }

    pub fn year(&self) -> Year {
        self.year
    }

    pub fn is_saving(&self) -> bool {
        self.review.is_saving()
    }

    /// Asks for the year's review and roll-up. What shows stays until the
    /// answer arrives.
    pub fn load(&self, worker: &Worker) {
        worker.send(Command::GetAnnualReview(self.year));
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if self.review.load_error().is_some() {
            self.load(worker);
        }
    }

    /// Saves the fields being written, then shows `year`.
    pub fn go_to(&mut self, year: Year, worker: &Worker) {
        self.leave(worker);
        self.year = year;
        self.review = Draft::loading();
        self.rollup = None;
        self.notice = None;
        self.load(worker);
    }

    /// Saves the fields being written, since a field never sees itself
    /// lose focus once another view or tab shows.
    pub fn leave(&mut self, worker: &Worker) {
        for prompt in Prompt::ALL {
            self.commit(prompt, worker);
        }
    }

    /// A reply for a year no longer on screen is dropped.
    pub fn loaded(
        &mut self,
        year: Year,
        result: Result<(AnnualReview, Box<YearRollupView>), String>,
        worker: &Worker,
    ) {
        if year != self.year {
            return;
        }
        let result = result.map(|(review, rollup)| {
            self.rollup = Some(*rollup);
            review
        });
        let effects = self.review.read(result);
        self.run(effects, worker);
    }

    pub fn saved(&mut self, year: Year, result: Result<AnnualReview, SaveError>, worker: &Worker) {
        if year != self.year {
            return;
        }
        let effects = self.review.saved(result);
        self.run(effects, worker);
    }

    /// The fields and **Complete** on the left, the roll-up on the right.
    /// Returns the year to show in Remembrance once the user asks for it.
    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker) -> Option<Year> {
        let mut events = Vec::new();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let left_width = ui.available_width() - RIGHT_WIDTH - COLUMN_GAP;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                ui.allocate_ui_with_layout(
                    vec2(left_width, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(left_width);
                        self.fields(ui, &mut events);
                    },
                );
                ui.allocate_ui_with_layout(
                    vec2(RIGHT_WIDTH, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(RIGHT_WIDTH);
                        self.rollup_card(ui, &mut events);
                    },
                );
            });
        });
        let mut remembrance = None;
        for event in events {
            match event {
                Event::Edit(edit) => {
                    // Text being written is saved before the review
                    // completes or reopens.
                    self.leave(worker);
                    self.notice = None;
                    let effects = self.review.edit(edit);
                    self.run(effects, worker);
                }
                Event::Commit(prompt) => self.commit(prompt, worker),
                Event::Remembrance => remembrance = Some(self.year),
            }
        }
        remembrance
    }

    /// Saves the field of `prompt`, if open, as one edit.
    fn commit(&mut self, prompt: Prompt, worker: &Worker) {
        if let Some(Typed { text, from }) = self.typing[prompt.index()].take() {
            let effects = self.review.edit(YearEdit::Write {
                prompt,
                from,
                to: text,
            });
            self.run(effects, worker);
        }
    }

    fn run(&mut self, effects: Vec<Effect<AnnualReview, YearEdit>>, worker: &Worker) {
        for effect in effects {
            match effect {
                Effect::Save {
                    next,
                    expected_version,
                } => worker.send(Command::SaveAnnualReview {
                    review: next,
                    expected_version,
                }),
                Effect::Read => self.load(worker),
                Effect::Dropped(edit, why) => {
                    self.notice = Some(match why {
                        Why::Refused(YearRefusal::Completed) => Notice::warn(
                            "This review was completed elsewhere, so the change was not saved.",
                        ),
                        Why::Refused(YearRefusal::Changed(prompt)) => Notice::warn(&format!(
                            "Someone else changed {}. Yours is back in the field; leave it \
                             to save it.",
                            prompt.label()
                        )),
                        Why::Refused(YearRefusal::TooLong(prompt)) => Notice::error(format!(
                            "{} is longer than {} characters.",
                            prompt.label(),
                            ReflectionText::MAX_CHARS
                        )),
                        Why::Stale => Notice::warn(
                            "Someone else changed this review, so the change was not saved.",
                        ),
                        Why::Failed(message) => Notice::error(message),
                    });
                    // Text the user wrote goes back into its field, so it
                    // is not lost.
                    if let YearEdit::Write { prompt, to, .. } = edit
                        && self.typing[prompt.index()].is_none()
                    {
                        let from = self
                            .review
                            .shown()
                            .map(|r| prompt.text(r.reflection()).as_str().to_owned());
                        self.typing[prompt.index()] = Some(Typed {
                            text: to,
                            from: from.unwrap_or_default(),
                        });
                    }
                }
            }
        }
    }

    /// The three fields while the review is open, and their text read-only
    /// once it is complete, then **Complete** or **Reopen**.
    fn fields(&mut self, ui: &mut Ui, events: &mut Vec<Event>) {
        let Some(review) = self.review.shown() else {
            match self.review.load_error() {
                Some(message) => {
                    ui.label(
                        RichText::new(format!("Could not load this year. {message}"))
                            .color(ERROR_COLOR),
                    );
                }
                None => pending_label(ui, "Loading…"),
            }
            return;
        };
        let locked = review.completed();
        ui.spacing_mut().item_spacing.y = 4.0;
        for prompt in Prompt::ALL {
            ui.label(RichText::new(prompt.label()).strong());
            let stored = prompt.text(review.reflection()).as_str();
            if locked {
                read_only(ui, stored);
            } else {
                let typing = &mut self.typing[prompt.index()];
                let mut scratch = String::new();
                let text = match typing {
                    Some(typed) => &mut typed.text,
                    None => {
                        stored.clone_into(&mut scratch);
                        &mut scratch
                    }
                };
                let response = ui
                    .add(
                        TextEdit::multiline(text)
                            .id(prompt.field_id())
                            .hint_text(prompt.hint())
                            .char_limit(ReflectionText::MAX_CHARS)
                            .desired_rows(FIELD_ROWS)
                            .desired_width(f32::INFINITY),
                    )
                    .accessible_name(prompt.label());
                if response.changed() && typing.is_none() {
                    *typing = Some(Typed {
                        text: scratch,
                        from: stored.to_owned(),
                    });
                }
                if response.lost_focus() {
                    events.push(Event::Commit(prompt));
                }
            }
            ui.add_space(FIELD_GAP - 4.0);
        }
        ui.horizontal(|ui| {
            if locked {
                pill(ui, "Complete", ACTIVE_COLOR, PillStyle::Filled);
                if row_button(ui, "Reopen", || "Reopen".to_owned()).clicked() {
                    events.push(Event::Edit(YearEdit::Reopen));
                }
            } else if ui.button("Complete").clicked() {
                events.push(Event::Edit(YearEdit::Complete));
            }
            if self.review.is_saving() {
                pending_label(ui, "Saving…");
            }
        });
        if let Some(notice) = &self.notice {
            notice.ui(ui);
        }
    }

    /// The roll-up in a card: the year's two counts side by side, then the
    /// Completed Goals, the DuoCycles with their achieved priorities, the
    /// Notables by kind, each kind a link to Remembrance, and the Trackers,
    /// each with its summary over its twelve months' bars.
    fn rollup_card(&self, ui: &mut Ui, events: &mut Vec<Event>) {
        Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let Some(rollup) = &self.rollup else {
                    pending_label(ui, "Loading…");
                    return;
                };
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = (ui.available_width() - TILE_GAP) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = TILE_GAP;
                    let actions = rollup.actions_completed.to_string();
                    tile(ui, width, &actions, None, "Actions completed");
                    let weeks = format!(" of {}", rollup.weeks);
                    let reviews = rollup.weekly_reviews_completed.to_string();
                    tile(ui, width, &reviews, Some(&weeks), "Weekly reviews done");
                });

                heading(ui, "Goals completed", rollup.goals_completed.len(), false);
                for goal in &rollup.goals_completed {
                    let target = goal.target.format("%-d %b").to_string();
                    let name = format!("{}, target {target}", goal.title.as_str());
                    item(ui, 0.0, goal.title.as_str(), Some(&target), name);
                }

                heading(ui, "DuoCycles", rollup.duo_cycles.len(), false);
                for (i, (cycle, achieved)) in rollup.duo_cycles.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(CYCLE_GAP);
                    }
                    duo_cycle(ui, cycle, *achieved);
                }

                let total = rollup.notables_by_kind.iter().map(|(_, n)| *n as usize);
                heading(ui, "Notables", total.sum(), true);
                for (kind, count) in rollup.notables_by_kind {
                    if count > 0 && notable_link(ui, kind, count) {
                        events.push(Event::Remembrance);
                    }
                }

                if !rollup.trackers.is_empty() {
                    trackers(ui, rollup);
                }
            });
    }
}

/// Each Tracker's year summary over its months' bars, with the months'
/// initials once under the last.
fn trackers(ui: &mut Ui, rollup: &YearRollupView) {
    heading(ui, "Trackers", rollup.trackers.len(), false);
    let shown = rollup
        .trackers
        .iter()
        .filter_map(|year| Some((rollup.lineup.get(year.summary.tracker)?, year)));
    for (i, (tracker, year)) in shown.enumerate() {
        if i > 0 {
            ui.add_space(TRACKER_GAP);
        }
        summary_row(ui, tracker, &year.summary, ITEM_HEIGHT);
        ui.add_space(2.0);
        month_bars_ui(ui, tracker, &year.months);
    }
    ui.add_space(3.0);
    month_initials(ui);
}

/// A field's text once the review is complete, in a quiet frame like the
/// week's notes.
fn read_only(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if text.is_empty() {
                ui.label(RichText::new("Nothing written.").weak().italics());
            } else {
                ui.label(text);
            }
        });
}

/// A count in large type with its caption under it, `suffix` in weak text
/// after the count. Read as "<caption>: <count><suffix>".
fn tile(ui: &mut Ui, width: f32, value: &str, suffix: Option<&str>, caption: &str) {
    let visuals = ui.visuals();
    let mut job = LayoutJob::default();
    job.append(
        value,
        0.0,
        TextFormat::simple(
            FontId::proportional(TILE_VALUE_SIZE),
            visuals.strong_text_color(),
        ),
    );
    if let Some(suffix) = suffix {
        job.append(
            suffix,
            0.0,
            TextFormat::simple(FontId::proportional(ITEM_SIZE), visuals.weak_text_color()),
        );
    }
    let value_galley = ui.painter().layout_job(job);
    let caption_galley = ui.painter().layout_no_wrap(
        caption.to_owned(),
        FontId::proportional(NOTE_SIZE),
        visuals.weak_text_color(),
    );
    let height = value_galley.size().y + caption_galley.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let name = format!("{caption}: {value}{}", suffix.unwrap_or_default());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    let caption_top = rect.top() + value_galley.size().y;
    let painter = ui.painter();
    painter.galley(rect.left_top(), value_galley, Color32::PLACEHOLDER);
    painter.galley(
        pos2(rect.left(), caption_top),
        caption_galley,
        Color32::PLACEHOLDER,
    );
}

/// A section's name with its count in weak text after it, like
/// Remembrance's headings, after a Notable spark when `spark`.
fn heading(ui: &mut Ui, text: &str, count: usize, spark: bool) {
    ui.add_space(SECTION_GAP);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if spark {
            let size = ui.spacing().interact_size.y * 0.6;
            let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            paint_spark(ui, rect.center(), size * 0.5, MARKER_COLOR);
        }
        fitted_label(ui, RichText::new(text).strong(), Role::Heading);
        fitted_label(ui, RichText::new(count.to_string()).weak(), Role::Label);
    });
    ui.add_space(2.0);
}

/// One line of a section: `text` cut short with "…" to leave room for
/// `note` at the right end in weak text. Read as `name`, which hovering a
/// cut line shows.
fn item(ui: &mut Ui, indent: f32, text: &str, note: Option<&str>, name: String) -> Rect {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ITEM_HEIGHT), Sense::hover());
    let weak = ui.visuals().weak_text_color();
    let note_galley = note.map(|note| {
        ui.painter()
            .layout_no_wrap(note.to_owned(), FontId::proportional(NOTE_SIZE), weak)
    });
    let note_width = note_galley.as_ref().map_or(0.0, |g| g.size().x + ITEM_GAP);
    let galley = WidgetText::from(RichText::new(text).size(ITEM_SIZE)).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        rect.width() - indent - note_width,
        TextStyle::Body,
    );
    let elided = galley.elided;
    let painter = ui.painter();
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(
        pos2(rect.left() + indent, top),
        galley,
        ui.visuals().text_color(),
    );
    if let Some(note) = note_galley {
        let top = rect.center().y - note.size().y / 2.0;
        painter.galley(
            pos2(rect.right() - note.size().x, top),
            note,
            Color32::PLACEHOLDER,
        );
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    if elided {
        response.on_hover_text(name);
    }
    rect
}

/// A DuoCycle's dates with how many priorities it achieved, then each
/// achieved priority after a check.
fn duo_cycle(ui: &mut Ui, cycle: &DuoCycle, achieved: u8) {
    let weeks = cycle.weeks();
    let first = cycle.start().monday();
    let last = weeks[weeks.len() - 1].days()[6];
    let dates = format!("{} – {}", first.format("%-d %b"), last.format("%-d %b"));
    let count = format!("{achieved} of {} achieved", cycle.priorities().len());
    let name = format!("DuoCycle {dates}: {count}");
    item(ui, 0.0, &dates, Some(&count), name);
    for priority in cycle.priorities().iter().filter(|p| p.achieved) {
        let title = priority.title.as_str();
        let rect = item(ui, CHECK_WIDTH, title, None, format!("Achieved: {title}"));
        paint_check(ui, pos2(rect.left() + 7.0, rect.center().y));
    }
}

/// A small check mark centered on `center`, in the color of a complete
/// review.
fn paint_check(ui: &Ui, center: egui::Pos2) {
    let stroke = Stroke::new(1.6, ACTIVE_COLOR);
    let points = [
        center + vec2(-4.0, 0.0),
        center + vec2(-1.2, 3.0),
        center + vec2(4.5, -3.5),
    ];
    ui.painter().line_segment([points[0], points[1]], stroke);
    ui.painter().line_segment([points[1], points[2]], stroke);
}

/// "Actions … 1 ›", a row that opens Remembrance at the year. Named
/// "Notable Actions: 1". Returns whether it was clicked.
fn notable_link(ui: &mut Ui, kind: NotableKind, count: u32) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ITEM_HEIGHT + 2.0),
        Sense::click(),
    );
    let kind_name = kind_name(kind);
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Link, true, format!("Notable {kind_name}: {count}"))
    });
    let visuals = ui.visuals();
    let hovered = response.hovered() || response.has_focus();
    let painter = ui.painter();
    if hovered {
        let fill = ui.style().interact(&response).weak_bg_fill;
        painter.rect_filled(rect.expand2(vec2(4.0, 0.0)), 4.0, fill);
    }
    let text_color = if hovered {
        visuals.strong_text_color()
    } else {
        visuals.text_color()
    };
    painter.text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        kind_name,
        FontId::proportional(ITEM_SIZE),
        text_color,
    );
    painter.text(
        rect.right_center(),
        egui::Align2::RIGHT_CENTER,
        format!("{count}  ›"),
        FontId::proportional(ITEM_SIZE),
        visuals.weak_text_color(),
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn kind_name(kind: NotableKind) -> &'static str {
    match kind {
        NotableKind::Action => "Actions",
        NotableKind::Goal => "Goals",
        NotableKind::Project => "Projects",
        NotableKind::NeuroBit => "NeuroBits",
        NotableKind::Person => "People",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review() -> AnnualReview {
        AnnualReview::empty(Year::new(2027).unwrap()).unwrap()
    }

    fn write(prompt: Prompt, from: &str, to: &str) -> YearEdit {
        YearEdit::Write {
            prompt,
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn a_write_fills_its_own_field_and_counts_as_a_change() {
        let mut review = review();
        write(Prompt::Lessons, "", "  Rest is training.  ")
            .apply(&mut review)
            .ok()
            .unwrap();
        assert_eq!(review.reflection().lessons.as_str(), "Rest is training.");
        assert_eq!(review.reflection().highlights.as_str(), "");
        assert_eq!(review.version(), 1);
    }

    #[test]
    fn a_write_over_text_someone_else_changed_is_refused() {
        let mut review = review();
        write(Prompt::Highlights, "", "Mine")
            .apply(&mut review)
            .ok()
            .unwrap();
        let stale = write(Prompt::Highlights, "", "Theirs");
        assert!(matches!(
            stale.apply(&mut review),
            Err(YearRefusal::Changed(Prompt::Highlights))
        ));
    }

    #[test]
    fn a_complete_review_refuses_a_write_until_it_is_reopened() {
        let mut review = review();
        YearEdit::Complete.apply(&mut review).ok().unwrap();
        assert!(review.completed());
        let edit = write(Prompt::NextFocus, "", "Speed");
        assert!(matches!(
            edit.apply(&mut review),
            Err(YearRefusal::Completed)
        ));
        YearEdit::Reopen.apply(&mut review).ok().unwrap();
        edit.apply(&mut review).ok().unwrap();
        assert_eq!(review.reflection().next_focus.as_str(), "Speed");
    }
}
