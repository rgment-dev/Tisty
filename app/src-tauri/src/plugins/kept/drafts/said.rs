use std::path::Path;

use jiff::Timestamp;
use tisty_core::api::documents::entries::{self, By as Cut};
use tisty_core::api::documents::history;
use tisty_core::api::programs::held_drafts::{self, To};
use tisty_markdown::diagrams::{Seek, still_sought};

use crate::viewing::Fenced;

/// Whether a document said so from then on, though it does no more: somebody took it out since.
pub(super) fn said_since(
    data: &Path,
    file: &str,
    since: Option<Timestamp>,
    says: impl Fn(&str) -> bool,
) -> bool {
    let all = history::versions(data, file).into_iter();
    let later = all.filter(|one| since.is_some_and(|since| one.replaced >= since));
    let mut bodies = later.filter_map(|one| history::read(data, file, &one.print));
    bodies.any(|body| says(&body))
}

/// How many times a document says these words and nothing else in their lines, as it has them and as its entries show
/// them.
pub(crate) fn times(body: &str, kind: &str, words: &str) -> usize {
    let words = lines_of(words.trim());
    let said = |text: &str| {
        let all = lines_of(text);
        all.windows(words.len().max(1))
            .filter(|some| *some == words)
            .count()
    };
    let shown = entries::entries(body, Cut::of(kind, body));
    let shown = shown.iter().flat_map(|one| &one.pieces);
    said(body) + shown.map(|one| said(&one.text)).sum::<usize>()
}

fn lines_of(text: &str) -> Vec<&str> {
    // A heading goes in at the depth its document gives it.
    text.lines()
        .map(|line| line.trim().trim_start_matches('#').trim_start())
        .collect()
}

/// Whether a draft is of the very block a window has open, and not of another one of its language.
pub(crate) fn is_of(
    open: &Fenced,
    to: &To,
    body: Option<&str>,
    at: Option<&held_drafts::Block>,
) -> bool {
    let To::Block { doc, language, nth } = to else {
        return false;
    };
    if *doc != open.paper.file || *language != open.language {
        return false;
    }
    let seek = Seek::Fence(language);
    let here = body
        .and_then(|body| still_sought(body, seek, open.place, &open.was))
        .map_or(open.place.nth, |(place, _)| place.nth);
    // In doubt it is still told to the window it was typed in, where nothing is written until it is clear.
    at.is_none_or(|one| one.nth == here || (!one.sure && *nth == open.place.nth))
}
