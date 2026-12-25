use std::collections::HashMap;

use chrono::NaiveDate;
use clap::{Args, Subcommand, ValueEnum};
use domain::{Decimal, ScaleValue, TrackerError, TrackerId, TrackerName, Unit};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use serde::Serialize;
use uuid::Uuid;

use crate::args::parse_id;
use crate::date::{Day, parse_day, parse_past_day};
use crate::error::{Error, Refusal};
use crate::id::IdArg;
use crate::rollup::value_text;
use crate::server::Server;
use crate::text::OneLine;
use crate::version;
use crate::view::{Answer, View, iso_date};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum TrackerCommand {
    /// List every Tracker with today's value, the archived ones last
    List,
    /// Add a Tracker after the active ones, of which there are up to 8
    #[command(alias = "add")]
    Create(NewTracker),
    /// Change a Tracker's name
    Rename {
        #[command(flatten)]
        which: Which,
        /// The new name, in quotes
        #[arg(value_parser = TrackerName::parse)]
        name: TrackerName,
    },
    /// Move an active Tracker to another place in the order
    Move {
        #[command(flatten)]
        which: Which,
        /// Its new place among the active Trackers, from 1
        #[arg(value_parser = clap::value_parser!(u32).range(1..))]
        position: u32,
    },
    /// Hide a Tracker from new values. Its history stays, and restore brings it back
    Archive {
        #[command(flatten)]
        which: Which,
    },
    /// Make an archived Tracker active again, after the other active ones
    Restore {
        #[command(flatten)]
        which: Which,
    },
    /// Record a Tracker's value on a day, over any value it has that day
    Record {
        /// An id from `lifeos tracker list`
        id: IdArg<TrackerId>,
        /// A number such as 7.5, a scale point from 1 to 5, or yes or no
        #[arg(allow_negative_numbers = true)]
        value: String,
        /// The day: today, yesterday, or an earlier YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_past_day)]
        on: Day,
    },
    /// Remove a Tracker's value on a day
    Clear {
        /// An id from `lifeos tracker list`
        id: IdArg<TrackerId>,
        /// The day: today, yesterday, or an earlier YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_past_day)]
        on: Day,
    },
    /// List every value of up to 366 days, those of archived Trackers too
    Values(Period),
    /// Show each Tracker's average, or its yes days, over up to 366 days
    Summary(Period),
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewTracker {
    /// What to record each day, in quotes, such as "Sleep"
    #[arg(value_parser = TrackerName::parse)]
    name: TrackerName,
    /// What it records. It never changes
    #[arg(long)]
    kind: KindName,
    /// The unit of a number, such as h or km
    #[arg(long, value_parser = Unit::parse)]
    unit: Option<Unit>,
    /// How many decimal places a number may have, from 0 to 2 [default: 0]
    #[arg(long, value_name = "N")]
    #[arg(value_parser = clap::value_parser!(u32).range(..=i64::from(Decimal::MAX_PLACES)))]
    decimals: Option<u32>,
    /// A UUID for the new Tracker. A repeat with the same id and kind adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<TrackerId>)]
    id: Option<TrackerId>,
}

/// The Tracker that an edit changes.
#[derive(Debug, PartialEq, Eq, Args)]
pub struct Which {
    /// An id from `lifeos tracker list`
    id: IdArg<TrackerId>,
    /// Save only if the Tracker still has this version, from `lifeos tracker list --json`
    #[arg(long, value_name = "N")]
    if_version: Option<i64>,
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct Period {
    /// The first day: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_day)]
    from: Day,
    /// The last day: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_day)]
    to: Day,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum KindName {
    Number,
    Scale,
    YesNo,
}

impl TrackerCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        match self {
            TrackerCommand::List => list(server, today).await,
            TrackerCommand::Create(new) => new.create(server).await,
            TrackerCommand::Rename { which, name } => {
                let rename = |tracker: &mut pb::Tracker, _| {
                    tracker.name = name.as_str().to_owned();
                    Ok(())
                };
                which.edit(server, Change::Renamed, rename).await
            }
            TrackerCommand::Move { which, position } => {
                let place = |tracker: &mut pb::Tracker, active| {
                    tracker.position = place_among(active, tracker.archived, position)?;
                    Ok(())
                };
                which.edit(server, Change::Moved, place).await
            }
            TrackerCommand::Archive { which } => {
                let archive = |tracker: &mut pb::Tracker, _| {
                    tracker.archived = true;
                    Ok(())
                };
                which.edit(server, Change::Archived, archive).await
            }
            TrackerCommand::Restore { which } => {
                let restore = |tracker: &mut pb::Tracker, active| {
                    if tracker.archived {
                        (tracker.archived, tracker.position) = (false, active);
                    }
                    Ok(())
                };
                which.edit(server, Change::Restored, restore).await
            }
            TrackerCommand::Record { id, value, on } => {
                let id = id.whole(server).await?;
                let tracker = find(all(server).await?, id)?;
                let request = pb::RecordValueRequest {
                    tracker_id: tracker.id.clone(),
                    on: on.date(today).to_string(),
                    value: Some(pb::TrackedValue {
                        value: Some(parse_value(&tracker, &value)?),
                    }),
                    today: today.to_string(),
                };
                let tracker = TrackerRef::new(&tracker)?;
                let reply = server.call(server.cycles().record_value(request)).await?;
                let entry = reply
                    .entry
                    .ok_or_else(|| Error::unreadable("an answer without its value"))?;
                let replaced = reply.replaced_value;
                Ok(RecordedView {
                    tracked_value: TrackedValue {
                        tracker,
                        date: entry.on,
                        value: Some(value_text(entry.value)?),
                    },
                    replaced_value: replaced.map(|v| value_text(Some(v))).transpose()?,
                }
                .into())
            }
            TrackerCommand::Clear { id, on } => {
                let id = id.whole(server).await?;
                let tracker = TrackerRef::new(&find(all(server).await?, id)?)?;
                let date = on.date(today).to_string();
                let request = pb::ClearValueRequest {
                    tracker_id: tracker.id.clone(),
                    on: date.clone(),
                };
                server.call(server.cycles().clear_value(request)).await?;
                Ok(ClearedView {
                    tracked_value: TrackedValue {
                        tracker,
                        date,
                        value: None,
                    },
                }
                .into())
            }
            TrackerCommand::Values(period) => period.values(server, today).await,
            TrackerCommand::Summary(period) => period.summary(server, today).await,
        }
    }
}

async fn list(server: &Server, today: NaiveDate) -> Result<Answer, Error> {
    let (trackers, entries) = tokio::try_join!(all(server), entries(server, today, today))?;
    let mut values: HashMap<_, _> = entries
        .into_iter()
        .map(|entry| Ok((entry.tracker_id, value_text(entry.value)?)))
        .collect::<Result<_, Error>>()?;
    Ok(TrackersView {
        date: today,
        trackers: trackers
            .iter()
            .map(|tracker| {
                Ok(ListedTracker {
                    value_today: values.remove(&tracker.id),
                    tracker: TrackerView::new(tracker)?,
                })
            })
            .collect::<Result<_, Error>>()?,
    }
    .into())
}

impl NewTracker {
    async fn create(self, server: &Server) -> Result<Answer, Error> {
        let kind = match self.kind {
            KindName::Number => Kind::Number(pb::NumberKind {
                unit: self
                    .unit
                    .map(|unit| unit.as_str().to_owned())
                    .unwrap_or_default(),
                decimals: self.decimals.unwrap_or(0),
            }),
            _ if self.unit.is_some() || self.decimals.is_some() => {
                return Err(Error::usage(
                    "--unit and --decimals are only for --kind number",
                ));
            }
            KindName::Scale => Kind::Scale(pb::ScaleKind {}),
            KindName::YesNo => Kind::YesNo(pb::YesNoKind {}),
        };
        let id = self.id.unwrap_or_else(TrackerId::new);
        let request = pb::DefineTrackerRequest {
            id: Uuid::from(id).to_string(),
            name: self.name.as_str().to_owned(),
            kind: Some(pb::TrackerKind { kind: Some(kind) }),
        };
        let reply = server
            .call(server.cycles().define_tracker(request))
            .await
            .map_err(|e| e.of_create("Tracker", id))?;
        changed(Change::Added, reply.tracker)
    }
}

impl Which {
    /// Saves what `change` makes of the Tracker. It also gets the number of
    /// active ones.
    async fn edit(
        self,
        server: &Server,
        what: Change,
        change: impl FnOnce(&mut pb::Tracker, u32) -> Result<(), Error>,
    ) -> Result<Answer, Error> {
        let id = self.id.whole(server).await?;
        let trackers = all(server).await?;
        let active = trackers.iter().filter(|tracker| !tracker.archived).count();
        let mut tracker = find(trackers, id)?;
        version::check(tracker.version, self.if_version)?;
        change(&mut tracker, active as u32)?;
        let request = pb::SaveTrackerRequest {
            id: tracker.id,
            name: tracker.name,
            archived: tracker.archived,
            position: tracker.position,
            expected_version: tracker.version,
        };
        let reply = server.call(server.cycles().save_tracker(request)).await?;
        changed(what, reply.tracker)
    }
}

/// `position` from 0, as the server counts. The server has both rules too. It
/// ignores the position of an archived Tracker, and its refusal of one past
/// the end would name a number that the user did not type.
fn place_among(active: u32, archived: bool, position: u32) -> Result<u32, Error> {
    let refused = |message| Error::Refused {
        refusal: Refusal::NotAllowed,
        message,
    };
    if archived {
        return Err(refused(
            "an archived Tracker has no position; restore it first".to_owned(),
        ));
    }
    if position > active {
        return Err(refused(format!(
            "position {position} is past the last of {active} active Trackers"
        )));
    }
    Ok(position - 1)
}

impl Period {
    async fn values(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let (from, to) = (self.from.date(today), self.to.date(today));
        let (trackers, entries) = tokio::try_join!(all(server), entries(server, from, to))?;
        let trackers = by_id(&trackers)?;
        Ok(ValuesView {
            from,
            to,
            values: entries
                .into_iter()
                .map(|entry| {
                    Ok(TrackedValue {
                        tracker: named(&entry.tracker_id, &trackers)?,
                        date: entry.on,
                        value: Some(value_text(entry.value)?),
                    })
                })
                .collect::<Result<_, Error>>()?,
        }
        .into())
    }

    async fn summary(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let (from, to) = (self.from.date(today), self.to.date(today));
        let mut cycles = server.cycles();
        let request = pb::SummarizeTrackersRequest {
            from: from.to_string(),
            to: to.to_string(),
        };
        let (trackers, summaries) =
            tokio::try_join!(all(server), server.call(cycles.summarize_trackers(request)))?;
        let trackers = by_id(&trackers)?;
        Ok(SummariesView {
            from,
            to,
            summaries: (summaries.trackers.into_iter())
                .map(|summary| {
                    Ok(Summary {
                        tracker: named(&summary.tracker_id, &trackers)?,
                        days_recorded: summary.days_recorded,
                        average: summary.average,
                        yes_days: summary.yes_days,
                    })
                })
                .collect::<Result<_, Error>>()?,
        }
        .into())
    }
}

async fn all(server: &Server) -> Result<Vec<pb::Tracker>, Error> {
    let request = pb::ListTrackersRequest {};
    let reply = server.call(server.cycles().list_trackers(request)).await?;
    Ok(reply.trackers)
}

async fn entries(
    server: &Server,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<pb::TrackerEntry>, Error> {
    let request = pb::ListValuesRequest {
        from: from.to_string(),
        to: to.to_string(),
    };
    let reply = server.call(server.cycles().list_values(request)).await?;
    Ok(reply.entries)
}

fn find(trackers: Vec<pb::Tracker>, id: TrackerId) -> Result<pb::Tracker, Error> {
    let wanted = Uuid::from(id).to_string();
    (trackers.into_iter())
        .find(|tracker| tracker.id == wanted)
        .ok_or_else(|| Error::Refused {
            refusal: Refusal::NotFound,
            message: TrackerError::NotFound(id).to_string(),
        })
}

fn kind_of(tracker: &pb::Tracker) -> Result<&Kind, Error> {
    (tracker.kind.as_ref())
        .and_then(|kind| kind.kind.as_ref())
        .ok_or_else(|| Error::unreadable("a Tracker with an unknown kind"))
}

/// Reads `raw` the way the Tracker's kind says.
fn parse_value(tracker: &pb::Tracker, raw: &str) -> Result<Value, Error> {
    let (value, fits) = match kind_of(tracker)? {
        Kind::Number(number) => {
            let value = Decimal::parse(raw)
                .ok()
                .filter(|value| u32::from(value.places()) <= number.decimals)
                .map(|value| Value::Number(value.to_string()));
            let fits = match number.decimals {
                0 => "a whole number, such as 7".to_owned(),
                1 => "a number with up to 1 decimal place, such as 7.5".to_owned(),
                n => format!("a number with up to {n} decimal places, such as 7.25"),
            };
            (value, format!("{fits}, of up to 9 digits before the point"))
        }
        Kind::Scale(_) => {
            let point = raw.parse().ok().and_then(|n| ScaleValue::new(n).ok());
            (
                point.map(|point| Value::Scale(point.get().into())),
                format!(
                    "a whole number from {} to {}",
                    ScaleValue::MIN,
                    ScaleValue::MAX
                ),
            )
        }
        Kind::YesNo(_) => {
            let value = match raw.to_lowercase().as_str() {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            };
            (value.map(Value::YesNo), "yes or no".to_owned())
        }
    };
    value.ok_or_else(|| {
        Error::usage(format!(
            "\"{raw}\" does not fit \"{}\". It records {fits}",
            OneLine(&tracker.name)
        ))
    })
}

fn changed(change: Change, tracker: Option<pb::Tracker>) -> Result<Answer, Error> {
    let tracker = tracker.ok_or_else(|| Error::unreadable("an answer without its Tracker"))?;
    Ok(ChangedView {
        change,
        tracker: TrackerView::new(&tracker)?,
    }
    .into())
}

fn by_id(trackers: &[pb::Tracker]) -> Result<HashMap<&str, TrackerRef>, Error> {
    (trackers.iter())
        .map(|tracker| Ok((tracker.id.as_str(), TrackerRef::new(tracker)?)))
        .collect()
}

fn named(id: &str, trackers: &HashMap<&str, TrackerRef>) -> Result<TrackerRef, Error> {
    (trackers.get(id).cloned())
        .ok_or_else(|| Error::unreadable("a value of a Tracker that it does not list"))
}

/// Which Tracker, with what makes its values readable.
#[derive(Debug, Clone, Serialize)]
struct TrackerRef {
    id: String,
    name: String,
    kind: KindName,
    /// Absent for a plain count, and for a kind other than number.
    unit: Option<String>,
}

#[derive(Debug, Serialize)]
struct TrackerView {
    #[serde(flatten)]
    tracker: TrackerRef,
    /// Absent for a kind other than number.
    decimals: Option<u32>,
    archived: bool,
    /// From 1. Absent for an archived Tracker.
    position: Option<u32>,
    version: i64,
}

#[derive(Debug, Serialize)]
struct ListedTracker {
    #[serde(flatten)]
    tracker: TrackerView,
    value_today: Option<String>,
}

#[derive(Debug, Serialize)]
struct TrackersView {
    #[serde(serialize_with = "iso_date")]
    date: NaiveDate,
    /// The active ones by position, then the archived ones by name.
    trackers: Vec<ListedTracker>,
}

#[derive(Debug, Serialize)]
struct ChangedView {
    #[serde(skip)]
    change: Change,
    tracker: TrackerView,
}

#[derive(Debug, Clone, Copy)]
enum Change {
    Added,
    Renamed,
    Moved,
    Archived,
    Restored,
}

#[derive(Debug, Serialize)]
struct RecordedView {
    tracked_value: TrackedValue,
    /// The other value that the day had before. Absent when it had none, or
    /// the same one.
    replaced_value: Option<String>,
}

#[derive(Debug, Serialize)]
struct ClearedView {
    tracked_value: TrackedValue,
}

/// One Tracker's value on one day.
#[derive(Debug, Serialize)]
struct TrackedValue {
    tracker: TrackerRef,
    date: String,
    /// The text that `tracker record` takes, for every kind. Absent for a day
    /// without a value.
    value: Option<String>,
}

#[derive(Debug, Serialize)]
struct ValuesView {
    #[serde(serialize_with = "iso_date")]
    from: NaiveDate,
    #[serde(serialize_with = "iso_date")]
    to: NaiveDate,
    /// By day.
    values: Vec<TrackedValue>,
}

#[derive(Debug, Serialize)]
struct SummariesView {
    #[serde(serialize_with = "iso_date")]
    from: NaiveDate,
    #[serde(serialize_with = "iso_date")]
    to: NaiveDate,
    /// In the order of `tracker list`.
    summaries: Vec<Summary>,
}

#[derive(Debug, Serialize)]
struct Summary {
    tracker: TrackerRef,
    days_recorded: u32,
    /// Exact text. Absent for a yes-no Tracker, and with no value.
    average: Option<String>,
    /// Absent for a kind other than yes-no.
    yes_days: Option<u32>,
}

impl TrackerRef {
    fn new(tracker: &pb::Tracker) -> Result<Self, Error> {
        let (kind, unit) = match kind_of(tracker)? {
            Kind::Number(number) => (KindName::Number, Some(number.unit.clone())),
            Kind::Scale(_) => (KindName::Scale, None),
            Kind::YesNo(_) => (KindName::YesNo, None),
        };
        Ok(TrackerRef {
            id: tracker.id.clone(),
            name: tracker.name.clone(),
            kind,
            unit: unit.filter(|unit| !unit.is_empty()),
        })
    }

    /// Such as "7.5 h", "4 of 5", or "yes".
    fn with_unit(&self, value: &str) -> String {
        match (self.kind, &self.unit) {
            (KindName::Number, Some(unit)) => format!("{value} {}", OneLine(unit)),
            (KindName::Scale, _) => format!("{value} of {}", ScaleValue::MAX),
            _ => value.to_owned(),
        }
    }
}

impl TrackerView {
    fn new(tracker: &pb::Tracker) -> Result<Self, Error> {
        Ok(TrackerView {
            tracker: TrackerRef::new(tracker)?,
            decimals: match kind_of(tracker)? {
                Kind::Number(number) => Some(number.decimals),
                Kind::Scale(_) | Kind::YesNo(_) => None,
            },
            archived: tracker.archived,
            position: (!tracker.archived).then_some(tracker.position + 1),
            version: tracker.version,
        })
    }
}

impl View for TrackersView {
    fn text(&self) -> String {
        if self.trackers.is_empty() {
            return "No Trackers.".to_owned();
        }
        let mut text = String::new();
        for ListedTracker {
            tracker:
                TrackerView {
                    tracker,
                    archived,
                    position,
                    ..
                },
            value_today,
        } in &self.trackers
        {
            let position = position.map_or("-".to_owned(), |position| position.to_string());
            let name = OneLine(&tracker.name);
            text += &format!("{}  {position}  {name}", tracker.id);
            text += &match (tracker.kind, &tracker.unit) {
                (KindName::Number, Some(unit)) => format!("  [number, {}]", OneLine(unit)),
                (KindName::Number, None) => "  [number]".to_owned(),
                (KindName::Scale, _) => "  [scale]".to_owned(),
                (KindName::YesNo, _) => "  [yes-no]".to_owned(),
            };
            if *archived {
                text += "  [archived]";
            }
            if let Some(value) = value_today {
                text += &format!("  {} today", tracker.with_unit(value));
            }
            text.push('\n');
        }
        text
    }
}

impl View for ChangedView {
    fn text(&self) -> String {
        let TrackerView {
            tracker, position, ..
        } = &self.tracker;
        let name = OneLine(&tracker.name);
        let place = position
            .map(|position| format!(" at position {position}"))
            .unwrap_or_default();
        let what = match self.change {
            Change::Added => format!("Added \"{name}\"{place}."),
            Change::Renamed => format!("Renamed it to \"{name}\"."),
            Change::Moved => format!("\"{name}\" is{place} now."),
            Change::Archived => format!("Archived \"{name}\"."),
            Change::Restored => format!("\"{name}\" is active{place}."),
        };
        format!("{what}\nId: {}", tracker.id)
    }
}

impl View for RecordedView {
    fn text(&self) -> String {
        let TrackedValue {
            tracker,
            date,
            value,
        } = &self.tracked_value;
        let name = OneLine(&tracker.name);
        let value = tracker.with_unit(value.as_deref().unwrap_or(""));
        let mut text = format!("Recorded \"{name}\" on {date}: {value}.");
        if let Some(replaced) = &self.replaced_value {
            text += &format!(" It was {}.", tracker.with_unit(replaced));
        }
        text
    }
}

impl View for ClearedView {
    fn text(&self) -> String {
        let TrackedValue { tracker, date, .. } = &self.tracked_value;
        format!("\"{}\" has no value on {date} now.", OneLine(&tracker.name))
    }
}

impl View for ValuesView {
    fn text(&self) -> String {
        if self.values.is_empty() {
            return format!("No values from {} to {}.", self.from, self.to);
        }
        let mut text = String::new();
        for TrackedValue {
            tracker,
            date,
            value,
        } in &self.values
        {
            let value = tracker.with_unit(value.as_deref().unwrap_or(""));
            text += &format!(
                "{date}  {}  {}  {value}\n",
                tracker.id,
                OneLine(&tracker.name)
            );
        }
        text
    }
}

impl View for SummariesView {
    fn text(&self) -> String {
        if self.summaries.is_empty() {
            return "No Trackers.".to_owned();
        }
        let mut text = format!("{} to {}\n\n", self.from, self.to);
        for Summary {
            tracker,
            days_recorded,
            average,
            yes_days,
        } in &self.summaries
        {
            let days = match days_recorded {
                1 => "1 day".to_owned(),
                n => format!("{n} days"),
            };
            let figure = match (average, yes_days) {
                _ if *days_recorded == 0 => "nothing recorded".to_owned(),
                (Some(average), _) => {
                    format!("{} on average, {days} recorded", tracker.with_unit(average))
                }
                (None, yes) => format!("yes on {} of {days} recorded", yes.unwrap_or(0)),
            };
            text += &format!("{}  {}  {figure}\n", tracker.id, OneLine(&tracker.name));
        }
        text
    }
}
