//! JSON as programs keep their settings in it, with comments and a comma after the last thing.

use std::ops::Range;

use super::tree::{Kids, Member, Node};

const DEEPEST: usize = 128;
const BOM: &str = "\u{feff}";

/// Past the blanks and the comments, or `None` where a comment never closes.
pub fn past(text: &str, mut at: usize) -> Option<usize> {
    let raw = text.as_bytes();
    loop {
        while matches!(raw.get(at), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            at += 1;
        }
        let rest = &raw[at..];
        if rest.starts_with(b"//") {
            at += rest
                .iter()
                .position(|one| *one == b'\n')
                .unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            at += 2 + text[at + 2..].find("*/")? + 2;
        } else {
            return Some(at);
        }
    }
}

/// Everything that is noted in it, in its order.
pub fn comments(text: &str) -> Vec<&str> {
    let (raw, mut all, mut at) = (text.as_bytes(), Vec::new(), 0);
    while at < raw.len() {
        let from = at;
        match raw[at] {
            b'"' => {
                at += 1;
                while at < raw.len() && raw[at] != b'"' {
                    at += 1 + usize::from(raw[at] == b'\\');
                }
                at += 1;
            }
            b'/' if raw[at..].starts_with(b"//") => {
                at += text[at..].find('\n').unwrap_or(raw.len() - at);
                all.push(text[from..at].trim_end());
            }
            b'/' if raw[at..].starts_with(b"/*") => {
                let ends = text[at + 2..].find("*/").map(|to| at + to + 4);
                at = ends.unwrap_or(raw.len());
                all.push(&text[from..at]);
            }
            _ => at += 1,
        }
    }
    all
}

pub fn read(text: &str) -> Option<Node> {
    let mut reader = Reader {
        text,
        at: if text.starts_with(BOM) { BOM.len() } else { 0 },
    };
    let node = reader.value(0)?;
    (reader.next()? == text.len()).then_some(node)
}

/// Each text it holds as a value and where it is, in its order. Names are not values.
pub fn texts(text: &str) -> Vec<(Range<usize>, String)> {
    let mut all = Vec::new();
    if let Some(node) = read(text) {
        gathered(&node, text, &mut all);
    }
    all
}

fn gathered(node: &Node, text: &str, all: &mut Vec<(Range<usize>, String)>) {
    match &node.kids {
        Kids::Object(kids) => kids.iter().for_each(|one| gathered(&one.node, text, all)),
        Kids::List(kids) => kids.iter().for_each(|one| gathered(one, text, all)),
        Kids::None => {
            let said = serde_json::from_str(&text[node.span.clone()]);
            all.extend(said.ok().map(|said| (node.span.clone(), said)));
        }
    }
}

/// As every program reads it, with no comments and no comma too many. One with nothing yet counts as such.
pub fn plain(text: &str) -> bool {
    let text = text.trim_start_matches(BOM);
    text.trim().is_empty() || serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok()
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<usize> {
        self.at = past(self.text, self.at)?;
        Some(self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn eats(&mut self, one: u8) -> bool {
        let there = self.peek() == Some(one);
        self.at += usize::from(there);
        there
    }

    fn value(&mut self, deep: usize) -> Option<Node> {
        let from = self.next()?;
        if deep > DEEPEST {
            return None;
        }
        let kids = match self.peek()? {
            b'{' => Kids::Object(self.each(b'}', |one| one.member(deep))?),
            b'[' => Kids::List(self.each(b']', |one| one.value(deep + 1))?),
            b'"' => {
                self.string()?;
                Kids::None
            }
            _ => {
                let rest = &self.text[from..];
                let ends = |one: char| ",]}/".contains(one) || one.is_ascii_whitespace();
                let said = &rest[..rest.find(ends).unwrap_or(rest.len())];
                serde_json::from_str::<serde::de::IgnoredAny>(said).ok()?;
                self.at += said.len();
                Kids::None
            }
        };
        Some(Node {
            span: from..self.at,
            kids,
        })
    }

    fn each<T>(&mut self, shut: u8, one: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        self.at += 1;
        let mut all = Vec::new();
        loop {
            self.next()?;
            if self.eats(shut) {
                return Some(all);
            }
            all.push(one(self)?);
            self.next()?;
            if !self.eats(b',') {
                return self.eats(shut).then_some(all);
            }
        }
    }

    fn member(&mut self, deep: usize) -> Option<Member> {
        let key = self.string()?;
        self.next()?;
        if !self.eats(b':') {
            return None;
        }
        let said = &self.text[key.clone()];
        // Half an emoji is a name some programs write and no text can hold.
        let name = serde_json::from_str(said).unwrap_or_else(|_| said.to_owned());
        Some(Member {
            name,
            key,
            node: self.value(deep + 1)?,
        })
    }

    fn string(&mut self) -> Option<Range<usize>> {
        let (from, raw) = (self.at, self.text.as_bytes());
        if !self.eats(b'"') {
            return None;
        }
        loop {
            match raw.get(self.at)? {
                b'\\' => self.at += 2,
                b'"' => break,
                _ => self.at += 1,
            }
        }
        self.at += 1;
        let said = self.text.get(from..self.at)?;
        serde_json::from_str::<serde::de::IgnoredAny>(said).ok()?;
        Some(from..self.at)
    }
}
