use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

use proptest::prelude::*;
use tisty_share_proto::cloud::{CloudKey, mark_turned};
use tisty_share_proto::seed::Seed;
use tisty_sync::{Sealing, Turn};

use super::cutting::{Cutting, Did};
use super::*;
use crate::{Stepped, Turning};

const CLOUD: &str = "store_one";
const SETTLING: usize = 60;
const MOST_CALLS: usize = 5_000;
const A_LIE: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    OneStep,
    Copying,
    Closed,
    Switched,
    Done,
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Wrote(usize),
    Round(usize),
    /// Turned on, or off when the place is sealed.
    Turned(usize, Until),
    Rekeyed(usize, Until),
    Cut(usize),
    Crashed(usize),
    GaveUp(usize),
    Orphaned(usize),
    Finished(usize, Asked),
    WipedBehind(usize),
    Emptied(usize),
    /// An upload that left before the place closed lands in the old copy after the switch.
    Late,
    /// The provider says a turn no person makes.
    Lied(usize),
    /// So many of the next reads get the word as it was before its last change.
    Stale(usize),
    /// One machine hands the key it holds to another that asks for it.
    Handed(usize),
}

type Asked = bool;

// How many listings a write stays out of, and what happens meanwhile.
fn lives() -> impl Strategy<Value = (u64, Vec<Step>)> {
    (prop_oneof![2 => Just(0), 1 => 1u64..4], steps())
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let who = || 0usize..2;
    let until = || {
        prop_oneof![
            3 => Just(Until::OneStep),
            1 => Just(Until::Copying),
            1 => Just(Until::Closed),
            2 => Just(Until::Switched),
            3 => Just(Until::Done),
        ]
    };
    let step = prop_oneof![
        3 => who().prop_map(Step::Wrote),
        3 => who().prop_map(Step::Round),
        5 => (who(), until()).prop_map(|(at, until)| Step::Turned(at, until)),
        5 => (who(), until()).prop_map(|(at, until)| Step::Rekeyed(at, until)),
        3 => (0usize..24).prop_map(Step::Cut),
        1 => who().prop_map(Step::Crashed),
        2 => who().prop_map(Step::GaveUp),
        1 => who().prop_map(Step::Orphaned),
        2 => (who(), any::<bool>()).prop_map(|(at, asked)| Step::Finished(at, asked)),
        1 => who().prop_map(Step::WipedBehind),
        2 => who().prop_map(Step::Emptied),
        1 => Just(Step::Late),
        1 => who().prop_map(Step::Lied),
        2 => (1usize..5).prop_map(Step::Stale),
        3 => who().prop_map(Step::Handed),
    ];
    proptest::collection::vec(step, 1..28)
}

fn key(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), turned)
}

/// A side of the cloud: the folder of one key, or none for what is in the clear.
type Side = Option<u32>;

fn said_by(fake: &Fake) -> String {
    let mut said = Vec::new();
    match fake.fetch(tisty_sync::NAMED, 0, &mut said) {
        Ok(_) => String::from_utf8_lossy(&said).into_owned(),
        Err(_) => String::new(),
    }
}

fn named_in(said: &str) -> u32 {
    tisty_sync::sealed_in(said).map_or(0, |said| said.turned)
}

// The copy that counts: the one the word tells every machine to read.
fn in_force(said: &str) -> Side {
    match tisty_sync::sealing_in(said) {
        Sealing::Plain | Sealing::Unsaid | Sealing::Copying(Turn::On) => None,
        _ => tisty_sync::sealed_in(said).map(|said| said.turned),
    }
}

fn split(name: &str) -> (Side, &str) {
    match name.split_once('/') {
        Some((top, inside)) if crate::sealed::is_folder(top) => {
            (Some(tisty_sync::SealedAs::read(top).turned), inside)
        }
        _ => (None, name),
    }
}

fn placed(side: Side, name: &str) -> String {
    match side {
        Some(turned) => format!("{}/{name}", crate::sealed::folder(turned)),
        None => name.to_string(),
    }
}

fn holds_data(name: &str) -> bool {
    let (_, inside) = split(name);
    (super::super::mirror::mirrored(inside) || super::super::index::on_shelf(inside))
        && !crate::sealed::stays_plain(inside, false)
}

