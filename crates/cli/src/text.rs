//! The answers and errors as text for a person. Each Action is one line.

use std::fmt;

use crate::error::Error;
use crate::view::{
    Change, ChangedView, FocusItem, ProjectsView, StatusView, Timing, TodayView, View,
};

pub fn view(view: &View) -> String {
    match view {
        View::Status(status) => status_text(status),
        View::Today(today) => today_text(today),
        View::Projects(projects) => projects_text(projects),
        View::Changed(changed) => changed_text(changed),
    }
}

pub fn error(e: &Error) -> String {
    match e {
        Error::Usage {
            message,
            help: Some(help),
        } => format!("error: {message}\n\n{}", help.trim_end()),
        _ => format!("error: {e}"),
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
        ("Done today", today.completed_today.iter().collect()),
    ] {
        if !items.is_empty() {
            text += &format!("\n{heading} ({})\n", items.len());
            for item in items {
                text += &format!("{}\n", FocusLine(item));
            }
        }
    }
    if today.open.iter().any(|item| item.starred == Some(true)) {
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

fn changed_text(ChangedView { change, action }: &ChangedView) -> String {
    let action = &action.action;
    let title = OneLine(&action.title);
    let do_date = &action.do_date;
    let what = match change {
        Change::Added => format!("Added \"{title}\" for {do_date}, {}.", action.priority),
        Change::Completed => format!("Completed \"{title}\"{}.", on(&action.completed_on)),
        Change::Reopened => format!("Reopened \"{title}\", for {do_date}."),
        Change::Moved => format!("Moved \"{title}\" to {do_date}."),
        Change::Dropped => format!("Dropped \"{title}\"{}.", on(&action.dropped_on)),
    };
    format!("{what}\nId: {}", action.id)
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
        } = self.0;
        write!(
            f,
            "  {}  {} {:<9} {:<5}  {}",
            action.id,
            if *starred == Some(true) { "★" } else { " " },
            action.priority,
            action.time.as_deref().unwrap_or(""),
            OneLine(&action.title)
        )?;
        if *timing == Some(Timing::Backlog) {
            write!(f, "  [from {}]", action.do_date)?;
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
        Ok(())
    }
}

/// Free text with a space for each character that would break the line,
/// reorder it, or drive the terminal.
struct OneLine<'a>(&'a str);

impl fmt::Display for OneLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.0.chars() {
            let is_unsafe =
                c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            fmt::Write::write_char(f, if is_unsafe { ' ' } else { c })?;
        }
        Ok(())
    }
}
