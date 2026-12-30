//! How much there is to draw in a picture made of lines: a piece counts each time that another uses it.

mod sheet;

use std::collections::HashMap;

use roxmltree::{Node, NodeId, ParsingOptions};

use crate::bounded_xml::parsed_with;
use sheet::{Rule, property_of, rules, urls};

const MOST_STROKES: u64 = 100_000;
const MOST_NODES: u32 = 200_000;
const MOST_PIXELS: u64 = 40_000_000;
const DEEPEST: usize = 100;
/// So many bytes of a line are one stroke more.
const BYTES_IN_ONE: usize = 256;
const WRITTEN_BY_NAME_AT_MOST: usize = 4 * 1024 * 1024;

/// How many a picture inside of it is made of, given as it is written there, in base64. None for one of no kind known.
pub type Pixels<'a> = &'a dyn Fn(&str) -> Option<u64>;

pub fn draws_too_much(svg: &[u8], pixels: Pixels<'_>) -> bool {
    let text = str::from_utf8(svg).ok().filter(|text| is_plain(text));
    let options = ParsingOptions {
        allow_dtd: true,
        nodes_limit: MOST_NODES,
        ..Default::default()
    };
    let Some(read) = text.and_then(|text| parsed_with(text, options)) else {
        return true;
    };
    let root = read.root_element();
    let mut named = HashMap::new();
    let mut said = Vec::new();
    for one in root.descendants().filter(Node::is_element) {
        if let Some(id) = one.attribute("id") {
            named.entry(id).or_insert(one);
        }
        if one.tag_name().name().eq_ignore_ascii_case("style") {
            let text: String = one.descendants().filter_map(|one| one.text()).collect();
            let Some(some) = rules(&text) else {
                return true;
            };
            said.extend(some);
        }
    }
    let mut weights = Weights {
        named,
        said,
        known: HashMap::new(),
        pixels,
        left: MOST_PIXELS,
    };
    weights.of(root, 0).is_none_or(|all| all > MOST_STROKES)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// It is put once, over the whole element.
    Once,
    /// Each thing inside the element takes it.
    Each,
}

fn reach_of(property: &str) -> Reach {
    let property = property.trim_start_matches("-webkit-");
    match property == "clip-path" || property == "filter" || property.starts_with("mask") {
        true => Reach::Once,
        false => Reach::Each,
    }
}

/// What a page draws apart before putting it in its place, in strokes.
fn apart(tag: &str) -> u64 {
    match tag {
        "mask" | "filter" => 200,
        "pattern" | "feImage" => 100,
        "clipPath" => 10,
        _ => 0,
    }
}

const PAINTS_ALONE: [&str; 2] = ["linearGradient", "radialGradient"];
const CHANGES: [&str; 4] = ["animate", "set", "animateMotion", "animateTransform"];

struct Weights<'a> {
    named: HashMap<&'a str, Node<'a, 'a>>,
    said: Vec<Rule>,
    /// Nothing of one that is being weighed.
    known: HashMap<NodeId, Option<u64>>,
    pixels: Pixels<'a>,
    left: u64,
}

