//! Every page of an answer as one.

use std::sync::Arc;

use serde_json::{Value, json};
use tisty_core::State;
use tisty_core::api::documents::docs::print_of_text;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::{Fault, Refused};

use super::news::length;

// With what the window adds to the drawn ones, still under the 32 million characters an answer may have.
const LONGEST_WHOLE: usize = 24_000_000;
// Read again from the start when something moved between two of its pages.
const MOST_TRIES: usize = 3;

type One<'a> = &'a dyn Fn(Method, &Value) -> Result<Value, Fault>;
type Now<'a> = &'a dyn Fn() -> Arc<State>;

pub(super) fn whole(
    method: Method,
    args: &Value,
    one: One<'_>,
    now: Now<'_>,
) -> Result<Value, Fault> {
    for _ in 0..MOST_TRIES {
        match gathered(method, args, one, now) {
            Err(fault) if fault.why == Refused::Changed => {}
            ended => return ended,
        }
    }
    Err(Refused::Busy.into())
}

/// Every page of an answer as one, all of them of the same moment, or `Changed` when something moved between two.
fn gathered(method: Method, args: &Value, one: One<'_>, now: Now<'_>) -> Result<Value, Fault> {
    let mut args = args.clone();
    let id = args["id"].clone();
    let print =
        || Ok::<_, Fault>(one(Method::DocsListEntries, &json!({ "id": id }))?["print"].take());
    // What it draws is what the document says now, whatever it said when the page began to watch.
    if method == Method::DocsDraw {
        args["print"] = print()?;
    }
    let stood = now();
    let mut said = one(method, &args)?;
    let mut size = length(&said);
    let mut paged = false;
    while let Some(next) = said
        .get_mut("next")
        .map(Value::take)
        .filter(|next| !next.is_null())
    {
        paged = true;
        if args["after"] == next {
            return Err(Refused::Failed.into());
        }
        args["after"] = next;
        let more = one(method, &args)?;
        size += length(&more);
        if size > LONGEST_WHOLE {
            return Err(Refused::TooBig.into());
        }
        joined(&mut said, more)?;
    }
    if !paged {
        return Ok(said);
    }
    if !Arc::ptr_eq(&stood, &now()) {
        return Err(Refused::Changed.into());
    }
    if method == Method::DocsGet {
        let words = said["body"]["text"].as_str().unwrap_or_default();
        let named = Value::String(print_of_text(words));
        if named != print()? {
            return Err(Refused::Changed.into());
        }
        said["body"]["cut"] = json!(false);
        said["print"] = named;
    }
    Ok(said)
}

fn joined(said: &mut Value, mut more: Value) -> Result<(), Fault> {
    // The document says something else than on the page before.
    if said.get("print").is_some() && said["body"].is_null() && said["print"] != more["print"] {
        return Err(Refused::Changed.into());
    }
    for held in ["items", "apart"] {
        if let (Some(all), Value::Array(fresh)) = (
            said.get_mut(held).and_then(Value::as_array_mut),
            more[held].take(),
        ) {
            all.extend(fresh);
        }
    }
    if let (Some(Value::String(words)), Some(fresh)) = (
        said.pointer_mut("/body/text"),
        more["body"]["text"].as_str(),
    ) {
        words.push_str(fresh);
    }
    if let (Some(covered), Some(fresh)) = (
        said.get("veiled").and_then(Value::as_u64),
        more["veiled"].as_u64(),
    ) {
        said["veiled"] = json!(covered + fresh);
    }
    if let Some(next) = more.get_mut("next") {
        said["next"] = next.take();
    }
    Ok(())
}

#[cfg(test)]
#[path = "gathered_test.rs"]
mod tests;
