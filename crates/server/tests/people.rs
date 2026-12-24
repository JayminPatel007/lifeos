//! People, interactions, People on the Topic page, and Topic link counts
//! through the real `server` binary and the gRPC client. The migration test
//! alone writes SQL, because it needs rows from before the migration.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    AddInteractionRequest, CreateActionRequest, CreateAspirationRequest, CreateGoalRequest,
    CreateNeuroBitRequest, CreatePersonRequest, CreateTopicRequest, EditInteractionRequest,
    GetPersonRequest, GetPersonResponse, GetTopicPageRequest, Interaction, ListInteractionsRequest,
    ListPeopleRequest, ListTopicsRequest, NeuroBitKind, Person, PersonSummary, Priority,
    SavePersonRequest, SetActionTopicsRequest, SetGoalTopicsRequest, Topic, TopicSummary,
};
use sqlx::migrate::Migrate;
use sqlx::{Connection, PgConnection};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TODAY: &str = "2027-03-01";

struct Clients {
    alignment: AlignmentServiceClient<Channel>,
    focus: FocusServiceClient<Channel>,
    knowledge: KnowledgeServiceClient<Channel>,
}

async fn connect(addr: SocketAddr) -> Clients {
    let url = format!("http://{addr}");
    Clients {
        alignment: AlignmentServiceClient::connect(url.clone())
            .await
            .expect("connect to server"),
        focus: FocusServiceClient::connect(url.clone())
            .await
            .expect("connect to server"),
        knowledge: KnowledgeServiceClient::connect(url)
            .await
            .expect("connect to server"),
    }
}

fn new_person(name: &str, note: &str, topic_ids: &[&str]) -> CreatePersonRequest {
    CreatePersonRequest {
        id: Uuid::now_v7().to_string(),
        name: name.into(),
        note: note.into(),
        topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
    }
}

async fn create_person(c: &mut Clients, req: CreatePersonRequest) -> Person {
    c.knowledge
        .create_person(req)
        .await
        .expect("CreatePerson succeeds")
        .into_inner()
        .person
        .unwrap()
}

fn save(person: &Person, name: &str, note: &str, topic_ids: &[&str]) -> SavePersonRequest {
    SavePersonRequest {
        id: person.id.clone(),
        name: name.into(),
        note: note.into(),
        topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
        expected_version: person.version,
    }
}

async fn save_person(c: &mut Clients, req: SavePersonRequest) -> Person {
    c.knowledge
        .save_person(req)
        .await
        .expect("SavePerson succeeds")
        .into_inner()
        .person
        .unwrap()
}

async fn list_people(c: &mut Clients) -> Vec<PersonSummary> {
    c.knowledge
        .list_people(ListPeopleRequest {})
        .await
        .expect("ListPeople succeeds")
        .into_inner()
        .people
}

async fn get_person(c: &mut Clients, id: &str) -> GetPersonResponse {
    c.knowledge
        .get_person(GetPersonRequest { id: id.into() })
        .await
        .expect("GetPerson succeeds")
        .into_inner()
}

fn interaction(person: &Person, on: &str, note: &str) -> AddInteractionRequest {
    AddInteractionRequest {
        id: Uuid::now_v7().to_string(),
        person_id: person.id.clone(),
        on: on.into(),
        note: note.into(),
        topic_ids: vec![],
    }
}

async fn try_add(c: &mut Clients, req: AddInteractionRequest) -> Result<Interaction, Status> {
    c.knowledge
        .add_interaction(req)
        .await
        .map(|r| r.into_inner().interaction.unwrap())
}

async fn add(c: &mut Clients, req: AddInteractionRequest) -> Interaction {
    try_add(c, req).await.expect("AddInteraction succeeds")
}

async fn create_topic(c: &mut Clients, title: &str) -> Topic {
    c.knowledge
        .create_topic(CreateTopicRequest {
            id: Uuid::now_v7().to_string(),
            title: title.into(),
            description: String::new(),
        })
        .await
        .expect("CreateTopic succeeds")
        .into_inner()
        .topic
        .unwrap()
}

fn summary(person: &Person, last_interaction: Option<&str>) -> PersonSummary {
    PersonSummary {
        person: Some(person.clone()),
        last_interaction: last_interaction.map(str::to_owned),
    }
}

fn notes(interactions: &[Interaction]) -> Vec<&str> {
    interactions.iter().map(|i| i.note.as_str()).collect()
}

