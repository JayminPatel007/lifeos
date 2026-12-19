/// One Pillar: a core value written as a word or a short phrase.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PillarText(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PillarTextError {
    #[error("a Pillar is required")]
    Empty,
    #[error("a Pillar is longer than {} characters", PillarText::MAX_CHARS)]
    TooLong,
}

impl PillarText {
    pub const MAX_CHARS: usize = 60;

    /// Trims surrounding whitespace, then checks the length in characters, not bytes.
    pub fn parse(raw: &str) -> Result<Self, PillarTextError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PillarTextError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(PillarTextError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PillarsError {
    #[error("more than {} Pillars", PillarsAndPurpose::MAX_PILLARS)]
    TooMany,
    /// `index` is the later of the two Pillars that match, counted from 0.
    #[error("Pillar {} repeats an earlier Pillar", .index + 1)]
    Duplicate { index: usize },
}

/// Your Purpose and your Pillars. There is one for the whole app, and you
/// save it as a whole. `version` counts the saves that changed something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PillarsAndPurpose {
    purpose: String,
    pillars: Vec<PillarText>,
    version: i64,
}

impl PillarsAndPurpose {
    pub const MAX_PILLARS: usize = 6;
    /// PPV Pro suggests two to six Pillars. Fewer is allowed, with a hint.
    pub const SUGGESTED_MIN_PILLARS: usize = 2;

    /// A new install: no Purpose, no Pillars, never saved.
    pub fn empty() -> Self {
        Self {
            purpose: String::new(),
            pillars: Vec::new(),
            version: 0,
        }
    }

    /// The Purpose is free text. It is trimmed and may be empty.
    pub fn restore(
        purpose: &str,
        pillars: Vec<PillarText>,
        version: i64,
    ) -> Result<Self, PillarsError> {
        check(&pillars)?;
        Ok(Self {
            purpose: purpose.trim().to_owned(),
            pillars,
            version,
        })
    }

    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    /// In the order you wrote them.
    pub fn pillars(&self) -> &[PillarText] {
        &self.pillars
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// Replaces the Purpose and the Pillars together. The version goes up by
    /// one only when something changed, so saving the same set again is a no-op.
    pub fn replace(&mut self, purpose: &str, pillars: Vec<PillarText>) -> Result<(), PillarsError> {
        check(&pillars)?;
        let purpose = purpose.trim();
        if self.purpose != purpose || self.pillars != pillars {
            self.purpose = purpose.to_owned();
            self.pillars = pillars;
            self.version += 1;
        }
        Ok(())
    }

    pub fn needs_more_pillars(&self) -> bool {
        self.pillars.len() < Self::SUGGESTED_MIN_PILLARS
    }
}

/// At most `MAX_PILLARS`, and no two equal when case is ignored.
fn check(pillars: &[PillarText]) -> Result<(), PillarsError> {
    if pillars.len() > PillarsAndPurpose::MAX_PILLARS {
        return Err(PillarsError::TooMany);
    }
    let folded: Vec<String> = pillars.iter().map(|p| p.0.to_lowercase()).collect();
    for (index, pillar) in folded.iter().enumerate() {
        if folded[..index].contains(pillar) {
            return Err(PillarsError::Duplicate { index });
        }
    }
    Ok(())
}
