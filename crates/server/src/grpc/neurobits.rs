use domain::{
    MediaStage, NeuroBit, NeuroBitError, NeuroBitFilter, NeuroBitId, NeuroBitKind,
    NeuroBitRevision, NeuroBitSegment, NeuroBitSummary, Rating, Title, TopicId, Url,
};
use proto::lifeos::v1 as pb;
use tonic::Status;
use uuid::Uuid;

use super::knowledge::parse_topic_set;
use super::{invalid, parse_uuid, topic_ids};
use crate::app::neurobits::{NeuroBits, NeuroBitsError};
use crate::db::neurobits::PgNeuroBits;

type Zone = NeuroBits<PgNeuroBits>;

/// The NeuroBit RPCs of `KnowledgeService`. Each takes the request message
/// and returns the response message, and `Knowledge` hands them to it.
pub struct NeuroBitRpcs {
    zone: Zone,
}

impl NeuroBitRpcs {
    pub fn new(zone: Zone) -> Self {
        NeuroBitRpcs { zone }
    }

    pub async fn create(
        &self,
        req: pb::CreateNeuroBitRequest,
    ) -> Result<pb::CreateNeuroBitResponse, Status> {
        let id = NeuroBitId::from(parse_uuid("id", &req.id)?);
        let title = parse_title(&req.title)?;
        let segment = parse_kind(req.kind)?.ok_or_else(|| invalid("kind", "a kind is required"))?;
        let stage = req.stage.map(parse_stage).transpose()?;
        let rating = req.rating.map(parse_rating).transpose()?;
        let kind = (segment.new_kind_at(stage, rating)).map_err(|e| status(e.into()))?;
        let url = parse_url(&req.url)?;
        let topics = parse_topic_set(&req.topic_ids)?;
        let bit = self
            .zone
            .create(id, title, kind, url, &req.body, topics)
            .await
            .map_err(status)?;
        Ok(pb::CreateNeuroBitResponse {
            neurobit: Some(to_proto(&bit)),
        })
    }

    pub async fn save(
        &self,
        req: pb::SaveNeuroBitRequest,
    ) -> Result<pb::SaveNeuroBitResponse, Status> {
        let id = NeuroBitId::from(parse_uuid("id", &req.id)?);
        let revision = NeuroBitRevision {
            title: parse_title(&req.title)?,
            url: parse_url(&req.url)?,
            body: req.body,
            topics: parse_topic_set(&req.topic_ids)?,
            stage: req.stage.map(parse_stage).transpose()?,
            rating: req.rating.map(parse_rating).transpose()?,
        };
        let bit = self
            .zone
            .save(id, revision, req.expected_version)
            .await
            .map_err(status)?;
        Ok(pb::SaveNeuroBitResponse {
            neurobit: Some(to_proto(&bit)),
        })
    }

    pub async fn list(
        &self,
        req: pb::ListNeuroBitsRequest,
    ) -> Result<pb::ListNeuroBitsResponse, Status> {
        let segment = req.kind.map(parse_kind).transpose()?.flatten();
        let stage = req.stage.map(parse_stage).transpose()?;
        let filter = match (segment, stage) {
            (None, None) => NeuroBitFilter::All,
            (Some(segment), None) => NeuroBitFilter::Segment(segment),
            (None | Some(NeuroBitSegment::Media), Some(stage)) => NeuroBitFilter::Stage(stage),
            (Some(_), Some(_)) => return Err(invalid("stage", "only Media has a stage")),
        };
        let bits = self.zone.list(filter).await.map_err(status)?;
        Ok(pb::ListNeuroBitsResponse {
            neurobits: bits.iter().map(to_proto).collect(),
        })
    }

    pub async fn summaries(&self) -> Result<pb::ListNeuroBitSummariesResponse, Status> {
        let bits = self.zone.summaries().await.map_err(status)?;
        Ok(pb::ListNeuroBitSummariesResponse {
            neurobits: bits.iter().map(summary_to_proto).collect(),
        })
    }

    /// The NeuroBits that a Topic page shows.
    pub async fn on_topic(&self, topic: TopicId) -> Result<Vec<pb::NeuroBitSummary>, Status> {
        let bits = self.zone.on_topic(topic).await.map_err(status)?;
        Ok(bits.iter().map(summary_to_proto).collect())
    }
}

fn parse_title(raw: &str) -> Result<Title, Status> {
    Title::parse(raw).map_err(|e| invalid("title", e))
}

