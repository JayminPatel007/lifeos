//! The Knowledge tab: Topics, NeuroBits, People, and Remembrance, one
//! section at a time.
//! A Topic opens its page in place of the Topic list.

use chrono::NaiveDate;
use domain::{
    InteractionId, NeuroBit, NeuroBitId, Person, PersonId, PersonPage, Topic, TopicId,
    TopicLinkCounts, TopicTitle, Year,
};
use egui::accesskit::Role;
use egui::{
    Align, Align2, FontId, Id, Key, Layout, Rect, RichText, ScrollArea, Sense, Shape, TextEdit,
    TextStyle, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::neurobits::NeuroBits;
use crate::notables::{NotableAsk, Notables};
use crate::people::People;
use crate::remembrance::Remembrance;
use crate::topic_page::{TopicPageView, TopicScreen};
use crate::widgets::{ERROR_COLOR, segmented, title_label, weak_note};
use crate::worker::{Command, SaveError, Worker};

const ROW_HEIGHT: f32 = 56.0;
/// Space inside a row at either end.
const ROW_PADDING: f32 = 10.0;
/// What a row that opens a page keeps free at its right end for the chevron.
const CHEVRON_WIDTH: f32 = 24.0;
/// The space between a row's title and the weak text on its right.
const COUNTS_GAP: f32 = 16.0;
const TITLE_SIZE: f32 = 15.5;
/// The space between a row's title and the line under it.
const LINE_GAP: f32 = 2.0;
/// What the New topic row keeps free beside its two fields for Create.
const FORM_BUTTON_WIDTH: f32 = 70.0;
const TITLE_FIELD_SHARE: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Topics,
    NeuroBits,
    People,
    Remembrance,
}

pub struct KnowledgeZone {
    section: Section,
    topics: Topics,
    neurobits: NeuroBits,
    people: People,
    remembrance: Remembrance,
}

/// The Topics section: the list with its New topic form, or one Topic's
/// page in its place.
struct Topics {
    list: List,
    draft: Draft,
    /// Topics sent to the server that no list from it contains yet.
    saving: Vec<Topic>,
    open: Option<TopicScreen>,
}

enum List {
    Loading,
    Loaded(Vec<(Topic, TopicLinkCounts)>),
    Failed(String),
}

/// What the user is typing into the New topic form.
#[derive(Default)]
struct Draft {
    title: String,
    description: String,
    error: Option<String>,
}

impl KnowledgeZone {
    /// Asks the server for the Topics, the NeuroBits, and the People right
    /// away, so the tab is ready the first time the user opens it.
    pub fn new(worker: &Worker, today: NaiveDate) -> Self {
        worker.send(Command::ListTopics);
        KnowledgeZone {
            section: Section::Topics,
            topics: Topics {
                list: List::Loading,
                draft: Draft::default(),
                saving: Vec::new(),
                open: None,
            },
            neurobits: NeuroBits::new(worker),
            people: People::new(worker),
            remembrance: Remembrance::new(today),
        }
    }

    /// Asks again for everything the tab shows, since what links to a
    /// Topic changes in the other zones. What shows stays until the
    /// answers arrive.
    pub fn reload(&self, worker: &Worker, today: NaiveDate) {
        worker.send(Command::ListTopics);
        if let Some(page) = &self.topics.open {
            page.reload(worker, today);
        }
        self.neurobits.reload(worker);
        self.people.reload(worker);
    }

    /// Shows Remembrance at `year`. The caller reloads the tab.
    pub fn show_remembrance(&mut self, year: Year) {
        self.section = Section::Remembrance;
        self.remembrance.show(year);
    }

    pub fn reload_if_failed(&self, worker: &Worker, today: NaiveDate) {
        if let List::Failed(_) = self.topics.list {
            worker.send(Command::ListTopics);
        }
        if let Some(page) = &self.topics.open {
            page.reload_if_failed(worker, today);
        }
        self.neurobits.reload_if_failed(worker);
        self.people.reload_if_failed(worker);
    }

