//! Reflections, notes, and bodies: `--<field> <text>` or
//! `--<field>-file <path>`, with `--append` to add to what is there.

use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use crate::error::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LongText {
    Typed(String),
    File(PathBuf),
    Stdin,
}

impl LongText {
    /// Takes a text that starts with `-`, such as a list. One that looks like
    /// a flag is more likely a forgotten text. The argument needs
    /// `allow_hyphen_values`.
    pub fn typed(raw: &str) -> Result<Self, String> {
        let is_flag = raw
            .strip_prefix("--")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()));
        if is_flag {
            return Err(
                "put the text right after this flag. Give a text that starts with -- \
                        in a file"
                    .to_owned(),
            );
        }
        Ok(LongText::Typed(raw.to_owned()))
    }

    pub fn file(raw: &str) -> Result<Self, String> {
        Ok(match raw {
            "" => return Err("name a file, or - for stdin".to_owned()),
            "-" => LongText::Stdin,
            path => LongText::File(path.into()),
        })
    }

    /// The text as it is written. A blank file is a mistake, such as a
    /// program before a pipe that failed, and must not clear anything.
    pub fn read(self) -> Result<String, Error> {
        let (name, read) = match self {
            LongText::Typed(text) => return Ok(text),
            LongText::File(path) => (path.display().to_string(), fs::read_to_string(&path)),
            LongText::Stdin => {
                let mut text = String::new();
                let read = io::stdin().read_to_string(&mut text);
                ("stdin".to_owned(), read.map(|_| text))
            }
        };
        let text = read.map_err(|e| Error::usage(format!("cannot read {name}: {e}")))?;
        if text.trim().is_empty() {
            return Err(Error::usage(format!(
                "{name} is empty. To clear a text, give '' in place of a file"
            )));
        }
        Ok(text)
    }

    /// What to store: this text, or with `append` the stored one and this as
    /// a paragraph after it.
    pub fn over(new: String, stored: &str, append: bool) -> String {
        let stored = stored.trim_end();
        if append && !stored.is_empty() {
            format!("{stored}\n\n{new}")
        } else {
            new
        }
    }
}

/// A text that is the last word of a command, or in a file.
#[derive(Debug, PartialEq, Eq, clap::Args)]
#[group(required = true, multiple = false)]
pub struct TextOrFile {
    /// The text, in quotes. '' means no text
    #[arg(allow_hyphen_values = true, value_parser = LongText::typed)]
    text: Option<LongText>,
    /// A file with the text, or - for stdin
    #[arg(long, value_name = "PATH", allow_hyphen_values = true, value_parser = LongText::file)]
    file: Option<LongText>,
}

impl TextOrFile {
    pub fn read(self) -> Result<String, Error> {
        (self.text.or(self.file)).map_or_else(|| Ok(String::new()), LongText::read)
    }
}

/// Defines `$name`, with the arguments `--<field>` and `--<field>-file`, to
/// flatten into a command. Its name is also that of its group.
macro_rules! long_text_args {
    ($name:ident, $field:ident, $field_file:ident) => {
        #[derive(Debug, PartialEq, Eq, clap::Args)]
        #[group(multiple = false)]
        pub struct $name {
            /// The text, in quotes. '' means no text
            #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
            #[arg(value_parser = $crate::long_text::LongText::typed)]
            $field: Option<$crate::long_text::LongText>,
            /// A file with the text, or - for stdin
            #[arg(long, value_name = "PATH", allow_hyphen_values = true)]
            #[arg(value_parser = $crate::long_text::LongText::file)]
            $field_file: Option<$crate::long_text::LongText>,
        }

        impl $name {
            pub fn read(self) -> Result<Option<String>, $crate::error::Error> {
                (self.$field.or(self.$field_file))
                    .map($crate::long_text::LongText::read)
                    .transpose()
            }
        }
    };
}
pub(crate) use long_text_args;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_text_can_start_with_a_dash_but_not_look_like_a_flag() {
        for text in ["- slept well", "-5 degrees", "---", "-- so it goes", ""] {
            assert_eq!(LongText::typed(text), Ok(LongText::Typed(text.into())));
        }
        assert!(LongText::typed("--append").is_err());
    }

    #[test]
    fn append_adds_a_paragraph() {
        let append = |stored| LongText::over("Slept well.".into(), stored, true);

        assert_eq!(append("Ran.\n"), "Ran.\n\nSlept well.");
        assert_eq!(append(""), "Slept well.");
        assert_eq!(LongText::over("New".into(), "Old", false), "New");
    }
}
