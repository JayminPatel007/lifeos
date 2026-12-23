//! The People section of the Knowledge tab: everyone by name with the day
//! you last spoke, the New person form, and one Person's page with their
//! note, Topics, and interaction history, newest first.

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::mem;

use chrono::{Datelike, NaiveDate};
use domain::{
    Interaction, InteractionId, NotableItem, Person, PersonId, PersonName, PersonPage, Topic,
    TopicId, TopicSet,
};
use egui::accesskit::Role;
use egui::{Align, Frame, Id, Key, Layout, Margin, Rect, RichText, ScrollArea, TextEdit, Ui, vec2};

use crate::knowledge_zone::nav_row;
use crate::notables::{NotableAsk, Notables, heading_marker};
use crate::topic_chips::{PICKER_CHIP_HEIGHT, topic_chips, topic_picker};
use crate::versioned::{Draft, Edit, Effect, Why};
use crate::widgets::{
    ERROR_COLOR, back_link, fitted_label, form_label, pending_label, row_button, title_label,
    weak_note,
};
use crate::worker::{Command, SaveError, Worker};

const ROW_HEIGHT: f32 = 32.0;
/// Space inside a row at either end.
const ROW_PADDING: f32 = 10.0;
/// Fits "30 Sep 2027" in an interaction's date column.
const DATE_WIDTH: f32 = 92.0;
/// Fits "YYYY-MM-DD" in a date field.
const DATE_FIELD_WIDTH: f32 = 96.0;
/// The widest a Person's Topic chips get on their page.
const CHIPS_WIDTH: f32 = 480.0;
const SECTION_GAP: f32 = 14.0;

/// "Last spoke 3 Jan", with the year when it is not this year's, or "No
/// interactions yet".
pub fn last_spoke(last: Option<NaiveDate>, today: NaiveDate) -> String {
    match last {
        None => "No interactions yet".to_owned(),
        Some(on) if on.year() == today.year() => format!("Last spoke {}", on.format("%-d %b")),
        Some(on) => format!("Last spoke {}", on.format("%-d %b %Y")),
    }
}

/// Everyone as the server last listed them, or one Person's page in the
/// list's place.
pub struct People {
    list: Listing,
    /// People sent to the server that no list from it contains yet.
    saving: Vec<Person>,
    form: Option<PersonForm>,
    open: Option<PersonScreen>,
}

enum Listing {
    Loading,
    /// By name, each with the day of their last interaction.
    Loaded(Vec<(Person, Option<NaiveDate>)>),
    Failed(String),
}

/// What the user is typing into the New person form or a Person's Edit
/// form.
struct PersonForm {
    name: String,
    note: String,
    topics: BTreeSet<TopicId>,
    error: Option<String>,
}

/// What a form asked for this frame.
enum FormEvent {
    Submit,
    Cancel,
}

impl People {
    /// Asks the server for everyone right away.
    pub fn new(worker: &Worker) -> Self {
        worker.send(Command::ListPeople);
        People {
            list: Listing::Loading,
            saving: Vec::new(),
            form: None,
            open: None,
        }
    }

    /// Asks again for the list, and the open page if any. What shows stays
    /// until the answers arrive.
    pub fn reload(&self, worker: &Worker) {
        worker.send(Command::ListPeople);
        if let Some(screen) = &self.open {
            screen.reload(worker);
        }
    }

    pub fn reload_if_failed(&self, worker: &Worker) {
        if let Listing::Failed(_) = self.list {
            worker.send(Command::ListPeople);
        }
        if let Some(screen) = &self.open {
            screen.reload_if_failed(worker);
        }
    }

    /// A failed read keeps the list already shown.
    pub fn listed(&mut self, result: Result<Vec<(Person, Option<NaiveDate>)>, String>) {
        self.list = match result {
            Ok(people) => {
                self.saving
                    .retain(|s| !people.iter().any(|(p, _)| p.id() == s.id()));
                Listing::Loaded(people)
            }
            Err(message) => match mem::replace(&mut self.list, Listing::Loading) {
                Listing::Loaded(people) => Listing::Loaded(people),
                Listing::Loading | Listing::Failed(_) => Listing::Failed(message),
            },
        };
    }

