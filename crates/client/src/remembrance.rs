//! Remembrance: one year's Notables, grouped by kind, newest first, each
//! with the day it was marked and its note, which can be edited in its row.

use chrono::NaiveDate;
use domain::{NotableEntry, NotableItem, NotableKind, NotableNote, Year};
use egui::accesskit::Role;
use egui::{
    Align, Align2, FontId, Key, Layout, Rect, RichText, ScrollArea, Sense, TextEdit, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

use crate::notables::{NotableAsk, NotableState, Notables};
use crate::widgets::{
    ERROR_COLOR, fitted_label, pending_label, row_button, row_button_space, title_label, weak_note,
};

/// A row with its title alone, and one with its note under the title.
const ROW_HEIGHT: f32 = 36.0;
const ROW_WITH_NOTE_HEIGHT: f32 = 56.0;
const LINE_HEIGHT: f32 = 22.0;
/// Space inside a row at either end.
const ROW_PADDING: f32 = 10.0;
const SECTION_GAP: f32 = 14.0;
const TITLE_SIZE: f32 = 15.0;
const NOTE_SIZE: f32 = 14.0;
/// Fits "Marked 30 Sep" so every row's day lines up.
const MARKED_WIDTH: f32 = 96.0;
const YEAR_WIDTH: f32 = 52.0;
const ARROW_WIDTH: f32 = 26.0;

pub struct Remembrance {
    year: Year,
    /// The note open in its row, one at a time.
    editing: Option<NoteEdit>,
}

/// What the user is typing over a Notable's note.
struct NoteEdit {
    item: NotableItem,
    text: String,
    error: Option<String>,
}

/// What the user asked of the section this frame.
enum Event {
    Year(Year),
    OpenNote(NotableItem, String),
    CancelNote,
    SaveNote,
    Unmark(NotableItem),
}

impl Remembrance {
    /// Opens on `today`'s year.
    pub fn new(today: NaiveDate) -> Self {
        Remembrance {
            year: Year::of(today),
            editing: None,
        }
    }

    pub fn show(&mut self, year: Year) {
        self.year = year;
        self.editing = None;
    }

    /// Returns what the user asked of a Notable.
    pub fn ui(&mut self, ui: &mut Ui, notables: &Notables, today: NaiveDate) -> Option<NotableAsk> {
        let mut events = Vec::new();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("What you marked Notable, to reflect on in your reviews.").weak(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(year) = year_switcher(ui, self.year, Year::of(today)) {
                    events.push(Event::Year(year));
                }
            });
        });
        ui.add_space(6.0);
        ui.separator();
        if let Some(message) = notables.failure()
            && notables.entries().is_empty()
        {
            ui.label(
                RichText::new(format!("Could not load the Notables. {message}")).color(ERROR_COLOR),
            );
        }
        let year = self.year;
        let in_year = |kind: NotableKind| {
            notables
                .entries()
                .iter()
                .filter(move |e| e.notable.year() == year && e.notable.item().kind() == kind)
        };
        if NotableKind::ALL
            .iter()
            .all(|k| in_year(*k).next().is_none())
        {
            if notables.failure().is_none() {
                empty_year(ui, year);
            }
        } else {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for kind in NotableKind::ALL {
                    let count = in_year(kind).count();
                    if count == 0 {
                        continue;
                    }
                    heading(ui, kind_name(kind), count);
                    for entry in in_year(kind) {
                        let item = entry.notable.item();
                        let editing = self.editing.as_mut().filter(|e| e.item == item);
                        if let Some(event) = row(ui, entry, notables.state(item), editing) {
                            events.push(event);
                        }
                    }
                }
                ui.add_space(SECTION_GAP);
            });
        }
        let mut asked = None;
        for event in events {
            match event {
                Event::Year(year) => self.show(year),
                Event::OpenNote(item, text) => {
                    self.editing = Some(NoteEdit {
                        item,
                        text,
                        error: None,
                    });
                    ui.memory_mut(|m| m.request_focus(note_field_id()));
                }
                Event::CancelNote => self.editing = None,
                Event::SaveNote => {
                    let Some(edit) = &mut self.editing else {
                        continue;
                    };
                    match NotableNote::parse(&edit.text) {
                        Err(e) => edit.error = Some(e.to_string()),
                        Ok(note) => {
                            asked = Some(NotableAsk::Edit(edit.item, note));
                            self.editing = None;
                        }
                    }
                }
                Event::Unmark(item) => asked = Some(NotableAsk::Unmark(item)),
            }
        }
        asked
    }
}

/// "‹ 2027 ›". There is no year after today's, since a Notable belongs to
/// the day it is marked, so › fades there. Returns the year the user moved
/// to.
fn year_switcher(ui: &mut Ui, year: Year, this_year: Year) -> Option<Year> {
    let next = Year::new(year.get() + 1)
        .ok()
        .filter(|next| next.get() <= this_year.get());
    let previous = Year::new(year.get() - 1).ok();
    // Right to left.
    let mut chosen = arrow(ui, "›", next);
    let (rect, response) = ui.allocate_exact_size(
        vec2(YEAR_WIDTH, ui.spacing().interact_size.y),
        Sense::hover(),
    );
    let text = year.get().to_string();
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &text));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        &text,
        FontId::proportional(16.0),
        ui.visuals().strong_text_color(),
    );
    if let Some(year) = arrow(ui, "‹", previous) {
        chosen = Some(year);
    }
    chosen
}

