//! The icons of what a plugin adds: one of those Tisty draws, or a drawing of its own in the same line.

use crate::api::NEXT;
use crate::contributes::{Contributes, ICONS};

/// What goes before the line of a drawing: the `d` of one SVG path, on the square of 24 every icon has.
pub const DRAWN: &str = "path:";
pub const LONGEST_DRAWN: usize = 1_024;

pub(crate) fn fits(icon: &str) -> bool {
    ICONS.contains(&icon) || (NEXT && of_its_own(icon))
}

pub(crate) fn of_its_own(icon: &str) -> bool {
    icon.strip_prefix(DRAWN).is_some_and(traced)
}

// Only commands and plain numbers, so there is nothing in it to run, to fetch or to be read as markup.
fn traced(line: &str) -> bool {
    let draws = |c: char| "LHVCSQTAlhvcsqta".contains(c);
    let known = |c: char| draws(c) || "MmZz .,+-".contains(c) || c.is_ascii_digit();
    line.len() <= LONGEST_DRAWN
        && line.starts_with(['M', 'm'])
        && line.chars().all(known)
        && line.contains(draws)
}

/// The icon of everything it adds.
pub(crate) fn of(adds: &Contributes) -> impl Iterator<Item = &str> {
    let bars = adds.bars.iter().filter_map(|one| one.icon.as_deref());
    let views = adds.views.iter().map(|one| one.icon.as_str());
    let captures = adds.captures.iter().map(|one| one.icon.as_str());
    let rows = adds.sheets.iter().filter_map(|one| one.row.as_ref());
    let sections = adds.trees.iter().flat_map(|one| &one.sections);
    bars.chain(views)
        .chain(captures)
        .chain(rows.map(|row| row.icon.as_str()))
        .chain(sections.filter_map(|one| one.icon.as_deref()))
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "icons_test.rs"]
mod tests;
