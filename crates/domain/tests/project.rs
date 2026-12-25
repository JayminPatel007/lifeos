use ProjectStatus::{Active, Completed, Dropped, OnHold, Planned};
use chrono::NaiveDate;
use domain::{GoalId, Project, ProjectError, ProjectId, ProjectStatus, Title};

const ALL: [ProjectStatus; 5] = [Planned, Active, OnHold, Completed, Dropped];

/// Every change between two different statuses that a Project allows.
const ALLOWED: [(ProjectStatus, ProjectStatus); 10] = [
    (Planned, Active),
    (Planned, OnHold),
    (Planned, Dropped),
    (Active, OnHold),
    (Active, Completed),
    (Active, Dropped),
    (OnHold, Active),
    (OnHold, Dropped),
    (Completed, Active),
    (Dropped, Active),
];

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn project_in(status: ProjectStatus) -> Project {
    Project::restore(
        ProjectId::new(),
        GoalId::new(),
        Title::parse("Buy running shoes").unwrap(),
        date(2027, 2, 1),
        status,
    )
}

#[test]
fn a_created_project_is_planned_with_the_given_fields() {
    let id = ProjectId::new();
    let goal = GoalId::new();
    let p = Project::create(
        id,
        goal,
        Title::parse("Buy running shoes").unwrap(),
        date(2027, 2, 1),
    );
    assert_eq!(p.id(), id);
    assert_eq!(p.goal(), goal);
    assert_eq!(p.title().as_str(), "Buy running shoes");
    assert_eq!(p.target(), date(2027, 2, 1));
    assert_eq!(p.status(), Planned);
}

#[test]
fn a_restored_project_keeps_its_stored_status() {
    for status in ALL {
        assert_eq!(project_in(status).status(), status);
    }
}

#[test]
fn an_edit_changes_the_title_and_target_and_keeps_the_goal_and_status() {
    for status in ALL {
        let mut p = project_in(status);
        let (id, goal) = (p.id(), p.goal());
        p.edit(Title::parse("Buy trail shoes").unwrap(), date(2027, 3, 1));
        assert_eq!(p.title().as_str(), "Buy trail shoes");
        assert_eq!(p.target(), date(2027, 3, 1));
        assert_eq!((p.id(), p.goal(), p.status()), (id, goal, status));
    }
}

#[test]
fn every_allowed_change_moves_the_project_to_the_new_status() {
    for (from, to) in ALLOWED {
        let mut p = project_in(from);
        assert_eq!(p.change_status(to), Ok(()), "{from:?} -> {to:?}");
        assert_eq!(p.status(), to, "{from:?} -> {to:?}");
    }
}

#[test]
fn every_other_change_fails_and_keeps_the_status() {
    for from in ALL {
        for to in ALL {
            if from == to || ALLOWED.contains(&(from, to)) {
                continue;
            }
            let mut p = project_in(from);
            assert_eq!(
                p.change_status(to),
                Err(ProjectError::InvalidTransition { from, to }),
                "{from:?} -> {to:?}"
            );
            assert_eq!(p.status(), from, "{from:?} -> {to:?}");
        }
    }
}

#[test]
fn allowed_next_lists_exactly_the_allowed_changes() {
    for from in ALL {
        let expected: Vec<ProjectStatus> = ALL
            .into_iter()
            .filter(|to| ALLOWED.contains(&(from, *to)))
            .collect();
        assert_eq!(
            from.allowed_next().collect::<Vec<_>>(),
            expected,
            "{from:?}"
        );
    }
}

#[test]
fn a_completed_project_cannot_become_planned() {
    let mut p = project_in(Planned);
    p.change_status(Active).unwrap();
    p.change_status(Completed).unwrap();
    assert_eq!(
        p.change_status(Planned),
        Err(ProjectError::InvalidTransition {
            from: Completed,
            to: Planned
        })
    );
    assert_eq!(p.status(), Completed);
}

#[test]
fn changing_to_the_current_status_succeeds_and_changes_nothing() {
    for status in ALL {
        let mut p = project_in(status);
        assert_eq!(p.change_status(status), Ok(()), "{status:?}");
        assert_eq!(p.status(), status);
    }
}

#[test]
fn a_drop_taken_back_leaves_the_project_as_it_was() {
    for before in [Planned, Active, OnHold] {
        let mut p = project_in(before);
        p.change_status(Dropped).unwrap();
        // The second is a retry.
        for _ in 0..2 {
            assert_eq!(p.take_back_drop(before), Ok(()));
            assert_eq!(p.status(), before);
        }
    }
    let mut p = project_in(Completed);
    assert_eq!(p.take_back_drop(Planned), Ok(()));
    assert_eq!(p.status(), Completed, "it is no longer dropped");
}

#[test]
fn no_drop_comes_from_a_status_that_cannot_be_dropped() {
    for before in [Completed, Dropped] {
        let mut p = project_in(Dropped);
        let refused = Err(ProjectError::NeverDropped(before));
        assert_eq!(p.take_back_drop(before), refused);
        assert_eq!(p.status(), Dropped);
    }
}

#[test]
fn a_retry_after_a_status_change_matches_the_creation() {
    let mut stored = project_in(Planned);
    let retry = stored.clone();
    stored.change_status(Active).unwrap();
    assert!(stored.matches_creation(&retry));
}

#[test]
fn a_create_that_differs_in_any_creation_field_does_not_match() {
    let stored = project_in(Planned);
    let with = |goal, title: &str, target| {
        Project::create(stored.id(), goal, Title::parse(title).unwrap(), target)
    };
    let goal = stored.goal();
    for other in [
        with(GoalId::new(), "Buy running shoes", date(2027, 2, 1)),
        with(goal, "Buy trail shoes", date(2027, 2, 1)),
        with(goal, "Buy running shoes", date(2027, 2, 2)),
        project_in(Planned),
    ] {
        assert!(!stored.matches_creation(&other), "{other:?}");
    }
}
