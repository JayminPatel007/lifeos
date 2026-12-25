use domain::{GuidingPrinciples, GuidingPrinciplesError, GuidingPrinciplesRepository};

/// Reads and rewrites the one page of Guiding Principles.
pub struct GuidingPrinciplesPage<R> {
    pages: R,
}

#[derive(Debug, thiserror::Error)]
pub enum PageError {
    #[error(transparent)]
    Text(#[from] GuidingPrinciplesError),
    #[error("the Guiding Principles changed since version {0}")]
    Stale(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: GuidingPrinciplesRepository> GuidingPrinciplesPage<R> {
    pub fn new(pages: R) -> Self {
        GuidingPrinciplesPage { pages }
    }

    pub async fn read(&self) -> Result<GuidingPrinciples, PageError> {
        self.pages.get().await.map_err(storage)
    }

    /// Replaces the text read at `expected`. The text is checked before the
    /// version, like the Pillars. A save equal to the stored text returns it
    /// without a write.
    pub async fn rewrite(&self, text: &str, expected: i64) -> Result<GuidingPrinciples, PageError> {
        let mut page = self.read().await?;
        let loaded = page.version();
        page.rewrite(text)?;
        if loaded != expected {
            return Err(PageError::Stale(expected));
        }
        if page.version() != loaded && !self.pages.save(&page, loaded).await.map_err(storage)? {
            return Err(PageError::Stale(expected));
        }
        Ok(page)
    }
}

fn storage(e: impl std::error::Error + Send + Sync + 'static) -> PageError {
    PageError::Storage(Box::new(e))
}
