//! How much there is to draw in a picture made of lines: a piece counts each time that another uses it.

mod held;
mod sheet;

use std::collections::HashMap;

use roxmltree::{Node, NodeId, ParsingOptions};

use crate::bounded_xml::parsed_with;
use held::{held, unescaped};
use sheet::{Drawn, Paint, Reach, Sheet, is_style, own, paints};

const MOST_STROKES: u64 = 100_000;
const MOST_NODES: u32 = 200_000;
const MOST_PIXELS: u64 = 40_000_000;
/// How much is looked at to tell it, in bytes.
const MOST_WORK: u64 = 10_000_000;
/// What one paint of an element takes, in the same.
const OF_A_PAINT: usize = 16;
const DEEPEST: usize = 100;
/// Pictures inside of pictures.
const DEEPEST_HELD: usize = 3;
/// So many bytes of a line are one stroke more.
const BYTES_IN_ONE: usize = 256;
const PIXELS_IN_ONE: u64 = 100_000;
const WRITTEN_BY_NAME_AT_MOST: usize = 4 * 1024 * 1024;

const OF_LINES: &str = "http://www.w3.org/2000/svg";
const OF_LINKS: &str = "http://www.w3.org/1999/xlink";

/// What only whoever reads pictures knows.
#[derive(Clone, Copy)]
pub struct Eyes<'a> {
    /// What some letters in base64 say.
    pub bytes: &'a dyn Fn(&[u8]) -> Option<Vec<u8>>,
    /// How many pixels a picture is made of. None for one of no kind known.
    pub pixels: &'a dyn Fn(&[u8]) -> Option<u64>,
}

pub fn draws_too_much(svg: &[u8], eyes: Eyes<'_>) -> bool {
    let mut left = Left {
        pixels: MOST_PIXELS,
        work: MOST_WORK,
    };
    strokes_in(svg, eyes, &mut left, 0).is_none_or(|all| all > MOST_STROKES)
}

/// What may still be looked at, in it and in every picture inside of it.
struct Left {
    pixels: u64,
    work: u64,
}

impl Left {
    fn worked(&mut self, much: usize) -> Option<()> {
        self.work = self.work.checked_sub(much as u64)?;
        Some(())
    }
}

/// None for what cannot be told, and past what is looked at.
fn strokes_in(svg: &[u8], eyes: Eyes<'_>, left: &mut Left, deep: usize) -> Option<u64> {
    let text = str::from_utf8(svg).ok().filter(|text| is_plain(text))?;
    left.worked(text.len())?;
    let options = ParsingOptions {
        allow_dtd: true,
        nodes_limit: MOST_NODES,
        ..Default::default()
    };
    let read = parsed_with(text, options)?;
    let root = read.root_element();
    let mut named = HashMap::new();
    let mut sheets = Vec::new();
    for one in root.descendants().filter(Node::is_element) {
        if let Some(id) = said_by(one, "id") {
            named.entry(id).or_insert(one);
        }
        if one.tag_name().name().eq_ignore_ascii_case("style") {
            let inside = one.descendants().filter(Node::is_text);
            sheets.push(inside.filter_map(|one| one.text()).collect::<String>());
        }
    }
    let mut sheet = Sheet::default();
    for one in &sheets {
        sheet.add(one)?;
    }
    let mut weights = Weights {
        named,
        plain: sheet.is_empty(),
        sheet: &sheet,
        known: HashMap::new(),
        pictures: HashMap::new(),
        eyes,
        left,
        inside: deep,
    };
    weights.of(root, 0).map(|weight| weight.all)
}

/// Whether what is written is all there is: names that stand for more of it are few and short, and none gives an
/// element what it does not say.
fn is_plain(text: &str) -> bool {
    if text.contains("<!ATTLIST") || text.contains("<?xml-stylesheet") {
        return false;
    }
    let mut longest = 0;
    for one in text.split("<!ENTITY").skip(1) {
        let Some(at) = one.find(['"', '\'']) else {
            return false;
        };
        let (quote, value) = one[at..].split_at(1);
        let Some((value, _)) = value.split_once(quote) else {
            return false;
        };
        if value.contains(['<', '&', '%']) {
            return false;
        }
        longest = longest.max(value.len());
    }
    longest * text.matches('&').count() <= WRITTEN_BY_NAME_AT_MOST
}

fn said_by<'a>(node: Node<'a, 'a>, name: &str) -> Option<&'a str> {
    let mut all = node.attributes();
    let one = all.find(|one| one.name() == name && one.namespace().is_none());
    one.map(|one| one.value())
}

