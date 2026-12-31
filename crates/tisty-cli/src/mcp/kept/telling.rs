use serde_json::{Value, json};
use tisty_core::api::mcp::agent;

pub(in crate::mcp) static SPEAKING_THROUGH: std::sync::OnceLock<String> =
    std::sync::OnceLock::new();

pub(in crate::mcp) fn speaking_as(client: &str) {
    if let Some(said) = agent::client_said(client) {
        let _ = SPEAKING_THROUGH.set(said);
    }
}

/// The name kept from the greeting, or nothing: an unnamed hand is still let in.
pub(in crate::mcp) fn speaking_through() -> Option<String> {
    SPEAKING_THROUGH.get().cloned()
}

// A guide is all text: with nothing structured beside it, every client hands the model the text.
pub(in crate::mcp) fn said_alone(text: String) -> Value {
    json!({
        "resultType": "complete",
        "content": [{ "type": "text", "text": text }],
    })
}

/// Some clients hand the model the structured answer alone, so a short text travels inside it too.
pub(in crate::mcp) fn told(text: String, structured: Value) -> Value {
    let structured = match structured {
        Value::Object(mut fields) if text.chars().count() <= SAID_WITHIN => {
            fields.entry("said").or_insert_with(|| json!(text));
            Value::Object(fields)
        }
        other => other,
    };
    mirrored(text, structured)
}

/// A text that only lays out the structured answer travels once, never copied into it.
pub(in crate::mcp) fn mirrored(text: String, structured: Value) -> Value {
    json!({
        "resultType": "complete",
        "content": [{ "type": "text", "text": text }],
        "structuredContent": structured,
    })
}

const SAID_WITHIN: usize = 600;

/// Some clients hand the model the text alone and others the structured answer alone, so a question goes in both.
pub(in crate::mcp) fn with_ask(answer: &mut Value, ask: Value) -> bool {
    with_said(answer, "ask", ask)
}

pub(in crate::mcp) fn with_said(answer: &mut Value, key: &str, said: Value) -> bool {
    let Some(sentence) = said["said"].as_str().map(str::to_string) else {
        return false;
    };
    let Some(shown) = answer
        .get_mut("structuredContent")
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    shown.insert(key.into(), said);
    if let Some(text) = answer.pointer_mut("/content/0/text")
        && let Some(was) = text.as_str()
    {
        *text = Value::String(format!("{was}\n\n{sentence}"));
    }
    true
}
