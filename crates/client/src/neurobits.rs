//! The NeuroBits section of the Knowledge tab: a kind filter, Media as a
//! pipeline of three columns with a move control on each card, Notes and
//! Documents as plain lists, and the New NeuroBit form.

use std::collections::BTreeSet;
use std::mem;

use domain::{
    MediaStage, NeuroBit, NeuroBitError, NeuroBitId, NeuroBitSegment, Rating, Title, Topic,
    TopicId, TopicSet, Url,
};
use egui::accesskit::Role;
use egui::{
    Align, Align2, Color32, FontId, Frame, Hyperlink, Id, Key, Layout, Margin, Response, RichText,
    Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, vec2,
};

use crate::aspiration_dashboard::{ACTIVE_COLOR, COMPLETED_COLOR};
use crate::daily_entry::{STAR_COLOR, paint_outline, paint_star};
use crate::versioned::{Draft, Edit, Effect, Why};
use crate::widgets::{
    ERROR_COLOR, PillStyle, SEGMENT_HEIGHT, fitted_label, pending_label, pill, row_button,
    segmented, title_label, title_with_note,
};
use crate::worker::{Command, SaveError, Worker};

const COLUMN_GAP: f32 = 12.0;
const CARD_GAP: f32 = 8.0;
const LIST_ROW_HEIGHT: f32 = 34.0;
/// Space inside a list row at either end.
const ROW_PADDING: f32 = 10.0;
/// The side of a star you can click, and of one that only shows a rating.
const STAR_SIDE: f32 = 15.0;
const SMALL_STAR_SIDE: f32 = 12.0;
const STAR_GAP: f32 = 3.0;
/// Fits "Topics" beside the New NeuroBit form's fields.
const FORM_LABEL_WIDTH: f32 = 52.0;
const CHIP_HEIGHT: f32 = 22.0;
const PLAN_COLOR: Color32 = Color32::from_rgb(130, 150, 175);
const SEGMENTS: [NeuroBitSegment; 3] = [
    NeuroBitSegment::Media,
    NeuroBitSegment::Note,
    NeuroBitSegment::Document,
];

/// Every NeuroBit as the server last listed it, each with the moves and
/// ratings the user made on their way there.
pub struct NeuroBits {
    list: Listing,
    /// `None` shows every kind.
    filter: Option<NeuroBitSegment>,
    /// NeuroBits sent to the server that no list from it contains yet.
    saving: Vec<NeuroBit>,
    form: Option<NewForm>,
    /// Why the last move or rating was not saved.
    notice: Option<Notice>,
}

enum Listing {
    Loading,
    /// In the server's order: by title, then creation.
    Loaded(Vec<Card>),
    Failed(String),
}

/// One NeuroBit with the user's moves and ratings on top. It is always
/// loaded, so it always shows a NeuroBit.
type Card = Draft<NeuroBit, BitEdit>;

/// A change the user made on a card, applied with the domain's rules.
#[derive(Clone)]
pub enum BitEdit {
    Move(MediaStage),
    Rate(Rating),
}

impl Edit<NeuroBit> for BitEdit {
    type Refusal = NeuroBitError;

    fn apply(&self, bit: &mut NeuroBit) -> Result<(), NeuroBitError> {
        match *self {
            BitEdit::Move(stage) => bit.advance(stage),
            BitEdit::Rate(rating) => bit.rate(rating),
        }
    }
}

struct Notice {
    text: String,
    error: bool,
}

/// What the user is typing into the New NeuroBit form.
struct NewForm {
    segment: NeuroBitSegment,
    title: String,
    url: String,
    body: String,
    topics: BTreeSet<TopicId>,
    error: Option<String>,
}

/// What the user asked of the section this frame.
enum Event {
    Filter(Option<NeuroBitSegment>),
    OpenForm,
    CloseForm,
    Submit,
    Edit(NeuroBitId, BitEdit),
}

impl NeuroBits {
    /// Asks the server for the NeuroBits right away.
    pub fn new(worker: &Worker) -> Self {
        worker.send(Command::ListNeuroBits);
        NeuroBits {
            list: Listing::Loading,
            filter: None,
            saving: Vec::new(),
            form: None,
            notice: None,
        }
    }

    pub fn reload(&self, worker: &Worker) {
        worker.send(Command::ListNeuroBits);
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if let Listing::Failed(_) = self.list {
            self.reload(worker);
        }
    }

