use domain::{
    NeuroBit, NeuroBitError, NeuroBitFilter, NeuroBitId, NeuroBitInsert, NeuroBitRepository,
    NeuroBitRevision, NeuroBitSave, NeuroBitSegment, NeuroBitSummary, Title, TopicId, TopicSet,
    Url,
};
use uuid::Uuid;

/// The NeuroBit use cases of the Knowledge Zone. Callers pass
/// already-parsed domain values.
pub struct NeuroBits<R> {
    bits: R,
}

#[derive(Debug, thiserror::Error)]
pub enum NeuroBitsError {
    #[error("a NeuroBit with id {} already exists with another kind", Uuid::from(*.0))]
    AlreadyExists(NeuroBitId),
    #[error("no NeuroBit has id {}", Uuid::from(*.0))]
    NotFound(NeuroBitId),
    #[error("no Topic with id {}", Uuid::from(*.0))]
    TopicNotFound(TopicId),
    #[error(transparent)]
    NeuroBit(#[from] NeuroBitError),
    #[error("the NeuroBit changed since version {0}")]
    Stale(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: NeuroBitRepository> NeuroBits<R> {
    pub fn new(bits: R) -> Self {
        NeuroBits { bits }
    }

    /// Idempotent on `id`. A retry with the same kind returns the stored
    /// NeuroBit as it is now.
    pub async fn create(
        &self,
        id: NeuroBitId,
        title: Title,
        segment: NeuroBitSegment,
        url: Option<Url>,
        body: &str,
        topics: TopicSet,
    ) -> Result<NeuroBit, NeuroBitsError> {
        let bit = NeuroBit::create(id, title, segment, url, body, topics);
        match self.bits.insert(&bit).await.map_err(storage)? {
            NeuroBitInsert::Stored => Ok(bit),
            NeuroBitInsert::TopicMissing(topic) => Err(NeuroBitsError::TopicNotFound(topic)),
            NeuroBitInsert::IdTaken => match self.bits.get(id).await.map_err(storage)? {
                Some(stored) if stored.matches_creation(&bit) => Ok(stored),
                Some(_) => Err(NeuroBitsError::AlreadyExists(id)),
                None => Err(storage("the NeuroBit that blocked the insert is gone")),
            },
        }
    }

    /// Replaces everything but the kind of the NeuroBit read at `expected`.
    /// The revision is checked before the version, so a bad change is
    /// refused as such even when it is also stale. A save equal to the
    /// stored NeuroBit returns it without a write.
    pub async fn save(
        &self,
        id: NeuroBitId,
        revision: NeuroBitRevision,
        expected: i64,
    ) -> Result<NeuroBit, NeuroBitsError> {
        let mut bit = self
            .bits
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(NeuroBitsError::NotFound(id))?;
        let loaded = bit.version();
        bit.revise(revision)?;
        if loaded != expected {
            return Err(NeuroBitsError::Stale(expected));
        }
        if bit.version() == loaded {
            return Ok(bit);
        }
        match self.bits.save(&bit, loaded).await.map_err(storage)? {
            NeuroBitSave::Stored => Ok(bit),
            NeuroBitSave::Stale => Err(NeuroBitsError::Stale(expected)),
            NeuroBitSave::TopicMissing(topic) => Err(NeuroBitsError::TopicNotFound(topic)),
        }
    }

    /// By title with case ignored, then creation order.
    pub async fn list(&self, filter: NeuroBitFilter) -> Result<Vec<NeuroBit>, NeuroBitsError> {
        let mut bits = self.bits.list().await.map_err(storage)?;
        bits.retain(|bit| filter.matches(bit));
        Ok(bits)
    }

    /// Every NeuroBit without its body, in `list` order.
    pub async fn summaries(&self) -> Result<Vec<NeuroBitSummary>, NeuroBitsError> {
        self.bits.summaries().await.map_err(storage)
    }

    /// The NeuroBits a Topic page shows, in `list` order.
    pub async fn on_topic(&self, topic: TopicId) -> Result<Vec<NeuroBitSummary>, NeuroBitsError> {
        self.bits.on_topic(topic).await.map_err(storage)
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> NeuroBitsError {
    NeuroBitsError::Storage(e.into())
}
