use std::collections::HashMap;
use std::ops::Range;

use tisty_markdown::refs::{DOC, Kind, Ref, TASK};

pub(super) const OUT_OF_SIGHT: &str = "something out of sight";
const ANOTHERS: &str = "something of another person";
/// Past this a link is not read on, or a text of nothing but openings would never end.
const NEAR: usize = 2_000;

/// How much of a link is told: all of it, the address it is given here and not what it is called, or nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Sight {
    Whole,
    Unnamed(String),
    Nothing,
}

struct Labelled {
    whole: Range<usize>,
    label: Range<usize>,
    target: Range<usize>,
}

fn near(text: &str, from: usize) -> &str {
    let mut to = text.len().min(from + NEAR);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    &text[from..to]
}

/// Every pair of brackets within one paragraph, by where the words inside begin and end, in the order they close.
fn bracketed(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut open = Vec::new();
    let mut all = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], bytes.get(at + 1)) {
            // Tisty reads a bracket that closes a link as closing it, escaped or not.
            (b'\\', Some(b']')) if bytes.get(at + 2) == Some(&b'(') => {}
            (b'\\', Some(b'[' | b']' | b'\\')) => at += 1,
            (b'\n', Some(b'\n')) => open.clear(),
            (b'[', _) => open.push(at + 1),
            (b']', _) => all.extend(open.pop().map(|from| from..at)),
            _ => {}
        }
        at += 1;
    }
    all
}

/// From the bracket, and from the mark of a picture before it.
fn opens_at(text: &str, label: &Range<usize>) -> usize {
    let bracket = label.start - 1;
    bracket - usize::from(text[..bracket].ends_with('!'))
}

fn written(text: &str, brackets: &[Range<usize>]) -> Vec<Labelled> {
    let read = |label: &Range<usize>| {
        text[label.end..].starts_with("](").then_some(())?;
        let from = text.len() - text[label.end + 2..].trim_start().len();
        let inside = near(text, from);
        let inside = inside.split("\n\n").next().unwrap_or(inside);
        let lead = inside.len() - inside.trim_start().len();
        let (start, long) = match inside[lead..].strip_prefix('<') {
            Some(rest) => (lead + 1, rest.find(['>', '\n']).unwrap_or(rest.len())),
            None => {
                let rest = &inside[lead..];
                let ends = rest.find(|one: char| one.is_whitespace() || one == ')');
                (lead, ends.unwrap_or(rest.len()))
            }
        };
        let after = &inside[start + long..];
        Some(Labelled {
            whole: opens_at(text, label)..from + start + long + closed(after),
            label: label.clone(),
            target: from + start..from + start + long,
        })
    };
    brackets.iter().filter_map(read).collect()
}

/// How far a link goes on past where it leads, its title in quotes included.
fn closed(after: &str) -> usize {
    let bare = after.trim_start_matches(|one: char| one == '>' || one.is_whitespace());
    let past = after.len() - bare.len();
    let quote = bare.chars().next().filter(|one| matches!(one, '"' | '\''));
    let titled = quote.and_then(|quote| {
        let mut escaped = false;
        let ends = bare[1..].find(|one| {
            let shuts = one == quote && !escaped;
            escaped = one == '\\' && !escaped;
            shuts
        });
        Some(ends? + 2)
    });
    let from = past + titled.unwrap_or(0);
    let line = after[from..].split('\n').next().unwrap_or_default();
    from + line.find(')').map_or(line.len(), |at| at + 1)
}

/// Where a tag that opens here ends, past any quotes it holds.
fn tag_ends(text: &str, at: usize) -> Option<usize> {
    let tag = near(text, at);
    if !tag[1..].starts_with(|one: char| one.is_ascii_alphabetic()) {
        return None;
    }
    let mut quote = None;
    for (nth, one) in tag.bytes().enumerate() {
        match (quote, one) {
            (None, b'>') => return Some(at + nth + 1),
            (None, b'"' | b'\'') => quote = Some(one),
            (Some(open), _) if open == one => quote = None,
            _ => {}
        }
    }
    tag.find('>').map(|nth| at + nth + 1)
}

