use std::ffi::OsString;
use std::net::SocketAddr;

use chrono::NaiveDate;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{ArgMatches, Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use uuid::Uuid;

use crate::action::ActionCommand;
use crate::annual_review::AnnualReviewCommand;
use crate::aspiration::AspirationCommand;
use crate::backup::BackupCommand;
use crate::date::parse_date;
use crate::day::DayCommand;
use crate::duo_cycle::DuoCycleCommand;
use crate::error::Error;
use crate::goal::GoalCommand;
use crate::interaction::InteractionCommand;
use crate::neurobit::NeurobitCommand;
use crate::notable::NotableCommand;
use crate::person::PersonCommand;
use crate::pillars::PillarsCommand;
use crate::principles::PrinciplesCommand;
use crate::project::ProjectCommand;
use crate::routine::RoutineCommand;
use crate::search::{Kind, parse_query};
use crate::target::Target;
use crate::topic::TopicCommand;
use crate::tracker::TrackerCommand;
use crate::view::VERSION;
use crate::weekly_review::WeeklyReviewCommand;

/// What the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    /// The text that `--help`, `--version`, or `completions` prints. It needs
    /// no server.
    Text(String),
    Run(Box<Invocation>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Invocation {
    pub target: Target,
    /// The words of the command, such as "action move".
    pub name: String,
    pub command: Command,
}

/// Read and change LifeOS from the command line
#[derive(Debug, Parser)]
#[command(name = "lifeos", version = VERSION)]
#[command(
    after_help = "Every command but completions needs --prod, --dev, or --server, as in: lifeos today --prod\n\
                  An <ID> can be the start of one, such as 0198b1c2, when only one thing has it"
)]
struct Cli {
    #[expect(dead_code, reason = "`ask_for_json` reads it, also when parsing fails")]
    /// Print one JSON document, and errors as JSON on stderr
    #[arg(long, global = true)]
    json: bool,
    #[command(flatten)]
    server: ServerArgs,
    #[command(subcommand)]
    command: AnyCommand,
}

