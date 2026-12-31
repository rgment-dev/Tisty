//! A key or an item of a list, in a file of settings.

use std::ops::Range;

use super::json::past;
use super::tree::{Kids, Node, Reach};
use super::{BOM, Hit, Laid, Made, Seen, Unfit, json, newline};

pub struct Sheet<'a> {
    text: &'a str,
    /// The way to what holds the key, or to the list.
    holder: &'a [String],
    /// `None` for an item.
    name: Option<&'a str>,
    root: Node,
}

struct Added {
    at: usize,
    made: Made,
    piece: String,
}

pub fn read(text: &str) -> Option<Node> {
    match blank(text) {
        true => json::read("{}"),
        false => json::read(text).filter(|one| one.members().is_some()),
    }
}

// Two ways to write one thing are the same thing to whatever reads the file.
fn meaning(node: &Node, text: &str) -> String {
    match &node.kids {
        Kids::Object(all) => {
            let mut said: Vec<String> = all
                .iter()
                .map(|one| format!("{:?}:{}", one.name, meaning(&one.node, text)))
                .collect();
            said.sort();
            format!("{{{}}}", said.join(","))
        }
        Kids::List(all) => {
            let said: Vec<String> = all.iter().map(|one| meaning(one, text)).collect();
            format!("[{}]", said.join(","))
        }
        Kids::None => {
            let raw = &text[node.span.clone()];
            serde_json::from_str::<serde_json::Value>(raw)
                .map_or_else(|_| raw.to_owned(), |one| one.to_string())
        }
    }
}

fn means(text: &str) -> Option<String> {
    let node = json::read(text).filter(|one| one.span == (0..text.len()))?;
    Some(meaning(&node, text))
}

impl<'a> Sheet<'a> {
    pub fn read(
        text: &'a str,
        (holder, name): &'a (Vec<String>, Option<String>),
    ) -> Result<Self, Unfit> {
        let root = read(text).ok_or(Unfit::Unreadable)?;
        Ok(Self {
            text,
            holder,
            name: name.as_deref(),
            root,
        })
    }

    fn holds(&self) -> Result<Option<&Node>, Unfit> {
        match self.root.reach(self.holder) {
            Reach::There(node) => {
                let right = match self.name {
                    Some(_) => node.members().is_some(),
                    None => node.list().is_some(),
                };
                right.then_some(Some(node)).ok_or(Unfit::Place)
            }
            Reach::Missing(..) => Ok(None),
            Reach::Blocked | Reach::Twice => Err(Unfit::Place),
        }
    }

    pub fn seen(&self, left: Option<&str>, words: Option<&str>) -> Result<Seen, Unfit> {
        let words = match words {
            Some(words) => Some((tight(words), means(words).ok_or(Unfit::Words)?)),
            None => None,
        };
        let left = left.map(|left| (tight(left), means(left)));
        let Some(holder) = self.holds()? else {
            return Ok(Seen::default());
        };
        let hit = |nth: usize, one: &Node| {
            let raw = tight(&self.text[one.span.clone()]);
            Hit {
                nth,
                span: one.span.clone(),
                as_left: left.as_ref().is_some_and(|(left, _)| *left == raw),
                as_words: words.as_ref().is_some_and(|(words, _)| *words == raw),
            }
        };
        let hits = match &holder.kids {
            Kids::Object(all) => (all.iter().enumerate())
                .filter(|(_, one)| Some(one.name.as_str()) == self.name)
                .map(|(nth, one)| hit(nth, &one.node))
                .collect(),
            Kids::List(all) => (all.iter().enumerate())
                .filter(|(_, one)| {
                    let said = meaning(one, self.text);
                    words.as_ref().is_some_and(|(_, words)| *words == said)
                        || left
                            .as_ref()
                            .is_some_and(|(_, left)| left.as_ref() == Some(&said))
                })
                .map(|(nth, one)| hit(nth, one))
                .collect(),
            Kids::None => return Err(Unfit::Place),
        };
        // Said twice, most programs keep the last one; two items that say the same are both there.
        Ok(Seen {
            hits,
            last_wins: self.name.is_some(),
            bare: self.name.is_none() && holder.many() == 0,
        })
    }

