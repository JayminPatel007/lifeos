use std::ffi::OsString;
use std::net::SocketAddr;

use chrono::NaiveDate;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Args, CommandFactory, Parser, Subcommand};
use domain::{ActionId, Priority, ProjectId, Title};
use uuid::Uuid;

use crate::date::{Day, parse_date, parse_day};
use crate::error::Error;
use crate::priority;
use crate::target::Target;
use crate::view::VERSION;

/// What the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    /// The text that `--help` or `--version` prints.
    Help(String),
    Run(Invocation),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Invocation {
    pub target: Target,
    pub command: Command,
}

/// Read and change LifeOS from the command line
#[derive(Debug, Parser)]
#[command(name = "lifeos", version = VERSION)]
#[command(
    after_help = "Every command needs --prod, --dev, or --server, as in: lifeos today --prod"
)]
struct Cli {
    #[expect(dead_code, reason = "`ask_for_json` reads it, also when parsing fails")]
    /// Print one JSON document, and errors as JSON on stderr
    #[arg(long, global = true)]
    json: bool,
    #[command(flatten)]
    server: ServerArgs,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Args)]
#[command(next_help_heading = "Which LifeOS (exactly one)")]
struct ServerArgs {
    /// Your own data, in the installed app
    #[arg(long, global = true)]
    prod: bool,
    /// The development data
    #[arg(long, global = true)]
    dev: bool,
    /// A server at another address, for tests
    #[arg(long, global = true, value_name = "IP:PORT", value_parser = parse_addr)]
    server: Option<SocketAddr>,
    /// The day to take as today. Only with --server
    #[arg(long, global = true, value_name = "YYYY-MM-DD", value_parser = parse_date)]
    today: Option<NaiveDate>,
}

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Say whether LifeOS answers, and its version
    Status,
    /// List the Backlog, today's Actions, and what is done today
    Today,
    /// List the Active Projects, with their ids
    Projects,
    /// Add, complete, reopen, move, or drop an Action
    #[command(subcommand)]
    Action(ActionCommand),
}

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum ActionCommand {
    /// Add an Action
    Add {
        /// What to do, in quotes, such as "Buy milk"
        #[arg(value_parser = Title::parse)]
        title: Title,
        /// The Do Date: today, tomorrow, or YYYY-MM-DD
        #[arg(long = "do", value_name = "DATE", default_value = "today", value_parser = parse_day)]
        do_date: Day,
        /// urgent, scheduled, p1, p2, p3, p4, quick, or reminder
        #[arg(long, default_value = "p2", value_parser = priority::parse)]
        priority: Priority,
        /// The Project it belongs to, with an id from `lifeos projects`
        #[arg(long, value_name = "ID", value_parser = parse_id::<ProjectId>)]
        project: Option<ProjectId>,
        /// A UUID for the new Action. A repeat with the same id and fields adds nothing
        #[arg(long, value_name = "UUID", value_parser = parse_id::<ActionId>)]
        id: Option<ActionId>,
    },
    /// Mark an Action done
    Complete {
        /// An id from `lifeos today`
        #[arg(value_parser = parse_id::<ActionId>)]
        id: ActionId,
        /// The day it was done: today or an earlier YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
    /// Open a done or dropped Action again
    Reopen {
        /// The id of the Action
        #[arg(value_parser = parse_id::<ActionId>)]
        id: ActionId,
    },
    /// Move an open Action to another day
    Move {
        /// An id from `lifeos today`
        #[arg(value_parser = parse_id::<ActionId>)]
        id: ActionId,
        /// The new Do Date: today, tomorrow, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        to: Day,
    },
    /// Let an open Action go. Nothing is deleted, and reopen brings it back
    Drop {
        /// An id from `lifeos today`
        #[arg(value_parser = parse_id::<ActionId>)]
        id: ActionId,
    },
}

impl ServerArgs {
    fn target(self) -> Result<Target, Error> {
        let target = match (self.prod, self.dev, self.server) {
            (true, false, None) => Target::Prod,
            (false, true, None) => Target::Dev,
            (false, false, Some(addr)) => {
                return Ok(Target::At {
                    addr,
                    today: self.today,
                });
            }
            (false, false, None) => {
                return Err(Error::usage(
                    "say which LifeOS to use: add --prod for your own data, --dev for the \
                     development data, or --server <IP:PORT>",
                ));
            }
            _ => {
                return Err(Error::usage(
                    "use only one of --prod, --dev, and --server <IP:PORT>",
                ));
            }
        };
        if self.today.is_some() {
            return Err(Error::usage(
                "--today works only with --server <IP:PORT>. Leave it out to use the real today",
            ));
        }
        Ok(target)
    }
}

/// `args` starts with the program's name.
pub fn parse(args: &[OsString]) -> Result<Request, Error> {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => return Ok(Request::Help(e.render().to_string())),
        Err(e) => return Err(usage_error(e)),
    };
    // clap refuses a repeat on one side of the subcommand. With one on each
    // side, it takes the last and says nothing.
    for flag in ["--server", "--today"] {
        if flags(args).filter(|arg| is_flag(arg, flag)).count() > 1 {
            return Err(Error::usage(format!("use {flag} only once")));
        }
    }
    Ok(Request::Run(Invocation {
        target: cli.server.target()?,
        command: cli.command,
    }))
}

