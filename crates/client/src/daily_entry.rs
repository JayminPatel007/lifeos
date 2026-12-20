//! Today's daily entry in the Focus Zone: the success Actions starred on
//! today's rows, the "Today a success if…" strip that names them, and the
//! end-of-day reflection.

use std::f32::consts::{FRAC_PI_2, PI};
use std::mem;

use chrono::NaiveDate;
use domain::{Action, ActionId, DailyEntry, DailyEntryError, FocusView};
use egui::accesskit::Role;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Mesh, Painter, Pos2, RichText,
    Sense, Shape, Stroke, TextEdit, TextFormat, Ui, Vec2, WidgetInfo, vec2,
};

use crate::widgets::{ERROR_COLOR, pending_label, title_label};
use crate::worker::{Command, SaveError, Worker};

const LIMIT: &str = "Three is the most for one day.";
const STALE: &str = "Someone else changed today's entry, so this change was not saved.";
const REFLECTION_CHANGED: &str = "Someone else changed this reflection. Save again to keep yours.";
const WRONG_DAY: &str = "Only Actions planned for today can be starred.";
const STRIP_HEADING: &str = "Today a success if…";
const NO_STARS: &str = "Star up to three of today's Actions.";
const REFLECTION_HINT: &str = "How did today go?";
/// Readable on both themes, and apart from every priority color.
const STAR_COLOR: Color32 = Color32::from_rgb(236, 178, 46);
/// The side of a row's star.
pub const STAR_SIZE: f32 = 16.0;
const CHIP_HEIGHT: f32 = 24.0;
pub const CHIP_GAP: f32 = 6.0;
/// A long title in the strip is cut short with "…" past this width.
const CHIP_MAX_TEXT_WIDTH: f32 = 190.0;
/// How strongly a done success Action shows, like a completed row's pill.
const DONE_STRENGTH: f32 = 0.55;

/// How big a success chip is drawn.
pub struct ChipSize {
    height: f32,
    font: f32,
    star: f32,
    padding: f32,
}

/// The strip's chips in the Focus Zone.
const STRIP_CHIP: ChipSize = ChipSize {
    height: CHIP_HEIGHT,
    font: 14.0,
    star: 12.0,
    padding: 10.0,
};

/// The chips on a day's row in the Cycles tab.
pub const DAY_CHIP: ChipSize = ChipSize {
    height: 20.0,
    font: 12.5,
    star: 10.0,
    padding: 6.0,
};

/// Today's daily entry as the server last stored it, with the user's
/// changes that are on their way there.
pub struct TodayEntry {
    date: NaiveDate,
    stored: Stored,
    /// The stored entry with the changes in `save` and `waiting` applied.
    /// The rows and the strip show this. `None` until the entry loads.
    shown: Option<DailyEntry>,
    /// The one save in flight. Each save carries the version it read.
    save: Option<Save>,
    /// Changes made while a save was in flight. They go in the next save.
    waiting: Vec<Edit>,
    /// The reflection field, while it is open.
    field: Option<Field>,
    notice: Option<Notice>,
}

enum Stored {
    Loading,
    Loaded(DailyEntry),
    Failed(String),
}

/// One change the user made to the entry.
#[derive(Clone)]
enum Edit {
    Star(Action),
    Unstar(ActionId),
    /// `from` is the reflection the field opened with, so a save never
    /// writes over a reflection someone else saved meanwhile.
    Reflect {
        from: String,
        to: String,
    },
}

/// Why an edit does not apply to an entry.
enum Refusal {
    Limit,
    WrongDay,
    /// The reflection is no longer the one the field opened with. Holds the
    /// user's text.
    ReflectionChanged(String),
}

struct Save {
    edits: Vec<Edit>,
    attempt: Attempt,
}

#[derive(PartialEq, Eq)]
enum Attempt {
    /// Sent with the version the client had.
    First,
    /// The server held a newer entry. Reading it, to apply the edits again.
    Reloading,
    /// Sent again on the newer entry. A second stale save gives up.
    Retry,
}

struct Field {
    text: String,
    /// The reflection the field opened with.
    from: String,
}

