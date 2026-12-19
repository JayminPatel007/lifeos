mod config;
mod migrate;

use std::process::ExitCode;

use config::Config;

const USAGE: &str = "usage: server migrate";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args != ["migrate"] {
        return Err(USAGE.into());
    }
    let config = Config::from_env()?;
    let outcome = migrate::run(&config.database).await?;
    for version in &outcome.applied_now {
        println!("applied migration {version}");
    }
    if outcome.applied_now.is_empty() {
        println!("no pending migrations");
    }
    match outcome.version {
        Some(version) => println!("database is at version {version}"),
        None => println!("database has no migrations"),
    }
    Ok(())
}
