use serde_json::Value;

/// `old` and `new` are matched byte for byte, so trimming them would be trimming the document.
pub(in crate::mcp) fn raw<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

/// A refusal that says only "not there" sends the agent back to read the whole document.
pub(in crate::mcp) fn nearest(body: &str, old: &str) -> Option<(usize, String)> {
    let first = old.lines().find(|one| !one.trim().is_empty())?.trim();
    if first.chars().count() < 4 {
        return None;
    }
    let mut most = None;
    for (n, line) in body.lines().enumerate() {
        let shared = line
            .trim()
            .chars()
            .zip(first.chars())
            .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
            .count();
        if shared >= 4 && most.as_ref().is_none_or(|(_, _, was)| shared > *was) {
            most = Some((n + 1, line.to_string(), shared));
        }
    }
    most.map(|(line, said, _)| (line, said))
}
