use serde::Serialize;
use serde::de::DeserializeOwned;
use tisty_core::api::syncing::agents;
use tisty_plugin::calls::agents::rows::AgentWhom;
use tisty_plugin::calls::json;

use crate::plugin_bridge::Refused;

pub fn as_declared<T: DeserializeOwned>(one: &impl Serialize) -> Result<T, Refused> {
    serde_json::from_value(json(one)?).map_err(|_| Refused::Failed)
}

pub fn kebab(word: &str) -> String {
    let mut out = String::with_capacity(word.len() + 2);
    for one in word.chars() {
        if one.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(one.to_ascii_lowercase());
    }
    out
}

pub const fn level(whom: AgentWhom) -> &'static str {
    match whom {
        AgentWhom::Global => agents::GLOBAL,
        AgentWhom::Claude => "claude",
        AgentWhom::Shared => "codex",
    }
}
