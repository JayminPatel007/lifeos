//! GetTopicPage and ListTopics latency over a seeded Knowledge Zone: 50
//! Topics, 20 Goals, 2,000 Actions, 500 NeuroBits, 200 People, and 2,000
//! interactions. Run it with
//! `cargo test -p server --release --test knowledge_perf -- --ignored --nocapture`.
//!
//! Latency is client-observed over loopback, so it upper-bounds the server's
//! own time. Each round also times Ping and the page of a Topic with no
//! links, interleaved with the busy page and the list, so the printout
//! splits the number into the RPC floor, the page's query floor, and the
//! cost of the busy Topic's rows.

mod common;

use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use common::{ServerProcess, TestDatabase};
use prost::Message;
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::{
    AddInteractionRequest, CompleteActionRequest, CreateActionRequest, CreateAspirationRequest,
    CreateGoalRequest, CreateNeuroBitRequest, CreatePersonRequest, CreateTopicRequest,
    GetTopicPageRequest, ListTopicsRequest, NeuroBitKind, PingRequest, Priority,
    SetActionTopicsRequest, SetGoalTopicsRequest,
};
use uuid::Uuid;

const TOPICS: usize = 50;
const GOALS: usize = 20;
const ACTIONS: usize = 2000;
const NEUROBITS: usize = 500;
const PEOPLE: usize = 200;
const INTERACTIONS_PER_PERSON: usize = 10;
const CALLS: usize = 200;
const WARMUP: usize = 20;
const P95_BUDGET: Duration = Duration::from_millis(5);

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
}

fn days_before(n: u64) -> String {
    (today() - Days::new(n)).to_string()
}

