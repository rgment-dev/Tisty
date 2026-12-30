//! What the styles of a drawing ask to be drawn, each with what it may be of: more than it is, never less.

use std::collections::HashMap;

/// How many times what a paint leads to is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// Over the whole element.
    Once,
    /// In each thing inside it, which takes it from above.
    Each,
    /// At each point of each line inside it.
    Turns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Drawn<'a> {
    At(&'a str),
    /// An effect said by itself, with no address.
    Effect,
}

pub(super) type Paint<'a> = (Reach, Drawn<'a>);

fn reach_of(property: &str) -> Reach {
    match property {
        "fill" | "stroke" | "marker-start" | "marker-end" => Reach::Each,
        "marker" | "marker-mid" => Reach::Turns,
        _ => Reach::Once,
    }
}

/// Whether an attribute with that name is read as a style is.
pub(super) fn is_style(name: &str) -> bool {
    ["fill", "stroke", "clip-path", "filter", "cursor"].contains(&name)
        || name.starts_with("mask")
        || name.starts_with("marker")
}

/// One of a drawing passes to what is inside of it only when it is asked for.
fn stays(property: &str) -> bool {
    ["all", "clip-path", "filter", "backdrop-filter"].contains(&property)
        || ["mask", "background"]
            .iter()
            .any(|one| property.starts_with(one))
}

/// None for what cannot be told.
pub(super) fn paints<'a>(property: &str, said: &'a str) -> Option<Vec<Paint<'a>>> {
    let property = property.trim_start_matches("-webkit-");
    if stays(property) && said.to_ascii_lowercase().contains("inherit") {
        return None;
    }
    if !said.contains('(') {
        return Some(Vec::new());
    }
    let mut all = Vec::new();
    let mut pictures = false;
    let mut at = 0;
    while let Some(one) = said.as_bytes().get(at) {
        let next = match one {
            b'\\' => return None,
            b'"' | b'\'' => {
                let ends = past_string(said, at);
                let held = said[at + 1..ends].trim_start().to_ascii_lowercase();
                if pictures && held.starts_with("data:") {
                    return None;
                }
                ends
            }
            b'/' if said[at..].starts_with("/*") => past_comment(said, at),
            b'(' => match before(said, at).to_ascii_lowercase().as_str() {
                "url" => {
                    let (to, ends) = address(said, at)?;
                    all.push((reach_of(property), Drawn::At(to)));
                    ends
                }
                function => {
                    pictures |= function == "src" || function.ends_with("image-set");
                    if property.ends_with("filter") {
                        all.push((Reach::Once, Drawn::Effect));
                    }
                    at + 1
                }
            },
            _ => at + 1,
        };
        at = next;
    }
    // Any other property may take what is said under a name of its own.
    let named = property.starts_with("--") && !all.is_empty();
    (!named).then_some(all)
}

/// The paints of a list of declarations, as an element says them for itself.
pub(super) fn own(said: &str) -> Option<Vec<Paint<'_>>> {
    let mut sheet = Sheet::default();
    sheet.read(said, Some(Block::default()))?;
    Some(
        sheet
            .blocks
            .into_iter()
            .flat_map(|one| one.paints)
            .collect(),
    )
}

// The name right before a parenthesis.
fn before(said: &str, at: usize) -> &str {
    let from = said[..at]
        .bytes()
        .rposition(|one| !one.is_ascii_alphanumeric() && one != b'-' && one != b'_');
    &said[from.map_or(0, |from| from + 1).min(at)..at]
}

/// The address that opens there, and where it ends. None for one written in another way than it reads.
fn address(said: &str, opens: usize) -> Option<(&str, usize)> {
    let from = opens + 1;
    let from = from + (said[from..].len() - said[from..].trim_ascii_start().len());
    let (to, ends) = match said.as_bytes().get(from) {
        Some(b'"' | b'\'') => {
            let ends = past_string(said, from);
            (said[from + 1..ends].trim_end_matches(['"', '\'']), ends)
        }
        _ => {
            let ends = past_address(said, opens);
            (said[from.min(ends)..ends].trim_end_matches(')'), ends)
        }
    };
    (!to.contains('\\')).then_some((to, ends))
}

fn past_string(said: &str, opens: usize) -> usize {
    let bytes = said.as_bytes();
    let mut at = opens + 1;
    while let Some(one) = bytes.get(at) {
        match one {
            b'\\' => at += 1,
            b'\n' | b'\r' | b'\x0c' => return at,
            one if *one == bytes[opens] => return at + 1,
            _ => {}
        }
        at += 1;
    }
    said.len()
}

fn past_comment(said: &str, opens: usize) -> usize {
    let ends = said[opens + 2..].find("*/");
    ends.map_or(said.len(), |at| opens + 2 + at + 2)
}

fn past_address(said: &str, opens: usize) -> usize {
    let bytes = said.as_bytes();
    let mut at = opens + 1;
    while let Some(one) = bytes.get(at) {
        match one {
            b'\\' => at += 1,
            b')' => return at + 1,
            _ => {}
        }
        at += 1;
    }
    said.len()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Rule,
    /// It draws nothing by itself.
    Font,
    /// What it says is taken in turn, by whoever names it.
    Frames,
}

#[derive(Default)]
struct Block<'a> {
    kind: Kind,
    paints: Vec<Paint<'a>>,
}

#[derive(Default)]
pub(super) struct Sheet<'a> {
    blocks: Vec<Block<'a>>,
    of_all: Vec<usize>,
    by_class: HashMap<&'a str, Vec<usize>>,
    by_id: HashMap<&'a str, Vec<usize>>,
    by_tag: HashMap<String, Vec<usize>>,
}

