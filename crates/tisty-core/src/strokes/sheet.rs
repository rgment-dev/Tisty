//! The rules of a style sheet that name an address, each with what it may be of: more than it is, never less.

use roxmltree::Node;

pub(super) struct Rule {
    picks: Vec<Pick>,
    pub property: String,
    pub to: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Pick {
    All,
    Class(String),
    Id(String),
    Tag(String),
}

impl Rule {
    pub fn is_of(&self, node: Node<'_, '_>) -> bool {
        self.picks.iter().any(|one| match one {
            Pick::All => true,
            Pick::Class(name) => node
                .attribute("class")
                .is_some_and(|all| all.split_whitespace().any(|one| one == name)),
            Pick::Id(name) => node.attribute("id") == Some(name),
            Pick::Tag(name) => node.tag_name().name().eq_ignore_ascii_case(name),
        })
    }
}

/// Every address in it, with where it begins.
pub(super) fn urls(said: &str) -> Vec<(usize, String)> {
    let quiet = said.to_ascii_lowercase();
    let mut all = Vec::new();
    for (at, opens) in quiet.match_indices("url(") {
        let rest = said[at + opens.len()..].trim_start();
        let quote = rest.chars().next().filter(|one| "\"'".contains(*one));
        let to = match quote {
            Some(quote) => rest[1..].split(quote).next(),
            None => rest.split(')').next(),
        };
        all.push((at, to.unwrap_or_default().trim().to_owned()));
    }
    all
}

/// The property that an address at that place is of. None for one the person who drew it named: any other may take it.
pub(super) fn property_of(said: &str, at: usize) -> Option<String> {
    let from = said[..at].rfind(['{', '}', ';']).map_or(0, |at| at + 1);
    let property = said[from..at].split(':').next().unwrap_or_default().trim();
    (!property.starts_with("--")).then(|| property.to_ascii_lowercase())
}

/// None when what it does cannot be told.
pub(super) fn rules(said: &str) -> Option<Vec<Rule>> {
    let said = uncommented(said)?;
    if said.contains('\\') && said.contains('(') {
        return None;
    }
    let all = urls(&said);
    if !all.is_empty() && said.to_ascii_lowercase().contains("keyframes") {
        return None;
    }
    let mut out = Vec::new();
    let mut opens = Vec::new();
    let mut from = 0;
    for (at, to) in all {
        for (nth, one) in said[from..at].match_indices(['{', '}']) {
            match one {
                "{" => opens.push(from + nth),
                _ => _ = opens.pop(),
            }
        }
        from = at;
        out.push(Rule {
            picks: picks(&said, opens.last().copied()),
            property: property_of(&said, at)?,
            to,
        });
    }
    Some(out)
}

fn uncommented(said: &str) -> Option<String> {
    let mut out = String::with_capacity(said.len());
    let mut rest = said;
    while let Some((before, after)) = rest.split_once("/*") {
        out.push_str(before);
        rest = after.split_once("*/")?.1;
    }
    out.push_str(rest);
    Some(out)
}

fn picks(said: &str, opens: Option<usize>) -> Vec<Pick> {
    let Some(opens) = opens else {
        return vec![Pick::All];
    };
    let before = &said[..opens];
    let from = before.rfind(['{', '}', ';']).map_or(0, |at| at + 1);
    let selector = before[from..].trim();
    match selector.starts_with('@') {
        true => vec![Pick::All],
        false => selector.split(',').map(pick).collect(),
    }
}

fn pick(selector: &str) -> Pick {
    let last = selector
        .split(|one: char| one.is_whitespace() || ">+~".contains(one))
        .rfind(|one| !one.is_empty())
        .unwrap_or_default();
    if last.contains(|one: char| !one.is_alphanumeric() && !"-_.#:".contains(one)) {
        return Pick::All;
    }
    let bare = last.split(':').next().unwrap_or_default();
    let named = |rest: &str| {
        let name = rest.split(['.', '#']).next().unwrap_or_default();
        (!name.is_empty()).then(|| name.to_owned())
    };
    let of = match bare.chars().next() {
        Some('.') => named(&bare[1..]).map(Pick::Class),
        Some('#') => named(&bare[1..]).map(Pick::Id),
        _ => named(bare).map(Pick::Tag),
    };
    of.unwrap_or(Pick::All)
}
