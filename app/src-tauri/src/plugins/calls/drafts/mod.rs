use serde_json::{Value, json as said};
use tisty_core::api::programs::held_drafts::{self, Draft, To};
use tisty_plugin::calls::drafts::{DraftsDrop, DraftsSave, LONGEST_HELD};
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::calls::{Fault, Refused, json, read};

use crate::plugins::Pass;
use crate::plugins::asking::writing::drafted::{ADDS, Drafted};
use crate::plugins::asking::writing::{HandAt, Written};
use crate::plugins::kept::blocks::Put;
use crate::plugins::kept::drafts::Keeping;
use crate::viewing::Fenced;

mod answer;
mod blocks;
mod holding;
pub(crate) mod pages;
mod places;
mod saving;
mod told;

pub use answer::answer;

const DOCS: &str = "docs.write";

const BLOCKS: &str = "blocks.write";

/// What holds the draft of a block: whoever shows it keeps what is typed in it, though only the first one writes it.
const HELD_BLOCKS: [&str; 2] = [BLOCKS, "ui.blocks"];

const _: () = assert!(LONGEST_HELD == held_drafts::MOST_CHARS);

/// What a page gets back, and what the windows have to hear of.
struct Saved {
    settled: Settled,
    did: Option<Did>,
}

enum Did {
    Written(Written),
    Put(Put),
}

/// Who asks, over what this computer holds.
struct Desk<'a> {
    kept: Keeping<'a>,
    pass: &'a Pass,
    writer: &'a str,
    /// Where the person is typing right now, as the window saw it.
    hand: Option<&'a HandAt>,
    chosen: &'a dyn Fn(&HandAt) -> bool,
    stopped: &'a dyn Fn() -> bool,
    blocks: Blocks,
}

/// Which blocks may be told of: the one the window has open, or any of the plugin's once its window is gone.
enum Blocks {
    None,
    Open(Box<Fenced>),
    Any,
}

/// What a place says now, or none once it is gone.
type Now = Option<String>;

impl Desk<'_> {
    fn docs(&self) -> Drafted<'_> {
        Drafted {
            session: self.kept.session,
            record: self.pass.whole(),
            stopped: self.stopped,
        }
    }

    /// Any of them opens it, and the first is the one to ask for.
    fn needs(&self, any: &[&'static str]) -> Result<(), Fault> {
        match any.iter().any(|one| self.pass.holds(one)) {
            true => Ok(()),
            false => Err(self.pass.lacks(any[0]).into()),
        }
    }

    /// A block may be held by who may not write it. The rest is held only by who writes there.
    fn may_save(&self, to: &To) -> Result<(), Fault> {
        match to {
            To::Block { .. } => self.needs(&[BLOCKS]),
            _ => Ok(()),
        }
    }

    fn found(&self, name: &str) -> Result<(Draft, Now), Fault> {
        let draft = self
            .kept
            .drafts
            .one(&self.kept.key, name)
            .map_err(refused)?;
        let now = self.now_of(&draft)?;
        Ok((draft, now))
    }

    fn drop(&self, name: &str) -> Result<Settled, Fault> {
        if self.at_rest(name).is_none() {
            self.found(name)?;
            self.kept
                .drafts
                .drop(&self.kept.key, name)
                .map_err(refused)?;
        }
        Ok(nothing(Outcome::Done))
    }

    fn answered(&self, name: &str, args: &Value) -> Result<(Value, Option<Did>), Fault> {
        let value = match name {
            "drafts.hold" => json(&self.hold(read(args)?)?)?,
            "drafts.get" => json(&self.get(read(args)?)?)?,
            "drafts.save" => {
                let DraftsSave { draft } = read(args)?;
                let Saved { settled, did } = self.save(draft.as_str())?;
                return Ok((json(&settled)?, did));
            }
            "drafts.drop" => {
                let DraftsDrop { draft } = read(args)?;
                json(&self.drop(draft.as_str())?)?
            }
            _ => return Err(Refused::Unknown.into()),
        };
        Ok((value, None))
    }

    fn closed<'i>(&self, left: impl Iterator<Item = &'i str>) -> Vec<Did> {
        let saves = |id: &&str| {
            let draft = self.kept.drafts.one(&self.kept.key, id);
            draft.is_ok_and(|one| one.closed == held_drafts::WhenClosed::Save && !one.is_half_in())
        };
        // One that cannot go in stays held, and is there when a page asks.
        let saved = left.filter(saves).filter_map(|id| self.save(id).ok());
        saved.filter_map(|saved| saved.did).collect()
    }
}

/// Whether it goes over words that are there, told against them: only for who reads them.
fn is_over(to: &To) -> bool {
    matches!(to, To::Doc { .. } | To::Entry { .. })
}

/// What opens the document of a draft: a new entry needs only the permission to add.
fn opening(to: &To) -> &'static [&'static str] {
    match to.is_new() {
        true => &ADDS,
        false => &[DOCS],
    }
}

fn refused(why: held_drafts::Refused) -> Fault {
    match why {
        held_drafts::Refused::Invalid => Fault::invalid("draft"),
        held_drafts::Refused::Missing => Refused::Missing.into(),
        held_drafts::Refused::TooBig => Refused::TooBig.into(),
        held_drafts::Refused::Full => Refused::Full.into(),
        held_drafts::Refused::Unkept(_) => Refused::Failed.into(),
    }
}

fn done(doc: &str, print: Option<String>) -> Result<Settled, Fault> {
    let thing = serde_json::from_value(said!({ "doc": doc })).map_err(|_| Refused::Failed)?;
    Ok(Settled {
        answer: Outcome::Done,
        things: vec![thing],
        print,
        review: None,
    })
}

fn waiting() -> Settled {
    nothing(Outcome::Waiting)
}

fn nothing(answer: Outcome) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review: None,
    }
}

#[cfg(test)]
#[path = "drafts_test.rs"]
mod tests;
