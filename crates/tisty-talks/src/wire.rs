use std::io::{BufRead, Error, ErrorKind, Read, Result};

use serde_json::{Value, json};

/// A picture or a whole file may come in one message, and nothing longer does.
pub const LONGEST_LINE: u64 = 32 * 1024 * 1024;
pub const NO_SUCH_METHOD: i64 = -32601;
pub const SIGNED_OUT: i64 = -32000;

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Answered {
        id: u64,
        answer: Answer,
    },
    Asked {
        id: Value,
        method: String,
        params: Value,
    },
    Told {
        method: String,
        params: Value,
    },
}

/// What came back, or the code of why it did not.
pub type Answer = std::result::Result<Value, i64>;

/// One line of the agent, or nothing when it is no message: some print a word of their own first.
pub fn read(line: &[u8]) -> Option<Heard> {
    let Value::Object(mut said) = serde_json::from_slice(line).ok()? else {
        return None;
    };
    let id = said.remove("id").filter(|id| !id.is_null());
    let params = said.remove("params").unwrap_or_default();
    match (said.remove("method"), id) {
        (Some(Value::String(method)), Some(id)) => Some(Heard::Asked { id, method, params }),
        (Some(Value::String(method)), None) => Some(Heard::Told { method, params }),
        (Some(_), _) | (None, None) => None,
        (None, Some(id)) => {
            let answer = match (said.remove("error"), said.remove("result")) {
                (Some(why), _) if !why.is_null() => Err(why["code"].as_i64().unwrap_or_default()),
                (_, result) => Ok(result.unwrap_or_default()),
            };
            Some(Heard::Answered {
                id: id.as_u64()?,
                answer,
            })
        }
    }
}

pub fn asking(id: u64, method: &str, params: Value) -> String {
    line(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
}

pub fn telling(method: &str, params: Value) -> String {
    line(json!({ "jsonrpc": "2.0", "method": method, "params": params }))
}

pub fn answering(id: &Value, result: Value) -> String {
    line(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub fn unknown(id: &Value) -> String {
    let why = json!({ "code": NO_SUCH_METHOD, "message": "Method not found" });
    line(json!({ "jsonrpc": "2.0", "id": id, "error": why }))
}

fn line(said: Value) -> String {
    format!("{said}\n")
}

/// Reads the next line into `into`, and says whether there was one.
pub fn next_line(from: &mut impl BufRead, into: &mut Vec<u8>) -> Result<bool> {
    into.clear();
    from.take(LONGEST_LINE + 1).read_until(b'\n', into)?;
    match into.len() as u64 > LONGEST_LINE {
        true => Err(Error::new(ErrorKind::InvalidData, "a line with no end")),
        false => Ok(!into.is_empty()),
    }
}

#[cfg(test)]
#[path = "wire_test.rs"]
mod tests;
