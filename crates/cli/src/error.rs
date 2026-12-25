use std::error::Error as _;

use chrono::NaiveDate;
use domain::{ActionId, DailyEntry};
use serde_json::json;
use tonic::{Code, Status};
use uuid::Uuid;

use crate::target::Target;
use crate::text::OneLine;
use crate::view::Titled;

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
    /// The day has as many success Actions as it can. `stars` are those, and
    /// `unstar` is the command that makes room.
    #[error(
        "a day has up to {} success Actions, and {date} has {}. Take the star from one of them \
         first, with `{unstar}`",
        DailyEntry::MAX_SUCCESS,
        quoted(stars)
    )]
    StarsTaken {
        date: NaiveDate,
        stars: Vec<Titled>,
        unstar: String,
    },
    /// More than one id has the start that was typed. `matches` are the
    /// first of them, and `more` says whether there are others.
    #[error(
        "more than one {thing} has an id that starts with {start}: {}{}. Type more of the id",
        quoted(matches),
        if *more { ", and others" } else { "" }
    )]
    Ambiguous {
        thing: &'static str,
        start: String,
        matches: Vec<Titled>,
        more: bool,
    },
    #[error("{0}")]
    Internal(String),
    /// A create that may have landed all the same. `thing` is what it makes,
    /// such as "Action".
    #[error(
        "{cause} The {thing} may or may not have been added. Run the same command again with \
         --id {id} and the same fields, and it is added once"
    )]
    CreateUnknown {
        thing: &'static str,
        id: Uuid,
        cause: Box<Error>,
    },
    /// The Action is there, and a later call of the same add failed.
    #[error(
        "The Action was added with the id {id}, but not all of its details are set: {cause} \
         To finish it, run the command again with --id {id}, corrected if need be"
    )]
    HalfAdded { id: Uuid, cause: Box<Error> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotFound,
    Conflict,
    Invalid,
    NotAllowed,
    /// It changed after it was read.
    Stale,
    /// The user said no on the screen.
    Cancelled,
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
            Code::Aborted => return Self::stale(),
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

    /// For what the server has no call to fetch by its id. `command` lists it.
    pub fn not_found(thing: &str, id: &str, command: &str) -> Self {
        Error::Refused {
            refusal: Refusal::NotFound,
            message: format!("no {thing} has id {id}. `lifeos {command} list` lists them"),
        }
    }

    pub fn no_id_starts_with(thing: &str, start: &str, command: &str) -> Self {
        Error::Refused {
            refusal: Refusal::NotFound,
            message: format!(
                "no {thing} has an id that starts with {start}. `lifeos {command} list` lists them"
            ),
        }
    }

    pub fn stale() -> Self {
        Error::Refused {
            refusal: Refusal::Stale,
            message: "it changed after you read it, so nothing was saved. Read it again, and \
                      make your change to what it says now"
                .to_owned(),
        }
    }

    pub fn is_stale(&self) -> bool {
        matches!(
            self,
            Error::Refused {
                refusal: Refusal::Stale,
                ..
            }
        )
    }

    pub fn is_invalid(&self) -> bool {
        matches!(
            self,
            Error::Refused {
                refusal: Refusal::Invalid,
                ..
            }
        )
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

    /// The failure of a create. Only a refusal says that nothing landed.
    pub fn of_create(self, thing: &'static str, id: impl Into<Uuid>) -> Self {
        match self {
            Error::Unreachable(_) | Error::Internal(_) => Error::CreateUnknown {
                thing,
                id: id.into(),
                cause: Box::new(self),
            },
            _ => self,
        }
    }

    pub fn after_add(self, id: ActionId) -> Self {
        Error::HalfAdded {
            id: id.into(),
            cause: Box::new(self),
        }
    }

    /// Whether it is sure that nothing changed.
    pub fn changed_nothing(&self) -> bool {
        match self {
            Error::Usage { .. }
            | Error::Refused { .. }
            | Error::StarsTaken { .. }
            | Error::Ambiguous { .. } => true,
            Error::Unreachable(_)
            | Error::Internal(_)
            | Error::CreateUnknown { .. }
            | Error::HalfAdded { .. } => false,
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
                Refusal::Stale => "stale",
                Refusal::Cancelled => "cancelled",
            },
            Error::StarsTaken { .. } => "invalid",
            Error::Ambiguous { .. } => "ambiguous",
            Error::Internal(_) => "internal",
            Error::CreateUnknown { cause, .. } | Error::HalfAdded { cause, .. } => cause.code(),
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Internal(_) => 1,
            Error::Usage { .. } => 2,
            Error::Unreachable(_) => 3,
            Error::Refused { .. } | Error::StarsTaken { .. } | Error::Ambiguous { .. } => 4,
            Error::CreateUnknown { cause, .. } | Error::HalfAdded { cause, .. } => {
                cause.exit_code()
            }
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
        match self {
            Error::CreateUnknown {
                thing: "Action",
                id,
                ..
            }
            | Error::HalfAdded { id, .. } => error["action_id"] = json!(id.to_string()),
            Error::CreateUnknown { id, .. } => error["id"] = json!(id.to_string()),
            Error::StarsTaken { stars, .. } => error["success"] = json!(stars),
            Error::Ambiguous { matches, .. } => error["matches"] = json!(matches),
            _ => {}
        }
        json!({ "error": error }).to_string()
    }
}

/// Such as `“Buy milk”, “Run”`.
fn quoted(things: &[Titled]) -> String {
    let quoted: Vec<_> = (things.iter())
        .map(|thing| format!("“{}”", OneLine(&thing.title)))
        .collect();
    quoted.join(", ")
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
            (Status::aborted("no"), "stale", 4),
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
        let of_add = |status| Error::from_status(&status, Target::Dev).of_create("Action", id);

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
