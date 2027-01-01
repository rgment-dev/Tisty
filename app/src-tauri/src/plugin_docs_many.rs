use std::collections::BTreeSet;
use std::sync::Mutex;

use tisty_core::api::documents::{docs, policy};
use tisty_core::api::syncing::agents;
use tisty_plugin::calls::Fault;
use tisty_plugin::record::Installed;

use super::{By, Change, Ideas, Judging, Keeps, Whose, refused};
use crate::answers::laying::held_alone;
use crate::answers::papers::writable;
use crate::answers::{agent_rewrite, earlier};
use crate::plugin_bridge::Refused;
use crate::plugins::door::prints::Prints;
use crate::plugins::door::reach::doc_within;
use crate::plugins::kept::found::caught_up;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::talked::converses;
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
    /// Whether the person had approved it: only then is it approved again.
    approved: bool,
}

impl Rewritten {
    /// One whose words change in what Tisty itself says of it, and not in what a plugin asked to put there.
    pub fn settled(now: &Session, file: &str, was: String, whole: String) -> Self {
        Self {
            file: file.to_owned(),
            approved: agent_rewrite::approved(now, file, &was),
            was,
            whole,
        }
    }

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
    let judging = Judging {
        record,
        opens,
        stopped,
        shown: false,
    };
    named_once(wanted)?;
    let (mut now, alone) = held_alone(session).map_err(refused)?;
    let changes = changes(&judging, &now, wanted)?;
    let mut done = foretold(&now, &changes);
    if only_try {
        return Ok(done);
    }
    let by = By {
        record,
        talks: converses(record),
    };
    let changes = books_first(&now, changes);
    laid(&by, &mut now, alone, changes, &mut done, false)?;
    drop(now);
    let _ = caught_up(session);
    Ok(done)
}

/// The print of the one that was written, for whoever wrote it. Several have none.
pub fn print_of(now: &Session, record: &Installed, done: &[Rewritten]) -> Option<String> {
    let [one] = done else {
        return None;
    };
    Some(print_in(now, record, &one.file, &one.whole))
}

pub fn print_in(now: &Session, record: &Installed, file: &str, whole: &str) -> String {
    Prints::of(now, record, file).told(whole)
}

fn named_once(wanted: &[Wanted<'_>]) -> Result<(), Fault> {
    let mut once = BTreeSet::new();
    match wanted.iter().all(|one| once.insert(one.id)) {
        true => Ok(()),
        false => Err(Fault::invalid("items")),
    }
}

fn changes(
    judging: &Judging<'_>,
    now: &Session,
    wanted: &[Wanted<'_>],
) -> Result<Vec<Change>, Fault> {
    let each = wanted.iter().map(|one| {
        // The header of a task's words is the task's: its day, its list and its tags.
        let tasks = doc_named(&now.state, one.id).is_some_and(|kept| {
            doc_within(&now.state, judging.record, kept, judging.opens)
                && now.state.of_a_task(kept).is_some()
        });
        if tasks {
            return Err(Refused::Unfit.into());
        }
        judging.judged(now, one.id, Ideas::AsTheyAre, |was| {
            if let Some(named) = one.print {
                Prints::of(now, judging.record, one.id).stands(named, was)?;
            }
            (one.make)(was)
        })
    });
    each.collect()
}

fn foretold(now: &Session, changes: &[Change]) -> Vec<Rewritten> {
    let each = changes.iter().map(|change| Rewritten {
        file: change.file.clone(),
        was: change.was.clone(),
        whole: change.will.clone(),
        approved: agent_rewrite::approved(now, &change.file, &change.was),
    });
    each.collect()
}

/// A page renamed rewrites its line in its book, so the book goes first.
fn books_first(now: &Session, changes: Vec<Change>) -> Vec<(usize, Change)> {
    let page = |file: &str| doc_named(&now.state, file).is_some_and(|kept| kept.page_of.is_some());
    let mut all: Vec<(usize, Change)> = changes.into_iter().enumerate().collect();
    all.sort_by_key(|(_, change)| page(&change.file));
    all
}

/// Writes them, or none when one cannot be. With `agreed`, what is for an assistant stands approved, for the person read it.
fn laid(
    by: &By<'_>,
    now: &mut Session,
    alone: docs::Alone,
    changes: Vec<(usize, Change)>,
    done: &mut [Rewritten],
    agreed: bool,
) -> Result<(), Fault> {
    let root = now.paths.docs();
    let mut wrote = Vec::with_capacity(changes.len());
    let lay = |now: &mut Session| -> Result<(), Fault> {
        for (nth, change) in changes {
            if docs::unchanged(&change.was, &change.will) {
                done[nth].whole = change.was;
                continue;
            }
            let meant = change.will.clone();
            by.rewrite(now, &alone, change, Whose::Plugin, Keeps::AsAlways)?;
            wrote.push(nth);
            let one = &mut done[nth];
            if let Ok(whole) = docs::read(&root, &one.file) {
                one.whole = whole;
            }
            // Other words may have reached the disk meanwhile, and nobody read those.
            if agreed && agents::claimed(&one.whole) && docs::unchanged(&one.whole, &meant) {
                now.retell_written(&one.file, &one.whole, None);
            }
        }
        Ok(())
    };
    let Err(why) = lay(now) else {
        read_again(now, done, &wrote);
        return Ok(());
    };
    drop(alone);
    read_again(now, done, &wrote);
    let wrote: Vec<Rewritten> = wrote.iter().map(|nth| done[*nth].clone()).collect();
    match back(now, &wrote) {
        Ok(_) => Err(why),
        Err(_) => Err(Refused::Failed.into()),
    }
}

/// What each would say, for the person to be shown it before any is written: this way alone, what an assistant is told of
/// a document may change too.
pub fn to_show(
    now: &Session,
    record: &Installed,
    opens: &'static str,
    wanted: &[Wanted<'_>],
) -> Result<Vec<Rewritten>, Fault> {
    named_once(wanted)?;
    let judging = Judging {
        record,
        opens,
        stopped: &|| false,
        shown: true,
    };
    Ok(foretold(now, &changes(&judging, now, wanted)?))
}

/// Those the person was shown and said yes to: every one is written, or none.
pub fn agreed(
    now: &mut Session,
    record: &Installed,
    all: &[Rewritten],
) -> Result<Vec<Rewritten>, Fault> {
    let by = By {
        record,
        talks: converses(record),
    };
    let alone = docs::hold(&now.paths.docs()).ok_or(Refused::Busy)?;
    let change = |one: &Rewritten| Change {
        file: one.file.clone(),
        was: one.was.clone(),
        will: one.whole.clone(),
        class: policy::DOC,
    };
    let changes = books_first(now, all.iter().map(change).collect());
    let mut done = all.to_vec();
    laid(&by, now, alone, changes, &mut done, true)?;
    Ok(done)
}

/// Words that come back over just those, approved only if the person had: a plugin may have written them, and the
/// document may be an assistant's one day.
pub(super) fn put_back(
    now: &mut Session,
    file: &str,
    (over, was): (&str, &str),
    approved: bool,
) -> Answer<()> {
    let coming = earlier::returning(now, file, was)?;
    if coming.now != over {
        return Err(Refusal::of("undoChanged"));
    }
    earlier::returned_as(now, file, coming, approved, |writer| writer).map(|_| ())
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

pub fn back(now: &mut Session, all: &[Rewritten]) -> Answer<Vec<Stirred>> {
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
        put_back(now, &one.file, (&one.whole, &one.was), one.approved)?;
        stirred.push(Stirred::of(&one.file, &one.whole, &one.was));
    }
    Ok(stirred)
}