    /// Each card keeps its edits and reads the NeuroBit the server sent, so
    /// a save that went stale is applied again to the newer NeuroBit.
    pub fn listed(&mut self, result: Result<Vec<NeuroBit>, String>, worker: &Worker) {
        let mut cards = match mem::replace(&mut self.list, Listing::Loading) {
            Listing::Loaded(cards) => cards,
            Listing::Loading | Listing::Failed(_) => Vec::new(),
        };
        match result {
            Ok(bits) => {
                self.saving
                    .retain(|s| !bits.iter().any(|b| b.id() == s.id()));
                let mut listed = Vec::with_capacity(bits.len());
                for bit in bits {
                    let card = match cards.iter().position(|c| card_id(c) == Some(bit.id())) {
                        Some(at) => {
                            let mut card = cards.swap_remove(at);
                            let effects = card.read(Ok(bit));
                            self.notify(run(effects, &card, worker));
                            card
                        }
                        None => Draft::loaded(bit),
                    };
                    listed.push(card);
                }
                self.list = Listing::Loaded(listed);
            }
            Err(message) if cards.is_empty() => self.list = Listing::Failed(message),
            Err(message) => {
                for card in &mut cards {
                    let effects = card.read(Err(message.clone()));
                    self.notify(run(effects, card, worker));
                }
                self.list = Listing::Loaded(cards);
            }
        }
    }

    pub fn created(&mut self, id: NeuroBitId, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => self.reload(worker),
            Err(message) => {
                let Some(at) = self.saving.iter().position(|b| b.id() == id) else {
                    return;
                };
                let failed = self.saving.remove(at);
                if self.form.is_none() {
                    self.form = Some(NewForm::refill(&failed));
                }
                if let Some(form) = &mut self.form {
                    form.error = Some(message);
                }
            }
        }
    }

    pub fn saved(&mut self, id: NeuroBitId, result: Result<NeuroBit, SaveError>, worker: &Worker) {
        let Listing::Loaded(cards) = &mut self.list else {
            return;
        };
        let Some(card) = cards.iter_mut().find(|c| card_id(c) == Some(id)) else {
            return;
        };
        let effects = card.saved(result);
        let notice = run(effects, card, worker);
        self.notify(notice);
    }

    /// Shows why an edit was not saved, if one was dropped.
    fn notify(&mut self, notice: Option<Notice>) {
        if notice.is_some() {
            self.notice = notice;
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker, topics: &[Topic]) {
        let mut events = Vec::new();
        ui.horizontal(|ui| {
            let filters = [
                (None, "All"),
                (Some(NeuroBitSegment::Media), "Media"),
                (Some(NeuroBitSegment::Note), "Notes"),
                (Some(NeuroBitSegment::Document), "Documents"),
            ];
            let chosen = segmented(ui, &filters, self.filter, Role::RadioButton, |label| {
                format!("Show {label}")
            });
            if let Some(filter) = chosen {
                events.push(Event::Filter(filter));
            }
            if self.form.is_none() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("New NeuroBit").clicked() {
                        events.push(Event::OpenForm);
                    }
                });
            }
        });
        if let Some(notice) = &self.notice {
            let color = if notice.error {
                ERROR_COLOR
            } else {
                ui.visuals().warn_fg_color
            };
            ui.add_space(6.0);
            ui.label(RichText::new(&notice.text).color(color));
        }
        ui.add_space(10.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if let Some(form) = &mut self.form {
                    form.ui(ui, topics, &mut events);
                    ui.add_space(14.0);
                }
                self.content(ui, &mut events);
            });
        for event in events {
            self.handle(event, ui, worker);
        }
    }

    fn handle(&mut self, event: Event, ui: &Ui, worker: &Worker) {
        match event {
            Event::Filter(filter) => self.filter = filter,
            Event::OpenForm => {
                self.form = Some(NewForm::new(self.filter.unwrap_or(NeuroBitSegment::Media)));
                ui.memory_mut(|m| m.request_focus(title_field_id()));
            }
            Event::CloseForm => self.form = None,
            Event::Submit => {
                let Some(form) = &mut self.form else {
                    return;
                };
                if let Some(bit) = form.parse() {
                    self.saving.push(bit.clone());
                    worker.send(Command::CreateNeuroBit(bit));
                    self.form = None;
                }
            }
            Event::Edit(id, edit) => {
                self.notice = None;
                let Listing::Loaded(cards) = &mut self.list else {
                    return;
                };
                let Some(card) = cards.iter_mut().find(|c| card_id(c) == Some(id)) else {
                    return;
                };
                let effects = card.edit(edit);
                let notice = run(effects, card, worker);
                self.notify(notice);
            }
        }
    }

    fn content(&self, ui: &mut Ui, events: &mut Vec<Event>) {
        let cards: &[Card] = match &self.list {
            Listing::Loading => return,
            Listing::Loaded(cards) => cards,
            Listing::Failed(message) => {
                ui.label(
                    RichText::new(format!("Could not load the NeuroBits. {message}"))
                        .color(ERROR_COLOR),
                );
                return;
            }
        };
        let of = |segment: NeuroBitSegment| Kind {
            cards: cards
                .iter()
                .filter(|c| c.shown().is_some_and(|b| b.kind().segment() == segment))
                .collect(),
            saving: self
                .saving
                .iter()
                .filter(|b| b.kind().segment() == segment)
                .collect(),
        };
        match self.filter {
            Some(NeuroBitSegment::Media) => pipeline(ui, &of(NeuroBitSegment::Media), events),
            Some(segment) => {
                let kind = of(segment);
                if kind.is_empty() {
                    ui.label(RichText::new(format!("No {} yet.", segment_name(segment))).weak());
                }
                plain_list(ui, &kind);
            }
            None => {
                let kinds = SEGMENTS.map(|segment| (segment, of(segment)));
                if kinds.iter().all(|(_, kind)| kind.is_empty()) {
                    ui.label(
                        RichText::new("No NeuroBits yet. Add the first with New NeuroBit.").weak(),
                    );
                    return;
                }
                let mut first = true;
                for (segment, kind) in &kinds {
                    if kind.is_empty() {
                        continue;
                    }
                    if !first {
                        ui.add_space(18.0);
                    }
                    first = false;
                    let heading = RichText::new(segment_name(*segment)).size(15.5).strong();
                    fitted_label(ui, heading, Role::Heading);
                    ui.add_space(8.0);
                    match segment {
                        NeuroBitSegment::Media => pipeline(ui, kind, events),
                        NeuroBitSegment::Note | NeuroBitSegment::Document => plain_list(ui, kind),
                    }
                }
            }
        }
    }
}

