use std::env::{self, VarError};
use std::fmt;

use sqlx::postgres::PgConnectOptions;

pub struct Config {
    pub database: PgConnectOptions,
}

#[derive(Debug)]
pub enum ConfigError {
    MissingDatabaseUrl,
    InvalidDatabaseUrl(String),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let url = match env::var("DATABASE_URL") {
            Ok(url) => url,
            Err(VarError::NotPresent) => return Err(ConfigError::MissingDatabaseUrl),
            Err(VarError::NotUnicode(_)) => {
                return Err(ConfigError::InvalidDatabaseUrl("not valid UTF-8".into()));
            }
        };
        if !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
            return Err(ConfigError::InvalidDatabaseUrl(
                "it must start with postgres:// or postgresql://".into(),
            ));
        }
        let database = url
            .parse()
            .map_err(|e: sqlx::Error| ConfigError::InvalidDatabaseUrl(e.to_string()))?;
        Ok(Config { database })
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::MissingDatabaseUrl => write!(
                f,
                "DATABASE_URL is not set. For the compose database use \
                 postgres://lifeos:lifeos@127.0.0.1:55432/lifeos"
            ),
            ConfigError::InvalidDatabaseUrl(reason) => {
                write!(f, "DATABASE_URL is not a valid Postgres URL: {reason}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}