fn assert_status(result: Result<impl std::fmt::Debug, Status>, code: Code, field: &str) {
    let status = result.unwrap_err();
    assert_eq!(status.code(), code, "{status:?}");
    assert!(
        status.message().starts_with(&format!("{field}: ")),
        "{status:?}"
    );
}

#[tokio::test]
async fn two_people_named_sam_both_store() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let first = create_person(&mut c, new_person("Sam", "From the track", &[])).await;
    let second = create_person(&mut c, new_person(" Sam ", "From work", &[])).await;

    assert_eq!(second.name, "Sam");
    assert_ne!(first.id, second.id);
    assert_eq!(
        list_people(&mut c).await,
        [summary(&first, None), summary(&second, None)]
    );
}

#[tokio::test]
async fn people_list_by_name_with_case_ignored() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    for name in ["maya", "Ben", "alex"] {
        create_person(&mut c, new_person(name, "", &[])).await;
    }

    let names: Vec<String> = list_people(&mut c)
        .await
        .into_iter()
        .map(|s| s.person.unwrap().name)
        .collect();

    assert_eq!(names, ["alex", "Ben", "maya"]);
}

#[tokio::test]
async fn three_interactions_list_newest_first_and_the_list_shows_the_newest_date() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let maya = create_person(&mut c, new_person("Coach Maya", "", &[])).await;
    let ben = create_person(&mut c, new_person("Ben", "", &[])).await;
    for (on, note) in [
        ("2027-02-10", "Track session"),
        ("2027-02-24", "Race plan"),
        ("2027-01-05", "First call"),
    ] {
        add(&mut c, interaction(&maya, on, note)).await;
    }
    add(&mut c, interaction(&ben, "2027-02-28", "Lunch")).await;

    let page = get_person(&mut c, &maya.id).await;

    assert_eq!(page.person, Some(maya.clone()));
    assert_eq!(
        notes(&page.interactions),
        ["Race plan", "Track session", "First call"]
    );
    assert_eq!(
        list_people(&mut c).await,
        [
            summary(&ben, Some("2027-02-28")),
            summary(&maya, Some("2027-02-24")),
        ]
    );
}

#[tokio::test]
async fn repeating_add_interaction_stores_one_row() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let maya = create_person(&mut c, new_person("Coach Maya", "", &[])).await;
    let req = interaction(&maya, "2027-02-10", " Track session ");

    let first = add(&mut c, req.clone()).await;
    let second = add(&mut c, req.clone()).await;

    assert_eq!(
        first,
        Interaction {
            id: req.id.clone(),
            person_id: maya.id.clone(),
            on: "2027-02-10".into(),
            note: "Track session".into(),
            topic_ids: vec![],
        }
    );
    assert_eq!(second, first);
    let other = AddInteractionRequest {
        note: "Something else".into(),
        ..req
    };
    assert_status(try_add(&mut c, other).await, Code::AlreadyExists, "id");
    assert_eq!(get_person(&mut c, &maya.id).await.interactions, [first]);
}

#[tokio::test]
async fn an_interaction_for_an_unknown_person_is_not_found() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let maya = create_person(&mut c, new_person("Coach Maya", "", &[])).await;
    let unknown = AddInteractionRequest {
        person_id: Uuid::now_v7().to_string(),
        ..interaction(&maya, "2027-02-10", "Coffee")
    };

    assert_status(try_add(&mut c, unknown).await, Code::NotFound, "person_id");
    assert_status(
        c.knowledge
            .get_person(GetPersonRequest {
                id: Uuid::now_v7().to_string(),
            })
            .await,
        Code::NotFound,
        "id",
    );
    assert_eq!(get_person(&mut c, &maya.id).await.interactions, []);
}

#[tokio::test]
async fn an_interaction_needs_a_date_and_may_have_an_empty_note() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let maya = create_person(&mut c, new_person("Coach Maya", "", &[])).await;

    assert_status(
        try_add(&mut c, interaction(&maya, "", "Coffee")).await,
        Code::InvalidArgument,
        "on",
    );
    let empty = add(&mut c, interaction(&maya, "2027-02-10", "")).await;

    assert_eq!(empty.note, "");
    assert_eq!(get_person(&mut c, &maya.id).await.interactions, [empty]);
}

