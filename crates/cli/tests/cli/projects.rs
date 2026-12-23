use serde_json::json;

use crate::rig::LifeOs;

#[tokio::test]
async fn projects_lists_the_active_ones_by_title() {
    let life = LifeOs::start().await;
    assert_eq!(
        life.json(&["projects"]),
        json!({ "schema_version": 1, "projects": [] })
    );
    assert_eq!(life.run(&["projects"]).stdout, "No Active Projects.\n");

    let goal_id = life.create_goal().await;
    let shoes = life.create_project(&goal_id, "Find the right shoes").await;
    let base = life.create_project(&goal_id, "Build a base").await;

    assert_eq!(
        life.json(&["projects"]),
        json!({
            "schema_version": 1,
            "projects": [
                { "id": base, "title": "Build a base" },
                { "id": shoes, "title": "Find the right shoes" },
            ],
        })
    );
    assert_eq!(
        life.run(&["projects"]).stdout,
        format!("{base}  Build a base\n{shoes}  Find the right shoes\n")
    );
}
