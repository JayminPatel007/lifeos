#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GuidingPrinciplesError {
    #[error(
        "the Guiding Principles are longer than {} characters",
        GuidingPrinciples::MAX_CHARS
    )]
    TooLong,
}

/// The page of what you live by, to read in the morning. There is one for the
/// whole app. It has a version of its own, so that a change to it never makes
/// an open edit of the Purpose and the Pillars stale, nor the other way round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuidingPrinciples {
    text: String,
    version: i64,
}

impl GuidingPrinciples {
    /// About eight pages, for a text that is meant to be one.
    pub const MAX_CHARS: usize = 20_000;

    /// `version` counts the saves that changed something. 0 is never saved.
    pub fn restore(text: &str, version: i64) -> Result<Self, GuidingPrinciplesError> {
        Ok(Self {
            text: parse(text)?,
            version,
        })
    }

    /// Plain text with its line breaks. It may be empty.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// The version goes up by one only when the text changed.
    pub fn rewrite(&mut self, text: &str) -> Result<(), GuidingPrinciplesError> {
        let text = parse(text)?;
        if self.text != text {
            self.text = text;
            self.version += 1;
        }
        Ok(())
    }
}

fn parse(raw: &str) -> Result<String, GuidingPrinciplesError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > GuidingPrinciples::MAX_CHARS {
        return Err(GuidingPrinciplesError::TooLong);
    }
    Ok(trimmed.to_owned())
}