/// Sends what `card`'s effects ask for, and returns why an edit was
/// dropped, if one was.
fn run(effects: Vec<Effect<NeuroBit, BitEdit>>, card: &Card, worker: &Worker) -> Option<Notice> {
    let title = card.shown().map_or("", |b| b.title().as_str());
    let mut notice = None;
    for effect in effects {
        match effect {
            Effect::Save {
                next,
                expected_version,
            } => worker.send(Command::SaveNeuroBit {
                bit: next,
                expected_version,
            }),
            Effect::Read => worker.send(Command::ListNeuroBits),
            Effect::Dropped(edit, why) => {
                let what = match edit {
                    BitEdit::Move(_) => "the move",
                    BitEdit::Rate(_) => "the rating",
                };
                notice = Some(match why {
                    Why::Refused(e) => Notice {
                        text: format!("{title}: {e}, so {what} was not saved."),
                        error: false,
                    },
                    Why::Stale => Notice {
                        text: format!("Someone else changed {title}, so {what} was not saved."),
                        error: false,
                    },
                    Why::Failed(message) => Notice {
                        text: message,
                        error: true,
                    },
                });
            }
        }
    }
    notice
}

/// The NeuroBits of one kind that show.
struct Kind<'a> {
    cards: Vec<&'a Card>,
    saving: Vec<&'a NeuroBit>,
}

impl Kind<'_> {
    fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.saving.is_empty()
    }
}