    pub fn put(&self, words: &str) -> Result<Laid, Unfit> {
        let added = match self.holds()?.filter(|_| self.name.is_none()) {
            Some(list) => self.pushed(list, words)?,
            None => self.member(words)?,
        };
        let text = format!(
            "{}{}{}{}{}",
            &self.text[..added.at],
            added.made.lead,
            added.piece,
            added.made.trail,
            &self.text[added.at + added.made.old.len()..]
        );
        let from = added.at + added.made.lead.len();
        let span = from..from + added.piece.len();
        let nth = self.place_of(&text, &span)?;
        self.only_beside(&self.root.told(self.text), &text, nth, added.made.levels)?;
        Ok(Laid {
            text,
            said: added.piece,
            made: added.made,
        })
    }

    pub fn change(&self, hit: &Hit, words: &str) -> Result<(String, String), Unfit> {
        let raw = self.text.as_bytes();
        let from = hit.span.start;
        let line = self.text[..from].rfind('\n').map_or(0, |at| at + 1);
        let pad: String = blanks_at(raw, line);
        let piece = self.laid(words, &pad);
        let text = format!(
            "{}{piece}{}",
            &self.text[..from],
            &self.text[hit.span.end..]
        );
        let nth = self.place_of(&text, &(from..from + piece.len()))?;
        if nth != hit.nth {
            return Err(Unfit::Drifts);
        }
        let was = self.root.clone().without(self.holder, nth, 0);
        self.only_beside(&was.told(self.text), &text, nth, 0)?;
        Ok((text, piece))
    }

    pub fn take(&self, hit: &Hit, made: &Made) -> Result<String, Unfit> {
        let told = |levels| {
            let left = self.root.clone().without(self.holder, hit.nth, levels);
            left.told(self.text)
        };
        let fits = |text: &str, levels| {
            let now = read(text).map(|one| one.told(text));
            now == Some(told(levels))
        };
        let back = self.back(hit, made);
        let (mut text, mut levels) = match back.filter(|text| fits(text, made.levels)) {
            Some(back) => (back, made.levels),
            None => (self.cut(self.text, self.holder, hit.nth)?, 0),
        };
        while levels < (made.levels + made.heir).min(self.holder.len()) {
            let root = read(&text).ok_or(Unfit::Drifts)?;
            let (name, above) =
                (self.holder[..self.holder.len() - levels].split_last()).ok_or(Unfit::Drifts)?;
            let Reach::There(holder) = root.reach(above) else {
                break;
            };
            let all = holder.members().unwrap_or_default();
            let Some(nth) = all.iter().position(|one| one.name == *name) else {
                break;
            };
            if !self.emptied(&all[nth].node, &text) {
                break;
            }
            text = self.cut(&text, above, nth)?;
            levels += 1;
        }
        let clean = fits(&text, levels) && self.noted(hit) == json::comments(&text).concat();
        clean.then_some(text).ok_or(Unfit::Drifts)
    }

    fn items(&self) -> &[Node] {
        let list = self.holds().ok().flatten();
        list.and_then(Node::list).unwrap_or_default()
    }

    pub fn many(&self) -> usize {
        self.items().len()
    }

    /// Which items of the list say the same as those words, however they are written.
    pub fn like(&self, says: &str) -> Vec<usize> {
        let Some(says) = means(says.trim()) else {
            return Vec::new();
        };
        let like = |one: &Node| meaning(one, self.text) == says;
        let all = self.items().iter().enumerate();
        all.filter(|(_, one)| like(one))
            .map(|(nth, _)| nth)
            .collect()
    }

