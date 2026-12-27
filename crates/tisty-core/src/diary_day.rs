use std::collections::HashSet;
use std::ops::Range;

use tisty_markdown::{Callout, Kind};

use crate::diary::{day_named, trailed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub day: i8,
    pub heading: usize,
    pub end: usize,
}

// A heading that names no day stays inside the day above it, so nothing the person wrote is lost.
pub fn cuts(body: &str) -> Vec<Cut> {
    let starts: Vec<(usize, i8)> = crate::docs::headings(body)
        .into_iter()
        .filter(|(_, level, _)| *level == 2)
        .filter_map(|(line, _, title)| Some((line - 1, day_named(&title)?)))
        .collect();
    let total = body.lines().count();
    starts
        .iter()
        .enumerate()
        .map(|(at, (heading, day))| Cut {
            day: *day,
            heading: *heading,
            end: starts.get(at + 1).map_or(total, |(next, _)| *next),
        })
        .collect()
}

// Each block is told by the line it starts on and the line it ends on, so the window and this count alike.
fn blocks_by_line(lines: &[&str]) -> Vec<(Kind, Range<usize>, String)> {
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for line in lines {
        starts.push(at);
        at += line.len() + 1;
    }
    let line_of = |byte: usize| starts.partition_point(|one| *one <= byte).saturating_sub(1);
    let text = lines.join("\n");
    tisty_markdown::read(&text)
        .blocks()
        .iter()
        .map(|block| {
            let last = block.at.end.saturating_sub(1).max(block.at.start);
            let first = text[block.at.clone()]
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            (
                block.kind.clone(),
                line_of(block.at.start)..line_of(last) + 1,
                first,
            )
        })
        .collect()
}

// Only the notes the translator draws at the day's own level count, so the window numbers them alike.
pub(crate) fn noted(lines: &[&str]) -> Vec<Range<usize>> {
    blocks_by_line(lines)
        .into_iter()
        .filter(|(kind, _, _)| matches!(kind, Kind::Callout(Callout::Idea)))
        .map(|(_, lines, _)| lines)
        .collect()
}

// An entry is what an agent signed, `**2026-12-02 04:37** · name`: it runs from its signature to the
// next signature, the next note or the end of the day, since nothing else marks where it stops.
pub(crate) fn entered(lines: &[&str]) -> Vec<Range<usize>> {
    let blocks = blocks_by_line(lines);
    let signed = |kind: &Kind, first: &str| {
        matches!(kind, Kind::Paragraph) && tisty_markdown::signer(first).is_some()
    };
    let stops: Vec<usize> = blocks
        .iter()
        .filter(|(kind, _, first)| {
            signed(kind, first) || matches!(kind, Kind::Callout(Callout::Idea))
        })
        .map(|(_, lines, _)| lines.start)
        .collect();
    blocks
        .iter()
        .filter(|(kind, _, first)| signed(kind, first))
        .map(|(_, at, _)| {
            let end = stops
                .iter()
                .copied()
                .find(|stop| *stop > at.start)
                .unwrap_or(lines.len());
            at.start..at.start + trailed(&lines[at.start..end]).len()
        })
        .collect()
}

// Only a title or a heading that would start a day of its own goes under the day; the rest stay as written.
pub(crate) fn kept_in_the_day(said: &str) -> String {
    let cutting: HashSet<usize> = crate::docs::headings(said)
        .into_iter()
        .filter(|(_, level, title)| *level == 1 || (*level == 2 && day_named(title).is_some()))
        .map(|(line, _, _)| line - 1)
        .collect();
    said.lines()
        .enumerate()
        .map(|(at, line)| {
            let lead = line.len() - line.trim_start().len();
            let marks = line[lead..].chars().take_while(|one| *one == '#').count();
            match cutting.contains(&at) {
                true => format!("{}###{}", &line[..lead], &line[lead + marks..]),
                false => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