fn days_after(n: u64) -> String {
    (today() + Days::new(n)).to_string()
}

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn topic_page_and_topic_list_p95_over_a_seeded_zone_are_within_budget() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
    let mut focus = FocusServiceClient::connect(url.clone()).await.unwrap();
    let mut knowledge = KnowledgeServiceClient::connect(url.clone()).await.unwrap();
    let mut system = SystemServiceClient::connect(url).await.unwrap();

    let mut topics = Vec::with_capacity(TOPICS);
    for t in 0..TOPICS {
        let id = Uuid::now_v7().to_string();
        knowledge
            .create_topic(CreateTopicRequest {
                id: id.clone(),
                title: format!("Seeded Topic {t:02}"),
                description: "A sentence that says what the Topic gathers.".into(),
            })
            .await
            .expect("seed CreateTopic");
        topics.push(id);
    }
    let busy = topics[0].clone();
    let quiet = Uuid::now_v7().to_string();
    knowledge
        .create_topic(CreateTopicRequest {
            id: quiet.clone(),
            title: "Quiet Topic".into(),
            description: String::new(),
        })
        .await
        .expect("seed CreateTopic");
    // Item `n` links to one of the other Topics, and every `busy_every`th
    // item also links to the busy Topic.
    let links = |n: usize, busy_every: usize| {
        let mut ids = vec![topics[1 + n % (TOPICS - 1)].clone()];
        if n.is_multiple_of(busy_every) {
            ids.push(busy.clone());
        }
        ids
    };

    // Half the Goals link to the busy Topic.
    let aspiration = Uuid::now_v7().to_string();
    alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Seeded aspiration".into(),
            why: String::new(),
        })
        .await
        .expect("seed CreateAspiration");
    for g in 0..GOALS {
        let id = Uuid::now_v7().to_string();
        alignment
            .create_goal(CreateGoalRequest {
                id: id.clone(),
                aspiration_id: aspiration.clone(),
                title: format!("Seeded Goal {g}"),
                target: "2027-12-31".into(),
                created_on: "2027-01-04".into(),
                starts_on: None,
            })
            .await
            .expect("seed CreateGoal");
        knowledge
            .set_goal_topics(SetGoalTopicsRequest {
                goal_id: id,
                topic_ids: links(g, 2),
            })
            .await
            .expect("seed SetGoalTopics");
    }

    // One in ten Actions links to the busy Topic, 200 in all. A third are
    // open, a third were done in the last 30 days, and a third were done
    // long before, so the page shows two in three and skips the rest.
    for i in 0..ACTIONS {
        let id = Uuid::now_v7().to_string();
        let n = i as u64;
        let (do_date, done_on) = match i % 3 {
            0 => (days_after(n % 14), None),
            1 => (days_before(n % 30), Some(days_before(n % 30))),
            _ => (days_before(60 + n % 300), Some(days_before(60 + n % 300))),
        };
        focus
            .create_action(CreateActionRequest {
                id: id.clone(),
                title: format!("Seeded Action {i}"),
                do_date,
                priority: Priority::P2.into(),
                project_id: None,
                ..CreateActionRequest::default()
            })
            .await
            .expect("seed CreateAction");
        knowledge
            .set_action_topics(SetActionTopicsRequest {
                action_id: id.clone(),
                topic_ids: links(i, 10),
            })
            .await
            .expect("seed SetActionTopics");
        if let Some(on) = done_on {
            focus
                .complete_action(CompleteActionRequest { id, on })
                .await
                .expect("seed CompleteAction");
        }
    }

    // Half the NeuroBits link to the busy Topic, 250 in all, and the kinds
    // take turns, so the busy page carries every kind.
    let kinds = [
        NeuroBitKind::Media,
        NeuroBitKind::Note,
        NeuroBitKind::Document,
    ];
    for b in 0..NEUROBITS {
        knowledge
            .create_neuro_bit(CreateNeuroBitRequest {
                id: Uuid::now_v7().to_string(),
                title: format!("Seeded NeuroBit {b}"),
                kind: kinds[b % kinds.len()].into(),
                url: format!("https://example.com/seeded/{b}"),
                body: "A few lines of notes on what this taught and why it matters.".into(),
                topic_ids: links(b, 2),
                stage: None,
                rating: None,
            })
            .await
            .expect("seed CreateNeuroBit");
    }

    // One in four People links to the busy Topic, 50 in all, and each has
    // ten interactions over the last year.
    for p in 0..PEOPLE {
        let id = Uuid::now_v7().to_string();
        knowledge
            .create_person(CreatePersonRequest {
                id: id.clone(),
                name: format!("Seeded Person {p}"),
                note: "Met at the club, likes trail runs.".into(),
                topic_ids: links(p, 4),
            })
            .await
            .expect("seed CreatePerson");
        for k in 0..INTERACTIONS_PER_PERSON {
            knowledge
                .add_interaction(AddInteractionRequest {
                    topic_ids: vec![],
                    id: Uuid::now_v7().to_string(),
                    person_id: id.clone(),
                    on: days_before((p * 7 + k * 31) as u64 % 365),
                    note: format!("Seeded interaction {k}, a short line."),
                })
                .await
                .expect("seed AddInteraction");
        }
    }

    let page = |id: &str| GetTopicPageRequest {
        id: id.into(),
        today: today().to_string(),
    };
    let mut ping = Vec::with_capacity(CALLS);
    let mut empty = Vec::with_capacity(CALLS);
    let mut full = Vec::with_capacity(CALLS);
    let mut list = Vec::with_capacity(CALLS);
    let (mut full_bytes, mut list_bytes) = (0, 0);
    for round in 0..WARMUP + CALLS {
        let started = Instant::now();
        system.ping(PingRequest {}).await.expect("Ping");
        let ping_took = started.elapsed();

        let started = Instant::now();
        let none = knowledge
            .get_topic_page(page(&quiet))
            .await
            .expect("GetTopicPage");
        let empty_took = started.elapsed();
        let none = none.into_inner();
        assert!(
            none.goals.is_empty()
                && none.open_actions.is_empty()
                && none.neurobits.is_empty()
                && none.people.is_empty()
        );

        let started = Instant::now();
        let response = knowledge
            .get_topic_page(page(&busy))
            .await
            .expect("GetTopicPage");
        let full_took = started.elapsed();
        let response = response.into_inner();
        assert_eq!(response.goals.len(), GOALS / 2);
        assert_eq!(
            response.open_actions.len() + response.recent_done.len(),
            134
        );
        assert_eq!(response.neurobits.len(), NEUROBITS / 2);
        for kind in kinds {
            assert!(response.neurobits.iter().any(|b| b.kind == i32::from(kind)));
        }
        // The page lists summaries: the stage that Media shows and the URL
        // ride along, the body stays behind.
        assert!(response.neurobits.iter().all(|b| {
            let media = b.kind == i32::from(NeuroBitKind::Media);
            media == b.stage.is_some() && !b.url.is_empty()
        }));
        assert_eq!(response.people.len(), PEOPLE / 4);
        assert!(response.people.iter().all(|p| p.last_interaction.is_some()));
        full_bytes = response.encoded_len();

        let started = Instant::now();
        let listed = knowledge
            .list_topics(ListTopicsRequest {})
            .await
            .expect("ListTopics");
        let list_took = started.elapsed();
        let listed = listed.into_inner();
        assert_eq!(listed.topics.len(), TOPICS + 1);
        let counted = listed
            .topics
            .iter()
            .find(|s| s.topic.as_ref().is_some_and(|t| t.id == busy));
        let counted = counted.expect("the busy Topic is listed");
        assert_eq!(
            (
                counted.goals,
                counted.actions,
                counted.neurobits,
                counted.people
            ),
            (
                GOALS as u64 / 2,
                ACTIONS as u64 / 10,
                NEUROBITS as u64 / 2,
                PEOPLE as u64 / 4
            )
        );
        list_bytes = listed.encoded_len();

        if round >= WARMUP {
            ping.push(ping_took);
            empty.push(empty_took);
            full.push(full_took);
            list.push(list_took);
        }
    }

    println!(
        "Knowledge Zone over loopback, client-observed: {TOPICS} Topics, {GOALS} Goals, \
         {ACTIONS} Actions, {NEUROBITS} NeuroBits, {PEOPLE} People, {} interactions; the busy page is \
         {full_bytes} bytes and the list {list_bytes} bytes; {CALLS} calls after {WARMUP} warmup",
        PEOPLE * INTERACTIONS_PER_PERSON
    );
    let full = Summary::of(full);
    let list = Summary::of(list);
    println!("  Topic page, the busy Topic:   {full}");
    println!("  Topic page, a Topic of none:  {}", Summary::of(empty));
    println!("  ListTopics with link counts:  {list}");
    println!("  Ping (SELECT 1):              {}", Summary::of(ping));
    assert!(
        full.p95 <= P95_BUDGET,
        "GetTopicPage p95 {:?} is over the {P95_BUDGET:?} budget",
        full.p95
    );
    assert!(
        list.p95 <= P95_BUDGET,
        "ListTopics p95 {:?} is over the {P95_BUDGET:?} budget",
        list.p95
    );
}

struct Summary {
    p50: Duration,
    p95: Duration,
    max: Duration,
}

impl Summary {
    fn of(mut samples: Vec<Duration>) -> Self {
        samples.sort();
        let at = |pct: usize| samples[(samples.len() * pct).div_ceil(100) - 1];
        Summary {
            p50: at(50),
            p95: at(95),
            max: at(100),
        }
    }
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        write!(
            f,
            "p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            ms(self.p50),
            ms(self.p95),
            ms(self.max)
        )
    }
}
