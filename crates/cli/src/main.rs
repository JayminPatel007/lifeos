//! `lifeos`, the command line for LifeOS. It parses its arguments, calls the
//! server, and prints the answer as text or JSON. The server keeps every rule.

mod action;
mod alignment;
mod annual_review;
mod args;
mod aspiration;
mod backup;
mod date;
mod day;
mod dropped;
mod duo_cycle;
mod duo_cycle_review;
mod error;
mod goal;
mod id;
mod interaction;
mod long_text;
mod neurobit;
mod notable;
mod person;
mod pillars;
mod principles;
mod priority;
mod project;
mod rollup;
mod routine;
mod search;
mod server;
mod target;
mod text;
mod time;
mod topic;
mod topic_flags;
mod tracker;
mod undo;
mod version;
mod view;
mod weekly_review;
mod words;

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use args::{Command, Invocation, Request};
use date::{Clock, SystemClock};
use error::Error;
use server::Server;
use undo::UnderWay;
use view::{Answer, ProjectsView, StatusView, TodayView};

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
        Request::Text(text) => Ok(text),
        Request::Run(invocation) => {
            let under_way = (invocation.changes())
                .then(|| UnderWay::begin(invocation.target, invocation.name.clone()));
            let answer = run(*invocation, json, &SystemClock).await;
            // The change itself goes on without the file.
            let kept = under_way.map(|begun| begun.and_then(|under_way| under_way.end(&answer)));
            let answer = answer?;
            if let Some(Err(e)) = kept {
                warn_of_no_undo(&e, json);
            }
            Ok(if json { answer.json } else { answer.text })
        }
    }
}

/// Only after a success, because an error is the one document on stderr.
fn warn_of_no_undo(e: &io::Error, json: bool) {
    let why = format!(
        "`lifeos undo` cannot take this change back, and may take back an older one, because the \
         change could not be kept: {e}"
    );
    let warning = if json {
        serde_json::json!({ "warning": { "code": "no_undo", "message": why } }).to_string()
    } else {
        format!("warning: {why}")
    };
    let _ = writeln!(io::stderr(), "{warning}");
}

async fn run(invocation: Invocation, json: bool, clock: &impl Clock) -> Result<Answer, Error> {
    let Invocation {
        target, command, ..
    } = invocation;
    let today = target.today(clock);
    let server = Server::at(target);
    Ok(match command {
        Command::Status => StatusView::new(server.ping().await?).into(),
        Command::Today => {
            server.plan_routines(today).await?;
            let (focus, actions, people) = tokio::try_join!(
                server.list_focus(today),
                server.list_actions(today, today),
                person::names(&server)
            )?;
            TodayView::new(today, focus, &actions.success_ids, people)?.into()
        }
        Command::Undo => undo::run(target, &server, today).await?,
        Command::Projects => ProjectsView::new(server.list_active_projects().await?).into(),
        Command::Action(command) => command.run(&server, today).await?,
        Command::Aspiration(command) => command.run(&server).await?,
        Command::Goal(command) => command.run(&server, today).await?,
        Command::Project(command) => command.run(&server, today).await?,
        Command::Routine(command) => command.run(&server, today).await?,
        Command::Pillars(command) => command.run(&server).await?,
        Command::Principles(command) => command.run(&server).await?,
        Command::Day(command) => command.run(&server, today).await?,
        Command::DuoCycle(command) => command.run(&server, today).await?,
        Command::WeeklyReview(command) => command.run(&server, today).await?,
        Command::AnnualReview(command) => command.run(&server, today).await?,
        Command::Tracker(command) => command.run(&server, today).await?,
        Command::Search { query, kinds } => search::run(&server, query, kinds).await?,
        Command::Topic(command) => command.run(&server, today).await?,
        Command::Neurobit(command) => command.run(&server).await?,
        Command::Person(command) => command.run(&server).await?,
        Command::Interaction(command) => command.run(&server, today).await?,
        Command::Notable(command) => command.run(&server, today).await?,
        Command::Backup(command) => command.run(target, json).await?,
    })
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
