//! One Topic's page: its description, then the Goals, open Actions,
//! recently done Actions, NeuroBits, and People that link to it, as the
//! server last computed them.

use chrono::NaiveDate;
use domain::{
    Action, ActionState, Goal, NeuroBitKind, NeuroBitSegment, NeuroBitSummary, Person, Topic,
    TopicId, TopicPage,
};
use egui::accesskit::Role;
use egui::{Align, Layout, Rect, RichText, ScrollArea, Ui, Vec2, vec2};

use crate::aspiration_dashboard::{column_text, goal_status_look};
use crate::neurobits::{rating_label, segment_name, stage_pill};
use crate::people::last_spoke;
use crate::widgets::{
    ERROR_COLOR, PILL_SIZE, PillStyle, back_link, fitted_label, pill, title_label, weak_note,
};
use crate::worker::{Command, Worker};

const ROW_HEIGHT: f32 = 28.0;
/// Space inside a row at either end.
const ROW_PADDING: f32 = 10.0;
/// Extra space between a pill and the title beside it.
const TITLE_GAP: f32 = 6.0;
/// Space above each section's heading.
const SECTION_GAP: f32 = 10.0;

/// A Topic page as the server sends it.
pub struct TopicPageView {
    pub page: TopicPage,
    pub neurobits: Vec<NeuroBitSummary>,
    /// Each with the date of their last interaction.
    pub people: Vec<(Person, Option<NaiveDate>)>,
}

/// The open Topic page, in place of the Topic list.
pub struct TopicScreen {
    /// The Topic as the list showed it. The heading uses it until the page
    /// arrives.
    topic: Topic,
    view: View,
}

enum View {
    Loading,
    Loaded(Box<TopicPageView>),
    Failed(String),
}

impl TopicScreen {
    /// Asks the server for the page right away.
    pub fn open(topic: Topic, worker: &Worker, today: NaiveDate) -> Self {
        let screen = TopicScreen {
            topic,
            view: View::Loading,
        };
        screen.reload(worker, today);
        screen
    }

    pub fn id(&self) -> TopicId {
        self.topic.id()
    }

    /// Asks for the page again. What shows stays until it arrives.
    pub fn reload(&self, worker: &Worker, today: NaiveDate) {
        worker.send(Command::GetTopicPage {
            id: self.id(),
            today,
        });
    }

    pub fn reload_if_failed(&self, worker: &Worker, today: NaiveDate) {
        if let View::Failed(_) = self.view {
            self.reload(worker, today);
        }
    }

    /// A failed read keeps the page already shown.
    pub fn loaded(&mut self, result: Result<Box<TopicPageView>, String>) {
        match result {
            Ok(view) => {
                self.topic = view.page.topic.clone();
                self.view = View::Loaded(view);
            }
            Err(message) => {
                if !matches!(self.view, View::Loaded(_)) {
                    self.view = View::Failed(message);
                }
            }
        }
    }

    /// Returns true when the user asked to go back to the Topics.
    pub fn ui(&self, ui: &mut Ui, today: NaiveDate) -> bool {
        let back = back_link(ui, "Topics").clicked();
        ui.add_space(4.0);
        ui.label(
            RichText::new(self.topic.title().as_str())
                .size(26.0)
                .strong(),
        );
        if !self.topic.description().is_empty() {
            ui.label(
                RichText::new(self.topic.description())
                    .size(15.0)
                    .weak()
                    .italics(),
            );
        }
        ui.add_space(8.0);
        ui.separator();
        match &self.view {
            View::Loading => {}
            View::Failed(message) => {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Could not load this Topic. {message}"))
                        .color(ERROR_COLOR),
                );
            }
            View::Loaded(view) => sections(ui, view, today),
        }
        back
    }
}

