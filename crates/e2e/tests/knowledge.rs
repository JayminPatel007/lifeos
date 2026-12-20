//! The `knowledge` scenario: one sequential run through the Knowledge Zone
//! against the real stack. Part `topics` makes the Topic "Running". Part
//! `neurobits` adds a book and a note to it, moves the book through the
//! media pipeline and rates it, and opens the Topic page. Part `people`
//! adds Coach Maya with two interactions, gives an Action and a Goal the
//! Topic through their rows' Topics… menus, and checks that the full Topic
//! page survives a server restart and a rebuilt App.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, shot, wait_for_label, wait_until};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{GoalStatus, MediaStage, NeuroBitKind, Priority};

const SCENARIO: &str = "knowledge";
const TODAY: &str = "2027-01-11";
const WAIT: Duration = Duration::from_secs(10);
const RUNNING: &str = "Running";
const RUNNING_ABOUT: &str = "Training, races, and running well for decades.";
const BOOK: &str = "Born to Run";
const BOOK_URL: &str = "https://www.goodreads.com/book/show/6289283-born-to-run";
const DRILLS: &str = "Cadence drills";
const DRILLS_BODY: &str =
    "Count steps for 30 seconds, aim for 85 to 90.\nShorter strides, quicker feet.";
const DRILLS_ROW: &str = "Cadence drills, Count steps for 30 seconds, aim for 85 to 90.";
const STAGES: [&str; 3] = ["Plan", "Viewing", "Completed"];
/// The Topic page of part `neurobits`.
const BOTH_BITS: [(&str, &str); 2] = [("Media", BOOK), ("Notes", DRILLS)];
const MAYA: &str = "Coach Maya";
const MAYA_NOTE: &str = "Track coach at the running club, Tuesdays and Thursdays.";
const FIRST_RUN_ON: &str = "2027-01-04";
const FIRST_RUN: &str = "First run together at the track";
const FIRST_RUN_EDITED: &str = "First run together, 5 km at the track";
const PLAN_TALK: &str = "Talked through the 10K plan";
const LAST_SPOKE: &str = "Last spoke 11 Jan";
const SHOES: &str = "Order running shoes";
const ASPIRATION: &str = "Health that lasts";
const GOAL: &str = "Run a 10K";
/// The full Topic page, top to bottom: each row's title under its heading.
const FULL_PAGE: [(&str, &str); 5] = [
    ("Goals", GOAL),
    ("Open Actions", SHOES),
    ("Media", BOOK),
    ("Notes", DRILLS),
    ("People", MAYA),
];

#[test]
fn knowledge() {
    let mut stack = Stack::start();
    seed(&stack);
    let mut harness = topics(&stack);
    neurobits(&stack, &mut harness);
    people(&mut harness);
    restart(&mut stack, harness);
}

/// The Action and the Goal that part `people` gives the Topic, stored
/// before the App starts so its zones list them.
fn seed(stack: &Stack) {
    stack.focus_api().create_action(SHOES, TODAY, Priority::P2);
    let mut alignment = stack.alignment_api();
    let aspiration = alignment.create_aspiration(ASPIRATION, "To keep up with my kids");
    let goal = alignment.create_goal(&aspiration, GOAL, "2027-06-30");
    alignment.set_goal_status(&goal, GoalStatus::Active);
}

/// Part `topics`: the Knowledge tab opens on its Topics. A new Topic lists
/// with its description and nothing linked, and a second Topic with the
/// same title in another case is refused inline.
fn topics(stack: &Stack) -> Harness<'static, App> {
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Knowledge");
    wait_for_label(
        &mut harness,
        "No Topics yet. Name the first one above.",
        WAIT,
    );
    type_into(&mut harness, "New topic", RUNNING);
    type_into(&mut harness, "What it gathers", RUNNING_ABOUT);
    harness.get_by_label("Create").click();
    wait_until(&mut harness, "the saved Topic", WAIT, |h| {
        h.query_by_label(&format!("Open {RUNNING}")).is_some()
            && h.query_by_label("Nothing linked yet").is_some()
    });
    harness.get_by_label(RUNNING_ABOUT);
    shot(&mut harness, SCENARIO, "topics");

    type_into(&mut harness, "New topic", "running");
    harness.get_by_label("Create").click();
    wait_for_label(&mut harness, "Already a Topic.", WAIT);
    assert_eq!(
        harness.query_all_by_label_contains("Open ").count(),
        1,
        "one Topic is listed"
    );
    replace_text(&mut harness, "New topic", "");
    assert!(
        harness.query_by_label("Already a Topic.").is_none(),
        "typing clears the error"
    );
    harness
}

