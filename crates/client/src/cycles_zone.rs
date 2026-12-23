//! The Cycles tab: one week's review, with the roll-up of its days, the
//! five review steps and the notes, beside the current DuoCycle and its
//! priorities. Its Year view holds the annual review, and its Trackers view
//! the Trackers.

use chrono::{Datelike, Days, NaiveDate};
use domain::{
    AnnualReview, DayRollup, DuoCycle, DuoCycleError, DuoCycleId, DuoPriority, Goal, GoalId,
    GoalStatus, ReviewStep, Title, TrackedValue, Tracker, TrackerEntry, TrackerId, TrackerLineup,
    WeekRollup, WeekStart, WeeklyReview, WeeklyReviewError, Year,
};
use egui::accesskit::Role;
use egui::text::LayoutJob;
use egui::{
    Align, Align2, Button, Checkbox, Color32, ComboBox, CornerRadius, FontId, Frame, Id, Layout,
    Margin, Rect, RichText, ScrollArea, Sense, TextEdit, TextFormat, TextWrapMode, Ui, UiBuilder,
    WidgetInfo, WidgetText, vec2,
};

use crate::aspiration_dashboard::ACTIVE_COLOR;
use crate::daily_entry::{CHIP_GAP, DAY_CHIP, done_name, success_chip};
use crate::tracker_rollup::{ValueColumns, paint_values, summary_row};
use crate::trackers::TrackersView;
use crate::versioned::{Draft, Edit, Effect, Why};
use crate::widgets::{ERROR_COLOR, PillStyle, pending_label, pill, row_button, segmented};
use crate::worker::{Command, SaveError, Worker};
use crate::year_review::{YearReview, YearRollupView};

/// The DuoCycle panel and the review steps, and the year's roll-up.
pub const RIGHT_WIDTH: f32 = 260.0;
pub const COLUMN_GAP: f32 = 20.0;
const DAY_ROW_HEIGHT: f32 = 40.0;
/// The date at the start of a day's row.
const DATE_WIDTH: f32 = 40.0;
const DATE_GAP: f32 = 10.0;
/// The space between a day's chips and its reflection.
const LINE_GAP: f32 = 1.0;
const REFLECTION_SIZE: f32 = 12.5;
/// The space before the completed count at the end of a day's row.
const COUNT_GAP: f32 = 10.0;
/// The most of a day's second line the values take in a week with a
/// reflection.
const VALUES_SHARE: f32 = 0.6;
/// The space between the days and the Trackers card.
const CARD_GAP: f32 = 10.0;
/// A Tracker's row in the Trackers card.
const SUMMARY_HEIGHT: f32 = 18.0;
/// Keeps the arrows still while the week's name changes length.
const WEEK_NAME_WIDTH: f32 = 196.0;
const YEAR_NAME_WIDTH: f32 = 64.0;
/// The space between the tab's title and the Week and Year switcher.
const TITLE_GAP: f32 = 16.0;
const START_FIELD_WIDTH: f32 = 96.0;
/// Fits "Starts" and "Goal" in the New DuoCycle form.
const FORM_LABEL_WIDTH: f32 = 40.0;
const NO_GOAL: &str = "No Goal";
const NOTES_HINT: &str = "What did this week teach you?";

/// A week's roll-up, with the lineup listed after it, which holds each
/// Tracker it names.
pub struct WeekRollupView {
    pub rollup: WeekRollup,
    pub lineup: TrackerLineup,
}

/// The week's review and the current DuoCycle, each as the server last
/// stored it with the user's changes on their way there.
pub struct CyclesZone {
    view: View,
    /// The Year view's review and roll-up.
    year: YearReview,
    trackers: TrackersView,
    /// The week on screen. It opens on the week that holds today.
    week: WeekStart,
    review: Draft<WeeklyReview, ReviewEdit>,
    /// The roll-up of `week`, read with its review.
    rollup: Option<WeekRollupView>,
    /// The notes while the user writes them. `None` shows the review's.
    notes: Option<NotesField>,
    review_notice: Option<Notice>,
    duo: Duo,
    form: Option<DuoForm>,
    duo_notice: Option<Notice>,
    /// Every Goal, to name a priority's Goal and to pick one.
    goals: Vec<Goal>,
}

/// The period the tab reviews, or the Trackers. It opens on the week.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Week,
    Year,
    Trackers,
}

struct NotesField {
    text: String,
    /// The notes the field opened with.
    from: String,
}

/// One change to the week's review.
#[derive(Clone)]
enum ReviewEdit {
    Check(ReviewStep, bool),
    /// `from` is the notes the field opened with, so a save never writes
    /// over notes someone else saved meanwhile.
    Notes {
        from: String,
        to: String,
    },
    Complete,
    Reopen,
}

enum ReviewRefusal {
    Completed,
    NotesChanged,
}

impl Edit<WeeklyReview> for ReviewEdit {
    type Refusal = ReviewRefusal;

    fn apply(&self, review: &mut WeeklyReview) -> Result<(), ReviewRefusal> {
        let completed = |_: WeeklyReviewError| ReviewRefusal::Completed;
        match self {
            ReviewEdit::Check(step, true) => review.check(*step).map_err(completed),
            ReviewEdit::Check(step, false) => review.uncheck(*step).map_err(completed),
            ReviewEdit::Notes { from, to } => {
                let now = review.notes();
                if now != from.trim() && now != to.trim() {
                    return Err(ReviewRefusal::NotesChanged);
                }
                review.write_notes(to).map_err(completed)
            }
            ReviewEdit::Complete => {
                review.complete();
                Ok(())
            }
            ReviewEdit::Reopen => {
                review.reopen();
                Ok(())
            }
        }
    }
}

/// One change to the current DuoCycle.
#[derive(Clone)]
enum DuoEdit {
    Achieved(usize, bool),
    /// New priorities, which the DuoCycle takes until its second week.
    Priorities(Vec<DuoPriority>, NaiveDate),
}

impl Edit<DuoCycle> for DuoEdit {
    type Refusal = DuoCycleError;

    fn apply(&self, cycle: &mut DuoCycle) -> Result<(), DuoCycleError> {
        match self {
            DuoEdit::Achieved(index, achieved) => cycle.mark_achieved(*index, *achieved),
            DuoEdit::Priorities(priorities, today) => {
                cycle.set_priorities(priorities.clone(), *today)
            }
        }
    }
}

