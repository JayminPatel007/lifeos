//! Notables where their items show: the marker after a Notable item's
//! title, the menu entry and the button that mark and unmark it, and the
//! note popup that marking opens. Every zone and Remembrance read the one
//! list here, so a mark made anywhere shows everywhere.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use domain::{Notable, NotableEntry, NotableId, NotableItem, NotableNote};
use egui::accesskit::Role;
use egui::{
    Color32, Context, Id, Key, LayerId, Mesh, Popup, PopupAnchor, Pos2, Rect, RectAlign, Response,
    RichText, Sense, Shape, TextEdit, Tooltip, Ui, Vec2, vec2,
};

use crate::widgets::{ERROR_COLOR, Titled, pending_label, row_title, tinted_row_button};
use crate::worker::{Command, Worker};

/// The marker's color: warm, and apart from the success star's gold.
pub const MARKER_COLOR: Color32 = Color32::from_rgb(232, 121, 160);
/// The space a marker takes after a title: a gap, then the spark.
const MARKER_SPACE: f32 = 18.0;
const HEADING_MARKER_SPACE: f32 = 26.0;
/// The spark's radius as a share of the space it sits in.
const MARKER_SHARE: f32 = 0.3;
const NOTE_FIELD_WIDTH: f32 = 280.0;
const MARK_NOTABLE: &str = "Mark notable…";
const UNMARK_NOTABLE: &str = "Unmark notable";

/// Every Notable as the server last listed them, and the marks, edits, and
/// unmarks on their way to it.
pub struct Notables {
    /// Newest first.
    entries: Vec<NotableEntry>,
    /// Where each item's Notable is in `entries`.
    by_item: HashMap<NotableItem, usize>,
    /// Why the last read failed, while no read has worked since.
    failed: Option<String>,
    /// Items whose Notable is changing. An item without an entry is at rest.
    changes: HashMap<NotableItem, Change>,
    /// The note popup, open for one item at a time.
    draft: Option<NoteDraft>,
}

/// Where a change to an item's Notable is.
enum Change {
    Sent(Request),
    /// The server stored it. The item stays pending until the list that
    /// shows it arrives.
    Stored(Request),
    Failed(String),
}

#[derive(Clone, Copy)]
enum Request {
    Mark,
    Edit,
    Unmark,
}

/// What the user is typing into the note popup.
struct NoteDraft {
    item: NotableItem,
    title: String,
    note: String,
    /// The control that opened it, which the popup hangs from.
    anchor: Rect,
    /// The pass it opened on, so the click that opened it does not close it.
    opened_on: u64,
    error: Option<String>,
}

/// What the user asked of an item's Notable.
pub enum NotableAsk {
    /// Open the note popup under `anchor` to mark the item titled `title`.
    Mark {
        item: NotableItem,
        title: String,
        anchor: Rect,
    },
    Unmark(NotableItem),
    Edit(NotableItem, NotableNote),
}

