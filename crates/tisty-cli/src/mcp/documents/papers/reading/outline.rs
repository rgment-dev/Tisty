use serde_json::{Value, json};
use tisty_core::api::documents::docs::Heading;

const OUTLINE_AT_MOST: usize = 120;

// A dated log grows a heading a day, and an outline of every one costs more than the log.
fn outline_held(all: &[Heading]) -> (Vec<&Heading>, usize) {
    let upto =
        |level: usize| -> Vec<&Heading> { all.iter().filter(|one| one.level <= level).collect() };
    let top = all.iter().map(|one| one.level).min().unwrap_or(1);
    let deepest = (top..=6)
        .rev()
        .find(|level| upto(*level).len() <= OUTLINE_AT_MOST);
    let held = match deepest {
        Some(6) => upto(6),
        Some(level) => {
            // Every chapter stays, and the room left shows the first and last of the level under them.
            let mut held = upto(level);
            let under: Vec<&Heading> = all.iter().filter(|one| one.level == level + 1).collect();
            held.extend(ends_of(under, OUTLINE_AT_MOST - held.len()));
            held.sort_by_key(|one| one.line);
            held
        }
        None => ends_of(upto(top), OUTLINE_AT_MOST),
    };
    let left = all.len() - held.len();
    (held, left)
}

fn ends_of(many: Vec<&Heading>, room: usize) -> Vec<&Heading> {
    if many.len() <= room {
        return many;
    }
    let head = room / 2;
    let tail = &many[many.len() - (room - head)..];
    many[..head].iter().chain(tail).copied().collect()
}

pub(super) fn outline_said(held: &[&Heading], top: usize) -> String {
    held.iter()
        .map(|one| {
            format!(
                "{}{} (at {})  ·  lines {}-{}, {} chars",
                "  ".repeat(one.level.saturating_sub(top)),
                one.title,
                one.at,
                one.line,
                one.to,
                one.chars
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn outline_into<'a>(
    all: &'a [Heading],
    into: &mut serde_json::Map<String, Value>,
) -> (Vec<&'a Heading>, String) {
    let (held, left) = outline_held(all);
    into.insert("outline".into(), json!(held));
    if left > 0 {
        into.insert("outline_left".into(), json!(left));
    }
    let said = match left {
        0 => String::new(),
        n => format!(
            "\n\n{n} more headings, deeper or in between, are left out: read a stretch with \
             `from` and `to`, or a `section` by its `at`."
        ),
    };
    (held, said)
}
