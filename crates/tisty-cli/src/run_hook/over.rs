//! A hook that went over to the scripts of Agents, still called by the line its assistant has.

use std::process::ExitCode;
use std::time::Instant;

use tisty_core::Paths;
use tisty_core::api::syncing::agents::{HookYes, hook_script, hooks_went::HooksWent};

use super::{Asked, Hearer, say, speaker, told};
use crate::hook::Settings;
use crate::hook::said::{Heard, Hosted};
use crate::run_script;

/// The yes it was given, or none when it runs as it always did.
pub fn over(asked: &Asked) -> Option<(Paths, HookYes)> {
    if asked.distro.is_some() {
        return None;
    }
    let (paths, here) = (Paths::resolve().ok()?, tisty_core::machine::here()?);
    let yes = HooksWent::answers_for(paths.data(), &here, &asked.name)?;
    Some((paths, yes))
}

/// It never fails for its assistant, which would be told of an error at each call, or stop what it was doing.
pub fn as_a_script(
    asked: &Asked,
    (paths, yes): (Paths, HookYes),
    sent: Vec<u8>,
    starts_by: Instant,
) -> ExitCode {
    if !Settings::of(&paths).door_open() {
        return ExitCode::SUCCESS;
    }
    let heard = Heard::read(&sent);
    let key = format!(
        "{}:{}:{}",
        hook_script::OWNER,
        asked.name,
        hook_script::base(&asked.agent)
    );
    let called = run_script::Hook { sent, starts_by };
    let Some(why) = run_script::for_a_hook(&paths, &key, called) else {
        return ExitCode::SUCCESS;
    };
    if let Some(client) = speaker(&asked.agent, &heard, &yes) {
        let hearer = Hearer {
            client: client.hosted(&heard, crate::hook::set),
            paths: &paths,
            heard: &heard,
            name: &asked.name,
            event: &yes.event,
        };
        if let Some(said) = hearer.down("it could not start") {
            say(&said);
        }
    }
    told(
        &asked.name,
        &format!("did not run: {}", why.trim_end_matches('.')),
    );
    ExitCode::SUCCESS
}
