use std::future::Future;
use std::time::Duration;

use chrono::NaiveDate;
use domain::{ActionId, Priority, ProjectId, Title};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, DropActionRequest, ListActionsRequest,
    ListActionsResponse, ListActiveProjectsRequest, ListFocusRequest, ListFocusResponse,
    PingRequest, PingResponse, PlanRoutinesRequest, Project, ReopenActionRequest,
    RescheduleActionRequest,
};
use tokio::time::timeout;
use tonic::transport::{Channel, Endpoint};
use tonic::{Response, Status};
use uuid::Uuid;

use crate::error::Error;
use crate::priority;
use crate::target::Target;

const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const CALL_TIMEOUT: Duration = Duration::from_secs(2);

/// One LifeOS server. Its first call makes the connection.
pub struct Server {
    target: Target,
    channel: Channel,
}

impl Server {
    pub fn at(target: Target) -> Self {
        let channel = Endpoint::from_shared(format!("http://{}", target.addr()))
            .expect("a socket address forms a valid URI")
            .connect_timeout(CONNECT_TIMEOUT)
            .connect_lazy();
        Server { target, channel }
    }

    /// Fails as unreachable when the server has no database.
    pub async fn ping(&self) -> Result<PingResponse, Error> {
        let reply = self.call(self.system().ping(PingRequest {})).await?;
        if !reply.db_ok {
            return Err(Error::Unreachable(format!(
                "the server at {} is running, but its database does not answer.",
                self.target.addr()
            )));
        }
        Ok(reply)
    }

    /// Adds the Actions that Routines bring on `today`. A repeat adds none.
    pub async fn plan_routines(&self, today: NaiveDate) -> Result<(), Error> {
        let today = today.to_string();
        self.call(self.focus().plan_routines(PlanRoutinesRequest { today }))
            .await?;
        Ok(())
    }

    pub async fn list_focus(&self, today: NaiveDate) -> Result<ListFocusResponse, Error> {
        let today = today.to_string();
        self.call(self.focus().list_focus(ListFocusRequest { today }))
            .await
    }

    pub async fn list_actions(&self, day: NaiveDate) -> Result<ListActionsResponse, Error> {
        let day = day.to_string();
        self.call(self.focus().list_actions(ListActionsRequest {
            from: day.clone(),
            to: day,
        }))
        .await
    }

    pub async fn list_active_projects(&self) -> Result<Vec<Project>, Error> {
        let request = ListActiveProjectsRequest {};
        let reply = self
            .call(self.alignment().list_active_projects(request))
            .await?;
        Ok(reply.projects)
    }

    /// A repeat with the same id and fields adds nothing.
    pub async fn create_action(
        &self,
        id: ActionId,
        title: &Title,
        do_date: NaiveDate,
        priority: Priority,
        project: Option<ProjectId>,
    ) -> Result<Action, Error> {
        let request = CreateActionRequest {
            id: Uuid::from(id).to_string(),
            title: title.as_str().to_owned(),
            do_date: do_date.to_string(),
            priority: priority::to_proto(priority).into(),
            project_id: project.map(|id| Uuid::from(id).to_string()),
            neurobit_id: None,
        };
        changed(self.call(self.focus().create_action(request)).await?.action)
    }

    pub async fn complete_action(&self, id: ActionId, on: NaiveDate) -> Result<Action, Error> {
        let request = CompleteActionRequest {
            id: Uuid::from(id).to_string(),
            on: on.to_string(),
        };
        changed(
            self.call(self.focus().complete_action(request))
                .await?
                .action,
        )
    }

    pub async fn reopen_action(&self, id: ActionId) -> Result<Action, Error> {
        let request = ReopenActionRequest {
            id: Uuid::from(id).to_string(),
        };
        changed(self.call(self.focus().reopen_action(request)).await?.action)
    }

    pub async fn reschedule_action(
        &self,
        id: ActionId,
        to: NaiveDate,
        today: NaiveDate,
    ) -> Result<Action, Error> {
        let request = RescheduleActionRequest {
            id: Uuid::from(id).to_string(),
            to: to.to_string(),
            today: today.to_string(),
        };
        changed(
            self.call(self.focus().reschedule_action(request))
                .await?
                .action,
        )
    }

    pub async fn drop_action(&self, id: ActionId, on: NaiveDate) -> Result<Action, Error> {
        let request = DropActionRequest {
            id: Uuid::from(id).to_string(),
            on: on.to_string(),
        };
        changed(self.call(self.focus().drop_action(request)).await?.action)
    }

    fn system(&self) -> SystemServiceClient<Channel> {
        SystemServiceClient::new(self.channel.clone())
    }

    fn focus(&self) -> FocusServiceClient<Channel> {
        FocusServiceClient::new(self.channel.clone())
    }

    fn alignment(&self) -> AlignmentServiceClient<Channel> {
        AlignmentServiceClient::new(self.channel.clone())
    }

    async fn call<T>(
        &self,
        reply: impl Future<Output = Result<Response<T>, Status>>,
    ) -> Result<T, Error> {
        match timeout(CALL_TIMEOUT, reply).await {
            Ok(Ok(response)) => Ok(response.into_inner()),
            Ok(Err(status)) => Err(Error::from_status(&status, self.target)),
            Err(_) => Err(Error::Unreachable(format!(
                "LifeOS at {} did not answer within {} seconds. Its server or its database may be stuck.",
                self.target.addr(),
                CALL_TIMEOUT.as_secs()
            ))),
        }
    }
}

fn changed(action: Option<Action>) -> Result<Action, Error> {
    action.ok_or_else(|| Error::unreadable("an answer without its Action"))
}
