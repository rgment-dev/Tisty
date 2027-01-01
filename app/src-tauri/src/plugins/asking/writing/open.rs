use tisty_core::api::documents::kinds::{self, Rewrite};
use tisty_core::api::syncing::agents::{self, Card, Renamed};
use tisty_core::model::Kept;
use tisty_markdown::front;
use tisty_plugin::calls::{Fault, Refused};

use super::refused;
use crate::answers::papers::writable;
use crate::plugins::asking::agents::header::{heads_a_skill, name_stands};
use crate::plugins::kept::kinds::class_kept;
use crate::plugins::kept::linked_book::linked_to;
use crate::plugins::kept::why::because;
use crate::{Refusal, Session};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ideas {
    AsTheyAre,
    Arriving,
    /// One entry changes in its place, which a document that is only added to takes from the person's hand.
    InPlace,
}

/// How a document is open to a plugin that would change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opened {
    AsAny,
    /// Written for an assistant, by one the person let into the folder of assistants.
    ForAgents,
    /// The same, when the person is to be shown what changes and where it goes before anything is written.
    #[cfg(tisty_flag = "plugin_api_next")]
    Shown,
}

/// Whether a plugin may change what this document says at all, whatever it would say. One written for an assistant opens
/// only with what `lets` asks for, a permission given over that very folder; given over all or over another, it stays shut.
pub(crate) fn opens_to_change(
    now: &Session,
    lets: &dyn Fn() -> bool,
    kept: &Kept,
) -> Result<Opened, Fault> {
    let opened = match agents::owns(&now.paths.docs(), &now.state, kept) {
        false => Opened::AsAny,
        true if lets() => Opened::ForAgents,
        true => {
            return Err(because(
                Refused::Unfit,
                Refusal::of("agentDocNotForPlugins"),
            ));
        }
    };
    // Only what the plugin looks after outside by itself; what Tisty keeps the same as a file follows on its own.
    if linked_to(&now.paths, &kept.file) {
        return Err(Refused::Unfit.into());
    }
    if kept.compacted.is_some() {
        return Err(because(Refused::Unfit, Refusal::of("compactionUnjudged")));
    }
    writable(&now.state, &kept.file).map_err(refused)?;
    Ok(opened)
}

/// What a document is changes only by the person's own hand, and so does what an assistant takes it for.
pub(crate) fn stays_as_it_is(
    opened: Opened,
    class: &str,
    (was, will): (&str, &str),
    ideas: Ideas,
) -> Result<(), Fault> {
    let declared = kinds::declared(class);
    if ideas != Ideas::InPlace && declared.is_some_and(|one| one.write.rewrite == Rewrite::No) {
        return Err(Refused::Unfit.into());
    }
    let as_notes = front::noted(was) && front::noted(will);
    let holds_ideas = declared.is_some() || as_notes || ideas == Ideas::Arriving;
    let claimed = [was, will].map(agents::claimed);
    let as_told = match opened {
        Opened::AsAny => claimed == [false, false],
        Opened::ForAgents => {
            claimed[0] == claimed[1] && taken_alike(was, will) && may_be_called(was, will)
        }
        #[cfg(tisty_flag = "plugin_api_next")]
        Opened::Shown => claimed[0] == claimed[1] && goes_elsewhere(was, will),
    };
    match as_told && class_kept(was, will, holds_ideas) {
        true => Ok(()),
        false => Err(Refused::Unfit.into()),
    }
}

/// Whether an assistant takes both for the same: the kind, the place, how it is written and when it runs. One whose header
/// gives no card may be a value away from giving another, so then the headers are one.
fn taken_alike(was: &str, will: &str) -> bool {
    let header = |body: &str| front::span(body).map(|at| body[at].to_owned());
    match (Card::of(was), Card::of(will)) {
        (None, None) => header(was) == header(will),
        (was, will) => was == will,
    }
}

/// Whether a skill keeps its name, or takes one a skill may have and Tisty does not.
fn may_be_called(was: &str, will: &str) -> bool {
    let Some(card) = Card::of(will).filter(heads_a_skill) else {
        return true;
    };
    match agents::renamed(was, will) {
        Renamed::No => true,
        Renamed::To(name) => name_stands(&card, &name),
        Renamed::Unsure => false,
    }
}

/// Whether all an assistant takes otherwise is where a rule or a skill goes. What runs, and what it remembers, stays put.
#[cfg(tisty_flag = "plugin_api_next")]
fn goes_elsewhere(was: &str, will: &str) -> bool {
    use tisty_core::api::syncing::agents::Kind::{Rule, Skill};
    let moves = |card: &Card| matches!(card.kind, Rule | Skill);
    let cards = Card::of(was).zip(Card::of(will));
    taken_alike(was, will)
        || cards
            .is_some_and(|(was, will)| moves(&was) && moves(&will) && was.computer == will.computer)
}

/// What an assistant is told a document is and when to read it, in whichever of its headers.
pub(super) fn told_of_it(body: &str) -> Vec<(String, Vec<String>)> {
    let inner = front::inner(body).map_or("", |at| &body[at..]);
    let all = front::fields(body).into_iter().chain(front::fields(inner));
    all.filter(|one| told_to_agents(&one.key))
        .map(|one| (one.key.to_ascii_lowercase(), one.values))
        .collect()
}

/// Why a plugin is refused what the person is to be shown first. Its page never hears this code: Tisty's window asks them.
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) const SHOWN_FIRST: &str = "agentDocShownFirst";

#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) fn shown_first() -> Fault {
    because(Refused::Unfit, Refusal::of(SHOWN_FIRST))
}

/// The person says yes to these, whoever writes them.
pub(crate) fn told_to_agents(name: &str) -> bool {
    [front::AGENT, "name", "description"]
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one))
}