enum Notice {
    Limit,
    Stale,
    ReflectionChanged,
    WrongDay,
    /// The server refused the save or could not be reached.
    Refused(String),
}

impl Notice {
    fn text(&self) -> &str {
        match self {
            Notice::Limit => LIMIT,
            Notice::Stale => STALE,
            Notice::ReflectionChanged => REFLECTION_CHANGED,
            Notice::WrongDay => WRONG_DAY,
            Notice::Refused(message) => message,
        }
    }
}

/// What a row's star shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Star {
    /// The Action's Do Date is not the entry's day, so it cannot be starred.
    None,
    Off,
    On,
}

impl Edit {
    /// Applies the edit with the domain's rules. An edit that changes
    /// nothing, such as starring a starred Action, applies.
    fn apply(&self, entry: &mut DailyEntry) -> Result<(), Refusal> {
        match self {
            Edit::Star(action) => entry.star(action).map_err(|e| match e {
                DailyEntryError::TooMany => Refusal::Limit,
                DailyEntryError::WrongDay { .. } | DailyEntryError::Repeated(_) => {
                    Refusal::WrongDay
                }
            }),
            Edit::Unstar(id) => {
                entry.unstar(*id);
                Ok(())
            }
            Edit::Reflect { from, to } => {
                let now = entry.reflection();
                if now != from.trim() && now != to.trim() {
                    return Err(Refusal::ReflectionChanged(to.clone()));
                }
                entry.reflect(to);
                Ok(())
            }
        }
    }
}

impl TodayEntry {
    /// Asks the server for the entry of `today` right away.
    pub fn new(worker: &Worker, today: NaiveDate) -> Self {
        worker.send(Command::GetDailyEntry { date: today });
        TodayEntry {
            date: today,
            stored: Stored::Loading,
            shown: None,
            save: None,
            waiting: Vec::new(),
            field: None,
            notice: None,
        }
    }

    /// Asks again, such as after a reschedule that may have removed a star.
    /// The current entry shows until the new one arrives, unless `today`
    /// is another day, which starts over on that day's entry.
    pub fn reload(&mut self, worker: &Worker, today: NaiveDate) {
        if today == self.date {
            worker.send(Command::GetDailyEntry { date: today });
        } else {
            *self = TodayEntry::new(worker, today);
        }
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if let Stored::Failed(_) = self.stored {
            worker.send(Command::GetDailyEntry { date: self.date });
        }
    }

    /// A read that fails keeps the entry already shown. The read a stale
    /// save asked for sends the save again.
    pub fn loaded(&mut self, result: Result<DailyEntry, String>, worker: &Worker) {
        let reloading = self.save.take_if(|s| s.attempt == Attempt::Reloading);
        match result {
            Ok(entry) => {
                self.stored = Stored::Loaded(entry);
                if let Some(save) = reloading {
                    self.send(save.edits, Attempt::Retry, worker);
                }
            }
            Err(message) => {
                if let Some(save) = reloading {
                    self.give_up(save.edits, Notice::Refused(message.clone()));
                }
                if !matches!(self.stored, Stored::Loaded(_)) {
                    self.stored = Stored::Failed(message);
                }
            }
        }
        self.settle(worker);
    }

    /// A stale save reloads the entry and applies the user's edits to it
    /// once more, if they still apply. A second stale save gives up.
    pub fn saved(&mut self, result: Result<DailyEntry, SaveError>, worker: &Worker) {
        let Some(mut save) = self.save.take() else {
            return;
        };
        match result {
            Ok(entry) => self.stored = Stored::Loaded(entry),
            Err(SaveError::Stale) if save.attempt == Attempt::First => {
                save.attempt = Attempt::Reloading;
                self.save = Some(save);
                worker.send(Command::GetDailyEntry { date: self.date });
            }
            Err(SaveError::Stale) => {
                self.give_up(save.edits, Notice::Stale);
                worker.send(Command::GetDailyEntry { date: self.date });
            }
            Err(SaveError::Refused(message)) => self.give_up(save.edits, Notice::Refused(message)),
        }
        self.settle(worker);
    }

