//! `lifeos`, the command line for LifeOS. It parses its arguments, calls the
//! server, and prints the answer as text or JSON. The server keeps every rule.

mod args;
mod date;
mod error;
mod priority;
mod server;
mod target;
mod text;
mod view;

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use args::{ActionCommand, Command, Invocation, Request};
use chrono::NaiveDate;
use date::{Clock, SystemClock};
use domain::ActionId;
use error::Error;
use server::Server;
use view::{Change, ChangedView, ProjectsView, StatusView, TodayView, View};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    let json = args::ask_for_json(&args);
    match answer(&args, json).await.and_then(|text| print(&text)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let report = if json { e.to_json() } else { text::error(&e) };
            let _ = writeln!(io::stderr(), "{report}");
            ExitCode::from(e.exit_code())
        }
    }
}

async fn answer(args: &[OsString], json: bool) -> Result<String, Error> {
    match args::parse(args)? {
        Request::Help(help) => Ok(help),
        Request::Run(invocation) => {
            let view = run(invocation, &SystemClock).await?;
            Ok(if json {
                view.to_json()
            } else {
                text::view(&view)
            })
        }
    }
}

async fn run(invocation: Invocation, clock: &impl Clock) -> Result<View, Error> {
    let Invocation { target, command } = invocation;
    let today = target.today(clock);
    let server = Server::at(target);
    Ok(match command {
        Command::Status => View::Status(StatusView::new(server.ping().await?)),
        Command::Today => {
            server.plan_routines(today).await?;
            let (focus, actions) =
                tokio::try_join!(server.list_focus(today), server.list_actions(today))?;
            View::Today(TodayView::new(today, focus, &actions.open_success_ids)?)
        }
        Command::Projects => {
            View::Projects(ProjectsView::new(server.list_active_projects().await?))
        }
        Command::Action(command) => View::Changed(change_action(&server, command, today).await?),
    })
}

async fn change_action(
    server: &Server,
    command: ActionCommand,
    today: NaiveDate,
) -> Result<ChangedView, Error> {
    let (change, action) = match command {
        ActionCommand::Add {
            title,
            do_date,
            priority,
            project,
            id,
        } => {
            let id = id.unwrap_or_else(ActionId::new);
            let action = server
                .create_action(id, &title, do_date.date(today), priority, project)
                .await
                .map_err(|e| e.of_add(id))?;
            (Change::Added, action)
        }
        ActionCommand::Complete { id, on } => {
            let action = server.complete_action(id, on.date(today)).await?;
            (Change::Completed, action)
        }
        ActionCommand::Reopen { id } => (Change::Reopened, server.reopen_action(id).await?),
        ActionCommand::Move { id, to } => {
            let action = server.reschedule_action(id, to.date(today), today).await?;
            (Change::Moved, action)
        }
        ActionCommand::Drop { id } => (Change::Dropped, server.drop_action(id, today).await?),
    };
    ChangedView::new(change, action)
}

/// A reader such as `head` may close the pipe early. That is not a failure.
fn print(text: &str) -> Result<(), Error> {
    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{}", text.trim_end()).and_then(|()| stdout.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            Err(Error::Internal(format!("cannot write the output: {e}")))
        }
        _ => Ok(()),
    }
}