    pub fn created(&mut self, id: PersonId, result: Result<(), String>, worker: &Worker) {
        match result {
            Ok(()) => worker.send(Command::ListPeople),
            Err(message) => {
                let Some(at) = self.saving.iter().position(|p| p.id() == id) else {
                    return;
                };
                let failed = self.saving.remove(at);
                let form = self.form.get_or_insert_with(|| PersonForm::of(&failed));
                form.error = Some(message);
            }
        }
    }

    /// Replies for a page the user has left are dropped with it.
    fn screen(&mut self, id: PersonId) -> Option<&mut PersonScreen> {
        self.open.as_mut().filter(|s| s.id == id)
    }

    pub fn page_loaded(
        &mut self,
        id: PersonId,
        result: Result<PersonPage, String>,
        worker: &Worker,
    ) {
        if let Some(screen) = self.screen(id) {
            screen.loaded(result, worker);
        }
    }

    pub fn saved(&mut self, id: PersonId, result: Result<Person, SaveError>, worker: &Worker) {
        if let Some(screen) = self.screen(id) {
            screen.saved(result, worker);
        }
    }

    pub fn interaction_saved(
        &mut self,
        person: PersonId,
        id: InteractionId,
        result: Result<(), String>,
        worker: &Worker,
    ) {
        if let Some(screen) = self.screen(person) {
            screen.interaction_saved(id, result, worker);
        }
    }

    /// The open Person's page in place of the whole tab, and what the user
    /// asked of the Person's Notable. Returns false when no page is open, so
    /// the tab shows the list.
    pub fn page_ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        topics: &[Topic],
        notables: &Notables,
        today: NaiveDate,
    ) -> (bool, Option<NotableAsk>) {
        let Some(screen) = &mut self.open else {
            return (false, None);
        };
        let (back, asked) = screen.ui(ui, worker, topics, notables, today);
        if back {
            self.open = None;
            worker.send(Command::ListPeople);
        }
        (true, asked)
    }

    /// The list with its New person form.
    pub fn ui(&mut self, ui: &mut Ui, worker: &Worker, topics: &[Topic], today: NaiveDate) {
        let mut opened = None;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("The people you keep in touch with, and when you last spoke.").weak(),
            );
            if self.form.is_none() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("New person").clicked() {
                        self.form = Some(PersonForm::new());
                        ui.memory_mut(|m| m.request_focus(name_field_id()));
                    }
                });
            }
        });
        ui.add_space(10.0);
        if let Some(form) = &mut self.form {
            match form.ui(ui, "New person", "Create", topics) {
                Some(FormEvent::Cancel) => self.form = None,
                Some(FormEvent::Submit) => {
                    if let Some((name, note, set)) = form.parse() {
                        let person = Person::create(PersonId::new(), name, &note, set);
                        self.saving.push(person.clone());
                        worker.send(Command::CreatePerson(person));
                        self.form = None;
                    }
                }
                None => {}
            }
            ui.add_space(14.0);
        }
        let listed: &[(Person, Option<NaiveDate>)] = match &self.list {
            Listing::Loading => return,
            Listing::Loaded(listed) => listed,
            Listing::Failed(message) => {
                ui.label(
                    RichText::new(format!("Could not load the People. {message}"))
                        .color(ERROR_COLOR),
                );
                return;
            }
        };
        if listed.is_empty() && self.saving.is_empty() {
            ui.label(RichText::new("No people yet. Add the first with New person.").weak());
            return;
        }
        ui.separator();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (person, last) in listed {
                let id = Some(Id::unique(("person", person.id())));
                if nav_row(
                    ui,
                    person.name().as_str(),
                    first_line(person.note()),
                    last_spoke(*last, today),
                    id,
                ) {
                    opened = Some(person.clone());
                }
            }
            for person in &self.saving {
                let name = person.name().as_str();
                nav_row(
                    ui,
                    name,
                    first_line(person.note()),
                    "Saving…".to_owned(),
                    None,
                );
            }
        });
        if let Some(person) = opened {
            self.open = Some(PersonScreen::open(person, worker, today));
        }
    }
}

fn first_line(text: &str) -> &str {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .map_or("", str::trim)
}

fn name_field_id() -> Id {
    Id::unique("person_name")
}

impl PersonForm {
    fn new() -> Self {
        PersonForm {
            name: String::new(),
            note: String::new(),
            topics: BTreeSet::new(),
            error: None,
        }
    }

