use domain::{Activity, LifeAspiration, LifeAspirationId, Title};

fn health() -> LifeAspiration {
    LifeAspiration::create(
        LifeAspirationId::new(),
        Title::parse("Health that lasts").unwrap(),
        "To keep up with my kids",
    )
}

#[test]
fn a_created_aspiration_is_active_with_the_given_fields() {
    let id = LifeAspirationId::new();
    let a = LifeAspiration::create(
        id,
        Title::parse("Health that lasts").unwrap(),
        "To keep up with my kids",
    );
    assert_eq!(a.id(), id);
    assert_eq!(a.title().as_str(), "Health that lasts");
    assert_eq!(a.why(), "To keep up with my kids");
    assert_eq!(a.activity(), Activity::Active);
}

#[test]
fn a_restored_aspiration_keeps_its_stored_activity() {
    let a = LifeAspiration::restore(
        LifeAspirationId::new(),
        Title::parse("Health that lasts").unwrap(),
        "",
        Activity::Inactive,
    );
    assert_eq!(a.activity(), Activity::Inactive);
}

#[test]
fn the_why_is_trimmed() {
    let a = LifeAspiration::create(
        LifeAspirationId::new(),
        Title::parse("Health that lasts").unwrap(),
        "  To keep up with my kids \n",
    );
    assert_eq!(a.why(), "To keep up with my kids");
}

#[test]
fn the_why_may_be_empty() {
    let a = LifeAspiration::create(
        LifeAspirationId::new(),
        Title::parse("Health that lasts").unwrap(),
        "   ",
    );
    assert_eq!(a.why(), "");
}

#[test]
fn deactivating_makes_the_aspiration_inactive() {
    let mut a = health();
    a.deactivate();
    assert_eq!(a.activity(), Activity::Inactive);
}

#[test]
fn activating_an_inactive_aspiration_makes_it_active() {
    let mut a = health();
    a.deactivate();
    a.activate();
    assert_eq!(a.activity(), Activity::Active);
}

#[test]
fn activating_or_deactivating_twice_keeps_the_same_activity() {
    let mut a = health();
    a.activate();
    a.activate();
    assert_eq!(a.activity(), Activity::Active);
    a.deactivate();
    a.deactivate();
    assert_eq!(a.activity(), Activity::Inactive);
}

#[test]
fn a_retry_after_deactivation_matches_the_creation() {
    let mut stored = health();
    let retry = stored.clone();
    stored.deactivate();
    assert!(stored.matches_creation(&retry));
}

#[test]
fn a_create_that_differs_in_any_creation_field_does_not_match() {
    let stored = health();
    let with = |title: &str, why: &str| {
        LifeAspiration::create(stored.id(), Title::parse(title).unwrap(), why)
    };
    for other in [
        with("Health that lasts long", "To keep up with my kids"),
        with("Health that lasts", "To keep up"),
        health(),
    ] {
        assert!(!stored.matches_creation(&other), "{other:?}");
    }
}