fn sections(ui: &mut Ui, view: &TopicPageView, today: NaiveDate) {
    let TopicPageView {
        page,
        neurobits,
        people,
    } = view;
    let empty = page.goals.is_empty()
        && page.open_actions.is_empty()
        && page.recent_done.is_empty()
        && neurobits.is_empty()
        && people.is_empty();
    if empty {
        ui.add_space(10.0);
        ui.label(
            RichText::new(format!(
                "Nothing links to {} yet.",
                page.topic.title().as_str()
            ))
            .weak(),
        );
        return;
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if !page.goals.is_empty() {
            heading(ui, "Goals", page.goals.len());
            for goal in &page.goals {
                goal_row(ui, goal);
            }
        }
        if !page.open_actions.is_empty() {
            heading(ui, "Open Actions", page.open_actions.len());
            for action in &page.open_actions {
                action_row(ui, action, format!("Do {}", short_date(action.do_date())));
            }
        }
        if !page.recent_done.is_empty() {
            heading(ui, "Recently done", page.recent_done.len());
            for action in &page.recent_done {
                let done = match action.state() {
                    ActionState::Done { completed_on } => completed_on,
                    ActionState::Open | ActionState::Dropped { .. } => action.do_date(),
                };
                action_row(ui, action, format!("Done {}", short_date(done)));
            }
        }
        if !neurobits.is_empty() {
            heading(ui, "NeuroBits", neurobits.len());
            for segment in [
                NeuroBitSegment::Media,
                NeuroBitSegment::Note,
                NeuroBitSegment::Document,
            ] {
                let mut kind = neurobits
                    .iter()
                    .filter(|b| b.kind.segment() == segment)
                    .peekable();
                if kind.peek().is_none() {
                    continue;
                }
                subheading(ui, segment_name(segment));
                for bit in kind {
                    neurobit_row(ui, bit);
                }
            }
        }
        if !people.is_empty() {
            heading(ui, "People", people.len());
            for (person, last) in people {
                person_row(ui, person, *last, today);
            }
        }
        ui.add_space(SECTION_GAP);
    });
}

/// "Goals" with its count in weak text after it.
fn heading(ui: &mut Ui, text: &str, count: usize) {
    ui.add_space(SECTION_GAP);
    ui.horizontal(|ui| {
        fitted_label(ui, RichText::new(text).size(15.5).strong(), Role::Heading);
        fitted_label(ui, RichText::new(count.to_string()).weak(), Role::Label);
    });
    ui.add_space(2.0);
}

/// A kind of NeuroBit under the NeuroBits heading, such as "Media".
fn subheading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(ROW_PADDING);
        fitted_label(ui, RichText::new(text).size(13.0).weak(), Role::Heading);
    });
}

/// A right-to-left row. `add` lays out its content from the right edge.
/// A row scrolled out of view takes its space without being laid out, so
/// a long page costs only the rows on screen.
fn row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    if !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size)) {
        ui.allocate_space(size);
        return;
    }
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add_space(ROW_PADDING);
        add(ui);
    });
}

fn goal_row(ui: &mut Ui, goal: &Goal) {
    row(ui, |ui| {
        column_text(ui, &format!("Target {}", goal.target().format("%-d %b %Y")));
        let title = RichText::new(goal.title().as_str()).size(14.5);
        title_label(ui, title, title_width(ui, PILL_SIZE), Role::ListItem);
        ui.add_space(TITLE_GAP);
        let (text, color) = goal_status_look(goal.status());
        pill(ui, text, color, PillStyle::Filled);
    });
}

fn action_row(ui: &mut Ui, action: &Action, when: String) {
    row(ui, |ui| {
        column_text(ui, &when);
        let title = RichText::new(action.title().as_str()).size(14.5);
        title_label(ui, title, title_width(ui, Vec2::ZERO), Role::ListItem);
    });
}

/// Media with its stage, and its rating once rated. A Note or a Document
/// by its title.
fn neurobit_row(ui: &mut Ui, bit: &NeuroBitSummary) {
    row(ui, |ui| {
        if let Some(rating) = bit.kind.rating() {
            rating_label(ui, rating);
        }
        let pill_size = match bit.kind {
            NeuroBitKind::Media(_) => PILL_SIZE,
            NeuroBitKind::Note | NeuroBitKind::Document => Vec2::ZERO,
        };
        let title = RichText::new(bit.title.as_str()).size(14.5);
        title_label(ui, title, title_width(ui, pill_size), Role::ListItem);
        if let Some(stage) = bit.kind.stage() {
            ui.add_space(TITLE_GAP);
            stage_pill(ui, stage);
        }
    });
}

/// A Person by name, with the day you last spoke on the right.
fn person_row(ui: &mut Ui, person: &Person, last: Option<NaiveDate>, today: NaiveDate) {
    row(ui, |ui| {
        weak_note(ui, last_spoke(last, today));
        let name = RichText::new(person.name().as_str()).size(14.5);
        title_label(ui, name, title_width(ui, Vec2::ZERO), Role::ListItem);
    });
}

/// What a row leaves for its title beside a pill of `pill` size, if any.
fn title_width(ui: &Ui, pill: Vec2) -> f32 {
    let beside = if pill.x > 0.0 {
        pill.x + TITLE_GAP + ui.spacing().item_spacing.x
    } else {
        0.0
    };
    ui.available_width() - ROW_PADDING - beside - ui.spacing().item_spacing.x
}

fn short_date(date: NaiveDate) -> String {
    date.format("%-d %b %Y").to_string()
}
