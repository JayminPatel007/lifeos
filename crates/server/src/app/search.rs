use domain::{Found, SearchQuery, SearchRepository};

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
}
