use serde_json::Value;

const BYTE_MARK: &[u8] = "\u{feff}".as_bytes();
const LOST: &[u8] = br"\ufffd";
const UNIT: usize = LOST.len();

/// What a caller sent in as JSON, or null when it sent nothing. None when it stops halfway or is something else.
pub fn fields(heard: &[u8]) -> Option<Value> {
    let said = heard.strip_prefix(BYTE_MARK).unwrap_or(heard);
    if said.trim_ascii().is_empty() {
        return Some(Value::Null);
    }
    let read = |said: &[u8]| serde_json::from_slice(said).ok();
    read(said).or_else(|| read(&with_no_halves(said)))
}

// JavaScript writes half a letter for a text cut in the middle of an emoji, and no field is lost for that.
fn with_no_halves(said: &[u8]) -> Vec<u8> {
    let mut mended = Vec::with_capacity(said.len());
    let mut left = said;
    while let Some(first) = left.first() {
        let begins = |at: usize| left.get(at..).and_then(unit);
        let (kept, taken) = match (first, begins(0), begins(UNIT)) {
            (b'\\', Some(0xD800..=0xDBFF), Some(0xDC00..=0xDFFF)) => (None, UNIT * 2),
            (b'\\', Some(0xD800..=0xDFFF), _) => (Some(LOST), UNIT),
            (b'\\', _, _) => (None, 2.min(left.len())),
            _ => (None, 1),
        };
        mended.extend_from_slice(kept.unwrap_or(&left[..taken]));
        left = &left[taken..];
    }
    mended
}

fn unit(at: &[u8]) -> Option<u16> {
    let digits = at.get(..UNIT)?.strip_prefix(br"\u")?;
    let plain = digits.iter().all(u8::is_ascii_hexdigit);
    let digits = std::str::from_utf8(digits).ok().filter(|_| plain)?;
    u16::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
#[path = "heard_test.rs"]
mod tests;
