//! NeuroBits, their media pipeline, and NeuroBits on the Topic page through
//! the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    CreateNeuroBitRequest, CreateTopicRequest, GetTopicPageRequest, GetTopicPageResponse,
    ListNeuroBitsRequest, MediaStage, NeuroBit, NeuroBitKind, NeuroBitSummary, SaveNeuroBitRequest,
    Topic,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TODAY: &str = "2027-03-01";

type Client = KnowledgeServiceClient<Channel>;

async fn connect(addr: SocketAddr) -> Client {
    KnowledgeServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to server")
}

fn new_bit(title: &str, kind: NeuroBitKind) -> CreateNeuroBitRequest {
    CreateNeuroBitRequest {
        id: Uuid::now_v7().to_string(),
        title: title.into(),
        kind: kind.into(),
        url: String::new(),
        body: String::new(),
        topic_ids: Vec::new(),
        stage: None,
        rating: None,
    }
}

async fn try_create(c: &mut Client, req: CreateNeuroBitRequest) -> Result<NeuroBit, Status> {
    c.create_neuro_bit(req)
        .await
        .map(|r| r.into_inner().neurobit.unwrap())
}

async fn create(c: &mut Client, req: CreateNeuroBitRequest) -> NeuroBit {
    try_create(c, req).await.expect("CreateNeuroBit succeeds")
}

/// A save that keeps everything `bit` has, at its version.
fn same(bit: &NeuroBit) -> SaveNeuroBitRequest {
    SaveNeuroBitRequest {
        id: bit.id.clone(),
        title: bit.title.clone(),
        url: bit.url.clone(),
        body: bit.body.clone(),
        topic_ids: bit.topic_ids.clone(),
        stage: bit.stage,
        rating: bit.rating,
        expected_version: bit.version,
    }
}

/// `bit` moved to `stage` with `rating`, saved at its version.
fn staged(bit: &NeuroBit, stage: MediaStage, rating: Option<u32>) -> SaveNeuroBitRequest {
    SaveNeuroBitRequest {
        stage: Some(stage.into()),
        rating,
        ..same(bit)
    }
}

async fn try_save(c: &mut Client, req: SaveNeuroBitRequest) -> Result<NeuroBit, Status> {
    c.save_neuro_bit(req)
        .await
        .map(|r| r.into_inner().neurobit.unwrap())
}

async fn save(c: &mut Client, req: SaveNeuroBitRequest) -> NeuroBit {
    try_save(c, req).await.expect("SaveNeuroBit succeeds")
}

async fn try_list(
    c: &mut Client,
    kind: Option<NeuroBitKind>,
    stage: Option<MediaStage>,
) -> Result<Vec<NeuroBit>, Status> {
    c.list_neuro_bits(ListNeuroBitsRequest {
        kind: kind.map(Into::into),
        stage: stage.map(Into::into),
    })
    .await
    .map(|r| r.into_inner().neurobits)
}

async fn list(
    c: &mut Client,
    kind: Option<NeuroBitKind>,
    stage: Option<MediaStage>,
) -> Vec<NeuroBit> {
    try_list(c, kind, stage)
        .await
        .expect("ListNeuroBits succeeds")
}

