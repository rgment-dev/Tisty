use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::{Paths, State};
use tisty_markdown::diagrams::{Seek, sought_in};
use tisty_plugin::calls::blocks::{BlockFound, DocsListBlocks, MOST_BLOCKS, MOST_CHARACTERS};
use tisty_plugin::calls::docs::{Body, DocCard, cut};
use tisty_plugin::calls::{Fault, Partly, Refused, Text, json};

use super::cards::doc_card;
use crate::diagramming::section_over;
use crate::plugins::Pass;
use crate::plugins::kept::approved::Package;

const DRAWS: &str = "ui.blocks";

#[derive(Debug)]
pub struct Asked {
    package: Package,
    language: Option<String>,
    within: Vec<(DocCard, String)>,
}

pub fn asked(
    state: &State,
    pass: &Pass,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Asked, Fault> {
    pass.needs(DRAWS)?;
    let DocsListBlocks { language } = tisty_plugin::calls::read(args)?;
    let language = language.0.map(Text::into_string);
    let within = state
        .papers()
        .take_while(|_| !stopped())
        .filter(|kept| !state.held_away(kept) && pass.reads(state, kept))
        .map(|kept| (doc_card(state, pass, kept), kept.file.clone()))
        .collect();
    Ok(Asked {
        package: pass.package(),
        language,
        within,
    })
}

pub fn found(
    asked: Asked,
    paths: &Paths,
    drawer: Option<&str>,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Refused> {
    let mut languages = asked
        .package
        .languages(&paths.plugins(), drawer)
        .ok_or(Refused::Failed)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        let chosen = crate::plugins::kept::drawers::Chosen::read(&paths.private());
        languages.retain(|one| chosen.leaves(one, asked.package.id()));
    }
    if let Some(wanted) = &asked.language {
        languages.retain(|one| one == wanted);
        if languages.is_empty() {
            return Err(Refused::Missing);
        }
    }
    json(&gathered(asked.within, &languages, stopped, |file| {
        docs::read(&paths.docs(), file).unwrap_or_default()
    }))
}

fn gathered(
    within: Vec<(DocCard, String)>,
    languages: &[String],
    stopped: &dyn Fn() -> bool,
    read: impl Fn(&str) -> String,
) -> Partly<BlockFound> {
    let mut all = Partly {
        items: Vec::new(),
        more: false,
    };
    let mut told = 0;
    for (card, file) in within {
        if stopped() {
            break;
        }
        for one in blocks_in(&card, &read(&file), languages) {
            told += one.source.chars().count();
            if all.items.len() == MOST_BLOCKS || told > MOST_CHARACTERS {
                all.more = true;
                return all;
            }
            all.items.push(one);
        }
    }
    all
}

fn blocks_in(card: &DocCard, body: &str, languages: &[String]) -> Vec<BlockFound> {
    let mut found: Vec<(usize, BlockFound)> = Vec::new();
    for language in languages.iter().filter(|one| body.contains(one.as_str())) {
        let fences = sought_in(body, Seek::Fence(language));
        for (nth, one) in fences.into_iter().enumerate() {
            let Body { text, cut } = cut(one.source);
            let block = BlockFound {
                doc: card.clone(),
                language: language.clone(),
                section: None,
                nth,
                source: text,
                cut,
            };
            found.push((one.at.start, block));
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    found.sort_by_key(|(at, _)| *at);
    let heads = tisty_markdown::outline(&tisty_markdown::read(body));
    let title = card.title.as_deref().unwrap_or_default();
    found
        .into_iter()
        .map(|(at, block)| BlockFound {
            section: section_over(&heads, at, title),
            ..block
        })
        .collect()
}

#[cfg(test)]
#[path = "blocks_test.rs"]
mod tests;