/// How an item's Notable control shows.
pub enum NotableState<'a> {
    AtRest(Option<&'a Notable>),
    /// A change is with the server. The text says which, such as "Marking…".
    Pending(&'static str),
    Failed(Option<&'a Notable>, &'a str),
}

impl Notables {
    /// Asks the server for every Notable right away.
    pub fn new(worker: &Worker) -> Self {
        worker.send(Command::ListNotables);
        Notables {
            entries: Vec::new(),
            by_item: HashMap::new(),
            failed: None,
            changes: HashMap::new(),
            draft: None,
        }
    }

    pub fn reload(&self, worker: &Worker) {
        worker.send(Command::ListNotables);
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if self.failed.is_some() {
            self.reload(worker);
        }
    }

    /// A failed read keeps the Notables already shown.
    pub fn listed(&mut self, result: Result<Vec<NotableEntry>, String>) {
        match result {
            Ok(entries) => {
                self.by_item = entries
                    .iter()
                    .enumerate()
                    .map(|(at, e)| (e.notable.item(), at))
                    .collect();
                self.entries = entries;
                self.failed = None;
                // The worker answers in order, so this list shows every
                // change the server stored.
                self.changes.retain(|_, c| !matches!(c, Change::Stored(_)));
            }
            Err(message) => self.failed = Some(message),
        }
    }

    /// Reads the Notables again either way: a mark refused as "Already
    /// Notable" means another client marked the item, which then shows.
    pub fn changed(&mut self, item: NotableItem, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => {
                if let Some(Change::Sent(request)) = self.changes.get(&item) {
                    let request = *request;
                    self.changes.insert(item, Change::Stored(request));
                }
            }
            Err(message) => {
                self.changes.insert(item, Change::Failed(message));
            }
        }
        self.reload(worker);
    }

    /// Newest first.
    pub fn entries(&self) -> &[NotableEntry] {
        &self.entries
    }

    /// Why the Notables could not be read, while none could.
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    pub fn of(&self, item: NotableItem) -> Option<&Notable> {
        let at = *self.by_item.get(&item)?;
        Some(&self.entries[at].notable)
    }

    pub fn state(&self, item: NotableItem) -> NotableState<'_> {
        let notable = self.of(item);
        match self.changes.get(&item) {
            None => NotableState::AtRest(notable),
            Some(Change::Sent(request) | Change::Stored(request)) => {
                NotableState::Pending(match request {
                    Request::Mark => "Marking…",
                    Request::Edit => "Saving…",
                    Request::Unmark => "Unmarking…",
                })
            }
            Some(Change::Failed(message)) => NotableState::Failed(notable, message),
        }
    }

    pub fn ask(&mut self, ask: NotableAsk, ctx: &Context, worker: &Worker) {
        match ask {
            NotableAsk::Mark {
                item,
                title,
                anchor,
            } => {
                self.changes.remove(&item);
                self.draft = Some(NoteDraft {
                    item,
                    title,
                    note: String::new(),
                    anchor,
                    opened_on: ctx.cumulative_pass_nr(),
                    error: None,
                });
                ctx.memory_mut(|m| m.request_focus(note_field_id()));
            }
            NotableAsk::Unmark(item) => {
                let Some(id) = self.of(item).map(Notable::id) else {
                    return;
                };
                self.send(
                    item,
                    Request::Unmark,
                    Command::UnmarkNotable { id, item },
                    worker,
                );
            }
            NotableAsk::Edit(item, note) => {
                let Some(id) = self.of(item).map(Notable::id) else {
                    return;
                };
                self.send(
                    item,
                    Request::Edit,
                    Command::EditNotable { id, item, note },
                    worker,
                );
            }
        }
    }

    fn send(&mut self, item: NotableItem, request: Request, command: Command, worker: &Worker) {
        self.changes.insert(item, Change::Sent(request));
        worker.send(command);
    }

    /// The note popup, if one is open, hanging from the control that opened
    /// it. Enter or **Mark** marks the item with the note, which may be
    /// empty. Escape, **Cancel**, or a click outside closes it.
    pub fn note_popup(&mut self, ctx: &Context, worker: &Worker, today: NaiveDate) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        let title = draft.title.as_str();
        let mut outcome = None;
        let shown = Popup::new(
            Id::unique("notable_note"),
            ctx.clone(),
            PopupAnchor::ParentRect(draft.anchor),
            LayerId::background(),
        )
        .open(true)
        .align(RectAlign::BOTTOM_END)
        .align_alternatives(&RectAlign::MENU_ALIGNS)
        .show(|ui| {
            ui.set_width(NOTE_FIELD_WIDTH);
            ui.label(RichText::new(title).strong());
            ui.label(
                RichText::new(format!("Joins {}'s Remembrance.", today.year()))
                    .size(12.5)
                    .weak(),
            );
            ui.add_space(4.0);
            let field = ui
                .add(
                    TextEdit::singleline(&mut draft.note)
                        .id(note_field_id())
                        .hint_text("Why it mattered (optional)")
                        .char_limit(NotableNote::MAX_CHARS)
                        .desired_width(NOTE_FIELD_WIDTH),
                )
                .accessible_name(format!("Why {title} mattered"));
            if field.changed() {
                draft.error = None;
            }
            if let Some(error) = &draft.error {
                ui.label(RichText::new(error.as_str()).color(ERROR_COLOR));
            }
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("Mark")
                        .accessible_name(format!("Mark {title} notable"))
                        .clicked()
                        || entered
                    {
                        outcome = Some(true);
                    }
                    if ui
                        .button("Cancel")
                        .accessible_name(format!("Cancel marking {title}"))
                        .clicked()
                    {
                        outcome = Some(false);
                    }
                });
            });
        });
        let escaped = ctx.input(|i| i.key_pressed(Key::Escape));
        let clicked_outside = ctx.cumulative_pass_nr() > draft.opened_on
            && ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|pos| {
                        shown
                            .as_ref()
                            .is_none_or(|shown| !shown.response.rect.contains(pos))
                    })
            });
        if escaped || clicked_outside {
            outcome = Some(false);
        }
        match outcome {
            Some(true) => match NotableNote::parse(&draft.note) {
                Err(e) => draft.error = Some(e.to_string()),
                Ok(note) => {
                    let item = draft.item;
                    self.draft = None;
                    let command = Command::MarkNotable {
                        id: NotableId::new(),
                        item,
                        today,
                        note,
                    };
                    self.send(item, Request::Mark, command, worker);
                }
            },
            Some(false) => self.draft = None,
            None => {}
        }
    }

    /// "Mark notable…" or "Unmark notable" in an open menu, such as a
    /// row's **Link…**, for the item titled `title`. `anchor` is the menu's
    /// button, which the note popup hangs from. Disabled while the item's
    /// Notable is changing.
    pub fn menu_entry(
        &self,
        ui: &mut Ui,
        item: NotableItem,
        title: &str,
        anchor: Rect,
    ) -> Option<NotableAsk> {
        let (marked, enabled) = match self.state(item) {
            NotableState::AtRest(notable) | NotableState::Failed(notable, _) => {
                (notable.is_some(), true)
            }
            NotableState::Pending(_) => (self.of(item).is_some(), false),
        };
        let text = if marked { UNMARK_NOTABLE } else { MARK_NOTABLE };
        if !ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
            return None;
        }
        Some(if marked {
            NotableAsk::Unmark(item)
        } else {
            NotableAsk::Mark {
                item,
                title: title.to_owned(),
                anchor,
            }
        })
    }

    /// A weak **Notable** text button for the item titled `title`, in the
    /// marker's color while the item is Notable, when a click unmarks it.
    /// While the item's Notable is changing, it says so instead. A screen
    /// reader hears "Mark <title> notable" or "Unmark <title>".
    pub fn button(&self, ui: &mut Ui, item: NotableItem, title: &str) -> Option<NotableAsk> {
        let notable = match self.state(item) {
            NotableState::Pending(text) => {
                pending_label(ui, text);
                return None;
            }
            NotableState::Failed(notable, message) => {
                ui.label(RichText::new(message).color(ERROR_COLOR));
                notable
            }
            NotableState::AtRest(notable) => notable,
        };
        let marked = notable.is_some();
        let tint = marked.then_some(MARKER_COLOR);
        let response = tinted_row_button(ui, "Notable", tint, || {
            if marked {
                format!("Unmark {title}")
            } else {
                format!("Mark {title} notable…")
            }
        });
        if !response.clicked() {
            return None;
        }
        Some(if marked {
            NotableAsk::Unmark(item)
        } else {
            NotableAsk::Mark {
                item,
                title: title.to_owned(),
                anchor: response.rect,
            }
        })
    }
}

