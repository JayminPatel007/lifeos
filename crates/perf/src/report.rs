use std::fmt::Write;

use serde::Serialize;

use crate::comparison::{Comparison, Figure, Row, Verdict};
use crate::reading::{Part, Unit};

/// One of the two builds that were measured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Build {
    pub name: String,
    pub commit: String,
}

/// Where and when a comparison was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct About {
    pub date: String,
    pub mac: String,
    pub macos: String,
    pub rounds: usize,
    pub old: Build,
    pub new: Build,
}

const PARTS: [(Part, &str, &str); 3] = [
    (
        Part::App,
        "App",
        "From asking for a screen until its fresh data is drawn, over nine months of history and a day with 200 more Actions.",
    ),
    (
        Part::Server,
        "Server",
        "One call, as its client sees it. Each has a database filled for it.",
    ),
    (
        Part::Cli,
        "Command line",
        "From starting `lifeos` until it ends.",
    ),
];

/// The report of a release, for `docs/performance/`.
pub fn markdown(about: &About, comparison: &Comparison) -> String {
    let (old, new) = (&about.old.name, &about.new.name);
    let mut out = format!("# Performance of {new}\n\n");
    let _ = write!(
        out,
        "Compared with {old}, on {}. Both were measured in turns, {} rounds each, on one Mac: {}, macOS {}. \
         {new} is commit `{}`, and {old} is `{}`.\n\n\
         [How to read this](README.md)\n\n## What changed\n\n{}",
        about.date,
        about.rounds,
        about.mac,
        about.macos,
        about.new.commit,
        about.old.commit,
        changes(comparison)
    );
    for (part, title, what) in PARTS {
        let rows: Vec<_> = comparison
            .rows
            .iter()
            .filter(|r| r.measure.part == part)
            .collect();
        if rows.is_empty() {
            let _ = write!(out, "\n## {title}\n\nNot measured in this release.\n");
            continue;
        }
        let _ = write!(
            out,
            "\n## {title}\n\n{what}\n\n| | {old} | {new} | Change | p95 in {new} |\n| --- | ---: | ---: | ---: | ---: |\n"
        );
        for row in rows {
            let unit = row.measure.unit;
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                row.measure.name,
                amount(row.old.map(|f| f.median), unit),
                amount(row.new.map(|f| f.median), unit),
                change(row),
                amount(row.new.map(|f| f.p95), unit),
            );
        }
    }
    out
}

/// What to look at before a release, for the terminal.
pub fn summary(about: &About, comparison: &Comparison) -> String {
    let mut out = String::new();
    for row in &comparison.rows {
        let unit = row.measure.unit;
        let _ = writeln!(
            out,
            "{:<8} {:<44} {:>10} {:>10}  {}",
            format!("{:?}", row.measure.part).to_lowercase(),
            row.measure.name,
            amount(row.old.map(|f: Figure| f.median), unit),
            amount(row.new.map(|f| f.median), unit),
            change(row).replace("**", ""),
        );
    }
    let _ = write!(
        out,
        "\n{} against {}\n{}",
        about.new.name,
        about.old.name,
        changes(comparison)
    );
    out
}

fn changes(comparison: &Comparison) -> String {
    let mut out = String::new();
    for (verdict, label) in [
        (Verdict::Worse, "Worse"),
        (Verdict::Better, "Better"),
        (Verdict::Unclear, "Unclear, because the rounds disagree"),
        (Verdict::New, "Measured for the first time"),
        (Verdict::Gone, "No longer measured"),
    ] {
        let names: Vec<_> = comparison
            .having(verdict)
            .map(|row| match row.change() {
                Some(_) => format!("{} ({})", row.measure.name, percent(row)),
                None => row.measure.name.clone(),
            })
            .collect();
        if !names.is_empty() {
            let _ = writeln!(out, "- {label}: {}", names.join(", "));
        }
    }
    if out.is_empty() {
        out.push_str("Nothing changed by more than the noise.\n");
    }
    out
}

fn percent(row: &Row) -> String {
    row.change()
        .map_or_else(|| "–".into(), |c| format!("{:+.0}%", c * 100.0))
}

fn change(row: &Row) -> String {
    match row.verdict {
        Verdict::Worse => format!("**{} worse**", percent(row)),
        Verdict::Better => format!("**{} better**", percent(row)),
        Verdict::Same => percent(row),
        Verdict::Unclear => format!("{}, unclear", percent(row)),
        Verdict::New => "new".into(),
        Verdict::Gone => "gone".into(),
    }
}

fn amount(value: Option<f64>, unit: Unit) -> String {
    let Some(value) = value else {
        return "–".into();
    };
    let unit = match unit {
        Unit::Ms => "ms",
        Unit::Mb => "MB",
    };
    if value < 10.0 {
        format!("{value:.2} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}
