use std::sync::Mutex;

use serde_json::Value;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::linked::{LinkedAsk, LinkedCheck, LinkedGet, LinkedListArgs};
use tisty_plugin::calls::{Fault, Listed, Refused, json, read};

use super::{reading, stands};
use crate::plugin_bridge::words::Words;
use crate::plugins::Pass;
use crate::plugins::asking::{linked, linked_places};
use crate::{Session, held};

#[derive(Debug)]
enum Asked {
    List,
    Get(String),
    Check(Option<String>),
    Places(Option<Vec<String>>),
    Change(linked::Asked),
    Together(Vec<linked::Asked>),
}

pub(crate) const fn answers(method: Method) -> bool {
    matches!(
        method,
        Method::LinkedList
            | Method::LinkedGet
            | Method::LinkedCheck
            | Method::LinkedAsk
            | Method::LinkedPropose
            | Method::LinkedResolve
    )
}

pub(crate) fn answer(
    session: &Mutex<Session>,
    pass: &Pass,
    method: Method,
    args: &Value,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    let asked = asked(method, args)?;
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let said = told(session, pass, asked, stopped)?;
    match stopped() {
        true => Err(Refused::Cancelled.into()),
        false => Ok(said),
    }
}

fn asked(method: Method, args: &Value) -> Result<Asked, Fault> {
    Ok(match method {
        Method::LinkedList => {
            let LinkedListArgs {} = read(args)?;
            Asked::List
        }
        Method::LinkedGet => {
            let LinkedGet { path } = read(args)?;
            Asked::Get(path)
        }
        Method::LinkedCheck => {
            let LinkedCheck { path } = read(args)?;
            Asked::Check(path.0)
        }
        Method::LinkedAsk => {
            let LinkedAsk { patterns } = read(args)?;
            Asked::Places(patterns.0.map(|all| all.into_iter().collect()))
        }
        Method::LinkedPropose => changing(linked::changes(args, linked::asked)?),
        Method::LinkedResolve => changing(linked::changes(args, linked::resolving)?),
        _ => return Err(Refused::Unknown.into()),
    })
}

fn changing(mut all: Vec<linked::Asked>) -> Asked {
    match all.len() {
        1 => Asked::Change(all.remove(0)),
        _ => Asked::Together(all),
    }
}

fn told(
    session: &Mutex<Session>,
    pass: &Pass,
    asked: Asked,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Refused> {
    let paths = held(session).paths.clone();
    let words = Words::of(session, pass.whole());
    match asked {
        Asked::List => json(&reading::listed_here(
            &pass.linked(),
            &paths.private(),
            stopped,
        )?),
        Asked::Get(path) => json(&reading::read_here(
            &pass.linked(),
            &path,
            &paths.private(),
        )?),
        Asked::Check(path) => {
            let items =
                stands::status_here(&paths.private(), pass, path.as_deref(), &words, stopped)?;
            json(&Listed::whole(items))
        }
        // The window alone gets this answer: it shows the places to the person and tells the plugin only the names.
        Asked::Places(patterns) => json(&linked_places::targets_here(
            &paths,
            pass,
            patterns.as_deref(),
        )?),
        // The window alone gets this too: the plugin learns how it ended, never what the file held.
        Asked::Change(one) => json(&linked::look(pass, &words, one)?),
        Asked::Together(all) => {
            let files = linked::look_together(pass, &words, all, stopped)?;
            json(&serde_json::json!({ "kind": "together", "files": files }))
        }
    }
}

#[cfg(test)]
#[path = "answer_test.rs"]
mod tests;
