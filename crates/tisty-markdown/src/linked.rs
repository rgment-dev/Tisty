use crate::{Block, Kind, Mark, Span, nowhere, read};

/// Where the link that starts at a byte of the text leads, told by the reading that draws the page.
/// A picture or a card leads to what it names; a place within the same page leads nowhere else.
pub fn link_at(text: &str, at: usize) -> Option<String> {
    let page = read(text);
    let to = in_blocks(&page.blocks, at)?.trim();
    (!nowhere(to) && !to.starts_with('#')).then(|| to.to_owned())
}

/// Whether a link, a picture or a card of the text leads to that address, by the same reading.
pub fn cites(text: &str, address: &str) -> bool {
    links_in(&read(text).blocks, address)
}

fn links_in(blocks: &[Block], address: &str) -> bool {
    blocks.iter().any(|one| {
        let here = |span: &Span| match &span.mark {
            Mark::Link { to } | Mark::Image { src: to } => to.trim() == address,
            _ => false,
        };
        // A label defined twice reads as the first in the whole text, and as its own in a part of it drawn alone.
        let defined = matches!(&one.kind, Kind::Definition { to, .. } if to.trim() == address);
        defined || one.spans.iter().any(here) || links_in(&one.inner, address)
    })
}

fn in_blocks(blocks: &[Block], at: usize) -> Option<&str> {
    blocks.iter().find_map(|one| {
        let here = one.spans.iter().find_map(|span| led(span, at));
        here.or_else(|| in_blocks(&one.inner, at))
    })
}

fn led(span: &Span, at: usize) -> Option<&str> {
    if span.at.start != at {
        return None;
    }
    match &span.mark {
        Mark::Link { to } => Some(to),
        Mark::Image { src } => Some(src),
        _ => None,
    }
}

#[cfg(test)]
#[path = "linked_test.rs"]
mod tests;
