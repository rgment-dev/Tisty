//! A call of a plugin that waits for the person. It is kept as it came and never as words: nothing here can land it in a
//! document, and a yes judges it again whole.
use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ulid::Ulid;

use super::{LONGEST, MOST, Proposed, ROOM, Shelf, there, turn};
use crate::docs::print_of_text;
use crate::event::Whose;
use crate::model::{DocId, FolderId};
use crate::store::write_atomic;
use crate::text::{TITLE_AT_MOST, plain_line};
use crate::{Error, Result};

pub(super) const CALL: &str = "call";
pub(super) const ARGS: &str = "args";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Called {
    #[serde(skip)]
    pub id: Ulid,
    pub by: Whose,
    pub method: String,
    /// Every document it would change, with the print of what each said when it was left.
    pub docs: BTreeMap<DocId, String>,
    /// Where it would put something new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
    pub title: String,
    pub at: Timestamp,
    /// Names the call: whose, which and with what.
    pub print: String,
    /// What the plugin sent, kept apart: it is long, and only who opens the call needs it.
    pub bytes: u64,
    /// Names the words the last yes was about to leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Calling<'a> {
    pub by: &'a Whose,
    pub method: &'a str,
    pub args: &'a str,
    pub docs: &'a BTreeMap<DocId, String>,
    pub folder: Option<FolderId>,
    /// Already covered where it carried a secret.
    pub title: &'a str,
    pub at: Timestamp,
}

fn named(by: &Whose, method: &str, args: &str) -> String {
    let loose = if by.loose { "loose" } else { "" };
    print_of_text(&[by.plugin.as_str(), loose, method, args].join("\0"))
}

impl Shelf {
    /// Leaves a call waiting. The same one again is the one that waits already, and all share the room of its proposals.
    pub fn leave(&self, asked: &Calling<'_>) -> Result<Proposed> {
        if asked.docs.is_empty() && asked.folder.is_none() {
            return Ok(Proposed::Unfit);
        }
        if asked.args.len() > LONGEST {
            return Ok(Proposed::TooLong);
        }
        let call = Called {
            id: Ulid::generate(),
            by: asked.by.clone(),
            method: asked.method.to_owned(),
            docs: asked.docs.clone(),
            folder: asked.folder,
            title: plain_line(asked.title, TITLE_AT_MOST),
            at: asked.at,
            print: named(asked.by, asked.method, asked.args),
            bytes: asked.args.len() as u64,
            agreed: None,
        };
        let _turn = turn();
        let calls = self.calls()?;
        let mine: Vec<&Called> = calls.iter().filter(|one| one.by == call.by).collect();
        // It keeps what each document said the first time: asking again never hides that one changed since.
        let again = |one: &&&Called| one.print == call.print && self.args(one).is_some();
        if let Some(had) = mine.iter().find(again) {
            return Ok(Proposed::As(had.id));
        }
        let cards = self.cards()?;
        let words = cards.iter().filter(|one| one.by == call.by);
        let (many, weighs) = words
            .map(|one| one.bytes)
            .chain(mine.iter().map(|one| one.bytes))
            .fold((0, 0_u64), |(many, weighs), one| {
                (many + 1, weighs.saturating_add(one))
            });
        if many >= MOST || weighs.saturating_add(call.bytes) > ROOM {
            return Ok(Proposed::Full);
        }
        std::fs::create_dir_all(&self.folder)?;
        let _ = crate::paths::ours_alone(&self.folder);
        write_atomic(&self.at(call.id, ARGS), asked.args.as_bytes())
            .and_then(|()| self.called(&call))
            .inspect_err(|_| self.emptied(call.id))?;
        Ok(Proposed::As(call.id))
    }

    fn called(&self, call: &Called) -> Result<()> {
        let said = serde_json::to_vec(call).map_err(|e| Error::Io(std::io::Error::other(e)))?;
        write_atomic(&self.at(call.id, CALL), &said)
    }

    /// Every call that waits, in no order. One that cannot be read is left out and stays on the disk.
    pub fn calls(&self) -> Result<Vec<Called>> {
        let found = self.files()?.into_iter();
        let calls = found.filter(|(_, part, _)| part == CALL);
        Ok(calls.filter_map(|(id, _, _)| self.call(id)).collect())
    }

    pub fn call(&self, id: Ulid) -> Option<Called> {
        let said: Called = there(&self.at(id, CALL)).ok()??;
        Some(Called { id, ..said })
    }

    /// What the plugin sent, to the letter. None once the call or that was altered on the disk.
    pub fn args(&self, call: &Called) -> Option<String> {
        let args = std::fs::read_to_string(self.at(call.id, ARGS)).ok()?;
        (call.print == named(&call.by, &call.method, &args)).then_some(args)
    }

    /// Kept before the yes writes, so one cut short is told apart from one that never was.
    pub fn agree_call(&self, id: Ulid, leaves: &str) -> Result<()> {
        let _turn = turn();
        let Some(call) = self.call(id) else {
            return Ok(());
        };
        self.called(&Called {
            agreed: Some(leaves.to_owned()),
            ..call
        })
    }

    /// Nobody said yes nor no to it, and there is nothing left to say it to.
    pub fn let_go(&self, id: Ulid) -> Result<bool> {
        let _turn = turn();
        self.taken_out(id)
    }

    /// How many of its calls wait. They go with it, for only the plugin that made one can answer for it.
    pub fn calls_of(&self, by: &Whose) -> Result<usize> {
        Ok(self.calls()?.iter().filter(|one| one.by == *by).count())
    }

    pub fn calls_go(&self, by: &Whose) -> Result<usize> {
        let _turn = turn();
        let mine = self.calls()?.into_iter().filter(|one| one.by == *by);
        self.all_out(mine.map(|one| one.id).collect())
    }
}

#[cfg(test)]
#[path = "calls_test.rs"]
mod tests;
