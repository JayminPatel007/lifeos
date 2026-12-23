use chrono::NaiveDate;
use clap::Subcommand;
use domain::{ActionId, Priority, RoutineId};
use proto::lifeos::v1::AddRoutineTodayRequest;
use uuid::Uuid;

use crate::action;
use crate::args::parse_id;
use crate::error::Error;
use crate::priority;
use crate::server::Server;
use crate::view::{Answer, Change};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum RoutineCommand {
    /// Put a Routine on today's list. A repeat adds nothing
    AddToday {
        /// The id of an Active Routine
        #[arg(value_parser = parse_id::<RoutineId>)]
        id: RoutineId,
        /// urgent, scheduled, p1, p2, p3, p4, quick, or reminder
        #[arg(long, default_value = "p2", value_parser = priority::parse)]
        priority: Priority,
    },
}

impl RoutineCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        match self {
            RoutineCommand::AddToday { id, priority } => {
                let request = AddRoutineTodayRequest {
                    routine_id: Uuid::from(id).to_string(),
                    action_id: Uuid::from(ActionId::new()).to_string(),
                    today: today.to_string(),
                    priority: priority::to_proto(priority).into(),
                };
                let reply = server
                    .call(server.focus().add_routine_today(request))
                    .await?;
                action::changed(Change::PutOnToday, reply.action)
            }
        }
    }
}
