use domain::{
    MediaStage, MediaState, NeuroBit, NeuroBitError, NeuroBitFilter, NeuroBitId, NeuroBitKind,
    NeuroBitRevision, NeuroBitSegment, Rating, RatingError, Title, TopicId, TopicSet, Url,
    UrlError,
};

fn bit(segment: NeuroBitSegment) -> NeuroBit {
    NeuroBit::create(
        NeuroBitId::new(),
        Title::parse("Born to Run").unwrap(),
        segment.new_kind(),
        None,
        "",
        TopicSet::empty(),
    )
}

fn media_at(stage: MediaStage) -> NeuroBit {
    let mut media = bit(NeuroBitSegment::Media);
    if stage != MediaStage::Plan {
        media.advance(stage).unwrap();
    }
    media
}

fn rating(value: u32) -> Rating {
    Rating::new(value).unwrap()
}

/// A revision that keeps everything `bit` has.
fn same(bit: &NeuroBit) -> NeuroBitRevision {
    NeuroBitRevision {
        title: bit.title().clone(),
        url: bit.url().cloned(),
        body: bit.body().to_owned(),
        topics: bit.topics().clone(),
        stage: bit.kind().stage(),
        rating: bit.kind().rating(),
    }
}

#[test]
fn new_media_starts_in_plan_at_version_1() {
    let media = bit(NeuroBitSegment::Media);
    assert_eq!(media.kind(), NeuroBitKind::Media(MediaState::Plan));
    assert_eq!(media.version(), 1);
    assert_eq!(bit(NeuroBitSegment::Note).kind(), NeuroBitKind::Note);
    assert_eq!(
        bit(NeuroBitSegment::Document).kind(),
        NeuroBitKind::Document
    );
}

#[test]
fn new_media_can_start_at_any_stage_and_only_completed_media_with_a_rating() {
    use NeuroBitSegment::{Document, Media, Note};
    let four = Some(rating(4));
    let completed = |rating| Ok(NeuroBitKind::Media(MediaState::Completed { rating }));
    for (segment, stage, rating, kind) in [
        (Media, None, None, Ok(NeuroBitKind::Media(MediaState::Plan))),
        (
            Media,
            Some(MediaStage::Plan),
            None,
            Ok(NeuroBitKind::Media(MediaState::Plan)),
        ),
        (
            Media,
            Some(MediaStage::Viewing),
            None,
            Ok(NeuroBitKind::Media(MediaState::Viewing)),
        ),
        (Media, Some(MediaStage::Completed), None, completed(None)),
        (Media, Some(MediaStage::Completed), four, completed(four)),
        (Media, None, four, Err(NeuroBitError::NotCompleted)),
        (
            Media,
            Some(MediaStage::Viewing),
            four,
            Err(NeuroBitError::NotCompleted),
        ),
        (Note, None, None, Ok(NeuroBitKind::Note)),
        (
            Note,
            Some(MediaStage::Plan),
            None,
            Err(NeuroBitError::NotMedia),
        ),
        (Document, None, four, Err(NeuroBitError::NotMedia)),
    ] {
        assert_eq!(
            segment.new_kind_at(stage, rating),
            kind,
            "{segment:?} {stage:?} {rating:?}"
        );
    }
}

#[test]
fn plan_to_viewing_to_completed_and_back_to_viewing_works() {
    let mut media = bit(NeuroBitSegment::Media);
    media.advance(MediaStage::Viewing).unwrap();
    assert_eq!(media.kind().stage(), Some(MediaStage::Viewing));
    media.advance(MediaStage::Completed).unwrap();
    assert_eq!(
        media.kind(),
        NeuroBitKind::Media(MediaState::Completed { rating: None })
    );
    media.advance(MediaStage::Viewing).unwrap();
    assert_eq!(media.kind().stage(), Some(MediaStage::Viewing));
    assert_eq!(media.version(), 4);
}

#[test]
fn plan_goes_straight_to_completed() {
    let mut media = bit(NeuroBitSegment::Media);
    media.advance(MediaStage::Completed).unwrap();
    assert_eq!(media.kind().stage(), Some(MediaStage::Completed));
}

#[test]
fn nothing_returns_to_plan() {
    for from in [MediaStage::Viewing, MediaStage::Completed] {
        let mut media = media_at(from);
        let before = media.clone();
        assert_eq!(
            media.advance(MediaStage::Plan),
            Err(NeuroBitError::InvalidTransition {
                from,
                to: MediaStage::Plan
            })
        );
        assert_eq!(media, before);
    }
}

