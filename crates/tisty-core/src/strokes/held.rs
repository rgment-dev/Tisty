//! What an address holds within itself.

pub(super) struct Held {
    /// As its kind is said, with nothing after it.
    pub kind: String,
    pub in_base64: bool,
    pub bytes: Vec<u8>,
}

/// None for an address that leads elsewhere, which is never asked for.
pub(super) fn held(to: &str) -> Option<Held> {
    let named = to.get(..5)?;
    if !named.eq_ignore_ascii_case("data:") {
        return None;
    }
    let (said, body) = to[5..].split_once(',')?;
    let mut said = said.split(';').map(|one| one.trim().to_ascii_lowercase());
    let kind = said.next().unwrap_or_default();
    Some(Held {
        kind,
        in_base64: said.next_back().is_some_and(|last| last == "base64"),
        bytes: unescaped(body),
    })
}

/// The bytes an address says, those written as a number too.
pub(super) fn unescaped(said: &str) -> Vec<u8> {
    let digit = |one: u8| char::from(one).to_digit(16);
    let mut out = Vec::with_capacity(said.len());
    let mut left = said.as_bytes();
    while let Some((one, rest)) = left.split_first() {
        let number = match (one, rest) {
            (b'%', [high, low, ..]) => digit(*high).zip(digit(*low)),
            _ => None,
        };
        let number = number.and_then(|(high, low)| u8::try_from(high * 16 + low).ok());
        out.push(number.unwrap_or(*one));
        left = &rest[number.map_or(0, |_| 2)..];
    }
    out
}
