use std::collections::BTreeSet;
use std::sync::Mutex;

use tisty_core::api::documents::docs;
use tisty_plugin::calls::Fault;
use tisty_plugin::record::Installed;

use super::{Asked, Hand, Ideas, Keeps, Whose, refused};
use crate::answers::laying::held_alone;
use crate::plugin_bridge::caught_up;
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
}

impl Rewritten {
    pub fn changed(&self) -> bool {
        self.was != self.whole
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
            asked.judged(&now, one.id, Ideas::AsTheyAre, |was| {
                let print = docs::print_of_text(was);
                match one.print {
                    Some(named) if named != print => Err(Fault::changed(print)),
                    _ => (one.make)(was),
                }
            })
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let mut done: Vec<Rewritten> = Vec::with_capacity(changes.len());
    for change in changes {
        let made = Rewritten {
            file: change.file.clone(),
            was: change.was.clone(),
            whole: change.will.clone(),
        };
        if !only_try && docs::settled(&made.was) != made.whole {
            let wrote = asked.rewrite(&mut now, &alone, change, Whose::Plugin, Keeps::AsAlways);
            if let Err(why) = wrote {
                drop(alone);
                let _ = back(&mut now, &done);
                return Err(why);
            }
            let root = now.paths.docs();
            let whole = docs::read(&root, &made.file).unwrap_or(made.whole);
            done.push(Rewritten { whole, ..made });
            continue;
        }
        let whole = match only_try {
            true => made.whole,
            false => made.was.clone(),
        };
        done.push(Rewritten { whole, ..made });
    }
    drop(now);
    let _ = caught_up(session);
    Ok(done)
}

/// Each says again what it said, or none does when any of them changed since.
pub fn undone(session: &Mutex<Session>, all: &[Rewritten]) -> Answer<Vec<Stirred>> {
    let mut now = crate::held(session);
    now.reload()?;
    back(&mut now, all)
}

fn back(now: &mut Session, all: &[Rewritten]) -> Answer<Vec<Stirred>> {
    let root = now.paths.docs();
    let changed: Vec<&Rewritten> = all.iter().filter(|one| one.changed()).collect();
    let stands = |one: &&Rewritten| docs::read(&root, &one.file).is_ok_and(|is| is == one.whole);
    if !changed.iter().all(stands) {
        return Err(Refusal::of("undoChanged"));
    }
    let mut stirred = Vec::with_capacity(changed.len());
    for one in changed {
        crate::answers::earlier::put_back(now, &one.file, &one.was)?;
        stirred.push(Stirred::of(&one.file, &one.whole, &one.was));
    }
    Ok(stirred)
}