/// Part `neurobits`: the book and the note join "Running" through the New
/// NeuroBit form. The book moves from Plan to Viewing to Completed, each
/// card offering only the moves its stage allows, and takes 4 stars over
/// another client's rating. The Topic page lists both under their kinds,
/// and reads again whenever the tab shows.
fn neurobits(stack: &Stack, harness: &mut Harness<'_, App>) {
    let mut knowledge = stack.knowledge_api();
    open_section(harness, "NeuroBits");
    wait_for_label(
        harness,
        "No NeuroBits yet. Add the first with New NeuroBit.",
        WAIT,
    );

    harness.get_by_label("New NeuroBit").click();
    wait_until(harness, "the New NeuroBit form", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Title")
            .is_some()
    });
    assert_eq!(
        chosen(harness, "Media"),
        Some(true),
        "Media is the default kind"
    );
    type_into(harness, "Title", BOOK);
    type_into(harness, "URL", BOOK_URL);
    harness.get_by_label(&format!("Topic {RUNNING}")).click();
    harness.step();
    harness.get_by_label("Create").click();
    wait_for_card(harness, BOOK, "Plan", &["Start", "Complete"]);

    harness.get_by_label("New NeuroBit").click();
    wait_until(harness, "the New NeuroBit form", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Title")
            .is_some()
    });
    harness.get_by_label("Note").click();
    wait_until(harness, "the Body field", WAIT, |h| {
        h.query_by_role_and_label(Role::MultilineTextInput, "Body")
            .is_some()
    });
    type_into(harness, "Title", DRILLS);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Body")
        .focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Body")
        .type_text(DRILLS_BODY);
    harness.step();
    harness.get_by_label(&format!("Topic {RUNNING}")).click();
    harness.step();
    harness.get_by_label("Create").click();
    wait_until(harness, "the saved Note", WAIT, |h| {
        settled(h) && h.query_by_label(DRILLS_ROW).is_some()
    });

    harness.get_by_label(&format!("Start {BOOK}")).click();
    wait_for_card(harness, BOOK, "Viewing", &["Complete"]);
    harness.get_by_label(&format!("Complete {BOOK}")).click();
    wait_for_card(harness, BOOK, "Completed", &["Rewatch"]);
    assert_eq!(rating(harness, BOOK), None, "Completed starts unrated");

    // Another client rates the book first, so the App's save is stale. It
    // reads the NeuroBits again and rates once more on the newer book.
    let theirs = knowledge.revise_neurobit(BOOK, |save| save.rating = Some(2));
    assert_eq!(theirs.version, 4);
    harness
        .get_by_label(&format!("Rate {BOOK} 4 stars"))
        .click();
    harness.step();
    wait_until(harness, "the book rated 4", WAIT, |h| {
        settled(h) && rating(h, BOOK) == Some(4)
    });
    assert!(
        harness.query_by_label_contains("Someone else").is_none(),
        "the retried save shows no message"
    );
    harness.get_by_label(DRILLS_ROW);
    shot(harness, SCENARIO, "media-pipeline");

    open_section(harness, "Topics");
    wait_for_label(harness, "2 NeuroBits", WAIT);
    harness.get_by_label(&format!("Open {RUNNING}")).click();
    wait_for_page(harness, &BOTH_BITS);
    shot(harness, SCENARIO, "topic-page");

    // The page reads again each time the tab shows, so a link changed
    // elsewhere shows on the way back.
    let running = topic_id(&mut knowledge);
    open_tab(harness, "Focus Zone");
    knowledge.revise_neurobit(DRILLS, |save| save.topic_ids.clear());
    open_tab(harness, "Knowledge");
    wait_for_page(harness, &BOTH_BITS[..1]);
    open_tab(harness, "Focus Zone");
    knowledge.revise_neurobit(DRILLS, |save| save.topic_ids = vec![running.clone()]);
    open_tab(harness, "Knowledge");
    wait_for_page(harness, &BOTH_BITS);
}