enum Duo {
    Loading,
    Failed(String),
    /// No DuoCycle holds today. `saved` is one made here that does not
    /// hold today either, such as one that starts next week.
    None {
        saved: Option<DuoCycle>,
    },
    Current {
        /// Which of its eight weeks today is in.
        week: u8,
        draft: Draft<DuoCycle, DuoEdit>,
    },
}

/// The form that makes a DuoCycle, or edits the priorities of the current
/// one in its first week.
struct DuoForm {
    purpose: FormPurpose,
    start: String,
    rows: Vec<PriorityRow>,
    error: Option<String>,
    /// A create is in flight.
    creating: bool,
}

enum FormPurpose {
    /// The id goes with every try, so a retried create lands once.
    Create(DuoCycleId),
    Edit,
}

#[derive(Default)]
struct PriorityRow {
    title: String,
    goal: Option<GoalId>,
    achieved: bool,
}

pub struct Notice {
    text: String,
    error: bool,
}

impl Notice {
    pub fn warn(text: &str) -> Self {
        Notice {
            text: text.to_owned(),
            error: false,
        }
    }

    /// A refusal shown in the server's own words.
    pub fn error(text: String) -> Self {
        Notice { text, error: true }
    }

    pub fn ui(&self, ui: &mut Ui) {
        let color = if self.error {
            ERROR_COLOR
        } else {
            ui.visuals().warn_fg_color
        };
        ui.label(RichText::new(&self.text).color(color));
    }
}

/// What the user asked of the tab this frame.
enum Event {
    View(View),
    GoTo(WeekStart),
    GoToYear(Year),
    Review(ReviewEdit),
    /// The notes field lost focus.
    CommitNotes,
    Achieved(usize, bool),
    OpenNewForm,
    OpenEditForm,
    AddRow,
    Submit,
    CancelForm,
}

impl CyclesZone {
    /// Asks the server for the week of `today`, the current DuoCycle, the
    /// Goals, and the review of `today`'s year right away, so the tab and
    /// its Year view are ready the first time they open.
    pub fn new(worker: &Worker, today: NaiveDate) -> Self {
        let zone = CyclesZone {
            view: View::Week,
            year: YearReview::new(today),
            trackers: TrackersView::new(),
            week: WeekStart::of(today),
            review: Draft::loading(),
            rollup: None,
            notes: None,
            review_notice: None,
            duo: Duo::Loading,
            form: None,
            duo_notice: None,
            goals: Vec::new(),
        };
        zone.reload(worker, today);
        zone.year.load(worker);
        zone
    }

    /// Asks again for everything the view on screen shows, since the
    /// roll-ups and their counts follow changes made in the other zones.
    /// What shows stays until the answers arrive.
    pub fn reload(&self, worker: &Worker, today: NaiveDate) {
        match self.view {
            View::Week => {
                worker.send(Command::GetWeeklyReview(self.week));
                worker.send(Command::CurrentDuoCycle { today });
                worker.send(Command::ListGoals);
            }
            View::Year => self.year.load(worker),
            View::Trackers => self.trackers.load(worker),
        }
    }

    /// Saves the text being written, since a field never sees itself lose
    /// focus once another tab shows.
    pub fn leave(&mut self, worker: &Worker) {
        self.commit_notes(worker);
        self.year.leave(worker);
        self.trackers.leave();
    }

    pub fn reload_if_failed(&self, worker: &Worker, today: NaiveDate) {
        self.year.reload_if_failed(worker);
        self.trackers.reload_if_failed(worker);
        if self.review.load_error().is_some() {
            worker.send(Command::GetWeeklyReview(self.week));
        }
        if let Duo::Failed(_) = self.duo {
            worker.send(Command::CurrentDuoCycle { today });
        }
    }

    /// A reply for a week no longer on screen is dropped.
    pub fn review_loaded(
        &mut self,
        week: WeekStart,
        result: Result<(WeeklyReview, Box<WeekRollupView>), String>,
        worker: &Worker,
    ) {
        if week != self.week {
            return;
        }
        let result = result.map(|(review, rollup)| {
            self.rollup = Some(*rollup);
            review
        });
        let effects = self.review.read(result);
        self.run_review(effects, worker);
    }

    pub fn review_saved(
        &mut self,
        week: WeekStart,
        result: Result<WeeklyReview, SaveError>,
        worker: &Worker,
    ) {
        if week != self.week {
            return;
        }
        let effects = self.review.saved(result);
        self.run_review(effects, worker);
    }

    pub fn year_loaded(
        &mut self,
        year: Year,
        result: Result<(AnnualReview, Box<YearRollupView>), String>,
        worker: &Worker,
    ) {
        self.year.loaded(year, result, worker);
    }

    pub fn year_saved(
        &mut self,
        year: Year,
        result: Result<AnnualReview, SaveError>,
        worker: &Worker,
    ) {
        self.year.saved(year, result, worker);
    }

    pub fn duo_loaded(
        &mut self,
        result: Result<Option<(DuoCycle, u8)>, String>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        let effects = match (result, &mut self.duo) {
            (Ok(Some((cycle, week))), Duo::Current { week: shown, draft })
                if draft.shown().map(DuoCycle::id) == Some(cycle.id()) =>
            {
                *shown = week;
                draft.read(Ok(cycle))
            }
            (Ok(Some((cycle, week))), _) => {
                self.duo = Duo::Current {
                    week,
                    draft: Draft::loaded(cycle),
                };
                Vec::new()
            }
            (Ok(None), Duo::None { .. }) => Vec::new(),
            (Ok(None), _) => {
                self.duo = Duo::None { saved: None };
                Vec::new()
            }
            (Err(message), Duo::Current { draft, .. }) => draft.read(Err(message)),
            (Err(_), Duo::None { .. }) => Vec::new(),
            (Err(message), _) => {
                self.duo = Duo::Failed(message);
                Vec::new()
            }
        };
        self.run_duo(effects, worker, today);
    }

    pub fn duo_created(&mut self, result: Result<DuoCycle, String>, today: NaiveDate) {
        let Some(form) = &mut self.form else {
            return;
        };
        form.creating = false;
        match result {
            Err(message) => form.error = Some(message),
            Ok(cycle) => {
                self.form = None;
                self.duo = match cycle.week_of(today) {
                    Some(week) => Duo::Current {
                        week,
                        draft: Draft::loaded(cycle),
                    },
                    None => Duo::None { saved: Some(cycle) },
                };
            }
        }
    }

