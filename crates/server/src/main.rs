mod app {
    pub mod alignment;
    pub mod annual_reviews;
    pub mod cycles;
    pub mod duo_cycles;
    pub mod focus;
    pub mod guiding_principles;
    pub mod knowledge;
    pub mod neurobits;
    pub mod notables;
    pub mod people;
    pub mod planning;
    pub mod search;
    pub mod trackers;
    pub mod weekly_reviews;
}
mod config;
mod db {
    pub mod actions;
    pub mod alignment;
    pub mod annual_reviews;
    pub mod branches;
    pub mod cycles;
    pub mod duo_cycle_reviews;
    pub mod duo_cycles;
    pub mod guiding_principles;
    pub mod knowledge;
    pub mod neurobits;
    pub mod notables;
    pub mod people;
    pub mod search;
    pub mod trackers;
    pub mod weekly_reviews;
}
mod grpc;
mod migrate;

use std::process::ExitCode;
use std::time::Duration;

use config::{Command, Config};
use sqlx::postgres::PgPoolOptions;

/// How long Ping waits for a database connection before it reports `db_ok = false`.
const DB_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(3);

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
    let command = Command::parse(&args)?;
    let config = Config::from_env()?;
    match command {
        Command::Migrate => run_migrate(&config).await,
        Command::Serve {
            addr,
            until_stdin_closes,
        } => {
            if until_stdin_closes {
                std::thread::spawn(exit_when_stdin_closes);
            }
            migrate::run(&config.database).await?;
            let pool = PgPoolOptions::new()
                .acquire_timeout(DB_ACQUIRE_TIMEOUT)
                .connect_lazy_with(config.database);
            grpc::serve(addr, pool).await
        }
    }
}

fn exit_when_stdin_closes() {
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    std::process::exit(0);
}

async fn run_migrate(config: &Config) -> Result<(), Box<dyn std::error::Error>> {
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