/// Part `people`: Coach Maya joins "Running" through the New person form,
/// takes a note through Edit, and two interactions, the first dated back
/// and then edited in its row. Her page lists them newest first, and the
/// People list says when you last spoke. Then the Action "Order running
/// shoes" and the Goal "Run a 10K" take the Topic through their rows'
/// Topics… menus, and the Topic page shows all of it.
fn people(harness: &mut Harness<'_, App>) {
    harness.get_by_label("Back to Topics").click();
    open_section(harness, "People");
    wait_for_label(
        harness,
        "No people yet. Add the first with New person.",
        WAIT,
    );
    harness.get_by_label("New person").click();
    wait_until(harness, "the New person form", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Name").is_some()
    });
    type_into(harness, "Name", MAYA);
    harness.get_by_label(&format!("Topic {RUNNING}")).click();
    harness.step();
    harness.get_by_label("Create").click();
    wait_until(harness, "Coach Maya in the list", WAIT, |h| {
        settled(h)
            && h.query_by_label(&format!("Open {MAYA}")).is_some()
            && h.query_by_label("No interactions yet").is_some()
    });

    harness.get_by_label(&format!("Open {MAYA}")).click();
    wait_until(harness, "Coach Maya's page", WAIT, |h| {
        h.query_by_label("Back to People").is_some()
            && h.query_by_role_and_label(Role::Label, RUNNING).is_some()
            && h.query_by_label("No interactions yet. Add the first above.")
                .is_some()
    });
    harness.get_by_label(&format!("Edit {MAYA}")).click();
    wait_until(harness, "the Edit form", WAIT, |h| {
        h.query_by_role_and_label(Role::MultilineTextInput, "Note")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note")
        .focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note")
        .type_text(MAYA_NOTE);
    harness.step();
    harness.get_by_label("Save").click();
    wait_until(harness, "the saved note", WAIT, |h| {
        settled(h)
            && h.query_by_label(MAYA_NOTE).is_some()
            && h.query_by_label(&format!("Edit {MAYA}")).is_some()
    });

    assert_eq!(
        new_interaction_date(harness).as_deref(),
        Some(TODAY),
        "a new interaction is dated today"
    );
    replace_text(harness, "Date of the new interaction", FIRST_RUN_ON);
    type_into(harness, "Note of the new interaction", FIRST_RUN);
    harness.get_by_label("Add interaction").click();
    wait_until(harness, "the first interaction", WAIT, |h| {
        settled(h) && interactions(h) == [FIRST_RUN]
    });
    assert_eq!(
        new_interaction_date(harness).as_deref(),
        Some(TODAY),
        "the form is ready for the next one, dated today"
    );
    type_into(harness, "Note of the new interaction", PLAN_TALK);
    harness.key_press(Key::Enter);
    wait_until(harness, "both interactions, newest first", WAIT, |h| {
        settled(h) && interactions(h) == [PLAN_TALK, FIRST_RUN]
    });

    harness
        .get_by_label("Edit the interaction on 4 Jan 2027")
        .click();
    wait_until(harness, "the interaction open in its row", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Note of the interaction")
            .is_some()
    });
    replace_text(harness, "Note of the interaction", FIRST_RUN_EDITED);
    harness.get_by_label("Save the interaction").click();
    wait_until(harness, "the edited interaction", WAIT, |h| {
        settled(h) && interactions(h) == [PLAN_TALK, FIRST_RUN_EDITED]
    });
    harness.get_by_label("4 Jan 2027");
    harness.get_by_label("11 Jan 2027");
    shot(harness, SCENARIO, "person");

    harness.get_by_label("Back to People").click();
    wait_for_label(harness, LAST_SPOKE, WAIT);

    action_topic(harness);
    goal_topic(harness);
}

/// The Focus Zone Action "Order running shoes" takes "Running" through its
/// Topics… menu, and its row shows the chip beside the title.
fn action_topic(harness: &mut Harness<'_, App>) {
    open_tab(harness, "Focus Zone");
    wait_until(harness, "the Action's Topics… button", WAIT, |h| {
        h.query_by_label(&topics_button(SHOES)).is_some()
    });
    assert_eq!(chips_of(harness, SHOES), None, "no chips yet");
    choose_topic(harness, SHOES, RUNNING);
    wait_until(harness, "the Running chip on the Action", WAIT, |h| {
        settled(h) && chips_of(h, SHOES).as_deref() == Some(RUNNING)
    });
    assert_on_one_row(harness, SHOES);
    shot(harness, SCENARIO, "action-topic");
}