    pub fn duo_saved(
        &mut self,
        result: Result<DuoCycle, SaveError>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        if let Duo::Current { draft, .. } = &mut self.duo {
            let effects = draft.saved(result);
            self.run_duo(effects, worker, today);
        }
    }

    pub fn trackers_listed(&mut self, result: Result<TrackerLineup, String>, worker: &Worker) {
        self.trackers.listed(result, worker);
    }

    pub fn tracker_defined(
        &mut self,
        id: TrackerId,
        result: Result<Tracker, String>,
        worker: &Worker,
    ) {
        self.trackers.defined(id, result, worker);
    }

    pub fn tracker_saved(
        &mut self,
        id: TrackerId,
        result: Result<Tracker, SaveError>,
        worker: &Worker,
    ) {
        self.trackers.saved(id, result, worker);
    }

    /// Keeps the Goals it has when they cannot be read.
    pub fn goals_listed(&mut self, result: Result<Vec<Goal>, String>) {
        if let Ok(goals) = result {
            self.goals = goals;
        }
    }

    fn run_review(&mut self, effects: Vec<Effect<WeeklyReview, ReviewEdit>>, worker: &Worker) {
        for effect in effects {
            match effect {
                Effect::Save {
                    next,
                    expected_version,
                } => worker.send(Command::SaveWeeklyReview {
                    review: next,
                    expected_version,
                }),
                Effect::Read => worker.send(Command::GetWeeklyReview(self.week)),
                Effect::Dropped(edit, why) => {
                    self.review_notice = Some(match why {
                        Why::Refused(ReviewRefusal::Completed) => Notice::warn(
                            "This review was completed elsewhere, so the change was not saved.",
                        ),
                        Why::Refused(ReviewRefusal::NotesChanged) => Notice::warn(
                            "Someone else changed the notes. Yours are back in the field; \
                             leave it to save them.",
                        ),
                        Why::Stale => Notice::warn(
                            "Someone else changed this review, so the change was not saved.",
                        ),
                        Why::Failed(message) => Notice::error(message),
                    });
                    // Notes the user wrote go back into the field, so they
                    // are not lost.
                    if let ReviewEdit::Notes { to, .. } = edit
                        && self.notes.is_none()
                    {
                        let from = self.review.shown().map(|r| r.notes().to_owned());
                        self.notes = Some(NotesField {
                            text: to,
                            from: from.unwrap_or_default(),
                        });
                    }
                }
            }
        }
    }

    fn run_duo(
        &mut self,
        effects: Vec<Effect<DuoCycle, DuoEdit>>,
        worker: &Worker,
        today: NaiveDate,
    ) {
        for effect in effects {
            match effect {
                Effect::Save {
                    next,
                    expected_version,
                } => worker.send(Command::SaveDuoCycle {
                    cycle: next,
                    today,
                    expected_version,
                }),
                Effect::Read => worker.send(Command::CurrentDuoCycle { today }),
                Effect::Dropped(_, why) => {
                    self.duo_notice = Some(match why {
                        Why::Refused(DuoCycleError::Locked) => Notice::warn(
                            "The priorities are locked now that the second week has begun.",
                        ),
                        Why::Refused(e) => Notice::error(e.to_string()),
                        Why::Stale => Notice::warn(
                            "Someone else changed this DuoCycle, so the change was not saved.",
                        ),
                        Why::Failed(message) => Notice::error(message),
                    });
                }
            }
        }
    }

