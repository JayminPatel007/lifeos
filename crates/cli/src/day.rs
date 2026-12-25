use std::collections::HashMap;

use chrono::NaiveDate;
use clap::Subcommand;
use domain::{ActionId, DailyEntry};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::date::{Day, parse_day};
use crate::error::Error;
use crate::id::IdArg;
use crate::long_text::LongText;
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::version;
use crate::view::{Answer, Titled, View, iso_date, titled};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum DayCommand {
    /// Show a day's success Actions and its reflection
    Show {
        /// today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(value_name = "DATE", default_value = "today", value_parser = parse_day)]
        date: Day,
    },
    /// Make an Action one of the day's success Actions, of which it has up to 3
    Star {
        /// The id of an Action that is on that day
        id: IdArg<ActionId>,
        /// The day: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
    /// Take the star from an Action
    Unstar {
        /// The id of the Action
        id: IdArg<ActionId>,
        /// The day: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
    /// Write the day's reflection, over what is there or after it
    Reflect {
        /// The text, in quotes. '' clears the reflection
        #[arg(long, value_name = "TEXT", value_parser = LongText::typed)]
        #[arg(
            allow_hyphen_values = true,
            required_unless_present = "reflection_file"
        )]
        reflection: Option<LongText>,
        /// A file with the text, or - for stdin
        #[arg(long, value_name = "PATH", value_parser = LongText::file)]
        #[arg(allow_hyphen_values = true, conflicts_with = "reflection")]
        reflection_file: Option<LongText>,
        /// Add the text as a paragraph after what is there
        #[arg(long)]
        append: bool,
        /// The day: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
        /// Save only if the entry still has this version, from `lifeos day show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

impl DayCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        // The titles are read before a save. A save that landed must not end
        // in a failure, which would have a paragraph added twice.
        let answer = match self {
            DayCommand::Show { date } => {
                let date = date.date(today);
                let titles = titles_on(server, date).await?;
                DayView::new(false, date, read(server, date).await?, &titles)?
            }
            DayCommand::Star { id, on } => {
                let id = id.whole(server).await?;
                let id = Uuid::from(id).to_string();
                let star = |stars: &mut Vec<String>| {
                    if !stars.contains(&id) {
                        stars.push(id.clone());
                    }
                };
                change_stars(server, on.date(today), today, star).await?
            }
            DayCommand::Unstar { id, on } => {
                let id = id.whole(server).await?;
                let id = Uuid::from(id).to_string();
                let unstar = |stars: &mut Vec<String>| stars.retain(|star| *star != id);
                change_stars(server, on.date(today), today, unstar).await?
            }
            DayCommand::Reflect {
                reflection,
                reflection_file,
                append,
                on,
                if_version,
            } => {
                let text = reflection
                    .or(reflection_file)
                    .expect("clap requires one of the two")
                    .read()?;
                let date = on.date(today);
                let titles = titles_on(server, date).await?;
                let mut entry = read(server, date).await?;
                version::check(entry.version, if_version)?;
                entry.reflection = LongText::over(text, &entry.reflection, append);
                DayView::new(true, date, save(server, entry).await?, &titles)?
            }
        };
        Ok(answer.into())
    }
}

/// Each Action of the day, a success Action or not, by its id.
async fn titles_on(server: &Server, date: NaiveDate) -> Result<HashMap<String, String>, Error> {
    let of_the_day = server.list_actions(date, date).await?;
    Ok((of_the_day.actions.into_iter())
        .map(|action| (action.id, action.title))
        .collect())
}

async fn change_stars(
    server: &Server,
    date: NaiveDate,
    today: NaiveDate,
    change: impl Fn(&mut Vec<String>),
) -> Result<DayView, Error> {
    let titles = titles_on(server, date).await?;
    let entry = version::retry_when_stale(async || {
        let mut entry = read(server, date).await?;
        let before = entry.success_ids.clone();
        change(&mut entry.success_ids);
        let is_over = entry.success_ids.len() > DailyEntry::MAX_SUCCESS;
        match save(server, entry).await {
            Err(e) if is_over && e.is_invalid() => Err(stars_taken(date, today, &before, &titles)?),
            saved => saved,
        }
    })
    .await?;
    DayView::new(true, date, entry, &titles)
}

/// The refusal of one star too many, with the ones that hold the day's.
fn stars_taken(
    date: NaiveDate,
    today: NaiveDate,
    stars: &[String],
    titles: &HashMap<String, String>,
) -> Result<Error, Error> {
    let on = match date == today {
        true => String::new(),
        false => format!(" --on {date}"),
    };
    Ok(Error::StarsTaken {
        date,
        stars: (stars.iter())
            .map(|id| titled(id, titles))
            .collect::<Result<_, _>>()?,
        unstar: format!("lifeos day unstar <id>{on}"),
    })
}

async fn read(server: &Server, date: NaiveDate) -> Result<pb::DailyEntry, Error> {
    let request = pb::GetDailyEntryRequest {
        date: date.to_string(),
    };
    let reply = server
        .call(server.cycles().get_daily_entry(request))
        .await?;
    reply.daily_entry.ok_or_else(no_entry)
}

/// Saves `entry` over the version it was read at.
async fn save(server: &Server, entry: pb::DailyEntry) -> Result<pb::DailyEntry, Error> {
    let request = pb::SaveDailyEntryRequest {
        date: entry.date,
        success_ids: entry.success_ids,
        reflection: entry.reflection,
        expected_version: entry.version,
    };
    let reply = server
        .call(server.cycles().save_daily_entry(request))
        .await?;
    reply.daily_entry.ok_or_else(no_entry)
}

fn no_entry() -> Error {
    Error::unreadable("an answer without its daily entry")
}

#[derive(Debug, Serialize)]
struct DayView {
    #[serde(skip)]
    saved: bool,
    day: DayEntry,
}

#[derive(Debug, Serialize)]
struct DayEntry {
    #[serde(serialize_with = "iso_date")]
    date: NaiveDate,
    /// In the order they were starred.
    success: Vec<Titled>,
    reflection: String,
    version: i64,
}

impl DayView {
    fn new(
        saved: bool,
        date: NaiveDate,
        entry: pb::DailyEntry,
        titles: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        Ok(DayView {
            saved,
            day: DayEntry {
                date,
                success: (entry.success_ids.iter())
                    .map(|id| titled(id, titles))
                    .collect::<Result<_, _>>()?,
                reflection: entry.reflection,
                version: entry.version,
            },
        })
    }
}

impl View for DayView {
    fn text(&self) -> String {
        let DayEntry {
            date,
            success,
            reflection,
            ..
        } = &self.day;
        let saved = if self.saved { "Saved " } else { "" };
        let mut text = format!("{saved}{}\n", date.format("%A, %-d %B %Y"));
        if success.is_empty() {
            text += "\nNo success Actions.\n";
        } else {
            text += &format!("\nSuccess Actions ({})\n", success.len());
            for action in success {
                text += &format!("  {}  ★ {}\n", action.id, OneLine(&action.title));
            }
        }
        if reflection.is_empty() {
            text += "\nNo reflection.\n";
        } else {
            text += &format!("\nReflection\n{}\n", Paragraphs(reflection));
        }
        text
    }
}
