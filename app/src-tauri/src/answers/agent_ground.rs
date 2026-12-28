use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use tisty_core::State;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents::{Card, Gate, Ledger, Target, builtin};

use super::agents_sync::{bodies, read_in, tree_of};
use crate::session::{Aside, Reads};
use crate::wiring::agents::{Claimed, Homes, Placed, Sides, Stance, Stands};
use crate::{Session, held};

const SHARED_FOR: Duration = Duration::from_secs(1);
// The disk under the assistants moves with nothing told here, so a card asked on its own is weighed afresh.
const IN_A_ROW: Duration = Duration::from_millis(250);

/// What the card of any document of Agents stands on: every one of them is read, and who writes each place is weighed.
pub(crate) struct Ground {
    words: BTreeMap<String, String>,
    pub(crate) gate: Gate,
    placed: Vec<Placed>,
    written: Option<(Stands, Claimed)>,
}

impl Ground {
    pub(crate) fn of(session: &impl Reads, homes: Option<&Homes>, ledger: &Ledger) -> Self {
        Self::over(
            bodies(session).into_iter().collect(),
            session,
            homes,
            ledger,
        )
    }

    /// The same, or nothing weighed for a document that carries no card, as any one outside Agents.
    pub(crate) fn under(
        file: &str,
        session: &impl Reads,
        homes: Option<&Homes>,
        ledger: &Ledger,
    ) -> Option<Self> {
        let words: BTreeMap<String, String> = bodies(session).into_iter().collect();
        Card::of(words.get(file)?)?;
        Some(Self::over(words, session, homes, ledger))
    }

    fn over(
        words: BTreeMap<String, String>,
        session: &impl Reads,
        homes: Option<&Homes>,
        ledger: &Ledger,
    ) -> Self {
        let here = (session.state(), session.paths(), session.device());
        let gate = super::agents_gate::gated_saying(here, ledger, &words);
        Self {
            placed: homes.map_or_else(Vec::new, |homes| {
                crate::wiring::agents::targets(homes, &gate, ledger)
            }),
            written: homes.map(|homes| {
                (
                    crate::wiring::agents::stands(homes, &gate, ledger),
                    crate::wiring::agents::claimed(homes, &gate),
                )
            }),
            words,
            gate,
        }
    }

    pub(crate) fn words(&self, file: &str) -> Option<&str> {
        self.words.get(file).map(String::as_str)
    }

    pub(crate) fn stands(&self) -> Option<&Stands> {
        self.written.as_ref().map(|(stands, _)| stands)
    }

    pub(crate) fn sides(&self, file: &str) -> Sides {
        self.written
            .as_ref()
            .map(|(_, claimed)| claimed.sides(&self.gate, file))
            .unwrap_or_default()
    }

    pub(crate) fn stance(&self, homes: &Homes, file: &str) -> Stance {
        self.stands().map_or(Stance::Goes, |stands| {
            stands.stance(homes, &self.gate, file)
        })
    }

    /// The files a document is written into, or its twin when that one writes them, each with where it stands among its pieces.
    pub(crate) fn places(&self, file: &str) -> Vec<(Target, usize)> {
        let twins = crate::wiring::shared_skills::twins_of(&self.gate, file);
        std::iter::once(file)
            .chain(twins.iter().map(String::as_str))
            .map(|one| super::agent_docs::placed_for(one, &self.placed))
            .find(|found| !found.is_empty())
            .unwrap_or_default()
    }

    // Another hand writes a document with nothing told to Tisty, so its words are looked at again, with those of the ones that share a place with it.
    fn says_now(&self, session: &impl Reads, file: &str) -> bool {
        let Some(tree) = tree_of(session.state()) else {
            return self.words.is_empty();
        };
        let mut sides = self.sides(file);
        let mut beside = sides.rival_files();
        beside.append(&mut sides.mine);
        beside.insert(file.to_owned());
        for one in &self.placed {
            if one.files.iter().any(|it| it == file) {
                beside.extend(one.files.iter().filter(|it| !builtin(it)).cloned());
            }
        }
        beside.iter().all(|one| {
            let mut kept = session.state().docs.values().filter(|it| it.file == *one);
            let now = kept
                .any(|it| read_in(session.state(), &tree, it))
                .then(|| docs::read(&session.paths().docs(), one).ok())
                .flatten();
            now.as_deref() == self.words(one)
        })
    }
}

/// The ground many cards were asked on, one after another, and what it was weighed over.
pub struct Shared {
    state: Weak<State>,
    ledger: Ledger,
    homes: Homes,
    since: Instant,
    asked: Instant,
    ground: Arc<Ground>,
}

impl Shared {
    fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= SHARED_FOR
    }

    fn holds(&self, state: &Arc<State>, ledger: &Ledger, homes: &Homes, now: Instant) -> bool {
        !self.is_over(now)
            && now.saturating_duration_since(self.asked) < IN_A_ROW
            && std::ptr::eq(self.state.as_ptr(), Arc::as_ptr(state))
            && self.ledger == *ledger
            && self.homes == *homes
    }
}

pub(crate) type Kept = Arc<Mutex<Option<Shared>>>;

fn kept_in(place: &Mutex<Option<Shared>>) -> MutexGuard<'_, Option<Shared>> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

fn let_go(place: &Mutex<Option<Shared>>, now: Instant) {
    let mut kept = kept_in(place);
    if kept.as_ref().is_some_and(|one| one.is_over(now)) {
        *kept = None;
    }
}

// It holds the words of every document of Agents, so it goes once nobody may be answered from it.
fn let_go_in_time(place: &Kept) {
    let place = Arc::downgrade(place);
    let _ = std::thread::Builder::new().spawn(move || {
        std::thread::sleep(SHARED_FOR);
        if let Some(place) = place.upgrade() {
            let_go(&place, Instant::now());
        }
    });
}

/// The ground for this document, kept for a moment: a page asks for hundreds of cards in a row, and each one weighed them all.
pub(crate) fn shared(
    session: &Mutex<Session>,
    seen: &Aside,
    homes: &Homes,
    ledger: &Ledger,
    file: &str,
) -> Arc<Ground> {
    let place = held(session).ground.clone();
    let kept = kept_in(&place)
        .as_ref()
        .filter(|one| one.holds(seen.photo(), ledger, homes, Instant::now()))
        .map(|one| one.ground.clone());
    if let Some(ground) = kept.filter(|ground| ground.says_now(seen, file)) {
        if let Some(one) = kept_in(&place).as_mut() {
            one.asked = Instant::now();
        }
        return ground;
    }
    let ground = Arc::new(Ground::of(seen, Some(homes), ledger));
    let now = Instant::now();
    *kept_in(&place) = Some(Shared {
        state: Arc::downgrade(seen.photo()),
        ledger: ledger.clone(),
        homes: homes.clone(),
        since: now,
        asked: now,
        ground: ground.clone(),
    });
    let_go_in_time(&place);
    ground
}

#[cfg(test)]
#[path = "agent_ground_test.rs"]
mod tests;