/// Media as three columns, Plan, Viewing, and Completed, each card under
/// the stage it shows.
fn pipeline(ui: &mut Ui, media: &Kind<'_>, events: &mut Vec<Event>) {
    let width = (ui.available_width() - 2.0 * COLUMN_GAP) / 3.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = COLUMN_GAP;
        for stage in MediaStage::ALL {
            ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = CARD_GAP;
                let cards: Vec<&Card> = media
                    .cards
                    .iter()
                    .copied()
                    .filter(|c| c.shown().and_then(|b| b.kind().stage()) == Some(stage))
                    .collect();
                let saving: &[&NeuroBit] = if stage == MediaStage::Plan {
                    &media.saving
                } else {
                    &[]
                };
                column_header(ui, stage, cards.len() + saving.len());
                for card in &cards {
                    if let Some(event) = media_card(ui, card) {
                        events.push(event);
                    }
                }
                for bit in saving {
                    saving_card(ui, bit);
                }
                if cards.is_empty() && saving.is_empty() {
                    empty_column(ui, stage);
                }
            });
        }
    });
}

/// "Viewing  1" over a line in the stage's color.
fn column_header(ui: &mut Ui, stage: MediaStage, count: usize) {
    let (name, color) = stage_look(stage);
    let size = vec2(ui.available_width(), 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, name));
    let painter = ui.painter();
    let visuals = ui.visuals();
    let name_galley = painter.layout_no_wrap(
        name.to_owned(),
        FontId::proportional(14.0),
        visuals.strong_text_color(),
    );
    let name_width = name_galley.size().x;
    painter.galley(
        rect.left_top() + vec2(2.0, 2.0),
        name_galley,
        visuals.strong_text_color(),
    );
    painter.text(
        rect.left_top() + vec2(name_width + 10.0, 3.0),
        Align2::LEFT_TOP,
        count.to_string(),
        FontId::proportional(13.0),
        visuals.weak_text_color(),
    );
    painter.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(2.0, color));
}

/// A faint box where a column has no cards, so the three columns read as
/// one pipeline.
fn empty_column(ui: &mut Ui, stage: MediaStage) {
    let text = match stage {
        MediaStage::Plan => "Nothing planned",
        MediaStage::Viewing => "Nothing in progress",
        MediaStage::Completed => "Nothing finished yet",
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let visuals = ui.visuals();
    ui.painter().rect_stroke(
        rect,
        6.0,
        visuals.widgets.noninteractive.bg_stroke,
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(13.0),
        visuals.weak_text_color(),
    );
}

fn card_frame(ui: &Ui) -> Frame {
    Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(6)
        .inner_margin(Margin::symmetric(10, 8))
}

/// One piece of Media: its title, where it lives, and the moves its stage
/// allows. A Completed card shows its rating as stars to click. Returns
/// what the user asked of it.
fn media_card(ui: &mut Ui, card: &Card) -> Option<Event> {
    let bit = card.shown()?;
    let stage = bit.kind().stage()?;
    let title = bit.title().as_str();
    let mut asked = None;
    card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        let width = ui.available_width();
        title_label(
            ui,
            RichText::new(title).size(14.5).strong(),
            width,
            Role::ListItem,
        );
        if let Some(url) = bit.url() {
            link(ui, url);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if stage == MediaStage::Completed
                && let Some(rating) = rating_stars(ui, title, bit.kind().rating())
            {
                asked = Some(Event::Edit(bit.id(), BitEdit::Rate(rating)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if card.is_saving() {
                    pending_label(ui, "Saving…");
                    return;
                }
                // Right to left, so the first move ends up leftmost.
                for to in stage.allowed_next().rev() {
                    let verb = move_verb(stage, to);
                    if row_button(ui, verb, || format!("{verb} {title}")).clicked() {
                        asked = Some(Event::Edit(bit.id(), BitEdit::Move(to)));
                    }
                }
            });
        });
    });
    asked
}

/// A NeuroBit sent to the server and not yet in a list from it.
fn saving_card(ui: &mut Ui, bit: &NeuroBit) {
    card_frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let width = ui.available_width();
        title_label(
            ui,
            RichText::new(bit.title().as_str()).size(14.5).weak(),
            width,
            Role::ListItem,
        );
        pending_label(ui, "Saving…");
    });
}

/// Notes or Documents, one row each: the title, then a Note's first line
/// or a Document's link.
fn plain_list(ui: &mut Ui, kind: &Kind<'_>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    let top = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), top, line);
    for card in &kind.cards {
        if let Some(bit) = card.shown() {
            list_row(ui, bit, false);
        }
    }
    for bit in &kind.saving {
        list_row(ui, bit, true);
    }
}

