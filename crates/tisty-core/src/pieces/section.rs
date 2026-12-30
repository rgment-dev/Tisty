//! What goes under a heading, in Markdown. The file is read whole before and after, so what is around it stays what it was.

use std::ops::Range;

use tisty_markdown::{Block, Doc, Kind, Mark};

use super::{BOM, Hit, Laid, Made, Seen, Unfit, newline, prose};

struct Section {
    level: u8,
    /// From the end of the heading to the next one, or to the end.
    under: Range<usize>,
    said: Range<usize>,
}

/// How deep a heading is when its place says so, and its words.
fn named(at: &str) -> (Option<u8>, &str) {
    let level = at.bytes().take_while(|one| *one == b'#').count();
    let rest = &at[level..];
    match u8::try_from(level) {
        Ok(level @ 1..=6) if rest.is_empty() || rest.starts_with([' ', '\t']) => {
            let name = rest.trim();
            let bare = name.trim_end_matches('#');
            let shut = bare.is_empty() || bare.ends_with([' ', '\t']);
            (Some(level), if shut { bare.trim_end() } else { name })
        }
        _ => (None, at),
    }
}

pub fn heading_fits(at: &str) -> bool {
    let (level, name) = named(at);
    let line = line_of(level, name);
    let doc = tisty_markdown::read(&line);
    let alone = matches!(doc.blocks(), [one] if one.kind == Kind::Heading(level.unwrap_or(2)));
    !name.is_empty() && alone && named(&line).1 == name && shuts(&line)
}

fn line_of(level: Option<u8>, name: &str) -> String {
    format!("{} {name}", "#".repeat(level.unwrap_or(2).into()))
}

fn sections(text: &str, at: &str) -> Vec<Section> {
    let (wanted, name) = named(at);
    let doc = tisty_markdown::read(text);
    // The reader knows of no other header than its own.
    let header = Some(prose::header(text)).filter(|one| one.starts_with("+++"));
    let past = header.map_or(0, |one| text.find("+++").unwrap_or(0) + one.len());
    let heads: Vec<(u8, &Block)> = doc
        .blocks()
        .iter()
        .filter(|one| one.at.start >= past)
        .filter_map(|one| match one.kind {
            Kind::Heading(level) => Some((level, one)),
            _ => None,
        })
        .collect();
    let line = |at: usize| text[..at].rfind('\n').map_or(0, |one| one + 1);
    let mut found = Vec::new();
    for (nth, (level, one)) in heads.iter().enumerate() {
        let whole = doc.said(one).trim_end();
        let said = match named(whole.trim_start()) {
            (Some(_), said) => said,
            // One written with a line under it.
            _ => whole
                .rsplit_once('\n')
                .map_or(whole, |(said, _)| said)
                .trim(),
        };
        if said != name || wanted.is_some_and(|one| one != *level) {
            continue;
        }
        let ends = one.at.start + whole.len();
        let from = text[ends..]
            .find('\n')
            .map_or(text.len(), |to| ends + to + 1);
        let next = heads[nth + 1..].iter().find(|(other, _)| other <= level);
        let to = next.map_or(text.len(), |(_, next)| line(next.at.start));
        let said = worded(&text[from..to]);
        found.push(Section {
            level: *level,
            under: from..to,
            said: from + said.start..from + said.end,
        });
    }
    found
}

// Whole lines, so the blanks that open the first one are still its own.
fn worded(text: &str) -> Range<usize> {
    let opens = text.len() - text.trim_start().len();
    let from = text[..opens].rfind('\n').map_or(0, |one| one + 1);
    from.min(text.trim_end().len())..text.trim_end().len()
}

pub fn words_of(words: &str) -> Result<String, Unfit> {
    let words = words.replace("\r\n", "\n");
    let said = &words[worded(&words)];
    let fits = !said.is_empty() && !said.contains(['\r', '\0']) && shuts(said);
    fits.then(|| said.to_owned()).ok_or(Unfit::Words)
}

// What they leave open would hide or make code of what the person writes below, now or later.
fn shuts(words: &str) -> bool {
    let noted = words
        .rfind("<!--")
        .is_none_or(|at| words[at..].contains("-->"));
    let low = words.to_ascii_lowercase();
    let folded = low.matches("<details").count() > low.matches("</details").count();
    let whole = format!("{words}\n\n# below\n");
    let doc = tisty_markdown::read(&whole);
    let last = doc.blocks().last();
    noted
        && !folded
        && last.is_some_and(|one| one.kind == Kind::Heading(1) && doc.said(one).trim() == "# below")
}

pub fn seen(text: &str, at: &str, left: Option<&str>, words: Option<&str>) -> Seen {
    let all = sections(text, at);
    let hits = all.into_iter().enumerate();
    let hits = hits
        .filter(|(_, one)| !one.said.is_empty())
        .map(|(nth, one)| {
            let said = text[one.said.clone()].replace("\r\n", "\n");
            Hit {
                nth,
                as_left: left.is_some_and(|left| left.replace("\r\n", "\n") == said),
                as_words: words == Some(said.as_str()),
                span: one.said,
            }
        });
    Seen {
        hits: hits.collect(),
        last_wins: false,
        bare: false,
    }
}