#[test]
fn allowed_next_lists_exactly_the_stages_advance_accepts() {
    for from in MediaStage::ALL {
        let accepted: Vec<MediaStage> = MediaStage::ALL
            .into_iter()
            .filter(|to| *to != from && media_at(from).advance(*to).is_ok())
            .collect();
        assert_eq!(
            from.allowed_next().collect::<Vec<_>>(),
            accepted,
            "{from:?}"
        );
    }
    assert_eq!(
        MediaStage::Plan.allowed_next().collect::<Vec<_>>(),
        [MediaStage::Viewing, MediaStage::Completed]
    );
    assert_eq!(
        MediaStage::Viewing.allowed_next().collect::<Vec<_>>(),
        [MediaStage::Completed]
    );
    assert_eq!(
        MediaStage::Completed.allowed_next().collect::<Vec<_>>(),
        [MediaStage::Viewing]
    );
}

#[test]
fn advancing_to_the_current_stage_changes_nothing_and_keeps_the_rating() {
    let mut media = media_at(MediaStage::Completed);
    media.rate(rating(4)).unwrap();
    let before = media.clone();
    media.advance(MediaStage::Completed).unwrap();
    assert_eq!(media, before);
}

#[test]
fn rewatching_drops_the_rating() {
    let mut media = media_at(MediaStage::Completed);
    media.rate(rating(4)).unwrap();
    media.advance(MediaStage::Viewing).unwrap();
    media.advance(MediaStage::Completed).unwrap();
    assert_eq!(media.kind().rating(), None);
}

#[test]
fn only_media_has_a_stage() {
    for segment in [NeuroBitSegment::Note, NeuroBitSegment::Document] {
        let mut other = bit(segment);
        assert_eq!(
            other.advance(MediaStage::Viewing),
            Err(NeuroBitError::NotMedia)
        );
    }
}

#[test]
fn rating_a_note_or_document_fails() {
    for segment in [NeuroBitSegment::Note, NeuroBitSegment::Document] {
        let mut other = bit(segment);
        assert_eq!(other.rate(rating(3)), Err(NeuroBitError::NotMedia));
        assert_eq!(other.kind().rating(), None);
    }
}

#[test]
fn rating_media_that_is_not_completed_fails() {
    for stage in [MediaStage::Plan, MediaStage::Viewing] {
        let mut media = media_at(stage);
        assert_eq!(media.rate(rating(3)), Err(NeuroBitError::NotCompleted));
        assert_eq!(media.kind().rating(), None);
    }
}

#[test]
fn completed_media_takes_a_rating() {
    let mut media = media_at(MediaStage::Completed);
    media.rate(rating(4)).unwrap();
    assert_eq!(media.kind().rating(), Some(rating(4)));
    assert_eq!(media.kind().rating().map(Rating::get), Some(4));
}

#[test]
fn ratings_are_1_to_5() {
    for bad in [0, 6, 256] {
        assert_eq!(Rating::new(bad), Err(RatingError(bad)));
    }
    for good in 1..=5 {
        assert_eq!(Rating::new(good).map(Rating::get), Ok(good as u8));
    }
}

#[test]
fn a_url_that_does_not_parse_fails() {
    for bad in [
        "not a url",
        "example.com/book",
        "http://",
        "https://exa mple.com",
        "ftp://example.com/file",
        "mailto:a@example.com",
        "javascript:alert(1)",
    ] {
        assert_eq!(Url::parse(bad), Err(UrlError::Invalid), "{bad:?}");
    }
    let long = format!("https://example.com/{}", "a".repeat(Url::MAX_CHARS));
    assert_eq!(Url::parse(&long), Err(UrlError::TooLong));
}

#[test]
fn a_url_reads_back_as_written_and_blank_is_none() {
    let url = Url::parse("  HTTPS://Example.com/Born-to-Run  ")
        .unwrap()
        .unwrap();
    assert_eq!(url.as_str(), "HTTPS://Example.com/Born-to-Run");
    assert_eq!(Url::parse("   "), Ok(None));
}

