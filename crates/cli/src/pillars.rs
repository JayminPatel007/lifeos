use clap::{ArgGroup, Args, Subcommand};
use domain::PillarText;
use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::error::Error;
use crate::long_text::LongText;
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::version;
use crate::view::{Answer, View};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum PillarsCommand {
    /// Show your Purpose and your Pillars
    Show,
    /// Change your Purpose, your Pillars, or both
    ///
    /// What you do not name stays as it is.
    Edit(PillarsEdit),
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(skip)]
#[command(group = ArgGroup::new("text").args(["purpose", "purpose_file"]))]
#[command(group = ArgGroup::new("fields")
    .args(["purpose", "purpose_file", "pillars", "no_pillars"])
    .required(true)
    .multiple(true))]
pub struct PillarsEdit {
    /// Your Purpose, in quotes. '' clears it
    #[arg(long, value_name = "TEXT", value_parser = LongText::typed)]
    #[arg(allow_hyphen_values = true)]
    purpose: Option<LongText>,
    /// A file with your Purpose, or - for stdin
    #[arg(long, value_name = "PATH", value_parser = LongText::file)]
    #[arg(allow_hyphen_values = true)]
    purpose_file: Option<LongText>,
    /// Add the text as a paragraph after the Purpose that is there
    #[arg(long, requires = "text")]
    append: bool,
    /// A Pillar. Repeat it for each, up to 6. Together they replace the ones there
    #[arg(long = "pillar", value_name = "TEXT", value_parser = PillarText::parse)]
    pillars: Vec<PillarText>,
    /// Remove every Pillar
    #[arg(long, conflicts_with = "pillars")]
    no_pillars: bool,
    /// Save only if they still have this version, from `lifeos pillars show --json`
    #[arg(long, value_name = "N")]
    if_version: Option<i64>,
}

impl PillarsCommand {
    pub async fn run(self, server: &Server) -> Result<Answer, Error> {
        match self {
            PillarsCommand::Show => {
                let stored = read(server).await?;
                Ok(PillarsView::new(false, stored).into())
            }
            PillarsCommand::Edit(edit) => edit.save(server).await,
        }
    }
}

impl PillarsEdit {
    async fn save(self, server: &Server) -> Result<Answer, Error> {
        let text = self.purpose.or(self.purpose_file);
        let text = text.map(LongText::read).transpose()?;
        let stored = read(server).await?;
        version::check(stored.version, self.if_version)?;
        let request = pb::SetPillarsRequest {
            purpose: match text {
                Some(text) => LongText::over(text, &stored.purpose, self.append),
                None => stored.purpose,
            },
            pillars: if self.no_pillars || !self.pillars.is_empty() {
                (self.pillars.iter())
                    .map(|pillar| pillar.as_str().to_owned())
                    .collect()
            } else {
                stored.pillars
            },
            expected_version: stored.version,
        };
        let reply = server.call(server.alignment().set_pillars(request)).await?;
        let saved = reply.pillars_and_purpose.ok_or_else(no_pillars)?;
        Ok(PillarsView::new(true, saved).into())
    }
}

async fn read(server: &Server) -> Result<pb::PillarsAndPurpose, Error> {
    let reply = server
        .call(server.alignment().get_pillars(pb::GetPillarsRequest {}))
        .await?;
    reply.pillars_and_purpose.ok_or_else(no_pillars)
}

fn no_pillars() -> Error {
    Error::unreadable("an answer without the Pillars and Purpose")
}

#[derive(Debug, Serialize)]
struct PillarsView {
    #[serde(skip)]
    saved: bool,
    pillars_and_purpose: PillarsAndPurpose,
}

#[derive(Debug, Serialize)]
struct PillarsAndPurpose {
    purpose: String,
    /// In the order they were saved.
    pillars: Vec<String>,
    version: i64,
}

impl PillarsView {
    fn new(saved: bool, stored: pb::PillarsAndPurpose) -> Self {
        PillarsView {
            saved,
            pillars_and_purpose: PillarsAndPurpose {
                purpose: stored.purpose,
                pillars: stored.pillars,
                version: stored.version,
            },
        }
    }
}

impl View for PillarsView {
    fn text(&self) -> String {
        let PillarsAndPurpose {
            purpose, pillars, ..
        } = &self.pillars_and_purpose;
        let mut text = String::new();
        if self.saved {
            text += "Saved.\n\n";
        }
        if purpose.is_empty() {
            text += "No Purpose.\n";
        } else {
            text += &format!("Purpose\n{}\n", Paragraphs(purpose));
        }
        if pillars.is_empty() {
            text += "\nNo Pillars.\n";
        } else {
            text += &format!("\nPillars ({})\n", pillars.len());
            for pillar in pillars {
                text += &format!("  {}\n", OneLine(pillar));
            }
        }
        text
    }
}