    /// Returns the year whose Notables the user asked to see in
    /// Remembrance.
    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker, today: NaiveDate) -> Option<Year> {
        let mut events = Vec::new();
        self.header(ui, today, &mut events);
        ui.add_space(12.0);
        let remembrance = match self.view {
            View::Week => {
                self.week_ui(ui, today, &mut events);
                None
            }
            View::Year => self.year.ui(ui, worker),
            View::Trackers => {
                self.trackers.ui(ui, worker);
                None
            }
        };
        for event in events {
            self.handle(event, worker, today);
        }
        remembrance
    }

    fn week_ui(&mut self, ui: &mut Ui, today: NaiveDate, events: &mut Vec<Event>) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let height = ui.available_height();
            let left_width = ui.available_width() - RIGHT_WIDTH - COLUMN_GAP;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                ui.allocate_ui_with_layout(
                    vec2(left_width, height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(left_width);
                        self.days(ui, today);
                        if let Some(view) = &self.rollup
                            && !view.rollup.trackers.is_empty()
                        {
                            ui.add_space(CARD_GAP);
                            trackers_card(ui, view);
                        }
                        ui.add_space(12.0);
                        self.notes_ui(ui, events);
                    },
                );
                ui.allocate_ui_with_layout(
                    vec2(RIGHT_WIDTH, height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(RIGHT_WIDTH);
                        self.duo_panel(ui, today, events);
                        ui.add_space(16.0);
                        self.checklist(ui, events);
                    },
                );
            });
        });
    }

    fn handle(&mut self, event: Event, worker: &Worker, today: NaiveDate) {
        match event {
            Event::View(view) => {
                self.leave(worker);
                self.view = view;
                self.reload(worker, today);
            }
            Event::GoToYear(year) => self.year.go_to(year, worker),
            Event::GoTo(week) => {
                self.commit_notes(worker);
                self.week = week;
                self.review = Draft::loading();
                self.rollup = None;
                self.review_notice = None;
                worker.send(Command::GetWeeklyReview(week));
            }
            Event::Review(edit) => {
                // Notes being written are saved before the review completes.
                self.commit_notes(worker);
                self.review_notice = None;
                let effects = self.review.edit(edit);
                self.run_review(effects, worker);
            }
            Event::CommitNotes => self.commit_notes(worker),
            Event::Achieved(index, achieved) => {
                if let Duo::Current { draft, .. } = &mut self.duo {
                    self.duo_notice = None;
                    let effects = draft.edit(DuoEdit::Achieved(index, achieved));
                    self.run_duo(effects, worker, today);
                }
            }
            Event::OpenNewForm => {
                self.form = Some(DuoForm {
                    purpose: FormPurpose::Create(DuoCycleId::new()),
                    start: WeekStart::of(today).monday().format("%Y-%m-%d").to_string(),
                    rows: vec![PriorityRow::default()],
                    error: None,
                    creating: false,
                });
            }
            Event::OpenEditForm => {
                if let Duo::Current { draft, .. } = &self.duo
                    && let Some(cycle) = draft.shown()
                {
                    self.duo_notice = None;
                    self.form = Some(DuoForm {
                        purpose: FormPurpose::Edit,
                        start: String::new(),
                        rows: cycle
                            .priorities()
                            .iter()
                            .map(|p| PriorityRow {
                                title: p.title.as_str().to_owned(),
                                goal: p.goal,
                                achieved: p.achieved,
                            })
                            .collect(),
                        error: None,
                        creating: false,
                    });
                }
            }
            Event::AddRow => {
                if let Some(form) = &mut self.form {
                    form.rows.push(PriorityRow::default());
                }
            }
            Event::CancelForm => self.form = None,
            Event::Submit => self.submit(worker, today),
        }
    }

    /// Saves the notes field, if open, as one edit.
    fn commit_notes(&mut self, worker: &Worker) {
        if let Some(NotesField { text, from }) = self.notes.take() {
            let effects = self.review.edit(ReviewEdit::Notes { from, to: text });
            self.run_review(effects, worker);
        }
    }

    /// Checks the form here, so a mistake shows without a round trip. The
    /// server checks again and has the last word.
    fn submit(&mut self, worker: &Worker, today: NaiveDate) {
        let Some(form) = &mut self.form else {
            return;
        };
        let priorities = match form.priorities() {
            Ok(priorities) => priorities,
            Err(message) => {
                form.error = Some(message);
                return;
            }
        };
        match form.purpose {
            FormPurpose::Create(id) => {
                let start = match parse_start(&form.start) {
                    Ok(start) => start,
                    Err(message) => {
                        form.error = Some(message.to_owned());
                        return;
                    }
                };
                match DuoCycle::create(id, start, priorities) {
                    Ok(cycle) => {
                        form.error = None;
                        form.creating = true;
                        worker.send(Command::CreateDuoCycle(cycle));
                    }
                    Err(e) => form.error = Some(e.to_string()),
                }
            }
            FormPurpose::Edit => {
                self.form = None;
                if let Duo::Current { draft, .. } = &mut self.duo {
                    let effects = draft.edit(DuoEdit::Priorities(priorities, today));
                    self.run_duo(effects, worker, today);
                }
            }
        }
    }

    /// "Cycles" with the Week and Year switcher, and the period's name
    /// between **‹** and **›**.
    fn header(&self, ui: &mut Ui, today: NaiveDate, events: &mut Vec<Event>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Cycles").size(26.0).strong());
            ui.add_space(TITLE_GAP);
            let views = [
                (View::Week, "Week"),
                (View::Year, "Year"),
                (View::Trackers, "Trackers"),
            ];
            if let Some(view) = segmented(ui, &views, self.view, Role::Tab, str::to_owned)
                && view != self.view
            {
                events.push(Event::View(view));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.view {
                View::Week => self.week_switcher(ui, today, events),
                View::Year => self.year_switcher(ui, today, events),
                View::Trackers => {
                    if let Some(active) = self.trackers.active_count() {
                        let text = format!("{active} of {} active", TrackerLineup::MAX_ACTIVE);
                        ui.label(RichText::new(text).weak());
                    }
                }
            });
        });
    }

    fn week_switcher(&self, ui: &mut Ui, today: NaiveDate, events: &mut Vec<Event>) {
        // Moving away while a save is in flight would drop the edits made
        // after it, so the arrows wait for it.
        let can_move = !self.review.is_saving();
        let this_week = WeekStart::of(today);
        if arrow(ui, "›", "Next week", can_move) {
            events.push(Event::GoTo(self.week.plus_weeks(1)));
        }
        let name = format!("Week of {}", week_range(self.week));
        period_name(ui, name, WEEK_NAME_WIDTH);
        if arrow(ui, "‹", "Previous week", can_move) {
            events.push(Event::GoTo(previous_week(self.week)));
        }
        if self.week != this_week
            && can_move
            && row_button(ui, "This week", || "This week".to_owned()).clicked()
        {
            events.push(Event::GoTo(this_week));
        }
    }

    /// A year's review looks back on a year that has begun, so **›** fades
    /// on today's year.
    fn year_switcher(&self, ui: &mut Ui, today: NaiveDate, events: &mut Vec<Event>) {
        let can_move = !self.year.is_saving();
        let (year, this_year) = (self.year.year(), Year::of(today));
        let next = Year::new(year.get() + 1).ok().filter(|y| *y <= this_year);
        let previous = Year::new(year.get() - 1).ok();
        if arrow(ui, "›", "Next year", can_move && next.is_some()) {
            events.extend(next.map(Event::GoToYear));
        }
        period_name(ui, year.get().to_string(), YEAR_NAME_WIDTH);
        if arrow(ui, "‹", "Previous year", can_move && previous.is_some()) {
            events.extend(previous.map(Event::GoToYear));
        }
        if year != this_year
            && can_move
            && row_button(ui, "This year", || "This year".to_owned()).clicked()
        {
            events.push(Event::GoToYear(this_year));
        }
    }

    /// Monday to Sunday, each with its completed count, its success
    /// Actions, its reflection, and its Tracker values, lined up by Tracker
    /// from day to day. Until the roll-up arrives the days show empty.
    fn days(&self, ui: &mut Ui, today: NaiveDate) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let values: Vec<Vec<_>> = match &self.rollup {
            Some(view) => view
                .rollup
                .days
                .iter()
                .map(|day| {
                    let tracker =
                        |e: &TrackerEntry| Some((view.lineup.get(e.tracker())?, e.value()));
                    day.values.iter().filter_map(tracker).collect()
                })
                .collect(),
            None => vec![Vec::new(); 7],
        };
        // In a week with a reflection the values take at most VALUES_SHARE
        // of the line, so the reflections keep the rest on every day.
        let line = ui.available_width() - DATE_WIDTH - DATE_GAP;
        let reflected = self
            .rollup
            .as_ref()
            .is_some_and(|r| r.rollup.days.iter().any(|d| !d.reflection.is_empty()));
        let width = if reflected { line * VALUES_SHARE } else { line };
        let columns = match &self.rollup {
            Some(view) => {
                let order = view.rollup.trackers.iter().map(|s| s.tracker);
                ValueColumns::fit(ui, order, &values, width)
            }
            None => ValueColumns::default(),
        };
        for (i, date) in self.week.days().into_iter().enumerate() {
            let day = self.rollup.as_ref().map(|r| &r.rollup.days[i]);
            day_row(ui, date, day, &values[i], &columns, date == today);
        }
        if let Some(message) = self.review.load_error() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Could not load this week. {message}")).color(ERROR_COLOR),
            );
        }
    }

    /// The notes field while the review is open, and its notes as plain
    /// text once it is complete.
    fn notes_ui(&mut self, ui: &mut Ui, events: &mut Vec<Event>) {
        let Some(review) = self.review.shown() else {
            return;
        };
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new("Notes").strong());
        if review.completed() {
            Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if review.notes().is_empty() {
                        ui.label(RichText::new("No notes.").weak().italics());
                    } else {
                        ui.label(review.notes());
                    }
                });
            return;
        }
        let mut scratch = String::new();
        let text = match &mut self.notes {
            Some(field) => &mut field.text,
            None => {
                review.notes().clone_into(&mut scratch);
                &mut scratch
            }
        };
        let response = ui
            .add(
                TextEdit::multiline(text)
                    .id(notes_id())
                    .hint_text(NOTES_HINT)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            )
            .accessible_name("Notes");
        if response.changed() && self.notes.is_none() {
            self.notes = Some(NotesField {
                text: scratch,
                from: review.notes().to_owned(),
            });
        }
        if response.lost_focus() {
            events.push(Event::CommitNotes);
        }
    }

    /// The five review steps in order, the live counts on the two "check"
    /// steps, and **Complete** or **Reopen**. A complete review shows its
    /// steps read-only.
    fn checklist(&self, ui: &mut Ui, events: &mut Vec<Event>) {
        ui.label(RichText::new("Weekly review").strong());
        ui.add_space(4.0);
        let Some(review) = self.review.shown() else {
            if self.review.load_error().is_none() {
                pending_label(ui, "Loading…");
            }
            return;
        };
        let locked = review.completed();
        ui.spacing_mut().item_spacing.y = 2.0;
        for step in ReviewStep::ALL {
            let mut done = review.done_steps().contains(&step);
            let check = Checkbox::new(&mut done, step_label(step));
            if ui.add_enabled(!locked, check).clicked() {
                events.push(Event::Review(ReviewEdit::Check(step, done)));
            }
            if let Some(count) = self
                .rollup
                .as_ref()
                .and_then(|r| step_count(step, &r.rollup))
            {
                ui.horizontal(|ui| {
                    ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
                    let (text, color) = match count {
                        Count::None => ("None".to_owned(), ui.visuals().weak_text_color()),
                        Count::Some(text) => (text, ui.visuals().warn_fg_color),
                    };
                    ui.label(RichText::new(text).size(12.5).color(color));
                });
            }
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if locked {
                pill(ui, "Complete", ACTIVE_COLOR, PillStyle::Filled);
                if row_button(ui, "Reopen", || "Reopen".to_owned()).clicked() {
                    events.push(Event::Review(ReviewEdit::Reopen));
                }
            } else if ui.button("Complete").clicked() {
                events.push(Event::Review(ReviewEdit::Complete));
            }
            if self.review.is_saving() {
                pending_label(ui, "Saving…");
            }
        });
        if let Some(notice) = &self.review_notice {
            notice.ui(ui);
        }
    }

    /// The current DuoCycle in a card: its week of eight, its dates, and
    /// its priorities with whether each is achieved. **New DuoCycle** when
    /// none is current.
    fn duo_panel(&mut self, ui: &mut Ui, today: NaiveDate, events: &mut Vec<Event>) {
        let goals = &self.goals[..];
        let (duo, form, notice) = (&self.duo, &mut self.form, &self.duo_notice);
        Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(form) = form {
                    form.ui(ui, goals, events);
                    return;
                }
                match duo {
                    Duo::Loading => {
                        ui.label(RichText::new("DuoCycle").strong());
                        pending_label(ui, "Loading…");
                    }
                    Duo::Failed(message) => {
                        ui.label(RichText::new("DuoCycle").strong());
                        ui.label(
                            RichText::new(format!("Could not load the DuoCycle. {message}"))
                                .color(ERROR_COLOR),
                        );
                    }
                    Duo::None { saved } => no_cycle(ui, saved.as_ref(), today, events),
                    Duo::Current { week, draft } => {
                        if let Some(cycle) = draft.shown() {
                            current_cycle(ui, cycle, *week, goals, draft.is_saving(), events);
                        }
                    }
                }
                if let Some(notice) = notice {
                    notice.ui(ui);
                }
            });
    }
}

