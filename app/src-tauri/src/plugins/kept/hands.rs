//! Whose hand wrote something, as a plugin and the window are told of it.

use tisty_core::api::mcp::agent::{client_named, from_a_plugin};
use tisty_core::event::DeviceId;
use tisty_core::state::State;
use tisty_plugin::calls::tasks::Author;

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
