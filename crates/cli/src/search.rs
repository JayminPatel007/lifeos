//! `lifeos search`, for what you half remember. It finds what the search
//! field of the app finds, in the same order.

use std::collections::HashMap;

use proto::lifeos::v1 as pb;
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::error::Error;
use crate::server::Server;
use crate::text::OneLine;
use crate::view::{Answer, View, titled};
use crate::{interaction, neurobit, person};

/// How much of a text an excerpt has before what was found, and in all.
const LEAD_CHARS: usize = 40;
const EXCERPT_CHARS: usize = 160;

/// Words that all have to be there, in any order, whatever their case and accents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    text: String,
    /// Folded, and at least one.
    words: Vec<String>,
}

impl Query {
    pub fn parse(raw: &str) -> Result<Self, String> {
        // A word of accents alone folds to nothing, which is everywhere.
        let words: Vec<_> = (raw.split_whitespace().map(fold))
            .filter(|word| !word.is_empty())
            .collect();
        if words.is_empty() {
            return Err("give a word to look for".to_owned());
        }
        Ok(Query {
            text: raw.trim().to_owned(),
            words,
        })
    }

    pub async fn run(self, server: &Server) -> Result<Answer, Error> {
        let mut knowledge = server.knowledge();
        let (topics, neurobits, people, interactions) = tokio::try_join!(
            server.call(knowledge.list_topics(pb::ListTopicsRequest {})),
            neurobit::list(server, None, None),
            person::list(server),
            interaction::since(server, None),
        )?;
        let hits = self.find(Knowledge {
            topics: (topics.topics.into_iter())
                .filter_map(|summary| summary.topic)
                .collect(),
            neurobits,
            people: (people.into_iter())
                .filter_map(|summary| summary.person)
                .collect(),
            interactions,
        })?;
        Ok(HitsView {
            query: self.text,
            hits,
        }
        .into())
    }

    /// Those with every word in the title first. Then Topics, NeuroBits,
    /// People, and interactions, newest first.
    fn find(&self, knowledge: Knowledge) -> Result<Vec<Hit>, Error> {
        let Knowledge {
            topics,
            neurobits,
            people,
            mut interactions,
        } = knowledge;
        let names: HashMap<_, _> = (people.iter())
            .map(|person| (person.id.clone(), person.name.clone()))
            .collect();
        let mut hits = Vec::new();
        for topic in topics {
            hits.extend(self.hit(Kind::Topic, topic.id, topic.title, &[&topic.description]));
        }
        for bit in neurobits {
            hits.extend(self.hit(Kind::Neurobit, bit.id, bit.title, &[&bit.body, &bit.url]));
        }
        for person in people {
            hits.extend(self.hit(Kind::Person, person.id, person.name, &[&person.note]));
        }
        interactions.sort_by(|a, b| b.on.cmp(&a.on));
        for interaction in interactions {
            // A name alone finds the Person, not everything they said.
            let note = fold(&interaction.note);
            if !self.words.iter().any(|word| note.contains(word)) {
                continue;
            }
            let name = titled(&interaction.person_id, &names)?.title;
            let hit = self.hit(
                Kind::Interaction,
                interaction.id,
                name,
                &[&interaction.note],
            );
            hits.extend(hit.map(|hit| Hit {
                person_id: Some(interaction.person_id),
                on: Some(interaction.on),
                ..hit
            }));
        }
        hits.sort_by_key(|hit| !self.is_in(&fold(&hit.title)));
        Ok(hits)
    }

    fn hit(&self, kind: Kind, id: String, title: String, texts: &[&str]) -> Option<Hit> {
        // No word has a line break in it, so none is found across two texts.
        let all = fold(&format!("{title}\n{}", texts.join("\n")));
        self.is_in(&all).then(|| Hit {
            kind,
            id,
            excerpt: self.excerpt(texts),
            title,
            person_id: None,
            on: None,
        })
    }

    fn is_in(&self, folded: &str) -> bool {
        self.words.iter().all(|word| folded.contains(word))
    }

    /// One line of the first text with one of the words, from just before it.
    /// Without one, the first text from its start.
    fn excerpt(&self, texts: &[&str]) -> String {
        let has_one = |word: &&str| {
            let word = fold(word);
            self.words.iter().any(|wanted| word.contains(wanted))
        };
        let found = texts.iter().find_map(|text| {
            let words: Vec<_> = text.split_whitespace().collect();
            let place = words.iter().position(has_one)?;
            let mut start = place;
            let mut lead = 0;
            while start > 0 {
                lead += words[start - 1].chars().count() + 1;
                if lead > LEAD_CHARS {
                    break;
                }
                start -= 1;
            }
            let cut = if start > 0 { "…" } else { "" };
            Some(format!("{cut}{}", words[start..].join(" ")))
        });
        let line = found.unwrap_or_else(|| {
            (texts.iter())
                .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
                .find(|line| !line.is_empty())
                .unwrap_or_default()
        });
        match line.char_indices().nth(EXCERPT_CHARS) {
            Some((end, _)) => format!("{}…", &line[..end]),
            None => line,
        }
    }
}

/// `text` without its case and accents.
fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