impl DuoForm {
    fn ui(&mut self, ui: &mut Ui, goals: &[Goal], events: &mut Vec<Event>) {
        let creating = matches!(self.purpose, FormPurpose::Create(_));
        let heading = if creating {
            "New DuoCycle"
        } else {
            "Edit priorities"
        };
        ui.label(RichText::new(heading).strong());
        ui.label(
            RichText::new("What would make it a success?")
                .size(12.5)
                .weak(),
        );
        ui.add_space(4.0);
        if creating {
            ui.horizontal(|ui| {
                let label = form_label(ui, "Starts");
                let field = ui.add(
                    TextEdit::singleline(&mut self.start)
                        .hint_text("YYYY-MM-DD")
                        .desired_width(START_FIELD_WIDTH),
                );
                field.labelled_by(label.id);
                ui.label(RichText::new("a Monday").size(12.5).weak());
            });
        }
        let open_goals: Vec<&Goal> = goals
            .iter()
            .filter(|g| matches!(g.status(), GoalStatus::NotStarted | GoalStatus::Active))
            .collect();
        // Each title takes the panel's width, with its Goal under it as the
        // panel shows a priority's Goal.
        for (i, row) in self.rows.iter_mut().enumerate() {
            let name = format!("Priority {}", i + 1);
            ui.add_space(2.0);
            ui.add(
                TextEdit::singleline(&mut row.title)
                    .hint_text(name.as_str())
                    .desired_width(f32::INFINITY),
            )
            .accessible_name(name.as_str());
            ui.horizontal(|ui| {
                let label = form_label(ui, "Goal");
                let chosen = row
                    .goal
                    .and_then(|id| goal_title(goals, id))
                    .unwrap_or(NO_GOAL);
                ComboBox::from_id_salt(("priority goal", i))
                    .selected_text(chosen)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut row.goal, None, NO_GOAL);
                        for goal in &open_goals {
                            ui.selectable_value(
                                &mut row.goal,
                                Some(goal.id()),
                                goal.title().as_str(),
                            );
                        }
                    })
                    .response
                    .labelled_by(label.id)
                    .accessible_name(format!("Goal of priority {}", i + 1));
            });
        }
        if self.rows.len() < DuoCycle::MAX_PRIORITIES
            && row_button(ui, "Add priority", || "Add priority".to_owned()).clicked()
        {
            events.push(Event::AddRow);
        }
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(ERROR_COLOR));
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let save = if creating { "Create" } else { "Save" };
            if ui.add_enabled(!self.creating, Button::new(save)).clicked() {
                events.push(Event::Submit);
            }
            if row_button(ui, "Cancel", || "Cancel".to_owned()).clicked() {
                events.push(Event::CancelForm);
            }
            if self.creating {
                pending_label(ui, "Saving…");
            }
        });
    }

    /// The rows with a title, in order. Empty rows are left out.
    fn priorities(&self) -> Result<Vec<DuoPriority>, String> {
        let priorities: Vec<DuoPriority> = self
            .rows
            .iter()
            .filter(|row| !row.title.trim().is_empty())
            .map(|row| {
                Ok(DuoPriority {
                    title: Title::parse(&row.title).map_err(|e| e.to_string())?,
                    goal: row.goal,
                    achieved: row.achieved,
                })
            })
            .collect::<Result<_, String>>()?;
        if priorities.is_empty() {
            return Err("Name at least one priority.".to_owned());
        }
        Ok(priorities)
    }
}

