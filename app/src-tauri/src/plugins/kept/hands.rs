//! Whose hand wrote something, as a plugin and the window are told of it.

use tisty_core::api::mcp::agent::{client_named, from_a_plugin};
use tisty_core::event::{DeviceId, Worded};
use tisty_core::model::Kept;
use tisty_core::state::State;
use tisty_plugin::calls::tasks::Author;
use tisty_plugin::calls::things::{MadeBy, Maker};

pub fn author(state: &State, by: Option<&DeviceId>, via: Option<&str>) -> Author {
    // What a plugin writes is its own, whether an assistant's seat signs it or the person's computer does.
    if via.is_some_and(from_a_plugin) {
        return Author::Plugin;
    }
    match by.is_some_and(|one| state.assistants.contains(one)) {
        true => Author::Agent,
        false => Author::Person,
    }
}

pub fn client(state: &State, by: Option<&DeviceId>, via: Option<&str>) -> Option<String> {
    let via = via?;
    match author(state, by, Some(via)) {
        Author::Person => None,
        Author::Agent | Author::Plugin => Some(hand_named(via)),
    }
}

/// What whoever did it is called, as that plugin is told: which other plugins the person has is nothing to it.
pub(crate) fn named_to(plugin: &str, via: &str) -> Option<String> {
    let name = hand_named(via);
    (!from_a_plugin(via) || name == plugin).then_some(name)
}

/// Who wrote some words, which is not always whoever put them there, as that plugin is told.
pub(crate) fn wrote(
    state: &State,
    plugin: &str,
    worded: Option<&Worded>,
    (by, via): (Option<&DeviceId>, Option<&str>),
) -> MadeBy {
    let (by, via) = match worded {
        Some(Worded::Outside) => {
            return MadeBy {
                kind: Maker::Outside,
                name: None,
            };
        }
        Some(Worded::By(one)) => (Some(&one.by), one.via.as_deref()),
        None => (by, via),
    };
    let kind = match author(state, by, via) {
        Author::Plugin => Maker::Plugin,
        Author::Person if via.is_none() => Maker::Person,
        _ => Maker::Agent,
    };
    MadeBy {
        kind,
        name: via.and_then(|via| named_to(plugin, via)),
    }
}

/// Who wrote what a document says now, or nothing where no write told of it.
pub(crate) fn wrote_now(state: &State, plugin: &str, kept: &Kept) -> Option<MadeBy> {
    let by = kept.wrote_by.as_ref().filter(|_| kept.print.is_some())?;
    let via = kept.wrote_via.as_deref();
    Some(wrote(state, plugin, kept.worded.as_ref(), (Some(by), via)))
}

/// For the window, which knows the names of the plugins that are open and not those of the clients.
pub(crate) fn hand_shown(via: &str) -> String {
    match from_a_plugin(via) {
        true => via.to_owned(),
        false => client_named(via),
    }
}

pub(crate) fn hand_named(via: &str) -> String {
    match via.split_once(':') {
        Some((_, id)) if from_a_plugin(via) => id.to_owned(),
        _ => client_named(via),
    }
}

#[cfg(test)]
#[path = "hands_test.rs"]
mod tests;