    /// What the star on the row of `action` shows. Only an Action whose Do
    /// Date is the entry's day can be starred, so a Backlog row has none.
    pub fn star(&self, action: &Action) -> Star {
        match &self.shown {
            Some(entry) if action.do_date() == entry.date() => {
                if entry.success().contains(&action.id()) {
                    Star::On
                } else {
                    Star::Off
                }
            }
            Some(_) | None => Star::None,
        }
    }

    /// Stars `action`, or takes its star away. A fourth star is refused
    /// here and sends nothing.
    pub fn toggle_star(&mut self, action: &Action, worker: &Worker) {
        let edit = match self.star(action) {
            Star::None => return,
            Star::Off => Edit::Star(action.clone()),
            Star::On => Edit::Unstar(action.id()),
        };
        self.edit(edit, worker);
    }

    fn edit(&mut self, edit: Edit, worker: &Worker) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        let before = shown.version();
        match edit.apply(shown) {
            Err(refusal) => self.refuse(refusal),
            Ok(()) => {
                self.notice = None;
                if shown.version() != before {
                    self.waiting.push(edit);
                    self.settle(worker);
                }
            }
        }
    }

    /// Sends the waiting edits when no save is in flight, and works out
    /// what the rows and the strip show.
    fn settle(&mut self, worker: &Worker) {
        if self.save.is_none() && !self.waiting.is_empty() {
            let edits = mem::take(&mut self.waiting);
            self.send(edits, Attempt::First, worker);
        }
        self.shown = match &self.stored {
            Stored::Loaded(stored) => {
                let mut shown = stored.clone();
                let in_flight = self.save.iter().flat_map(|s| &s.edits);
                for edit in in_flight.chain(&self.waiting) {
                    // An edit that no longer applies is refused when it is sent.
                    let _ = edit.apply(&mut shown);
                }
                Some(shown)
            }
            Stored::Loading | Stored::Failed(_) => None,
        };
    }

    /// Applies `edits` to the stored entry and saves the result with the
    /// stored version. An edit that no longer applies is dropped with a
    /// notice. Nothing is sent when nothing changes.
    fn send(&mut self, edits: Vec<Edit>, attempt: Attempt, worker: &Worker) {
        let Stored::Loaded(stored) = &self.stored else {
            return;
        };
        let expected_version = stored.version();
        let mut entry = stored.clone();
        let mut kept = Vec::with_capacity(edits.len());
        let mut refusals = Vec::new();
        for edit in edits {
            match edit.apply(&mut entry) {
                Ok(()) => kept.push(edit),
                Err(refusal) => refusals.push(refusal),
            }
        }
        for refusal in refusals {
            self.refuse(refusal);
        }
        if entry.version() == expected_version {
            return;
        }
        worker.send(Command::SaveDailyEntry {
            entry,
            expected_version,
        });
        self.save = Some(Save {
            edits: kept,
            attempt,
        });
    }

    fn refuse(&mut self, refusal: Refusal) {
        self.notice = Some(match refusal {
            Refusal::Limit => Notice::Limit,
            Refusal::WrongDay => Notice::WrongDay,
            Refusal::ReflectionChanged(text) => {
                self.reopen_field(text);
                Notice::ReflectionChanged
            }
        });
    }

    /// Drops `edits` with `notice`. A reflection the user wrote goes back
    /// into the field, so it is not lost.
    fn give_up(&mut self, edits: Vec<Edit>, notice: Notice) {
        for edit in edits {
            if let Edit::Reflect { to, .. } = edit {
                self.reopen_field(to);
            }
        }
        self.notice = Some(notice);
    }

    /// Opens the field with `text`, based on the stored reflection, so
    /// saving it again replaces the stored one.
    fn reopen_field(&mut self, text: String) {
        let from = match &self.stored {
            Stored::Loaded(stored) => stored.reflection().to_owned(),
            Stored::Loading | Stored::Failed(_) => String::new(),
        };
        self.field = Some(Field { text, from });
    }

    /// The strip of success Actions, in priority order, with done ones
    /// struck through. A success Action the Focus Zone does not list, such
    /// as one completed on an earlier day, has no row to name it, so the
    /// strip leaves it out.
    pub fn strip(&self, ui: &mut Ui, view: Option<&FocusView>) {
        Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.set_min_height(CHIP_HEIGHT);
                    ui.label(RichText::new(STRIP_HEADING).strong());
                    ui.add_space(4.0);
                    match (&self.stored, &self.shown) {
                        (Stored::Failed(message), _) => {
                            ui.label(
                                RichText::new(format!("Could not load today's entry. {message}"))
                                    .color(ERROR_COLOR),
                            );
                        }
                        (_, Some(entry)) => {
                            let rows = success_rows(entry, view);
                            if rows.is_empty() {
                                ui.label(RichText::new(NO_STARS).weak().italics());
                            }
                            ui.spacing_mut().item_spacing.x = CHIP_GAP;
                            for (index, (action, done)) in rows.iter().enumerate() {
                                let left = (rows.len() - index) as f32;
                                let share = (ui.available_width() - CHIP_GAP * (left - 1.0)) / left;
                                let title = action.title().as_str();
                                let name = done_name(title, *done);
                                success_chip(ui, title, *done, share, &STRIP_CHIP, &name);
                            }
                        }
                        (_, None) => pending_label(ui, "Loading…"),
                    }
                    if self.save.is_some() {
                        ui.add_space(4.0);
                        pending_label(ui, "Saving…");
                    }
                });
                if let Some(notice) = &self.notice {
                    let color = match notice {
                        Notice::Refused(_) => ERROR_COLOR,
                        Notice::Limit
                        | Notice::Stale
                        | Notice::ReflectionChanged
                        | Notice::WrongDay => ui.visuals().warn_fg_color,
                    };
                    ui.label(RichText::new(notice.text()).color(color));
                }
            });
    }

    /// **End of day** and the reflection, or the field that edits it. The
    /// field saves when it loses focus or on **Save**.
    pub fn end_of_day(&mut self, ui: &mut Ui, worker: &Worker) {
        let Some(shown) = &self.shown else {
            return;
        };
        let edit = match &mut self.field {
            None => {
                let open = ui
                    .horizontal(|ui| {
                        let open = ui.button("End of day").clicked();
                        let reflection = shown.reflection();
                        if reflection.is_empty() {
                            ui.label(RichText::new(REFLECTION_HINT).weak().italics());
                        } else {
                            let width = ui.available_width();
                            title_label(ui, RichText::new(reflection), width, Role::Label);
                        }
                        open
                    })
                    .inner;
                if open {
                    let reflection = shown.reflection().to_owned();
                    self.field = Some(Field {
                        text: reflection.clone(),
                        from: reflection,
                    });
                    ui.memory_mut(|m| m.request_focus(reflection_id()));
                }
                None
            }
            Some(field) => {
                let save = ui
                    .horizontal(|ui| {
                        ui.label(RichText::new("End of day").strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.button("Save").clicked()
                        })
                        .inner
                    })
                    .inner;
                let response = ui
                    .add(
                        TextEdit::multiline(&mut field.text)
                            .id(reflection_id())
                            .hint_text(REFLECTION_HINT)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    )
                    .accessible_name("Reflection");
                (save || response.lost_focus()).then(|| Edit::Reflect {
                    from: field.from.clone(),
                    to: field.text.clone(),
                })
            }
        };
        if let Some(edit) = edit {
            self.field = None;
            self.edit(edit, worker);
        }
    }
}

