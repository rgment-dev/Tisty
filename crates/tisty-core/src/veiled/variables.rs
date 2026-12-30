//! A file of variables, where every value is a secret and only its names are said.

use super::Hidden;
use super::value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Open {
    what: What,
    /// It opened in a note, and ends with it.
    noted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum What {
    Quote(String),
    /// Everything up to the line that says this word.
    Until(String),
    /// The line went on past its end.
    Next,
}

pub(super) fn find(line: &str, open: &mut Option<Open>, found: &mut Vec<Hidden>) {
    let said = line.trim();
    if said.is_empty() {
        return;
    }
    let from = line.len() - line.trim_start().len();
    let mut hide = |from: usize, to: usize, named: &str, more: bool| {
        let at = from..to;
        found.push(Hidden {
            at,
            named: named.to_owned(),
            more,
        });
    };
    let left = open
        .take()
        .filter(|left| !left.noted || said.starts_with(['#', ';']));
    if let Some(left) = left {
        let goes_on = match &left.what {
            What::Quote(with) => !closes(said, with),
            What::Until(word) if said == word => return,
            What::Until(word) => word != ")" || !said.ends_with(')'),
            What::Next => said.ends_with('\\'),
        };
        if goes_on {
            *open = Some(left);
        }
        return hide(from, from + said.len(), "", true);
    }
    let bare = said.trim_start_matches(['#', ';', ' ', '\t']);
    let noted = bare.len() < said.len();
    let start = from + said.len() - bare.len();
    let ends = from + said.len();
    match assigned(bare) {
        Some((name, long)) => {
            let value = bare[long..].trim_start();
            if value.is_empty() {
                return;
            }
            hide(ends - value.len(), ends, name, false);
            *open = left_open(value).map(|what| Open { what, noted });
        }
        None if noted => {
            let mut after_a_name = false;
            for word in bare.split_whitespace() {
                let clean = word.trim_matches(|one: char| {
                    matches!(one, ',' | '.' | '(' | ')' | ':' | '"' | '\'' | '`')
                });
                let mixes = value::mixes(clean);
                let letters = mixes.lower || mixes.upper;
                let drawn = mixes.digit && clean.len() >= if letters { 6 } else { 4 };
                let at = start + (clean.as_ptr() as usize - bare.as_ptr() as usize);
                if drawn || clean.len() >= 24 || (after_a_name && clean.len() >= 6) {
                    hide(at, at + clean.len(), "", false);
                }
                let quiet = clean.to_lowercase();
                let joins = matches!(quiet.as_str(), "is" | "was" | "es" | "era" | "=");
                after_a_name = (after_a_name && joins)
                    || word.ends_with(':')
                    || ["password", "passwd", "secret", "clave", "contraseña"]
                        .contains(&quiet.as_str());
            }
        }
        None => hide(from, ends, "", false),
    }
}

// The name before the value, when it is one: a row of a key that happens to hold an equals sign is not.
fn assigned(line: &str) -> Option<(&str, usize)> {
    let mark = line.find(['=', ':'])?;
    let said = line[..mark].trim_end();
    let name = ["export ", "set ", "setx ", "declare -x ", "ENV ", "$env"]
        .iter()
        .find_map(|one| said.strip_prefix(one))
        .unwrap_or(said)
        .trim_start();
    // $env:NAME = one
    if said == "$env" {
        let (name, long) = assigned(&line[mark + 1..])?;
        return Some((name, mark + 1 + long));
    }
    let mixes = value::mixes(name);
    let plain = name.len() <= 64
        && name.starts_with(|one: char| one.is_alphabetic() || one == '_')
        && name
            .chars()
            .all(|one| one.is_alphanumeric() || matches!(one, '_' | '-' | '.'))
        && !mixes.all()
        && !(line[mark + 1..].trim_matches('=').is_empty() && name.len() > 20 && mixes.digit);
    plain.then_some((name, mark + 1))
}

fn left_open(value: &str) -> Option<What> {
    // $'one' takes more than one line as any other quote does, and a list goes on to where it closes.
    if value.starts_with('(') && !value.ends_with(')') {
        return Some(What::Until(")".into()));
    }
    let value = value.strip_prefix('$').unwrap_or(value);
    for with in ["\"\"\"", "'''", "\"", "'", "`"] {
        if let Some(rest) = value.strip_prefix(with) {
            return (!closes(rest, with)).then(|| What::Quote(with.to_owned()));
        }
    }
    if let Some((before, word)) = value.split_once("<<")
        && (before.is_empty() || before.contains("$("))
    {
        let word = word
            .trim_start_matches('-')
            .trim()
            .trim_matches(['"', '\'']);
        let word = word.split([' ', '"', '\'', ')']).next().unwrap_or_default();
        if word.starts_with(|one: char| one.is_alphabetic()) {
            return Some(What::Until(word.to_owned()));
        }
    }
    value.ends_with('\\').then_some(What::Next)
}

fn closes(said: &str, with: &str) -> bool {
    said.match_indices(with).any(|(at, _)| {
        let before = &said[..at];
        (before.len() - before.trim_end_matches('\\').len()).is_multiple_of(2)
    })
}
