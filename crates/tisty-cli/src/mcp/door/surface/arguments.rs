use serde_json::{Map, Value};

use crate::mcp::kept::refused::Refused;

pub(super) fn require_enum<'a>(
    args: &'a Value,
    key: &str,
    valid: &[&str],
) -> Result<&'a str, Refused> {
    match args.get(key).and_then(Value::as_str).map(str::trim) {
        Some(said) if valid.contains(&said) => Ok(said),
        Some(other) => Err(Refused::Tool(format!(
            "`{key}` must be one of {}, not {other:?}.",
            valid.join(", ")
        ))),
        None => Err(Refused::Tool(format!(
            "`{key}` is required: one of {}.",
            valid.join(", ")
        ))),
    }
}

pub(super) fn map_without(args: &Value, skip: &[&str]) -> Map<String, Value> {
    args.as_object()
        .map(|all| {
            all.iter()
                .filter(|(k, _)| !skip.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}
