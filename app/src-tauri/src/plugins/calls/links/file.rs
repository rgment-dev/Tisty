use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tisty_core::api::links::brainsty;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::links::{FileFacts, LinksGetFile, LinksGetPreview, Preview};
use tisty_plugin::calls::{Fault, Lacks, Refused, json, read};

use crate::finding::{changed_at, where_it_lies};
use crate::plugins::Pass;
use crate::plugins::kept::os_folders::shared_shut;
use crate::plugins::kept::pictures::{for_the_window, thumb};
use crate::{Session, held};

pub const fn answers(method: Method) -> bool {
    matches!(method, Method::LinksGetFile | Method::LinksGetPreview)
}

pub fn call(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    let id = match method {
        Method::LinksGetFile => read::<LinksGetFile>(args)?.id,
        _ => read::<LinksGetPreview>(args)?.id,
    };
    let id = id.into_string();
    let (state, paths, shared) = {
        let session = held(session);
        (
            Arc::clone(&session.state),
            session.paths.clone(),
            session.shared_now(),
        )
    };
    let bytes = state.kept.get(&id).map(|(_, bytes)| *bytes);
    let sight = pass.sight(&state, &paths.docs());
    drop(state);
    let bytes = bytes.ok_or(Refused::Missing)?;
    let seen = brainsty::file_seen(&paths, &id, |one| !stopped() && sight.shows(one));
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    if !seen {
        return Err(Refused::Missing.into());
    }
    let data = paths.data();
    match method {
        Method::LinksGetFile => Ok(json(&FileFacts {
            bytes,
            changed_at: changed_at(&id, data, shared.as_deref()),
        })?),
        _ => {
            let made = thumb(&id, data, shared.as_deref())
                .or_else(|| for_the_window(&id, data, shared.as_deref()))
                .map(|image| Preview { image });
            match made
                .is_none()
                .then(|| kept_out(&id, &paths, shared.as_deref()))
            {
                Some(Some(lacks)) => Err(Refused::Lacks(lacks).into()),
                _ => Ok(json(&made)?),
            }
        }
    }
}

fn kept_out(id: &str, paths: &tisty_core::Paths, shared: Option<&Path>) -> Option<Lacks> {
    if where_it_lies(id, paths.data(), None).is_some() {
        return None;
    }
    shared_shut(&paths.private(), shared)
}

#[cfg(test)]
#[path = "file_test.rs"]
mod tests;
