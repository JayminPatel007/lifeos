//! For the probes, which are ignored tests of the crates they measure.

use std::fs::OpenOptions;
use std::io::Write;
use std::time::Duration;

use crate::reading::{Measure, Part, Reading, Unit};

/// Names the file that `record` adds to.
const OUT: &str = "LIFEOS_PERF_OUT";

/// How long some calls took.
pub struct Latency {
    pub p50: Duration,
    pub p95: Duration,
    pub max: Duration,
}

impl Latency {
    pub fn of(samples: &[Duration]) -> Self {
        let mut samples = samples.to_vec();
        samples.sort();
        let at = |pct: usize| samples[(samples.len() * pct).div_ceil(100) - 1];
        Latency {
            p50: at(50),
            p95: at(95),
            max: at(100),
        }
    }
}

impl std::fmt::Display for Latency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [p50, p95, max] = [self.p50, self.p95, self.max].map(ms);
        write!(f, "p50 {p50:.2} ms, p95 {p95:.2} ms, max {max:.2} ms")
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e3
}

/// Keeps the samples for the comparison of two builds, when
/// `scripts/perf.sh` runs the probe.
pub fn record(part: Part, name: &str, samples: &[Duration]) {
    let Some(path) = std::env::var_os(OUT) else {
        return;
    };
    let reading = Reading {
        measure: Measure {
            part,
            name: name.into(),
            unit: Unit::Ms,
        },
        samples: samples.iter().copied().map(ms).collect(),
    };
    let line = serde_json::to_string(&reading).expect("a reading is JSON");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("open the file of LIFEOS_PERF_OUT");
    writeln!(file, "{line}").expect("write the reading");
}

/// Fails a probe that is run by hand. In a comparison, the other build is the
/// measure, because a budget near the usual time fails now and then on the
/// same code.
pub fn assert_within(budget: Duration, took: Duration, what: &str) {
    assert!(
        took <= budget || std::env::var_os(OUT).is_some(),
        "{what} {took:?} is over the {budget:?} budget"
    );
}
