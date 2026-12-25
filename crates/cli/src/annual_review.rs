use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use clap::{Args, Subcommand};
use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::duo_cycle::{PriorityView, goal_titles, priorities};
use crate::error::Error;
use crate::long_text::LongText;
use crate::rollup::{TrackerRollup, tracker_names};
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::version;
use crate::view::{Answer, View};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum AnnualReviewCommand {
    /// Show a year's review, and what happened in it
    Show {
        /// The year, such as 2027. This year when it is left out
        year: Option<i32>,
    },
    /// Write the highlights, the lessons, or next year's focus
    Edit {
        /// The year, such as 2027. This year when it is left out
        year: Option<i32>,
        #[command(flatten)]
        texts: Box<Texts>,
        /// Add each text that you give as a paragraph after what its field has
        #[arg(long)]
        append: bool,
        /// Save only if the review still has this version, from `lifeos annual-review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Complete the review. It is read-only until you reopen it
    Complete {
        /// The year, such as 2027. This year when it is left out
        year: Option<i32>,
        /// Complete only if the review still has this version, from `lifeos annual-review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Open a complete review again, to change it
    Reopen {
        /// The year, such as 2027. This year when it is left out
        year: Option<i32>,
        /// Reopen only if the review still has this version, from `lifeos annual-review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true)]
pub struct Texts {
    /// The year's highlights, in quotes. '' clears them
    #[arg(long, value_name = "TEXT", value_parser = LongText::typed, allow_hyphen_values = true)]
    highlights: Option<LongText>,
    /// A file with the highlights, or - for stdin. Only one text can be from stdin
    #[arg(long, value_name = "PATH", value_parser = LongText::file)]
    #[arg(allow_hyphen_values = true, conflicts_with = "highlights")]
    highlights_file: Option<LongText>,
    /// The year's lessons, in quotes. '' clears them
    #[arg(long, value_name = "TEXT", value_parser = LongText::typed, allow_hyphen_values = true)]
    lessons: Option<LongText>,
    /// A file with the lessons, or - for stdin
    #[arg(long, value_name = "PATH", value_parser = LongText::file)]
    #[arg(allow_hyphen_values = true, conflicts_with = "lessons")]
    lessons_file: Option<LongText>,
    /// Next year's focus, in quotes. '' clears it
    #[arg(long, value_name = "TEXT", value_parser = LongText::typed, allow_hyphen_values = true)]
    next_focus: Option<LongText>,
    /// A file with next year's focus, or - for stdin
    #[arg(long, value_name = "PATH", value_parser = LongText::file)]
    #[arg(allow_hyphen_values = true, conflicts_with = "next_focus")]
    next_focus_file: Option<LongText>,
}

/// The texts of the fields to change, each already read.
struct NewTexts {
    highlights: Option<String>,
    lessons: Option<String>,
    next_focus: Option<String>,
}

impl Texts {
    fn read(self) -> Result<NewTexts, Error> {
        let highlights = self.highlights.or(self.highlights_file);
        let lessons = self.lessons.or(self.lessons_file);
        let next_focus = self.next_focus.or(self.next_focus_file);
        let from_stdin = [&highlights, &lessons, &next_focus]
            .into_iter()
            .filter(|text| **text == Some(LongText::Stdin))
            .count();
        if from_stdin > 1 {
            return Err(Error::usage(
                "only one text can be from stdin. Give a file or the text itself for the others",
            ));
        }
        let read = |text: Option<LongText>| text.map(LongText::read).transpose();
        Ok(NewTexts {
            highlights: read(highlights)?,
            lessons: read(lessons)?,
            next_focus: read(next_focus)?,
        })
    }
}

impl NewTexts {
    fn apply(self, review: &mut pb::AnnualReview, append: bool) {
        for (new, stored) in [
            (self.highlights, &mut review.highlights),
            (self.lessons, &mut review.lessons),
            (self.next_focus, &mut review.next_focus),
        ] {
            if let Some(new) = new {
                *stored = LongText::over(new, stored, append);
            }
        }
    }
}

impl AnnualReviewCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let this_year = today.year();
        let review = match self {
            AnnualReviewCommand::Show { year } => {
                let (review, rollup) = read(server, year.unwrap_or(this_year)).await?;
                let rollup =
                    rollup.ok_or_else(|| Error::unreadable("a year without its roll-up"))?;
                let (goals, trackers) =
                    tokio::try_join!(goal_titles(server), tracker_names(server))?;
                return Ok(AnnualReviewView {
                    saved: false,
                    annual_review: review.into(),
                    rollup: Some(RollupView::new(rollup, &goals, &trackers)?),
                }
                .into());
            }
            AnnualReviewCommand::Edit {
                year,
                texts,
                append,
                if_version,
            } => {
                let texts = texts.read()?;
                let (mut review, _) = read(server, year.unwrap_or(this_year)).await?;
                version::check(review.version, if_version)?;
                texts.apply(&mut review, append);
                save(server, review).await?
            }
            AnnualReviewCommand::Complete { year, if_version } => {
                set_completed(server, year.unwrap_or(this_year), true, if_version).await?
            }
            AnnualReviewCommand::Reopen { year, if_version } => {
                set_completed(server, year.unwrap_or(this_year), false, if_version).await?
            }
        };
        Ok(AnnualReviewView {
            saved: true,
            annual_review: review.into(),
            rollup: None,
        }
        .into())
    }
}

/// Never retries, because it commits to the review as it was read.
async fn set_completed(
    server: &Server,
    year: i32,
    completed: bool,
    if_version: Option<i64>,
) -> Result<pb::AnnualReview, Error> {
    let (mut review, _) = read(server, year).await?;
    version::check(review.version, if_version)?;
    review.completed = completed;
    save(server, review).await
}

async fn read(
    server: &Server,
    year: i32,
) -> Result<(pb::AnnualReview, Option<pb::YearRollup>), Error> {
    let request = pb::GetAnnualReviewRequest { year };
    let reply = server
        .call(server.cycles().get_annual_review(request))
        .await?;
    Ok((reply.annual_review.ok_or_else(no_review)?, reply.rollup))
}

/// Saves `review` over the version it was read at. It sends `completed` as it
/// is there, because a save with `false` reopens a complete review.
async fn save(server: &Server, review: pb::AnnualReview) -> Result<pb::AnnualReview, Error> {
    let request = pb::SaveAnnualReviewRequest {
        year: review.year,
        highlights: review.highlights,
        lessons: review.lessons,
        next_focus: review.next_focus,
        completed: review.completed,
        expected_version: review.version,
    };
    let reply = server
        .call(server.cycles().save_annual_review(request))
        .await?;
    reply.annual_review.ok_or_else(no_review)
}

fn no_review() -> Error {
    Error::unreadable("an answer without its annual review")
}

#[derive(Debug, Serialize)]
struct AnnualReviewView {
    #[serde(skip)]
    saved: bool,
    annual_review: ReviewView,
    /// Only `show` has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    rollup: Option<RollupView>,
}

#[derive(Debug, Serialize)]
struct ReviewView {
    year: i32,
    highlights: String,
    lessons: String,
    next_focus: String,
    completed: bool,
    version: i64,
}

impl From<pb::AnnualReview> for ReviewView {
    fn from(review: pb::AnnualReview) -> Self {
        ReviewView {
            year: review.year,
            highlights: review.highlights,
            lessons: review.lessons,
            next_focus: review.next_focus,
            completed: review.completed,
            version: review.version,
        }
    }
}

#[derive(Debug, Serialize)]
struct RollupView {
    actions_completed: u32,
    goals_completed: Vec<GoalView>,
    goals_dropped: Vec<DroppedGoalView>,
    duo_cycles: Vec<CycleView>,
    weekly_reviews_completed: u32,
    /// From the first week with anything in it.
    weeks: u32,
    /// The Monday they count from, when it is not the year's first.
    weeks_since: Option<String>,
    notables: Vec<NotableCount>,
    trackers: Vec<TrackerYear>,
}

#[derive(Debug, Serialize)]
struct GoalView {
    id: String,
    title: String,
    target: String,
}

#[derive(Debug, Serialize)]
struct DroppedGoalView {
    #[serde(flatten)]
    goal: GoalView,
    /// Not there for one that was dropped before LifeOS kept the day.
    dropped_on: Option<String>,
}

#[derive(Debug, Serialize)]
struct CycleView {
    id: String,
    start: String,
    priorities: Vec<PriorityView>,
    /// How many of them.
    achieved: u32,
    /// `None` for one that was never reviewed.
    review: Option<CycleReviewView>,
}

#[derive(Debug, Serialize)]
struct CycleReviewView {
    notes: String,
    completed: bool,
}

#[derive(Debug, Serialize)]
struct NotableCount {
    kind: &'static str,
    count: u32,
}

#[derive(Debug, Serialize)]
struct TrackerYear {
    #[serde(flatten)]
    year: TrackerRollup,
    /// Each month's average, January to December, as exact text.
    months: Vec<Option<String>>,
    /// How many days with a value each of them is from.
    month_days: Vec<u32>,
}

impl RollupView {
    fn new(
        rollup: pb::YearRollup,
        goals: &HashMap<String, String>,
        trackers: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        Ok(RollupView {
            actions_completed: rollup.actions_completed,
            goals_completed: (rollup.goals_completed.into_iter())
                .map(|goal| GoalView {
                    id: goal.id,
                    title: goal.title,
                    target: goal.target,
                })
                .collect(),
            goals_dropped: (rollup.goals_dropped.into_iter())
                .map(|goal| DroppedGoalView {
                    goal: GoalView {
                        id: goal.id,
                        title: goal.title,
                        target: goal.target,
                    },
                    dropped_on: goal.dropped_on,
                })
                .collect(),
            duo_cycles: (rollup.duo_cycles.into_iter())
                .map(|of_year| {
                    let cycle = (of_year.duo_cycle)
                        .ok_or_else(|| Error::unreadable("a year with an empty DuoCycle"))?;
                    Ok(CycleView {
                        id: cycle.id,
                        start: cycle.start,
                        priorities: priorities(cycle.priorities, goals)?,
                        achieved: of_year.achieved,
                        review: of_year.review.map(|review| CycleReviewView {
                            notes: review.notes,
                            completed: review.completed,
                        }),
                    })
                })
                .collect::<Result<_, _>>()?,
            weekly_reviews_completed: rollup.weekly_reviews_completed,
            weeks: rollup.weeks,
            weeks_since: rollup.weeks_since,
            notables: (rollup.notables_by_kind.iter())
                .map(|notables| {
                    Ok(NotableCount {
                        kind: kind_name(notables.kind())?,
                        count: notables.count,
                    })
                })
                .collect::<Result<_, _>>()?,
            trackers: (rollup.trackers.into_iter())
                .map(|tracker| {
                    let summary = (tracker.summary)
                        .ok_or_else(|| Error::unreadable("a Tracker without its summary"))?;
                    Ok(TrackerYear {
                        year: TrackerRollup::new(summary, trackers)?,
                        month_days: (tracker.months.iter())
                            .map(|month| month.days_recorded)
                            .collect(),
                        months: (tracker.months.into_iter())
                            .map(|month| month.average)
                            .collect(),
                    })
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

fn kind_name(kind: pb::NotableKind) -> Result<&'static str, Error> {
    Ok(match kind {
        pb::NotableKind::Action => "action",
        pb::NotableKind::Goal => "goal",
        pb::NotableKind::Project => "project",
        pb::NotableKind::NeuroBit => "neurobit",
        pb::NotableKind::Person => "person",
        pb::NotableKind::Unspecified => {
            return Err(Error::unreadable("Notables of an unknown kind"));
        }
    })
}

impl View for AnnualReviewView {
    fn text(&self) -> String {
        let review = &self.annual_review;
        let mut text = format!(
            "{}Annual review of {}, {}\n",
            if self.saved { "Saved " } else { "" },
            review.year,
            if review.completed { "complete" } else { "open" },
        );
        for (heading, field) in [
            ("Highlights", &review.highlights),
            ("Lessons", &review.lessons),
            ("Next year's focus", &review.next_focus),
        ] {
            let field = if field.is_empty() { "Empty." } else { field };
            text += &format!("\n{heading}\n{}\n", Paragraphs(field));
        }
        if let Some(rollup) = &self.rollup {
            text += &rollup.text();
        }
        text
    }
}

impl RollupView {
    fn text(&self) -> String {
        let mut text = format!(
            "\nActions completed: {}\nWeekly reviews completed: {}",
            self.actions_completed, self.weekly_reviews_completed
        );
        // There was nothing to review in a year before the first use.
        if self.weeks > 0 {
            text += &format!(" of {}", self.weeks);
        }
        if let Some(monday) = &self.weeks_since {
            text += &format!(", since {monday}");
        }
        text += "\n";
        if !self.goals_completed.is_empty() {
            text += "\nCompleted Goals\n";
            for goal in &self.goals_completed {
                text += &format!("  {}  {}  {}\n", goal.id, goal.target, OneLine(&goal.title));
            }
        }
        if !self.goals_dropped.is_empty() {
            text += "\nDropped Goals\n";
            for DroppedGoalView { goal, dropped_on } in &self.goals_dropped {
                let day = dropped_on.as_ref().unwrap_or(&goal.target);
                text += &format!("  {}  {day}  {}\n", goal.id, OneLine(&goal.title));
            }
        }
        for cycle in &self.duo_cycles {
            text += &format!(
                "\nDuoCycle from {}, {} of {} achieved\n",
                cycle.start,
                cycle.achieved,
                cycle.priorities.len()
            );
            for priority in &cycle.priorities {
                text += &format!("  {priority}\n");
            }
            if let Some(review) = cycle.review.as_ref().filter(|r| !r.notes.is_empty()) {
                text += &format!("{}\n", Paragraphs(&review.notes));
            }
        }
        if self.notables.iter().any(|notables| notables.count > 0) {
            text += "\nNotables\n";
            for NotableCount { kind, count } in &self.notables {
                text += &format!("  {kind}: {count}\n");
            }
        }
        if !self.trackers.is_empty() {
            text += "\nTrackers\n";
            for tracker in &self.trackers {
                text += &format!("  {}\n", tracker.year);
            }
        }
        text
    }
}