/// Read apart from the rest, so that an error in the other arguments can be
/// JSON too.
pub fn ask_for_json(args: &[OsString]) -> bool {
    flags(args).any(|arg| arg == "--json")
}

/// The arguments that can be a flag: those before `--`.
fn flags(args: &[OsString]) -> impl Iterator<Item = &OsString> {
    args.iter().skip(1).take_while(|arg| *arg != "--")
}

fn is_flag(arg: &OsString, flag: &str) -> bool {
    arg.to_str()
        .and_then(|arg| arg.strip_prefix(flag))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}

/// How clap ends each error.
const SEE_HELP: &str = "\n\nFor more information, try '--help'.";

fn usage_error(mut e: clap::Error) -> Error {
    match e.kind() {
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            return no_command(e.render().to_string());
        }
        ErrorKind::MissingSubcommand => return no_command(help_of(&e)),
        ErrorKind::UnknownArgument if !names_a_flag(&e) => {
            e.insert(
                ContextKind::Suggested,
                ContextValue::StyledStrs(vec![
                    "put a value of several words in quotes, such as \"Buy milk\"".into(),
                ]),
            );
        }
        _ => {}
    }
    let text = e.render().to_string();
    let text = text.strip_prefix("error: ").unwrap_or(&text);
    let (message, help) = text.split_once("\n\nUsage:").map_or_else(
        || (text, None),
        |(message, usage)| (message, Some(format!("Usage:{usage}"))),
    );
    Error::Usage {
        message: message.trim_end().trim_end_matches(SEE_HELP).to_owned(),
        help,
    }
}

fn no_command(help: String) -> Error {
    Error::Usage {
        message: "say what to do. Add --help to list the commands".to_owned(),
        help: Some(help),
    }
}

/// The help of the command that lacks a subcommand, such as `lifeos action`.
fn help_of(e: &clap::Error) -> String {
    let mut root = Cli::command();
    root.build();
    let mut command = &mut root;
    if let Some(ContextValue::String(path)) = e.get(ContextKind::InvalidSubcommand) {
        for name in path.split(' ').skip(1) {
            command = command
                .find_subcommand_mut(name)
                .expect("clap names a command that it has");
        }
    }
    command.render_help().to_string()
}

fn names_a_flag(e: &clap::Error) -> bool {
    matches!(e.get(ContextKind::InvalidArg), Some(ContextValue::String(arg)) if arg.starts_with('-'))
}

fn parse_id<T: From<Uuid>>(raw: &str) -> Result<T, String> {
    Uuid::parse_str(raw)
        .map(T::from)
        .map_err(|_| "use a full id, such as 0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71".to_owned())
}

fn parse_addr(raw: &str) -> Result<SocketAddr, String> {
    raw.parse()
        .map_err(|_| "use an IP address and a port, such as 127.0.0.1:50051".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invocation(line: &str) -> Result<Invocation, Error> {
        match parse(&words(line))? {
            Request::Run(invocation) => Ok(invocation),
            Request::Help(help) => panic!("{line} printed {help}"),
        }
    }

    fn words(line: &str) -> Vec<OsString> {
        std::iter::once("lifeos")
            .chain(line.split_whitespace())
            .map(OsString::from)
            .collect()
    }

    #[test]
    fn the_flags_work_on_both_sides_of_the_command() {
        let at = Target::At {
            addr: ([127, 0, 0, 1], 6000).into(),
            today: NaiveDate::from_ymd_opt(2027, 1, 11),
        };
        for (line, target) in [
            ("today --prod", Target::Prod),
            ("--prod today", Target::Prod),
            ("today --json --dev", Target::Dev),
            (
                "--server 127.0.0.1:6000 --today 2027-01-11 --json today",
                at,
            ),
            (
                "today --json --server 127.0.0.1:6000 --today 2027-01-11",
                at,
            ),
            ("--today=2027-01-11 today --server=127.0.0.1:6000", at),
        ] {
            assert_eq!(
                invocation(line),
                Ok(Invocation {
                    target,
                    command: Command::Today
                }),
                "{line}"
            );
        }
    }

    #[test]
    fn a_command_needs_exactly_one_server_and_a_day_only_at_an_address() {
        for line in [
            "today",
            "today --prod --dev",
            "--prod today --dev",
            "--prod today --server 127.0.0.1:6000",
            "--server 127.0.0.1:6000 today --server 127.0.0.1:6001",
            "today --prod --today 2027-01-11",
            "--today 2027-01-11 today --dev",
            "--today 2027-01-11 today --server 127.0.0.1:6000 --today 2027-01-12",
            "today --today 2027-01-11",
        ] {
            assert!(
                matches!(invocation(line), Err(Error::Usage { .. })),
                "{line}"
            );
        }
    }

    #[test]
    fn json_is_asked_for_only_before_the_end_of_the_flags() {
        assert!(ask_for_json(&words("today --json --nonsense")));
        assert!(!ask_for_json(&words("today -- --json")));
    }
}