    pub fn said(&self, nth: usize) -> Option<&'a str> {
        let one = self.items().get(nth)?;
        Some(&self.text[one.span.clone()])
    }

    /// The file without one item, and nothing else less in it.
    pub fn out(&self, nth: usize) -> Result<String, Unfit> {
        let span = self.items().get(nth).ok_or(Unfit::Drifts)?.span.clone();
        let hit = Hit {
            nth,
            span,
            as_left: false,
            as_words: false,
        };
        let text = self.cut(self.text, self.holder, nth)?;
        let left = self.root.clone().without(self.holder, nth, 0);
        let same = read(&text).map(|one| one.told(&text)) == Some(left.told(self.text));
        let clean = same && self.noted(&hit) == json::comments(&text).concat();
        clean.then_some(text).ok_or(Unfit::Drifts)
    }

    // All that the person noted, which is never taken with the piece.
    fn noted(&self, hit: &Hit) -> String {
        let (head, tail) = (&self.text[..hit.span.start], &self.text[hit.span.end..]);
        json::comments(&format!("{head}0{tail}")).concat()
    }

    // Undone to the byte, while nobody wrote right around it since.
    fn back(&self, hit: &Hit, made: &Made) -> Option<String> {
        if made.lead.is_empty() {
            return None;
        }
        let above = self.holder.len().checked_sub(made.levels)?;
        let Reach::There(outer) = self.root.reach(&self.holder[..above]) else {
            return None;
        };
        if made.alone && outer.many() != 1 {
            return None;
        }
        let (head, tail) = (&self.text[..hit.span.start], &self.text[hit.span.end..]);
        let head = head.strip_suffix(made.lead.as_str())?;
        let tail = tail.strip_prefix(made.trail.as_str())?;
        // The blanks before what closes it may open a line of the person's by now.
        let laid =
            made.alone && !made.lead.starts_with('{') && made.trail.ends_with([' ', '\t', '\n']);
        if laid && !tail.trim_start_matches([' ', '\t']).starts_with([']', '}']) {
            return None;
        }
        Some(format!("{head}{}{tail}", made.old))
    }

    fn emptied(&self, node: &Node, text: &str) -> bool {
        let bare = node.kids != Kids::None && node.many() == 0;
        bare && text[node.span.start + 1..node.span.end - 1]
            .trim()
            .is_empty()
    }

    fn cut(&self, text: &str, holder: &[String], nth: usize) -> Result<String, Unfit> {
        let root = read(text).ok_or(Unfit::Drifts)?;
        let Reach::There(node) = root.reach(holder) else {
            return Err(Unfit::Drifts);
        };
        let wholes: Vec<Range<usize>> = match &node.kids {
            Kids::Object(all) => all.iter().map(|one| one.whole()).collect(),
            Kids::List(all) => all.iter().map(|one| one.span.clone()).collect(),
            Kids::None => return Err(Unfit::Drifts),
        };
        cut_of(text, &wholes, nth).ok_or(Unfit::Drifts)
    }

    fn place_of(&self, text: &str, span: &Range<usize>) -> Result<usize, Unfit> {
        let root = read(text).ok_or(Unfit::Drifts)?;
        let Reach::There(holder) = root.reach(self.holder) else {
            return Err(Unfit::Drifts);
        };
        let nth = match &holder.kids {
            Kids::Object(all) => all.iter().position(|one| one.node.span == *span),
            Kids::List(all) => all.iter().position(|one| one.span == *span),
            Kids::None => None,
        };
        nth.ok_or(Unfit::Drifts)
    }

    // Read back apart from what wrote it: all that is not the piece still says what it said.
    fn only_beside(&self, was: &str, now: &str, nth: usize, levels: usize) -> Result<(), Unfit> {
        let root = read(now).ok_or(Unfit::Drifts)?;
        let beside = root.without(self.holder, nth, levels).told(now);
        (beside == was).then_some(()).ok_or(Unfit::Drifts)
    }

    fn laid(&self, words: &str, pad: &str) -> String {
        let end = format!("{}{pad}", newline(self.text));
        let lines: Vec<&str> = words.trim().lines().collect();
        lines.join(&end)
    }

    fn pushed(&self, list: &Node, words: &str) -> Result<Added, Unfit> {
        let span = list.span.clone();
        let all = list.list().ok_or(Unfit::Place)?;
        let Some(last) = all.last().map(|one| one.span.clone()) else {
            return Ok(self.first_in(span, "", "", words, 0));
        };
        let text = self.text;
        let next = past(text, last.end).ok_or(Unfit::Drifts)?;
        let trailing = text.as_bytes().get(next) == Some(&b',');
        let from = if trailing { next + 1 } else { last.end };
        let plain = !text[span.clone()].contains('\n')
            && !words.trim().contains('\n')
            && all.iter().all(|one| one.kids == Kids::None);
        if plain {
            return Ok(Added {
                at: from,
                made: Made {
                    lead: if trailing { " " } else { ", " }.to_owned(),
                    trail: if trailing { "," } else { "" }.to_owned(),
                    ..Made::default()
                },
                piece: words.trim().to_owned(),
            });
        }
        // What the person noted beside the last one stays beside it.
        let beside = self.beside(from);
        let pad = self.pad_in(&span, all.first().map(|one| one.span.clone()));
        let comma = if trailing { "" } else { "," };
        Ok(Added {
            at: from,
            made: Made {
                lead: format!("{comma}{beside}{}{pad}", newline(text)),
                trail: if trailing { "," } else { "" }.to_owned(),
                old: beside.to_owned(),
                ..Made::default()
            },
            piece: self.laid(words, &pad),
        })
    }

    // A comment that goes on in the same line.
    fn beside(&self, from: usize) -> &'a str {
        let text = self.text;
        let line = text[from..].find('\n').map_or(text.len(), |at| from + at);
        let line = line - usize::from(text[from..line].ends_with('\r'));
        let past = past(&text[..line], from);
        match past == Some(line) && !text[from..line].trim().is_empty() {
            true => &text[from..line],
            false => "",
        }
    }

    fn pad_in(&self, holder: &Range<usize>, first: Option<Range<usize>>) -> String {
        let raw = self.text.as_bytes();
        let line = |at: usize| self.text[..at].rfind('\n').map_or(0, |at| at + 1);
        if let Some(first) = first {
            let from = line(first.start);
            if from > holder.start && self.text[from..first.start].trim().is_empty() {
                return blanks_at(raw, from);
            }
        }
        format!("{}{}", blanks_at(raw, line(holder.start)), self.step())
    }

    fn step(&self) -> &'static str {
        if self.text.contains("\n\t") {
            "\t"
        } else {
            "  "
        }
    }

    /// Into what holds nothing yet. `open` and `shut` go around the words.
    fn first_in(
        &self,
        span: Range<usize>,
        open: &str,
        shut: &str,
        words: &str,
        levels: usize,
    ) -> Added {
        let (text, end) = (self.text, span.end - 1);
        let inside = &text[span.start + 1..end];
        let from = span.start + 1 + inside.trim_end().len();
        let pad = self.pad_in(&span, None);
        let near = pad.strip_suffix(self.step()).unwrap_or_default();
        let line = newline(text);
        let ends = match text[from..end].contains('\n') {
            true => String::new(),
            false => format!("{line}{near}"),
        };
        Added {
            at: from,
            made: Made {
                lead: format!("{line}{pad}{open}"),
                trail: format!("{shut}{ends}"),
                levels,
                alone: true,
                ..Made::default()
            },
            piece: self.laid(words, &format!("{pad}{}", self.step().repeat(levels))),
        }
    }

    fn member(&self, words: &str) -> Result<Added, Unfit> {
        let steps: Vec<String> = (self.holder.iter().map(String::as_str))
            .chain(self.name)
            .map(str::to_owned)
            .collect();
        let Reach::Missing(node, deep) = self.root.reach(&steps) else {
            return Err(Unfit::Place);
        };
        let names = &steps[deep..];
        let levels = names.len() - usize::from(self.name.is_some());
        if blank(self.text) {
            return Ok(self.whole(names, words, levels));
        }
        let span = node.span.clone();
        let all = node.members().ok_or(Unfit::Place)?;
        let pad = self.pad_in(&span, all.first().map(|one| one.key.clone()));
        let (open, shut) = self.around(names, &pad);
        if all.is_empty() {
            return Ok(self.first_in(span, &open, &shut, words, levels));
        }
        let from = span.start + 1;
        let from = from + self.beside(from).len();
        let line = newline(self.text);
        Ok(Added {
            at: from,
            made: Made {
                lead: format!("{line}{pad}{open}"),
                trail: format!("{shut},"),
                levels,
                ..Made::default()
            },
            piece: self.laid(words, &format!("{pad}{}", self.step().repeat(levels))),
        })
    }

    fn whole(&self, names: &[String], words: &str, levels: usize) -> Added {
        let line = newline(self.text);
        let mark = self.text.len() - self.text.trim_start_matches(BOM).len();
        let step = self.step();
        let (open, shut) = self.around(names, step);
        let ends = match self.text[mark..].starts_with(['\n', '\r']) {
            true => "",
            false => line,
        };
        Added {
            at: mark,
            made: Made {
                lead: format!("{{{line}{step}{open}"),
                trail: format!("{shut}{line}}}{ends}"),
                levels,
                alone: true,
                ..Made::default()
            },
            piece: self.laid(words, &step.repeat(levels + 1)),
        }
    }

    // The names on the way to the words, each in its own line.
    fn around(&self, names: &[String], pad: &str) -> (String, String) {
        let (line, step) = (newline(self.text), self.step());
        let deeper = |deep: usize| format!("{line}{pad}{}", step.repeat(deep));
        let (mut open, mut shut) = (String::new(), String::new());
        for (deep, name) in names.iter().enumerate() {
            if deep > 0 {
                open.push_str(&format!("{{{}", deeper(deep)));
                shut.insert_str(0, &format!("{}}}", deeper(deep - 1)));
            }
            open.push_str(&format!("{}: ", serde_json::Value::from(name.as_str())));
        }
        if self.name.is_none() {
            open.push_str(&format!("[{}", deeper(names.len())));
            shut.insert_str(0, &format!("{}]", deeper(names.len().saturating_sub(1))));
        }
        (open, shut)
    }
}

