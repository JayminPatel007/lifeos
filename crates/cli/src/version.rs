//! Two writers at once. The server refuses a save that names an old version.

use crate::error::Error;

const RETRIES: usize = 3;

/// Refuses when `--if-version` names another version than the stored one.
pub fn check(stored: i64, if_version: Option<i64>) -> Result<(), Error> {
    match if_version {
        Some(read) if read != stored => Err(Error::stale()),
        _ => Ok(()),
    }
}

/// Runs a change to one member of a set, such as a star, which reads and then
/// saves. It is safe to make again on what another writer saved meanwhile. A
/// change that replaces text is not, so it never comes here.
pub async fn retry_when_stale<T>(
    mut read_and_save: impl AsyncFnMut() -> Result<T, Error>,
) -> Result<T, Error> {
    for _ in 0..RETRIES {
        match read_and_save().await {
            Err(e) if e.is_stale() => {}
            result => return result,
        }
    }
    read_and_save().await
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn tries(stale: usize) -> (usize, Result<(), Error>) {
        let mut tries = 0;
        let result = retry_when_stale(async || {
            tries += 1;
            if tries <= stale {
                Err(Error::stale())
            } else {
                Ok(())
            }
        })
        .await;
        (tries, result)
    }

    #[tokio::test]
    async fn a_stale_change_is_made_again_at_most_3_times() {
        assert_eq!(tries(0).await, (1, Ok(())));
        assert_eq!(tries(3).await, (4, Ok(())));
        assert_eq!(tries(9).await, (4, Err(Error::stale())));
    }

    #[tokio::test]
    async fn another_failure_is_not_tried_again() {
        let mut tries = 0;
        let result: Result<(), Error> = retry_when_stale(async || {
            tries += 1;
            Err(Error::usage("no"))
        })
        .await;

        assert_eq!((tries, result), (1, Err(Error::usage("no"))));
    }
}