fn read(side: Side, name: &str, body: &[u8]) -> Vec<u8> {
    let Some(turned) = side else {
        return body.to_vec();
    };
    let mut clear = Vec::new();
    let opened =
        tisty_share_proto::cloud::open(&key(turned), CLOUD, name, &mut &body[..], &mut clear);
    assert!(opened.is_ok(), "{name} of turn {turned} does not open");
    clear
}

fn raw(fake: &Fake, name: &str) -> Option<Vec<u8>> {
    let mut said = Vec::new();
    fake.fetch(name, 0, &mut said).ok().map(|_| said)
}

// Listed until the last write shows, however late the provider tells of it.
fn caught_up(fake: &Fake) {
    for _ in 0..4 {
        fake.list("").unwrap();
    }
}

fn held_by(fake: &Fake, side: Side) -> BTreeMap<String, Vec<u8>> {
    caught_up(fake);
    let mut held = BTreeMap::new();
    for one in fake.list("").unwrap() {
        let (of, inside) = split(&one.name);
        if of == side
            && holds_data(&one.name)
            && let Some(body) = raw(fake, &one.name)
        {
            held.insert(inside.to_string(), read(side, inside, &body));
        }
    }
    held
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Doing {
    #[default]
    Round,
    Turning,
    /// Takes away what the copy in force also holds with the same size: it was not the one that copied, so it knows no more.
    BySize,
    /// The person said yes, so whatever is left goes.
    Asked,
    Emptying,
}

// What a person was promised, looked at on every write and every deletion rather than once a step is over.
#[derive(Default)]
struct Watch {
    doing: Doing,
    side: Side,
    highest: u32,
    done_with: BTreeSet<u32>,
    // Every content a name had in the copy in force: what a machine may take away elsewhere.
    known: BTreeMap<String, BTreeSet<Vec<u8>>>,
    wrong: Vec<String>,
}

impl Watch {
    fn learn(&mut self, held: BTreeMap<String, Vec<u8>>) {
        for (name, body) in held {
            self.known.entry(name).or_default().insert(body);
        }
    }

    fn saw(&mut self, fake: &Fake, did: Did<'_>) {
        match did {
            Did::Put(name) if name == tisty_sync::NAMED => self.reworded(fake),
            Did::Deleted(name, _) if name == tisty_sync::NAMED => self.side = None,
            Did::Put(name) if crate::marks::is_one(name) => self.marked(fake, name),
            Did::Deleted(name, _) if crate::marks::is_one(name) => {
                let turned = split(name).0.unwrap();
                if turned < self.highest || self.done_with.contains(&turned) {
                    self.wrong.push(format!("the mark {name} was taken down"));
                }
            }
            Did::Put(name) if holds_data(name) => self.wrote(fake, name),
            Did::Deleted(name, held) if holds_data(name) => self.deleted(fake, name, &held),
            _ => {}
        }
        for before in 0..self.highest {
            if fake.copies_of(&crate::marks::at(before)) != 1 {
                self.wrong.push(format!("no mark tells of key {before}"));
            }
        }
    }

    fn reworded(&mut self, fake: &Fake) {
        let said = said_by(fake);
        let turned = tisty_sync::key_turn_in(&said);
        if turned > A_LIE {
            self.wrong
                .push("a turn no person makes was taken up".into());
            return;
        }
        self.highest = self.highest.max(turned);
        let side = in_force(&said);
        if side == self.side {
            return;
        }
        let (was, now) = (held_by(fake, self.side), held_by(fake, side));
        for (name, body) in &was {
            if now.get(name) != Some(body) {
                self.wrong
                    .push(format!("{name} did not come along to {side:?}"));
            }
        }
        // In the clear the word is all that says how far the keys went, so the marks have to say it by themselves.
        if side.is_none() && !(0..self.highest).all(|before| self.done_with.contains(&before)) {
            self.wrong
                .push("in the clear, and an earlier key is not said done with".into());
        }
        self.side = side;
        self.learn(now);
    }

    fn marked(&mut self, fake: &Fake, name: &str) {
        let turned = split(name).0.unwrap();
        if raw(fake, name) == Some(mark_turned()) {
            self.done_with.insert(turned);
        } else if turned < self.highest || self.done_with.contains(&turned) {
            self.wrong
                .push(format!("{name} is again the mark of a key done with"));
        }
    }

    fn wrote(&mut self, fake: &Fake, name: &str) {
        let (side, inside) = split(name);
        if side.is_some_and(|turned| turned < self.highest) {
            self.wrong.push(format!(
                "{name} was written once key {} was in use",
                self.highest
            ));
        }
        let said = said_by(fake);
        let stays_sealed = matches!(tisty_sync::sealing_in(&said), Sealing::Sealed(_))
            || tisty_sync::turn_in(&said) == Some(Turn::Rekey);
        if side.is_none() && stays_sealed {
            self.wrong.push(format!("{name} came in the clear"));
        }
        if side == self.side
            && let Some(body) = raw(fake, name)
        {
            self.learn([(inside.to_string(), read(side, inside, &body))].into());
        }
    }

    fn deleted(&mut self, fake: &Fake, name: &str, held: &[u8]) {
        if matches!(self.doing, Doing::Round | Doing::Asked | Doing::Emptying) {
            return;
        }
        let (side, inside) = split(name);
        if side == self.side {
            self.wrong
                .push(format!("{name} was taken from the copy in force"));
            return;
        }
        let body = read(side, inside, held);
        let known = self
            .known
            .get(inside)
            .is_some_and(|known| known.contains(&body));
        let same_size = raw(fake, &placed(self.side, inside))
            .is_some_and(|there| read(self.side, inside, &there).len() == body.len());
        if !known && !(self.doing == Doing::BySize && same_size) {
            self.wrong
                .push(format!("{name} went and the copy in force never held it"));
        }
    }
}

struct World {
    setting: Setting,
    fake: Arc<Fake>,
    // What the machines go through, so a cut never lands on the test's own reads.
    cutting: Arc<Cutting>,
    watch: Arc<Mutex<Watch>>,
    devices: [String; 2],
    turning: [Option<Turning>; 2],
    emptied: bool,
}

impl World {
    fn new(lag: u64) -> Self {
        let (setting, fake) = each_kind(|fake| fake.lagging(lag)).remove(0);
        let devices = ["dev_a".to_string(), "dev_b".to_string()];
        let (one, two) = (desk(&setting, &devices[0]), desk(&setting, &devices[1]));
        one.vouches_for(&two);
        two.vouches_for(&one);
        let watch = Arc::new(Mutex::new(Watch::default()));
        let watched = watch.clone();
        let looked = move |fake: &Fake, did: Did<'_>| {
            watched
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .saw(fake, did);
        };
        Self {
            setting,
            cutting: Cutting::watched_by(&fake, Box::new(looked)),
            fake,
            watch,
            devices,
            turning: [None, None],
            emptied: false,
        }
    }

    fn watch(&self) -> MutexGuard<'_, Watch> {
        self.watch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn doing(&self, doing: Doing) {
        self.watch().doing = doing;
    }

    fn plain(&self) -> Arc<dyn Remote> {
        self.cutting.clone()
    }

    fn said(&self) -> String {
        said_by(&self.fake)
    }

    fn word(&self) -> Sealing {
        match self.said() {
            said if said.is_empty() => Sealing::Unsaid,
            said => tisty_sync::sealing_in(&said),
        }
    }

    fn home(&self, at: usize) -> PathBuf {
        home_of(&self.setting, &self.devices[at])
    }

    // A machine reads the cloud the way the word it last heard says, as the app does, so it may be behind the place,
    // but never goes back to a key before the last it used.
    fn desk(&self, at: usize) -> Desk {
        let base = desk(&self.setting, &self.devices[at]);
        let heard = crate::mirrored_at(&self.home(at)).join(tisty_sync::NAMED);
        let said = std::fs::read_to_string(heard).unwrap_or_else(|_| self.said());
        let remote: Arc<dyn Remote> = match in_force(&said) {
            Some(turned) => {
                let turned = turned.max(crate::key_turn(&self.home(at), CLOUD));
                Arc::new(crate::Sealed::new(self.plain(), key(turned), CLOUD))
            }
            None => self.plain(),
        };
        Desk {
            here: base.here,
            carrier: Arc::new(Cloud::over(remote, self.home(at))),
        }
    }

    // The journal names its key only by what it opens, so every turn a run can reach is tried.
    fn resumed(&self, at: usize) -> Option<Turning> {
        let home = self.home(at);
        Turning::left(&home)?;
        (0..32).find_map(|turned| {
            Turning::resume(self.plain(), &home, key(turned)).or_else(|| {
                let keys = (key(turned), key(turned + 1));
                Turning::resume_rekey(self.plain(), &home, keys)
            })
        })
    }

    fn turned(&mut self, at: usize, until: Until) {
        let way = match self.word() {
            Sealing::Sealed(_) => Turn::Off,
            _ => Turn::On,
        };
        let turned = match way {
            Turn::On => crate::turn_to_seal(&*self.plain(), &self.home(at), CLOUD).ok(),
            _ => Some(named_in(&self.said())),
        };
        self.stepped(at, until, |world| {
            let key = key(turned.ok_or(Hitch::Busy {
                wait: std::time::Duration::ZERO,
            })?);
            let device = &world.devices[at];
            Turning::begin(world.plain(), &world.home(at), key, CLOUD, device, way)
        });
    }

    fn rekeyed(&mut self, at: usize, until: Until) {
        let from = named_in(&self.said());
        self.stepped(at, until, |world| {
            let keys = (key(from), key(from + 1));
            let device = &world.devices[at];
            Turning::rekey(world.plain(), &world.home(at), keys, CLOUD, device)
        });
    }

    fn stepped(
        &mut self,
        at: usize,
        until: Until,
        begin: impl FnOnce(&Self) -> Result<Turning, Hitch>,
    ) {
        self.doing(Doing::Turning);
        let held = self.turning[at].take().or_else(|| self.resumed(at));
        let Some(mut turning) = held.or_else(|| begin(self).ok()) else {
            return;
        };
        for _ in 0..SETTLING {
            // The place stays closed for minutes, and no provider is behind for that long.
            if Turning::left(&self.home(at)).is_some_and(|left| left.closed) {
                self.time_goes_by();
            }
            let switched = Turning::left(&self.home(at)).is_some_and(|left| left.switched);
            let stepped = turning.step();
            if switched && stepped == Ok(Stepped::GaveUp) && in_force(&self.said()).is_some() {
                self.watch()
                    .wrong
                    .push("a switched rekey forgot the old copy".into());
            }
            let reached = match stepped {
                Ok(Stepped::Done | Stepped::GaveUp) => return,
                Ok(Stepped::Copying { .. }) => until == Until::Copying,
                Ok(Stepped::Closed) => until == Until::Closed,
                Ok(Stepped::Switched) => until == Until::Switched,
                Ok(_) => false,
                Err(_) => true,
            };
            if reached || until == Until::OneStep {
                break;
            }
        }
        self.turning[at] = Some(turning);
    }

    fn gave_up(&mut self, at: usize) {
        self.doing(Doing::Turning);
        let turning = self.turning[at].take().or_else(|| self.resumed(at));
        if let Some(turning) = turning {
            let _ = turning.abort(|| Ok(()));
        }
    }

    fn time_goes_by(&self) {
        self.cutting.word_behind(0);
        caught_up(&self.fake);
    }

    // Both sides judge the key as the app and the phone do, before one hands it and before the other keeps it.
    fn handed(&self, giver: usize) -> Result<(), TestCaseError> {
        let heard = crate::mirrored_at(&self.home(giver)).join(tisty_sync::NAMED);
        let heard = std::fs::read_to_string(heard).unwrap_or_default();
        let Sealing::Sealed(_) = tisty_sync::sealing_in(&heard) else {
            return Ok(());
        };
        let turned = named_in(&heard).max(crate::key_turn(&self.home(giver), CLOUD));
        let opens = |at: usize| {
            crate::knock::opens(&*self.plain(), &self.home(at), &key(turned), CLOUD)
                .is_ok_and(|opens| opens)
        };
        if !opens(giver) {
            return Ok(());
        }
        let highest = self.watch().highest;
        prop_assert!(
            turned >= highest,
            "key {turned} was handed once key {highest} was in use"
        );
        if !opens(1 - giver) {
            return Ok(());
        }
        let said = self.said();
        if let Sealing::Sealed(_) = tisty_sync::sealing_in(&said) {
            let place = tempfile::tempdir().unwrap();
            std::fs::write(place.path().join(tisty_sync::NAMED), &said).unwrap();
            prop_assert!(
                crate::let_in(place.path(), Some(CLOUD)),
                "handed the key, and taken for a stranger"
            );
        }
        Ok(())
    }

    fn orphaned(&self, at: usize) {
        self.time_goes_by();
        self.doing(Doing::BySize);
        let home = self.home(at);
        let held = crate::turn_to_seal(&*self.plain(), &home, CLOUD).unwrap_or(0);
        let _ = Turning::orphaned(self.plain(), &home, key(held), CLOUD, 0, |_| Ok(()));
    }

    fn finished(&self, at: usize, asked: Asked) {
        self.doing(if asked { Doing::Asked } else { Doing::BySize });
        let held = key(named_in(&self.said()));
        let _ = crate::finish_rekey(self.plain(), &self.home(at), &held, CLOUD, asked);
    }

    fn wiped_behind(&self, at: usize) {
        self.doing(Doing::BySize);
        let held = key(tisty_sync::key_turn_in(&self.said()));
        let _ = crate::wipe_behind(self.plain(), &self.home(at), held, CLOUD);
    }

    // Everyone left, and one of them empties it; then the same people come back to it.
    fn emptied(&mut self, at: usize) -> Result<(), TestCaseError> {
        self.doing(Doing::Emptying);
        self.time_goes_by();
        self.planted(tisty_core::moved::NAMED, b"{}");
        caught_up(&self.fake);
        let there = self.files();
        let sealed = in_force(&self.said()).is_some();
        if self.desk(at).carrier.wipe().is_err() {
            return Ok(());
        }
        // The copy from before the cloud was first sealed is not emptied with it yet: known, mended apart, and tidied here.
        for name in there.iter().filter(|name| sealed && holds_data(name)) {
            if split(name).0.is_none() {
                let _ = self.fake.delete(name, None);
            }
        }
        let left: Vec<String> = self
            .files()
            .into_iter()
            .filter(|name| name != tisty_core::moved::NAMED && !crate::marks::is_one(name))
            .collect();
        prop_assert!(left.is_empty(), "emptied, and still there: {left:?}");
        let watch = self.watch();
        for before in 0..watch.highest {
            prop_assert!(
                watch.done_with.contains(&before),
                "emptied, and nothing says key {before} is done with"
            );
        }
        drop(watch);
        self.turning[at] = None;
        self.emptied = true;
        self.fake
            .delete(tisty_core::moved::NAMED, None)
            .map_err(|e| TestCaseError::fail(format!("{e:?}")))
    }

    fn late(&self) {
        let said = self.said();
        let Sealing::Sealed(_) = tisty_sync::sealing_in(&said) else {
            return;
        };
        let Some(before) = named_in(&said).checked_sub(1) else {
            return;
        };
        let Some((name, mut body)) = held_by(&self.fake, Some(before)).pop_first() else {
            return;
        };
        let Some(last) = body.last_mut() else {
            return;
        };
        *last ^= 1;
        let mut sealed = Vec::new();
        tisty_share_proto::cloud::seal(&key(before), CLOUD, &name, &mut &body[..], &mut sealed)
            .unwrap();
        self.planted(&placed(Some(before), &name), &sealed);
    }

    fn lied(&self, at: usize) -> Result<(), TestCaseError> {
        let said = self.said();
        if !matches!(tisty_sync::sealing_in(&said), Sealing::Plain) || said.is_empty() {
            return Ok(());
        }
        self.doing(Doing::Turning);
        let lie = format!("{said}\nkey_turn = 4000000000\n");
        let lie = match said.contains("key_turn") {
            true => said.replace("key_turn = ", "key_turn = 400000000"),
            false => lie,
        };
        self.planted(tisty_sync::NAMED, lie.as_bytes());
        let home = self.home(at);
        let far = tisty_sync::key_turn_in(&lie);
        prop_assert!(far > A_LIE, "the lie does not read: {lie}");
        let begun = Turning::left(&home).is_none()
            && Turning::begin(
                self.plain(),
                &home,
                key(far),
                CLOUD,
                &self.devices[at],
                Turn::On,
            )
            .is_ok();
        prop_assert!(!begun, "a turn no person makes was taken up");
        self.planted(tisty_sync::NAMED, said.as_bytes());
        Ok(())
    }

    fn planted(&self, name: &str, body: &[u8]) {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("planted");
        std::fs::write(&at, body).unwrap();
        self.fake.put(name, &at, Expect::Any).unwrap();
    }

    fn files(&self) -> Vec<String> {
        self.fake
            .list("")
            .unwrap()
            .into_iter()
            .map(|one| one.name)
            .collect()
    }

    fn settled(&mut self) -> Result<bool, TestCaseError> {
        for turn in 0..SETTLING {
            let mut waits = false;
            for at in 0..2 {
                if self.turning[at].is_none() && Turning::left(&self.home(at)).is_none() {
                    continue;
                }
                waits = true;
                match turn < SETTLING / 2 {
                    true => self.rekeyed(at, Until::Done),
                    false => self.gave_up(at),
                }
            }
            if waits {
                if self.said().is_empty() {
                    self.round(0);
                    self.round(1);
                }
                continue;
            }
            if self
                .files()
                .iter()
                .any(|name| name == tisty_core::moved::NAMED)
            {
                self.orphaned(0);
                self.emptied(0)?;
                continue;
            }
            match self.word() {
                Sealing::Copying(_) | Sealing::Closed => self.orphaned(0),
                _ => return Ok(true),
            }
        }
        Ok(false)
    }

    fn round(&self, at: usize) {
        self.doing(Doing::Round);
        // Two machines that come back at once to an emptied cloud may each begin a store there: that is not looked at here.
        if self.emptied {
            caught_up(&self.fake);
        }
        let _ = self.desk(at).carry(Way::Both, Holds::Everywhere);
    }

    fn takes(&mut self, step: Step, at: usize) -> Result<Option<String>, TestCaseError> {
        let mut wrote = None;
        match step {
            Step::Wrote(on) => {
                let title = format!("lo escrito en el paso {at}");
                self.desk(on).wrote(&title);
                wrote = Some(title);
            }
            Step::Round(on) => self.round(on),
            Step::Turned(on, until) => self.turned(on, until),
            Step::Rekeyed(on, until) => self.rekeyed(on, until),
            Step::Cut(after) => self.cutting.cut_after(after),
            Step::Crashed(on) => self.turning[on] = None,
            Step::GaveUp(on) => self.gave_up(on),
            Step::Orphaned(on) => self.orphaned(on),
            Step::Finished(on, asked) => self.finished(on, asked),
            Step::WipedBehind(on) => self.wiped_behind(on),
            Step::Emptied(on) => self.emptied(on)?,
            Step::Late => self.late(),
            Step::Lied(on) => self.lied(on)?,
            Step::Stale(reads) => self.cutting.word_behind(reads),
            Step::Handed(giver) => self.handed(giver)?,
        }
        Ok(wrote)
    }

    fn looked_at(&self, said: &str) -> Result<(), TestCaseError> {
        let wrong = std::mem::take(&mut self.watch().wrong);
        prop_assert!(wrong.is_empty(), "{said}: {wrong:?}");
        for name in self.files().iter().filter(|name| split(name).0.is_some()) {
            let body = raw(&self.fake, name).unwrap();
            prop_assert!(
                crate::marks::is_one(name) || tisty_share_proto::cloud::is_sealed(&body),
                "{said}: {name} is not sealed"
            );
        }
        Ok(())
    }
}