struct Knowledge {
    topics: Vec<pb::Topic>,
    neurobits: Vec<pb::NeuroBit>,
    people: Vec<pb::Person>,
    interactions: Vec<pb::Interaction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Topic,
    Neurobit,
    Person,
    Interaction,
}

#[derive(Debug, Serialize)]
struct Hit {
    kind: Kind,
    id: String,
    /// A Person's name, also for an interaction with them.
    title: String,
    /// One line of its text. Empty when it has none.
    excerpt: String,
    /// `None` for all but an interaction, as is `on`.
    person_id: Option<String>,
    on: Option<String>,
}

#[derive(Debug, Serialize)]
struct HitsView {
    query: String,
    hits: Vec<Hit>,
}

impl View for HitsView {
    fn text(&self) -> String {
        if self.hits.is_empty() {
            return format!("Nothing in Knowledge has \"{}\".", OneLine(&self.query));
        }
        let mut text = String::new();
        for hit in &self.hits {
            let kind = match hit.kind {
                Kind::Topic => "topic",
                Kind::Neurobit => "neurobit",
                Kind::Person => "person",
                Kind::Interaction => "interaction",
            };
            let on = (hit.on.as_ref())
                .map(|on| format!("  [on {on}]"))
                .unwrap_or_default();
            text += &format!("{}  {kind:<11}  {}{on}\n", hit.id, OneLine(&hit.title));
            if !hit.excerpt.is_empty() {
                text += &format!("    {}\n", OneLine(&hit.excerpt));
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bit(title: &str, body: &str, url: &str) -> pb::NeuroBit {
        pb::NeuroBit {
            title: title.into(),
            body: body.into(),
            url: url.into(),
            ..Default::default()
        }
    }

    fn talk(person_id: &str, on: &str, note: &str) -> pb::Interaction {
        pb::Interaction {
            person_id: person_id.into(),
            on: on.into(),
            note: note.into(),
            ..Default::default()
        }
    }

    /// The data of `KnowledgeSearchTests.swift`, so that both find the same.
    fn search(query: &str) -> Vec<Hit> {
        let topic = |title: &str, description: &str| pb::Topic {
            title: title.into(),
            description: description.into(),
            ..Default::default()
        };
        let person = |id: &str, name: &str, note: &str| pb::Person {
            id: id.into(),
            name: name.into(),
            note: note.into(),
            ..Default::default()
        };
        let knowledge = Knowledge {
            topics: vec![topic("Pricing", "What it costs"), topic("Running", "")],
            neurobits: vec![
                bit(
                    "Obviously Awesome",
                    "Priya told me about it, for the pricing page.",
                    "",
                ),
                bit(
                    "What good pricing pages share",
                    "One price\nin large type.",
                    "",
                ),
                bit("Race calendar", "", "https://worldathletics.org"),
            ],
            people: vec![
                person("1", "Priya Nair", "Runs a field team"),
                person("2", "René", ""),
            ],
            interactions: vec![
                talk("1", "2027-01-19", "Pricing first"),
                talk("1", "2027-01-28", "Asked about the pricing"),
                talk("2", "2027-01-28", ""),
            ],
        };
        Query::parse(query).unwrap().find(knowledge).unwrap()
    }

    #[test]
    fn titles_come_before_texts_and_each_kind_in_its_order() {
        let hits = search("pricing");

        let titles: Vec<_> = hits.iter().map(|hit| hit.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Pricing",
                "What good pricing pages share",
                "Obviously Awesome",
                "Priya Nair",
                "Priya Nair",
            ]
        );
        let talks: Vec<_> = hits[3..].iter().map(|hit| hit.excerpt.as_str()).collect();
        assert_eq!(talks, ["Asked about the pricing", "Pricing first"]);
    }

    #[test]
    fn every_word_has_to_be_there() {
        for (query, titles) in [
            ("page priya", &["Obviously Awesome"] as &[&str]),
            ("PRIYA", &["Priya Nair", "Obviously Awesome"]),
            ("priya asked", &["Priya Nair"]),
            ("rene", &["René"]),
            ("RENÉ", &["René"]),
            ("athletics", &["Race calendar"]),
            ("large pricing", &["What good pricing pages share"]),
            ("swimming", &[]),
            ("pricing swimming", &[]),
        ] {
            let hits = search(query);
            let found: Vec<_> = hits.iter().map(|hit| hit.title.as_str()).collect();
            assert_eq!(found, titles, "{query}");
        }
        for blank in ["", "  ", "\u{301}"] {
            assert!(Query::parse(blank).is_err(), "{blank:?}");
        }
    }

    #[test]
    fn an_excerpt_is_one_line_from_just_before_what_was_found() {
        let excerpt = |body: &str, query| Query::parse(query).unwrap().excerpt(&[body, ""]);
        let long = "It starts two days after a hill session, never after a long flat run. \
                    Shoes made no difference.";

        assert_eq!(
            excerpt(long, "shoes"),
            "…session, never after a long flat run. Shoes made no difference."
        );
        assert_eq!(excerpt(long, "starts"), long);
        assert_eq!(
            excerpt("First line\nand the second", "knee"),
            "First line and the second"
        );
        assert_eq!(excerpt("", "knee"), "");
        let cut = excerpt(&"é".repeat(200), "e");
        assert_eq!(cut, format!("{}…", "é".repeat(160)));
    }
}
