use serde_json::Value;

pub(in crate::mcp) fn when(at: jiff::Timestamp) -> String {
    at.to_zoned_datetime(jiff::tz::TimeZone::system())
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

pub(in crate::mcp) fn said<'a>(one: &'a Value, key: &str) -> &'a str {
    one[key].as_str().unwrap_or_default()
}

pub(in crate::mcp) fn grew(was: &str, whole: &str) -> i64 {
    whole.chars().count() as i64 - was.chars().count() as i64
}