/// The tag around a place, and for a link all of it up to where it closes.
fn tagged(text: &str, lower: &str, at: usize, closes: &[usize]) -> Option<Range<usize>> {
    let mut from = at.saturating_sub(NEAR);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let opens = text[from..at].rmatch_indices('<').take(4);
    let (opens, ends) = opens
        .filter_map(|(nth, _)| Some((from + nth, tag_ends(text, from + nth)?)))
        .find(|(_, ends)| *ends > at)?;
    let link =
        lower[opens..].starts_with("<a") && !lower.as_bytes()[opens + 2].is_ascii_alphanumeric();
    let shut = closes.get(closes.partition_point(|one| *one < ends));
    Some(match shut.filter(|_| link) {
        Some(shut) => opens..shut + near(text, *shut).find('>').map_or(0, |nth| nth + 1),
        None => opens..ends,
    })
}

/// Where each link written as a tag closes, and not another tag whose name begins the same.
fn closes_of(lower: &str) -> Vec<usize> {
    let bytes = lower.as_bytes();
    let whole = |at: &usize| !bytes.get(at + 3).is_some_and(u8::is_ascii_alphanumeric);
    let all = lower.match_indices("</a").map(|(at, _)| at);
    all.filter(whole).collect()
}

/// The links written as tags, by their words and where they lead.
fn anchored(text: &str) -> Vec<Labelled> {
    let lower = text.to_ascii_lowercase();
    let closes = closes_of(&lower);
    let read = |at: usize| {
        let ends = tag_ends(text, at)?;
        let (from, long) = valued(&lower[at..ends], &["href", "src"])?;
        let shut = closes.get(closes.partition_point(|one| *one < ends));
        let link = lower[at..].starts_with("<a");
        let (label, end) = match shut.filter(|_| link) {
            Some(shut) => (
                ends..*shut,
                shut + near(text, *shut).find('>').map_or(0, |nth| nth + 1),
            ),
            None => (ends..ends, ends),
        };
        Some(Labelled {
            whole: at..end,
            label,
            target: at + from..at + from + long,
        })
    };
    let opens = text.match_indices('<');
    opens.filter_map(|(at, _)| read(at)).collect()
}

/// Where the value of the first of these attributes stands in a tag, and how long it is.
fn valued(tag: &str, names: &[&str]) -> Option<(usize, usize)> {
    names.iter().find_map(|name| {
        tag.match_indices(name).find_map(|(at, _)| {
            tag[..at].ends_with(char::is_whitespace).then_some(())?;
            let rest = tag[at + name.len()..].trim_start().strip_prefix('=')?;
            let value = rest.trim_start();
            let from = tag.len() - value.len();
            let quote = value.chars().next()?;
            Some(match quote {
                '"' | '\'' => (from + 1, value[1..].find(quote)?),
                _ => {
                    let over = |one: char| one.is_whitespace() || one == '>';
                    (from, value.find(over).unwrap_or(value.len()))
                }
            })
        })
    })
}