/// The listed Actions that are success Actions, each with whether it is
/// done, in priority order. Actions of one priority keep the list's order.
fn success_rows<'a>(entry: &DailyEntry, view: Option<&'a FocusView>) -> Vec<(&'a Action, bool)> {
    let Some(view) = view else {
        return Vec::new();
    };
    if entry.success().is_empty() {
        return Vec::new();
    }
    let open = view.open.iter().map(|(action, _)| (action, false));
    let done = view.completed_today.iter().map(|action| (action, true));
    let mut rows: Vec<_> = open
        .chain(done)
        .filter(|(action, _)| entry.success().contains(&action.id()))
        .collect();
    rows.sort_by_key(|(action, _)| action.priority());
    rows
}

/// What a screen reader calls a success Action: "<title>" or "<title>, done".
pub fn done_name(title: &str, done: bool) -> String {
    if done {
        format!("{title}, done")
    } else {
        title.to_owned()
    }
}

/// One success Action: a star and its title in a tinted chip at most
/// `max_width` wide, struck through when done. A screen reader hears `name`.
pub fn success_chip(
    ui: &mut Ui,
    title: &str,
    done: bool,
    max_width: f32,
    size: &ChipSize,
    name: &str,
) {
    let strength = if done { DONE_STRENGTH } else { 1.0 };
    let text_color = if done {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().strong_text_color()
    };
    let format = TextFormat {
        font_id: FontId::proportional(size.font),
        color: text_color,
        strikethrough: if done {
            Stroke::new(1.0, text_color)
        } else {
            Stroke::NONE
        },
        ..TextFormat::default()
    };
    let mut job = LayoutJob::single_section(title.to_owned(), format);
    let fixed = 2.0 * size.padding + size.star + CHIP_GAP;
    job.wrap = TextWrapping::truncate_at_width((max_width - fixed).clamp(0.0, CHIP_MAX_TEXT_WIDTH));
    let galley = ui.painter().layout_job(job);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + fixed, size.height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, STAR_COLOR.gamma_multiply(0.14 * strength));
        let star = Pos2::new(
            rect.left() + size.padding + size.star / 2.0,
            rect.center().y,
        );
        paint_star(
            painter,
            star,
            size.star / 2.0,
            STAR_COLOR.gamma_multiply(strength),
        );
        let text_left = rect.left() + size.padding + size.star + CHIP_GAP;
        let top = rect.center().y - galley.size().y / 2.0;
        let elided = galley.elided;
        painter.galley(Pos2::new(text_left, top), galley, text_color);
        if elided {
            response.on_hover_text(title);
        }
    }
}