    pub fn topics_listed(&mut self, result: Result<Vec<(Topic, TopicLinkCounts)>, String>) {
        let topics = &mut self.topics;
        topics.list = match result {
            Ok(listed) => {
                topics
                    .saving
                    .retain(|s| !listed.iter().any(|(t, _)| t.id() == s.id()));
                List::Loaded(listed)
            }
            // A failed read keeps the list already shown.
            Err(message) => match std::mem::replace(&mut topics.list, List::Loading) {
                List::Loaded(listed) => List::Loaded(listed),
                List::Loading | List::Failed(_) => List::Failed(message),
            },
        };
    }

    pub fn topic_created(&mut self, id: TopicId, result: Result<(), String>, worker: &Worker) {
        let topics = &mut self.topics;
        match result {
            Ok(()) => worker.send(Command::ListTopics),
            Err(message) => {
                let Some(at) = topics.saving.iter().position(|t| t.id() == id) else {
                    return;
                };
                let failed = topics.saving.remove(at);
                if topics.draft.title.is_empty() {
                    topics.draft.title = failed.title().as_str().to_owned();
                    topics.draft.description = failed.description().to_owned();
                }
                topics.draft.error = Some(message);
            }
        }
    }

    /// A page the user has left is dropped with its reply.
    pub fn page_loaded(&mut self, id: TopicId, result: Result<Box<TopicPageView>, String>) {
        if let Some(page) = self.topics.open.as_mut().filter(|p| p.id() == id) {
            page.loaded(result);
        }
    }

    pub fn neurobits_listed(&mut self, result: Result<Vec<NeuroBit>, String>, worker: &Worker) {
        self.neurobits.listed(result, worker);
    }

    pub fn neurobit_created(
        &mut self,
        id: NeuroBitId,
        result: Result<(), String>,
        worker: &Worker,
    ) {
        self.neurobits.created(id, result, worker);
    }

    pub fn neurobit_saved(
        &mut self,
        id: NeuroBitId,
        result: Result<NeuroBit, SaveError>,
        worker: &Worker,
    ) {
        self.neurobits.saved(id, result, worker);
    }

    pub fn people_listed(&mut self, result: Result<Vec<(Person, Option<NaiveDate>)>, String>) {
        self.people.listed(result);
    }

    pub fn person_created(&mut self, id: PersonId, result: Result<(), String>, worker: &Worker) {
        self.people.created(id, result, worker);
    }

    pub fn person_loaded(
        &mut self,
        id: PersonId,
        result: Result<PersonPage, String>,
        worker: &Worker,
    ) {
        self.people.page_loaded(id, result, worker);
    }

    pub fn person_saved(
        &mut self,
        id: PersonId,
        result: Result<Person, SaveError>,
        worker: &Worker,
    ) {
        self.people.saved(id, result, worker);
    }

    pub fn interaction_saved(
        &mut self,
        person: PersonId,
        id: InteractionId,
        result: Result<(), String>,
        worker: &Worker,
    ) {
        self.people.interaction_saved(person, id, result, worker);
    }

    /// `topics` is every Topic by title, for the forms that link to them.
    /// `notables` marks the NeuroBits and People, and fills Remembrance.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        topics: &[Topic],
        notables: &mut Notables,
        today: NaiveDate,
    ) {
        let asked = self.section_ui(ui, worker, topics, notables, today);
        if let Some(ask) = asked {
            notables.ask(ask, ui.ctx(), worker);
        }
    }

    fn section_ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        topics: &[Topic],
        notables: &Notables,
        today: NaiveDate,
    ) -> Option<NotableAsk> {
        if self.section == Section::Topics
            && let Some(page) = &self.topics.open
        {
            if page.ui(ui, today) {
                self.topics.open = None;
                worker.send(Command::ListTopics);
            }
            return None;
        }
        if self.section == Section::People {
            let (shown, asked) = self.people.page_ui(ui, worker, topics, notables, today);
            if shown {
                return asked;
            }
        }
        let shown = self.section;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Knowledge Zone").size(26.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sections = [
                    (Section::Topics, "Topics"),
                    (Section::NeuroBits, "NeuroBits"),
                    (Section::People, "People"),
                    (Section::Remembrance, "Remembrance"),
                ];
                if let Some(section) =
                    segmented(ui, &sections, self.section, Role::Tab, str::to_owned)
                {
                    self.section = section;
                }
            });
        });
        // A section shows what the others changed, such as a NeuroBit's
        // Topics in the Topic list's counts.
        if self.section != shown {
            self.reload(worker, today);
            notables.reload(worker);
        }
        ui.add_space(12.0);
        match self.section {
            Section::Topics => {
                if let Some(topic) = self.topics.ui(ui, worker) {
                    self.topics.open = Some(TopicScreen::open(topic, worker, today));
                }
                None
            }
            Section::NeuroBits => self.neurobits.ui(ui, worker, topics, notables),
            Section::People => {
                self.people.ui(ui, worker, topics, today);
                None
            }
            Section::Remembrance => self.remembrance.ui(ui, notables, today),
        }
    }
}