/// What a page draws apart before putting it in its place, in strokes.
fn apart(tag: &str) -> u64 {
    match tag {
        "mask" => 100,
        "filter" => EFFECT,
        "pattern" => 10,
        "clipPath" => 5,
        _ if tag.starts_with("fe") => 20,
        _ => 0,
    }
}

const EFFECT: u64 = 60;
const PAINTS_ALONE: [&str; 2] = ["linearGradient", "radialGradient"];
/// So many of its stops are one stroke more.
const STOPS_IN_ONE: u64 = 64;
/// Only what uses them draws them.
const WAITS: [&str; 13] = [
    "clipPath",
    "defs",
    "desc",
    "filter",
    "linearGradient",
    "marker",
    "mask",
    "metadata",
    "pattern",
    "radialGradient",
    "style",
    "symbol",
    "title",
];
const CHANGES: [&str; 4] = ["animate", "set", "animateMotion", "animateTransform"];
const SHOWS: [&str; 5] = ["src", "srcset", "poster", "data", "background"];

fn waits(node: Node<'_, '_>) -> bool {
    let name = node.tag_name();
    name.namespace() == Some(OF_LINES) && WAITS.contains(&name.name())
}

/// How many points a line has, or more.
fn turns_of(line: &str) -> u64 {
    let mut within = false;
    let mut all = 1;
    for one in line.bytes() {
        let digit = one.is_ascii_digit();
        all += u64::from(one.is_ascii_alphabetic() || (digit && !within));
        within = digit;
    }
    all
}

#[derive(Debug, Clone, Copy)]
struct Weight {
    all: u64,
    /// The things inside of it, those another lends it too.
    pieces: u64,
    /// The points of all their lines.
    turns: u64,
}

struct Weights<'a, 'b> {
    named: HashMap<&'a str, Node<'a, 'a>>,
    sheet: &'a Sheet<'a>,
    plain: bool,
    /// Nothing of one that is being weighed.
    known: HashMap<NodeId, Option<Weight>>,
    /// By where the address is written.
    pictures: HashMap<usize, u64>,
    eyes: Eyes<'b>,
    left: &'b mut Left,
    inside: usize,
}