fn list_row(ui: &mut Ui, bit: &NeuroBit, saving: bool) {
    let size = vec2(ui.available_width(), LIST_ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(ROW_PADDING, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    if saving {
        pending_label(&mut row, "Saving…");
    } else if let Some(url) = bit.url() {
        link(&mut row, url);
    }
    row.add_space(12.0);
    let width = row.available_width();
    let title = RichText::new(bit.title().as_str()).size(14.5);
    let title = if saving { title.weak() } else { title.strong() };
    let first_line = bit.body().lines().find(|l| !l.trim().is_empty());
    row.with_layout(
        Layout::left_to_right(Align::Center),
        |ui| match first_line {
            Some(line) => title_with_note(ui, title, line.trim(), width, Role::ListItem),
            None => title_label(ui, title, width, Role::ListItem),
        },
    );
}

/// Where a URL points, such as "example.com", as a link that opens it.
fn link(ui: &mut Ui, url: &Url) -> Response {
    let text = RichText::new(host(url.as_str())).size(12.5);
    ui.add(Hyperlink::from_label_and_url(text, url.as_str()).open_in_new_tab(true))
}

/// The host of an http or https URL, without "www.".
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// The button that moves Media from `from` to `to`.
fn move_verb(from: MediaStage, to: MediaStage) -> &'static str {
    match (from, to) {
        (MediaStage::Completed, MediaStage::Viewing) => "Rewatch",
        (_, MediaStage::Viewing) => "Start",
        (_, MediaStage::Completed) => "Complete",
        // Nothing returns to Plan, so no button offers it.
        (_, MediaStage::Plan) => "Plan",
    }
}

/// Five stars that show `rating`, and preview another under the pointer.
/// Each is a radio button named "Rate <title> <n> stars", selected when it
/// is the rating. Returns the rating clicked.
pub fn rating_stars(ui: &mut Ui, title: &str, rating: Option<Rating>) -> Option<Rating> {
    let current = rating.map_or(0, Rating::get);
    let stars: Vec<Response> = (Rating::MIN..=Rating::MAX)
        .map(|n| {
            let (_, response) =
                ui.allocate_exact_size(Vec2::splat(STAR_SIDE + STAR_GAP), Sense::click());
            response.widget_info(|| {
                let stars = if n == 1 { "star" } else { "stars" };
                WidgetInfo::selected(
                    Role::RadioButton,
                    true,
                    n == current,
                    format!("Rate {title} {n} {stars}"),
                )
            });
            response
        })
        .collect();
    let hovered = stars.iter().position(|r| r.hovered() || r.has_focus());
    let shown = hovered.map_or(current, |i| i as u8 + 1);
    let weak = ui.visuals().weak_text_color();
    let mut clicked = None;
    for (n, response) in (Rating::MIN..=Rating::MAX).zip(&stars) {
        let center = response.rect.center();
        let radius = STAR_SIDE / 2.0;
        if n <= shown {
            let fill = if hovered.is_some() && n > current {
                STAR_COLOR.gamma_multiply(0.6)
            } else {
                STAR_COLOR
            };
            paint_star(ui.painter(), center, radius, fill);
        } else {
            paint_outline(ui.painter(), center, radius, weak);
        }
        if response.clicked() {
            clicked = Rating::new(n.into()).ok();
        }
    }
    clicked
}

/// A rating as five small stars that read "Rated <n> of 5".
pub fn rating_label(ui: &mut Ui, rating: Rating) {
    let side = SMALL_STAR_SIDE + 2.0;
    let size = vec2(side * f32::from(Rating::MAX), side);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = format!("Rated {} of {}", rating.get(), Rating::MAX);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let weak = ui.visuals().weak_text_color();
    for n in Rating::MIN..=Rating::MAX {
        let center = rect.left_center() + vec2(side * (f32::from(n) - 0.5), 0.0);
        let radius = SMALL_STAR_SIDE / 2.0;
        if n <= rating.get() {
            paint_star(ui.painter(), center, radius, STAR_COLOR);
        } else {
            paint_outline(ui.painter(), center, radius, weak);
        }
    }
}

pub fn stage_pill(ui: &mut Ui, stage: MediaStage) {
    let (text, color) = stage_look(stage);
    pill(ui, text, color, PillStyle::Filled);
}

fn stage_look(stage: MediaStage) -> (&'static str, Color32) {
    match stage {
        MediaStage::Plan => ("Plan", PLAN_COLOR),
        MediaStage::Viewing => ("Viewing", ACTIVE_COLOR),
        MediaStage::Completed => ("Completed", COMPLETED_COLOR),
    }
}

/// The name of a kind's list, such as "Notes".
pub fn segment_name(segment: NeuroBitSegment) -> &'static str {
    match segment {
        NeuroBitSegment::Media => "Media",
        NeuroBitSegment::Note => "Notes",
        NeuroBitSegment::Document => "Documents",
    }
}