#[tokio::test]
async fn an_edit_replaces_the_date_and_note_and_reorders_the_history() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let maya = create_person(&mut c, new_person("Coach Maya", "", &[])).await;
    let call = add(&mut c, interaction(&maya, "2027-01-05", "Call")).await;
    add(&mut c, interaction(&maya, "2027-02-10", "Track session")).await;

    let edited = c
        .knowledge
        .edit_interaction(EditInteractionRequest {
            id: call.id.clone(),
            on: "2027-02-20".into(),
            note: " Long call ".into(),
            topic_ids: vec![],
        })
        .await
        .expect("EditInteraction succeeds")
        .into_inner()
        .interaction
        .unwrap();

    assert_eq!(
        edited,
        Interaction {
            on: "2027-02-20".into(),
            note: "Long call".into(),
            ..call
        }
    );
    let page = get_person(&mut c, &maya.id).await;
    assert_eq!(notes(&page.interactions), ["Long call", "Track session"]);
    assert_eq!(
        list_people(&mut c).await,
        [summary(&maya, Some("2027-02-20"))]
    );
    assert_status(
        c.knowledge
            .edit_interaction(EditInteractionRequest {
                id: Uuid::now_v7().to_string(),
                on: TODAY.into(),
                note: String::new(),
                topic_ids: vec![],
            })
            .await,
        Code::NotFound,
        "id",
    );
}

#[tokio::test]
async fn an_interaction_has_topics_of_its_own_and_an_edit_replaces_them() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let pricing = create_topic(&mut c, "Pricing").await.id;
    let film = create_topic(&mut c, "Film").await.id;
    let lena = create_person(&mut c, new_person("Lena", "", &[&film])).await;
    let req = AddInteractionRequest {
        topic_ids: vec![pricing.clone(), pricing.clone()],
        ..interaction(&lena, "2027-02-10", "Charge per project")
    };

    let talk = add(&mut c, req.clone()).await;

    assert_eq!(
        talk.topic_ids,
        std::slice::from_ref(&pricing),
        "a repeated id counts once"
    );
    assert_eq!(add(&mut c, req.clone()).await, talk, "a retry");
    let page = get_person(&mut c, &lena.id).await;
    assert_eq!(page.person.unwrap().topic_ids, std::slice::from_ref(&film));
    assert_eq!(page.interactions, std::slice::from_ref(&talk));
    let listed = c
        .knowledge
        .list_interactions(ListInteractionsRequest {
            from: "2027-01-01".into(),
        })
        .await
        .unwrap()
        .into_inner()
        .interactions;
    assert_eq!(listed, std::slice::from_ref(&talk));

    let unknown = Uuid::now_v7().to_string();
    let too_many: Vec<String> = (0..6).map(|_| Uuid::now_v7().to_string()).collect();
    let mut set = async |topic_ids: Vec<String>| {
        c.knowledge
            .edit_interaction(EditInteractionRequest {
                id: talk.id.clone(),
                on: talk.on.clone(),
                note: talk.note.clone(),
                topic_ids,
            })
            .await
            .map(|r| r.into_inner().interaction.unwrap().topic_ids)
    };
    assert_eq!(
        set(vec![film.clone()]).await.unwrap(),
        std::slice::from_ref(&film)
    );
    let one_unknown = vec![pricing, unknown.clone()];
    assert_status(set(one_unknown).await, Code::NotFound, "topic_ids");
    assert_status(set(too_many).await, Code::InvalidArgument, "topic_ids");
    let page = get_person(&mut c, &lena.id).await;
    assert_eq!(page.interactions[0].topic_ids, [film], "nothing changed");
    let clear = Interaction {
        topic_ids: vec![],
        ..talk
    };
    let edited = c
        .knowledge
        .edit_interaction(EditInteractionRequest {
            id: clear.id.clone(),
            on: clear.on.clone(),
            note: clear.note.clone(),
            topic_ids: vec![],
        })
        .await
        .unwrap();
    assert_eq!(edited.into_inner().interaction, Some(clear));

    let bad = AddInteractionRequest {
        topic_ids: vec![unknown],
        ..interaction(&lena, "2027-02-11", "Not stored")
    };
    assert_status(try_add(&mut c, bad).await, Code::NotFound, "topic_ids");
    let page = get_person(&mut c, &lena.id).await;
    assert_eq!(notes(&page.interactions), ["Charge per project"]);
}

/// Interactions from before the migration keep their Person, day, and note,
/// and have no Topics, whatever Topics their Person has. An install comes from
/// release 1.1.0, which ended at migration 18.
#[tokio::test]
async fn the_interaction_topics_migration_keeps_what_was_stored_before_it() {
    for last in [18, 21] {
        interactions_are_kept_from(last).await;
    }
}