fn blank(text: &str) -> bool {
    text.trim_start_matches(BOM).trim().is_empty()
}

fn blanks_at(raw: &[u8], from: usize) -> String {
    raw[from..]
        .iter()
        .take_while(|one| matches!(one, b' ' | b'\t'))
        .map(|one| char::from(*one))
        .collect()
}

fn tight(text: &str) -> String {
    let raw = text.as_bytes();
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    while at < raw.len() {
        let to = match raw[at] {
            b'"' => {
                let mut to = at + 1;
                while to < raw.len() && raw[to] != b'"' {
                    to += 1 + usize::from(raw[to] == b'\\');
                }
                (to + 1).min(raw.len())
            }
            one if one.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            b'/' if raw.get(at + 1) == Some(&b'/') => {
                let to = text[at..].find('\n').map_or(raw.len(), |to| at + to);
                out.push_str(text[at..to].trim_end());
                out.push('\n');
                at = to;
                continue;
            }
            b'/' if raw.get(at + 1) == Some(&b'*') => text[at + 2..]
                .find("*/")
                .map_or(raw.len(), |to| at + to + 4),
            _ => (at + 1..=raw.len())
                .find(|to| text.is_char_boundary(*to))
                .unwrap_or(raw.len()),
        };
        out.push_str(text.get(at..to).unwrap_or_default());
        at = to;
    }
    out
}

