use serde_json::Value;
use tisty_plugin::calls::network::{NetworkAskSite, NetworkSignIn};
use tisty_plugin::calls::{Fault, Refused, json, read};

use super::Asked;
use crate::plugin_sign_in;
use crate::plugins::kept::given_sites;

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    match asked.door.name {
        // What the person is shown: the window asks them with it, and the plugin is told only how it ended.
        "network.askSite" => {
            let args = read::<NetworkAskSite>(asked.args)?;
            let shown =
                given_sites::ask(asked.app, asked.label, asked.record, args, asked.stopped)?;
            Ok(json(&shown)?)
        }
        "network.signIn" => {
            let args = read::<NetworkSignIn>(asked.args)?;
            let shown =
                plugin_sign_in::ask(asked.app, asked.label, asked.record, args, asked.stopped)?;
            Ok(json(&shown)?)
        }
        _ => Err(Refused::Unknown.into()),
    }
}
