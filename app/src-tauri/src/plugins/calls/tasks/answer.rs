use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::Fault;

use super::made::planned;
use crate::plugin_bridge::Refused;
use crate::plugins::Pass;
use crate::plugins::asking::tasks::{
    PERMISSION, Told, Written, already_there, written, written_here,
};
use crate::plugins::kept::found::caught_up;
use crate::to_window::ToWindow;
use crate::{Session, held};

pub(crate) fn answers(method: Method) -> bool {
    method.permission() == PERMISSION
}

pub(crate) fn said(app: &tauri::AppHandle, pass: &Pass, written: Written) -> Value {
    if let Some(task) = written.told {
        let told = Told {
            plugin: pass.id().to_owned(),
            task: task.to_string(),
        };
        let _ = ToWindow::PluginTask(told).to(app, "main");
    }
    written.said
}

pub(crate) fn call(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Written, Fault> {
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::promised::taken(pass.speaks_next(), method, args)?;
    caught_up(session)?;
    let at = Instant::now();
    let (state, paths, agent) = {
        let mut session = held(session);
        session.paced.asked(pass.id(), at)?;
        let agent = session.seated_agent().cloned();
        (Arc::clone(&session.state), session.paths.clone(), agent)
    };
    let planned = planned(&state, pass, agent.as_ref(), method, args)?;
    let there = planned
        .from
        .as_deref()
        .and_then(|from| already_there(&state, pass, from));
    drop(state);
    if let Some(there) = there {
        held(session).paced.give_back(pass.id(), at);
        return there;
    }
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let written = match agent {
        Some(agent) => written(&paths, &agent, pass, planned),
        None => written_here(&mut held(session), pass, planned),
    }
    .inspect_err(|fault| {
        // Tisty makes it again by itself while the store is busy: all its tries are one call.
        if fault.why == Refused::Busy {
            held(session).paced.give_back(pass.id(), at);
        }
    })?;
    if written.told.is_none() {
        held(session).paced.give_back(pass.id(), at);
    }
    // It is written already: a look back that failed is the window's next one to make, never a refusal.
    let _ = caught_up(session);
    Ok(written)
}

#[cfg(test)]
#[path = "answer_test.rs"]
mod tests;
