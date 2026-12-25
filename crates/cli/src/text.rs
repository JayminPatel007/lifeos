//! The answers and errors as text for a person. Each Action is one line.

use std::fmt::{self, Write};

use crate::error::Error;
use crate::view::{
    Change, ChangedAction, ChangedTogetherView, ChangedView, FocusItem, ProjectsView, StatusView,
    Stayed, Timing, TodayView, View,
};

pub fn error(e: &Error) -> String {
    match e {
        Error::Usage {
            message,
            help: Some(help),
        } => format!("error: {message}\n\n{}", help.trim_end()),
        Error::StarsTaken { stars, .. } => {
            let stars: String = (stars.iter())
                .map(|star| format!("\n  {}  ★ {}", star.id, OneLine(&star.title)))
                .collect();
            format!("error: {e}\n{stars}")
        }
        Error::Ambiguous { matches, .. } => {
            let matches: String = (matches.iter())
                .map(|found| format!("\n  {}  {}", found.id, OneLine(&found.title)))
                .collect();
            format!("error: {e}\n{matches}")
        }
        _ => format!("error: {e}"),
    }
}

impl View for StatusView {
    fn text(&self) -> String {
        status_text(self)
    }
}

impl View for TodayView {
    fn text(&self) -> String {
        today_text(self)
    }
}

impl View for ProjectsView {
    fn text(&self) -> String {
        projects_text(self)
    }
}

impl View for ChangedView {
    fn text(&self) -> String {
        changed_text(self)
    }
}

impl View for ChangedTogetherView {
    fn text(&self) -> String {
        changed_together_text(self)
    }
}

fn status_text(status: &StatusView) -> String {
    format!(
        "LifeOS is running, and its database answers.\nServer version: {}\nCLI version:    {}",
        OneLine(&status.server_version),
        status.cli_version
    )
}

fn today_text(today: &TodayView) -> String {
    let (backlog, on_today): (Vec<_>, Vec<_>) = today
        .open
        .iter()
        .partition(|item| item.timing == Some(Timing::Backlog));
    let mut text = today.date.format("%A, %-d %B %Y\n").to_string();
    if today.open.is_empty() {
        text += "\nNo open Actions for today or in the Backlog.\n";
    }
    for (heading, items) in [
        ("Backlog", backlog),
        ("Today", on_today),
        ("Waiting", today.waiting.iter().collect()),
        ("Done today", today.completed_today.iter().collect()),
    ] {
        if !items.is_empty() {
            text += &format!("\n{heading} ({})\n", items.len());
            for item in items {
                text += &format!("{}\n", FocusLine(item));
            }
        }
    }
    let mut items = (today.open.iter())
        .chain(&today.waiting)
        .chain(&today.completed_today);
    if items.any(|item| item.starred) {
        text += "\n★ is a success Action: it would make the day a success.\n";
    }
    text
}

fn projects_text(ProjectsView { projects }: &ProjectsView) -> String {
    if projects.is_empty() {
        return "No Active Projects.".to_owned();
    }
    projects
        .iter()
        .map(|project| format!("{}  {}\n", project.id, OneLine(&project.title)))
        .collect()
}

fn changed_text(
    ChangedView {
        change,
        names,
        action,
    }: &ChangedView,
) -> String {
    let ChangedAction {
        action,
        project_id,
        neurobit_id,
        person_id,
        topic_ids,
        moved_from,
        star_lost_on,
        ..
    } = action;
    let title = OneLine(&action.title);
    let do_date = &action.do_date;
    let what = match change {
        Change::Added => {
            let mut added = format!("Added \"{title}\" for {do_date}");
            if let Some(time) = &action.time {
                added += &format!(" at {time}");
            }
            added += &format!(", {}", action.priority);
            for (how, value) in [
                ("in", &names.project),
                ("about", &names.person),
                ("using", &names.neurobit),
                ("due by", &action.deadline),
            ] {
                if let Some(value) = value {
                    added += &format!(", {how} {}", OneLine(value));
                }
            }
            if !action.note.is_empty() {
                added += ", with a note";
            }
            match topic_ids.len() {
                0 => {}
                1 => added += ", linked to 1 Topic",
                n => added += &format!(", linked to {n} Topics"),
            }
            added + "."
        }
        Change::Completed => format!("Completed \"{title}\"{}.", on(&action.completed_on)),
        Change::Reopened => format!("Reopened \"{title}\", for {do_date}."),
        Change::Moved => match moved_from {
            Some(from) => format!("Moved \"{title}\" from {from} to {do_date}."),
            None => format!("\"{title}\" is on {do_date} already."),
        },
        Change::Dropped => format!("Dropped \"{title}\"{}.", on(&action.dropped_on)),
        Change::Renamed => format!("Renamed it to \"{title}\"."),
        Change::Prioritized => {
            format!("Set the priority of \"{title}\" to {}.", action.priority)
        }
        Change::Timed => match &action.time {
            Some(time) => format!("Set the time of \"{title}\" to {time}."),
            None => format!("\"{title}\" has no time now."),
        },
        Change::Noted => match action.note.is_empty() {
            true => format!("\"{title}\" has no note now."),
            false => format!("Wrote the note of \"{title}\"."),
        },
        Change::Linked => match project_id {
            Some(id) => {
                let project = OneLine(names.project.as_ref().unwrap_or(id));
                format!("Linked \"{title}\" to the Project {project}.")
            }
            None => format!("\"{title}\" belongs to no Project now."),
        },
        Change::NeuroBitSet => match neurobit_id {
            Some(id) => {
                let neurobit = OneLine(names.neurobit.as_ref().unwrap_or(id));
                format!("\"{title}\" uses the NeuroBit {neurobit} now.")
            }
            None => format!("\"{title}\" uses no NeuroBit now."),
        },
        Change::DeadlineSet => match &action.deadline {
            Some(day) => format!("\"{title}\" is due by {day}, and planned for {do_date}."),
            None => format!("\"{title}\" has no deadline now."),
        },
        Change::PersonSet => match person_id {
            Some(id) => {
                let person = OneLine(names.person.as_ref().unwrap_or(id));
                format!("\"{title}\" is about {person} now.")
            }
            None => format!("\"{title}\" is about no Person now."),
        },
        Change::Waits => format!(
            "\"{title}\" waits for someone else{}.",
            since(&action.waiting_since)
        ),
        Change::Resumed => format!("\"{title}\" waits for no one now, for {do_date}."),
        Change::TopicsSet => match topic_ids.len() {
            0 => format!("\"{title}\" links to no Topic now."),
            1 => format!("\"{title}\" links to 1 Topic now."),
            n => format!("\"{title}\" links to {n} Topics now."),
        },
        Change::PutOnToday => format!(
            "\"{title}\" is on the list for {do_date}, {}.",
            action.priority
        ),
    };
    let star = (star_lost_on.as_ref())
        .map(|day| format!(" It is no longer a success Action of {day}."))
        .unwrap_or_default();
    format!("{what}{star}\nId: {}", action.id)
}