    /// The form filled in with `person`, to edit them or to send a refused
    /// create again.
    fn of(person: &Person) -> Self {
        PersonForm {
            name: person.name().as_str().to_owned(),
            note: person.note().to_owned(),
            topics: person.topics().iter().collect(),
            error: None,
        }
    }

    /// Parses here so a blank name fails without a round trip. The server
    /// parses again and has the last word.
    fn parse(&mut self) -> Option<(PersonName, String, TopicSet)> {
        let parsed = PersonName::parse(&self.name)
            .map_err(|e| e.to_string())
            .and_then(|name| {
                let topics =
                    TopicSet::new(self.topics.iter().copied()).map_err(|e| e.to_string())?;
                Ok((name, self.note.trim().to_owned(), topics))
            });
        parsed.map_err(|e| self.error = Some(e)).ok()
    }

    /// The form in a frame under `heading`, with Cancel and `submit`.
    fn ui(
        &mut self,
        ui: &mut Ui,
        heading: &str,
        submit: &str,
        topics: &[Topic],
    ) -> Option<FormEvent> {
        let mut asked = None;
        form_frame(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(heading).size(15.5).strong());
            let before = (self.name.len(), self.note.len());
            let mut entered = false;
            ui.horizontal(|ui| {
                let label = form_label(ui, "Name", PICKER_CHIP_HEIGHT);
                let field = ui
                    .add(
                        TextEdit::singleline(&mut self.name)
                            .id(name_field_id())
                            .hint_text("Who they are")
                            .desired_width(ui.available_width()),
                    )
                    .labelled_by(label.id);
                entered |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            });
            ui.horizontal_top(|ui| {
                let label = form_label(ui, "Note", PICKER_CHIP_HEIGHT);
                ui.add(
                    TextEdit::multiline(&mut self.note)
                        .hint_text("How you know them, what matters to them (optional)")
                        .desired_rows(2)
                        .desired_width(ui.available_width()),
                )
                .labelled_by(label.id);
            });
            ui.horizontal_top(|ui| {
                form_label(ui, "Topics", PICKER_CHIP_HEIGHT);
                topic_picker(ui, topics, &mut self.topics, "A Person");
            });
            if before != (self.name.len(), self.note.len()) {
                self.error = None;
            }
            ui.horizontal(|ui| {
                if let Some(error) = &self.error {
                    ui.label(RichText::new(error).color(ERROR_COLOR));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(submit).clicked() || entered {
                        asked = Some(FormEvent::Submit);
                    }
                    let cancel = format!("Cancel {}", heading.to_lowercase());
                    if row_button(ui, "Cancel", || cancel.clone()).clicked() {
                        asked = Some(FormEvent::Cancel);
                    }
                });
            });
        });
        asked
    }
}

fn form_frame(ui: &Ui) -> Frame {
    Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(6)
        .inner_margin(Margin::same(12))
}

/// A change made in a Person's Edit form: each field the user changed.
/// Applied again to a newer Person after a stale save, it keeps what
/// someone else changed in the other fields.
#[derive(Clone)]
pub struct PersonEdit {
    name: Option<PersonName>,
    note: Option<String>,
    topics: Option<TopicSet>,
}

impl Edit<Person> for PersonEdit {
    type Refusal = Infallible;

    fn apply(&self, person: &mut Person) -> Result<(), Infallible> {
        let name = self.name.clone().unwrap_or_else(|| person.name().clone());
        let note = self
            .note
            .clone()
            .unwrap_or_else(|| person.note().to_owned());
        let topics = self
            .topics
            .clone()
            .unwrap_or_else(|| person.topics().clone());
        person.edit(name, &note, topics);
        Ok(())
    }
}

impl PersonEdit {
    /// What `form` changes on `person`, or `None` when it changes nothing.
    fn between(person: &Person, name: PersonName, note: String, topics: TopicSet) -> Option<Self> {
        let edit = PersonEdit {
            name: (&name != person.name()).then_some(name),
            note: (note != person.note()).then_some(note),
            topics: (&topics != person.topics()).then_some(topics),
        };
        (edit.name.is_some() || edit.note.is_some() || edit.topics.is_some()).then_some(edit)
    }
}

