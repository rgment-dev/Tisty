use serde::Serialize;
use tisty_core::api::syncing::agents::{self, Card, Kind};
use tisty_markdown::front;
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::agents::LONGEST_HEADER_ABOUT;

use super::super::header::{Header, heads_a_skill};
use super::own;
use crate::answers::agent_skills;
use crate::plugin_bridge::Refused;
use crate::plugins::Pass;
use crate::wiring::agents::{Homes, Readers, landed};

/// What a new document would say that Tisty writes for no assistant by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Odd {
    Memory,
    Name,
    About,
}

/// What is odd of it, where it may be a new one at all.
pub(super) fn odd_in(pass: &Pass, text: &str, card: &Card) -> Result<Vec<Odd>, Fault> {
    let odd = match card.kind {
        Kind::Memory => vec![Odd::Memory],
        Kind::Skill if heads_a_skill(card) => of_a_skill(pass, text, card)?,
        _ => Vec::new(),
    };
    // Only what stands on this computer can be looked at, so it goes to no other.
    match odd.is_empty() || card.computer.is_some() {
        true => Ok(odd),
        false => Err(Refused::Unfit.into()),
    }
}

fn of_a_skill(pass: &Pass, text: &str, card: &Card) -> Result<Vec<Odd>, Fault> {
    let name = agents::skill_of(&card.name);
    let inner = front::inner(text).map_or("", |at| &text[at..]);
    let fields = front::own_fields(inner, "description");
    let says = |key: &str| {
        let mut all = fields
            .iter()
            .filter(|one| one.key.eq_ignore_ascii_case(key));
        all.next().and_then(|one| one.values.first()).cloned()
    };
    let (named, about) = (says("name"), says("description"));
    if named.as_deref().is_some_and(own) {
        return Err(Refused::Unfit.into());
    }
    let mut odd = Vec::new();
    if named.as_deref() != Some(name) || !agent_skills::name_fits(name) {
        odd.push(Odd::Name);
    }
    let fits = |one: &String| !one.trim().is_empty() && one.chars().count() <= LONGEST_HEADER_ABOUT;
    if !about.as_ref().is_some_and(fits) {
        odd.push(Odd::About);
    }
    if odd.is_empty() {
        Header::of_words(named, about)
            .over(pass, card, text)
            .map_err(|fault| match fault.why {
                Refused::Invalid => Refused::Unfit.into(),
                _ => fault,
            })?;
    }
    Ok(odd)
}

/// Whether every file it is for on this computer says that very text already, so nothing new reaches an assistant.
pub(super) fn stands_already(homes: &Homes, readers: &Readers, card: &Card, text: &str) -> bool {
    let Ok(words) = agents::rendered(text) else {
        return false;
    };
    let mut all = landed(homes, readers, card).peekable();
    all.peek().is_some()
        && all.all(|(_, at)| {
            let as_long = std::fs::metadata(&at).is_ok_and(|one| one.len() == words.len() as u64);
            as_long && std::fs::read(&at).is_ok_and(|one| one == words)
        })
}
