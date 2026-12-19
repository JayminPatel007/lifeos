use domain::ActionId;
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
