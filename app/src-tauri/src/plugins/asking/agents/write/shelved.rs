use std::collections::BTreeSet;

use tisty_core::Op;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents::{self, Card, Kind};
use tisty_core::model::Kept;
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::filing::DocsMove;

use super::worded::{Beyond, same_skill};
use super::{Change, Desk, Left, Wish};
use crate::Session;
use crate::answers::agents_draft::Drafts;
use crate::answers::agents_sync::bodies;
use crate::answers::papers::writable;
use crate::answers::{agents_drop, agents_homes};
use crate::plugin_bridge::Refused;
use crate::plugins::asking::writing::many::{self, Rewritten};
use crate::plugins::asking::writing::moving::{Route, routed};
use crate::wiring::agents as places;

const HERE: &str = "goesHere";
const EVERYWHERE: &str = "goesAll";
const NOWHERE: &str = "goesOut";

/// One of them, as it stands and as it would.
struct Going<'a> {
    was: &'a Kept,
    body: String,
    card: Card,
    /// Whether an assistant still reads it there.
    stays: bool,
}

impl Desk<'_> {
    /// Its folder says whose computer a document is for, so its header is made to say the same.
    pub(super) fn shelved(&self, wish: Wish, asked: DocsMove) -> Result<Option<Change>, Fault> {
        let route = routed(self.session, self.pass, asked, true)?;
        if route.ops.is_empty() {
            return Ok(None);
        }
        let before = &self.session.state;
        let drafts = Drafts::over(self.session).told(route.ops.clone());
        let all = self.going(&route, &drafts)?;
        self.go_whole(&route, &drafts, &all)?;
        let mut docs = Vec::new();
        for one in all.iter().filter(|one| one.stays) {
            let then = drafts
                .state()
                .docs
                .get(&one.was.id)
                .ok_or(Refused::Missing)?;
            let computer = agents::computer_of(drafts.state(), then.folder);
            if one.card.computer == computer {
                continue;
            }
            agents_homes::resolved(before, one.was.id, then.folder).map_err(|_| Refused::Unfit)?;
            writable(before, &one.was.file).map_err(|_| Refused::Locked)?;
            let whole = agents::meant_for(&one.body, computer.as_ref()).ok_or(Refused::Unfit)?;
            let was = one.body.clone();
            docs.push(Rewritten::settled(self.session, &one.was.file, was, whole));
        }
        let drafts = docs
            .iter()
            .fold(drafts, |all, one| all.rewritten(&one.file, &one.whole));
        let expected = self.expected(&drafts);
        let named: Vec<&str> = all.iter().map(|one| one.was.file.as_str()).collect();
        let mut untouched = self.untouched(&expected, &named);
        // A place with other words is told even when nobody here keeps the files.
        untouched.retain(|one| self.rounds || one.why == Left::Asks);
        let expected = self.promised(expected);
        let leaves: BTreeSet<String> = all
            .iter()
            .filter(|one| !one.stays)
            .map(|one| one.was.file.clone())
            .collect();
        let mut loose = agents_drop::unkept(self.session, self.homes, &self.ledger, &leaves);
        let loose_before = agents_drop::unplaced(self.homes, &self.ledger, &self.gate, &leaves);
        loose.retain(|at| !loose_before.contains(at));
        loose.retain(|at| {
            let mut all = expected.touched.iter();
            !all.any(|one| agents::same_file(&one.at, at))
        });
        // Its other languages go along, so they are named too.
        let mut titles: Vec<String> = all
            .iter()
            .map(|one| one.was.title.clone().unwrap_or_default())
            .collect();
        let title = (titles.len() == 1).then(|| titles.remove(0));
        let folder = route.into.flatten().and_then(|at| before.folders.get(&at));
        let to = folder.map(|one| one.name.clone());
        let mut change = self.over_files(wish, title, to, expected)?;
        change.titles = titles;
        for one in &all {
            let print = docs::print_of_text(&one.body);
            change.prints.insert(one.was.file.clone(), print);
        }
        change.untouched = untouched;
        change.loose = loose
            .iter()
            .map(|at| places::shown_home(self.homes, at))
            .collect();
        change.docs = docs;
        change.beyond = Some(Beyond::Goes {
            does: who_reads(&all, &drafts),
            ops: route.ops,
        });
        Ok(Some(change))
    }

    fn going(&self, route: &Route, drafts: &Drafts<'_>) -> Result<Vec<Going<'_>>, Fault> {
        let before = &self.session.state;
        let root = self.session.paths.docs();
        let theirs = agents::owning(&root, before);
        // The person's yes places them, so none that a plugin moves by itself goes along.
        let mut named = route.all.iter().filter_map(|id| before.docs.get(id));
        if !named.all(&theirs) {
            return Err(Refused::Unfit.into());
        }
        let mut all = Vec::new();
        for id in &route.all {
            let was = before.docs.get(id).ok_or(Refused::Missing)?;
            let then = drafts.state().docs.get(id).ok_or(Refused::Missing)?;
            let body = docs::read(&root, &was.file).map_err(|_| Refused::Failed)?;
            let card = Card::of(&body).ok_or(Refused::Unfit)?;
            let away = before.held_away(was);
            // Out of the archive an assistant reads it again, so the person has to have approved those very words.
            match away {
                true if agents_homes::approved(was, &body) => {}
                true => return Err(Refused::Unfit.into()),
                false => self.stands(&was.file)?,
            }
            let stays = !drafts.state().held_away(then) && agents::holds(drafts.state(), then);
            let computer = agents::computer_of(drafts.state(), then.folder);
            let me = self.session.store.device();
            let other = |one: &Option<_>| one.as_ref().is_some_and(|one| one != me);
            if other(&card.computer) || other(&computer) {
                return Err(Refused::Unfit.into());
            }
            let changes = away || !stays || computer != card.computer;
            let apart = away && computer != card.computer;
            // What runs, and what an assistant remembers, is of the computer where it is.
            if apart || changes && !matches!(card.kind, Kind::Rule | Kind::Skill) {
                return Err(Refused::Unfit.into());
            }
            all.push(Going {
                was,
                body,
                card,
                stays,
            });
        }
        Ok(all)
    }

    /// Every file of a skill goes to where the others go, or none.
    fn go_whole(
        &self,
        route: &Route,
        drafts: &Drafts<'_>,
        all: &[Going<'_>],
    ) -> Result<(), Refused> {
        let skills = || all.iter().filter(|one| one.card.kind == Kind::Skill);
        if skills().next().is_none() {
            return Ok(());
        }
        let place = |kept: &Kept| {
            let then = drafts.state().docs.get(&kept.id)?;
            let state = drafts.state();
            let read = !state.held_away(then) && agents::holds(state, then);
            Some((read, agents::computer_of(state, then.folder)))
        };
        let files = bodies(self.session);
        let state = &self.session.state;
        let left = state
            .docs
            .values()
            .filter(|kept| !route.all.contains(&kept.id));
        for kept in left {
            let body = files.iter().find(|(file, _)| *file == kept.file);
            let Some(card) = body.and_then(|(_, body)| Card::of(body)) else {
                continue;
            };
            let mut mine = skills().filter(|one| same_skill(&one.card, &card));
            if mine.any(|one| place(one.was) != place(kept)) {
                return Err(Refused::Unfit);
            }
        }
        Ok(())
    }
}

fn who_reads(all: &[Going<'_>], drafts: &Drafts<'_>) -> &'static str {
    let state = drafts.state();
    let shared = |one: &&Going<'_>| {
        let then = state.docs.get(&one.was.id);
        then.is_some_and(|then| agents::computer_of(state, then.folder).is_none())
    };
    let mut reads = all.iter().filter(|one| one.stays).peekable();
    match reads.peek().is_some() {
        false => NOWHERE,
        true if reads.any(|one| shared(&one)) => EVERYWHERE,
        true => HERE,
    }
}

/// They go once their words say where, and those words come back when they cannot go. It is the person who puts them
/// there: placed by a plugin, no assistant would read them.
pub(super) fn gone(session: &mut Session, ops: &[Op], done: &[Rewritten]) -> Result<(), Refused> {
    session.commit_all(ops.to_vec()).map_err(|_| {
        let _ = many::back(session, done);
        Refused::Failed
    })
}