/// What a link written by reference is known by, whatever its case and its blanks.
fn known_as(label: &str) -> String {
    let words: Vec<&str> = label.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Where each reference is said to lead, with the title it may carry.
fn defined(text: &str, brackets: &[Range<usize>]) -> Vec<Labelled> {
    let read = |label: &Range<usize>| {
        text[label.end..].starts_with("]:").then_some(())?;
        let from = label.end + 2;
        let inside = near(text, from);
        let start = inside.len()
            - inside
                .trim_start_matches([' ', '\t', '\r', '\n', '<'])
                .len();
        let long = inside[start..].find(|one: char| one.is_whitespace() || one == '>');
        let after = &inside[start + long.unwrap_or(inside.len() - start)..];
        let bare = after.trim_start_matches(|one: char| one == '>' || one.is_whitespace());
        // A title goes with its line, wherever it says it ends.
        let titled = bare.starts_with(['"', '\'', '(']);
        let past = if titled { after.len() - bare.len() } else { 0 };
        let line = after[past..].split('\n').next().unwrap_or_default();
        let target = from + start..from + inside.len() - after.len();
        Some(Labelled {
            whole: label.start - 1..target.end + past + line.len(),
            label: label.clone(),
            target,
        })
    };
    brackets.iter().filter_map(read).collect()
}

/// Each use of a reference: `[words][name]`, `[name][]` and `[name]`.
fn referred<'a>(
    text: &str,
    brackets: &[Range<usize>],
    told: &'a HashMap<String, String>,
) -> Vec<(Range<usize>, &'a String)> {
    if told.is_empty() {
        return Vec::new();
    }
    let closes: HashMap<usize, usize> = brackets.iter().map(|one| (one.start, one.end)).collect();
    let read = |label: &Range<usize>| {
        let second = closes
            .get(&(label.end + 2))
            .filter(|_| text[label.end..].starts_with("]["));
        let name = second.map(|end| &text[label.end + 2..*end]);
        let name = name.filter(|one| !one.trim().is_empty());
        let name = name.unwrap_or(&text[label.clone()]);
        let said = (name.len() < NEAR)
            .then(|| told.get(&known_as(name)))
            .flatten()?;
        let ends = second.map_or(label.end, |end| *end) + 1;
        Some((opens_at(text, label)..ends, said))
    };
    brackets.iter().filter_map(read).collect()
}

/// Every address of Tisty's, inside a link or not: the name of a file says what it is about.
fn addressed(text: &str, lower: &str) -> Vec<Range<usize>> {
    let starts: Vec<usize> = lower.match_indices("tisty:").map(|(at, _)| at).collect();
    let ends_at = |(nth, at): (usize, &usize)| {
        let here = near(text, *at);
        let here = match starts.get(nth + 1) {
            Some(next) => &here[..here.len().min(next - at)],
            None => here,
        };
        let here = here.split('\n').next().unwrap_or(here);
        let by_id = here["tisty:".len()..]
            .starts_with("//")
            .then(|| here.find("?id="))
            .flatten();
        let long = match by_id {
            Some(asked) => {
                let id = asked + "?id=".len();
                let plain = |one: char| one.is_ascii_alphanumeric() || matches!(one, '_' | '-');
                id + here[id..]
                    .find(|one| !plain(one))
                    .unwrap_or(here.len() - id)
            }
            None if text[..*at].ends_with('<') => here.find('>').unwrap_or(here.len()),
            None => plain_address(here),
        };
        *at..at + long
    };
    starts.iter().enumerate().map(ends_at).collect()
}

/// How long an address goes on with nothing around it to say where it ends.
fn plain_address(here: &str) -> usize {
    let lower = here.get(..TASK.len()).unwrap_or(here).to_ascii_lowercase();
    let id = [DOC, TASK]
        .into_iter()
        .find(|one| lower.starts_with(one))
        .map(str::len);
    if let Some(from) = id {
        // An id may be written with its escapes; anything else after it is the text's own.
        let of_an_id = |one: char| {
            one.is_ascii_alphanumeric() || matches!(one, '_' | '-' | '\\' | '%' | '&' | ';')
        };
        let rest = &here[from..];
        let ends = rest.find(|one| !of_an_id(one)).unwrap_or(rest.len());
        if !rest[ends..].starts_with('#') {
            let id = rest[..ends].trim_end_matches(['_', '-', '\\', '%', '&', ';']);
            return from + id.len();
        }
    }
    let mut deep = 0;
    let over = |one: char| {
        match one {
            '(' => deep += 1,
            ')' if deep > 0 => {
                deep -= 1;
                return false;
            }
            _ => {}
        }
        one.is_whitespace()
            || matches!(one, ')' | '>' | '<' | '"' | '\'' | ']' | '`' | '*' | '|')
            || matches!(one, '»' | '”' | '’' | '…')
    };
    let here = &here[..here.find(over).unwrap_or(here.len())];
    here.trim_end_matches(['.', ',', ';', ':', '!', '?', '('])
        .len()
}

