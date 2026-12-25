use domain::{ActionState, SearchHit, SearchItem, SearchKind, SearchQuery};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::search_hit::Item;
use proto::lifeos::v1::search_service_server::SearchService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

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
        let found = self.search.find(&query).await.map_err(|e| {
            eprintln!("error: storage failed: {e}");
            Status::internal("internal error")
        })?;
        Ok(Response::new(pb::SearchResponse {
            total: u32::try_from(found.total).unwrap_or(u32::MAX),
            hits: found.hits.into_iter().map(to_proto).collect(),
        }))
    }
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
            pb::SearchKind::Action => SearchKind::Action,
            pb::SearchKind::Interaction => SearchKind::Interaction,
            pb::SearchKind::Reflection => SearchKind::Reflection,
            pb::SearchKind::WeeklyReview => SearchKind::WeeklyReview,
            pb::SearchKind::AnnualReview => SearchKind::AnnualReview,
        },
    )
}

fn to_proto(hit: SearchHit) -> pb::SearchHit {
    let item = match hit.item {
        SearchItem::Topic(id) => Item::TopicId(Uuid::from(id).to_string()),
        SearchItem::NeuroBit(id) => Item::NeurobitId(Uuid::from(id).to_string()),
        SearchItem::Person(id) => Item::PersonId(Uuid::from(id).to_string()),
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
        SearchItem::AnnualReview(year) => Item::ReviewYear(year.get()),
    };
    pb::SearchHit {
        title: hit.title,
        excerpt: hit.excerpt,
        item: Some(item),
    }
}