fn card_id(card: &Card) -> Option<NeuroBitId> {
    card.shown().map(NeuroBit::id)
}

fn title_field_id() -> Id {
    Id::unique("new_neurobit_title")
}

impl NewForm {
    fn new(segment: NeuroBitSegment) -> Self {
        NewForm {
            segment,
            title: String::new(),
            url: String::new(),
            body: String::new(),
            topics: BTreeSet::new(),
            error: None,
        }
    }

    /// The form as it was when `bit` was sent, so a refused create can be
    /// fixed and sent again.
    fn refill(bit: &NeuroBit) -> Self {
        NewForm {
            segment: bit.kind().segment(),
            title: bit.title().as_str().to_owned(),
            url: bit
                .url()
                .map_or_else(String::new, |u| u.as_str().to_owned()),
            body: bit.body().to_owned(),
            topics: bit.topics().iter().collect(),
            error: None,
        }
    }

    /// Media and Documents point somewhere. A Note is written here.
    fn takes_url(&self) -> bool {
        self.segment != NeuroBitSegment::Note
    }

    /// Parses here so a blank title or a bad URL fails without a round
    /// trip. The server parses again and has the last word.
    fn parse(&mut self) -> Option<NeuroBit> {
        let parsed = (|| {
            let title = Title::parse(&self.title).map_err(|e| e.to_string())?;
            let (url, body) = if self.takes_url() {
                (Url::parse(&self.url).map_err(|e| e.to_string())?, "")
            } else {
                (None, self.body.as_str())
            };
            let topics = TopicSet::new(self.topics.iter().copied()).map_err(|e| e.to_string())?;
            Ok(NeuroBit::create(
                NeuroBitId::new(),
                title,
                self.segment,
                url,
                body,
                topics,
            ))
        })();
        parsed.map_err(|e: String| self.error = Some(e)).ok()
    }

    fn ui(&mut self, ui: &mut Ui, topics: &[Topic], events: &mut Vec<Event>) {
        Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(6)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(RichText::new("New NeuroBit").size(15.5).strong());
                let before = (
                    self.segment,
                    self.title.len(),
                    self.url.len(),
                    self.body.len(),
                );
                ui.horizontal(|ui| {
                    form_label(ui, "Kind", SEGMENT_HEIGHT);
                    let kinds = [
                        (NeuroBitSegment::Media, "Media"),
                        (NeuroBitSegment::Note, "Note"),
                        (NeuroBitSegment::Document, "Document"),
                    ];
                    if let Some(segment) =
                        segmented(ui, &kinds, self.segment, Role::RadioButton, str::to_owned)
                    {
                        self.segment = segment;
                    }
                });
                let mut entered = false;
                ui.horizontal(|ui| {
                    let label = form_label(ui, "Title", CHIP_HEIGHT);
                    let field = ui
                        .add(
                            TextEdit::singleline(&mut self.title)
                                .id(title_field_id())
                                .hint_text(match self.segment {
                                    NeuroBitSegment::Media => "A book, a course, a podcast…",
                                    NeuroBitSegment::Note => "What the note is about",
                                    NeuroBitSegment::Document => "What the document is",
                                })
                                .desired_width(ui.available_width()),
                        )
                        .labelled_by(label.id);
                    entered |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                });
                if self.takes_url() {
                    ui.horizontal(|ui| {
                        let label = form_label(ui, "URL", CHIP_HEIGHT);
                        let field = ui
                            .add(
                                TextEdit::singleline(&mut self.url)
                                    .hint_text("https://… (optional)")
                                    .desired_width(ui.available_width()),
                            )
                            .labelled_by(label.id);
                        entered |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    });
                } else {
                    ui.horizontal_top(|ui| {
                        let label = form_label(ui, "Body", CHIP_HEIGHT);
                        ui.add(
                            TextEdit::multiline(&mut self.body)
                                .hint_text("Your own thinking, in your own words")
                                .desired_rows(3)
                                .desired_width(ui.available_width()),
                        )
                        .labelled_by(label.id);
                    });
                }
                ui.horizontal_top(|ui| {
                    form_label(ui, "Topics", CHIP_HEIGHT);
                    self.topic_chips(ui, topics);
                });
                let after = (
                    self.segment,
                    self.title.len(),
                    self.url.len(),
                    self.body.len(),
                );
                if before != after {
                    self.error = None;
                }
                ui.horizontal(|ui| {
                    if let Some(error) = &self.error {
                        ui.label(RichText::new(error).color(ERROR_COLOR));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Create").clicked() || entered {
                            events.push(Event::Submit);
                        }
                        if row_button(ui, "Cancel", || "Cancel the new NeuroBit".to_owned())
                            .clicked()
                        {
                            events.push(Event::CloseForm);
                        }
                    });
                });
            });
    }

    /// One chip per Topic to link, up to five.
    fn topic_chips(&mut self, ui: &mut Ui, topics: &[Topic]) {
        if topics.is_empty() {
            ui.label(RichText::new("No Topics yet. Add them under Topics.").weak());
            return;
        }
        let full = self.topics.len() >= TopicSet::MAX;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for topic in topics {
                let on = self.topics.contains(&topic.id());
                if topic_chip(ui, topic.title().as_str(), on, on || !full) {
                    if on {
                        self.topics.remove(&topic.id());
                    } else {
                        self.topics.insert(topic.id());
                    }
                }
            }
        });
    }
}