fn changed_together_text(view: &ChangedTogetherView) -> String {
    let ChangedTogetherView {
        change,
        actions,
        stayed,
    } = view;
    let mut text = match actions.as_slice() {
        [] => "Nothing in the Backlog moved.\n".to_owned(),
        [first, ..] => {
            let count = counted(actions.len());
            match change {
                Change::Moved => format!("Moved {count} to {}.\n", first.action.do_date),
                Change::Dropped => format!("Dropped {count}.\n"),
                _ => format!("Completed {count}.\n"),
            }
        }
    };
    for ChangedAction {
        action,
        moved_from,
        star_lost_on,
        ..
    } in actions
    {
        let ended = match (&action.completed_on, &action.dropped_on) {
            (Some(day), _) => format!("  [done {day}]"),
            (_, Some(day)) => format!("  [dropped {day}]"),
            (None, None) => String::new(),
        };
        text += &format!("  {}  {}{ended}", action.id, OneLine(&action.title));
        if let Some(day) = moved_from {
            text += &format!("  [from {day}]");
        }
        if let Some(day) = star_lost_on {
            text += &format!("  [no longer a success Action of {day}]");
        }
        text.push('\n');
    }
    if let Some(Stayed { on, actions }) = stayed
        && !actions.is_empty()
    {
        let count = counted(actions.len());
        text += &format!("{count} left, as the Routine has another on {on}:\n");
        for action in actions {
            text += &format!("  {}  {}\n", action.id, OneLine(&action.title));
        }
    }
    text
}

fn counted(actions: usize) -> String {
    format!("{actions} Action{}", if actions == 1 { "" } else { "s" })
}

fn since(day: &Option<String>) -> String {
    day.as_ref()
        .map(|day| format!(" since {day}"))
        .unwrap_or_default()
}

fn on(day: &Option<String>) -> String {
    day.as_ref()
        .map(|day| format!(" on {day}"))
        .unwrap_or_default()
}

/// The id comes first, because the columns up to the title have a fixed width.
struct FocusLine<'a>(&'a FocusItem);

impl fmt::Display for FocusLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let FocusItem {
            action,
            timing,
            starred,
            project,
            routine,
            person,
            ..
        } = self.0;
        write!(
            f,
            "  {}  {} {:<9} {:<5}  {}",
            action.id,
            if *starred { "★" } else { " " },
            action.priority,
            action.time.as_deref().unwrap_or(""),
            OneLine(&action.title)
        )?;
        if *timing == Some(Timing::Backlog) {
            write!(f, "  [from {}]", action.do_date)?;
        }
        if let Some(deadline) = &action.deadline {
            write!(f, "  [due {deadline}]")?;
        }
        if let Some(since) = &action.waiting_since {
            write!(f, "  [since {since}]")?;
        }
        if let Some(project) = project {
            write!(f, "  [Project: {}]", OneLine(&project.title))?;
        }
        match routine {
            // An Action that a Routine brings has the Routine's title.
            Some(routine) if routine.title == action.title => write!(f, "  [Routine]")?,
            Some(routine) => write!(f, "  [Routine: {}]", OneLine(&routine.title))?,
            None => {}
        }
        if let Some(person) = person {
            write!(f, "  [Person: {}]", OneLine(&person.title))?;
        }
        if !action.note.is_empty() {
            write!(f, "  [note]")?;
        }
        Ok(())
    }
}

/// Free text with a space for each character that would break the line,
/// reorder it, or drive the terminal.
pub struct OneLine<'a>(pub &'a str);

impl fmt::Display for OneLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_safe(self.0, false, f)
    }
}

/// Free text that keeps its lines and tabs, and is otherwise as in `OneLine`.
pub struct Paragraphs<'a>(pub &'a str);

impl fmt::Display for Paragraphs<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_safe(self.0, true, f)
    }
}

fn write_safe(text: &str, keep_lines: bool, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for c in text.chars() {
        let is_layout = keep_lines && matches!(c, '\n' | '\t');
        let is_unsafe =
            c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        f.write_char(if is_unsafe && !is_layout { ' ' } else { c })?;
    }
    Ok(())
}