#[test]
fn one_revision_completes_and_rates_and_counts_as_one_change() {
    let mut media = media_at(MediaStage::Viewing);
    let version = media.version();
    let topic = TopicId::new();
    media
        .revise(NeuroBitRevision {
            title: Title::parse("Born to Run (reread)").unwrap(),
            url: Url::parse("https://example.com/born-to-run").unwrap(),
            body: "Chapter 28 on cadence.".into(),
            topics: TopicSet::new([topic]).unwrap(),
            stage: Some(MediaStage::Completed),
            rating: Some(rating(4)),
        })
        .unwrap();
    assert_eq!(
        media.kind(),
        NeuroBitKind::Media(MediaState::Completed {
            rating: Some(rating(4))
        })
    );
    assert_eq!(media.title().as_str(), "Born to Run (reread)");
    assert_eq!(
        media.url().map(Url::as_str),
        Some("https://example.com/born-to-run")
    );
    assert_eq!(media.body(), "Chapter 28 on cadence.");
    assert!(media.topics().contains(topic));
    assert_eq!(media.version(), version + 1);
}

#[test]
fn a_revision_that_changes_nothing_keeps_the_version() {
    let mut media = media_at(MediaStage::Completed);
    media.rate(rating(5)).unwrap();
    let before = media.clone();
    media.revise(same(&before)).unwrap();
    assert_eq!(media, before);
}

#[test]
fn a_revision_without_a_rating_clears_it() {
    let mut media = media_at(MediaStage::Completed);
    media.rate(rating(5)).unwrap();
    media
        .revise(NeuroBitRevision {
            rating: None,
            ..same(&media)
        })
        .unwrap();
    assert_eq!(media.kind().rating(), None);
}

#[test]
fn a_failed_revision_changes_nothing() {
    let mut media = media_at(MediaStage::Viewing);
    let before = media.clone();
    let renamed = Title::parse("Renamed").unwrap();
    let cases = [
        (Some(MediaStage::Plan), None),
        (Some(MediaStage::Viewing), Some(rating(3))),
        (None, None),
    ];
    for (stage, rating) in cases {
        let result = media.revise(NeuroBitRevision {
            title: renamed.clone(),
            stage,
            rating,
            ..same(&before)
        });
        assert!(result.is_err(), "{stage:?} {rating:?}");
        assert_eq!(media, before);
    }
    assert_eq!(
        media.revise(NeuroBitRevision {
            stage: None,
            ..same(&before)
        }),
        Err(NeuroBitError::StageMissing)
    );
}

#[test]
fn a_note_revision_with_a_stage_or_rating_fails() {
    let mut note = bit(NeuroBitSegment::Note);
    for (stage, rating) in [(Some(MediaStage::Viewing), None), (None, Some(rating(2)))] {
        assert_eq!(
            note.revise(NeuroBitRevision {
                stage,
                rating,
                ..same(&note)
            }),
            Err(NeuroBitError::NotMedia)
        );
    }
}

#[test]
fn a_retry_matches_its_creation_after_a_save() {
    let media = bit(NeuroBitSegment::Media);
    let mut saved = media.clone();
    saved
        .revise(NeuroBitRevision {
            title: Title::parse("Renamed").unwrap(),
            ..same(&media)
        })
        .unwrap();
    assert!(saved.matches_creation(&media));
    let as_note = NeuroBit::create(
        media.id(),
        media.title().clone(),
        NeuroBitKind::Note,
        None,
        "",
        TopicSet::empty(),
    );
    assert!(!saved.matches_creation(&as_note));
}

#[test]
fn filters_pick_a_segment_or_a_media_stage() {
    let plan = media_at(MediaStage::Plan);
    let viewing = media_at(MediaStage::Viewing);
    let note = bit(NeuroBitSegment::Note);
    let document = bit(NeuroBitSegment::Document);
    let all = [&plan, &viewing, &note, &document];
    let picked = |filter: NeuroBitFilter| {
        all.iter()
            .filter(|b| filter.matches(b))
            .map(|b| b.id())
            .collect::<Vec<_>>()
    };
    assert_eq!(picked(NeuroBitFilter::All).len(), 4);
    assert_eq!(
        picked(NeuroBitFilter::Segment(NeuroBitSegment::Media)),
        [plan.id(), viewing.id()]
    );
    assert_eq!(
        picked(NeuroBitFilter::Segment(NeuroBitSegment::Note)),
        [note.id()]
    );
    assert_eq!(
        picked(NeuroBitFilter::Stage(MediaStage::Viewing)),
        [viewing.id()]
    );
}