/// Each Tracker's summary of the week in a card like the DuoCycle's, under
/// the days whose values it sums up. A little tighter than the DuoCycle's,
/// so three Trackers fit under the week in the 520-point window.
fn trackers_card(ui: &mut Ui, view: &WeekRollupView) {
    Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new("Trackers").strong());
            ui.add_space(2.0);
            for summary in &view.rollup.trackers {
                if let Some(tracker) = view.lineup.get(summary.tracker) {
                    summary_row(ui, tracker, summary, SUMMARY_HEIGHT);
                }
            }
        });
}

/// One of the period switcher's arrows, named `name`. Returns whether it
/// was clicked.
fn arrow(ui: &mut Ui, text: &str, name: &str, enabled: bool) -> bool {
    let button = Button::new(RichText::new(text).size(18.0)).min_size(vec2(28.0, 26.0));
    ui.add_enabled(enabled, button)
        .accessible_name(name)
        .clicked()
}

/// The week's or year's name, centered in `width` so the arrows keep still
/// while it changes length.
fn period_name(ui: &mut Ui, name: String, width: f32) {
    ui.allocate_ui_with_layout(
        vec2(width, 26.0),
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| ui.label(RichText::new(name).size(15.0).strong()),
    );
}

/// A form field's label in a column of its own, so the fields after the
/// labels line up.
fn form_label(ui: &mut Ui, text: &str) -> egui::Response {
    ui.allocate_ui_with_layout(
        vec2(FORM_LABEL_WIDTH, ui.spacing().interact_size.y),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(FORM_LABEL_WIDTH);
            ui.label(RichText::new(text).size(12.5).weak())
        },
    )
    .inner
}

fn parse_start(raw: &str) -> Result<WeekStart, &'static str> {
    let date = NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .map_err(|_| "Write the start as YYYY-MM-DD.")?;
    WeekStart::parse(date).map_err(|_| "A DuoCycle starts on a Monday.")
}

fn no_cycle(ui: &mut Ui, saved: Option<&DuoCycle>, today: NaiveDate, events: &mut Vec<Event>) {
    ui.label(RichText::new("DuoCycle").strong());
    let text = match saved {
        Some(cycle) if cycle.start().monday() > today => format!(
            "The DuoCycle of {} is saved. It shows here once it begins.",
            cycle_range(cycle)
        ),
        Some(cycle) => format!("The DuoCycle of {} has ended.", cycle_range(cycle)),
        None => "Eight weeks toward one to three priorities. None holds today.".to_owned(),
    };
    ui.label(RichText::new(text).weak());
    ui.add_space(4.0);
    if ui.button("New DuoCycle").clicked() {
        events.push(Event::OpenNewForm);
    }
}

fn current_cycle(
    ui: &mut Ui,
    cycle: &DuoCycle,
    week: u8,
    goals: &[Goal],
    saving: bool,
    events: &mut Vec<Event>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("DuoCycle").strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("Week {week} of 8")).weak());
            // The priorities are open to change in the first week only.
            if week == 1 && row_button(ui, "Edit", || "Edit priorities".to_owned()).clicked() {
                events.push(Event::OpenEditForm);
            }
            if saving {
                pending_label(ui, "Saving…");
            }
        });
    });
    week_bar(ui, week);
    ui.label(RichText::new(cycle_range(cycle)).size(12.5).weak());
    ui.add_space(6.0);
    // Laid out like the review steps, so the two lists read alike.
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
    for (i, priority) in cycle.priorities().iter().enumerate() {
        let title = priority.title.as_str();
        let mut achieved = priority.achieved;
        let text = if priority.achieved {
            RichText::new(title).weak().strikethrough()
        } else {
            RichText::new(title)
        };
        let response = ui
            .add(Checkbox::new(&mut achieved, text))
            .accessible_name(format!("Mark {title} achieved"));
        if response.clicked() {
            events.push(Event::Achieved(i, achieved));
        }
        if let Some(goal) = priority.goal.and_then(|id| goal_title(goals, id)) {
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
                ui.label(RichText::new(format!("Goal: {goal}")).size(12.5).weak());
            });
        }
    }
}

/// Eight segments, the weeks up to this one filled.
fn week_bar(ui: &mut Ui, week: u8) {
    const HEIGHT: f32 = 4.0;
    const GAP: f32 = 3.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEIGHT + 4.0), Sense::hover());
    let segment = (width - GAP * 7.0) / 8.0;
    let filled = ui.visuals().selection.bg_fill;
    let empty = ui.visuals().widgets.noninteractive.bg_stroke.color;
    for i in 0..8u8 {
        let left = rect.left() + f32::from(i) * (segment + GAP);
        let bar = Rect::from_min_size(egui::pos2(left, rect.top() + 2.0), vec2(segment, HEIGHT));
        let color = if i < week { filled } else { empty };
        ui.painter().rect_filled(bar, 2.0, color);
    }
}

