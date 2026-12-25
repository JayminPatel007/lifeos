use std::collections::{BTreeSet, HashMap};

use chrono::NaiveDate;
use clap::{Subcommand, ValueEnum};
use domain::{WeekStart, WeeklyReview};
use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::date::{Day, parse_date, parse_day};
use crate::error::Error;
use crate::long_text::LongText;
use crate::rollup::{TrackerRollup, tracker_names, value_text};
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::version;
use crate::view::{Answer, Titled, View, iso_date, titled};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum WeeklyReviewCommand {
    /// Show a week's review, and what happened on its days
    Show {
        /// Any day of the week: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        week: Day,
    },
    /// Check off a step of the review
    Check {
        #[arg(value_enum)]
        step: Step,
        /// Any day of the week: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        week: Day,
    },
    /// Take the check from a step of the review
    Uncheck {
        #[arg(value_enum)]
        step: Step,
        /// Any day of the week: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        week: Day,
    },
    /// Write the review's notes, over what is there or after it
    Edit {
        /// The text, in quotes. '' clears the notes
        #[arg(long, value_name = "TEXT", value_parser = LongText::typed)]
        #[arg(allow_hyphen_values = true, required_unless_present = "notes_file")]
        notes: Option<LongText>,
        /// A file with the text, or - for stdin
        #[arg(long, value_name = "PATH", value_parser = LongText::file)]
        #[arg(allow_hyphen_values = true, conflicts_with = "notes")]
        notes_file: Option<LongText>,
        /// Add the text as a paragraph after what is there
        #[arg(long)]
        append: bool,
        /// Any day of the week: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        week: Day,
        /// Save only if the review still has this version, from `lifeos weekly-review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Complete the review. It is read-only until you reopen it
    Complete {
        /// Any day of the week: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        week: Day,
        /// Complete only if the review still has this version, from `lifeos weekly-review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Open a complete review again, to change it
    Reopen {
        /// Any day of the week: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        week: Day,
        /// Reopen only if the review still has this version, from `lifeos weekly-review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

/// A step of the review, in the order of the checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Reflect on your Pillars
    Pillars,
    /// Check Life Aspirations with no active Goal
    AspirationsWithoutGoal,
    /// Check Projects with no next Action
    StalledProjects,
    /// Review this DuoCycle's priorities
    DuoCyclePriorities,
    /// Plan next week
    PlanNextWeek,
}

impl Step {
    fn to_proto(self) -> i32 {
        match self {
            Step::Pillars => pb::ReviewStep::Pillars,
            Step::AspirationsWithoutGoal => pb::ReviewStep::AspirationsWithoutGoal,
            Step::StalledProjects => pb::ReviewStep::StalledProjects,
            Step::DuoCyclePriorities => pb::ReviewStep::DuoCyclePriorities,
            Step::PlanNextWeek => pb::ReviewStep::PlanNextWeek,
        }
        .into()
    }
}

impl WeeklyReviewCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let monday = |week: Day| WeekStart::of(week.date(today)).monday();
        let review = match self {
            WeeklyReviewCommand::Show { week } => {
                let (review, rollup) = read(server, monday(week)).await?;
                let rollup = rollup.ok_or_else(|| Error::unreadable("a week without its days"))?;
                let names = tracker_names(server).await?;
                let asks_for_fixes = WeeklyReview::restore(
                    WeekStart::of(week.date(today)),
                    BTreeSet::new(),
                    &review.notes,
                    review.completed,
                    review.version,
                )
                .asks_for_fixes(today);
                return Ok(WeeklyReviewView {
                    saved: false,
                    weekly_review: ReviewView::new(review)?,
                    rollup: Some(RollupView::new(rollup, asks_for_fixes, &names)?),
                }
                .into());
            }
            WeeklyReviewCommand::Check { step, week } => {
                let step = step.to_proto();
                let check = |steps: &mut Vec<i32>| {
                    if !steps.contains(&step) {
                        steps.push(step);
                    }
                };
                change_steps(server, monday(week), check).await?
            }
            WeeklyReviewCommand::Uncheck { step, week } => {
                let step = step.to_proto();
                let uncheck = |steps: &mut Vec<i32>| steps.retain(|done| *done != step);
                change_steps(server, monday(week), uncheck).await?
            }
            WeeklyReviewCommand::Edit {
                notes,
                notes_file,
                append,
                week,
                if_version,
            } => {
                let text = notes
                    .or(notes_file)
                    .expect("clap requires one of the two")
                    .read()?;
                let (mut review, _) = read(server, monday(week)).await?;
                version::check(review.version, if_version)?;
                review.notes = LongText::over(text, &review.notes, append);
                save(server, review).await?
            }
            WeeklyReviewCommand::Complete { week, if_version } => {
                set_completed(server, monday(week), true, if_version).await?
            }
            WeeklyReviewCommand::Reopen { week, if_version } => {
                set_completed(server, monday(week), false, if_version).await?
            }
        };
        Ok(WeeklyReviewView {
            saved: true,
            weekly_review: ReviewView::new(review)?,
            rollup: None,
        }
        .into())
    }
}

async fn change_steps(
    server: &Server,
    monday: NaiveDate,
    change: impl Fn(&mut Vec<i32>),
) -> Result<pb::WeeklyReview, Error> {
    version::retry_when_stale(async || {
        let (mut review, _) = read(server, monday).await?;
        change(&mut review.done_steps);
        save(server, review).await
    })
    .await
}

/// Never retries, because it commits to the review as it was read.
async fn set_completed(
    server: &Server,
    monday: NaiveDate,
    completed: bool,
    if_version: Option<i64>,
) -> Result<pb::WeeklyReview, Error> {
    let (mut review, _) = read(server, monday).await?;
    version::check(review.version, if_version)?;
    review.completed = completed;
    save(server, review).await
}

async fn read(
    server: &Server,
    monday: NaiveDate,
) -> Result<(pb::WeeklyReview, Option<pb::WeekRollup>), Error> {
    let request = pb::GetWeeklyReviewRequest {
        week: monday.to_string(),
    };
    let reply = server
        .call(server.cycles().get_weekly_review(request))
        .await?;
    Ok((reply.weekly_review.ok_or_else(no_review)?, reply.rollup))
}

/// Saves `review` over the version it was read at. It sends `completed` as it
/// is there, because a save with `false` reopens a complete review.
async fn save(server: &Server, review: pb::WeeklyReview) -> Result<pb::WeeklyReview, Error> {
    let request = pb::SaveWeeklyReviewRequest {
        week: review.week,
        done_steps: review.done_steps,
        notes: review.notes,
        completed: review.completed,
        expected_version: review.version,
    };
    let reply = server
        .call(server.cycles().save_weekly_review(request))
        .await?;
    reply.weekly_review.ok_or_else(no_review)
}

fn no_review() -> Error {
    Error::unreadable("an answer without its weekly review")
}

#[derive(Debug, Serialize)]
struct WeeklyReviewView {
    #[serde(skip)]
    saved: bool,
    weekly_review: ReviewView,
    /// Only `show` has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    rollup: Option<RollupView>,
}

#[derive(Debug, Serialize)]
struct ReviewView {
    /// Its Monday.
    #[serde(serialize_with = "iso_date")]
    week: NaiveDate,
    /// Every step, in the order of the checklist.
    steps: Vec<StepView>,
    notes: String,
    completed: bool,
    version: i64,
}

#[derive(Debug, Serialize)]
struct StepView {
    step: Step,
    done: bool,
}

#[derive(Debug, Serialize)]
struct RollupView {
    /// Monday to Sunday.
    days: Vec<DayView>,
    /// Whether the two counts, which are of now, belong to this review.
    asks_for_fixes: bool,
    aspirations_without_goal: u32,
    /// Those that `aspirations_without_goal` counts.
    unserved_aspirations: Vec<Titled>,
    stalled_projects: u32,
    /// Those that `stalled_projects` counts.
    projects_without_action: Vec<Titled>,
    duo_cycle: Option<CycleWeek>,
    trackers: Vec<TrackerRollup>,
}

#[derive(Debug, Serialize)]
struct DayView {
    #[serde(serialize_with = "iso_date")]
    date: NaiveDate,
    actions_completed: u32,
    success: Vec<SuccessView>,
    reflection: String,
    values: Vec<ValueView>,
}

#[derive(Debug, Serialize)]
struct SuccessView {
    id: String,
    title: String,
    done: bool,
}

#[derive(Debug, Serialize)]
struct ValueView {
    tracker: Titled,
    value: String,
}

#[derive(Debug, Serialize)]
struct CycleWeek {
    id: String,
    /// 1 to 8.
    week: u32,
}

impl ReviewView {
    fn new(review: pb::WeeklyReview) -> Result<Self, Error> {
        Ok(ReviewView {
            week: date_of(&review.week)?,
            steps: (Step::value_variants().iter())
                .map(|step| StepView {
                    step: *step,
                    done: review.done_steps.contains(&step.to_proto()),
                })
                .collect(),
            notes: review.notes,
            completed: review.completed,
            version: review.version,
        })
    }
}

impl RollupView {
    fn new(
        rollup: pb::WeekRollup,
        asks_for_fixes: bool,
        names: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        Ok(RollupView {
            asks_for_fixes,
            days: (rollup.days.into_iter())
                .map(|day| DayView::new(day, names))
                .collect::<Result<_, _>>()?,
            aspirations_without_goal: rollup.aspirations_without_goal,
            unserved_aspirations: named(rollup.unserved_aspirations),
            stalled_projects: rollup.stalled_projects,
            projects_without_action: named(rollup.projects_without_action),
            duo_cycle: rollup.duo_cycle_id.map(|id| CycleWeek {
                id,
                week: rollup.duo_cycle_week,
            }),
            trackers: (rollup.trackers.into_iter())
                .map(|summary| TrackerRollup::new(summary, names))
                .collect::<Result<_, _>>()?,
        })
    }
}

fn named(items: Vec<pb::RollupItem>) -> Vec<Titled> {
    (items.into_iter())
        .map(|pb::RollupItem { id, title }| Titled { id, title })
        .collect()
}

impl DayView {
    fn new(day: pb::DayRollup, names: &HashMap<String, String>) -> Result<Self, Error> {
        Ok(DayView {
            date: date_of(&day.date)?,
            actions_completed: day.completed,
            success: (day.success.into_iter())
                .map(|action| SuccessView {
                    id: action.id,
                    title: action.title,
                    done: action.done,
                })
                .collect(),
            reflection: day.reflection,
            values: (day.values.into_iter())
                .map(|entry| {
                    Ok(ValueView {
                        tracker: titled(&entry.tracker_id, names)?,
                        value: value_text(entry.value)?,
                    })
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

fn date_of(raw: &str) -> Result<NaiveDate, Error> {
    parse_date(raw).map_err(|_| Error::unreadable("a weekly review with a date it cannot have"))
}

impl View for WeeklyReviewView {
    fn text(&self) -> String {
        let ReviewView {
            week,
            steps,
            notes,
            completed,
            ..
        } = &self.weekly_review;
        let mut text = format!(
            "{}Weekly review of {}, {}\n\nSteps\n",
            if self.saved { "Saved " } else { "" },
            week.format("%A, %-d %B %Y"),
            if *completed { "complete" } else { "open" },
        );
        for StepView { step, done } in steps {
            let value = step.to_possible_value().expect("no step is hidden");
            text += &format!(
                "  [{}] {:<24}  {}\n",
                if *done { "x" } else { " " },
                value.get_name(),
                value.get_help().expect("each step has its words"),
            );
        }
        if notes.is_empty() {
            text += "\nNo notes.\n";
        } else {
            text += &format!("\nNotes\n{}\n", Paragraphs(notes));
        }
        if let Some(rollup) = &self.rollup {
            text += &rollup.text();
        }
        text
    }
}

impl RollupView {
    fn text(&self) -> String {
        let mut text = "\n".to_owned();
        let missing = [
            (
                "Life Aspirations with no active Goal",
                self.aspirations_without_goal,
                &self.unserved_aspirations,
            ),
            (
                "Projects with no next Action",
                self.stalled_projects,
                &self.projects_without_action,
            ),
        ];
        for (heading, count, items) in missing.into_iter().filter(|_| self.asks_for_fixes) {
            text += &format!("{heading}: {count}\n");
            for Titled { id, title } in items {
                text += &format!("  {id}  {}\n", OneLine(title));
            }
        }
        if let Some(CycleWeek { week, .. }) = &self.duo_cycle {
            text += &format!("Week of the DuoCycle: {week}\n");
        }
        if !self.trackers.is_empty() {
            text += "\nTrackers\n";
            for tracker in &self.trackers {
                text += &format!("  {tracker}\n");
            }
        }
        for day in &self.days {
            text += &format!(
                "\n{}\n  Actions completed: {}\n",
                day.date.format("%A, %-d %B"),
                day.actions_completed
            );
            for action in &day.success {
                let done = if action.done { "  [done]" } else { "" };
                text += &format!("  ★ {}{done}\n", OneLine(&action.title));
            }
            for value in &day.values {
                text += &format!("  {}: {}\n", OneLine(&value.tracker.title), value.value);
            }
            if !day.reflection.is_empty() {
                text += &format!("{}\n", Paragraphs(&day.reflection));
            }
        }
        text
    }
}