impl Topics {
    /// The New topic form above the Topic list. Returns the Topic the user
    /// opened.
    fn ui(&mut self, ui: &mut Ui, worker: &Worker) -> Option<Topic> {
        ui.label(
            RichText::new("The subjects your Goals, Actions, and NeuroBits gather under.").weak(),
        );
        ui.add_space(4.0);
        self.form(ui, worker);
        ui.add_space(10.0);
        ui.separator();
        self.rows(ui)
    }

    fn form(&mut self, ui: &mut Ui, worker: &Worker) {
        let draft = &mut self.draft;
        let submitted = ui
            .horizontal(|ui| {
                let fields = ui.available_width() - FORM_BUTTON_WIDTH;
                let title = ui
                    .add(
                        TextEdit::singleline(&mut draft.title)
                            .id(new_topic_id())
                            .hint_text("New topic")
                            .desired_width(fields * TITLE_FIELD_SHARE),
                    )
                    .accessible_name("New topic");
                let description = ui
                    .add(
                        TextEdit::singleline(&mut draft.description)
                            .hint_text("What it gathers")
                            .desired_width(fields * (1.0 - TITLE_FIELD_SHARE)),
                    )
                    .accessible_name("What it gathers");
                if title.changed() || description.changed() {
                    draft.error = None;
                }
                let entered = (title.lost_focus() || description.lost_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter));
                ui.button("Create").clicked() || entered
            })
            .inner;
        if submitted {
            self.submit(ui, worker);
        }
        if let Some(error) = &self.draft.error {
            ui.label(RichText::new(error).color(ERROR_COLOR));
        }
    }

    /// Parses the title here so a blank one fails without a round trip.
    /// The server parses it again, and only it knows the other titles.
    fn submit(&mut self, ui: &Ui, worker: &Worker) {
        match TopicTitle::parse(&self.draft.title) {
            Err(e) => self.draft.error = Some(e.to_string()),
            Ok(title) => {
                let topic = Topic::new(TopicId::new(), title, &self.draft.description);
                self.saving.push(topic.clone());
                worker.send(Command::CreateTopic(topic));
                self.draft = Draft::default();
                ui.memory_mut(|m| m.request_focus(new_topic_id()));
            }
        }
    }

    fn rows(&self, ui: &mut Ui) -> Option<Topic> {
        let listed: &[(Topic, TopicLinkCounts)] = match &self.list {
            List::Loading => &[],
            List::Loaded(listed) => listed,
            List::Failed(message) => {
                ui.label(
                    RichText::new(format!("Could not load the Topics. {message}"))
                        .color(ERROR_COLOR),
                );
                &[]
            }
        };
        if listed.is_empty() && self.saving.is_empty() {
            if let List::Loaded(_) = self.list {
                ui.add_space(8.0);
                ui.label(RichText::new("No Topics yet. Name the first one above.").weak());
            }
            return None;
        }
        let mut opened = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (topic, counts) in listed {
                if topic_row(ui, topic, Some(counts)) {
                    opened = Some(topic.clone());
                }
            }
            for topic in &self.saving {
                topic_row(ui, topic, None);
            }
        });
        opened
    }
}