async fn interactions_are_kept_from(last: i64) {
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
    let db = TestDatabase::create().await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let table = &MIGRATOR.table_name;
    sql.ensure_migrations_table(table).await.unwrap();
    for migration in MIGRATOR.iter().filter(|m| m.version <= last) {
        sql.apply(table, migration).await.unwrap();
    }
    let (film, lena) = (Uuid::now_v7(), Uuid::now_v7());
    let stored = [("2027-01-28", "Charge per project"), ("2027-01-02", "")];
    sqlx::query("INSERT INTO topics VALUES ($1, 'Film', 'film', '')")
        .bind(film)
        .execute(&mut sql)
        .await
        .unwrap();
    sqlx::query("INSERT INTO people (id, name, note, version) VALUES ($1, 'Lena', 'A friend', 4)")
        .bind(lena)
        .execute(&mut sql)
        .await
        .unwrap();
    sqlx::query("INSERT INTO person_topics VALUES ($1, $2)")
        .bind(lena)
        .bind(film)
        .execute(&mut sql)
        .await
        .unwrap();
    for (on, note) in stored {
        sqlx::query(
            "INSERT INTO interactions (id, person_id, on_date, note) VALUES ($1, $2, $3::date, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(lena)
        .bind(on)
        .bind(note)
        .execute(&mut sql)
        .await
        .unwrap();
    }
    sql.close().await.unwrap();

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let page = get_person(&mut c, &lena.to_string()).await;
    let person = page.person.unwrap();
    assert_eq!((&*person.note, person.version), ("A friend", 4));
    assert_eq!(person.topic_ids, [film.to_string()]);
    let kept: Vec<_> = page
        .interactions
        .iter()
        .map(|i| (&*i.on, &*i.note, i.topic_ids.len()))
        .collect();
    assert_eq!(kept, stored.map(|(on, note)| (on, note, 0)));
}

#[tokio::test]
async fn repeating_a_create_is_idempotent_and_other_fields_are_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let req = new_person(" Coach Maya ", " Tuesday club ", &[&running.id]);

    let first = create_person(&mut c, req.clone()).await;
    let second = create_person(&mut c, req.clone()).await;

    assert_eq!(
        first,
        Person {
            id: req.id.clone(),
            name: "Coach Maya".into(),
            note: "Tuesday club".into(),
            topic_ids: vec![running.id.clone()],
            version: 1,
        }
    );
    assert_eq!(second, first);
    let other = CreatePersonRequest {
        note: "Someone else".into(),
        ..req
    };
    assert_status(
        c.knowledge.create_person(other).await,
        Code::AlreadyExists,
        "id",
    );
    assert_eq!(list_people(&mut c).await, [summary(&first, None)]);
}

#[tokio::test]
async fn a_bad_name_or_unknown_topic_is_refused_and_nothing_stores() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    for name in ["   ".to_owned(), "a".repeat(81)] {
        let result = c.knowledge.create_person(new_person(&name, "", &[])).await;
        assert_status(result, Code::InvalidArgument, "name");
    }
    let unknown = Uuid::now_v7().to_string();
    assert_status(
        c.knowledge
            .create_person(new_person("Sam", "", &[&unknown]))
            .await,
        Code::NotFound,
        "topic_ids",
    );
    assert_eq!(list_people(&mut c).await, []);
}

#[tokio::test]
async fn a_save_adds_one_to_the_version_and_a_stale_save_is_aborted() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let sam = create_person(&mut c, new_person("Sam", "", &[])).await;

    let saved = save_person(&mut c, save(&sam, "Sam Lee", "Neighbour", &[&running.id])).await;
    let same = save_person(&mut c, save(&saved, "Sam Lee", "Neighbour", &[&running.id])).await;

    assert_eq!(
        saved,
        Person {
            name: "Sam Lee".into(),
            note: "Neighbour".into(),
            topic_ids: vec![running.id.clone()],
            version: 2,
            ..sam.clone()
        }
    );
    assert_eq!(same, saved);
    assert_status(
        c.knowledge.save_person(save(&sam, "Samuel", "", &[])).await,
        Code::Aborted,
        "expected_version",
    );
    let unknown = Uuid::now_v7().to_string();
    assert_status(
        c.knowledge
            .save_person(save(&saved, "Samuel", "", &[&unknown]))
            .await,
        Code::NotFound,
        "topic_ids",
    );
    let gone = Person {
        id: Uuid::now_v7().to_string(),
        ..saved.clone()
    };
    assert_status(
        c.knowledge
            .save_person(save(&gone, "Samuel", "", &[]))
            .await,
        Code::NotFound,
        "id",
    );
    assert_eq!(get_person(&mut c, &sam.id).await.person, Some(saved));
}

