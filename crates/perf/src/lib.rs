//! What the performance probes measure, how two builds compare, and the
//! report of a release. `scripts/perf.sh` runs it all.

mod comparison;
mod probe;
mod reading;
mod report;

pub use comparison::{Comparison, Figure, Row, Verdict};
pub use probe::{Latency, assert_within, record};
pub use reading::{BadReading, Measure, Part, Reading, Run, Unit};
pub use report::{About, Build, markdown, summary};
