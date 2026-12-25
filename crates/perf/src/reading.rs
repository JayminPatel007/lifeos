use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The program that was measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Server,
    Cli,
    App,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Ms,
    Mb,
}

/// One thing that is measured in every build, such as opening Week in the app.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Measure {
    pub part: Part,
    pub name: String,
    pub unit: Unit,
}

/// The samples of one measure from one round. Probes write one as a line of
/// JSON, and the Swift app writes the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    #[serde(flatten)]
    pub measure: Measure,
    pub samples: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadReading {
    pub line: usize,
    pub problem: String,
}

impl std::fmt::Display for BadReading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.problem)
    }
}

impl std::error::Error for BadReading {}

/// Every round of one build.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    rounds: BTreeMap<Measure, Vec<Vec<f64>>>,
}

impl Run {
    /// Reads one round. A measure with several readings in it, as when the
    /// app is started more than once, has all of their samples.
    pub fn add_round(&mut self, lines: &str) -> Result<(), BadReading> {
        let mut round: BTreeMap<Measure, Vec<f64>> = BTreeMap::new();
        for (i, line) in lines.lines().enumerate() {
            let bad = |problem: String| BadReading {
                line: i + 1,
                problem,
            };
            let reading: Reading = serde_json::from_str(line).map_err(|e| bad(e.to_string()))?;
            if reading.samples.is_empty() {
                return Err(bad(format!("{} has no samples", reading.measure.name)));
            }
            round
                .entry(reading.measure)
                .or_default()
                .extend(reading.samples);
        }
        for (measure, samples) in round {
            self.rounds.entry(measure).or_default().push(samples);
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.rounds.is_empty()
    }

    pub(crate) fn rounds(&self) -> &BTreeMap<Measure, Vec<Vec<f64>>> {
        &self.rounds
    }
}
