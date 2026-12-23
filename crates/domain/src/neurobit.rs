use crate::{NeuroBitId, Title, TopicSet};

/// Where a Media NeuroBit is in the media pipeline, without its rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaStage {
    Plan,
    Viewing,
    Completed,
}

impl MediaStage {
    /// In pipeline order.
    pub const ALL: [MediaStage; 3] = [MediaStage::Plan, MediaStage::Viewing, MediaStage::Completed];

    /// The stages Media in this stage can move to, in `ALL` order.
    pub fn allowed_next(self) -> impl DoubleEndedIterator<Item = MediaStage> {
        Self::ALL.into_iter().filter(move |to| self.can_become(*to))
    }

    /// The one table of stage changes. Completed goes back to Viewing to
    /// rewatch. Nothing returns to Plan.
    fn can_become(self, to: MediaStage) -> bool {
        use MediaStage::*;
        matches!(
            (self, to),
            (Plan, Viewing | Completed) | (Viewing, Completed) | (Completed, Viewing)
        )
    }
}

/// A Media NeuroBit's stage. Only a Completed one can hold a rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaState {
    Plan,
    Viewing,
    Completed { rating: Option<Rating> },
}

impl MediaState {
    pub fn stage(self) -> MediaStage {
        match self {
            MediaState::Plan => MediaStage::Plan,
            MediaState::Viewing => MediaStage::Viewing,
            MediaState::Completed { .. } => MediaStage::Completed,
        }
    }
}

/// What a NeuroBit is. Media moves through stages. Notes and Documents do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NeuroBitKind {
    Media(MediaState),
    Note,
    Document,
}

impl NeuroBitKind {
    pub fn segment(self) -> NeuroBitSegment {
        match self {
            NeuroBitKind::Media(_) => NeuroBitSegment::Media,
            NeuroBitKind::Note => NeuroBitSegment::Note,
            NeuroBitKind::Document => NeuroBitSegment::Document,
        }
    }

    /// The stage of Media, `None` for a Note or a Document.
    pub fn stage(self) -> Option<MediaStage> {
        match self {
            NeuroBitKind::Media(state) => Some(state.stage()),
            NeuroBitKind::Note | NeuroBitKind::Document => None,
        }
    }

    pub fn rating(self) -> Option<Rating> {
        match self {
            NeuroBitKind::Media(MediaState::Completed { rating }) => rating,
            _ => None,
        }
    }
}

/// One of the three segments of the NeuroBits collection: a kind without its
/// media state. A NeuroBit's segment is fixed when it is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NeuroBitSegment {
    Media,
    Note,
    Document,
}

impl NeuroBitSegment {
    /// The kind a new NeuroBit of this segment starts as. Media starts in Plan.
    pub fn new_kind(self) -> NeuroBitKind {
        match self {
            NeuroBitSegment::Media => NeuroBitKind::Media(MediaState::Plan),
            NeuroBitSegment::Note => NeuroBitKind::Note,
            NeuroBitSegment::Document => NeuroBitKind::Document,
        }
    }

    /// As `new_kind`, for Media that was started or finished before it is
    /// saved. With neither a stage nor a rating it is `new_kind`.
    pub fn new_kind_at(
        self,
        stage: Option<MediaStage>,
        rating: Option<Rating>,
    ) -> Result<NeuroBitKind, NeuroBitError> {
        if stage.is_none() && rating.is_none() {
            return Ok(self.new_kind());
        }
        if self != NeuroBitSegment::Media {
            return Err(NeuroBitError::NotMedia);
        }
        Ok(NeuroBitKind::Media(match (stage, rating) {
            (Some(MediaStage::Completed), rating) => MediaState::Completed { rating },
            (_, Some(_)) => return Err(NeuroBitError::NotCompleted),
            (Some(MediaStage::Viewing), None) => MediaState::Viewing,
            (Some(MediaStage::Plan) | None, None) => MediaState::Plan,
        }))
    }
}

/// Which NeuroBits a list shows. A stage filter shows only Media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeuroBitFilter {
    All,
    Segment(NeuroBitSegment),
    Stage(MediaStage),
}

impl NeuroBitFilter {
    pub fn matches(self, bit: &NeuroBit) -> bool {
        match self {
            NeuroBitFilter::All => true,
            NeuroBitFilter::Segment(segment) => bit.kind.segment() == segment,
            NeuroBitFilter::Stage(stage) => bit.kind.stage() == Some(stage),
        }
    }
}

/// How much a Completed Media NeuroBit was worth: 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rating(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a rating is {min} to {max}, not {0}", min = Rating::MIN, max = Rating::MAX)]
pub struct RatingError(pub u32);

impl Rating {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 5;