#[derive(Debug, Subcommand)]
enum AnyCommand {
    #[command(flatten)]
    OfLifeOs(Box<Command>),
    /// Print the script that lets a shell complete the commands with Tab
    ///
    /// For zsh, add this to ~/.zshrc, after compinit:
    ///
    ///     eval "$(lifeos completions zsh)"
    ///
    /// For bash, add `eval "$(lifeos completions bash)"` to ~/.bash_profile. For
    /// fish, add `lifeos completions fish | source` to its config.fish.
    ///
    /// It needs no --prod, --dev, or --server.
    #[command(verbatim_doc_comment)]
    Completions {
        #[arg(value_name = "SHELL")]
        shell: Shell,
    },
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
    /// Take back the last change that lifeos made
    ///
    /// It takes back `action complete`, `move`, and `drop`, `goal status` and
    /// `project status` with `dropped`, `routine drop`, `aspiration status`,
    /// and `duo-cycle remove`, with all that went along. It goes back one
    /// change. After any other change it says that it cannot take that back,
    /// and does nothing.
    ///
    /// When an Action, or what was dropped, changed since, nothing goes back.
    /// Changes of the app do not count. It has an undo of its own.
    Undo,
    /// List, add, complete, or change Actions
    #[command(subcommand)]
    Action(ActionCommand),
    /// List, show, add, or change Life Aspirations
    #[command(subcommand)]
    Aspiration(AspirationCommand),
    /// List, show, add, or change Goals
    #[command(subcommand)]
    Goal(GoalCommand),
    /// List, show, add, or change Projects
    #[command(subcommand)]
    Project(ProjectCommand),
    /// List, show, add, or change Routines, or put one on today's list
    #[command(subcommand)]
    Routine(RoutineCommand),
    /// Show or change your Pillars and Purpose
    #[command(subcommand)]
    Pillars(PillarsCommand),
    /// Show or write your Guiding Principles, the page of what you live by
    #[command(subcommand)]
    Principles(PrinciplesCommand),
    /// Read a day's entry, star its success Actions, or write its reflection
    #[command(subcommand)]
    Day(DayCommand),
    /// Read a DuoCycle, start one, or change its priorities
    #[command(subcommand)]
    DuoCycle(DuoCycleCommand),
    /// Read a week's review, work through its steps, or write its notes
    #[command(subcommand)]
    WeeklyReview(WeeklyReviewCommand),
    /// Read or write a year's review
    #[command(subcommand)]
    AnnualReview(AnnualReviewCommand),
    /// List, define, or change Trackers, and record their values
    #[command(subcommand)]
    Tracker(TrackerCommand),
    /// Find what you half remember
    ///
    /// It looks through the titles and texts of Topics, NeuroBits, People,
    /// Life Aspirations, Goals, Projects, and Actions, and through
    /// interactions, reflections, and the reviews of weeks, DuoCycles, and
    /// years. Every word has to be there, in any order. Case and accents do
    /// not matter.
    ///
    /// It shows lines of private texts, such as reflections. --kind keeps it
    /// to what you need.
    Search {
        /// The words, in quotes, such as "heart rate"
        #[arg(value_name = "WORDS", value_parser = parse_query)]
        query: String,
        /// Find only this kind. Repeat it for more than one
        #[arg(long = "kind", value_name = "KIND")]
        kinds: Vec<Kind>,
    },
    /// List, show, create, or edit Topics
    #[command(subcommand)]
    Topic(TopicCommand),
    /// List, show, create, edit, or rate NeuroBits: Media, Notes, and Documents
    #[command(subcommand)]
    Neurobit(NeurobitCommand),
    /// List, show, create, or edit People
    #[command(subcommand)]
    Person(PersonCommand),
    /// List, add, or edit interactions with People
    #[command(subcommand)]
    Interaction(InteractionCommand),
    /// List, mark, edit, or unmark what mattered
    #[command(subcommand)]
    Notable(NotableCommand),
    /// List the backups of an installed LifeOS, make one, or go back to one
    #[command(subcommand)]
    Backup(BackupCommand),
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
    let parsed = (Cli::command().try_get_matches_from(args))
        .and_then(|matches| Ok((Cli::from_arg_matches(&matches)?, name_of(&matches))));
    let (cli, name) = match parsed {
        Ok(parsed) => parsed,
        Err(e) if !e.use_stderr() => return Ok(Request::Text(e.render().to_string())),
        Err(e) => return Err(usage_error(e)),
    };
    let command = match cli.command {
        AnyCommand::OfLifeOs(command) => *command,
        AnyCommand::Completions { shell } => return Ok(Request::Text(completions(shell))),
    };
    // clap refuses a repeat on one side of the subcommand. With one on each
    // side, it takes the last and says nothing.
    for flag in ["--server", "--today"] {
        if flags(args).filter(|arg| is_flag(arg, flag)).count() > 1 {
            return Err(Error::usage(format!("use {flag} only once")));
        }
    }
    Ok(Request::Run(Box::new(Invocation {
        target: cli.server.target()?,
        name,
        command,
    })))
}

fn completions(shell: Shell) -> String {
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "lifeos", &mut script);
    String::from_utf8(script).expect("clap writes UTF-8")
}

fn name_of(mut matches: &ArgMatches) -> String {
    let mut words = Vec::new();
    while let Some((word, of_word)) = matches.subcommand() {
        words.push(word);
        matches = of_word;
    }
    words.join(" ")
}

