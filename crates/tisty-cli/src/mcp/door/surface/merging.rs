use serde_json::{Map, Value};

use super::super::jsonrpc::told;

pub(in crate::mcp) fn merge_answers(mut answers: Vec<Value>) -> Value {
    if answers.len() == 1 {
        return answers.remove(0);
    }
    let mut texts = Vec::new();
    let mut merged = Map::new();
    for one in answers {
        if let Some(text) = one["content"][0]["text"].as_str() {
            texts.push(text.to_string());
        }
        if let Some(fields) = one["structuredContent"].as_object() {
            for (k, v) in fields {
                match (k.as_str(), merged.get_mut(k), v.as_object()) {
                    ("said", _, _) => {}
                    // Each part of the call says what it replaced: `was` keeps all of them.
                    ("was", Some(Value::Object(held)), Some(more)) => {
                        held.extend(more.iter().map(|(k, v)| (k.clone(), v.clone())));
                    }
                    _ => {
                        merged.insert(k.clone(), v.clone());
                    }
                }
            }
        }
    }
    told(texts.join(" "), Value::Object(merged))
}