/// The Goal "Run a 10K" takes "Running" through the dashboard's Topics…
/// menu. The Topic page then shows the Goal, the Action, both NeuroBits,
/// and Coach Maya with her last interaction.
fn goal_topic(harness: &mut Harness<'_, App>) {
    open_tab(harness, "Alignment Zone");
    let open = format!("Open {ASPIRATION}");
    wait_for_label(harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_until(harness, "the Goal's Topics… button", WAIT, |h| {
        h.query_by_label(&topics_button(GOAL)).is_some()
    });
    choose_topic(harness, GOAL, RUNNING);
    wait_until(harness, "the Running chip on the Goal", WAIT, |h| {
        settled(h)
            && h.query_by_label("Updating…").is_none()
            && chips_of(h, GOAL).as_deref() == Some(RUNNING)
    });

    open_tab(harness, "Knowledge");
    open_section(harness, "Topics");
    wait_for_label(harness, "1 Goal · 1 Action · 2 NeuroBits · 1 Person", WAIT);
    harness.get_by_label(&format!("Open {RUNNING}")).click();
    wait_for_full_page(harness);
    shot(harness, SCENARIO, "topic-page-full");
}

/// After a server restart, a rebuilt App shows the full Topic page as it
/// was, the book's stage and rating, and the chip on the Action. The server
/// agrees on all of it.
fn restart(stack: &mut Stack, harness: Harness<'static, App>) {
    drop(harness);
    stack.restart_server();
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Knowledge");
    wait_until(&mut harness, "the Topic after a restart", WAIT, |h| {
        h.query_by_label(&format!("Open {RUNNING}")).is_some()
            && h.query_by_label("1 Goal · 1 Action · 2 NeuroBits · 1 Person")
                .is_some()
            && h.query_by_label(RUNNING_ABOUT).is_some()
    });
    harness.get_by_label(&format!("Open {RUNNING}")).click();
    wait_for_full_page(&mut harness);
    harness.get_by_label("Rated 4 of 5");
    shot(&mut harness, SCENARIO, "after-restart");

    harness.get_by_label("Back to Topics").click();
    open_section(&mut harness, "NeuroBits");
    wait_for_card(&mut harness, BOOK, "Completed", &["Rewatch"]);
    assert_eq!(rating(&harness, BOOK), Some(4));
    harness.get_by_label(DRILLS_ROW);
    open_tab(&mut harness, "Focus Zone");
    wait_until(&mut harness, "the chip on the Action", WAIT, |h| {
        chips_of(h, SHOES).as_deref() == Some(RUNNING)
    });

    let mut knowledge = stack.knowledge_api();
    let running = topic_id(&mut knowledge);
    let topics = knowledge.list_topics();
    let summary = &topics[0];
    let topic = summary.topic.as_ref().expect("a summary has its Topic");
    assert_eq!(
        (
            topics.len(),
            topic.title.as_str(),
            topic.description.as_str()
        ),
        (1, RUNNING, RUNNING_ABOUT)
    );
    assert_eq!(
        (
            summary.goals,
            summary.actions,
            summary.neurobits,
            summary.people
        ),
        (1, 1, 2, 1)
    );
    let book = knowledge.neurobit(BOOK);
    assert_eq!(book.kind, i32::from(NeuroBitKind::Media));
    assert_eq!(book.stage, Some(MediaStage::Completed.into()));
    assert_eq!(book.rating, Some(4));
    assert_eq!(book.version, 5, "their rating, then ours");
    assert_eq!(book.url, BOOK_URL);
    assert_eq!(book.topic_ids, std::slice::from_ref(&running));
    let drills = knowledge.neurobit(DRILLS);
    assert_eq!(drills.kind, i32::from(NeuroBitKind::Note));
    assert_eq!(drills.body, DRILLS_BODY);
    assert_eq!(drills.topic_ids, std::slice::from_ref(&running));

    let maya = knowledge.person(MAYA);
    let person = maya.person.as_ref().expect("GetPerson returns the Person");
    assert_eq!(
        (person.note.as_str(), person.version),
        (MAYA_NOTE, 2),
        "created, then the note saved once"
    );
    assert_eq!(person.topic_ids, std::slice::from_ref(&running));
    let history: Vec<(&str, &str)> = maya
        .interactions
        .iter()
        .map(|i| (i.on.as_str(), i.note.as_str()))
        .collect();
    assert_eq!(
        history,
        [(TODAY, PLAN_TALK), (FIRST_RUN_ON, FIRST_RUN_EDITED)]
    );

    let page = knowledge.topic_page(&running, TODAY);
    let goals: Vec<&str> = page.goals.iter().map(|g| g.title.as_str()).collect();
    let actions: Vec<&str> = page.open_actions.iter().map(|a| a.title.as_str()).collect();
    let bits: Vec<&str> = page.neurobits.iter().map(|b| b.title.as_str()).collect();
    let people: Vec<(&str, Option<&str>)> = page
        .people
        .iter()
        .map(|p| {
            let name = p.person.as_ref().map_or("", |p| p.name.as_str());
            (name, p.last_interaction.as_deref())
        })
        .collect();
    assert_eq!(goals, [GOAL]);
    assert_eq!(actions, [SHOES]);
    assert_eq!(bits, [BOOK, DRILLS]);
    assert_eq!(people, [(MAYA, Some(TODAY))]);
}

/// The interactions on a Person's page, top to bottom, by note.
fn interactions(harness: &Harness<'_, App>) -> Vec<String> {
    let mut rows: Vec<(f32, String)> = harness
        .query_all_by_role(Role::ListItem)
        .filter_map(|n| Some((n.rect().top(), n.accesskit_node().label()?)))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, note)| note).collect()
}