/// One Person's page, in place of the list.
pub struct PersonScreen {
    id: PersonId,
    /// The name as the list showed it. The heading uses it until the page
    /// arrives.
    name: PersonName,
    person: Draft<Person, PersonEdit>,
    history: History,
    /// Interactions sent to the server, added or edited, that no page from
    /// it shows yet.
    sending: Vec<Sending>,
    /// The Edit form, open in place of the heading.
    edit: Option<PersonForm>,
    adding: InteractionForm,
    /// The interaction being edited in its row.
    editing: Option<(InteractionId, InteractionForm)>,
    /// Why the last change was not saved.
    notice: Option<String>,
}

enum History {
    Loading,
    /// Newest first, as the server sent it.
    Loaded(Vec<Interaction>),
    Failed(String),
}

struct Sending {
    interaction: Interaction,
    /// The server stored it. It shows until the page that holds it arrives.
    stored: bool,
}

/// What the user is typing for one interaction: the date and the note. Its
/// Topics have no field here and stay as they are.
struct InteractionForm {
    on: String,
    note: String,
    topics: TopicSet,
    error: Option<String>,
}

impl InteractionForm {
    fn on(date: NaiveDate) -> Self {
        InteractionForm {
            on: date.format("%Y-%m-%d").to_string(),
            note: String::new(),
            topics: TopicSet::empty(),
            error: None,
        }
    }

    fn of(interaction: &Interaction) -> Self {
        InteractionForm {
            note: interaction.note().to_owned(),
            topics: interaction.topics().clone(),
            ..InteractionForm::on(interaction.on())
        }
    }

    fn parse(&mut self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.on.trim(), "%Y-%m-%d")
            .map_err(|_| self.error = Some("Not a date".to_owned()))
            .ok()
    }
}

/// What the user asked of a Person's page this frame.
enum Event {
    Back,
    OpenEdit,
    Edit(FormEvent),
    Add,
    OpenRow(Interaction),
    SaveRow,
    CancelRow,
}

impl PersonScreen {
    fn open(person: Person, worker: &Worker, today: NaiveDate) -> Self {
        let screen = PersonScreen {
            id: person.id(),
            name: person.name().clone(),
            person: Draft::loaded(person),
            history: History::Loading,
            sending: Vec::new(),
            edit: None,
            adding: InteractionForm::on(today),
            editing: None,
            notice: None,
        };
        screen.reload(worker);
        screen
    }

    fn reload(&self, worker: &Worker) {
        worker.send(Command::GetPerson(self.id));
    }

    fn reload_if_failed(&self, worker: &Worker) {
        if let History::Failed(_) = self.history {
            self.reload(worker);
        }
    }

    /// The worker answers in order, so a page shows every interaction the
    /// server stored before it was read.
    fn loaded(&mut self, result: Result<PersonPage, String>, worker: &Worker) {
        match result {
            Ok(page) => {
                self.name = page.person.name().clone();
                let effects = self.person.read(Ok(page.person));
                self.run(effects, worker);
                self.sending.retain(|s| !s.stored);
                self.history = History::Loaded(page.interactions);
            }
            Err(message) => {
                let effects = self.person.read(Err(message.clone()));
                self.run(effects, worker);
                if !matches!(self.history, History::Loaded(_)) {
                    self.history = History::Failed(message);
                }
            }
        }
    }

    fn saved(&mut self, result: Result<Person, SaveError>, worker: &Worker) {
        let effects = self.person.saved(result);
        self.run(effects, worker);
    }

    fn interaction_saved(
        &mut self,
        id: InteractionId,
        result: Result<(), String>,
        worker: &Worker,
    ) {
        let Some(at) = self.sending.iter().position(|s| s.interaction.id() == id) else {
            return;
        };
        match result {
            Ok(()) => {
                self.sending[at].stored = true;
                self.reload(worker);
            }
            Err(message) => {
                self.sending.remove(at);
                self.notice = Some(message);
            }
        }
    }

    /// Sends what the Person's draft asks for, and says why an edit was
    /// dropped, if one was.
    fn run(&mut self, effects: Vec<Effect<Person, PersonEdit>>, worker: &Worker) {
        for effect in effects {
            match effect {
                Effect::Save {
                    next,
                    expected_version,
                } => worker.send(Command::SavePerson {
                    person: next,
                    expected_version,
                }),
                Effect::Read => self.reload(worker),
                Effect::Dropped(_, why) => {
                    self.notice = Some(match why {
                        Why::Refused(never) => match never {},
                        Why::Stale => format!(
                            "Someone else changed {}, so your edit was not saved.",
                            self.name.as_str()
                        ),
                        Why::Failed(message) => message,
                    });
                }
            }
        }
    }

