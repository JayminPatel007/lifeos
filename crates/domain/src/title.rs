#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Title(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TitleError {
    #[error("Title is required")]
    Empty,
    #[error("Title is longer than {} characters", Title::MAX_CHARS)]
    TooLong,
}

impl Title {
    pub const MAX_CHARS: usize = 200;

    /// Trims surrounding whitespace, then checks the length in characters, not bytes.
    pub fn parse(raw: &str) -> Result<Self, TitleError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TitleError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(TitleError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
