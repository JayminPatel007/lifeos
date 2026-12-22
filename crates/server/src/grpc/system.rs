use proto::lifeos::v1::system_service_server::SystemService;
use proto::lifeos::v1::{PingRequest, PingResponse};
use sqlx::PgPool;
use tonic::{Request, Response, Status};

/// The release that `scripts/bundle.sh` built, or `dev` for any other build.
const VERSION: &str = match option_env!("LIFEOS_VERSION") {
    Some(version) => version,
    None => "dev",
};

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
            server_version: VERSION.to_owned(),
            db_ok,
        }))
    }
}