fn parse_url(raw: &str) -> Result<Option<Url>, Status> {
    Url::parse(raw).map_err(|e| invalid("url", e))
}

fn parse_rating(raw: u32) -> Result<Rating, Status> {
    Rating::new(raw).map_err(|e| invalid("rating", e))
}

/// `None` for UNSPECIFIED.
fn parse_kind(raw: i32) -> Result<Option<NeuroBitSegment>, Status> {
    let kind = pb::NeuroBitKind::try_from(raw)
        .map_err(|_| invalid("kind", format!("{raw} is not a known NeuroBitKind")))?;
    Ok(match kind {
        pb::NeuroBitKind::Unspecified => None,
        pb::NeuroBitKind::Media => Some(NeuroBitSegment::Media),
        pb::NeuroBitKind::Note => Some(NeuroBitSegment::Note),
        pb::NeuroBitKind::Document => Some(NeuroBitSegment::Document),
    })
}

fn parse_stage(raw: i32) -> Result<MediaStage, Status> {
    let stage = pb::MediaStage::try_from(raw)
        .map_err(|_| invalid("stage", format!("{raw} is not a known MediaStage")))?;
    Ok(match stage {
        pb::MediaStage::Unspecified => return Err(invalid("stage", "MediaStage is required")),
        pb::MediaStage::Plan => MediaStage::Plan,
        pb::MediaStage::Viewing => MediaStage::Viewing,
        pb::MediaStage::Completed => MediaStage::Completed,
    })
}

fn status(e: NeuroBitsError) -> Status {
    match e {
        NeuroBitsError::AlreadyExists(_) => Status::already_exists(format!("id: {e}")),
        NeuroBitsError::NotFound(_) => Status::not_found(format!("id: {e}")),
        NeuroBitsError::TopicNotFound(_) => Status::not_found(format!("topic_ids: {e}")),
        NeuroBitsError::NeuroBit(NeuroBitError::NotMedia) => invalid("kind", e),
        NeuroBitsError::NeuroBit(NeuroBitError::StageMissing) => invalid("stage", e),
        NeuroBitsError::NeuroBit(NeuroBitError::InvalidTransition { .. }) => {
            Status::failed_precondition(format!("stage: {e}"))
        }
        NeuroBitsError::NeuroBit(NeuroBitError::NotCompleted) => {
            Status::failed_precondition(format!("rating: {e}"))
        }
        NeuroBitsError::Stale(_) => Status::aborted(format!("expected_version: {e}")),
        NeuroBitsError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn to_proto(bit: &NeuroBit) -> pb::NeuroBit {
    pb::NeuroBit {
        id: Uuid::from(bit.id()).to_string(),
        title: bit.title().as_str().to_owned(),
        kind: kind_to_proto(bit.kind()).into(),
        stage: stage_to_proto(bit.kind()),
        rating: bit.kind().rating().map(|r| r.get().into()),
        url: url_to_proto(bit.url()),
        body: bit.body().to_owned(),
        topic_ids: topic_ids(bit.topics()),
        version: bit.version(),
    }
}

fn summary_to_proto(bit: &NeuroBitSummary) -> pb::NeuroBitSummary {
    pb::NeuroBitSummary {
        id: Uuid::from(bit.id).to_string(),
        title: bit.title.as_str().to_owned(),
        kind: kind_to_proto(bit.kind).into(),
        stage: stage_to_proto(bit.kind),
        rating: bit.kind.rating().map(|r| r.get().into()),
        url: url_to_proto(bit.url.as_ref()),
    }
}

fn kind_to_proto(kind: NeuroBitKind) -> pb::NeuroBitKind {
    match kind {
        NeuroBitKind::Media(_) => pb::NeuroBitKind::Media,
        NeuroBitKind::Note => pb::NeuroBitKind::Note,
        NeuroBitKind::Document => pb::NeuroBitKind::Document,
    }
}

fn stage_to_proto(kind: NeuroBitKind) -> Option<i32> {
    let stage = kind.stage()?;
    let stage = match stage {
        MediaStage::Plan => pb::MediaStage::Plan,
        MediaStage::Viewing => pb::MediaStage::Viewing,
        MediaStage::Completed => pb::MediaStage::Completed,
    };
    Some(stage.into())
}

fn url_to_proto(url: Option<&Url>) -> String {
    url.map_or_else(String::new, |url| url.as_str().to_owned())
}
