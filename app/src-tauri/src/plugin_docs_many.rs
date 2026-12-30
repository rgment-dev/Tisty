use std::collections::BTreeSet;
use std::sync::Mutex;

use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents;
use tisty_plugin::calls::Fault;
use tisty_plugin::record::Installed;

use super::{Asked, Change, Hand, Ideas, Keeps, Whose, refused};
use crate::answers::laying::held_alone;
use crate::answers::papers::writable;
use crate::answers::{agent_rewrite, earlier};
use crate::plugin_bridge::{Refused, caught_up, doc_named, doc_within};
use crate::viewing::Stirred;
use crate::{Answer, Refusal, Session};

type Make<'a> = Box<dyn Fn(&str) -> Result<String, Fault> + 'a>;

/// One document, and what it is to say from what it says.
pub struct Wanted<'a> {
    pub id: &'a str,
    pub print: Option<&'a str>,
    pub make: Make<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rewritten {
    pub file: String,
    pub was: String,
    pub whole: String,
    /// Whether the person had approved it for an assistant: only then is it approved again.
    approved: bool,
}

impl Rewritten {
    pub fn changed(&self) -> bool {
        !docs::unchanged(&self.was, &self.whole)
    }

    pub fn stirred(&self) -> Stirred {
        Stirred::of(&self.file, &self.was, &self.whole)
    }
}

/// Every one of them is written, or none. With `only_try`, none is, and it tells what each would say.
pub fn rewritten(
    session: &Mutex<Session>,
    record: &Installed,
    opens: &'static str,
    wanted: &[Wanted<'_>],
    only_try: bool,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Rewritten>, Fault> {
    caught_up(session)?;
    let hand = Hand::default();
    let asked = Asked {
        session,
        record,
        opens,
        hand: &hand,
        stopped,
    };
    let mut once = BTreeSet::new();
    if !wanted.iter().all(|one| once.insert(one.id)) {
        return Err(Fault::invalid("items"));
    }
    let (mut now, alone) = held_alone(session).map_err(refused)?;
    let changes = wanted
        .iter()
        .map(|one| {
            // The header of a task's words is the task's: its day, its list and its tags.
            let tasks = doc_named(&now.state, one.id).is_some_and(|kept| {
                doc_within(&now.state, record, kept, opens) && now.state.of_a_task(kept).is_some()
            });
            if tasks {
                return Err(Refused::Unfit.into());
            }
            asked.judged(&now, one.id, Ideas::AsTheyAre, |was| {
                let print = docs::print_of_text(was);
                match one.print {
                    Some(named) if named != print => Err(Fault::changed(print)),
                    _ => (one.make)(was),
                }
            })
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let mut done: Vec<Rewritten> = changes
        .iter()
        .map(|change| Rewritten {
            file: change.file.clone(),
            was: change.was.clone(),
            whole: change.will.clone(),
            approved: approved_there(&now, &change.file, &change.was),
        })
        .collect();
    if only_try {
        return Ok(done);
    }
    let page = |now: &Session, file: &str| {
        doc_named(&now.state, file).is_some_and(|kept| kept.page_of.is_some())
    };
    let mut changes: Vec<(usize, Change)> = changes.into_iter().enumerate().collect();
    // A page renamed rewrites its line in its book, so the book goes first.
    changes.sort_by_key(|(_, change)| page(&now, &change.file));
    let mut wrote = Vec::with_capacity(changes.len());
    for (nth, change) in changes {
        if docs::unchanged(&change.was, &change.will) {
            done[nth].whole = change.was;
            continue;
        }
        if let Err(why) = asked.rewrite(&mut now, &alone, change, Whose::Plugin, Keeps::AsAlways) {
            read_again(&now, &mut done, &wrote);
            drop(alone);
            let wrote = done
                .iter()
                .enumerate()
                .filter(|(nth, _)| wrote.contains(nth));
            let wrote: Vec<Rewritten> = wrote.map(|(_, one)| one.clone()).collect();
            back(&mut now, &wrote).map_err(|_| Refused::Failed)?;
            return Err(why);
        }
        wrote.push(nth);
    }
    read_again(&now, &mut done, &wrote);
    drop(now);
    let _ = caught_up(session);
    Ok(done)
}

fn for_agents(now: &Session, file: &str) -> bool {
    let owned = |kept| agents::owns(&now.paths.docs(), &now.state, kept);
    doc_named(&now.state, file).is_some_and(owned)
}

fn approved_there(now: &Session, file: &str, was: &str) -> bool {
    for_agents(now, file) && agent_rewrite::approved(now, file, was)
}

/// Words that come back, approved for an assistant only if the person had: a plugin may have written them, wherever the
/// document was then.
pub(super) fn put_back(now: &mut Session, file: &str, was: &str, approved: bool) -> Answer<()> {
    if approved || !for_agents(now, file) {
        return earlier::put_back(now, file, was).map(|_| ());
    }
    writable(&now.state, file)?;
    agent_rewrite::put_back(now, file, was, false)?;
    now.corpus.forget(file);
    Ok(())
}

fn read_again(now: &Session, done: &mut [Rewritten], wrote: &[usize]) {
    let root = now.paths.docs();
    for nth in wrote {
        if let Ok(whole) = docs::read(&root, &done[*nth].file) {
            done[*nth].whole = whole;
        }
    }
}

/// Each says again what it said, or none does when any of them changed since. One that says it already is done, so
/// what was cut halfway can be asked again.
pub fn undone(session: &Mutex<Session>, all: &[Rewritten]) -> Answer<Vec<Stirred>> {
    let mut now = crate::held(session);
    now.reload()?;
    back(&mut now, all)
}

fn back(now: &mut Session, all: &[Rewritten]) -> Answer<Vec<Stirred>> {
    let root = now.paths.docs();
    let mut left = Vec::with_capacity(all.len());
    for one in all.iter().filter(|one| one.changed()) {
        let is = docs::read(&root, &one.file).map_err(|_| Refusal::of("undoChanged"))?;
        if docs::unchanged(&is, &one.was) {
            continue;
        }
        if is != one.whole {
            return Err(Refusal::of("undoChanged"));
        }
        writable(&now.state, &one.file)?;
        left.push(one);
    }
    // As when they were written: a page back at its name rewrites its line in its book.
    left.sort_by_key(|one| {
        doc_named(&now.state, &one.file).is_some_and(|kept| kept.page_of.is_some())
    });
    let mut stirred = Vec::with_capacity(left.len());
    for one in left {
        put_back(now, &one.file, &one.was, one.approved)?;
        stirred.push(Stirred::of(&one.file, &one.whole, &one.was));
    }
    Ok(stirred)
}
