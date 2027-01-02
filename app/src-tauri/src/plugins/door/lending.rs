//! Which blocks a plugin may draw, by what the person closed.

use tisty_core::State;
use tisty_core::api::documents::policy::{self, Agents, Plugins};
use tisty_core::model::Kept;
use tisty_plugin::bridge::holds;
use tisty_plugin::fences;
use tisty_plugin::record::Installed;

use super::reach::shut_to_plugins;

const DRAWS: &str = "ui.blocks";

// What none of these does is let the words of a block out, or into anything but that block, without the person's hand.
// Whatever is not here keeps a plugin out, what the API gains later too.
const KEEPS_THE_WORDS_IN: &[&str] = &[
    DRAWS,
    "ui.bars",
    "blocks.write",
    "ui.copy",
    "ui.save",
    "libraries.bundled",
];

/// Which plugin draws the mermaid fences here, and the language of the block at hand.
pub(crate) type Drawn<'a> = (Option<&'a str>, &'a str);

/// Whether what it draws goes to it in what the person closed too. One made for 1.0, only the diagrams it was chosen for.
pub(crate) fn everywhere(record: &Installed, drawer: Option<&str>) -> bool {
    (record.speaks_next() || drawer == Some(record.id.as_str())) && keeps_the_words_in(record)
}

/// Reviewed by Tisty, and with no way to let the words out. What it may still ask for counts as given: it would come with
/// the words already read.
fn keeps_the_words_in(record: &Installed) -> bool {
    fences::reviewed(record.provenance)
        && holds(record, DRAWS)
        && record
            .declared
            .iter()
            .chain(&record.granted)
            .all(|grant| KEEPS_THE_WORDS_IN.contains(&grant.id.as_str()))
}

// A block is handed only its own fence, so what a plugin may read decides nothing here: only what the person closed keeps
// it as code.
pub(crate) fn lends(state: &State, record: &Installed, kept: &Kept) -> bool {
    holds(record, DRAWS)
        && (!closed(state, record, kept) || (record.speaks_next() && keeps_the_words_in(record)))
}

/// Closed by the person to plugins, and for one made for 1.1 to their assistants too. One that only asks before it lets
/// an assistant in is no more open than that, and what came out of a closed diary neither.
fn closed(state: &State, record: &Installed, kept: &Kept) -> bool {
    let class = policy::class_unread(state, kept);
    let ruled = policy::marked::held_unread(state, kept, class);
    let of_a_book = || {
        let mut from = kept.hung_from.iter();
        from.any(|one| state.policies.books.contains(one))
    };
    let to_assistants = || {
        ruled.agents != Agents::Open
            || (of_a_book() && policy::of(state, policy::DIARY).agents != Agents::Open)
    };
    ruled.plugins == Plugins::Hidden || (record.speaks_next() && to_assistants())
}

// The diary draws its blocks and offers no window over them, to nobody.
pub(crate) fn opens_window(
    state: &State,
    record: &Installed,
    kept: &Kept,
    (drawer, language): Drawn,
) -> bool {
    let draws = match fences::is_mermaid(language) {
        true => drawer == Some(record.id.as_str()),
        false => record.speaks_next(),
    };
    if draws && keeps_the_words_in(record) {
        return policy::class_unread(state, kept) != policy::DIARY;
    }
    !shut_to_plugins(state, &record.id, kept) && lends(state, record, kept)
}

#[cfg(test)]
#[path = "lending_test.rs"]
mod tests;
