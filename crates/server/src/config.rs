use std::env::{self, VarError};
use std::fmt;
use std::net::SocketAddr;

use sqlx::postgres::PgConnectOptions;

pub enum Command {
    Migrate,
    /// With `until_stdin_closes`, the server also stops when whoever holds the
    /// other end of its stdin does, however that one ended.
    Serve {
        addr: SocketAddr,
        until_stdin_closes: bool,
    },
}

pub struct Config {
    pub database: PgConnectOptions,
}

#[derive(Debug)]
pub enum ConfigError {
    Usage,
    InvalidAddr { value: String, reason: String },
    MissingDatabaseUrl,
    InvalidDatabaseUrl(String),
}

impl Command {
    pub fn parse(args: &[String]) -> Result<Self, ConfigError> {
        match args {
            [cmd] if cmd == "migrate" => Ok(Command::Migrate),
            [cmd, flag, value, rest @ ..]
                if cmd == "serve"
                    && flag == "--addr"
                    && (rest.is_empty() || rest == ["--until-stdin-closes"]) =>
            {
                let addr = value.parse().map_err(|e: std::net::AddrParseError| {
                    ConfigError::InvalidAddr {
                        value: value.clone(),
                        reason: e.to_string(),
                    }
                })?;
                Ok(Command::Serve {
                    addr,
                    until_stdin_closes: !rest.is_empty(),
                })
            }
            _ => Err(ConfigError::Usage),
        }
    }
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
            ConfigError::Usage => f.write_str(
                "usage: server migrate | server serve --addr <ip:port> [--until-stdin-closes]",
            ),
            ConfigError::InvalidAddr { value, reason } => write!(
                f,
                "--addr {value:?} is not an IP address and port such as 127.0.0.1:50051: {reason}"
            ),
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
