use tisty_core::api::mcp::agent;
use tisty_core::{DeviceId, State};

use super::telling::speaking_through;

pub(in crate::mcp) fn hand(via: Option<&str>) -> Option<String> {
    via.map(|raw| agent::client_id(raw).map_or_else(|| raw.trim().to_lowercase(), str::to_string))
}

pub(in crate::mcp) fn my_hand() -> Option<String> {
    hand(speaking_through().as_deref())
}

/// Whether anyone but the person wrote it. A plugin is no person, though their computer may sign for it.
pub(in crate::mcp) fn not_the_person(
    state: &State,
    by: Option<&DeviceId>,
    via: Option<&str>,
) -> bool {
    via.is_some_and(agent::from_a_plugin) || by.is_some_and(|by| state.assistants.contains(by))
}

/// `None` is "you", what this connection wrote; the same client elsewhere is "another session".
pub(in crate::mcp) fn whose(
    state: &State,
    by: &DeviceId,
    via: Option<&str>,
    at: jiff::Timestamp,
    me: &DeviceId,
) -> Option<String> {
    if by == me && tisty_core::store::written_here(by, at) {
        return None;
    }
    if by != me && !not_the_person(state, Some(by), via) {
        return Some("the person".to_string());
    }
    let named = via.map_or_else(|| "an assistant".to_string(), agent::client_named);
    Some(match by == me && hand(via) == my_hand() {
        true => format!("{named} ({ANOTHER_SESSION})"),
        false => named,
    })
}

pub(in crate::mcp) const ANOTHER_SESSION: &str = "another session";

// A body that came in shared is signed by whoever wrote it there, which is not the person here.
pub(in crate::mcp) fn signed_by_another(
    state: &State,
    by: &DeviceId,
    signed: Option<&str>,
) -> Option<String> {
    signed
        .filter(|hand| !state.assistants.contains(by) && !state.mine_to_write(hand))
        .map(str::to_string)
}

pub(in crate::mcp) fn assistant() -> String {
    speaking_through()
        .map(|client| agent::client_named(&client))
        .unwrap_or_else(|| "assistant".to_string())
}
