use domain::{ActionId, IdStart, NoIdStart};
use uuid::Uuid;

#[test]
fn an_id_round_trips_through_uuid() {
    let uuid = Uuid::parse_str("01890a5d-ac96-774b-bcce-b302099a8057").unwrap();
    assert_eq!(Uuid::from(ActionId::from(uuid)), uuid);
}

#[test]
fn new_ids_are_v7() {
    assert_eq!(Uuid::from(ActionId::new()).get_version_num(), 7);
}

#[test]
fn ids_sort_in_creation_order() {
    let ids: Vec<ActionId> = (0..100).map(|_| ActionId::new()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(sorted, ids);
}

#[test]
fn the_start_of_an_id_covers_the_ids_that_have_it() {
    for (raw, written, lowest, highest) in [
        (
            "0198",
            "0198",
            "01980000-0000-0000-0000-000000000000",
            "0198ffff-ffff-ffff-ffff-ffffffffffff",
        ),
        (
            "0198b1c2",
            "0198b1c2",
            "0198b1c2-0000-0000-0000-000000000000",
            "0198b1c2-ffff-ffff-ffff-ffffffffffff",
        ),
        (
            "0198B1C2-7",
            "0198b1c2-7",
            "0198b1c2-7000-0000-0000-000000000000",
            "0198b1c2-7fff-ffff-ffff-ffffffffffff",
        ),
        (
            "0198b1c27d3e",
            "0198b1c2-7d3e",
            "0198b1c2-7d3e-0000-0000-000000000000",
            "0198b1c2-7d3e-ffff-ffff-ffffffffffff",
        ),
        (
            "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
            "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
            "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
            "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
        ),
    ] {
        let start = IdStart::parse(raw).unwrap();

        assert_eq!(start.to_string(), written);
        assert_eq!(start.lowest().to_string(), lowest);
        assert_eq!(start.highest().to_string(), highest);
    }
}

#[test]
fn what_starts_no_id_is_refused() {
    for raw in [
        "",
        "019",
        "Buy milk",
        "01-98",
        "0198%",
        "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d711",
    ] {
        assert_eq!(IdStart::parse(raw), Err(NoIdStart), "{raw}");
    }
}