/// One of the year switcher's arrows, named "Show <year>", or faded with
/// no name when there is no `to`. Returns `to` once clicked.
fn arrow(ui: &mut Ui, text: &str, to: Option<Year>) -> Option<Year> {
    let Some(to) = to else {
        let size = vec2(ARROW_WIDTH, ui.spacing().interact_size.y);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let color = ui.visuals().weak_text_color().gamma_multiply(0.4);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            arrow_font(),
            color,
        );
        return None;
    };
    let size = vec2(ARROW_WIDTH, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Show {}", to.get())));
    let visuals = ui.style().interact(&response);
    let color = if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
        visuals.text_color()
    } else {
        ui.visuals().text_color()
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        arrow_font(),
        color,
    );
    response.clicked().then_some(to)
}

fn arrow_font() -> FontId {
    FontId::proportional(20.0)
}

fn empty_year(ui: &mut Ui, year: Year) {
    ui.add_space(14.0);
    ui.label(RichText::new(format!("Nothing marked Notable in {}.", year.get())).size(15.0));
    ui.add_space(2.0);
    ui.label(
        RichText::new(
            "Mark an Action, Goal, Project, NeuroBit, or Person as Notable when it matters, \
             and it gathers here.",
        )
        .weak(),
    );
}

/// "Actions" with its count in weak text after it.
fn heading(ui: &mut Ui, text: &str, count: usize) {
    ui.add_space(SECTION_GAP);
    ui.horizontal(|ui| {
        fitted_label(ui, RichText::new(text).size(15.5).strong(), Role::Heading);
        fitted_label(ui, RichText::new(count.to_string()).weak(), Role::Label);
    });
    ui.add_space(4.0);
}

/// One Notable: its title with the marker, the day it was marked, **Edit
/// note** or **Add note**, and **Unmark**, with its note under the title.
/// While `editing`, the note is a field with **Save** and **Cancel**. A row
/// scrolled out of view takes its space without being laid out.
fn row(
    ui: &mut Ui,
    entry: &NotableEntry,
    state: NotableState<'_>,
    editing: Option<&mut NoteEdit>,
) -> Option<Event> {
    let notable = &entry.notable;
    let note = notable.note().as_str();
    let height = if editing.is_some() || !note.is_empty() {
        ROW_WITH_NOTE_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let size = vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let item = notable.item();
    let title = entry.title.as_str();
    let mut asked = None;
    let first = Rect::from_min_size(
        pos2(rect.left() + ROW_PADDING, rect.top() + 4.0),
        vec2(
            rect.width() - 2.0 * ROW_PADDING,
            if height == ROW_HEIGHT {
                height - 8.0
            } else {
                LINE_HEIGHT + 4.0
            },
        ),
    );
    let mut top = ui.new_child(
        UiBuilder::new()
            .max_rect(first)
            .layout(Layout::right_to_left(Align::Center)),
    );
    match state {
        NotableState::Pending(text) => pending_label(&mut top, text),
        NotableState::AtRest(_) | NotableState::Failed(..) => {
            if row_button(&mut top, "Unmark", || format!("Unmark {title}")).clicked() {
                asked = Some(Event::Unmark(item));
            }
            let (text, name) = if note.is_empty() {
                ("Add note", format!("Add a note to {title}"))
            } else {
                ("Edit note", format!("Edit the note on {title}"))
            };
            // An open note keeps its button's space, so the day stays in line.
            if editing.is_some() {
                row_button_space(&mut top, text);
            } else if row_button(&mut top, text, || name.clone()).clicked() {
                asked = Some(Event::OpenNote(item, note.to_owned()));
            }
            if let NotableState::Failed(_, message) = state {
                top.label(RichText::new(message).color(ERROR_COLOR));
            }
        }
    }
    top.add_space(8.0);
    let marked = format!("Marked {}", notable.marked_on().format("%-d %b"));
    top.allocate_ui_with_layout(
        vec2(MARKED_WIDTH, top.available_height()),
        Layout::left_to_right(Align::Center),
        |ui| weak_note(ui, marked),
    );
    let width = top.available_width();
    top.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let text = RichText::new(title).size(TITLE_SIZE).strong();
        title_label(ui, text, width, Role::ListItem);
    });
    if height == ROW_HEIGHT {
        return asked;
    }
    let second = Rect::from_min_max(
        pos2(first.left(), first.bottom()),
        pos2(first.right(), rect.bottom() - 4.0),
    );
    let mut under = ui.new_child(
        UiBuilder::new()
            .max_rect(second)
            .layout(Layout::right_to_left(Align::Center)),
    );
    match editing {
        None => {
            let width = under.available_width();
            under.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = RichText::new(note).size(NOTE_SIZE).weak().italics();
                title_label(ui, text, width, Role::Label);
            });
        }
        Some(edit) => {
            let cancel = row_button(&mut under, "Cancel", || {
                format!("Cancel editing the note on {title}")
            })
            .clicked();
            let save =
                row_button(&mut under, "Save", || format!("Save the note on {title}")).clicked();
            if let Some(error) = &edit.error {
                under.label(RichText::new(error.as_str()).color(ERROR_COLOR));
            }
            let field = under
                .add(
                    TextEdit::singleline(&mut edit.text)
                        .id(note_field_id())
                        .hint_text("Why it mattered")
                        .char_limit(NotableNote::MAX_CHARS)
                        .desired_width(under.available_width()),
                )
                .accessible_name(format!("Note on {title}"));
            if field.changed() {
                edit.error = None;
            }
            let entered = field.lost_focus() && under.input(|i| i.key_pressed(Key::Enter));
            let escaped = field.lost_focus() && under.input(|i| i.key_pressed(Key::Escape));
            if cancel || escaped {
                asked = Some(Event::CancelNote);
            } else if save || entered {
                asked = Some(Event::SaveNote);
            }
        }
    }
    asked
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

fn note_field_id() -> egui::Id {
    egui::Id::unique("remembrance_note")
}