    /// Returns true when the user asked to go back to the list, and what
    /// they asked of the Person's Notable.
    fn ui(
        &mut self,
        ui: &mut Ui,
        worker: &Worker,
        topics: &[Topic],
        notables: &Notables,
        today: NaiveDate,
    ) -> (bool, Option<NotableAsk>) {
        let mut events = Vec::new();
        let mut asked = None;
        if back_link(ui, "People").clicked() {
            events.push(Event::Back);
        }
        ui.add_space(4.0);
        match &mut self.edit {
            Some(form) => {
                let heading = format!("Edit {}", self.name.as_str());
                if let Some(event) = form.ui(ui, &heading, "Save", topics) {
                    events.push(Event::Edit(event));
                }
            }
            None => asked = self.header(ui, topics, notables, &mut events),
        }
        if let Some(notice) = &self.notice {
            ui.add_space(6.0);
            ui.label(RichText::new(notice).color(ui.visuals().warn_fg_color));
        }
        ui.add_space(8.0);
        ui.separator();
        self.history(ui, &mut events);
        let mut back = false;
        for event in events {
            back |= self.handle(event, ui, worker, today);
        }
        (back, asked)
    }

    /// The name with **Notable** and **Edit** on its right, then the note
    /// and the Topics. Returns what the user asked of the Notable.
    fn header(
        &self,
        ui: &mut Ui,
        topics: &[Topic],
        notables: &Notables,
        events: &mut Vec<Event>,
    ) -> Option<NotableAsk> {
        let shown = self.person.shown();
        let item = NotableItem::Person(self.id);
        let mut asked = None;
        ui.horizontal(|ui| {
            let name = shown.map_or(&self.name, Person::name).as_str();
            let heading = ui.label(RichText::new(name).size(26.0).strong());
            heading_marker(ui, &heading, notables.of(item));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.person.is_saving() {
                    pending_label(ui, "Saving…");
                } else if shown.is_some() {
                    if row_button(ui, "Edit", || format!("Edit {name}")).clicked() {
                        events.push(Event::OpenEdit);
                    }
                    asked = notables.button(ui, item, name);
                }
            });
        });
        let person = shown?;
        if !person.note().is_empty() {
            ui.label(RichText::new(person.note()).size(15.0).weak().italics());
        }
        if !person.topics().is_empty() {
            ui.add_space(6.0);
            topic_chips(ui, topics, person.topics(), CHIPS_WIDTH);
        }
        asked
    }

    fn history(&mut self, ui: &mut Ui, events: &mut Vec<Event>) {
        let interactions: &[Interaction] = match &self.history {
            History::Loading => &[],
            History::Loaded(interactions) => interactions,
            History::Failed(message) => {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Could not load the interactions. {message}"))
                        .color(ERROR_COLOR),
                );
                &[]
            }
        };
        let added: Vec<&Interaction> = self
            .sending
            .iter()
            .map(|s| &s.interaction)
            .filter(|i| !interactions.iter().any(|stored| stored.id() == i.id()))
            .collect();
        ui.add_space(SECTION_GAP);
        ui.horizontal(|ui| {
            fitted_label(
                ui,
                RichText::new("Interactions").size(15.5).strong(),
                Role::Heading,
            );
            let count = interactions.len() + added.len();
            fitted_label(ui, RichText::new(count.to_string()).weak(), Role::Label);
        });
        ui.add_space(6.0);
        if add_form(ui, &mut self.adding) {
            events.push(Event::Add);
        }
        ui.add_space(6.0);
        if interactions.is_empty() && added.is_empty() {
            if let History::Loaded(_) = self.history {
                ui.add_space(4.0);
                ui.label(RichText::new("No interactions yet. Add the first above.").weak());
            }
            return;
        }
        let (sending, editing) = (&self.sending, &mut self.editing);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let line = ui.visuals().widgets.noninteractive.bg_stroke;
            ui.painter()
                .hline(ui.max_rect().x_range(), ui.cursor().top(), line);
            for interaction in added {
                interaction_row(ui, interaction, true);
            }
            for stored in interactions {
                let id = stored.id();
                if let Some((_, form)) = editing.as_mut().filter(|(at, _)| *at == id) {
                    if let Some(event) = edit_row(ui, form) {
                        events.push(event);
                    }
                    continue;
                }
                let sent = sending.iter().find(|s| s.interaction.id() == id);
                let shown = sent.map_or(stored, |s| &s.interaction);
                if interaction_row(ui, shown, sent.is_some()) {
                    events.push(Event::OpenRow(stored.clone()));
                }
            }
        });
    }

    /// Returns true when the user asked to go back to the list.
    fn handle(&mut self, event: Event, ui: &Ui, worker: &Worker, today: NaiveDate) -> bool {
        match event {
            Event::Back => return true,
            Event::OpenEdit => {
                if let Some(person) = self.person.shown() {
                    self.edit = Some(PersonForm::of(person));
                    self.notice = None;
                    ui.memory_mut(|m| m.request_focus(name_field_id()));
                }
            }
            Event::Edit(FormEvent::Cancel) => self.edit = None,
            Event::Edit(FormEvent::Submit) => {
                let (Some(form), Some(person)) = (&mut self.edit, self.person.shown()) else {
                    return false;
                };
                let Some((name, note, topics)) = form.parse() else {
                    return false;
                };
                let edit = PersonEdit::between(person, name, note, topics);
                self.edit = None;
                if let Some(edit) = edit {
                    let effects = self.person.edit(edit);
                    self.run(effects, worker);
                }
            }
            Event::Add => {
                let Some(on) = self.adding.parse() else {
                    return false;
                };
                let interaction = Interaction::new(
                    InteractionId::new(),
                    self.id,
                    on,
                    &self.adding.note,
                    TopicSet::empty(),
                );
                self.send(
                    Command::AddInteraction(interaction.clone()),
                    interaction,
                    worker,
                );
                self.adding = InteractionForm::on(today);
                ui.memory_mut(|m| m.request_focus(new_note_id()));
            }
            Event::OpenRow(interaction) => {
                self.editing = Some((interaction.id(), InteractionForm::of(&interaction)));
                ui.memory_mut(|m| m.request_focus(edit_note_id()));
            }
            Event::CancelRow => self.editing = None,
            Event::SaveRow => {
                let Some((id, form)) = &mut self.editing else {
                    return false;
                };
                let Some(on) = form.parse() else {
                    return false;
                };
                let interaction =
                    Interaction::new(*id, self.id, on, &form.note, form.topics.clone());
                self.editing = None;
                self.send(
                    Command::EditInteraction(interaction.clone()),
                    interaction,
                    worker,
                );
            }
        }
        false
    }

    fn send(&mut self, command: Command, interaction: Interaction, worker: &Worker) {
        self.notice = None;
        self.sending
            .retain(|s| s.interaction.id() != interaction.id());
        self.sending.push(Sending {
            interaction,
            stored: false,
        });
        worker.send(command);
    }
}