/// One day of the week: its date, its success Actions over its reflection,
/// how many Actions were completed that day, and its Tracker values at the
/// right end under the count. Today's date is marked.
fn day_row(
    ui: &mut Ui,
    date: NaiveDate,
    day: Option<&DayRollup>,
    values: &[(&Tracker, TrackedValue)],
    columns: &ValueColumns,
    today: bool,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, DAY_ROW_HEIGHT), Sense::hover());
    let weekday = date.format("%A").to_string();
    let visuals = ui.visuals().clone();

    let date_rect = Rect::from_center_size(
        egui::pos2(rect.left() + DATE_WIDTH / 2.0, rect.center().y),
        vec2(DATE_WIDTH, DAY_ROW_HEIGHT - 6.0),
    );
    let response = ui.interact(date_rect, Id::unique(("day", date)), Sense::hover());
    let name = format!("{weekday} {}", date.format("%-d %B"));
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    let painter = ui.painter();
    if today {
        painter.rect_filled(
            date_rect,
            6.0,
            visuals.selection.bg_fill.gamma_multiply(0.35),
        );
    }
    let (day_color, number_color) = if today {
        (visuals.text_color(), visuals.strong_text_color())
    } else {
        (visuals.weak_text_color(), visuals.text_color())
    };
    painter.text(
        egui::pos2(date_rect.center().x, date_rect.center().y - 1.0),
        Align2::CENTER_BOTTOM,
        date.format("%a").to_string(),
        FontId::proportional(11.5),
        day_color,
    );
    painter.text(
        egui::pos2(date_rect.center().x, date_rect.center().y - 2.0),
        Align2::CENTER_TOP,
        date.day().to_string(),
        FontId::proportional(16.0),
        number_color,
    );
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        visuals.widgets.noninteractive.bg_stroke,
    );

    let Some(day) = day else {
        return;
    };
    let has_reflection = !day.reflection.is_empty();
    // A day with values has two lines: its chips with the count at the
    // right end, over its reflection with the values at the right end.
    // Without values the count stands at the middle of the row's end.
    let count_on_top = !values.is_empty();
    let line = ui
        .ctx()
        .fonts_mut(|f| f.row_height(&FontId::proportional(REFLECTION_SIZE)));
    let top_height = if !day.success.is_empty() {
        DAY_CHIP.height
    } else if count_on_top && day.completed > 0 {
        line
    } else {
        0.0
    };
    let bottom_height = if has_reflection || !values.is_empty() {
        line
    } else {
        0.0
    };
    let gap = if top_height > 0.0 && bottom_height > 0.0 {
        LINE_GAP
    } else {
        0.0
    };
    let left = rect.left() + DATE_WIDTH + DATE_GAP;
    let top = rect.center().y - (top_height + gap + bottom_height) / 2.0;
    let top_line = Rect::from_min_max(
        egui::pos2(left, top),
        egui::pos2(rect.right(), top + top_height),
    );
    let bottom_line = Rect::from_min_max(
        egui::pos2(left, top_line.bottom() + gap),
        egui::pos2(rect.right(), top_line.bottom() + gap + bottom_height),
    );

    // The count takes only the width of its text, so a day's chips get
    // the rest of the row.
    let mut chips_right = rect.right();
    if day.completed > 0 {
        let text = format!("{} done", day.completed);
        let galley = ui.painter().layout_no_wrap(
            text.clone(),
            FontId::proportional(12.5),
            visuals.weak_text_color(),
        );
        let (count_top, count_bottom) = if count_on_top {
            (top_line.top(), top_line.bottom())
        } else {
            (rect.top(), rect.bottom())
        };
        let count_rect = Rect::from_min_max(
            egui::pos2(rect.right() - galley.size().x, count_top),
            egui::pos2(rect.right(), count_bottom),
        );
        let response = ui.interact(count_rect, Id::unique(("done", date)), Sense::hover());
        response
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{weekday}: {text}")));
        let top = count_rect.center().y - galley.size().y / 2.0;
        ui.painter().galley(
            egui::pos2(count_rect.left(), top),
            galley,
            Color32::PLACEHOLDER,
        );
        chips_right = count_rect.left() - COUNT_GAP;
    }
    let mut reflection_right = if count_on_top {
        rect.right()
    } else {
        chips_right
    };

    if !values.is_empty() {
        let (values_rect, names, cut) = paint_values(ui, bottom_line, values, columns);
        let response = ui.interact(values_rect, Id::unique(("values", date)), Sense::hover());
        let name = format!("{weekday} values: {names}");
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
        if cut {
            response.on_hover_text(names);
        }
        reflection_right = values_rect.left() - COUNT_GAP;
    }

    if !day.success.is_empty() {
        let chips = Rect::from_min_max(top_line.min, egui::pos2(chips_right, top_line.bottom()));
        let mut ui = ui.new_child(
            UiBuilder::new()
                .max_rect(chips)
                .layout(Layout::left_to_right(Align::Center)),
        );
        ui.spacing_mut().item_spacing = vec2(CHIP_GAP, LINE_GAP);
        for (index, star) in day.success.iter().enumerate() {
            let left = (day.success.len() - index) as f32;
            let share = (ui.available_width() - CHIP_GAP * (left - 1.0)) / left;
            let title = star.title.as_str();
            let name = format!("{weekday}: {}", done_name(title, star.done));
            success_chip(&mut ui, title, star.done, share, &DAY_CHIP, &name);
        }
    }
    if has_reflection {
        let line = Rect::from_min_max(
            bottom_line.min,
            egui::pos2(reflection_right, bottom_line.bottom()),
        );
        let mut ui = ui.new_child(
            UiBuilder::new()
                .max_rect(line)
                .layout(Layout::top_down(Align::Min)),
        );
        reflection(&mut ui, &weekday, &day.reflection);
    }
}