fn holds(lag: u64, steps: &[Step]) -> Result<World, TestCaseError> {
    let mut world = World::new(lag);
    world.cutting.at_most(MOST_CALLS * (steps.len() + 1));
    let mut written = BTreeSet::from(["lo que abrio el almacen".to_string()]);
    let first = world.desk(0);
    first.wrote("lo que abrio el almacen");
    prop_assert!(first.carry(Way::Both, Holds::Everywhere).is_ok());
    caught_up(&world.fake);
    prop_assert!(world.desk(1).carry(Way::Both, Holds::Everywhere).is_ok());
    for (at, step) in steps.iter().enumerate() {
        written.extend(world.takes(*step, at)?);
        world.looked_at(&format!("step {at}, {step:?}"))?;
    }
    world.time_goes_by();
    let settled = world.settled()?;
    world.looked_at("settling")?;
    prop_assert!(settled, "a turning never ended: {}", world.said());
    if world.emptied {
        for at in 0..2 {
            let _ = std::fs::remove_dir_all(world.home(at));
        }
    }
    let mut last = Vec::new();
    for _ in 0..6 {
        last.clear();
        for at in 0..2 {
            world.doing(Doing::Round);
            caught_up(&world.fake);
            last.push(world.desk(at).carry(Way::Both, Holds::Everywhere));
        }
    }
    world.looked_at("the last rounds")?;
    for done in last {
        prop_assert!(done.is_ok(), "a round failed once settled: {done:?}");
    }
    let written: Vec<String> = written.into_iter().collect();
    for at in 0..2 {
        prop_assert_eq!(
            &world.desk(at).titles(),
            &written,
            "{} lost or invented a task",
            world.devices[at]
        );
    }
    Ok(world)
}