async fn create_topic(c: &mut Client, title: &str) -> Topic {
    c.create_topic(CreateTopicRequest {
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

async fn page(c: &mut Client, topic_id: &str) -> GetTopicPageResponse {
    c.get_topic_page(GetTopicPageRequest {
        id: topic_id.into(),
        today: TODAY.into(),
    })
    .await
    .expect("GetTopicPage succeeds")
    .into_inner()
}

fn titles(bits: &[NeuroBit]) -> Vec<&str> {
    bits.iter().map(|b| b.title.as_str()).collect()
}

/// The NeuroBit as the Topic page lists it: everything but the body, the
/// Topics, and the version.
fn summary(bit: &NeuroBit) -> NeuroBitSummary {
    NeuroBitSummary {
        id: bit.id.clone(),
        title: bit.title.clone(),
        kind: bit.kind,
        stage: bit.stage,
        rating: bit.rating,
        url: bit.url.clone(),
    }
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
async fn the_kind_filter_returns_that_kind_and_the_stage_filter_only_media_at_that_stage() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let born = create(&mut c, new_bit("Born to Run", NeuroBitKind::Media)).await;
    let deep = create(&mut c, new_bit("Deep Work", NeuroBitKind::Media)).await;
    save(&mut c, staged(&deep, MediaStage::Viewing, None)).await;
    create(&mut c, new_bit("cadence drills", NeuroBitKind::Note)).await;
    create(&mut c, new_bit("Race rules", NeuroBitKind::Document)).await;

    assert_eq!(born.stage, Some(MediaStage::Plan.into()));
    assert_eq!(born.version, 1);
    assert_eq!(
        titles(&list(&mut c, None, None).await),
        ["Born to Run", "cadence drills", "Deep Work", "Race rules"]
    );
    assert_eq!(
        titles(&list(&mut c, Some(NeuroBitKind::Media), None).await),
        ["Born to Run", "Deep Work"]
    );
    assert_eq!(
        titles(&list(&mut c, Some(NeuroBitKind::Note), None).await),
        ["cadence drills"]
    );
    assert_eq!(
        titles(&list(&mut c, Some(NeuroBitKind::Document), None).await),
        ["Race rules"]
    );
    assert_eq!(
        titles(&list(&mut c, None, Some(MediaStage::Viewing)).await),
        ["Deep Work"]
    );
    assert_eq!(
        titles(&list(&mut c, Some(NeuroBitKind::Media), Some(MediaStage::Plan)).await),
        ["Born to Run"]
    );
    assert!(
        list(&mut c, None, Some(MediaStage::Completed))
            .await
            .is_empty()
    );
    assert_status(
        try_list(&mut c, Some(NeuroBitKind::Note), Some(MediaStage::Plan)).await,
        Code::InvalidArgument,
        "stage",
    );
}

#[tokio::test]
async fn media_moves_through_the_pipeline_and_takes_a_rating_once_completed() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let book = create(&mut c, new_bit("Born to Run", NeuroBitKind::Media)).await;

    assert_status(
        try_save(&mut c, staged(&book, MediaStage::Plan, Some(4))).await,
        Code::FailedPrecondition,
        "rating",
    );
    let book = save(&mut c, staged(&book, MediaStage::Viewing, None)).await;
    assert_status(
        try_save(&mut c, staged(&book, MediaStage::Plan, None)).await,
        Code::FailedPrecondition,
        "stage",
    );
    let book = save(&mut c, staged(&book, MediaStage::Completed, Some(4))).await;
    assert_eq!(
        (book.stage, book.rating, book.version),
        (Some(MediaStage::Completed.into()), Some(4), 3)
    );
    let book = save(&mut c, staged(&book, MediaStage::Viewing, None)).await;
    assert_eq!(
        (book.stage, book.rating),
        (Some(MediaStage::Viewing.into()), None)
    );
    assert_eq!(list(&mut c, None, None).await, [book]);
}

#[tokio::test]
async fn a_note_takes_no_stage_or_rating_and_media_needs_a_stage() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let note = create(&mut c, new_bit("Cadence drills", NeuroBitKind::Note)).await;
    let media = create(&mut c, new_bit("Born to Run", NeuroBitKind::Media)).await;

    assert_eq!((note.stage, note.rating), (None, None));
    assert_status(
        try_save(&mut c, staged(&note, MediaStage::Viewing, None)).await,
        Code::InvalidArgument,
        "kind",
    );
    let rated_note = SaveNeuroBitRequest {
        rating: Some(3),
        ..same(&note)
    };
    assert_status(
        try_save(&mut c, rated_note).await,
        Code::InvalidArgument,
        "kind",
    );
    let no_stage = SaveNeuroBitRequest {
        stage: None,
        ..same(&media)
    };
    assert_status(
        try_save(&mut c, no_stage).await,
        Code::InvalidArgument,
        "stage",
    );
    let completed = save(&mut c, staged(&media, MediaStage::Completed, None)).await;
    for bad in [0, 6] {
        assert_status(
            try_save(&mut c, staged(&completed, MediaStage::Completed, Some(bad))).await,
            Code::InvalidArgument,
            "rating",
        );
    }
    assert_eq!(
        titles(&list(&mut c, None, None).await),
        ["Born to Run", "Cadence drills"]
    );
}

#[tokio::test]
async fn a_neurobit_of_any_kind_stores_its_text() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    for kind in [
        NeuroBitKind::Media,
        NeuroBitKind::Note,
        NeuroBitKind::Document,
    ] {
        let created = CreateNeuroBitRequest {
            body: "Priya told me about it".into(),
            ..new_bit("Obviously Awesome", kind)
        };
        let bit = create(&mut c, created).await;
        assert_eq!(bit.body, "Priya told me about it");
        let saved = SaveNeuroBitRequest {
            body: "Priya, for the pricing page".into(),
            ..same(&bit)
        };
        save(&mut c, saved).await;
        let listed = list(&mut c, Some(kind), None).await;
        assert_eq!(listed[0].body, "Priya, for the pricing page");
    }
}