/// The address as it is read, its scheme in lowercase, or none when it is not one of Tisty's or names nothing.
pub(super) fn of_tisty(target: &str) -> Option<String> {
    let target = plain(target.trim());
    if tisty_markdown::refs::addressed(&target).is_some() {
        return Some(target);
    }
    [DOC, TASK, "tisty://"].into_iter().find_map(|scheme| {
        let head = target.get(..scheme.len())?;
        let said = &target[scheme.len()..];
        (head.eq_ignore_ascii_case(scheme) && !said.is_empty()).then(|| format!("{scheme}{said}"))
    })
}

fn outermost<T>(mut all: Vec<(Range<usize>, T)>) -> Vec<(Range<usize>, T)> {
    all.sort_by_key(|(at, _)| (at.start, std::cmp::Reverse(at.end)));
    let mut ends = 0;
    all.retain(|(at, _)| {
        let clear = at.start >= ends;
        if clear {
            ends = at.end;
        }
        clear
    });
    all
}

/// Places that touch as one that covers them all, so none leaves its end behind, told by whichever tells least.
fn covered(mut all: Vec<(Range<usize>, String)>) -> Vec<(Range<usize>, String)> {
    all.sort_by_key(|(at, _)| (at.start, std::cmp::Reverse(at.end)));
    let mut out: Vec<(Range<usize>, String)> = Vec::with_capacity(all.len());
    for (at, told) in all {
        match out.last_mut() {
            Some((last, said)) if at.start < last.end => {
                last.end = last.end.max(at.end);
                if told == OUT_OF_SIGHT {
                    *said = told;
                }
            }
            _ => out.push((at, told)),
        }
    }
    out
}

/// The text with each of these places, in order and apart, saying something else, on as many lines as it had.
fn swapped(text: &str, places: Vec<(Range<usize>, String)>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, told) in places {
        out.push_str(&text[from..at.start]);
        out.push_str(&told);
        out.extend(text[at.clone()].matches('\n'));
        from = at.end;
    }
    out.push_str(&text[from..]);
    out
}

/// The address of something of another person's, as a link that does not say its name.
pub(super) fn unnamed(address: &str) -> String {
    format!("[{ANOTHERS}]({address})")
}

/// The text with each link to something of Tisty's told only as far as `seen` lets it be, on as many lines as it had. What
/// goes by its address alone is written as `linked` says.
pub(super) fn hidden(
    text: &str,
    seen: impl Fn(&str) -> Sight,
    linked: impl Fn(&str) -> String,
) -> String {
    if !plain(text).to_ascii_lowercase().contains("tisty:") {
        return text.to_owned();
    }
    let lower = text.to_ascii_lowercase();
    let mut judged: HashMap<String, Sight> = HashMap::new();
    let mut sight = |target: &str| {
        let Some(target) = of_tisty(target) else {
            return Sight::Whole;
        };
        let read = |target: &String| seen(target);
        judged.entry(target).or_insert_with_key(read).clone()
    };
    let told = |sight: Sight| match sight {
        Sight::Whole => None,
        Sight::Unnamed(address) => Some(linked(&address)),
        Sight::Nothing => Some(OUT_OF_SIGHT.to_owned()),
    };
    let mut places: Vec<(Range<usize>, String)> = Vec::new();
    let mut references: HashMap<String, String> = HashMap::new();
    for one in tisty_markdown::drawn(text).links {
        places.extend(told(sight(&one.to)).map(|said| (one.at, said)));
    }
    let brackets = bracketed(text);
    for one in written(text, &brackets) {
        places.extend(told(sight(&text[one.target])).map(|said| (one.whole, said)));
    }
    for one in defined(text, &brackets) {
        if let Some(said) = told(sight(&text[one.target])) {
            references.insert(known_as(&text[one.label]), said.clone());
            places.push((one.whole, said));
        }
    }
    let uses = referred(text, &brackets, &references);
    places.extend(uses.into_iter().map(|(at, said)| (at, said.clone())));
    let closes = closes_of(&lower);
    for at in addressed(text, &lower) {
        match sight(&text[at.clone()]) {
            Sight::Whole => {}
            other => {
                let tag = tagged(text, &lower, at.start, &closes);
                let bare = match &other {
                    Sight::Unnamed(address) if tag.is_none() => Some(address.clone()),
                    _ => told(other),
                };
                places.extend(bare.map(|said| (tag.unwrap_or(at), said)));
            }
        }
    }
    swapped(text, covered(places))
}

