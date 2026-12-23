use std::future::Future;
use std::time::Duration;

use chrono::NaiveDate;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::{
    ListActionsRequest, ListActionsResponse, ListFocusRequest, ListFocusResponse, PingRequest,
    PingResponse, PlanRoutinesRequest,
};
use tokio::time::timeout;
use tonic::transport::{Channel, Endpoint};
use tonic::{Response, Status};

use crate::error::Error;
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
                "the server at {} is running, but its database does not answer",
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

    fn system(&self) -> SystemServiceClient<Channel> {
        SystemServiceClient::new(self.channel.clone())
    }

    fn focus(&self) -> FocusServiceClient<Channel> {
        FocusServiceClient::new(self.channel.clone())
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
