//! What a script of Python may say of its own encoding, now that it always runs with the mark of UTF-8.

use crate::agents::extension;

/// The line that names an encoding Python refuses beside the mark, counted from one. It looks at the first two alone,
/// and at the second only under a blank or a comment. Of UTF-8 it takes `utf-8` and `utf_8`, and not `utf8`.
pub fn misnamed(name: &str, script: &str) -> Option<usize> {
    if extension(name) != Some("py") {
        return None;
    }
    let (first, rest) = line(script.strip_prefix('\u{feff}').unwrap_or(script));
    let (at, named) = match (comment(first), encoding(first)) {
        (_, Some(named)) => (1, named),
        (true, None) => (2, encoding(line(rest).0)?),
        (false, None) => return None,
    };
    (named != "utf-8" && !named.starts_with("utf-8-")).then_some(at)
}

fn line(text: &str) -> (&str, &str) {
    let Some(at) = text.find(['\n', '\r']) else {
        return (text, "");
    };
    let (line, rest) = text.split_at(at);
    let after = rest.strip_prefix("\r\n");
    (line, after.unwrap_or_else(|| rest.get(1..).unwrap_or("")))
}

fn bare(line: &str) -> &str {
    line.trim_start_matches([' ', '\t', '\u{c}'])
}

fn comment(line: &str) -> bool {
    let line = bare(line);
    line.is_empty() || line.starts_with('#')
}

fn encoding(line: &str) -> Option<String> {
    let comment = bare(line).strip_prefix('#')?;
    comment.split("coding").skip(1).find_map(|rest| {
        let said = rest.strip_prefix([':', '='])?;
        let said = said.trim_start_matches([' ', '\t']);
        let ends = said.find(|one: char| !(one.is_ascii_alphanumeric() || "-_.".contains(one)));
        let word = said.get(..ends.unwrap_or(said.len()))?;
        (!word.is_empty()).then(|| word.to_ascii_lowercase().replace('_', "-"))
    })
}

#[cfg(test)]
#[path = "python_test.rs"]
mod tests;