/// The text with each link as only its words, for a line that has no room for where it leads.
pub(super) fn bare(text: &str) -> String {
    let all = written(text, &bracketed(text))
        .into_iter()
        .chain(anchored(text));
    let places = outermost(all.map(|one| (one.whole, one.label)).collect());
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, label) in places {
        out.push_str(&text[from..at.start]);
        out.push_str(&text[label]);
        from = at.end;
    }
    out.push_str(&text[from..]);
    out
}

/// Every link by title, wherever it is written, with what may be the title within it, the whole of it first.
fn titled(text: &str) -> impl Iterator<Item = (Range<usize>, Vec<&str>)> {
    const PARTS: usize = 8;
    text.match_indices("[[").filter_map(|(at, _)| {
        let inside = near(text, at + 2);
        let mut long = inside.find("]]")?;
        while inside[long + 2..].starts_with(']') {
            long += 1;
        }
        let inside = &inside[..long];
        let marks = inside.match_indices(['#', '|']).take(PARTS);
        let mut named = vec![inside];
        named.extend(marks.map(|(nth, _)| &inside[..nth]));
        Some((at..at + 2 + long + 2, named))
    })
}

/// Each link by title of a text, with what may be the title within it.
pub(super) fn titles_in(text: &str) -> impl Iterator<Item = Vec<&str>> {
    titled(text).map(|(_, named)| named)
}

/// The text with each link by title saying what `told` gives for it, wherever it is written and whatever it adds.
pub(super) fn retitled(text: &str, told: impl Fn(&[&str]) -> Option<String>) -> String {
    let read = |(at, named): (Range<usize>, Vec<&str>)| Some((at, told(&named)?));
    swapped(text, covered(titled(text).filter_map(read).collect()))
}

/// Words that were cut, without the address the cut left in half.
pub(super) fn unbroken(text: String) -> String {
    let half = text
        .ends_with('…')
        .then(|| text.rfind("tisty:"))
        .flatten()
        .filter(|at| !text[*at..].contains(char::is_whitespace));
    match half {
        Some(at) => format!("{}…", text[..at].trim_end()),
        None => text,
    }
}

/// A web address without the marks of the text around it, and with a bracket that it opened itself.
fn web_address(said: &str) -> &str {
    let mut closed = said.matches(')').count();
    let opened = said.matches('(').count();
    let mut kept = said;
    while let Some(last) = kept.chars().next_back() {
        match last {
            ')' if closed > opened => closed -= 1,
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | ']' | '}' | '*' => {}
            '»' | '”' | '’' | '…' => {}
            _ => break,
        }
        kept = &kept[..kept.len() - last.len_utf8()];
    }
    kept
}

/// Where a text leads.
pub(super) struct Leads {
    pub(super) links: Vec<Ref>,
    /// What it links by title, with each thing that may be the title.
    pub(super) titles: Vec<Vec<String>>,
}

