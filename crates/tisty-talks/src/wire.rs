use std::borrow::Cow;
use std::io::{BufRead, Error, ErrorKind, Read, Result};

use serde_json::{Value, json};

/// A picture or a whole file may come in one message, and nothing longer does.
pub const LONGEST_LINE: u64 = 32 * 1024 * 1024;
/// What a line may be made of. Read, each part takes many times what it does written.
const PARTS_AT_MOST: usize = 200_000;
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

/// A message there is no reading whole. What it said may change all that was said before, so nothing can go on from it.
#[derive(Debug, PartialEq, Eq)]
pub struct Unreadable;

/// One line of the agent, or nothing when it is no message: some print a word of their own among them.
pub fn read(line: &[u8]) -> std::result::Result<Option<Heard>, Unreadable> {
    let line = mended(line);
    let whole = (parts(&line) <= PARTS_AT_MOST)
        .then(|| serde_json::from_slice(&line).ok())
        .flatten();
    match whole {
        Some(Value::Object(said)) => Ok(heard(said)),
        Some(_) => Ok(None),
        // Cut short with the agent, which is told by its end.
        None if !line.ends_with(b"\n") => Ok(None),
        None => {
            let sign = br#""jsonrpc""#;
            let is_one = line.windows(sign.len()).any(|one| one == sign);
            if is_one { Err(Unreadable) } else { Ok(None) }
        }
    }
}

fn heard(mut said: serde_json::Map<String, Value>) -> Option<Heard> {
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

fn parts(line: &[u8]) -> usize {
    let (mut parts, mut quoted, mut escaped) = (1, false, false);
    for one in line {
        match one {
            _ if escaped => escaped = false,
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b',' | b'[' | b'{' if !quoted => parts += 1,
            _ => {}
        }
    }
    parts
}

/// Half a character, which JavaScript writes when it cuts an emoji in two and nothing else reads, as one that is not known.
fn mended(line: &[u8]) -> Cow<'_, [u8]> {
    let half = |at: usize| -> Option<u16> {
        let digits = line.get(at..at + 6)?.strip_prefix(b"\\u")?;
        let code = u16::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
        (0xD800..0xE000).contains(&code).then_some(code)
    };
    let mut mended = Cow::Borrowed(line);
    let mut at = 0;
    while at < line.len() {
        if line[at] != b'\\' {
            at += 1;
            continue;
        }
        at += match (half(at), half(at + 6)) {
            (None, _) => 2,
            (Some(..0xDC00), Some(0xDC00..)) => 12,
            (Some(_), _) => {
                mended.to_mut()[at + 2..at + 6].copy_from_slice(b"fffd");
                6
            }
        };
    }
    mended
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