    /// Takes a `u32` so a wire value out of `u8` range is refused like 6.
    pub fn new(value: u32) -> Result<Self, RatingError> {
        match u8::try_from(value) {
            Ok(v) if (Self::MIN..=Self::MAX).contains(&v) => Ok(Self(v)),
            _ => Err(RatingError(value)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// An absolute http or https URL as the user wrote it, trimmed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Url(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UrlError {
    #[error("a URL is an absolute http:// or https:// address")]
    Invalid,
    #[error("a URL is longer than {} characters", Url::MAX_CHARS)]
    TooLong,
}

impl Url {
    pub const MAX_CHARS: usize = 2048;

    /// Blank means no URL. Anything else must parse as an http or https URL
    /// with a host. The trimmed text is kept, not the parser's normal form,
    /// so the URL reads back as written.
    pub fn parse(raw: &str) -> Result<Option<Self>, UrlError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(UrlError::TooLong);
        }
        let parsed = url::Url::parse(trimmed).map_err(|_| UrlError::Invalid)?;
        let web = matches!(parsed.scheme(), "http" | "https");
        if !web || parsed.host_str().is_none_or(str::is_empty) {
            return Err(UrlError::Invalid);
        }
        Ok(Some(Self(trimmed.to_owned())))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NeuroBitError {
    #[error("only Media has a stage and a rating")]
    NotMedia,
    #[error("Media needs a stage")]
    StageMissing,
    #[error("{from:?} Media cannot become {to:?}")]
    InvalidTransition { from: MediaStage, to: MediaStage },
    #[error("only Completed Media can be rated")]
    NotCompleted,
}

/// A NeuroBit as a list of them shows it, without its body, Topics, or
/// version, such as on a Topic page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeuroBitSummary {
    pub id: NeuroBitId,
    pub title: Title,
    pub kind: NeuroBitKind,
    pub url: Option<Url>,
}

/// Everything a save replaces. The kind's segment is not here: it is fixed
/// when the NeuroBit is created.
#[derive(Debug, Clone)]
pub struct NeuroBitRevision {
    pub title: Title,
    pub url: Option<Url>,
    pub body: String,
    pub topics: TopicSet,
    /// Required for Media, refused for a Note or a Document.
    pub stage: Option<MediaStage>,
    /// `None` clears the rating.
    pub rating: Option<Rating>,
}

/// One item of knowledge: a piece of Media, a Note from your own thinking,
/// or a Document kept as a resource. `version` counts the changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeuroBit {
    id: NeuroBitId,
    title: Title,
    kind: NeuroBitKind,
    url: Option<Url>,
    body: String,
    topics: TopicSet,
    version: i64,
}

impl NeuroBit {
    /// A new NeuroBit is at version 1. Its segment gives its kind.
    pub fn create(
        id: NeuroBitId,
        title: Title,
        kind: NeuroBitKind,
        url: Option<Url>,
        body: &str,
        topics: TopicSet,
    ) -> Self {
        Self::restore(id, title, kind, url, body, topics, 1)
    }

    /// The body is kept as written, so a Note's layout survives.
    pub fn restore(
        id: NeuroBitId,
        title: Title,
        kind: NeuroBitKind,
        url: Option<Url>,
        body: &str,
        topics: TopicSet,
        version: i64,
    ) -> Self {
        Self {
            id,
            title,
            kind,
            url,
            body: body.to_owned(),
            topics,
            version,
        }
    }

    pub fn id(&self) -> NeuroBitId {
        self.id
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn kind(&self) -> NeuroBitKind {
        self.kind
    }

    pub fn url(&self) -> Option<&Url> {
        self.url.as_ref()
    }

    pub fn body(&self) -> &str {
        &self.body
    }

    pub fn topics(&self) -> &TopicSet {
        &self.topics
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// True when `other` carries the id and segment that created `self`, so
    /// a create of `other` is a retry of that create. The fields a save can
    /// change are not compared: a retry after a save still matches.
    pub fn matches_creation(&self, other: &NeuroBit) -> bool {
        self.id == other.id && self.kind.segment() == other.kind.segment()
    }

    /// Moves Media to `to`. Moving to the current stage changes nothing and
    /// keeps the rating. Leaving Completed drops the rating, since only
    /// Completed Media holds one.
    pub fn advance(&mut self, to: MediaStage) -> Result<(), NeuroBitError> {
        let NeuroBitKind::Media(state) = self.kind else {
            return Err(NeuroBitError::NotMedia);
        };
        let from = state.stage();
        if from == to {
            return Ok(());
        }
        if !from.can_become(to) {
            return Err(NeuroBitError::InvalidTransition { from, to });
        }
        self.kind = NeuroBitKind::Media(match to {
            MediaStage::Plan => MediaState::Plan,
            MediaStage::Viewing => MediaState::Viewing,
            MediaStage::Completed => MediaState::Completed { rating: None },
        });
        self.version += 1;
        Ok(())
    }

    /// Rating with the rating it has changes nothing.
    pub fn rate(&mut self, rating: Rating) -> Result<(), NeuroBitError> {
        match self.kind {
            NeuroBitKind::Media(MediaState::Completed { rating: old }) => {
                if old != Some(rating) {
                    self.kind = NeuroBitKind::Media(MediaState::Completed {
                        rating: Some(rating),
                    });
                    self.version += 1;
                }
                Ok(())
            }
            NeuroBitKind::Media(_) => Err(NeuroBitError::NotCompleted),
            NeuroBitKind::Note | NeuroBitKind::Document => Err(NeuroBitError::NotMedia),
        }
    }

    /// Clearing a NeuroBit with no rating changes nothing.
    pub fn clear_rating(&mut self) {
        if self.kind.rating().is_some() {
            self.kind = NeuroBitKind::Media(MediaState::Completed { rating: None });
            self.version += 1;
        }
    }

    /// Applies a whole save: the stage first, so one save can complete and
    /// rate, then the rating, then the other fields. On an error nothing
    /// changes. The version goes up by one only when something changed.
    pub fn revise(&mut self, revision: NeuroBitRevision) -> Result<(), NeuroBitError> {
        let mut next = self.clone();
        match (revision.stage, next.kind) {
            (Some(stage), _) => next.advance(stage)?,
            (None, NeuroBitKind::Media(_)) => return Err(NeuroBitError::StageMissing),
            (None, NeuroBitKind::Note | NeuroBitKind::Document) => {}
        }
        match revision.rating {
            Some(rating) => next.rate(rating)?,
            None => next.clear_rating(),
        }
        next.title = revision.title;
        next.url = revision.url;
        next.body = revision.body;
        next.topics = revision.topics;
        next.version = self.version;
        if next != *self {
            next.version += 1;
            *self = next;
        }
        Ok(())
    }
}
