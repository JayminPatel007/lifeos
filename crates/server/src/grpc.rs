mod alignment;
mod annual_reviews;
mod cycles;
mod duo_cycles;
mod focus;
mod knowledge;
mod neurobits;
mod notables;
mod people;
mod search;
mod system;
mod trackers;
mod weekly_reviews;

use std::future::Future;
use std::io;
use std::net::SocketAddr;

use chrono::NaiveDate;
use domain::TopicSet;
use proto::lifeos::v1::alignment_service_server::AlignmentServiceServer;
use proto::lifeos::v1::cycle_service_server::CycleServiceServer;
use proto::lifeos::v1::focus_service_server::FocusServiceServer;
use proto::lifeos::v1::knowledge_service_server::KnowledgeServiceServer;
use proto::lifeos::v1::search_service_server::SearchServiceServer;
use proto::lifeos::v1::system_service_server::SystemServiceServer;
use sqlx::PgPool;
use tokio::signal::unix::{SignalKind, signal};
use tonic::Status;
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;
use uuid::Uuid;

use crate::app::alignment::AlignmentZone;
use crate::app::annual_reviews::AnnualReviews;
use crate::app::cycles::CyclesZone;
use crate::app::duo_cycles::DuoCycles;
use crate::app::focus::FocusZone;
use crate::app::guiding_principles::GuidingPrinciplesPage;
use crate::app::knowledge::Topics;
use crate::app::neurobits::NeuroBits;
use crate::app::notables::Notables;
use crate::app::people::People;
use crate::app::planning::Planning;
use crate::app::search::Search;
use crate::app::trackers::Trackers;
use crate::app::weekly_reviews::WeeklyReviews;
use crate::db::actions::PgActions;
use crate::db::alignment::{PgAspirations, PgGoals, PgPillars, PgProjects, PgRoutines};
use crate::db::annual_reviews::PgAnnualReviews;
use crate::db::branches::PgBranches;
use crate::db::cycles::PgDailyEntries;
use crate::db::duo_cycle_reviews::PgDuoCycleReviews;
use crate::db::duo_cycles::PgDuoCycles;
use crate::db::guiding_principles::PgGuidingPrinciples;
use crate::db::knowledge::PgTopics;
use crate::db::neurobits::PgNeuroBits;
use crate::db::notables::PgNotables;
use crate::db::people::{PgInteractions, PgPeople};
use crate::db::search::PgSearch;
use crate::db::trackers::{PgTrackerEntries, PgTrackers};
use crate::db::weekly_reviews::PgWeeklyReviews;

/// Binds `addr`, prints `listening on <bound addr>`, and serves every gRPC
/// service until SIGINT or SIGTERM.
pub async fn serve(addr: SocketAddr, pool: PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let shutdown = shutdown_signal()?;
    let incoming = TcpIncoming::bind(addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    println!("listening on {}", incoming.local_addr()?);
    Server::builder()
        .add_service(SystemServiceServer::new(system::System::new(pool.clone())))
        .add_service(FocusServiceServer::new(focus::Focus::new(
            FocusZone::new(
                PgActions::new(pool.clone()),
                PgRoutines::new(pool.clone()),
                PgDailyEntries::new(pool.clone()),
            ),
            Planning::new(
                PgActions::new(pool.clone()),
                PgAspirations::new(pool.clone()),
                PgGoals::new(pool.clone()),
                PgRoutines::new(pool.clone()),
            ),
        )))
        .add_service(AlignmentServiceServer::new(alignment::Alignment::new(
            AlignmentZone::new(
                PgAspirations::new(pool.clone()),
                PgGoals::new(pool.clone()),
                PgProjects::new(pool.clone()),
                PgPillars::new(pool.clone()),
                PgRoutines::new(pool.clone()),
                PgBranches::new(pool.clone()),
                PgTrackers::new(pool.clone()),
            ),
            GuidingPrinciplesPage::new(PgGuidingPrinciples::new(pool.clone())),
        )))
        .add_service(CycleServiceServer::new(cycles::Cycles::new(
            CyclesZone::new(
                PgActions::new(pool.clone()),
                PgDailyEntries::new(pool.clone()),
            ),
            duo_cycles::DuoCycleRpcs::new(DuoCycles::new(
                PgDuoCycles::new(pool.clone()),
                PgDuoCycleReviews::new(pool.clone()),
            )),
            weekly_reviews::WeeklyReviewRpcs::new(WeeklyReviews::new(
                PgWeeklyReviews::new(pool.clone()),
                PgDailyEntries::new(pool.clone()),
                PgActions::new(pool.clone()),
                PgAspirations::new(pool.clone()),
                PgGoals::new(pool.clone()),
                PgProjects::new(pool.clone()),
                PgDuoCycles::new(pool.clone()),
                PgTrackers::new(pool.clone()),
                PgTrackerEntries::new(pool.clone()),
            )),
            annual_reviews::AnnualReviewRpcs::new(AnnualReviews::new(
                PgAnnualReviews::new(pool.clone()),
                PgActions::new(pool.clone()),
                PgGoals::new(pool.clone()),
                PgDuoCycles::new(pool.clone()),
                PgDuoCycleReviews::new(pool.clone()),
                PgWeeklyReviews::new(pool.clone()),
                PgNotables::new(pool.clone()),
                PgTrackers::new(pool.clone()),
                PgTrackerEntries::new(pool.clone()),
            )),
            trackers::TrackerRpcs::new(Trackers::new(
                PgTrackers::new(pool.clone()),
                PgTrackerEntries::new(pool.clone()),
            )),
        )))
        .add_service(SearchServiceServer::new(search::SearchRpcs::new(
            Search::new(PgSearch::new(pool.clone())),
        )))
        .add_service(KnowledgeServiceServer::new(knowledge::Knowledge::new(
            Topics::new(
                PgTopics::new(pool.clone()),
                PgActions::new(pool.clone()),
                PgGoals::new(pool.clone()),
            ),
            neurobits::NeuroBitRpcs::new(NeuroBits::new(PgNeuroBits::new(pool.clone()))),
            people::PeopleRpcs::new(People::new(
                PgPeople::new(pool.clone()),
                PgInteractions::new(pool.clone()),
            )),
            notables::NotableRpcs::new(Notables::new(PgNotables::new(pool))),
        )))
        .serve_with_incoming_shutdown(incoming, shutdown)
        .await?;
    Ok(())
}

fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}

/// `INVALID_ARGUMENT` whose message starts with the request field's name.
fn invalid(field: &str, reason: impl std::fmt::Display) -> Status {
    Status::invalid_argument(format!("{field}: {reason}"))
}

fn parse_uuid(field: &str, raw: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(raw).map_err(|_| invalid(field, format!("{raw:?} is not a UUID")))
}

/// Accepts exactly `YYYY-MM-DD`, the form the server writes.
fn parse_date(field: &str, raw: &str) -> Result<NaiveDate, Status> {
    let shaped = raw.len() == 10
        && raw.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    shaped
        .then(|| NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok())
        .flatten()
        .ok_or_else(|| invalid(field, format!("{raw:?} is not a date in YYYY-MM-DD form")))
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn topic_ids(topics: &TopicSet) -> Vec<String> {
    topics.iter().map(|id| Uuid::from(id).to_string()).collect()
}
