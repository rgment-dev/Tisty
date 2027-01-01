use tisty_core::api::documents::docs::{self, BODY_AT_MOST};
use tisty_core::api::documents::{history, kinds, policy};
use tisty_core::event::{Way, Whence};
use tisty_plugin::calls::docs::DocWritten;
use tisty_plugin::calls::{Fault, Refused, json};
use tisty_plugin::manifest::Root;

use super::open::{Ideas, Opened, opens_to_change, stays_as_it_is, told_of_it};
use super::{PERMISSION, Written, refused};
use crate::Session;
use crate::answers::papers::{book_of, named_anew, unwritten};
use crate::plugins::Pass;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::why::{because, unread};
use crate::viewing::Stirred;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Whose {
    /// The person's own, through the plugin: nobody has to tell them, and the history says it came through it.
    Person,
    Plugin,
}

impl Whose {
    pub(super) fn told(self) -> bool {
        self == Self::Plugin
    }
}

/// What the history does with what the document said before.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keeps {
    AsAlways,
    /// The person was told it stays there, so a second one right after never takes the place of the first.
    EveryOne,
}

pub(super) struct Change {
    pub(super) file: String,
    pub(super) was: String,
    pub(super) will: String,
    pub(super) class: &'static str,
}

/// How a document is judged before it changes: by whom, through which permission, and whether the person is shown it first.
pub(super) struct Judging<'a> {
    pub(super) pass: &'a Pass,
    pub(super) opens: &'static str,
    pub(super) stopped: &'a dyn Fn() -> bool,
    #[cfg(tisty_flag = "plugin_api_next")]
    pub(super) shown: bool,
}

impl Judging<'_> {
    /// What opens the folder of assistants. The leave to write anywhere never did, and one plugin or another has it already.
    fn lets(&self) -> bool {
        self.opens != PERMISSION && self.pass.holds_root(self.opens, Root::Agents)
    }

    pub(super) fn judged(
        &self,
        now: &Session,
        id: &str,
        ideas: Ideas,
        make: impl FnOnce(&str) -> Result<String, Fault>,
    ) -> Result<Change, Fault> {
        let root = now.paths.docs();
        let kept = doc_named(&now.state, id)
            .filter(|kept| self.pass.doc_within(&now.state, kept, self.opens))
            .ok_or(Refused::Missing)?;
        let opened = opens_to_change(now, &|| self.lets(), kept)?;
        #[cfg(tisty_flag = "plugin_api_next")]
        let opened = match (opened, self.shown) {
            (Opened::ForAgents, true) => Opened::Shown,
            (opened, _) => opened,
        };
        // Those of another computer are only read here, by a plugin as by the person.
        crate::answers::agents_homes::read_here(now, &kept.file)
            .map_err(|why| because(Refused::Unfit, why))?;
        let class = policy::class_held(&root, &now.state, kept);
        let file = kept.file.clone();
        let was = docs::read(&root, &file).map_err(unread)?;
        let will = docs::settled(&make(&was)?);
        if will.len() as u64 > BODY_AT_MOST {
            return Err(Refused::TooBig.into());
        }
        stays_as_it_is(opened, class, (&was, &will), ideas)?;
        if opened == Opened::ForAgents && told_of_it(&was) != told_of_it(&will) {
            return Err(Refused::Unfit.into());
        }
        let declared = kinds::declared(class);
        let most = declared.and_then(|one| Some(one.entries.as_ref()?.at_most));
        if most.is_some_and(|most| super::longer(&was, &will, most)) {
            return Err(Fault::invalid("text"));
        }
        if (self.stopped)() {
            return Err(Refused::Cancelled.into());
        }
        Ok(Change {
            file,
            was,
            will,
            class,
        })
    }
}

/// Whose hand writes, and whether an agent may have told it the words.
pub(super) struct By<'a> {
    pub(super) pass: &'a Pass,
    pub(super) talks: bool,
}

impl By<'_> {
    // What it said before is kept first, as before this plugin, whoever's the words are.
    pub(super) fn rewrite(
        &self,
        now: &mut Session,
        alone: &docs::Alone,
        change: Change,
        whose: Whose,
        keeps: Keeps,
    ) -> Result<Written, Fault> {
        let Change {
            file, was, will, ..
        } = change;
        let print = docs::print_of_text(&was);
        let through = tisty_core::api::mcp::agent::through_plugin(self.pass.id());
        let by = history::Writer::now(now.paths.data(), Some(through));
        let by = match keeps {
            Keeps::AsAlways => by,
            Keeps::EveryOne => by.always(),
        };
        let made = docs::rewrite(alone, &by, &file, &will, &print)
            .map_err(|why| self.fault_of(now, &file, refused(unwritten(why))))?;
        let docs::Rewrite::Made { whole, .. } = made else {
            return Err(self.fault_of(now, &file, Refused::Changed.into()));
        };
        let hand = match whose {
            Whose::Plugin => None,
            Whose::Person => crate::signing(&now.state),
        };
        self.signing(now, whose, |now| {
            now.corpus.forget(&file);
            let title = docs::titled(&whole);
            let book = book_of(now, &file, &title);
            now.retell(&file, &whole, hand);
            named_anew(now, alone, book, &file, &title);
        });
        self.written(now, &file, (&was, &whole), whose.told())
    }

    /// What it is told of a document that says `whole` by now, where it said `was`.
    pub(super) fn written(
        &self,
        now: &Session,
        file: &str,
        (was, whole): (&str, &str),
        told: bool,
    ) -> Result<Written, Fault> {
        let said = DocWritten {
            id: file.to_owned(),
            print: self.pass.prints(now, file).told(whole),
            #[cfg(tisty_flag = "plugin_api_next")]
            entry: None,
        };
        Ok(Written {
            said: json(&said)?,
            doc: file.to_owned(),
            stirred: vec![Stirred::of(file, was, whole)],
            told,
            task: None,
        })
    }

    fn fault_of(&self, now: &Session, file: &str, fault: Fault) -> Fault {
        match (fault.why, docs::read(&now.paths.docs(), file)) {
            (Refused::Changed, Ok(is)) => Fault {
                reason: fault.reason,
                ..Fault::changed(self.pass.prints(now, file).told(&is))
            },
            _ => fault,
        }
    }

    pub(super) fn signing<T>(
        &self,
        now: &mut Session,
        whose: Whose,
        run: impl FnOnce(&mut Session) -> T,
    ) -> T {
        match whose {
            Whose::Plugin => {
                now.words_from(self.from(None), |now| now.as_plugin(self.pass.id(), run))
            }
            Whose::Person => {
                now.words_from(self.from(Some(Way::Sheet(self.pass.id().to_owned()))), run)
            }
        }
    }

    pub(super) fn from(&self, way: Option<Way>) -> Whence {
        Whence {
            way,
            talks: self.talks,
        }
    }
}