/// The day's reflection on one line in weak italics, cut short with "…"
/// and whole on hover.
fn reflection(ui: &mut Ui, weekday: &str, text: &str) {
    let format = TextFormat {
        font_id: FontId::proportional(REFLECTION_SIZE),
        color: ui.visuals().weak_text_color(),
        italics: true,
        ..TextFormat::default()
    };
    let job = LayoutJob::single_section(text.to_owned(), format);
    let width = ui.available_width();
    let galley = WidgetText::from(job).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        width,
        egui::TextStyle::Body,
    );
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Label, true, format!("{weekday} reflection: {text}"))
    });
    let elided = galley.elided;
    ui.painter()
        .galley(rect.left_top(), galley, Color32::PLACEHOLDER);
    if elided {
        response.on_hover_text(text);
    }
}

enum Count {
    None,
    Some(String),
}

/// The live count a "check" step shows. Other steps have none.
fn step_count(step: ReviewStep, rollup: &WeekRollup) -> Option<Count> {
    let (n, one, many) = match step {
        ReviewStep::AspirationsWithoutGoal => (
            rollup.aspirations_without_goal.len(),
            "aspiration without an active Goal",
            "aspirations without an active Goal",
        ),
        ReviewStep::StalledProjects => (
            rollup.stalled_projects.len(),
            "Project with no next Action",
            "Projects with no next Action",
        ),
        ReviewStep::Pillars | ReviewStep::DuoCyclePriorities | ReviewStep::PlanNextWeek => {
            return None;
        }
    };
    Some(match n {
        0 => Count::None,
        1 => Count::Some(format!("1 {one}")),
        n => Count::Some(format!("{n} {many}")),
    })
}

fn step_label(step: ReviewStep) -> &'static str {
    match step {
        ReviewStep::Pillars => "Reflect on your Pillars",
        ReviewStep::AspirationsWithoutGoal => "Check aspirations with no active Goal",
        ReviewStep::StalledProjects => "Check Projects with no next Action",
        ReviewStep::DuoCyclePriorities => "Review this DuoCycle's priorities",
        ReviewStep::PlanNextWeek => "Plan next week",
    }
}

fn goal_title(goals: &[Goal], id: GoalId) -> Option<&str> {
    goals
        .iter()
        .find(|g| g.id() == id)
        .map(|g| g.title().as_str())
}

fn previous_week(week: WeekStart) -> WeekStart {
    WeekStart::of(week.monday() - Days::new(7))
}

fn week_range(week: WeekStart) -> String {
    let [monday, .., sunday] = week.days();
    date_range(monday, sunday)
}

/// From the first Monday to the last Sunday.
fn cycle_range(cycle: &DuoCycle) -> String {
    let weeks = cycle.weeks();
    let last = weeks[weeks.len() - 1].days()[6];
    date_range(cycle.start().monday(), last)
}

/// "11–17 Jan 2027", "29 Mar – 4 Apr 2027", or "28 Dec 2026 – 3 Jan 2027".
fn date_range(first: NaiveDate, last: NaiveDate) -> String {
    if first.year() != last.year() {
        format!(
            "{} – {}",
            first.format("%-d %b %Y"),
            last.format("%-d %b %Y")
        )
    } else if first.month() != last.month() {
        format!("{} – {}", first.format("%-d %b"), last.format("%-d %b %Y"))
    } else {
        format!("{}–{}", first.day(), last.format("%-d %b %Y"))
    }
}

fn notes_id() -> Id {
    Id::unique("weekly review notes")
}

#[cfg(test)]
mod tests {
    use domain::{LifeAspirationId, ProjectId};

    use super::*;

    fn date(raw: &str) -> NaiveDate {
        NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn a_range_names_the_month_and_year_once_when_they_are_shared() {
        assert_eq!(
            date_range(date("2027-01-11"), date("2027-01-17")),
            "11–17 Jan 2027"
        );
        assert_eq!(
            date_range(date("2027-03-29"), date("2027-04-04")),
            "29 Mar – 4 Apr 2027"
        );
        assert_eq!(
            date_range(date("2026-12-28"), date("2027-01-03")),
            "28 Dec 2026 – 3 Jan 2027"
        );
    }

    #[test]
    fn a_duo_cycle_runs_from_its_monday_to_the_sunday_eight_weeks_on() {
        let start = WeekStart::parse(date("2027-01-11")).unwrap();
        let priority = DuoPriority {
            title: Title::parse("Ship it").unwrap(),
            goal: None,
            achieved: false,
        };
        let cycle = DuoCycle::create(DuoCycleId::new(), start, vec![priority]).unwrap();
        assert_eq!(cycle_range(&cycle), "11 Jan – 7 Mar 2027");
    }

    #[test]
    fn the_week_before_a_monday_starts_seven_days_earlier() {
        let week = WeekStart::parse(date("2027-01-04")).unwrap();
        assert_eq!(previous_week(week).monday(), date("2026-12-28"));
    }

    #[test]
    fn the_start_must_be_a_monday_written_as_a_date() {
        assert!(parse_start("2027-01-11").is_ok());
        assert_eq!(
            parse_start("2027-01-12").err(),
            Some("A DuoCycle starts on a Monday.")
        );
        assert_eq!(
            parse_start("next week").err(),
            Some("Write the start as YYYY-MM-DD.")
        );
    }

    #[test]
    fn a_check_step_counts_in_words_and_says_none_at_zero() {
        let week = WeekStart::parse(date("2027-01-11")).unwrap();
        let days = week.days().map(|date| DayRollup {
            date,
            completed: 0,
            success: Vec::new(),
            reflection: String::new(),
            values: Vec::new(),
        });
        let rollup = WeekRollup {
            days,
            aspirations_without_goal: ["Health", "Work"]
                .map(|title| (LifeAspirationId::new(), Title::parse(title).unwrap()))
                .to_vec(),
            stalled_projects: vec![(ProjectId::new(), Title::parse("Plan").unwrap())],
            duo_cycle: None,
            trackers: Vec::new(),
        };
        let text = |step| match step_count(step, &rollup) {
            Some(Count::Some(text)) => text,
            Some(Count::None) => "None".to_owned(),
            None => "-".to_owned(),
        };
        assert_eq!(
            text(ReviewStep::AspirationsWithoutGoal),
            "2 aspirations without an active Goal"
        );
        assert_eq!(
            text(ReviewStep::StalledProjects),
            "1 Project with no next Action"
        );
        assert_eq!(text(ReviewStep::Pillars), "-");
        let calm = WeekRollup {
            stalled_projects: Vec::new(),
            ..rollup.clone()
        };
        assert!(matches!(
            step_count(ReviewStep::StalledProjects, &calm),
            Some(Count::None)
        ));
    }
}
