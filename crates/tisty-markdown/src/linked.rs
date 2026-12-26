use crate::{Block, Mark, Span, nowhere, read};

/// Where the link that starts at a byte of the text leads, told by the reading that draws the page.
/// A picture or a card leads to what it names; a place within the same page leads nowhere else.
pub fn link_at(text: &str, at: usize) -> Option<String> {
    let page = read(text);
    let to = in_blocks(&page.blocks, at)?.trim();
    (!nowhere(to) && !to.starts_with('#')).then(|| to.to_owned())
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