impl Invocation {
    /// Whether it may change something. What is not known to only read does,
    /// so that an undo never takes back the change before it by mistake.
    pub fn changes(&self) -> bool {
        match &self.command {
            Command::Status
            | Command::Today
            | Command::Projects
            | Command::Undo
            | Command::Search { .. }
            // A backup changes no data. A restore changes all of it, and the
            // menu bar program then deletes what an undo would take back.
            | Command::Backup(_) => false,
            _ => !["list", "show", "values", "summary"]
                .iter()
                .any(|read| self.name.ends_with(&format!(" {read}"))),
        }
    }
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
            let quotes = "put a value of several words in quotes, such as \"Buy milk\"";
            tip(&mut e, &[quotes, NAMES_FLAGS]);
        }
        // Where a flag is close to it, clap names that one.
        ErrorKind::UnknownArgument if e.get(ContextKind::SuggestedArg).is_none() => {
            let dash = "put -- before a value that starts with -";
            tip(&mut e, &[NAMES_FLAGS, dash]);
        }
        ErrorKind::InvalidSubcommand => {
            if let Some(ContextValue::String(word)) = e.get(ContextKind::InvalidSubcommand)
                && let Some(place) = place_of(word)
            {
                // This one is sure, and what clap names is a guess.
                e.insert(ContextKind::SuggestedSubcommand, ContextValue::None);
                tip(&mut e, &[&place]);
            }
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

const NAMES_FLAGS: &str = "a value may need a flag. --help after the command lists its flags";

/// Where a word that is no command here is one, such as "use lifeos action
/// add" for `lifeos add`. An Action is what most commands are about, so its
/// own comes alone. A word that most groups have, such as `edit`, says too
/// little to name one.
fn place_of(word: &str) -> Option<String> {
    let mut root = Cli::command();
    root.build();
    let mut found = Vec::new();
    let mut groups = vec![(root.get_name().to_owned(), &root)];
    while let Some((path, group)) = groups.pop() {
        for command in group.get_subcommands() {
            let path = format!("{path} {}", command.get_name());
            if command.get_name() == word || command.get_all_aliases().any(|name| name == word) {
                found.push(path.clone());
            }
            groups.push((path, command));
        }
    }
    found.retain(|path| !path.contains(" help"));
    found.sort_unstable();
    if let Some(of_actions) = found.iter().find(|path| path.starts_with("lifeos action ")) {
        found = vec![of_actions.clone()];
    }
    (1..=3)
        .contains(&found.len())
        .then(|| format!("use {}", found.join(" or ")))
}

fn tip(e: &mut clap::Error, tips: &[&str]) {
    let tips = tips.iter().map(|tip| tip.to_string().into()).collect();
    e.insert(ContextKind::Suggested, ContextValue::StyledStrs(tips));
}

fn names_a_flag(e: &clap::Error) -> bool {
    matches!(e.get(ContextKind::InvalidArg), Some(ContextValue::String(arg)) if arg.starts_with('-'))
}

pub fn parse_id<T: From<Uuid>>(raw: &str) -> Result<T, String> {
    Uuid::parse_str(raw).map(T::from).map_err(|_| {
        "use a full id, such as 0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71, or leave it out to get a new one"
            .to_owned()
    })
}

/// The word that an argument takes for `value`.
pub fn word(value: impl ValueEnum) -> String {
    let value = value.to_possible_value().expect("no value is hidden");
    value.get_name().to_owned()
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
            Request::Run(invocation) => Ok(*invocation),
            Request::Text(help) => panic!("{line} printed {help}"),
        }
    }

    fn words(line: &str) -> Vec<OsString> {
        std::iter::once("lifeos")
            .chain(line.split_whitespace())
            .map(OsString::from)
            .collect()
    }

    #[test]
    fn a_command_that_can_change_something_is_known_by_its_name() {
        let id = "0198b1c2";
        for (line, name, changes) in [
            ("today", "today", false),
            ("undo", "undo", false),
            ("action list", "action list", false),
            ("backup create", "backup create", false),
            ("backup restore 20261226", "backup restore", false),
            (
                "tracker summary --from today --to today",
                "tracker summary",
                false,
            ),
            (&format!("action done {id}"), "action complete", true),
            (&format!("goal status {id} dropped"), "goal status", true),
            (
                "duo-cycle priority remove 1",
                "duo-cycle priority remove",
                true,
            ),
        ] {
            let Ok(Request::Run(run)) = parse(&words(&format!("{line} --dev"))) else {
                panic!("{line} does not parse");
            };
            assert_eq!((run.name.as_str(), run.changes()), (name, changes));
        }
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
                    name: "today".to_owned(),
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
