//! Reads XML up to the depth and the number of names that documents have.

use roxmltree::{Document, ParsingOptions};

const DEEPEST: usize = 256;
const NAMES_IN_ONE: usize = 256;
const SPACES_IN_SIGHT: usize = 128;
/// Of all the namespaces in sight of an element, each as it is written.
const BYTES_IN_SIGHT: usize = 16 * 1024;

pub(crate) fn parsed(text: &str) -> Option<Document<'_>> {
    parsed_with(text, ParsingOptions::default())
}

pub(crate) fn parsed_with<'a>(text: &'a str, options: ParsingOptions<'a>) -> Option<Document<'a>> {
    is_bounded(text).then(|| Document::parse_with_options(text, options).ok())?
}

fn is_bounded(text: &str) -> bool {
    let mut in_sight = vec![(0, 0)];
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let unread = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find(|(opens, _)| rest.starts_with(opens));
        if let Some((opens, shuts)) = unread {
            let Some((_, after)) = rest[opens.len()..].split_once(shuts) else {
                return false;
            };
            rest = after;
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
        let (spaces, bytes) = in_sight.last().copied().unwrap_or_default();
        let (spaces, bytes) = (spaces + tag.spaces, bytes + tag.bytes);
        let wide = tag.names > NAMES_IN_ONE || spaces > SPACES_IN_SIGHT || bytes > BYTES_IN_SIGHT;
        if wide || in_sight.len() > DEEPEST {
            return false;
        }
        if tag.kind == Kind::Opens {
            in_sight.push((spaces, bytes));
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
    /// How long the addresses of those namespaces are.
    bytes: usize,
}

impl Tag {
    fn read(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let mut tag = Self {
            kind: match bytes.get(1) {
                Some(b'/') => Kind::Closes,
                Some(b'!') => Kind::Declares,
                _ => Kind::Opens,
            },
            ends: 0,
            names: 0,
            spaces: 0,
            bytes: 0,
        };
        let mut quote = None;
        let mut names_a_space = false;
        for (at, one) in bytes.iter().enumerate() {
            match (quote, one) {
                (Some(open), _) if open == one => (quote, names_a_space) = (None, false),
                (Some(_), _) => tag.bytes += usize::from(names_a_space),
                (None, b'"' | b'\'') => quote = Some(one),
                (None, b'=') => tag.names += 1,
                (None, b'x') if bytes[at..].starts_with(b"xmlns") => {
                    tag.spaces += 1;
                    names_a_space = true;
                }
                // What a document type holds is told apart by itself.
                (None, b'>' | b'[') if *one == b'>' || tag.kind == Kind::Declares => {
                    if tag.kind == Kind::Opens && bytes[at - 1] == b'/' {
                        tag.kind = Kind::Whole;
                    }
                    tag.ends = at + 1;
                    return Some(tag);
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