#[tokio::test]
async fn a_stale_save_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let book = create(&mut c, new_bit("Born to Run", NeuroBitKind::Media)).await;
    let viewing = save(&mut c, staged(&book, MediaStage::Viewing, None)).await;
    assert_eq!(viewing.version, 2);

    let stale = SaveNeuroBitRequest {
        title: "Renamed".into(),
        ..staged(&book, MediaStage::Viewing, None)
    };
    assert_status(
        try_save(&mut c, stale).await,
        Code::Aborted,
        "expected_version",
    );
    assert_eq!(
        list(&mut c, None, None).await,
        std::slice::from_ref(&viewing)
    );
    let unchanged = save(&mut c, same(&viewing)).await;
    assert_eq!(unchanged, viewing);
}

#[tokio::test]
async fn of_concurrent_saves_at_one_version_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let note = create(&mut c, new_bit("Cadence drills", NeuroBitKind::Note)).await;

    let mut saves = tokio::task::JoinSet::new();
    for i in 0..16 {
        let mut client = connect(server.addr).await;
        let req = SaveNeuroBitRequest {
            title: format!("Cadence drills {i}"),
            ..same(&note)
        };
        saves.spawn(async move { try_save(&mut client, req).await });
    }
    let mut landed = Vec::new();
    while let Some(result) = saves.join_next().await {
        match result.unwrap() {
            Ok(bit) => landed.push(bit),
            Err(status) => assert_eq!(status.code(), Code::Aborted, "{status:?}"),
        }
    }
    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!(landed[0].version, 2);
    assert_eq!(list(&mut c, None, None).await, landed);
}

#[tokio::test]
async fn repeating_a_create_is_idempotent_and_bad_creates_store_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let req = CreateNeuroBitRequest {
        url: " https://example.com/born-to-run ".into(),
        body: "A book about the Tarahumara.\n".into(),
        ..new_bit("Born to Run", NeuroBitKind::Media)
    };
    let first = create(&mut c, req.clone()).await;
    assert_eq!(first.url, "https://example.com/born-to-run");
    assert_eq!(first.body, "A book about the Tarahumara.\n");
    assert_eq!(create(&mut c, req.clone()).await, first);
    let as_note = CreateNeuroBitRequest {
        kind: NeuroBitKind::Note.into(),
        ..req
    };
    assert_status(try_create(&mut c, as_note).await, Code::AlreadyExists, "id");

    let unknown_topic = CreateNeuroBitRequest {
        topic_ids: vec![Uuid::now_v7().to_string()],
        ..new_bit("Cadence drills", NeuroBitKind::Note)
    };
    assert_status(
        try_create(&mut c, unknown_topic).await,
        Code::NotFound,
        "topic_ids",
    );
    let bad_url = CreateNeuroBitRequest {
        url: "example.com/race-rules".into(),
        ..new_bit("Race rules", NeuroBitKind::Document)
    };
    assert_status(
        try_create(&mut c, bad_url).await,
        Code::InvalidArgument,
        "url",
    );
    assert_status(
        try_create(&mut c, new_bit("No kind", NeuroBitKind::Unspecified)).await,
        Code::InvalidArgument,
        "kind",
    );
    assert_status(
        try_create(&mut c, new_bit("  ", NeuroBitKind::Note)).await,
        Code::InvalidArgument,
        "title",
    );
    assert_eq!(list(&mut c, None, None).await, [first]);
}

