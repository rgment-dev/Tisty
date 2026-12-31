use serde_json::{Value, json};
use tisty_core::api::documents::docs;

use crate::mcp::kept::shown::grew;

const AROUND: usize = 3;

/// Where two bodies first stop agreeing. An edit is named three different ways and lands in one
/// place, and this finds it without any of them having to say where.
fn first_apart(was: &str, whole: &str) -> usize {
    was.lines()
        .zip(whole.lines())
        .position(|(one, other)| one != other)
        .unwrap_or_else(|| was.lines().count().min(whole.lines().count()))
        + 1
}

const ECHO_LINE_AT_MOST: usize = 1_000;

/// What the document reads like around a change, so seeing it does not cost a whole `read`.
fn echoed(args: &Value, was: &str, whole: &str) -> Option<Value> {
    if !args.get("echo").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let at = first_apart(was, whole);
    let last = whole.lines().count().max(1);
    let from = at.saturating_sub(AROUND).max(1);
    let to = (at + AROUND).min(last);
    let body: Vec<String> = docs::lines_between(whole, from, to)
        .lines()
        .map(|line| match line.char_indices().nth(ECHO_LINE_AT_MOST) {
            Some((at, _)) => format!("{}…", &line[..at]),
            None => line.to_string(),
        })
        .collect();
    Some(json!({
        "from": from,
        "to": to,
        "body": body.join("\n"),
    }))
}

/// Adds the echo to an answer only when one was asked for, so nothing else grows.
pub(in crate::mcp) fn with_echo(mut kept: Value, args: &Value, was: &str, whole: &str) -> Value {
    if let Some(around) = echoed(args, was, whole) {
        kept["around"] = around;
    }
    kept
}

/// Said out loud on every write, so a splice that quietly doubled a document cannot read like a
/// small change to whoever asked for one.
pub(in crate::mcp) fn by_how_much(was: &str, whole: &str) -> String {
    match grew(was, whole) {
        0 => "the same length".into(),
        by if by > 0 => format!("{by} characters longer"),
        by => format!("{} characters shorter", -by),
    }
}