/// The date, defaulting to today, the note, and **Add interaction**.
/// Returns whether the user asked to add it.
fn add_form(ui: &mut Ui, form: &mut InteractionForm) -> bool {
    let asked = ui
        .horizontal(|ui| {
            let date = ui
                .add(
                    TextEdit::singleline(&mut form.on)
                        .hint_text("YYYY-MM-DD")
                        .desired_width(DATE_FIELD_WIDTH),
                )
                .accessible_name("Date of the new interaction");
            let button_width = 130.0;
            let note = ui
                .add(
                    TextEdit::singleline(&mut form.note)
                        .id(new_note_id())
                        .hint_text("What you talked about")
                        .desired_width(ui.available_width() - button_width),
                )
                .accessible_name("Note of the new interaction");
            if date.changed() || note.changed() {
                form.error = None;
            }
            let entered =
                (date.lost_focus() || note.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.button("Add interaction").clicked()
            })
            .inner
                || entered
        })
        .inner;
    if let Some(error) = &form.error {
        ui.label(RichText::new(error).color(ERROR_COLOR));
    }
    asked
}

/// One interaction: its date, its note, and **Edit**, or "Saving…" while
/// a change to it is on its way. Returns whether the user asked to edit it.
fn interaction_row(ui: &mut Ui, interaction: &Interaction, saving: bool) -> bool {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    if !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size)) {
        ui.allocate_space(size);
        return false;
    }
    let date = interaction.on().format("%-d %b %Y").to_string();
    let mut asked = false;
    let rect = ui
        .allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            ui.add_space(ROW_PADDING);
            if saving {
                pending_label(ui, "Saving…");
            } else {
                asked =
                    row_button(ui, "Edit", || format!("Edit the interaction on {date}")).clicked();
            }
            let gap = ui.spacing().item_spacing.x;
            let width = ui.available_width() - ROW_PADDING - DATE_WIDTH - 2.0 * gap;
            let note = if interaction.note().is_empty() {
                RichText::new("No note").weak().italics()
            } else {
                RichText::new(interaction.note())
            };
            let note = if saving { note.weak() } else { note };
            title_label(ui, note.size(14.5), width, Role::ListItem);
            ui.allocate_ui_with_layout(
                vec2(DATE_WIDTH, size.y),
                Layout::left_to_right(Align::Center),
                |ui| {
                    weak_note(ui, date.clone());
                },
            );
        })
        .response
        .rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    asked
}

