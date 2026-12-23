//! What the commands of Goals, Projects, and Routines share. One call lists
//! them all, and none fetches one of them by its id.

use proto::lifeos::v1 as pb;
use uuid::Uuid;

use crate::error::Error;
use crate::server::Server;

pub async fn read(server: &Server) -> Result<pb::ListAlignmentResponse, Error> {
    let request = pb::ListAlignmentRequest {};
    server
        .call(server.alignment().list_alignment(request))
        .await
}

/// `command` is the word for `thing` in a command, such as "goal".
pub fn find<T>(
    (thing, command): (&str, &str),
    id: impl Into<Uuid>,
    all: Vec<T>,
    id_of: impl Fn(&T) -> &str,
) -> Result<T, Error> {
    let id = id.into().to_string();
    all.into_iter()
        .find(|one| id_of(one) == id)
        .ok_or_else(|| Error::not_found(thing, &id, command))
}
