use domain::{ActionState, IdKind, IdStart, SearchHit, SearchItem, SearchKind, SearchQuery};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::search_hit::Item;
use proto::lifeos::v1::search_service_server::SearchService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::alignment::{activity_to_proto, goal_status_to_proto, project_status_to_proto};
use super::{format_date, invalid};
use crate::app::search::Search;
use crate::db::search::PgSearch;

pub struct SearchRpcs {
    search: Search<PgSearch>,
}

impl SearchRpcs {
    pub fn new(search: Search<PgSearch>) -> Self {
        SearchRpcs { search }
    }
}

#[tonic::async_trait]
impl SearchService for SearchRpcs {
    async fn search(
        &self,
        request: Request<pb::SearchRequest>,
    ) -> Result<Response<pb::SearchResponse>, Status> {
        let request = request.into_inner();
        let kinds = (request.kinds.iter().map(|raw| parse_kind(*raw))).collect::<Result<_, _>>()?;
        let query = SearchQuery::parse(&request.query)
            .map_err(|e| invalid("query", e))?
            .only(kinds);
        let found = self.search.find(&query).await.map_err(storage)?;
        Ok(Response::new(pb::SearchResponse {
            total: u32::try_from(found.total).unwrap_or(u32::MAX),
            hits: found.hits.into_iter().map(to_proto).collect(),
        }))
    }

    async fn find_by_id_start(
        &self,
        request: Request<pb::FindByIdStartRequest>,
    ) -> Result<Response<pb::FindByIdStartResponse>, Status> {
        let request = request.into_inner();
        let kind = parse_id_kind(request.kind)?;
        let start = IdStart::parse(&request.start).map_err(|e| invalid("start", e))?;
        let found = self.search.find_by_id_start(kind, start).await;
        let (matches, more) = found.map_err(storage)?;
        Ok(Response::new(pb::FindByIdStartResponse {
            matches: (matches.into_iter())
                .map(|found| pb::IdMatch {
                    id: found.id.to_string(),
                    title: found.title,
                })
                .collect(),
            more,
        }))
    }
}

fn parse_id_kind(raw: i32) -> Result<IdKind, Status> {
    let unknown = || invalid("kind", "not a known kind");
    Ok(match pb::IdKind::try_from(raw).map_err(|_| unknown())? {
        pb::IdKind::Unspecified => return Err(unknown()),
        pb::IdKind::Action => IdKind::Action,
        pb::IdKind::LifeAspiration => IdKind::LifeAspiration,
        pb::IdKind::Goal => IdKind::Goal,
        pb::IdKind::Project => IdKind::Project,
        pb::IdKind::Routine => IdKind::Routine,
        pb::IdKind::Topic => IdKind::Topic,
        pb::IdKind::NeuroBit => IdKind::NeuroBit,
        pb::IdKind::Person => IdKind::Person,
        pb::IdKind::Interaction => IdKind::Interaction,
        pb::IdKind::Notable => IdKind::Notable,
        pb::IdKind::Tracker => IdKind::Tracker,
    })
}

fn storage(e: impl std::fmt::Display) -> Status {
    eprintln!("error: storage failed: {e}");
    Status::internal("internal error")
}

/// Never skips a kind that it does not know: with none left, a search would
/// show every kind.
fn parse_kind(raw: i32) -> Result<SearchKind, Status> {
    let unknown = || invalid("kinds", "not a known kind");
    Ok(
        match pb::SearchKind::try_from(raw).map_err(|_| unknown())? {
            pb::SearchKind::Unspecified => return Err(unknown()),
            pb::SearchKind::Topic => SearchKind::Topic,
            pb::SearchKind::Neurobit => SearchKind::NeuroBit,
            pb::SearchKind::Person => SearchKind::Person,
            pb::SearchKind::LifeAspiration => SearchKind::LifeAspiration,
            pb::SearchKind::Goal => SearchKind::Goal,
            pb::SearchKind::Project => SearchKind::Project,
            pb::SearchKind::Action => SearchKind::Action,
            pb::SearchKind::Interaction => SearchKind::Interaction,
            pb::SearchKind::Reflection => SearchKind::Reflection,
            pb::SearchKind::WeeklyReview => SearchKind::WeeklyReview,
            pb::SearchKind::DuoCycleReview => SearchKind::DuoCycleReview,
            pb::SearchKind::AnnualReview => SearchKind::AnnualReview,
        },
    )
}

fn to_proto(hit: SearchHit) -> pb::SearchHit {
    let item = match hit.item {
        SearchItem::Topic(id) => Item::TopicId(Uuid::from(id).to_string()),
        SearchItem::NeuroBit(id) => Item::NeurobitId(Uuid::from(id).to_string()),
        SearchItem::Person(id) => Item::PersonId(Uuid::from(id).to_string()),
        SearchItem::LifeAspiration { id, activity } => {
            Item::LifeAspiration(pb::FoundLifeAspiration {
                id: Uuid::from(id).to_string(),
                activity: activity_to_proto(activity).into(),
            })
        }
        SearchItem::Goal {
            id,
            aspiration,
            status,
        } => Item::Goal(pb::FoundGoal {
            id: Uuid::from(id).to_string(),
            aspiration_id: Uuid::from(aspiration).to_string(),
            status: goal_status_to_proto(status).into(),
        }),
        SearchItem::Project {
            id,
            goal,
            aspiration,
            status,
        } => Item::Project(pb::FoundProject {
            id: Uuid::from(id).to_string(),
            goal_id: Uuid::from(goal).to_string(),
            aspiration_id: Uuid::from(aspiration).to_string(),
            status: project_status_to_proto(status).into(),
        }),
        SearchItem::Action {
            id,
            routine: _,
            do_date,
            state,
            waiting_since,
        } => {
            let (completed_on, dropped_on) = match state {
                ActionState::Open => (None, None),
                ActionState::Done { completed_on } => (Some(completed_on), None),
                ActionState::Dropped { dropped_on } => (None, Some(dropped_on)),
            };
            Item::Action(pb::FoundAction {
                id: Uuid::from(id).to_string(),
                do_date: format_date(do_date),
                completed_on: completed_on.map(format_date),
                dropped_on: dropped_on.map(format_date),
                waiting_since: waiting_since.map(format_date),
            })
        }
        SearchItem::Interaction { id, person, on } => Item::Interaction(pb::FoundInteraction {
            id: Uuid::from(id).to_string(),
            person_id: Uuid::from(person).to_string(),
            on: format_date(on),
        }),
        SearchItem::Reflection(day) => Item::ReflectionDay(format_date(day)),
        SearchItem::WeeklyReview(week) => Item::ReviewWeek(format_date(week.monday())),
        SearchItem::DuoCycleReview { cycle, start } => {
            Item::DuoCycleReview(pb::FoundDuoCycleReview {
                duo_cycle_id: Uuid::from(cycle).to_string(),
                start: format_date(start.monday()),
            })
        }
        SearchItem::AnnualReview(year) => Item::ReviewYear(year.get()),
    };
    pb::SearchHit {
        title: hit.title,
        excerpt: hit.excerpt,
        item: Some(item),
    }
}