fn told(steps: &[Step]) -> World {
    match holds(0, steps) {
        Ok(world) => world,
        Err(why) => panic!("{why}\n{steps:?}"),
    }
}

#[test]
fn a_machine_that_switched_hears_the_word_before_and_still_ends() {
    let switched = Step::Rekeyed(0, Until::Switched);
    let done = Step::Rekeyed(0, Until::Done);
    told(&[ON, switched, Step::Stale(1), done]);
}

#[test]
fn a_machine_handed_a_turned_key_is_let_in() {
    let rekey = Step::Rekeyed(0, Until::Done);
    let heard = [Step::Round(1), Step::Round(1), Step::Round(1)];
    told(&[&[ON, rekey], &heard[..], &[Step::Handed(1)]].concat());
}

#[test]
fn no_machine_hands_a_key_done_with() {
    let heard = [ON, Step::Round(1), Step::Round(1)];
    for until in [
        Until::OneStep,
        Until::Copying,
        Until::Closed,
        Until::Switched,
        Until::Done,
    ] {
        let rekey = Step::Rekeyed(0, until);
        let after = [
            rekey,
            Step::Handed(1),
            Step::Round(1),
            Step::Round(1),
            Step::Handed(1),
        ];
        told(&[&heard[..], &after].concat());
    }
}