/// One Topic: its title and description on the left and what links to it
/// on the right, as one row that opens its page. Returns whether it was
/// clicked. A Topic still saving has no `counts` and cannot open yet.
fn topic_row(ui: &mut Ui, topic: &Topic, counts: Option<&TopicLinkCounts>) -> bool {
    let right = match counts {
        None => "Saving…".to_owned(),
        Some(counts) => link_counts(counts).unwrap_or_else(|| "Nothing linked yet".to_owned()),
    };
    let id = counts.map(|_| Id::unique(("topic", topic.id())));
    nav_row(ui, topic.title().as_str(), topic.description(), right, id)
}

/// A row that opens a page, such as a Topic's: `title` and the `line`
/// under it, if any, on the left, and `right` in weak text before a
/// chevron. It reads as a button named "Open <title>". A row with no `id`
/// is still saving: its title is weak and it does not open. Returns whether
/// it was clicked.
pub fn nav_row(ui: &mut Ui, title: &str, line: &str, right: String, id: Option<Id>) -> bool {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    // The hover fill goes under the row's text, but the row learns it is
    // hovered only after its content is laid out.
    let fill = ui.painter().add(Shape::Noop);
    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(ROW_PADDING, 0.0)))
            .layout(Layout::right_to_left(Align::Center)),
    );
    content.add_space(CHEVRON_WIDTH);
    weak_note(&mut content, right);
    content.add_space(COUNTS_GAP);
    let width = content.available_width();
    // The title, and the line under it, centered as one block.
    let title_font = FontId::proportional(TITLE_SIZE);
    let mut height = ui.fonts_mut(|f| f.row_height(&title_font));
    if !line.is_empty() {
        height += LINE_GAP + ui.text_style_height(&TextStyle::Body);
    }
    let top = rect.center().y - height / 2.0;
    let text_rect = Rect::from_min_size(pos2(rect.left() + ROW_PADDING, top), vec2(width, height));
    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    text.spacing_mut().item_spacing.y = LINE_GAP;
    let title_text = RichText::new(title).font(title_font);
    let title_text = if id.is_some() {
        title_text.strong()
    } else {
        title_text.weak()
    };
    title_label(&mut text, title_text, width, Role::Label);
    if !line.is_empty() {
        title_label(&mut text, RichText::new(line).weak(), width, Role::Label);
    }
    let separator = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), separator);
    let Some(id) = id else {
        return false;
    };
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Open {title}")));
    let visuals = ui.visuals();
    let highlighted = response.hovered() || response.has_focus();
    if highlighted {
        ui.painter().set(
            fill,
            Shape::rect_filled(rect, 6.0, visuals.widgets.hovered.weak_bg_fill),
        );
    }
    let chevron = if highlighted {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    ui.painter().text(
        rect.right_center() - vec2(ROW_PADDING, 0.0),
        Align2::RIGHT_CENTER,
        "›",
        FontId::proportional(20.0),
        chevron,
    );
    response.clicked()
}

/// "3 Goals · 5 Actions · 2 NeuroBits · 1 Person", leaving out each kind
/// with none. `None` when nothing links.
fn link_counts(counts: &TopicLinkCounts) -> Option<String> {
    let parts: Vec<String> = [
        (counts.goals, "Goal", "Goals"),
        (counts.actions, "Action", "Actions"),
        (counts.neurobits, "NeuroBit", "NeuroBits"),
        (counts.people, "Person", "People"),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn new_topic_id() -> Id {
    Id::unique("new_topic")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(goals: u64, actions: u64, neurobits: u64, people: u64) -> TopicLinkCounts {
        TopicLinkCounts {
            goals,
            actions,
            neurobits,
            people,
        }
    }

    #[test]
    fn link_counts_name_each_kind_that_links_and_leave_out_the_rest() {
        assert_eq!(
            link_counts(&counts(3, 5, 2, 1)).as_deref(),
            Some("3 Goals · 5 Actions · 2 NeuroBits · 1 Person")
        );
        assert_eq!(
            link_counts(&counts(1, 0, 0, 2)).as_deref(),
            Some("1 Goal · 2 People")
        );
        assert_eq!(link_counts(&counts(0, 0, 0, 0)), None);
    }
}
