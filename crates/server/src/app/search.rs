use domain::{Found, IdKind, IdMatch, IdStart, SearchQuery, SearchRepository};

/// Enough to choose from. With more, a longer start is the better answer.
const MATCHES_SHOWN: usize = 10;

/// The search across the zones. Callers pass an already-parsed query.
pub struct Search<R> {
    entries: R,
}

impl<R: SearchRepository> Search<R> {
    pub fn new(entries: R) -> Self {
        Search { entries }
    }

    pub async fn find(&self, query: &SearchQuery) -> Result<Found, R::Error> {
        Ok(query.find(self.entries.entries().await?))
    }

    /// The first `MATCHES_SHOWN`, and whether there are others.
    pub async fn find_by_id_start(
        &self,
        kind: IdKind,
        start: IdStart,
    ) -> Result<(Vec<IdMatch>, bool), R::Error> {
        let mut matches = (self.entries)
            .starting_with(kind, start, MATCHES_SHOWN + 1)
            .await?;
        let more = matches.len() > MATCHES_SHOWN;
        matches.truncate(MATCHES_SHOWN);
        Ok((matches, more))
    }
}