impl<'a> Weights<'a, '_> {
    /// None past how deep anybody draws, for one that comes back to itself, and for what cannot be told.
    fn of(&mut self, node: Node<'a, 'a>, deep: usize) -> Option<Weight> {
        if let Some(known) = self.known.get(&node.id()) {
            return *known;
        }
        if deep > DEEPEST {
            return None;
        }
        self.known.insert(node.id(), None);
        let tag = node.tag_name().name();
        let line = said_by(node, "d").or(said_by(node, "points"));
        let mut bytes: usize = node.attributes().map(|one| one.value().len()).sum();
        self.left.worked(bytes)?;
        let mut weight = Weight {
            all: 1 + apart(tag),
            pieces: 1,
            turns: line.map_or(1, turns_of),
        };
        for one in node.children() {
            match one.is_element() {
                true if waits(one) => {}
                true => weight.takes(self.of(one, deep + 1)?),
                false => bytes += one.text().map_or(0, str::len),
            }
        }
        weight.adds((bytes / BYTES_IN_ONE) as u64);
        for to in linked(node)? {
            match to {
                Lent::Whole(to) => {
                    for used in self.led(to)? {
                        let used = self.of(used, deep + 1)?;
                        match tag == "use" {
                            true => weight.takes(used),
                            false => weight.adds(used.all),
                        }
                    }
                    weight.adds(self.held(to)?);
                }
                Lent::Picture(to) => weight.adds(self.held(to)?),
            }
        }
        for (reach, drawn) in self.painted(node)? {
            let weighs = match drawn {
                Drawn::Effect => EFFECT,
                Drawn::At(to) => self.paint(to, deep)?,
            };
            let times = match reach {
                Reach::Once => 1,
                Reach::Each => weight.pieces,
                Reach::Turns => weight.turns,
            };
            weight.adds(weighs.saturating_mul(times));
        }
        self.known.insert(node.id(), Some(weight));
        Some(weight)
    }

    fn paint(&mut self, to: &'a str, deep: usize) -> Option<u64> {
        let mut all = self.held(to)?;
        for used in self.led(to)? {
            let weighs = self.of(used, deep + 1)?.all;
            let alone = PAINTS_ALONE.contains(&used.tag_name().name());
            all = all.saturating_add(match alone {
                true => weighs / STOPS_IN_ONE,
                false => weighs,
            });
        }
        Some(all)
    }

    fn painted(&mut self, node: Node<'a, 'a>) -> Option<Vec<Paint<'a>>> {
        let mut all = Vec::new();
        for one in node.attributes().filter(|one| one.namespace().is_none()) {
            match one.name() {
                "style" => all.extend(own(one.value())?),
                name if is_style(name) => all.extend(paints(name, one.value())?),
                _ => {}
            }
        }
        if !self.plain {
            let (id, classes) = (said_by(node, "id"), said_by(node, "class"));
            for one in self.sheet.of(node.tag_name().name(), id, classes) {
                self.left.worked(OF_A_PAINT)?;
                all.push(one);
            }
        }
        Some(all)
    }

    /// The elements of its own an address leads to: one, or two when it may be read in two ways.
    fn led(&mut self, to: &str) -> Option<Vec<Node<'a, 'a>>> {
        self.left.worked(to.len())?;
        let to = quiet(to);
        let Some(id) = to.strip_prefix('#') else {
            return Some(Vec::new());
        };
        let mut all: Vec<_> = self.named.get(id).copied().into_iter().collect();
        if id.contains('%') {
            let other = String::from_utf8(unescaped(id)).ok()?;
            all.extend(self.named.get(other.as_str()));
        }
        Some(all)
    }

    /// What an address holds within itself, in strokes. Nothing is asked for from outside.
    fn held(&mut self, to: &'a str) -> Option<u64> {
        let at = to.as_ptr().addr();
        if let Some(known) = self.pictures.get(&at) {
            return Some(*known);
        }
        self.left.worked(to.len())?;
        let weighs = match held(&quiet(to)) {
            Some(one) if !one.bytes.is_empty() => self.picture(one)?,
            _ => 0,
        };
        self.pictures.insert(at, weighs);
        Some(weighs)
    }

    fn picture(&mut self, one: held::Held) -> Option<u64> {
        let bytes = match one.in_base64 {
            true => (self.eyes.bytes)(&one.bytes)?,
            false => one.bytes,
        };
        if one.kind == "image/svg+xml" {
            return match self.inside < DEEPEST_HELD {
                true => strokes_in(&bytes, self.eyes, self.left, self.inside + 1),
                false => None,
            };
        }
        let pixels = (self.eyes.pixels)(&bytes)?;
        self.left.pixels = self.left.pixels.checked_sub(pixels)?;
        Some(1 + pixels / PIXELS_IN_ONE)
    }
}

impl Weight {
    fn adds(&mut self, much: u64) {
        self.all = self.all.saturating_add(much);
    }

    fn takes(&mut self, other: Self) {
        self.adds(other.all);
        self.pieces = self.pieces.saturating_add(other.pieces);
        self.turns = self.turns.saturating_add(other.turns);
    }
}

fn quiet(to: &str) -> String {
    let to: String = to.chars().filter(|one| !"\t\n\r".contains(*one)).collect();
    to.trim_matches(|one: char| one <= ' ').to_owned()
}

enum Lent<'a> {
    Whole(&'a str),
    Picture(&'a str),
}

/// What an element brings by its address and not by its style. None when it changes with time what is drawn.
fn linked<'a>(node: Node<'a, 'a>) -> Option<Vec<Lent<'a>>> {
    let tag = node.tag_name().name();
    let mut all = Vec::new();
    for one in node.attributes() {
        let (name, said) = (one.name(), one.value());
        if CHANGES.contains(&tag) && changes_what_is_drawn(name, said) {
            return None;
        }
        let link = one.namespace().is_none_or(|space| space == OF_LINKS);
        if name == "href" && link && tag != "a" {
            all.push(Lent::Whole(said));
        }
        if SHOWS.contains(&name) && said.to_ascii_lowercase().contains("data:") {
            // Several come in one, with what each is for.
            if name == "srcset" {
                return None;
            }
            all.push(Lent::Picture(said));
        }
    }
    Some(all)
}

fn changes_what_is_drawn(name: &str, said: &str) -> bool {
    let said = said.to_ascii_lowercase();
    let what = said.trim().rsplit(':').next().unwrap_or_default();
    let whole = ["style", "class", "href", "id"].contains(&what);
    said.contains("url(") || said.contains('\\') || (name == "attributeName" && whole)
}

#[cfg(test)]
#[path = "strokes_test.rs"]
mod tests;