impl<'a> Sheet<'a> {
    /// Nothing when what it does cannot be told.
    pub fn add(&mut self, said: &'a str) -> Option<()> {
        self.read(said, None)
    }

    fn read(&mut self, said: &'a str, within: Option<Block<'a>>) -> Option<()> {
        let mut opens: Vec<usize> = Vec::new();
        if let Some(within) = within {
            opens.push(self.blocks.len());
            self.blocks.push(within);
        }
        let least = opens.len();
        let (mut at, mut from, mut inside) = (0, 0, 0usize);
        while let Some(one) = said.as_bytes().get(at) {
            let next = match one {
                b'\\' => at + 2,
                b'"' | b'\'' => past_string(said, at),
                b'/' if said[at..].starts_with("/*") => past_comment(said, at),
                b'(' if before(said, at).eq_ignore_ascii_case("url") => {
                    let quoted = said[at + 1..].trim_ascii_start().starts_with(['"', '\'']);
                    match quoted {
                        true => {
                            inside += 1;
                            at + 1
                        }
                        false => past_address(said, at),
                    }
                }
                b'(' => {
                    inside += 1;
                    at + 1
                }
                b')' => {
                    inside = inside.saturating_sub(1);
                    at + 1
                }
                b'{' if inside == 0 => {
                    let nth = self.open(&said[from..at], opens.last().copied());
                    opens.push(nth);
                    from = at + 1;
                    from
                }
                b'}' | b';' if inside == 0 => {
                    self.declared(&said[from..at], opens.last().copied())?;
                    // Those an element says for itself are in no block that one of these could close.
                    if *one == b'}' && opens.len() > least {
                        opens.pop();
                    }
                    from = at + 1;
                    from
                }
                _ => at + 1,
            };
            at = next;
        }
        self.declared(said.get(from..).unwrap_or_default(), opens.last().copied())
    }

    fn open(&mut self, said: &'a str, within: Option<usize>) -> usize {
        let selector = past_blank(said);
        let nth = self.blocks.len();
        let above = within.map_or(Kind::Rule, |one| self.blocks[one].kind);
        let quiet = match selector.starts_with('@') {
            true => selector.to_ascii_lowercase(),
            false => String::new(),
        };
        let kind = match above {
            Kind::Rule if quiet.starts_with("@font-face") => Kind::Font,
            Kind::Rule if quiet.contains("keyframes") => Kind::Frames,
            above => above,
        };
        self.blocks.push(Block {
            kind,
            paints: Vec::new(),
        });
        if kind == Kind::Rule {
            match selector.starts_with('@') {
                true => self.of_all.push(nth),
                false => selector.split(',').for_each(|one| self.pick(one, nth)),
            }
        }
        nth
    }

    fn pick(&mut self, selector: &'a str, nth: usize) {
        let last = selector
            .rsplit(|one: char| one.is_ascii_whitespace() || ">+~".contains(one))
            .find(|one| !one.is_empty())
            .unwrap_or_default();
        let bare = last.split([':', '[']).next().unwrap_or_default();
        let odd = |one: char| !one.is_alphanumeric() && !"-_.#".contains(one);
        if last.contains(['\\', ')', ']', '"', '\'', '/']) || bare.contains(odd) {
            self.of_all.push(nth);
            return;
        }
        let (mark, rest) = match bare.chars().next() {
            Some(mark @ ('.' | '#')) => (mark, &bare[1..]),
            _ => (' ', bare),
        };
        let name = rest.split(['.', '#']).next().unwrap_or_default();
        let blocks = match (name.is_empty(), mark) {
            (true, _) => &mut self.of_all,
            (_, '.') => self.by_class.entry(name).or_default(),
            (_, '#') => self.by_id.entry(name).or_default(),
            _ => self.by_tag.entry(name.to_ascii_lowercase()).or_default(),
        };
        if blocks.last() != Some(&nth) {
            blocks.push(nth);
        }
    }

    fn declared(&mut self, said: &'a str, within: Option<usize>) -> Option<()> {
        let said = past_blank(said);
        if said.starts_with('@') {
            // What is brought from elsewhere never comes; what it brings within itself is not looked at.
            return (!said.to_ascii_lowercase().contains("data:")).then_some(());
        }
        let (Some(within), Some((property, value))) = (within, said.split_once(':')) else {
            return Some(());
        };
        let block = &mut self.blocks[within];
        if block.kind == Kind::Font {
            return Some(());
        }
        if property.contains(['\\', '/']) && value.contains('(') {
            return None;
        }
        let paints = paints(&property.trim_ascii().to_ascii_lowercase(), value)?;
        if block.kind == Kind::Frames && !paints.is_empty() {
            return None;
        }
        block.paints.extend(paints);
        Some(())
    }

    /// Those of the rules that may be of an element, by what it is called.
    pub fn of<'b>(
        &'b self,
        tag: &str,
        id: Option<&str>,
        classes: Option<&'b str>,
    ) -> impl Iterator<Item = Paint<'a>> + 'b {
        let classes = classes.unwrap_or_default().split_ascii_whitespace();
        let by_class = classes.filter_map(|one| self.by_class.get(one));
        let by_id = id.and_then(|id| self.by_id.get(id));
        let by_tag = self.by_tag.get(&tag.to_ascii_lowercase());
        let some = by_class.chain(by_id).chain(by_tag);
        let all = some.chain([&self.of_all]).flatten();
        all.flat_map(|nth| self.blocks[*nth].paints.iter().copied())
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|one| one.paints.is_empty())
    }
}

fn past_blank(said: &str) -> &str {
    let mut said = said.trim_ascii_start();
    while said.starts_with("/*") {
        said = said[past_comment(said, 0)..].trim_ascii_start();
    }
    said
}
