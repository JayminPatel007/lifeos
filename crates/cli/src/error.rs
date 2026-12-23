use std::error::Error as _;

use domain::ActionId;
use serde_json::json;
use tonic::{Code, Status};
use uuid::Uuid;

use crate::target::Target;

/// Why a command failed. This is the one place that gives each failure its
/// `code` and its exit status.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The arguments are wrong, and no call was made. `help` says how to use
    /// the command.
    #[error("{message}")]
    Usage {
        message: String,
        help: Option<String>,
    },
    /// No connection, no answer in time, or no database behind the server.
    #[error("{0}")]
    Unreachable(String),
    /// The server said no, in its own words.
    #[error("{message}")]
    Refused { refusal: Refusal, message: String },
    #[error("{0}")]
    Internal(String),
    /// An add that may have landed all the same.
    #[error(
        "{cause} The Action may or may not have been added. Run the same command again with \
         --id {} and the same fields, and it is added once",
        Uuid::from(*.id)
    )]
    AddUnknown { id: ActionId, cause: Box<Error> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotFound,
    Conflict,
    Invalid,
    NotAllowed,
}

impl Error {
    pub fn usage(message: impl Into<String>) -> Self {
        Error::Usage {
            message: message.into(),
            help: None,
        }
    }

    /// A status with a source comes from the connection, not from the server.
    pub fn from_status(status: &Status, target: Target) -> Self {
        let refusal = match status.code() {
            _ if status.source().is_some() => return Self::no_connection(target),
            Code::Unavailable | Code::DeadlineExceeded | Code::Cancelled => {
                return Self::no_connection(target);
            }
            Code::NotFound => Refusal::NotFound,
            Code::AlreadyExists => Refusal::Conflict,
            Code::InvalidArgument => Refusal::Invalid,
            Code::FailedPrecondition => Refusal::NotAllowed,
            code => {
                return Error::Internal(format!(
                    "the server failed: {}.",
                    match status.message() {
                        "" => code.description(),
                        message => message,
                    }
                ));
            }
        };
        Error::Refused {
            refusal,
            message: status.message().to_owned(),
        }
    }

    fn no_connection(target: Target) -> Self {
        Error::Unreachable(format!(
            "cannot reach LifeOS at {}. {}",
            target.addr(),
            target.hint()
        ))
    }

    /// The server sent something that this version of the CLI cannot read.
    pub fn unreadable(what: &str) -> Self {
        Error::Internal(format!(
            "the server sent {what}. Its version may differ from this one."
        ))
    }

    /// The failure of an add of `id`. Only a refusal says that nothing landed.
    pub fn of_add(self, id: ActionId) -> Self {
        match self {
            Error::Unreachable(_) | Error::Internal(_) => Error::AddUnknown {
                id,
                cause: Box::new(self),
            },
            Error::Usage { .. } | Error::Refused { .. } | Error::AddUnknown { .. } => self,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Error::Usage { .. } => "usage",
            Error::Unreachable(_) => "unreachable",
            Error::Refused { refusal, .. } => match refusal {
                Refusal::NotFound => "not_found",
                Refusal::Conflict => "conflict",
                Refusal::Invalid => "invalid",
                Refusal::NotAllowed => "refused",
            },
            Error::Internal(_) => "internal",
            Error::AddUnknown { cause, .. } => cause.code(),
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Internal(_) => 1,
            Error::Usage { .. } => 2,
            Error::Unreachable(_) => 3,
            Error::Refused { .. } => 4,
            Error::AddUnknown { cause, .. } => cause.exit_code(),
        }
    }

    pub fn to_json(&self) -> String {
        let message = match self {
            // clap lays its messages out over several lines.
            Error::Usage { message, .. } => {
                message.split_whitespace().collect::<Vec<_>>().join(" ")
            }
            _ => self.to_string(),
        };
        let mut error = json!({ "code": self.code(), "message": message });
        if let Error::AddUnknown { id, .. } = self {
            error["action_id"] = json!(Uuid::from(*id).to_string());
        }
        json!({ "error": error }).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_status_has_its_code_and_exit() {
        for (status, code, exit) in [
            (Status::not_found("no"), "not_found", 4),
            (Status::already_exists("no"), "conflict", 4),
            (Status::invalid_argument("no"), "invalid", 4),
            (Status::failed_precondition("no"), "refused", 4),
            (Status::unavailable("no"), "unreachable", 3),
            (Status::deadline_exceeded("no"), "unreachable", 3),
            (Status::internal("no"), "internal", 1),
            (Status::unimplemented(""), "internal", 1),
        ] {
            let error = Error::from_status(&status, Target::Dev);

            assert_eq!((error.code(), error.exit_code()), (code, exit), "{status}");
        }
    }

    #[test]
    fn an_add_carries_its_id_unless_the_server_refused_it() {
        let id: ActionId = Uuid::from_u128(0x0198b1c2_7d3e_7a10_9c44_5a1f0e6b2d71).into();
        let of_add = |status| Error::from_status(&status, Target::Dev).of_add(id);

        for (status, code, exit) in [
            (Status::unavailable("no"), "unreachable", 3),
            (Status::internal("no"), "internal", 1),
        ] {
            let error = of_add(status);
            assert_eq!((error.code(), error.exit_code()), (code, exit));
            let json: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
            assert_eq!(
                json["error"]["action_id"],
                "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71"
            );
        }
        let refused = of_add(Status::already_exists("no"));
        assert!(!refused.to_json().contains("action_id"));
    }

    #[test]
    fn a_refusal_keeps_the_servers_words() {
        let status = Status::failed_precondition("a dropped Action cannot be moved");

        assert_eq!(
            Error::from_status(&status, Target::Dev).to_json(),
            r#"{"error":{"code":"refused","message":"a dropped Action cannot be moved"}}"#
        );
    }
}
