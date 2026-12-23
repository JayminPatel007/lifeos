use crate::error::Error;

/// The word for each value of an enum in proto/, in arguments and in JSON.
pub struct Words<T: 'static>(pub &'static [(&'static str, T)]);

impl<T: Copy + PartialEq + TryFrom<i32>> Words<T> {
    pub fn parse(&self, raw: &str) -> Result<T, String> {
        let found = self
            .0
            .iter()
            .find(|(word, _)| word.eq_ignore_ascii_case(raw));
        found.map(|(_, value)| *value).ok_or_else(|| {
            let words: Vec<_> = self.0.iter().map(|(word, _)| *word).collect();
            format!("use one of {}", words.join(", "))
        })
    }

    pub fn of(&self, raw: i32) -> Result<&'static str, Error> {
        T::try_from(raw)
            .ok()
            .and_then(|value| self.0.iter().find(|(_, other)| *other == value))
            .map(|(word, _)| *word)
            .ok_or_else(|| Error::unreadable("a value that this version has no word for"))
    }
}
