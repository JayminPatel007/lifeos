//! perf <compare|report> <folder>
//!
//! The folder is what `scripts/perf.sh` measured: `old/` and `new/` with a
//! file of readings for each round, and `about.json`. `compare` prints what
//! changed. `report` also writes `report.md` and `report.json` there.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use perf::{About, Build, Comparison, Run, markdown, summary};
use serde::Deserialize;

/// `about.json`, without what the files themselves say.
#[derive(Deserialize)]
struct Given {
    date: String,
    mac: String,
    macos: String,
    old: String,
    old_commit: String,
    new: String,
    new_commit: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["compare", folder] => run(Path::new(folder), false),
        ["report", folder] => run(Path::new(folder), true),
        _ => Err("usage: perf <compare|report> <folder>".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(folder: &Path, writes: bool) -> Result<(), Box<dyn Error>> {
    let given: Given = serde_json::from_str(&fs::read_to_string(folder.join("about.json"))?)?;
    let (old, _) = read(&folder.join("old"))?;
    let (new, rounds) = read(&folder.join("new"))?;
    for (run, build) in [(&old, "old"), (&new, "new")] {
        if run.is_empty() {
            return Err(format!("the {build} build has no readings").into());
        }
    }
    let about = About {
        date: given.date,
        mac: given.mac,
        macos: given.macos,
        rounds,
        old: Build {
            name: given.old,
            commit: given.old_commit,
        },
        new: Build {
            name: given.new,
            commit: given.new_commit,
        },
    };
    let comparison = Comparison::between(&old, &new);
    print!("{}", summary(&about, &comparison));
    if writes {
        fs::write(folder.join("report.md"), markdown(&about, &comparison))?;
        let json = serde_json::json!({ "about": about, "rows": comparison.rows });
        fs::write(
            folder.join("report.json"),
            serde_json::to_string_pretty(&json)? + "\n",
        )?;
    }
    Ok(())
}

fn read(folder: &Path) -> Result<(Run, usize), Box<dyn Error>> {
    let mut files: Vec<_> = fs::read_dir(folder)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    let mut run = Run::default();
    for file in &files {
        run.add_round(&fs::read_to_string(file)?)
            .map_err(|e| format!("{}, {e}", file.display()))?;
    }
    Ok((run, files.len()))
}