/// An interaction open for editing in its row: its date and note fields,
/// **Save**, and **Cancel**. The last edit wins.
fn edit_row(ui: &mut Ui, form: &mut InteractionForm) -> Option<Event> {
    let size = vec2(ui.available_width(), ROW_HEIGHT + 6.0);
    let mut asked = None;
    let rect = ui
        .allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(size);
            ui.add_space(ROW_PADDING);
            if ui
                .button("Cancel")
                .accessible_name("Cancel editing the interaction")
                .clicked()
            {
                asked = Some(Event::CancelRow);
            }
            let save = ui
                .button("Save")
                .accessible_name("Save the interaction")
                .clicked();
            if let Some(error) = &form.error {
                ui.label(RichText::new(error).color(ERROR_COLOR));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let date = ui
                    .add(
                        TextEdit::singleline(&mut form.on)
                            .hint_text("YYYY-MM-DD")
                            .desired_width(DATE_FIELD_WIDTH),
                    )
                    .accessible_name("Date of the interaction");
                let note = ui
                    .add(
                        TextEdit::singleline(&mut form.note)
                            .id(edit_note_id())
                            .desired_width(ui.available_width()),
                    )
                    .accessible_name("Note of the interaction");
                if date.changed() || note.changed() {
                    form.error = None;
                }
                let entered = (date.lost_focus() || note.lost_focus())
                    && ui.input(|i| i.key_pressed(Key::Enter));
                if (save || entered) && asked.is_none() {
                    asked = Some(Event::SaveRow);
                }
            });
        })
        .response
        .rect;
    let line = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    asked
}

fn new_note_id() -> Id {
    Id::unique("new_interaction_note")
}

fn edit_note_id() -> Id {
    Id::unique("edit_interaction_note")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(raw: &str) -> NaiveDate {
        NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn last_spoke_drops_this_years_year_and_keeps_another() {
        let today = date("2027-01-11");
        assert_eq!(
            last_spoke(Some(date("2027-01-03")), today),
            "Last spoke 3 Jan"
        );
        assert_eq!(
            last_spoke(Some(date("2026-12-30")), today),
            "Last spoke 30 Dec 2026"
        );
        assert_eq!(last_spoke(None, today), "No interactions yet");
    }

    fn person(name: &str, note: &str) -> Person {
        Person::create(
            PersonId::new(),
            PersonName::parse(name).unwrap(),
            note,
            TopicSet::empty(),
        )
    }

    #[test]
    fn an_edit_replayed_on_a_newer_person_keeps_the_fields_it_did_not_change() {
        let mine = person("Maya", "Coach");
        let edit = PersonEdit::between(
            &mine,
            PersonName::parse("Coach Maya").unwrap(),
            "Coach".to_owned(),
            TopicSet::empty(),
        )
        .expect("the name changed");
        let mut theirs = mine.clone();
        theirs.edit(
            mine.name().clone(),
            "Track coach, Tuesdays",
            TopicSet::empty(),
        );
        edit.apply(&mut theirs).unwrap();
        assert_eq!(theirs.name().as_str(), "Coach Maya");
        assert_eq!(theirs.note(), "Track coach, Tuesdays");
    }

    #[test]
    fn a_form_that_changes_nothing_makes_no_edit() {
        let maya = person("Maya", "Coach");
        let same = PersonEdit::between(
            &maya,
            maya.name().clone(),
            "Coach".to_owned(),
            TopicSet::empty(),
        );
        assert!(same.is_none());
    }
}