// A line that is left with nothing goes too.
fn tidied(text: String, at: usize) -> String {
    let from = text[..at].rfind('\n').map_or(0, |one| one + 1);
    let to = text[at..].find('\n').map_or(text.len(), |one| at + one + 1);
    match text[from..to].trim().is_empty() && from > 0 {
        true => format!("{}{}", &text[..from], &text[to..]),
        false => text,
    }
}

fn cut_of(text: &str, all: &[Range<usize>], nth: usize) -> Option<String> {
    let whole = all.get(nth)?.clone();
    let comma = |from: usize| {
        let at = past(text, from)?;
        (text.as_bytes().get(at) == Some(&b',')).then_some(at)
    };
    let apart = |from: usize, to: usize| text[from..to].trim().is_empty();
    let mut kept = text.to_owned();
    if let Some(after) = comma(whole.end) {
        // One in a line of its own keeps the blanks that open it.
        let next = all.get(nth + 1).map(|one| one.start);
        let next = next.filter(|to| !text[after..*to].contains('\n'));
        if let Some(next) = next.filter(|to| apart(whole.end, after) && apart(after + 1, *to)) {
            kept.replace_range(whole.start..next, "");
            return Some(kept);
        }
        kept.replace_range(after..=after, "");
    } else if let Some(before) = nth.checked_sub(1).and_then(|at| comma(all[at].end)) {
        if apart(before + 1, whole.start) {
            kept.replace_range(before..whole.end, "");
            return Some(kept);
        }
        kept.replace_range(whole.clone(), "");
        kept.replace_range(before..=before, "");
        return Some(tidied(kept, whole.start - 1));
    }
    kept.replace_range(whole.clone(), "");
    Some(tidied(kept, whole.start))
}
