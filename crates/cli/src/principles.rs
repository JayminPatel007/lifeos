use clap::Subcommand;
use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::error::Error;
use crate::long_text::LongText;
use crate::server::Server;
use crate::text::Paragraphs;
use crate::version;
use crate::view::{Answer, View};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum PrinciplesCommand {
    /// Show your Guiding Principles
    Show,
    /// Write your Guiding Principles, over what is there or after it
    Edit {
        /// The text in Markdown, in quotes. '' clears the page
        #[arg(long, value_name = "TEXT", value_parser = LongText::typed)]
        #[arg(allow_hyphen_values = true, required_unless_present = "text_file")]
        text: Option<LongText>,
        /// A file with the text, or - for stdin
        #[arg(long, value_name = "PATH", value_parser = LongText::file)]
        #[arg(allow_hyphen_values = true, conflicts_with = "text")]
        text_file: Option<LongText>,
        /// Add the text as a paragraph after what is there
        #[arg(long)]
        append: bool,
        /// Save only if the page still has this version, from `lifeos principles show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

impl PrinciplesCommand {
    pub async fn run(self, server: &Server) -> Result<Answer, Error> {
        match self {
            PrinciplesCommand::Show => {
                let stored = read(server).await?;
                Ok(PrinciplesView::new(false, stored).into())
            }
            PrinciplesCommand::Edit {
                text,
                text_file,
                append,
                if_version,
            } => {
                let text =
                    (text.or(text_file)).map_or_else(|| Ok(String::new()), LongText::read)?;
                let stored = read(server).await?;
                version::check(stored.version, if_version)?;
                let request = pb::SetGuidingPrinciplesRequest {
                    text: LongText::over(text, &stored.text, append),
                    expected_version: stored.version,
                };
                let reply = server
                    .call(server.alignment().set_guiding_principles(request))
                    .await?;
                let saved = reply.guiding_principles.ok_or_else(no_page)?;
                Ok(PrinciplesView::new(true, saved).into())
            }
        }
    }
}

async fn read(server: &Server) -> Result<pb::GuidingPrinciples, Error> {
    let request = pb::GetGuidingPrinciplesRequest {};
    let reply = server
        .call(server.alignment().get_guiding_principles(request))
        .await?;
    reply.guiding_principles.ok_or_else(no_page)
}

fn no_page() -> Error {
    Error::unreadable("an answer without the Guiding Principles")
}

#[derive(Debug, Serialize)]
struct PrinciplesView {
    #[serde(skip)]
    saved: bool,
    guiding_principles: GuidingPrinciples,
}

#[derive(Debug, Serialize)]
struct GuidingPrinciples {
    text: String,
    version: i64,
}

impl PrinciplesView {
    fn new(saved: bool, stored: pb::GuidingPrinciples) -> Self {
        PrinciplesView {
            saved,
            guiding_principles: GuidingPrinciples {
                text: stored.text,
                version: stored.version,
            },
        }
    }
}

impl View for PrinciplesView {
    fn text(&self) -> String {
        let saved = if self.saved { "Saved.\n\n" } else { "" };
        match self.guiding_principles.text.as_str() {
            "" => format!("{saved}No Guiding Principles.\n"),
            text => format!("{saved}{}\n", Paragraphs(text)),
        }
    }
}
