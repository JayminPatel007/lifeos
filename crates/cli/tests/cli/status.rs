use serde_json::json;

use crate::rig::{LifeOs, lifeos};

#[tokio::test]
async fn status_tells_both_versions() {
    let life = LifeOs::start().await;

    assert_eq!(
        life.json(&["status"]),
        json!({ "schema_version": 1, "server_version": "dev", "cli_version": "dev", "db_ok": true })
    );

    let text = life.run(&["status"]);
    assert_eq!(text.exit, 0);
    assert_eq!(
        text.stdout,
        "LifeOS is running, and its database answers.\nServer version: dev\nCLI version:    dev\n"
    );
}

#[tokio::test]
async fn status_is_unreachable_when_the_database_is_gone() {
    let server = LifeOs::start().await.lose_database();

    let run = lifeos(&["status", "--json", "--server", &server.addr.to_string()]);

    assert_eq!(run.exit, 3);
    let error = run.error();
    assert_eq!(error["code"], "unreachable");
    assert!(
        error["message"].as_str().unwrap().contains("database"),
        "{error}"
    );
}
