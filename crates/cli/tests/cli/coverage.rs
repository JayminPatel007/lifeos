//! Every call of the server has a command, or a reason to have none. And
//! every command is in the skill, and in the table that `failures` runs.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::failures::COMMANDS;
use crate::rig::lifeos;

enum Use {
    /// The commands that make the call.
    By(&'static [&'static str]),
    /// Any command can make it, when it is used so.
    #[expect(dead_code, reason = "the use is for the reader")]
    Any(&'static str),
    /// No command makes it, for this reason.
    #[expect(dead_code, reason = "the reason is for the reader")]
    Never(&'static str),
}
use Use::{Any, By, Never};

const CALLS: &[(&str, Use)] = &[
    // System
    ("Ping", By(&["status"])),
    // Focus
    ("CreateAction", By(&["action add"])),
    (
        "GetAction",
        By(&["action note", "action show", "action topics", "undo"]),
    ),
    ("ListFocus", By(&["action move", "today"])),
    (
        "ListActions",
        By(&[
            "today",
            "action list",
            "action move",
            "day show",
            "day star",
            "day unstar",
            "day reflect",
        ]),
    ),
    ("ListProjectActions", By(&["project show"])),
    ("LinkAction", By(&["action link"])),
    ("SetActionNeuroBit", By(&["action neurobit"])),
    (
        "RescheduleAction",
        Never("`action move` calls ChangeActions, for one Action too"),
    ),
    ("SetActionTime", By(&["action add", "action time"])),
    ("SetActionPerson", By(&["action person"])),
    ("SetActionDeadline", By(&["action add", "action deadline"])),
    ("SetActionWaiting", By(&["action wait", "action resume"])),
    ("SetActionNote", By(&["action add", "action note"])),
    ("RenameAction", By(&["action rename"])),
    ("SetActionPriority", By(&["action priority"])),
    (
        "DropAction",
        Never("`action drop` calls ChangeActions, for one Action too"),
    ),
    (
        "CompleteAction",
        Never("`action complete` calls ChangeActions, for one Action too"),
    ),
    (
        "ChangeActions",
        By(&["action complete", "action drop", "action move"]),
    ),
    ("TakeBackChange", By(&["undo"])),
    ("ReopenAction", By(&["action reopen"])),
    ("AddRoutineToday", By(&["routine add-today"])),
    ("PlanRoutines", By(&["action move", "today"])),
    // Alignment
    ("CreateAspiration", By(&["aspiration create"])),
    ("SetAspirationActivity", By(&["aspiration status", "undo"])),
    ("CreateGoal", By(&["goal create"])),
    ("EditGoal", By(&["goal edit"])),
    ("SetGoalTracker", By(&["goal tracker"])),
    ("CreateProject", By(&["project create"])),
    ("EditProject", By(&["project edit"])),
    ("SetGoalStatus", By(&["goal status"])),
    ("DropGoal", By(&["goal status"])),
    ("DropProject", By(&["project status"])),
    ("DropRoutine", By(&["routine drop"])),
    ("TakeBackDrop", By(&["undo"])),
    ("ListAspirations", By(&["aspiration list"])),
    ("GetAspirationDashboard", By(&["aspiration show"])),
    (
        "ListAlignment",
        By(&[
            "action add",
            "action link",
            "action list",
            "action neurobit",
            "action person",
            "action show",
            "annual-review show",
            "duo-cycle create",
            "duo-cycle list",
            "duo-cycle move",
            "duo-cycle priority achieve",
            "duo-cycle priority add",
            "duo-cycle priority edit",
            "duo-cycle priority remove",
            "duo-cycle priority unachieve",
            "duo-cycle remove",
            "duo-cycle show",
            "goal edit",
            "goal list",
            "goal show",
            "goal topics",
            "project edit",
            "project list",
            "project show",
            "routine edit",
            "routine list",
            "routine show",
            "undo",
        ]),
    ),
    ("GetPillars", By(&["pillars edit", "pillars show"])),
    ("SetPillars", By(&["pillars edit"])),
    (
        "GetGuidingPrinciples",
        By(&["principles edit", "principles show"]),
    ),
    ("SetGuidingPrinciples", By(&["principles edit"])),
    ("CreateRoutine", By(&["routine create"])),
    ("EditRoutine", By(&["routine edit"])),
    ("SetRoutineStatus", By(&["routine pause", "routine resume"])),
    ("SetProjectStatus", By(&["project status"])),
    ("ListActiveProjects", By(&["projects"])),
    // Days and reviews
    (
        "GetDailyEntry",
        By(&["day show", "day star", "day unstar", "day reflect"]),
    ),
    (
        "SaveDailyEntry",
        By(&["day star", "day unstar", "day reflect"]),
    ),
    ("CreateDuoCycle", By(&["duo-cycle create", "undo"])),
    (
        "ListDuoCycles",
        By(&[
            "duo-cycle list",
            "duo-cycle review show",
            "duo-cycle review edit",
            "duo-cycle review complete",
            "duo-cycle review reopen",
        ]),
    ),
    (
        "SaveDuoCycleReview",
        By(&[
            "duo-cycle review edit",
            "duo-cycle review complete",
            "duo-cycle review reopen",
        ]),
    ),
    ("RemoveDuoCycle", By(&["duo-cycle remove"])),
    (
        "SaveDuoCycle",
        By(&[
            "duo-cycle move",
            "duo-cycle priority add",
            "duo-cycle priority edit",
            "duo-cycle priority remove",
            "duo-cycle priority achieve",
            "duo-cycle priority unachieve",
        ]),
    ),
    (
        "CurrentDuoCycle",
        By(&[
            "duo-cycle show",
            "duo-cycle move",
            "duo-cycle remove",
            "duo-cycle priority add",
            "duo-cycle priority edit",
            "duo-cycle priority remove",
            "duo-cycle priority achieve",
            "duo-cycle priority unachieve",
        ]),
    ),
    (
        "GetWeeklyReview",
        By(&[
            "weekly-review show",
            "weekly-review check",
            "weekly-review uncheck",
            "weekly-review edit",
            "weekly-review complete",
            "weekly-review reopen",
        ]),
    ),
    (
        "SaveWeeklyReview",
        By(&[
            "weekly-review check",
            "weekly-review uncheck",
            "weekly-review edit",
            "weekly-review complete",
            "weekly-review reopen",
        ]),
    ),
    (
        "GetAnnualReview",
        By(&[
            "annual-review show",
            "annual-review edit",
            "annual-review complete",
            "annual-review reopen",
        ]),
    ),
    (
        "SaveAnnualReview",
        By(&[
            "annual-review edit",
            "annual-review complete",
            "annual-review reopen",
        ]),
    ),
    // Trackers
    ("DefineTracker", By(&["tracker create"])),
    (
        "SaveTracker",
        By(&[
            "tracker archive",
            "tracker move",
            "tracker rename",
            "tracker restore",
        ]),
    ),
    (
        "ListTrackers",
        By(&[
            "annual-review show",
            "goal show",
            "tracker archive",
            "tracker clear",
            "tracker list",
            "tracker move",
            "tracker record",
            "tracker rename",
            "tracker restore",
            "tracker summary",
            "tracker values",
            "weekly-review show",
        ]),
    ),
    ("RecordValue", By(&["tracker record"])),
    ("ClearValue", By(&["tracker clear"])),
    ("ListValues", By(&["tracker list", "tracker values"])),
    ("SummarizeTrackers", By(&["tracker summary"])),
    // Knowledge
    ("CreateTopic", By(&["topic create"])),
    ("UpdateTopic", By(&["topic edit"])),
    (
        "ListTopics",
        By(&[
            "action add",
            "action link",
            "action list",
            "action neurobit",
            "action person",
            "action show",
            "goal show",
            "goal topics",
            "interaction add",
            "interaction edit",
            "interaction list",
            "neurobit create",
            "neurobit edit",
            "neurobit list",
            "neurobit rate",
            "neurobit show",
            "neurobit stage",
            "person create",
            "person edit",
            "person list",
            "person show",
            "topic list",
        ]),
    ),
    ("SetActionTopics", By(&["action add", "action topics"])),
    ("SetGoalTopics", By(&["goal topics"])),
    ("GetTopicPage", By(&["topic edit", "topic show"])),
    ("CreateNeuroBit", By(&["neurobit create"])),
    (
        "SaveNeuroBit",
        By(&["neurobit edit", "neurobit rate", "neurobit stage"]),
    ),
    (
        "ListNeuroBits",
        By(&[
            "neurobit edit",
            "neurobit list",
            "neurobit rate",
            "neurobit show",
            "neurobit stage",
        ]),
    ),
    (
        "ListNeuroBitSummaries",
        By(&[
            "action add",
            "action link",
            "action list",
            "action neurobit",
            "action person",
            "action show",
        ]),
    ),
    ("CreatePerson", By(&["person create"])),
    ("SavePerson", By(&["person edit"])),
    (
        "ListPeople",
        By(&[
            "today",
            "action add",
            "action link",
            "action list",
            "action neurobit",
            "action person",
            "action show",
            "person list",
            "topic show",
            "interaction list",
            "interaction add",
            "interaction edit",
        ]),
    ),
    ("GetPerson", By(&["person show", "person edit"])),
    ("AddInteraction", By(&["interaction add"])),
    ("EditInteraction", By(&["interaction edit"])),
    (
        "ListInteractions",
        By(&["topic show", "interaction list", "interaction edit"]),
    ),
    ("MarkNotable", By(&["notable mark"])),
    ("EditNotable", By(&["notable edit"])),
    ("UnmarkNotable", By(&["notable unmark"])),
    ("ListNotables", By(&["notable list", "notable unmark"])),
    // Backups
    ("ListBackups", By(&["backup list", "backup restore"])),
    ("CreateBackup", By(&["backup create"])),
    ("RestoreBackup", By(&["backup restore"])),
    // Across the zones
    ("Search", By(&["search"])),
    ("FindByIdStart", Any("with the start of an id")),
];

#[test]
fn every_call_has_a_row() {
    let mut calls = Vec::new();
    for file in files_under(&repository().join("proto"), "proto") {
        let text = fs::read_to_string(file).unwrap();
        calls.extend(text.lines().filter_map(|line| {
            let (name, _) = line.trim().strip_prefix("rpc ")?.split_once('(')?;
            Some(name.trim().to_owned())
        }));
    }
    calls.sort_unstable();
    let mut rows: Vec<_> = CALLS.iter().map(|(call, _)| (*call).to_owned()).collect();
    rows.sort_unstable();

    assert_eq!(rows, calls, "left: the table, right: the .proto files");
}

#[test]
fn every_command_has_a_row_and_an_example() {
    let commands = commands();
    let in_rows: BTreeSet<_> = (CALLS.iter())
        .flat_map(|(_, by)| match by {
            By(commands) => *commands,
            Any(_) | Never(_) => &[],
        })
        .map(|command| (*command).to_owned())
        .collect();
    assert_eq!(in_rows, commands, "left: the table, right: --help");

    for command in &commands {
        let words: Vec<_> = command.split(' ').collect();
        assert!(
            COMMANDS.iter().any(|example| example.starts_with(&words)),
            "`failures::COMMANDS` has no {command}"
        );
    }
}

#[test]
fn the_skill_has_every_command() {
    let skill: String = files_under(&repository().join("skills/lifeos"), "md")
        .iter()
        .map(|file| fs::read_to_string(file).unwrap())
        .collect();

    for command in commands() {
        let is_there = skill
            .split(&format!("lifeos {command}"))
            .skip(1)
            .any(|rest| rest.starts_with([' ', '`']));
        assert!(is_there, "the skill has no `lifeos {command}`");
    }
}

/// Every command that `--help` lists, such as "action add". But for
/// `completions`, which is for a shell and calls no server.
fn commands() -> BTreeSet<String> {
    let mut commands = BTreeSet::new();
    let mut groups = vec![String::new()];
    while let Some(group) = groups.pop() {
        let args: Vec<_> = group.split_whitespace().chain(["--help"]).collect();
        let help = lifeos(&args).stdout;
        let Some((_, listed)) = help.split_once("Commands:\n") else {
            assert!(commands.insert(group), "a command is listed twice");
            continue;
        };
        let names = listed
            .lines()
            .take_while(|line| !line.is_empty())
            .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| *name != "help");
        groups.extend(names.map(|name| format!("{group} {name}").trim().to_owned()));
    }
    assert!(commands.remove("completions"));
    commands
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files_under(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_under(&path, extension));
        } else if path.extension().is_some_and(|found| found == extension) {
            files.push(path);
        }
    }
    files
}
