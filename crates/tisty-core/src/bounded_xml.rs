//! Reads XML whose memory grows with its size: each element is given again all the names in sight of it.

use roxmltree::{Document, ParsingOptions};

const DEEPEST: usize = 256;
const NAMES_IN_ONE: usize = 1024;
const NAMES_GIVEN_AT_MOST: usize = 4 * 1024 * 1024;

pub(crate) fn parsed(text: &str) -> Option<Document<'_>> {
    parsed_with(text, ParsingOptions::default())
}

pub(crate) fn parsed_with<'a>(text: &'a str, options: ParsingOptions<'a>) -> Option<Document<'a>> {
    is_bounded(text).then(|| Document::parse_with_options(text, options).ok())?
}

fn is_bounded(text: &str) -> bool {
    let mut in_sight = vec![0];
    let mut given = 0;
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let unread = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find(|(opens, _)| rest.starts_with(opens));
        if let Some((_, shuts)) = unread {
            let Some(at) = rest.find(shuts) else {
                return false;
            };
            rest = &rest[at + shuts.len()..];
            continue;
        }
        let Some(tag) = Tag::read(rest) else {
            return false;
        };
        rest = &rest[tag.ends..];
        match tag.kind {
            Kind::Closes => {
                in_sight.pop();
                continue;
            }
            Kind::Declares => continue,
            Kind::Opens | Kind::Whole => {}
        }
        let all = in_sight.last().unwrap_or(&0) + tag.spaces;
        if tag.spaces > 0 {
            given += all;
        }
        if tag.names > NAMES_IN_ONE || given > NAMES_GIVEN_AT_MOST || in_sight.len() > DEEPEST {
            return false;
        }
        if tag.kind == Kind::Opens {
            in_sight.push(all);
        }
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Opens,
    Closes,
    Whole,
    Declares,
}

struct Tag {
    kind: Kind,
    ends: usize,
    names: usize,
    spaces: usize,
}

impl Tag {
    fn read(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let (mut names, mut spaces) = (0, 0);
        let mut quote = None;
        for (at, one) in bytes.iter().enumerate() {
            match (quote, one) {
                (Some(open), _) if open == one => quote = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quote = Some(one),
                (None, b'=') => names += 1,
                (None, b'x') if bytes[at..].starts_with(b"xmlns") => spaces += 1,
                (None, b'>') => {
                    let kind = match (bytes.get(1), bytes[at - 1]) {
                        (Some(b'/'), _) => Kind::Closes,
                        (Some(b'!'), _) => Kind::Declares,
                        (_, b'/') => Kind::Whole,
                        _ => Kind::Opens,
                    };
                    return Some(Self {
                        kind,
                        ends: at + 1,
                        names,
                        spaces,
                    });
                }
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "bounded_xml_test.rs"]
mod tests;
