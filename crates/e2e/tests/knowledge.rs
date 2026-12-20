//! The `knowledge` scenario: one sequential run through the Knowledge tab
//! against the real stack. Part `topics` makes the Topic "Running", and
//! part `neurobits` adds a book and a note to it, moves the book through
//! the media pipeline and rates it, opens the Topic page, and checks it
//! all survives a rebuilt App.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, shot, wait_for_label, wait_until};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{MediaStage, NeuroBitKind};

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

#[test]
fn knowledge() {
    let stack = Stack::start();
    let mut harness = topics(&stack);
    neurobits(&stack, &mut harness);
    rebuild(&stack, harness);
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
    wait_for_page(harness, &[BOOK, DRILLS]);
    harness.get_by_label("Rated 4 of 5");
    shot(harness, SCENARIO, "topic-page");

    // The page reads again each time the tab shows, so a link changed
    // elsewhere shows on the way back.
    let running = topic_id(&mut knowledge);
    open_tab(harness, "Focus Zone");
    knowledge.revise_neurobit(DRILLS, |save| save.topic_ids.clear());
    open_tab(harness, "Knowledge");
    wait_for_page(harness, &[BOOK]);
    open_tab(harness, "Focus Zone");
    knowledge.revise_neurobit(DRILLS, |save| save.topic_ids = vec![running.clone()]);
    open_tab(harness, "Knowledge");
    wait_for_page(harness, &[BOOK, DRILLS]);
}

/// A rebuilt App shows the Topic, both NeuroBits, the book's stage, and
/// its rating as they were. The server agrees.
fn rebuild(stack: &Stack, harness: Harness<'static, App>) {
    drop(harness);
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Knowledge");
    wait_until(&mut harness, "the Topic after a rebuild", WAIT, |h| {
        h.query_by_label(&format!("Open {RUNNING}")).is_some()
            && h.query_by_label("2 NeuroBits").is_some()
            && h.query_by_label(RUNNING_ABOUT).is_some()
    });
    harness.get_by_label(&format!("Open {RUNNING}")).click();
    wait_for_page(&mut harness, &[BOOK, DRILLS]);
    harness.get_by_label("Rated 4 of 5");
    harness.get_by_label("Back to Topics").click();
    open_section(&mut harness, "NeuroBits");
    wait_for_card(&mut harness, BOOK, "Completed", &["Rewatch"]);
    assert_eq!(rating(&harness, BOOK), Some(4));
    harness.get_by_label(DRILLS_ROW);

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
    assert_eq!(summary.neurobits, 2);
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
    let page = knowledge.topic_page(&running, TODAY);
    let titles: Vec<&str> = page.neurobits.iter().map(|b| b.title.as_str()).collect();
    assert_eq!(titles, [BOOK, DRILLS]);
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

/// Waits until the Topic page lists exactly `titles`, each under its kind:
/// the book under Media and the note under Notes.
fn wait_for_page(harness: &mut Harness<'_, App>, titles: &[&str]) {
    let kind_of = |title: &str| if title == BOOK { "Media" } else { "Notes" };
    wait_until(
        harness,
        &format!("the Topic page with {titles:?}"),
        WAIT,
        |h| {
            let top = |role: Role, label: &str| {
                h.query_by_role_and_label(role, label)
                    .map(|n| n.rect().top())
            };
            let listed: Vec<String> = h
                .query_all_by_role(Role::ListItem)
                .filter_map(|n| n.accesskit_node().label())
                .collect();
            h.query_by_label("Back to Topics").is_some()
                && listed == titles
                && titles.iter().all(|title| {
                    let kind = kind_of(title);
                    let (Some(heading), Some(row)) =
                        (top(Role::Heading, kind), top(Role::ListItem, title))
                    else {
                        return false;
                    };
                    let next = ["Media", "Notes", "Documents"]
                        .into_iter()
                        .skip_while(|k| *k != kind)
                        .nth(1)
                        .and_then(|k| top(Role::Heading, k));
                    heading < row && next.is_none_or(|next| row < next)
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