#[tokio::test]
async fn media_can_be_created_completed_and_rated_and_nothing_else_can() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let at = |kind, stage: Option<MediaStage>, rating| CreateNeuroBitRequest {
        stage: stage.map(Into::into),
        rating,
        ..new_bit("Born to Run", kind)
    };
    let (media, note) = (NeuroBitKind::Media, NeuroBitKind::Note);
    let completed = Some(MediaStage::Completed);

    for (request, code, field) in [
        (at(media, None, Some(4)), Code::FailedPrecondition, "rating"),
        (
            at(media, Some(MediaStage::Viewing), Some(4)),
            Code::FailedPrecondition,
            "rating",
        ),
        (
            at(media, completed, Some(6)),
            Code::InvalidArgument,
            "rating",
        ),
        (
            at(media, Some(MediaStage::Unspecified), None),
            Code::InvalidArgument,
            "stage",
        ),
        (at(note, completed, None), Code::InvalidArgument, "kind"),
        (at(note, None, Some(4)), Code::InvalidArgument, "kind"),
    ] {
        assert_status(try_create(&mut c, request).await, code, field);
    }
    assert_eq!(list(&mut c, None, None).await, []);

    let request = at(media, completed, Some(4));
    let book = create(&mut c, request.clone()).await;

    assert_eq!(book.stage(), MediaStage::Completed);
    assert_eq!((book.rating, book.version), (Some(4), 1));
    assert_eq!(create(&mut c, request).await, book);
    assert_eq!(list(&mut c, None, completed).await, [book]);
}

#[tokio::test]
async fn a_neurobit_linked_to_a_topic_shows_on_its_page_until_unlinked() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let cooking = create_topic(&mut c, "Cooking").await;
    let book = create(
        &mut c,
        CreateNeuroBitRequest {
            topic_ids: vec![running.id.clone()],
            ..new_bit("Born to Run", NeuroBitKind::Media)
        },
    )
    .await;
    let note = create(&mut c, new_bit("Cadence drills", NeuroBitKind::Note)).await;
    let note = save(
        &mut c,
        SaveNeuroBitRequest {
            topic_ids: vec![running.id.clone(), cooking.id.clone()],
            ..same(&note)
        },
    )
    .await;
    create(&mut c, new_bit("Knife skills", NeuroBitKind::Document)).await;

    assert_eq!(
        page(&mut c, &running.id).await.neurobits,
        [summary(&book), summary(&note)]
    );
    assert_eq!(page(&mut c, &cooking.id).await.neurobits, [summary(&note)]);

    let note = save(
        &mut c,
        SaveNeuroBitRequest {
            topic_ids: vec![cooking.id.clone()],
            ..same(&note)
        },
    )
    .await;
    assert_eq!(page(&mut c, &running.id).await.neurobits, [summary(&book)]);

    let unknown_topic = SaveNeuroBitRequest {
        topic_ids: vec![Uuid::now_v7().to_string()],
        ..same(&note)
    };
    assert_status(
        try_save(&mut c, unknown_topic).await,
        Code::NotFound,
        "topic_ids",
    );
    assert_eq!(page(&mut c, &cooking.id).await.neurobits, [summary(&note)]);
}

#[tokio::test]
async fn neurobits_survive_a_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, "Running").await;
    let book = create(
        &mut c,
        CreateNeuroBitRequest {
            url: "https://example.com/born-to-run".into(),
            topic_ids: vec![running.id.clone()],
            ..new_bit("Born to Run", NeuroBitKind::Media)
        },
    )
    .await;
    save(&mut c, staged(&book, MediaStage::Completed, Some(4))).await;
    create(
        &mut c,
        CreateNeuroBitRequest {
            body: "Count steps for 30 seconds.".into(),
            topic_ids: vec![running.id.clone()],
            ..new_bit("Cadence drills", NeuroBitKind::Note)
        },
    )
    .await;
    create(&mut c, new_bit("Race rules", NeuroBitKind::Document)).await;
    let before = list(&mut c, None, None).await;
    let page_before = page(&mut c, &running.id).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    assert_eq!(list(&mut c, None, None).await, before);
    assert_eq!(page(&mut c, &running.id).await, page_before);
    assert_eq!(
        (
            before[0].title.as_str(),
            before[0].rating,
            before[0].version
        ),
        ("Born to Run", Some(4), 2)
    );
    let on_page: Vec<_> = page_before
        .neurobits
        .iter()
        .map(|b| b.title.as_str())
        .collect();
    assert_eq!(on_page, ["Born to Run", "Cadence drills"]);
}
