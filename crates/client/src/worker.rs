use std::fmt;
use std::net::{AddrParseError, SocketAddr};
use std::str::FromStr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use chrono::NaiveDate;
use domain::{Action, ActionId, ActionState, FocusView, Priority, Timing, Title};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use tonic::transport::{Channel, Endpoint};
use tonic::{Code, Status};
use uuid::Uuid;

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
    /// Stores a new open Action.
    CreateAction(Action),
    RescheduleAction {
        id: ActionId,
        to: NaiveDate,
    },
    CompleteAction {
        id: ActionId,
        on: NaiveDate,
    },
    ReopenAction(ActionId),
    ListFocus {
        today: NaiveDate,
    },
}

/// An `Err` holds a message to show the user.
pub enum Reply {
    /// The server's version, or `None` when the call failed.
    Ping(Option<String>),
    ActionCreated(ActionId, Result<(), String>),
    /// A reschedule, completion, or reopen of the Action.
    ActionChanged(ActionId, Result<(), String>),
    Focus(Result<FocusView, String>),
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
    let mut system = SystemServiceClient::new(channel.clone());
    let mut focus = FocusServiceClient::new(channel);
    for command in commands {
        let reply = match command {
            Command::Ping => Reply::Ping(runtime.block_on(async {
                let response = system.ping(pb::PingRequest {}).await.ok()?;
                Some(response.into_inner().server_version)
            })),
            Command::CreateAction(action) => {
                let result = runtime.block_on(focus.create_action(create_request(&action)));
                Reply::ActionCreated(action.id(), result.map(drop).map_err(user_message))
            }
            Command::RescheduleAction { id, to } => {
                let request = pb::RescheduleActionRequest {
                    id: Uuid::from(id).to_string(),
                    to: format_date(to),
                };
                let result = runtime.block_on(focus.reschedule_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::CompleteAction { id, on } => {
                let request = pb::CompleteActionRequest {
                    id: Uuid::from(id).to_string(),
                    on: format_date(on),
                };
                let result = runtime.block_on(focus.complete_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::ReopenAction(id) => {
                let request = pb::ReopenActionRequest {
                    id: Uuid::from(id).to_string(),
                };
                let result = runtime.block_on(focus.reopen_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::ListFocus { today } => {
                let request = pb::ListFocusRequest {
                    today: format_date(today),
                };
                let result = runtime.block_on(focus.list_focus(request));
                Reply::Focus(result.map_err(user_message).and_then(|response| {
                    parse_focus_view(response.into_inner()).map_err(|e| {
                        format!("The server sent a Focus Zone the client cannot read: {e}")
                    })
                }))
            }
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

/// The server's own words for a request it refused. Any other failure, such
/// as a refused connection or a timeout, reads as unreachable.
fn user_message(status: Status) -> String {
    match status.code() {
        Code::InvalidArgument | Code::AlreadyExists | Code::NotFound | Code::FailedPrecondition => {
            status.message().to_owned()
        }
        Code::Internal => "The server hit an error. Try again.".to_owned(),
        _ => "Could not reach the server. Try again.".to_owned(),
    }
}

fn create_request(action: &Action) -> pb::CreateActionRequest {
    pb::CreateActionRequest {
        id: Uuid::from(action.id()).to_string(),
        title: action.title().as_str().to_owned(),
        do_date: format_date(action.do_date()),
        priority: priority_to_proto(action.priority()).into(),
    }
}

fn parse_focus_view(response: pb::ListFocusResponse) -> Result<FocusView, String> {
    Ok(FocusView {
        open: response
            .open
            .into_iter()
            .map(parse_focus_row)
            .collect::<Result<_, _>>()?,
        completed_today: response
            .completed_today
            .into_iter()
            .map(parse_action)
            .collect::<Result<_, _>>()?,
    })
}

fn parse_focus_row(row: pb::FocusAction) -> Result<(Action, Timing), String> {
    let action = parse_action(row.action.ok_or("an open row has no Action")?)?;
    let timing = match pb::Timing::try_from(row.timing) {
        Ok(pb::Timing::Backlog) => Timing::Backlog,
        Ok(pb::Timing::Today) => Timing::Today,
        Ok(pb::Timing::Future) => Timing::Future,
        Ok(pb::Timing::Unspecified) | Err(_) => {
            return Err(format!("unknown timing {}", row.timing));
        }
    };
    Ok((action, timing))
}

fn parse_action(action: pb::Action) -> Result<Action, String> {
    let id = Uuid::parse_str(&action.id).map_err(|_| format!("bad id {:?}", action.id))?;
    let title = Title::parse(&action.title).map_err(|e| format!("bad title: {e}"))?;
    let do_date = parse_date(&action.do_date)?;
    let priority = parse_priority(action.priority)?;
    let state = match action.completed_on {
        None => ActionState::Open,
        Some(on) => ActionState::Done {
            completed_on: parse_date(&on)?,
        },
    };
    Ok(Action::restore(
        ActionId::from(id),
        title,
        do_date,
        priority,
        state,
    ))
}

fn parse_date(raw: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| format!("bad date {raw:?}"))
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn parse_priority(raw: i32) -> Result<Priority, String> {
    Ok(match pb::Priority::try_from(raw) {
        Ok(pb::Priority::Urgent) => Priority::Urgent,
        Ok(pb::Priority::Scheduled) => Priority::Scheduled,
        Ok(pb::Priority::P1) => Priority::P1,
        Ok(pb::Priority::P2) => Priority::P2,
        Ok(pb::Priority::P3) => Priority::P3,
        Ok(pb::Priority::P4) => Priority::P4,
        Ok(pb::Priority::Quick) => Priority::Quick,
        Ok(pb::Priority::Reminder) => Priority::Reminder,
        Ok(pb::Priority::Unspecified) | Err(_) => return Err(format!("unknown priority {raw}")),
    })
}

fn priority_to_proto(priority: Priority) -> pb::Priority {
    match priority {
        Priority::Urgent => pb::Priority::Urgent,
        Priority::Scheduled => pb::Priority::Scheduled,
        Priority::P1 => pb::Priority::P1,
        Priority::P2 => pb::Priority::P2,
        Priority::P3 => pb::Priority::P3,
        Priority::P4 => pb::Priority::P4,
        Priority::Quick => pb::Priority::Quick,
        Priority::Reminder => pb::Priority::Reminder,
    }
}
