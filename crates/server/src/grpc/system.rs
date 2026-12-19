use proto::lifeos::v1::system_service_server::SystemService;
use proto::lifeos::v1::{PingRequest, PingResponse};
use sqlx::PgPool;
use tonic::{Request, Response, Status};

pub struct System {
    pool: PgPool,
}

impl System {
    pub fn new(pool: PgPool) -> Self {
        System { pool }
    }
}

#[tonic::async_trait]
impl SystemService for System {
    async fn ping(&self, _: Request<PingRequest>) -> Result<Response<PingResponse>, Status> {
        let db_ok = sqlx::query("SELECT 1").execute(&self.pool).await.is_ok();
        Ok(Response::new(PingResponse {
            server_version: env!("CARGO_PKG_VERSION").to_owned(),
            db_ok,
        }))
    }
}
