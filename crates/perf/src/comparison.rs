use std::collections::BTreeSet;

use serde::Serialize;

use crate::reading::{Measure, Part, Run, Unit};

/// A change smaller than this is noise.
const NOISE: f64 = 0.15;

/// What a build scored for one measure: the middle of its rounds, so that
/// one round in which the Mac was busy does not count.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Figure {
    pub median: f64,
    pub p95: f64,
}

impl Figure {
    fn of(rounds: &[Vec<f64>]) -> Self {
        let middle = |pct| median(rounds.iter().map(|r| percentile(r, pct)).collect());
        Figure {
            median: median(rounds.iter().cloned().map(median).collect()),
            p95: middle(95),
        }
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    (values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.0
}

fn percentile(values: &[f64], pct: usize) -> f64 {
    let mut values = values.to_vec();
    values.sort_by(f64::total_cmp);
    values[(values.len() * pct).div_ceil(100) - 1]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Worse,
    Better,
    Same,
    /// The change is large, but the rounds do not agree on it.
    Unclear,
    /// The old build has no figure, because it lacks what is measured.
    New,
    /// Only the old build has a figure.
    Gone,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub measure: Measure,
    pub old: Option<Figure>,
    pub new: Option<Figure>,
    pub verdict: Verdict,
}

impl Row {
    fn new(measure: Measure, old: Option<&[Vec<f64>]>, new: Option<&[Vec<f64>]>) -> Self {
        let verdict = match (old, new) {
            (Some(old), Some(new)) => verdict(&measure, old, new),
            (None, _) => Verdict::New,
            (_, None) => Verdict::Gone,
        };
        Row {
            measure,
            old: old.map(Figure::of),
            new: new.map(Figure::of),
            verdict,
        }
    }

    /// How much larger the new median is, as a part of the old one.
    pub fn change(&self) -> Option<f64> {
        Some(self.new?.median / self.old?.median - 1.0)
    }
}

/// Lower is better for every measure. p95 is only for reading: on the same
/// code it moves far more than the median.
///
/// The two builds took turns, so a round of one belongs to the same round of
/// the other. A build that is slower is slower in each of them.
fn verdict(measure: &Measure, old: &[Vec<f64>], new: &[Vec<f64>]) -> Verdict {
    let (before, after) = (Figure::of(old).median, Figure::of(new).median);
    let (low, high) = (before.min(after), before.max(after));
    if high - low < least_change(measure) || high <= low * (1.0 + NOISE) {
        return Verdict::Same;
    }
    let is_worse = after > before;
    let agrees = |(old, new): (&Vec<f64>, &Vec<f64>)| {
        let (old, new) = (median(old.clone()), median(new.clone()));
        if is_worse { new > old } else { new < old }
    };
    match (old.iter().zip(new).all(agrees), is_worse) {
        (false, _) => Verdict::Unclear,
        (true, true) => Verdict::Worse,
        (true, false) => Verdict::Better,
    }
}

/// A smaller change does not matter, however large a part it is.
fn least_change(measure: &Measure) -> f64 {
    match (measure.unit, measure.part) {
        (Unit::Mb, _) => 10.0,
        (Unit::Ms, Part::Server) => 0.3,
        (Unit::Ms, Part::Cli) => 2.0,
        (Unit::Ms, Part::App) => 5.0,
    }
}

/// Two builds, measured in turns on one Mac.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comparison {
    pub rows: Vec<Row>,
}

impl Comparison {
    pub fn between(old: &Run, new: &Run) -> Self {
        let measures: BTreeSet<_> = old.rounds().keys().chain(new.rounds().keys()).collect();
        Comparison {
            rows: measures
                .into_iter()
                .map(|m| {
                    let [old, new] = [old, new].map(|run| run.rounds().get(m).map(Vec::as_slice));
                    Row::new(m.clone(), old, new)
                })
                .collect(),
        }
    }

    pub fn having(&self, verdict: Verdict) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |row| row.verdict == verdict)
    }
}
