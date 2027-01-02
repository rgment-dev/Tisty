use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::bridge::{Method, PRIVATE};
use crate::calls::{self, Call, Fault};
use crate::manifest::Permission;

pub const MOST_AHEAD: usize = 3;

pub(crate) type Fits = fn(&Value) -> Result<(), Fault>;
/// The calls a kind of page may have asked for before it is there, with what reads their arguments.
pub(crate) type Table = [(&'static str, Fits)];

pub(crate) fn fits<C: Call>(args: &Value) -> Result<(), Fault> {
    calls::read::<C>(args).map(|_| ())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ahead {
    pub method: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub args: Map<String, Value>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidAhead {
    method: String,
    #[serde(default)]
    pub(crate) args: Map<String, Value>,
}

fn opened_by(method: &str, permissions: &[Permission]) -> bool {
    let Some(call) = Method::named(method) else {
        return false;
    };
    let opens = call.permission();
    permissions.iter().map(|one| one.rule.id).any(|id| {
        let private = opens == "docs.read" && id == PRIVATE;
        let another = matches!(call, Method::Next(door) if door.others().contains(&id));
        id == opens || private || another
    })
}

/// Reads what a page asks ahead; `added` tells what Tisty puts in the arguments of each as the page opens.
pub(crate) fn read(
    said: Vec<SaidAhead>,
    table: &Table,
    added: impl Fn(&str) -> Map<String, Value>,
    permissions: &[Permission],
) -> Result<Vec<Ahead>, &'static str> {
    if said.len() > MOST_AHEAD {
        return Err("it asks ahead for too many calls");
    }
    let mut seen = BTreeSet::new();
    said.into_iter()
        .map(|SaidAhead { method, args }| {
            let (_, fits) = table
                .iter()
                .find(|(name, _)| *name == method)
                .ok_or("it asks ahead for a call that cannot be made ahead")?;
            if !opened_by(&method, permissions) {
                return Err("it asks ahead for a call whose permission it does not ask for");
            }
            let mut whole = args.clone();
            whole.extend(added(&method));
            fits(&Value::Object(whole))
                .map_err(|_| "the arguments of a call it asks ahead are not valid")?;
            if !seen.insert(method.clone()) {
                return Err("it asks ahead for the same call twice");
            }
            Ok(Ahead { method, args })
        })
        .collect()
}
