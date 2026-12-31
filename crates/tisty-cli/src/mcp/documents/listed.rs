use serde_json::{Value, json};

pub(in crate::mcp) const LISTED_AT_MOST: usize = 200;

pub(in crate::mcp) const A_SUMMARY_IN_A_LIST: usize = 300;

/// In a list of fifty, the summary is there to choose by, not to read.
pub(in crate::mcp) fn shortened(said: Value) -> Value {
    let Value::Object(mut kept) = said else {
        return said;
    };
    kept.remove("notes");
    if let Some(summary) = kept.get("summary").and_then(Value::as_str)
        && summary.chars().count() > A_SUMMARY_IN_A_LIST
    {
        let cut: String = summary.chars().take(A_SUMMARY_IN_A_LIST).collect();
        kept.insert("summary".into(), json!(format!("{cut}…")));
        kept.insert("more".into(), json!(true));
    }
    Value::Object(kept)
}
