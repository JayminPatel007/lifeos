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
