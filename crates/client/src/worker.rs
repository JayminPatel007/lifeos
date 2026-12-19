use std::fmt;
use std::net::{AddrParseError, SocketAddr};
use std::str::FromStr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use proto::lifeos::v1::PingRequest;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use tonic::transport::{Channel, Endpoint};

/// Bounds every call so a dead server reads as unreachable well inside two seconds.
const CALL_TIMEOUT: Duration = Duration::from_millis(500);

/// The address of the LifeOS server, such as `127.0.0.1:50051`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerAddr(SocketAddr);

impl From<SocketAddr> for ServerAddr {
    fn from(addr: SocketAddr) -> Self {
        ServerAddr(addr)
    }
}

impl FromStr for ServerAddr {
    type Err = AddrParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(ServerAddr)
    }
}

impl fmt::Display for ServerAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub enum Command {
    Ping,
}

pub enum Reply {
    /// The server's version, or `None` when the call failed.
    Ping(Option<String>),
}

/// A thread that owns a tokio runtime and the gRPC client. The UI hands it
/// commands and polls for replies, so the UI thread never waits on the network.
/// The thread exits when the `Worker` is dropped.
pub struct Worker {
    commands: Sender<Command>,
    replies: Receiver<Reply>,
}

impl Worker {
    /// The worker asks `ctx` to repaint after each reply it queues.
    pub fn spawn(server: ServerAddr, ctx: egui::Context) -> Self {
        let (commands, command_rx) = mpsc::channel();
        let (reply_tx, replies) = mpsc::channel();
        thread::Builder::new()
            .name("grpc-worker".into())
            .spawn(move || run(server, command_rx, reply_tx, ctx))
            .expect("spawn the gRPC worker thread");
        Worker { commands, replies }
    }

    pub fn send(&self, command: Command) {
        // The worker thread lives as long as `self`, so the send only fails
        // if the thread panicked, and then there is nobody to tell.
        let _ = self.commands.send(command);
    }

    pub fn try_recv(&self) -> Option<Reply> {
        self.replies.try_recv().ok()
    }
}

fn run(
    server: ServerAddr,
    commands: Receiver<Command>,
    replies: Sender<Reply>,
    ctx: egui::Context,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build the worker's tokio runtime");
    // A lazy channel connects on the first call and reconnects after the
    // server goes away and comes back.
    let channel = runtime.block_on(async { connect_lazy(server) });
    let mut system = SystemServiceClient::new(channel);
    for command in commands {
        let reply = match command {
            Command::Ping => Reply::Ping(runtime.block_on(async {
                let response = system.ping(PingRequest {}).await.ok()?;
                Some(response.into_inner().server_version)
            })),
        };
        if replies.send(reply).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

fn connect_lazy(server: ServerAddr) -> Channel {
    Endpoint::from_shared(format!("http://{server}"))
        .expect("a socket address forms a valid URI")
        .connect_timeout(CALL_TIMEOUT)
        .timeout(CALL_TIMEOUT)
        .connect_lazy()
}