/// Read once from end to end, and never past the first `most` links.
pub(super) fn leads(text: &str, most: usize) -> Leads {
    let drawn = tisty_markdown::drawn(text);
    let mut taken: Vec<(Range<usize>, ())> = drawn.code.into_iter().map(|at| (at, ())).collect();
    let code = outermost(taken.clone());
    let within = |all: &[(Range<usize>, ())], at: usize| {
        let nth = all.partition_point(|(one, ())| one.start <= at);
        nth > 0 && all[nth - 1].0.end > at
    };
    let mut links: Vec<(usize, Ref)> = Vec::new();
    let link = |target: &str, label: Option<String>| Ref {
        kind: Kind::Link,
        target: target.to_owned(),
        label,
    };
    for one in drawn.links {
        links.push((one.at.start, link(&one.to, one.words)));
        taken.push((one.at, ()));
    }
    for one in anchored(text) {
        if !within(&code, one.whole.start) {
            let label = text[one.label].to_owned();
            links.push((
                one.whole.start,
                link(&plain(&text[one.target]), Some(label)),
            ));
            taken.push((one.whole, ()));
        }
    }
    let taken = outermost(taken);
    let lower = text.to_ascii_lowercase();
    let webs = ["http://", "https://"]
        .into_iter()
        .flat_map(|scheme| lower.match_indices(scheme));
    for (at, _) in webs.filter(|(at, _)| !within(&taken, *at)) {
        let said = near(text, at);
        let over = |one: char| one.is_whitespace() || matches!(one, '<' | '>');
        let said = &said[..said.find(over).unwrap_or(said.len())];
        links.push((at, link(web_address(said), None)));
    }
    for at in addressed(text, &lower) {
        if !within(&taken, at.start)
            && let Some(target) = of_tisty(&text[at.clone()])
        {
            links.push((at.start, link(&target, None)));
        }
    }
    links.sort_by_key(|(at, _)| *at);
    links.truncate(most);
    let titles = titled(text)
        .filter(|(at, _)| !within(&taken, at.start))
        .take(most)
        .map(|(_, named)| named.into_iter().map(str::to_owned).collect())
        .collect();
    Leads {
        links: links.into_iter().map(|(_, one)| one).collect(),
        titles,
    }
}

/// A text as it is read once its escapes, its entities and the bytes an address is written in are undone.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['\\', '&', '%']) {
        out.push_str(&rest[..at]);
        let (said, long) = undone(&rest[at..]);
        out.push_str(&said);
        rest = &rest[at + long..];
    }
    out.push_str(rest);
    out
}

fn undone(rest: &str) -> (String, usize) {
    const LONGEST: usize = 10;
    let kept = || (rest[..1].to_owned(), 1);
    let bytes = rest.as_bytes();
    match bytes[0] {
        b'\\' => match bytes.get(1) {
            Some(one) if one.is_ascii_punctuation() => (char::from(*one).to_string(), 2),
            _ => kept(),
        },
        b'%' => {
            let byte = rest
                .get(1..3)
                .and_then(|two| u8::from_str_radix(two, 16).ok());
            match byte.filter(|one| one.is_ascii_graphic()) {
                Some(one) => (char::from(one).to_string(), 3),
                None => kept(),
            }
        }
        _ => {
            let ends = bytes.iter().take(LONGEST).position(|one| *one == b';');
            let Some(name) = ends.and_then(|ends| rest.get(1..ends)) else {
                return kept();
            };
            let number =
                name.strip_prefix('#')
                    .and_then(|one| match one.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => one.parse().ok(),
                    });
            let said = number.and_then(char::from_u32).or(match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "colon" => Some(':'),
                "sol" => Some('/'),
                "lowbar" => Some('_'),
                _ => None,
            });
            match said {
                Some(one) => (one.to_string(), name.len() + 2),
                None => kept(),
            }
        }
    }
}
