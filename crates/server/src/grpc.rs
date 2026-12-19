mod focus;
mod system;

use std::future::Future;
use std::io;
use std::net::SocketAddr;

use proto::lifeos::v1::focus_service_server::FocusServiceServer;
use proto::lifeos::v1::system_service_server::SystemServiceServer;
use sqlx::PgPool;
use tokio::signal::unix::{SignalKind, signal};
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;

use crate::app::focus::FocusZone;
use crate::db::actions::PgActions;

/// Binds `addr`, prints `listening on <bound addr>`, and serves every gRPC
/// service until SIGINT or SIGTERM.
pub async fn serve(addr: SocketAddr, pool: PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let shutdown = shutdown_signal()?;
    let incoming = TcpIncoming::bind(addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    println!("listening on {}", incoming.local_addr()?);
    Server::builder()
        .add_service(SystemServiceServer::new(system::System::new(pool.clone())))
        .add_service(FocusServiceServer::new(focus::Focus::new(FocusZone::new(
            PgActions::new(pool),
        ))))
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