pub fn put(text: &str, at: &str, words: &str) -> Result<Laid, Unfit> {
    let end = newline(text);
    let piece = words.replace('\n', end);
    let there = sections(text, at);
    let (from, lead, trail) = match there.as_slice() {
        [] => {
            let glue = match text.trim_start_matches(BOM) {
                "" => String::new(),
                some if some.ends_with('\n') => end.to_owned(),
                _ => end.repeat(2),
            };
            let (level, name) = named(at);
            let lead = format!("{glue}{}{end}{end}", line_of(level, name));
            (text.len(), lead, end.to_owned())
        }
        [one] => {
            let from = one.under.start;
            let open = !text[..from].ends_with('\n');
            let rest = &text[from..];
            let apart = !rest.is_empty() && !rest.starts_with(['\n', '\r']);
            let lead = end.repeat(1 + usize::from(open));
            (from, lead, end.repeat(1 + usize::from(apart)))
        }
        _ => return Err(Unfit::Place),
    };
    let now = format!("{}{lead}{piece}{trail}{}", &text[..from], &text[from..]);
    let added = from..from + lead.len() + piece.len() + trail.len();
    let stands = match sections(&now, at).as_slice() {
        [one] => {
            now[one.said.clone()] == piece && there.first().is_none_or(|was| was.level == one.level)
        }
        _ => false,
    };
    if !stands || beside(text, &(from..from)) != beside(&now, &added) {
        return Err(Unfit::Place);
    }
    Ok(Laid {
        text: now,
        said: piece,
        made: Made {
            lead,
            trail,
            ..Made::default()
        },
    })
}

pub fn changed(text: &str, at: &str, hit: &Hit, words: &str) -> Result<(String, String), Unfit> {
    let piece = words.replace('\n', newline(text));
    let (head, tail) = (&text[..hit.span.start], &text[hit.span.end..]);
    let now = format!("{head}{piece}{tail}");
    let added = head.len()..head.len() + piece.len();
    let stands = sections(&now, at)
        .get(hit.nth)
        .is_some_and(|one| one.said == added);
    let same = stands && beside(text, &hit.span) == beside(&now, &added);
    same.then_some((now, piece)).ok_or(Unfit::Drifts)
}

pub fn taken(text: &str, hit: &Hit, made: &Made) -> Result<String, Unfit> {
    let end = newline(text);
    let ends = |one: &str| one.replace("\r\n", "\n").replace('\n', end);
    let (lead, trail) = (ends(&made.lead), ends(&made.trail));
    let (head, tail) = (&text[..hit.span.start], &text[hit.span.end..]);
    let tail = tail.strip_prefix(trail.as_str()).unwrap_or(tail);
    // With words of the person right above it, the heading Tisty made still goes.
    let heading = lead.trim_start_matches(['\r', '\n']);
    let head = match head.strip_suffix(lead.as_str()) {
        Some(head) => head,
        None if heading.is_empty() => head,
        None => head.strip_suffix(heading).unwrap_or(head),
    };
    // The end of line that went with it was all that kept two lines of the person apart.
    let bare = head.trim_start_matches(BOM);
    let joins = !bare.is_empty() && !bare.ends_with('\n') && !tail.is_empty();
    let glue = if joins { end } else { "" };
    let now = format!("{head}{glue}{tail}");
    let gone = head.len()..text.len() - tail.len();
    let at = head.len();
    let same = beside(text, &gone) == beside(&now, &(at..at));
    same.then_some(now).ok_or(Unfit::Drifts)
}

/// All the file says out of there, block by block.
fn beside(text: &str, but: &Range<usize>) -> Vec<String> {
    let doc = tisty_markdown::read(text);
    let all = doc.blocks().iter().filter(|one| {
        let ends = one.at.start + doc.said(one).trim_end().len();
        one.at.start < but.start || ends > but.end || but.is_empty()
    });
    all.map(|one| told(&doc, one)).collect()
}

fn told(doc: &Doc, block: &Block) -> String {
    let kind = match block.kind {
        Kind::Heading(level) => format!("heading {level}"),
        ref kind => format!("{:?}", std::mem::discriminant(kind)),
    };
    let mut out = format!("{kind} {}\n", doc.said(block).trim_end());
    // A name given in one place is what a link says in another.
    for span in &block.spans {
        if let Mark::Link { .. } | Mark::Image { .. } | Mark::NoteRef { .. } = &span.mark {
            out.push_str(&format!("{:?}\n", span.mark));
        }
    }
    for one in &block.inner {
        out.push_str(&told(doc, one));
    }
    out
}