fn new_interaction_date(harness: &Harness<'_, App>) -> Option<String> {
    harness
        .get_by_role_and_label(Role::TextInput, "Date of the new interaction")
        .value()
}

fn topics_button(title: &str) -> String {
    format!("Choose Topics for {title}")
}

/// The Topics the chips on the row titled `title` name, if it has any.
fn chips_of(harness: &Harness<'_, App>, title: &str) -> Option<String> {
    harness.query_by_label(&topics_button(title))?.value()
}

/// Opens the Topics… menu of the row titled `title` and checks `topic`.
fn choose_topic(harness: &mut Harness<'_, App>, title: &str, topic: &str) {
    harness.get_by_label(&topics_button(title)).click();
    wait_until(
        harness,
        &format!("the Topics menu of {title:?}"),
        WAIT,
        |h| h.query_by_role_and_label(Role::CheckBox, topic).is_some(),
    );
    harness.get_by_role_and_label(Role::CheckBox, topic).click();
    harness.step();
}

/// The chips of the row titled `title` sit on the same line as its title.
fn assert_on_one_row(harness: &Harness<'_, App>, title: &str) {
    let chips = harness.get_by_label(&topics_button(title)).rect();
    let row = harness.get_by_role_and_label(Role::Label, title).rect();
    assert!(
        chips.y_range().contains(row.center().y) && chips.left() >= row.right(),
        "the chips {chips:?} sit right of the title {row:?} on its row"
    );
}

/// Waits until the Topic page shows every part of `FULL_PAGE`, and Coach
/// Maya's row says when you last spoke.
fn wait_for_full_page(harness: &mut Harness<'_, App>) {
    wait_for_page(harness, &FULL_PAGE);
    let maya = harness.get_by_role_and_label(Role::ListItem, MAYA).rect();
    let spoke = harness.get_by_label(LAST_SPOKE).rect();
    assert!(
        spoke.y_range().contains(maya.center().y),
        "Coach Maya's row says {LAST_SPOKE:?}"
    );
}

/// A fresh client `App` against the stack's server, with its clock on TODAY.
fn open_app(stack: &Stack) -> Harness<'static, App> {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(move |cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness
}

/// Clicks the zone tab or Knowledge section `name` and waits until it shows.
fn select_tab(harness: &mut Harness<'_, App>, name: &str) {
    wait_until(harness, &format!("the {name} tab"), WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, name).is_some()
    });
    harness.get_by_role_and_label(Role::Tab, name).click();
    wait_until(harness, &format!("{name} selected"), WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, name)
            .is_some_and(|n| n.accesskit_node().is_selected() == Some(true))
    });
}

fn open_tab(harness: &mut Harness<'_, App>, zone: &str) {
    select_tab(harness, zone);
}