/// A row's title, with the title's `note` after it if any, like
/// `row_title`, and the marker right after the title while `notable`.
pub fn marked_title(
    ui: &mut Ui,
    title: RichText,
    note: Option<&str>,
    width: f32,
    role: Role,
    notable: Option<&Notable>,
) {
    let Some(notable) = notable else {
        row_title(ui, title, note, width, role, 0.0);
        return;
    };
    let titled = row_title(ui, title, note, width, role, MARKER_SPACE);
    marker(ui, &titled, notable);
}

/// The marker after a page's `heading`, such as a Person's name, a size up
/// from a row's, while `notable`.
pub fn heading_marker(ui: &mut Ui, heading: &Response, notable: Option<&Notable>) {
    let Some(notable) = notable else {
        return;
    };
    // The layout's spacing already sits between the heading and this space.
    let width = HEADING_MARKER_SPACE - ui.spacing().item_spacing.x;
    ui.allocate_exact_size(vec2(width, heading.rect.height()), Sense::hover());
    let titled = Titled {
        id: heading.id,
        title_end: heading.rect.right_center(),
    };
    paint_marker(ui, &titled, notable, HEADING_MARKER_SPACE);
}

/// The marker after a title: a small painted four-pointed spark. Hovering
/// it shows the note and the day it was marked, and a screen reader hears
/// the same as the title's description. It is painted, not a widget, so a
/// long list pays only for the shape.
fn marker(ui: &Ui, titled: &Titled, notable: &Notable) {
    paint_marker(ui, titled, notable, MARKER_SPACE);
}

/// The marker centered in `space` after the title.
fn paint_marker(ui: &Ui, titled: &Titled, notable: &Notable, space: f32) {
    // Right of center, so the gap before the spark is wider than after it.
    let center = titled.title_end + vec2(space * 0.58, 0.0);
    let rect = Rect::from_center_size(center, Vec2::splat(space));
    if !ui.is_rect_visible(rect) {
        return;
    }
    paint_spark(ui, center, space * MARKER_SHARE, MARKER_COLOR);
    ui.ctx()
        .accesskit_node_builder(titled.id, |node| node.set_description(describe(notable)));
    if ui.rect_contains_pointer(rect) {
        Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            titled.id.with("notable"),
            PopupAnchor::ParentRect(rect),
        )
        .show(|ui| {
            ui.label(RichText::new(marked_on(notable)).strong());
            if !notable.note().as_str().is_empty() {
                ui.label(notable.note().as_str());
            }
        });
    }
}

/// "Notable since 11 Jan 2027: <note>", or without the note when it has none.
fn describe(notable: &Notable) -> String {
    match notable.note().as_str() {
        "" => marked_on(notable),
        note => format!("{}: {note}", marked_on(notable)),
    }
}

fn marked_on(notable: &Notable) -> String {
    format!("Notable since {}", notable.marked_on().format("%-d %b %Y"))
}

/// A filled four-pointed spark of `radius` around `center`: long points up,
/// down, left, and right, with a narrow waist between them.
pub fn paint_spark(ui: &Ui, center: Pos2, radius: f32, fill: Color32) {
    const WAIST: f32 = 0.34;
    let points: Vec<Pos2> = (0..8)
        .map(|i| {
            let angle = std::f32::consts::FRAC_PI_4 * i as f32;
            let r = if i % 2 == 0 { radius } else { radius * WAIST };
            center + r * vec2(angle.sin(), -angle.cos())
        })
        .collect();
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill);
    for point in &points {
        mesh.colored_vertex(*point, fill);
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    let painter = ui.painter();
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::closed_line(points, egui::Stroke::new(0.8, fill)));
}

fn note_field_id() -> Id {
    Id::unique("notable_note_field")
}