/// The star on a row, named "Star <title>" or "Unstar <title>". It paints
/// itself, like the row's checkbox, to stay cheap on every visible row.
/// `strength` fades it on a completed row. Returns whether it was clicked.
pub fn star_button(ui: &mut Ui, on: bool, title: &str, strength: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(STAR_SIZE), Sense::click());
    response.widget_info(|| {
        let verb = if on { "Unstar" } else { "Star" };
        WidgetInfo::labeled(Role::Button, true, format!("{verb} {title}"))
    });
    if ui.is_rect_visible(rect) {
        let hot = response.hovered() || response.has_focus();
        let radius = STAR_SIZE / 2.0;
        if on {
            paint_star(
                ui.painter(),
                rect.center(),
                radius,
                STAR_COLOR.gamma_multiply(strength),
            );
        } else {
            let color = if hot {
                STAR_COLOR
            } else {
                ui.visuals().weak_text_color().gamma_multiply(strength)
            };
            paint_outline(ui.painter(), rect.center(), radius, color);
        }
    }
    response.clicked()
}

/// A filled five-pointed star of `radius` around `center`: a fan of
/// triangles from the center, edged by an anti-aliased outline.
fn paint_star(painter: &Painter, center: Pos2, radius: f32, fill: Color32) {
    let points = star_points(center, radius);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill);
    for point in &points {
        mesh.colored_vertex(*point, fill);
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::closed_line(points, Stroke::new(1.0, fill)));
}

fn paint_outline(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    painter.add(Shape::closed_line(
        star_points(center, radius - 0.5),
        Stroke::new(1.2, color),
    ));
}

/// The ten corners of a star with one point up, outer and inner in turn.
fn star_points(center: Pos2, radius: f32) -> Vec<Pos2> {
    const INNER: f32 = 0.45;
    // A star's points stand a little lower than its box's center.
    let center = center + vec2(0.0, radius * 0.08);
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { radius } else { radius * INNER };
            let angle = -FRAC_PI_2 + i as f32 * PI / 5.0;
            center + r * vec2(angle.cos(), angle.sin())
        })
        .collect()
}

fn reflection_id() -> Id {
    Id::unique("reflection")
}