fn open_section(harness: &mut Harness<'_, App>, section: &str) {
    select_tab(harness, section);
}

fn settled(harness: &Harness<'_, App>) -> bool {
    harness.query_by_label("Saving…").is_none()
}

/// The verbs of the moves the card titled `title` offers, left to right:
/// every button named "<verb> <title>".
fn moves(harness: &Harness<'_, App>, title: &str) -> Vec<String> {
    let suffix = format!(" {title}");
    let mut buttons: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|n| {
            let label = n.accesskit_node().label()?;
            let verb = label.strip_suffix(&suffix)?;
            Some((n.rect().left(), verb.to_owned()))
        })
        .collect();
    buttons.sort_by(|a, b| a.0.total_cmp(&b.0));
    buttons.into_iter().map(|(_, verb)| verb).collect()
}

/// The pipeline column whose heading sits over the card titled `title`.
fn column_of(harness: &Harness<'_, App>, title: &str) -> Option<String> {
    let card = harness.query_by_role_and_label(Role::ListItem, title)?;
    let x = card.rect().left() + 1.0;
    STAGES
        .into_iter()
        .find(|stage| {
            harness
                .query_by_role_and_label(Role::Heading, stage)
                .is_some_and(|h| h.rect().x_range().contains(x))
        })
        .map(str::to_owned)
}

/// Waits until nothing is saving and the card titled `title` sits in the
/// column `stage` offering exactly `offered`.
fn wait_for_card(harness: &mut Harness<'_, App>, title: &str, stage: &str, offered: &[&str]) {
    wait_until(
        harness,
        &format!("{title} in {stage} offering {offered:?}"),
        WAIT,
        |h| {
            settled(h)
                && column_of(h, title).as_deref() == Some(stage)
                && moves(h, title) == offered
        },
    );
}

/// The rating the stars of the card titled `title` show, if any.
fn rating(harness: &Harness<'_, App>, title: &str) -> Option<u8> {
    (1..=5).find(|n| {
        let stars = if *n == 1 { "star" } else { "stars" };
        harness
            .query_by_role_and_label(Role::RadioButton, &format!("Rate {title} {n} {stars}"))
            .is_some_and(|s| s.accesskit_node().toggled() == Some(Toggled::True))
    })
}

/// Whether the radio button `name` is chosen, if it shows.
fn chosen(harness: &Harness<'_, App>, name: &str) -> Option<bool> {
    let node = harness.query_by_role_and_label(Role::RadioButton, name)?;
    Some(node.accesskit_node().toggled() == Some(Toggled::True))
}

/// Waits until the Topic page lists exactly the titles of `rows`, top to
/// bottom, each under its heading: the nearest heading above it, such as
/// "Media" for the book.
fn wait_for_page(harness: &mut Harness<'_, App>, rows: &[(&str, &str)]) {
    wait_until(
        harness,
        &format!("the Topic page with {rows:?}"),
        WAIT,
        |h| {
            let by_top = |role: Role| {
                let mut nodes: Vec<(f32, String)> = h
                    .query_all_by_role(role)
                    .filter_map(|n| Some((n.rect().top(), n.accesskit_node().label()?)))
                    .collect();
                nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
                nodes
            };
            let listed = by_top(Role::ListItem);
            let headings = by_top(Role::Heading);
            h.query_by_label("Back to Topics").is_some()
                && listed.len() == rows.len()
                && listed
                    .iter()
                    .zip(rows)
                    .all(|((top, title), (heading, want))| {
                        let above = headings.iter().rfind(|(at, _)| at < top);
                        title == want && above.is_some_and(|(_, h)| h == heading)
                    })
        },
    );
}

fn topic_id(knowledge: &mut e2e::KnowledgeApi) -> String {
    let topics = knowledge.list_topics();
    let summary = topics
        .iter()
        .find(|s| s.topic.as_ref().is_some_and(|t| t.title == RUNNING))
        .expect("Running is stored");
    summary.topic.as_ref().unwrap().id.clone()
}

fn type_into(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::TextInput, name)
        .type_text(text);
    harness.step();
}

/// Selects everything in the field labelled `name` and types `text` over it.
fn replace_text(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.step();
    harness.key_press(Key::Backspace);
    harness.step();
    if !text.is_empty() {
        type_into(harness, name, text);
    }
}