const ON: Step = Step::Turned(0, Until::Done);

#[test]
fn a_cloud_back_in_the_clear_and_emptied_keeps_the_marks_of_keys_done_with() {
    let rekey = Step::Rekeyed(0, Until::Done);
    let off = Step::Turned(0, Until::Done);
    let world = told(&[ON, rekey, off, Step::WipedBehind(0), Step::Emptied(0), ON]);
    assert!(world.emptied);
}

#[test]
fn a_cloud_turned_off_elsewhere_before_the_old_copy_went_keeps_them_too() {
    let switched = Step::Rekeyed(0, Until::Switched);
    let off = Step::Turned(1, Until::Done);
    let world = told(&[ON, switched, off, Step::WipedBehind(1), Step::Emptied(1)]);
    assert!(world.emptied);
}

#[test]
fn a_cloud_emptied_before_the_old_copy_went_says_its_key_is_done_with() {
    let switched = Step::Rekeyed(0, Until::Switched);
    let world = told(&[
        ON,
        switched,
        Step::Round(1),
        Step::Round(1),
        Step::Emptied(1),
    ]);
    assert!(world.emptied);
}

#[test]
fn a_turn_no_person_makes_is_never_taken_up() {
    told(&[Step::Lied(0), ON]);
}

#[test]
fn giving_up_taken_up_late_never_takes_the_mark_of_a_key_done_with() {
    for cut in 0..12 {
        told(&[
            Step::Turned(0, Until::Copying),
            Step::Cut(cut),
            Step::GaveUp(0),
            Step::Crashed(0),
            Step::Orphaned(1),
            Step::Turned(1, Until::Done),
            Step::Rekeyed(1, Until::Done),
            Step::Turned(1, Until::Done),
            Step::GaveUp(0),
        ]);
    }
}

#[test]
fn a_cloud_emptied_while_its_key_turns_keeps_nothing_of_either_copy() {
    for until in [Until::OneStep, Until::Copying] {
        let heard = [ON, Step::Round(1), Step::Round(1)];
        let emptied = [Step::Rekeyed(0, until), Step::Emptied(1)];
        assert!(told(&[&heard[..], &emptied].concat()).emptied);
    }
}

#[test]
fn a_late_upload_of_the_same_size_is_never_swept_by_the_machine_that_copied() {
    let switched = Step::Rekeyed(0, Until::Switched);
    told(&[ON, switched, Step::Late, Step::Rekeyed(0, Until::Done)]);
}

fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(8)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]

    #[test]
    fn whatever_order_a_cloud_is_turned_emptied_cut_and_given_up_in_it_keeps_its_word((lag, steps) in lives()) {
        holds(lag, &steps)?;
    }
}
