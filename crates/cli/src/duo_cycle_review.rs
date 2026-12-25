use chrono::{Days, NaiveDate};
use clap::Subcommand;
use domain::DuoCycle;
use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::date::{Day, parse_date, parse_day};
use crate::error::{Error, Refusal};
use crate::long_text::LongText;
use crate::server::Server;
use crate::text::Paragraphs;
use crate::version;
use crate::view::{Answer, View, iso_date};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum DuoCycleReviewCommand {
    /// Show the review of a DuoCycle that is over
    Show {
        /// A day of the DuoCycle, such as yesterday or 2027-02-28. The last one that is over when left out
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        on: Option<Day>,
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
        /// A day of the DuoCycle, such as yesterday or 2027-02-28. The last one that is over when left out
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        on: Option<Day>,
        /// Save only if the review still has this version, from `lifeos duo-cycle review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Complete the review. It is read-only until you reopen it
    Complete {
        /// A day of the DuoCycle, such as yesterday or 2027-02-28. The last one that is over when left out
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        on: Option<Day>,
        /// Complete only if the review still has this version, from `lifeos duo-cycle review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Open a complete review again, to change it
    Reopen {
        /// A day of the DuoCycle, such as yesterday or 2027-02-28. The last one that is over when left out
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        on: Option<Day>,
        /// Reopen only if the review still has this version, from `lifeos duo-cycle review show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

impl DuoCycleReviewCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let read = async |on: Option<Day>| read(server, today, on.map(|on| on.date(today))).await;
        let (over, saved) = match self {
            DuoCycleReviewCommand::Show { on } => (read(on).await?, false),
            DuoCycleReviewCommand::Edit {
                notes,
                notes_file,
                append,
                on,
                if_version,
            } => {
                let text = notes
                    .or(notes_file)
                    .expect("clap requires one of the two")
                    .read()?;
                let mut over = read(on).await?;
                version::check(over.review.version, if_version)?;
                over.review.notes = LongText::over(text, &over.review.notes, append);
                (over.save(server, today).await?, true)
            }
            DuoCycleReviewCommand::Complete { on, if_version } => {
                let over = read(on).await?;
                (over.set(true, if_version, server, today).await?, true)
            }
            DuoCycleReviewCommand::Reopen { on, if_version } => {
                let over = read(on).await?;
                (over.set(false, if_version, server, today).await?, true)
            }
        };
        Ok(DuoCycleReviewView {
            saved,
            duo_cycle_review: over.view(),
        }
        .into())
    }
}

/// A DuoCycle that is over, and its review.
struct Over {
    start: NaiveDate,
    end: NaiveDate,
    review: pb::DuoCycleReview,
}

/// The DuoCycle that is over and holds `on`, or the last one there is.
async fn read(server: &Server, today: NaiveDate, on: Option<NaiveDate>) -> Result<Over, Error> {
    let request = pb::ListDuoCyclesRequest {};
    let listed = server
        .call(server.cycles().list_duo_cycles(request))
        .await?;
    // By start, so the last one comes first.
    for cycle in listed.duo_cycles.into_iter().rev() {
        let start = parse_date(&cycle.start)
            .map_err(|_| Error::unreadable("a DuoCycle with no start date"))?;
        let end = start + Days::new(7 * DuoCycle::WEEKS as u64 - 1);
        if end < today && on.is_none_or(|on| (start..=end).contains(&on)) {
            let mut reviews = listed.reviews.into_iter();
            let review = reviews.find(|review| review.duo_cycle_id == cycle.id);
            return Ok(Over {
                start,
                end,
                review: review.unwrap_or(pb::DuoCycleReview {
                    duo_cycle_id: cycle.id,
                    ..Default::default()
                }),
            });
        }
    }
    Err(Error::Refused {
        refusal: Refusal::NotFound,
        message: match on {
            Some(on) => format!(
                "no DuoCycle that is over holds {on}. `lifeos duo-cycle list` has the days of each"
            ),
            None => "no DuoCycle is over yet. It can be reviewed once it is".to_owned(),
        },
    })
}

impl Over {
    /// Never retries, because it commits to the review as it was read.
    async fn set(
        mut self,
        completed: bool,
        if_version: Option<i64>,
        server: &Server,
        today: NaiveDate,
    ) -> Result<Self, Error> {
        version::check(self.review.version, if_version)?;
        self.review.completed = completed;
        self.save(server, today).await
    }

    /// Saves over the version it was read at. It sends `completed` as it is
    /// there, because a save with `false` reopens a complete review.
    async fn save(self, server: &Server, today: NaiveDate) -> Result<Self, Error> {
        let request = pb::SaveDuoCycleReviewRequest {
            duo_cycle_id: self.review.duo_cycle_id,
            notes: self.review.notes,
            completed: self.review.completed,
            today: today.to_string(),
            expected_version: self.review.version,
        };
        let reply = server
            .call(server.cycles().save_duo_cycle_review(request))
            .await?;
        Ok(Over {
            review: (reply.review)
                .ok_or_else(|| Error::unreadable("an answer without its DuoCycle review"))?,
            ..self
        })
    }

    fn view(self) -> ReviewView {
        ReviewView {
            duo_cycle_id: self.review.duo_cycle_id,
            start: self.start,
            end: self.end,
            notes: self.review.notes,
            completed: self.review.completed,
            version: self.review.version,
        }
    }
}

#[derive(Debug, Serialize)]
struct DuoCycleReviewView {
    #[serde(skip)]
    saved: bool,
    duo_cycle_review: ReviewView,
}

#[derive(Debug, Serialize)]
struct ReviewView {
    duo_cycle_id: String,
    #[serde(serialize_with = "iso_date")]
    start: NaiveDate,
    /// Its last day, a Sunday.
    #[serde(serialize_with = "iso_date")]
    end: NaiveDate,
    notes: String,
    completed: bool,
    version: i64,
}

impl View for DuoCycleReviewView {
    fn text(&self) -> String {
        let ReviewView {
            start,
            end,
            notes,
            completed,
            ..
        } = &self.duo_cycle_review;
        let saved = if self.saved { "Saved " } else { "" };
        let state = if *completed { "complete" } else { "open" };
        let notes = if notes.is_empty() { "No notes." } else { notes };
        format!(
            "{saved}DuoCycle review of {start} to {end}, {state}\n\n{}\n",
            Paragraphs(notes)
        )
    }
}