/// A form field's label in a column of its own, as tall as the field
/// beside it so the two line up.
fn form_label(ui: &mut Ui, text: &str, height: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(FORM_LABEL_WIDTH, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.5),
        ui.visuals().weak_text_color(),
    );
    response
}

/// A Topic to link, as a checkbox named "Topic <title>". Disabled once five
/// are linked. Returns whether it was clicked.
fn topic_chip(ui: &mut Ui, title: &str, on: bool, enabled: bool) -> bool {
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), font, Color32::PLACEHOLDER);
    let size = vec2(galley.size().x + 20.0, CHIP_HEIGHT);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| {
        WidgetInfo::selected(Role::CheckBox, enabled, on, format!("Topic {title}"))
    });
    let visuals = ui.visuals();
    let hot = enabled && (response.hovered() || response.has_focus());
    let accent = visuals.selection.bg_fill;
    let (fill, stroke, text) = if on {
        (
            accent.gamma_multiply(0.45),
            Stroke::new(1.0, accent),
            visuals.strong_text_color(),
        )
    } else if hot {
        (
            visuals.widgets.hovered.weak_bg_fill,
            visuals.widgets.hovered.bg_stroke,
            visuals.text_color(),
        )
    } else {
        let text = if enabled {
            visuals.text_color()
        } else {
            visuals.weak_text_color().gamma_multiply(0.6)
        };
        (
            Color32::TRANSPARENT,
            visuals.widgets.noninteractive.bg_stroke,
            text,
        )
    };
    ui.painter()
        .rect(rect, CHIP_HEIGHT / 2.0, fill, stroke, StrokeKind::Inside);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, text);
    let response = if enabled {
        response
    } else {
        response.on_hover_text("A NeuroBit links to five Topics at most.")
    };
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_drops_the_scheme_the_path_and_www() {
        assert_eq!(
            host("https://www.example.com/born-to-run?x=1"),
            "example.com"
        );
        assert_eq!(host("http://example.com"), "example.com");
        assert_eq!(host("https://docs.rs#top"), "docs.rs");
    }

    #[test]
    fn each_allowed_move_has_its_own_verb() {
        let verbs: Vec<(MediaStage, &str)> = MediaStage::ALL
            .into_iter()
            .flat_map(|from| {
                from.allowed_next()
                    .map(move |to| (from, move_verb(from, to)))
            })
            .collect();
        assert_eq!(
            verbs,
            [
                (MediaStage::Plan, "Start"),
                (MediaStage::Plan, "Complete"),
                (MediaStage::Viewing, "Complete"),
                (MediaStage::Completed, "Rewatch"),
            ]
        );
    }
}