impl<'a> Weights<'a> {
    /// None past how deep anybody draws, for one that comes back to itself, and for what cannot be told.
    fn of(&mut self, node: Node<'a, 'a>, deep: usize) -> Option<u64> {
        if let Some(known) = self.known.get(&node.id()) {
            return *known;
        }
        if deep > DEEPEST {
            return None;
        }
        self.known.insert(node.id(), None);
        let tag = node.tag_name().name();
        let mut bytes = 0;
        for one in node.attributes() {
            bytes += one.value().len();
        }
        let mut all = 1 + apart(tag);
        for one in node.children() {
            match one.is_element() {
                true => all = all.saturating_add(self.of(one, deep + 1)?),
                false => bytes += one.text().map_or(0, str::len),
            }
        }
        let vertices = node.attribute("d").or(node.attribute("points"));
        let vertices = vertices.map_or(1, |line| line.len() / 2 + 1);
        all = all.saturating_add((bytes / BYTES_IN_ONE) as u64);
        let (mut once, mut each) = (0u64, 1u64);
        for (property, to) in self.used_by(node)? {
            let Some(used) = self.led(&to)? else {
                continue;
            };
            if PAINTS_ALONE.contains(&used.tag_name().name()) {
                continue;
            }
            let weighs = self.of(used, deep + 1)?;
            match reach_of(&property) {
                _ if property == "href" => all = all.saturating_add(weighs),
                Reach::Once => once = once.saturating_add(weighs),
                // One of those stands at every point of a line.
                Reach::Each if property.starts_with("marker") => {
                    let stands = weighs.saturating_mul(vertices as u64);
                    each = each.saturating_mul(stands.saturating_add(1));
                }
                Reach::Each => each = each.saturating_mul(weighs.saturating_add(1)),
            }
        }
        all = all.saturating_mul(each).saturating_add(once);
        self.known.insert(node.id(), Some(all));
        Some(all)
    }

    /// The addresses an element draws with, each by the property that says it.
    fn used_by(&mut self, node: Node<'a, 'a>) -> Option<Vec<(String, String)>> {
        let tag = node.tag_name().name();
        let mut used = Vec::new();
        for one in node.attributes() {
            let (name, said) = (one.name(), one.value());
            if said.contains('\\') && said.contains('(') {
                return None;
            }
            let addresses = urls(said);
            if CHANGES.contains(&tag) {
                let what = said.trim().to_ascii_lowercase();
                let whole = ["style", "class", "href", "id", "xlink:href"].contains(&what.as_str());
                if !addresses.is_empty() || (name == "attributeName" && whole) {
                    return None;
                }
            }
            if name == "href" && tag != "a" {
                used.push(("href".to_owned(), said.to_owned()));
            }
            for (at, to) in addresses {
                let property = match name {
                    "style" => property_of(said, at)?,
                    _ => name.to_ascii_lowercase(),
                };
                used.push((property, to));
            }
        }
        for rule in self.said.iter().filter(|rule| rule.is_of(node)) {
            used.push((rule.property.clone(), rule.to.clone()));
        }
        Some(used)
    }

    /// The element an address leads to. None for one that cannot be told, and nothing for one that draws nothing here.
    fn led(&mut self, to: &str) -> Option<Option<Node<'a, 'a>>> {
        let to: String = to.chars().filter(|one| !"\t\n\r".contains(*one)).collect();
        let to = to.trim();
        let Some(id) = to.strip_prefix('#') else {
            return self.holds(to).then_some(None);
        };
        match self.named.get(id) {
            Some(one) => Some(Some(*one)),
            None if id.contains('%') => None,
            None => Some(None),
        }
    }

    /// Whether what an address holds within itself may be drawn. Nothing is asked for from outside.
    fn holds(&mut self, to: &str) -> bool {
        let quiet = to.get(..5).map(str::to_ascii_lowercase);
        if quiet.as_deref() != Some("data:") {
            return true;
        }
        let Some((kind, held)) = to[5..].split_once(',') else {
            return true;
        };
        let kind = kind.to_ascii_lowercase();
        if kind.starts_with("font/") || kind.contains("font-") || kind.contains("x-font") {
            return true;
        }
        let held: String = held.chars().filter(|one| !one.is_whitespace()).collect();
        let known =
            kind.starts_with("image/") && !kind.contains("svg") && kind.ends_with(";base64");
        let pixels = known.then(|| (self.pixels)(&held)).flatten();
        let left = pixels.and_then(|one| self.left.checked_sub(one));
        self.left = left.unwrap_or(0);
        left.is_some()
    }
}

#[cfg(test)]
#[path = "strokes_test.rs"]
mod tests;