#[tokio::test]
async fn the_topic_page_lists_linked_people_with_their_last_interaction() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let maya = create_person(&mut c, new_person("Coach Maya", "", &[&running.id])).await;
    let ben = create_person(&mut c, new_person("ben", "", &[&running.id])).await;
    create_person(&mut c, new_person("Alex", "", &[])).await;
    add(&mut c, interaction(&maya, "2027-02-10", "Track session")).await;
    add(&mut c, interaction(&maya, "2027-02-24", "Race plan")).await;
    let page = |c: &mut Clients| {
        let mut knowledge = c.knowledge.clone();
        let id = running.id.clone();
        async move {
            knowledge
                .get_topic_page(GetTopicPageRequest {
                    id,
                    today: TODAY.into(),
                })
                .await
                .expect("GetTopicPage succeeds")
                .into_inner()
                .people
        }
    };

    assert_eq!(
        page(&mut c).await,
        [summary(&ben, None), summary(&maya, Some("2027-02-24"))]
    );

    save_person(&mut c, save(&ben, "ben", "", &[])).await;
    assert_eq!(page(&mut c).await, [summary(&maya, Some("2027-02-24"))]);
}

#[tokio::test]
async fn list_topics_counts_linked_goals_actions_neurobits_and_people() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let cooking = create_topic(&mut c, "Cooking").await;
    let aspiration_id = Uuid::now_v7().to_string();
    c.alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration_id.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration succeeds");
    let goal_id = Uuid::now_v7().to_string();
    c.alignment
        .create_goal(CreateGoalRequest {
            id: goal_id.clone(),
            aspiration_id,
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal succeeds");
    c.knowledge
        .set_goal_topics(SetGoalTopicsRequest {
            goal_id,
            topic_ids: vec![running.id.clone()],
        })
        .await
        .expect("SetGoalTopics succeeds");
    for title in ["Order shoes", "Long run"] {
        let id = Uuid::now_v7().to_string();
        c.focus
            .create_action(CreateActionRequest {
                id: id.clone(),
                title: title.into(),
                do_date: TODAY.into(),
                priority: Priority::P2.into(),
                project_id: None,
                ..CreateActionRequest::default()
            })
            .await
            .expect("CreateAction succeeds");
        c.knowledge
            .set_action_topics(SetActionTopicsRequest {
                action_id: id,
                topic_ids: vec![running.id.clone()],
            })
            .await
            .expect("SetActionTopics succeeds");
    }
    let neurobits = [
        (NeuroBitKind::Media, vec![running.id.clone()]),
        (
            NeuroBitKind::Note,
            vec![running.id.clone(), cooking.id.clone()],
        ),
    ];
    for (kind, topic_ids) in neurobits {
        c.knowledge
            .create_neuro_bit(CreateNeuroBitRequest {
                id: Uuid::now_v7().to_string(),
                title: "Pacing".into(),
                kind: kind.into(),
                url: String::new(),
                body: String::new(),
                topic_ids,
                stage: None,
                rating: None,
            })
            .await
            .expect("CreateNeuroBit succeeds");
    }
    create_person(&mut c, new_person("Coach Maya", "", &[&running.id])).await;

    let listed = c
        .knowledge
        .list_topics(ListTopicsRequest {})
        .await
        .expect("ListTopics succeeds")
        .into_inner()
        .topics;

    assert_eq!(
        listed,
        [
            TopicSummary {
                topic: Some(cooking),
                goals: 0,
                actions: 0,
                neurobits: 1,
                people: 0,
            },
            TopicSummary {
                topic: Some(running),
                goals: 1,
                actions: 2,
                neurobits: 2,
                people: 1,
            },
        ]
    );
}

#[tokio::test]
async fn people_and_interactions_survive_a_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let maya = create_person(&mut c, new_person("Coach Maya", "Tuesday club", &[])).await;
    let maya = save_person(
        &mut c,
        save(&maya, "Coach Maya", "Tuesday club", &[&running.id]),
    )
    .await;
    add(&mut c, interaction(&maya, "2027-02-10", "Track session")).await;
    add(&mut c, interaction(&maya, "2027-02-24", "Race plan")).await;
    let page = get_person(&mut c, &maya.id).await;
    let listed = list_people(&mut c).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    assert_eq!(get_person(&mut c, &maya.id).await, page);
    assert_eq!(page.person.as_ref().map(|p| p.version), Some(2));
    assert_eq!(page.interactions.len(), 2);
    assert_eq!(list_people(&mut c).await, listed);
    assert_eq!(listed, [summary(&maya, Some("2027-02-24"))]);
}
