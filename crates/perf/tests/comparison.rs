use perf::{About, Build, Comparison, Run, Verdict, markdown};

fn run(rounds: &[&str]) -> Run {
    let mut run = Run::default();
    for round in rounds {
        run.add_round(round).unwrap();
    }
    run
}

fn reading(part: &str, name: &str, samples: &[f64]) -> String {
    let unit = if name == "Memory" { "mb" } else { "ms" };
    format!(r#"{{"part":"{part}","name":"{name}","unit":"{unit}","samples":{samples:?}}}"#)
}

fn verdict(part: &str, name: &str, old: f64, new: f64) -> Verdict {
    let [old, new] = [old, new].map(|v| run(&[&reading(part, name, &[v])]));
    Comparison::between(&old, &new).rows[0].verdict
}

#[test]
fn a_change_counts_when_it_is_large_and_matters() {
    for (part, old, new, expected) in [
        ("server", 2.0, 2.2, Verdict::Same),
        ("server", 2.0, 2.4, Verdict::Worse),
        ("server", 2.4, 2.0, Verdict::Better),
        // Twice as long, and nobody could tell.
        ("server", 0.1, 0.2, Verdict::Same),
        ("app", 10.0, 14.0, Verdict::Same),
        ("app", 50.0, 60.0, Verdict::Worse),
        ("app", 500.0, 560.0, Verdict::Same),
    ] {
        assert_eq!(
            verdict(part, "Day", old, new),
            expected,
            "{part} {old} {new}"
        );
    }
    assert_eq!(verdict("app", "Memory", 30.0, 39.0), Verdict::Same);
    assert_eq!(verdict("app", "Memory", 30.0, 41.0), Verdict::Worse);
}

#[test]
fn one_busy_round_does_not_count() {
    let calm = reading("server", "ListFocus", &[2.0, 2.0, 2.0]);
    let busy = reading("server", "ListFocus", &[9.0, 9.0, 9.0]);
    let compared = Comparison::between(&run(&[&calm, &calm, &calm]), &run(&[&calm, &busy, &calm]));
    assert_eq!(compared.rows[0].verdict, Verdict::Same);
    assert_eq!(compared.rows[0].new.unwrap().p95, 2.0);
}

#[test]
fn a_change_that_the_rounds_disagree_on_is_unclear() {
    let rounds = |values: [f64; 3]| {
        let lines = values.map(|v| reading("server", "Search", &[v]));
        run(&lines.each_ref().map(String::as_str))
    };
    // Two of the same build, as they were measured on 2026-12-25.
    let same = Comparison::between(&rounds([12.13, 7.03, 6.83]), &rounds([11.61, 6.72, 8.44]));
    assert_eq!(same.rows[0].verdict, Verdict::Unclear);
    let slower = Comparison::between(&rounds([12.1, 7.0, 6.8]), &rounds([14.5, 8.4, 8.2]));
    assert_eq!(slower.rows[0].verdict, Verdict::Worse);
}

#[test]
fn readings_of_one_round_are_taken_together() {
    let starts = [30.0, 10.0, 20.0].map(|v| reading("app", "Launch", &[v]));
    let run = run(&[&starts.join("\n")]);
    let compared = Comparison::between(&run, &run);
    assert_eq!(compared.rows[0].new.unwrap().median, 20.0);
}

#[test]
fn what_one_build_lacks_is_new_or_gone() {
    let [day, week] = ["Day", "Week"].map(|name| run(&[&reading("app", name, &[50.0])]));
    let verdicts: Vec<_> = Comparison::between(&week, &day)
        .rows
        .iter()
        .map(|r| (r.measure.name.clone(), r.verdict))
        .collect();
    assert_eq!(
        verdicts,
        [("Day".into(), Verdict::New), ("Week".into(), Verdict::Gone)]
    );
}

#[test]
fn a_bad_line_is_named() {
    let good = reading("app", "Day", &[1.0]);
    let empty = reading("app", "Day", &[]);
    for bad in ["{", empty.as_str()] {
        let refused = Run::default().add_round(&format!("{good}\n{bad}"));
        assert_eq!(refused.unwrap_err().line, 2);
    }
}

#[test]
fn the_report_leads_with_what_changed() {
    let build = |name: &str| Build {
        name: name.into(),
        commit: format!("{name}abc"),
    };
    let about = About {
        date: "2027-01-04".into(),
        mac: "Apple M4 Pro".into(),
        macos: "27.0.1".into(),
        rounds: 3,
        old: build("1.5.0"),
        new: build("1.6.0"),
    };
    let old = run(&[&reading("server", "ListFocus", &[2.0])]);
    let new = run(&[&[
        reading("server", "ListFocus", &[3.0]),
        reading("app", "Day", &[55.4]),
    ]
    .join("\n")]);
    let text = markdown(&about, &Comparison::between(&old, &new));
    for part in [
        "- Worse: ListFocus (+50%)\n- Measured for the first time: Day\n",
        "| ListFocus | 2.00 ms | 3.00 ms | **+50% worse** | 3.00 ms |",
        "| Day | – | 55 ms | new | 55 ms |",
        "## Command line\n\nNot measured in this release.",
    ] {
        assert!(text.contains(part), "{part}\nis not in\n{text}");
    }
    let same = markdown(&about, &Comparison::between(&old, &old));
    assert!(same.contains("Nothing changed by more than the noise."));
}
