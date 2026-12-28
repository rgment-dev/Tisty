use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

use proptest::prelude::*;
use tisty_share_proto::cloud::{CloudKey, mark_turned};
use tisty_share_proto::handing::{Ask, OneUse, SigningKey, handed};
use tisty_share_proto::seed::Seed;
use tisty_sync::{Sealing, Turn};

use super::cutting::{Cutting, Did, Goes};
use super::*;
use crate::{Stepped, Turning};

#[path = "../../tisty-sync/src/shape_frozen_test.rs"]
#[allow(dead_code, reason = "only what stops an older build is asked for here")]
mod frozen;

const CLOUD: &str = "store_one";
// The two that turn the cloud, one that only ever gets the key handed, and one still on 1.60.0 with the first key.
const NEWCOMER: usize = 2;
const OLDER: usize = 3;
const MACHINES: usize = 4;
const SETTLING: usize = 60;
const MOST_CALLS: usize = 5_000;
const A_WEEK: u64 = 7 * 24 * 60 * 60;
const A_LIE: u32 = 1_000_000;
const STRAY: &str = "desktop.ini";
const BODY: &str = "# Plan\n\nlo que dice el documento\n";
const PICTURE: &[u8] = &[7; 3_000];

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
    /// Turned on, or off when the place is sealed with its first key; with a later one that is only tried.
    Turned(usize, Until),
    Rekeyed(usize, Until),
    Cut(usize, usize, Goes),
    Crashed(usize),
    GaveUp(usize),
    Orphaned(usize),
    Finished(usize, Asked),
    WipedBehind(usize),
    Emptied(usize),
    /// An upload that left before the place closed lands in the old copy after the switch.
    Late,
    /// Another program leaves a file of its own among the sealed ones.
    Strayed,
    /// The document, or else the attachment, is spoiled in the copy in force.
    Damaged(bool),
    /// The provider says a turn no person makes.
    Lied(usize),
    /// So many of a machine's next reads get the word as it was so many changes ago.
    Stale(usize, usize, usize),
    /// The newcomer asks for the key.
    Asked,
    /// One of the machines with the phrase answers whoever asks.
    Handed(usize),
    /// The newcomer takes the answer, if it stands.
    Took,
    /// The machine still on 1.60.0 goes round.
    Older,
}

type Asked = bool;

// How many listings a write stays out of, and what happens meanwhile.
fn lives() -> impl Strategy<Value = (u64, Vec<Step>)> {
    let sealed = vec![ON, Step::Round(1), Step::Round(1)];
    let turned = [&sealed[..], &[Step::Rekeyed(0, Until::Switched)]].concat();
    let before = prop_oneof![1 => Just(Vec::new()), 2 => Just(sealed), 3 => Just(turned)];
    let lag = prop_oneof![2 => Just(0), 1 => 1u64..4];
    (lag, before, steps()).prop_map(|(lag, before, steps)| (lag, [before, steps].concat()))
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
    let ends = prop_oneof![Just(Goes::Cut), Just(Goes::Unheard)];
    let step = prop_oneof![
        3 => who().prop_map(Step::Wrote),
        3 => who().prop_map(Step::Round),
        5 => (who(), until()).prop_map(|(at, until)| Step::Turned(at, until)),
        5 => (who(), until()).prop_map(|(at, until)| Step::Rekeyed(at, until)),
        3 => (who(), 0usize..24, ends).prop_map(|(at, after, how)| Step::Cut(at, after, how)),
        1 => who().prop_map(Step::Crashed),
        2 => who().prop_map(Step::GaveUp),
        1 => who().prop_map(Step::Orphaned),
        2 => (who(), any::<bool>()).prop_map(|(at, asked)| Step::Finished(at, asked)),
        1 => who().prop_map(Step::WipedBehind),
        2 => who().prop_map(Step::Emptied),
        1 => Just(Step::Late),
        1 => Just(Step::Strayed),
        3 => any::<bool>().prop_map(Step::Damaged),
        1 => who().prop_map(Step::Lied),
        3 => (0..MACHINES, 1usize..5, 1usize..5).prop_map(|(at, ago, reads)| Step::Stale(at, ago, reads)),
        2 => Just(Step::Asked),
        3 => who().prop_map(Step::Handed),
        3 => Just(Step::Took),
        1 => Just(Step::Round(NEWCOMER)),
        2 => Just(Step::Older),
    ];
    let handing = (who(), 0usize..3).prop_map(|(giver, reads)| {
        let shown = Step::Stale(NEWCOMER, 1, reads);
        vec![Step::Asked, Step::Handed(giver), shown, Step::Took]
    });
    let switching = (who(), 0usize..5).prop_map(|(at, reads)| {
        let rekeyed = |until| Step::Rekeyed(at, until);
        vec![
            rekeyed(Until::Switched),
            Step::Stale(at, 1, reads),
            rekeyed(Until::Done),
        ]
    });
    let sealed_again = who().prop_map(|at| {
        vec![
            Step::Round(at),
            Step::Round(at),
            Step::Emptied(at),
            Step::Round(at),
            Step::Turned(at, Until::Done),
        ]
    });
    let some = prop_oneof![
        8 => step.prop_map(|one| vec![one]),
        1 => handing,
        1 => switching,
        1 => sealed_again,
    ];
    proptest::collection::vec(some, 1..24).prop_map(|some| some.concat())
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

fn opens(side: Side, name: &str, body: &[u8]) -> Option<Vec<u8>> {
    let Some(turned) = side else {
        return Some(body.to_vec());
    };
    let mut clear = Vec::new();
    let opened =
        tisty_share_proto::cloud::open(&key(turned), CLOUD, name, &mut &body[..], &mut clear);
    opened.is_ok().then_some(clear)
}

fn read(side: Side, name: &str, body: &[u8]) -> Vec<u8> {
    opens(side, name, body).unwrap_or_else(|| panic!("{name} of {side:?} does not open"))
}

type Damaged = BTreeSet<(String, Vec<u8>)>;

fn is_among(damaged: &Damaged, body: &[u8]) -> bool {
    damaged.iter().any(|(_, one)| one == body)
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

fn held_by(fake: &Fake, side: Side, damaged: &Damaged) -> BTreeMap<String, Vec<u8>> {
    caught_up(fake);
    let mut held = BTreeMap::new();
    for one in fake.list("").unwrap() {
        let (of, inside) = split(&one.name);
        if of == side
            && holds_data(&one.name)
            && let Some(body) = raw(fake, &one.name)
            && !is_among(damaged, &body)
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
    /// Takes away the plain copies of turning on or off, which are told by their size: no key but the first is in this.
    PlainBySize,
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
    // What does not open, by the name it had, and which of it is still to be somewhere up there.
    damaged: Damaged,
    owed: Damaged,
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
        let (was, now) = (
            held_by(fake, self.side, &self.damaged),
            held_by(fake, side, &self.damaged),
        );
        for (name, body) in &was {
            if now.get(name) != Some(body) {
                self.wrong
                    .push(format!("{name} did not come along to {side:?}"));
            }
        }
        // In the clear the word says no key, so the marks have to say by themselves which ones are done with.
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
        if is_among(&self.damaged, held) {
            return;
        }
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
        let same_size = side.is_none()
            && self.doing == Doing::PlainBySize
            && raw(fake, &placed(self.side, inside)).is_some_and(|there| match self.side {
                Some(_) => crate::sealed::plain_len(there.len() as u64) == Some(body.len() as u64),
                None => there.len() == body.len(),
            });
        if !known && !same_size {
            self.wrong
                .push(format!("{name} went and the copy in force never held it"));
        }
    }
}

struct World {
    setting: Setting,
    fake: Arc<Fake>,
    // What each machine goes through, so a cut never lands on the test's own reads.
    cutting: [Arc<Cutting>; MACHINES],
    watch: Arc<Mutex<Watch>>,
    devices: [String; MACHINES],
    turning: [Option<Turning>; 2],
    emptied: bool,
    asking: Option<(Ask, OneUse)>,
    handed: Option<CloudKey>,
}

impl World {
    fn new(lag: u64) -> Self {
        let (setting, fake) = each_kind(|fake| fake.lagging(lag)).remove(0);
        let devices = ["dev_a", "dev_b", "dev_c", "dev_d"].map(str::to_string);
        let desks = devices.each_ref().map(|device| desk(&setting, device));
        for one in &desks {
            for other in desks.iter().filter(|other| other.whose() != one.whose()) {
                one.vouches_for(other);
            }
        }
        let watch = Arc::new(Mutex::new(Watch::default()));
        let watched = watch.clone();
        let looked = move |fake: &Fake, did: Did<'_>| {
            watched
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .saw(fake, did);
        };
        let first = Cutting::watched_by(&fake, Arc::new(looked));
        Self {
            setting,
            cutting: [first.beside(), first.beside(), first.beside(), first],
            fake,
            watch,
            devices,
            turning: [None, None],
            emptied: false,
            asking: None,
            handed: None,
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

    fn plain(&self, at: usize) -> Arc<dyn Remote> {
        self.cutting[at].clone()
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
        let sealed = |held| Arc::new(crate::Sealed::new(self.plain(at), held, CLOUD));
        let remote: Arc<dyn Remote> = match (in_force(&said), at) {
            (Some(_), NEWCOMER) => match &self.handed {
                Some(held) => sealed(held.clone()),
                None => self.plain(at),
            },
            (Some(_), OLDER) => sealed(key(0)),
            (Some(turned), _) => sealed(key(turned.max(crate::key_turn(&self.home(at), CLOUD)))),
            (None, _) => self.plain(at),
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
            Turning::resume(self.plain(at), &home, key(turned)).or_else(|| {
                let keys = (key(turned), key(turned + 1));
                Turning::resume_rekey(self.plain(at), &home, keys)
            })
        })
    }

    fn turned_off_refused(&self, at: usize) -> Result<(), TestCaseError> {
        let home = self.home(at);
        if Turning::left(&home).is_some() {
            return Ok(());
        }
        caught_up(&self.fake);
        let (there, held) = (self.fake.list("").unwrap(), key(named_in(&self.said())));
        let device = &self.devices[at];
        let begun = Turning::begin(self.plain(at), &home, held, CLOUD, device, Turn::Off);
        prop_assert!(begun.is_err(), "a turned cloud was taken to the clear");
        prop_assert_eq!(self.fake.list("").unwrap(), there);
        prop_assert_eq!(Turning::left(&home), None);
        Ok(())
    }

    fn turned(&mut self, at: usize, until: Until) -> Result<(), TestCaseError> {
        if let Sealing::Sealed(said) = self.word()
            && said.turned > 0
        {
            self.turned_off_refused(at)?;
        }
        let way = match self.word() {
            Sealing::Sealed(_) => Turn::Off,
            _ => Turn::On,
        };
        let turned = match way {
            Turn::On => crate::turn_to_seal(&*self.plain(at), &self.home(at), CLOUD).ok(),
            _ => Some(named_in(&self.said())),
        };
        self.stepped(at, until, |world| {
            let key = key(turned.ok_or(Hitch::Busy {
                wait: std::time::Duration::ZERO,
            })?);
            let device = &world.devices[at];
            Turning::begin(world.plain(at), &world.home(at), key, CLOUD, device, way)
        });
        Ok(())
    }

    fn rekeyed(&mut self, at: usize, until: Until) {
        let from = named_in(&self.said());
        self.stepped(at, until, |world| {
            let keys = (key(from), key(from + 1));
            let device = &world.devices[at];
            Turning::rekey(world.plain(at), &world.home(at), keys, CLOUD, device)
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
        let Some(turning) = held.or_else(|| begin(self).ok()) else {
            return;
        };
        let mut turning = turning.knowing(self.desk(at).lasts());
        let mut last = None;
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
            // What was just copied is copied again while the listing does not show it yet, so it ends once it does.
            if last.replace(stepped.clone()) == Some(stepped.clone()) {
                caught_up(&self.fake);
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
        for cutting in &self.cutting {
            cutting.caught_up();
        }
        caught_up(&self.fake);
    }

    fn opens(&self, at: usize, held: &CloudKey) -> Result<bool, Hitch> {
        crate::knock::opens(&*self.plain(at), &self.home(at), held, CLOUD)
    }

    fn asked(&mut self) {
        if let Some(held) = &self.handed
            && self.opens(NEWCOMER, held) != Ok(false)
        {
            return;
        }
        let one_use = OneUse::minted().unwrap();
        let signer = SigningKey::from_bytes(&[3; 32]);
        let ask = Ask::signed(&self.devices[NEWCOMER], "new", &signer, &one_use, CLOUD, 1);
        let home = self.home(NEWCOMER);
        if crate::knock::knocked(&*self.plain(NEWCOMER), &home, &ask).is_ok() {
            self.asking = Some((ask, one_use));
        }
    }

    // It judges its key as the app and the phone do, by the word it last heard and what the provider shows now.
    fn answered(&self, giver: usize) -> Result<(), TestCaseError> {
        let (plain, home) = (self.plain(giver), self.home(giver));
        let newcomer = &self.devices[NEWCOMER];
        let heard = crate::mirrored_at(&home).join(tisty_sync::NAMED);
        let heard = std::fs::read_to_string(heard).unwrap_or_default();
        let Sealing::Sealed(_) = tisty_sync::sealing_in(&heard) else {
            return Ok(());
        };
        let held = key(named_in(&heard).max(crate::key_turn(&home, CLOUD)));
        let Ok(Some(ask)) = crate::knock::ask_of(&*plain, &home, newcomer) else {
            return Ok(());
        };
        if self.opens(giver, &held) != Ok(true) {
            return Ok(());
        }
        self.still_in_use(&held, "handed")?;
        let signer = SigningKey::from_bytes(&[1; 32]);
        let answer = handed(&ask, &held, &self.devices[giver], &signer).unwrap();
        let _ = crate::knock::answer(&*plain, &home, newcomer, &answer);
        Ok(())
    }

    fn still_in_use(&self, held: &CloudKey, said: &str) -> Result<(), TestCaseError> {
        let (turned, highest) = (held.turned(), self.watch().highest);
        prop_assert!(
            turned >= highest,
            "key {turned} was {said} once key {highest} was in use"
        );
        Ok(())
    }

    fn took(&mut self) -> Result<(), TestCaseError> {
        let (plain, home) = (self.plain(NEWCOMER), self.home(NEWCOMER));
        let newcomer = self.devices[NEWCOMER].clone();
        let Some((ask, one_use)) = &self.asking else {
            return Ok(());
        };
        let Ok(Some(answer)) = crate::knock::answered(&*plain, &home, &newcomer) else {
            return Ok(());
        };
        let Some(held) = answer.opened(ask, one_use) else {
            return Ok(());
        };
        match self.opens(NEWCOMER, &held) {
            Ok(true) => {}
            Ok(false) => {
                let turned = held.turned();
                prop_assert!(
                    in_force(&self.said()) != Some(turned),
                    "key {turned} is in use and its answer was thrown away"
                );
                let _ = crate::knock::unanswered(&*plain, &home, &newcomer);
                return Ok(());
            }
            Err(_) => return Ok(()),
        }
        self.still_in_use(&held, "kept")?;
        let said = self.said();
        if let Sealing::Sealed(_) = tisty_sync::sealing_in(&said) {
            let place = tempfile::tempdir().unwrap();
            std::fs::write(place.path().join(tisty_sync::NAMED), &said).unwrap();
            prop_assert!(
                crate::let_in(place.path(), Some(CLOUD)),
                "handed the key, and taken for a stranger"
            );
        }
        self.handed = Some(held);
        self.asking = None;
        let _ = crate::knock::withdrawn(&*plain, &home, &newcomer);
        Ok(())
    }

    // By the very code 1.60.0 stops with, on the word it is shown; past it, it goes round as that release does.
    fn older(&self) -> Result<(), TestCaseError> {
        let mut said = Vec::new();
        let shown = self.plain(OLDER).fetch(tisty_sync::NAMED, 0, &mut said);
        let said = String::from_utf8_lossy(&said).into_owned();
        let place = tempfile::tempdir().unwrap();
        std::fs::write(place.path().join(tisty_sync::NAMED), &said).unwrap();
        let needs = said.lines().find_map(|line| {
            let needs = line.strip_prefix("needs = \"")?;
            Some(needs.trim_end_matches('"').to_string())
        });
        let later = needs.is_some_and(|needs| frozen::v1_60::needs_later(&needs));
        let reads = in_force(&said).map(|_| CLOUD);
        let stops = later || frozen::v1_60::sealed_against(place.path(), reads).is_some();
        let turned = tisty_sync::turn_in(&said) == Some(Turn::Rekey)
            || (tisty_sync::key_turn_in(&said) > 0 && tisty_sync::key_turn_in(&said) < A_LIE);
        prop_assert!(stops || !turned, "1.60.0 went on at {said}");
        if shown.is_ok() && !stops {
            self.round(OLDER);
        }
        Ok(())
    }

    // Whatever came before, one that asks again while the machines with the phrase are there ends up with the key in use.
    fn keyed_at_last(&mut self) -> Result<(), TestCaseError> {
        self.time_goes_by();
        let holds = |world: &Self| match (in_force(&world.said()), &world.handed) {
            (Some(turned), held) => held.as_ref().is_some_and(|held| held.turned() == turned),
            (None, _) => true,
        };
        for _ in 0..3 {
            if !holds(self) {
                self.asked();
                self.answered(0)?;
                self.took()?;
            }
        }
        prop_assert!(holds(self), "the newcomer never got the key in use");
        for _ in 0..3 {
            self.round(NEWCOMER);
            self.round(0);
        }
        self.looked_at("the newcomer's rounds")
    }

    // Whoever turns the place was away all along, so it takes its turn up again from what it wrote down.
    fn a_week_goes_by(&mut self) {
        self.time_goes_by();
        let said = self.said();
        let Some(claim) = tisty_sync::claim_in(&said) else {
            return;
        };
        let (device, nonce) = claim.split_once(':').unwrap();
        let before = nonce.parse::<u128>().unwrap() - 2 * u128::from(A_WEEK) * 1_000_000_000;
        let aged = |text: &str| text.replace(nonce, &before.to_string());
        let mut word = aged(&said);
        if let Some(stirred) = tisty_sync::stirred_in(&said) {
            let claim = format!("{device}:{before}");
            word = tisty_sync::stirred(&word, &claim, stirred - 2 * A_WEEK).unwrap();
        }
        self.planted(tisty_sync::NAMED, word.as_bytes());
        for at in 0..2 {
            let journal = self.home(at).join("sealing.json");
            if let Ok(kept) = std::fs::read_to_string(&journal)
                && kept.contains(nonce)
            {
                std::fs::write(&journal, aged(&kept)).unwrap();
                self.turning[at] = None;
            }
        }
        caught_up(&self.fake);
    }

    fn orphaned(&mut self, at: usize) {
        self.a_week_goes_by();
        self.doing(Doing::PlainBySize);
        let home = self.home(at);
        let held = crate::turn_to_seal(&*self.plain(at), &home, CLOUD).unwrap_or(0);
        let _ = Turning::orphaned(self.plain(at), &home, key(held), CLOUD, A_WEEK, |_| Ok(()));
    }

    fn finished(&self, at: usize, asked: Asked) {
        self.doing(if asked { Doing::Asked } else { Doing::Turning });
        let held = key(named_in(&self.said()));
        let _ = crate::finish_rekey(self.plain(at), &self.home(at), &held, CLOUD, asked);
    }

    fn wiped_behind(&self, at: usize) {
        self.doing(Doing::PlainBySize);
        let held = key(tisty_sync::key_turn_in(&self.said()));
        let _ = crate::wipe_behind(self.plain(at), &self.home(at), held, CLOUD);
    }

    // Everyone left, and one of them empties it; then the same people come back to it.
    fn emptied(&mut self, at: usize) -> Result<(), TestCaseError> {
        self.doing(Doing::Emptying);
        self.watch().owed.clear();
        self.time_goes_by();
        self.planted(tisty_core::moved::NAMED, b"{}");
        caught_up(&self.fake);
        let there = self.files();
        let sealed = in_force(&self.said()).is_some();
        if self.desk(at).carrier.wipe().is_err() {
            // One emptied before is refused to whoever never left it, as nobody does in the app: the word put here goes.
            if self.said().is_empty() && !self.files().iter().any(|name| holds_data(name)) {
                let _ = self.fake.delete(tisty_core::moved::NAMED, None);
            }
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
            .filter(|name| !name.starts_with(crate::knock::KNOCK))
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
        let Some((name, mut body)) =
            held_by(&self.fake, Some(before), &self.watch().damaged).pop_first()
        else {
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

    fn strayed(&self) {
        if let Some(turned) = in_force(&self.said()) {
            self.planted(&placed(Some(turned), STRAY), b"another program's");
        }
    }

    fn damaged(&self, paper: bool) {
        let side = in_force(&self.said());
        let Some(name) = self.files().into_iter().find(|name| {
            let (of, inside) = split(name);
            of == side
                && of.is_some()
                && match paper {
                    true => inside == doc_name(),
                    false => super::super::index::on_shelf(inside),
                }
        }) else {
            return;
        };
        let mut body = raw(&self.fake, &name).unwrap();
        if is_among(&self.watch().damaged, &body) {
            return;
        }
        *body.last_mut().unwrap() ^= 1;
        let inside = split(&name).1.to_string();
        let mut watch = self.watch();
        watch.damaged.insert((inside.clone(), body.clone()));
        // The document goes again from whoever turns the place, and only the attachment waits for another.
        if !paper {
            watch.owed.insert((inside, body.clone()));
        }
        drop(watch);
        self.planted(&name, &body);
    }

    fn lied(&self, at: usize) -> Result<(), TestCaseError> {
        let said = self.said();
        if !matches!(tisty_sync::sealing_in(&said), Sealing::Plain) || said.is_empty() {
            return Ok(());
        }
        self.doing(Doing::Turning);
        let lie = format!("{said}\nsealed = \"{CLOUD}.4000000000\"\nsealing = \"rekey:resting\"\n");
        self.planted(tisty_sync::NAMED, lie.as_bytes());
        let home = self.home(at);
        let far = tisty_sync::key_turn_in(&lie);
        prop_assert!(far > A_LIE, "the lie does not read: {lie}");
        let begun = Turning::left(&home).is_none()
            && Turning::begin(
                self.plain(at),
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
                self.finished(0, true);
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
        // One that never joined would begin a store of its own in an emptied place.
        if at >= NEWCOMER && self.said().is_empty() {
            return;
        }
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
            Step::Turned(on, until) => self.turned(on, until)?,
            Step::Rekeyed(on, until) => self.rekeyed(on, until),
            Step::Cut(on, after, how) => self.cutting[on].ends_after(after, how),
            Step::Crashed(on) => self.turning[on] = None,
            Step::GaveUp(on) => self.gave_up(on),
            Step::Orphaned(on) => self.orphaned(on),
            Step::Finished(on, asked) => self.finished(on, asked),
            Step::WipedBehind(on) => self.wiped_behind(on),
            Step::Emptied(on) => self.emptied(on)?,
            Step::Late => self.late(),
            Step::Strayed => self.strayed(),
            Step::Damaged(paper) => self.damaged(paper),
            Step::Lied(on) => self.lied(on)?,
            Step::Stale(on, ago, reads) => self.cutting[on].word_from(ago, reads),
            Step::Asked => self.asked(),
            Step::Handed(giver) => self.answered(giver)?,
            Step::Took => self.took()?,
            Step::Older => self.older()?,
        }
        Ok(wrote)
    }

    // Nobody loses the document nor the attachment, and the copy in force has each, whole or still as it was spoiled.
    fn keeps_its_files(&self) -> Result<(), TestCaseError> {
        for at in 0..2 {
            let held = self.desk(at).doc(DOC);
            prop_assert_eq!(held.as_deref(), Some(BODY));
        }
        let side = in_force(&self.said());
        let damaged = self.watch().damaged.clone();
        let there = self.files();
        let picture = there
            .iter()
            .map(|name| split(name))
            .find(|(of, inside)| *of == side && super::super::index::on_shelf(inside))
            .map(|(_, inside)| inside.to_string());
        prop_assert!(
            picture.is_some(),
            "the attachment is in no copy in force: {there:?}"
        );
        let picture = picture.unwrap();
        let held = self.desk(0).held(&picture);
        prop_assert_eq!(held.as_deref(), Some(PICTURE));
        for (name, whole) in [(doc_name(), BODY.as_bytes()), (picture, PICTURE)] {
            let body = raw(&self.fake, &placed(side, &name));
            prop_assert!(body.is_some(), "{name} is not in the copy in force");
            let body = body.unwrap();
            if !is_among(&damaged, &body) {
                let opened = opens(side, &name, &body);
                prop_assert_eq!(opened.as_deref(), Some(whole));
            }
        }
        Ok(())
    }

    fn looked_at(&self, said: &str) -> Result<(), TestCaseError> {
        let wrong = std::mem::take(&mut self.watch().wrong);
        prop_assert!(wrong.is_empty(), "{said}: {wrong:?}");
        let owed = self.watch().owed.clone();
        let there: Vec<_> = self
            .files()
            .iter()
            .filter_map(|name| raw(&self.fake, name))
            .collect();
        for (name, body) in &owed {
            prop_assert!(
                there.contains(body),
                "{said}: the only {name} up there was taken away"
            );
        }
        for name in self.files().iter().filter(|name| split(name).0.is_some()) {
            let body = raw(&self.fake, name).unwrap();
            prop_assert!(
                split(name).1 == STRAY
                    || crate::marks::is_one(name)
                    || tisty_share_proto::cloud::is_sealed(&body),
                "{said}: {name} is not sealed"
            );
        }
        Ok(())
    }
}

fn began(world: &World) -> Desk {
    let first = world.desk(0);
    first.wrote("lo que abrio el almacen");
    first.filed(DOC, "# Otro\n");
    first.edited(DOC, BODY);
    first.filed("dev_a-0002", "# Otro\n");
    let picture = first.kept("foto.bin", PICTURE);
    let told = picture.told(tisty_core::attach::Via::Window);
    first.store().append(told).unwrap();
    first
}

fn holds(lag: u64, steps: &[Step]) -> Result<World, TestCaseError> {
    let mut world = World::new(lag);
    for cutting in &world.cutting {
        cutting.at_most(MOST_CALLS * (steps.len() + 1));
    }
    let mut written = BTreeSet::from(["lo que abrio el almacen".to_string()]);
    let first = began(&world);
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
        for at in 0..MACHINES {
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
    world.keeps_its_files()?;
    world.finished(0, true);
    world.looked_at("ending the rekey")?;
    world.keyed_at_last()?;
    let written: Vec<String> = written.into_iter().collect();
    for at in 0..=NEWCOMER {
        prop_assert_eq!(
            &world.desk(at).titles(),
            &written,
            "{} lost or invented a task",
            world.devices[at]
        );
    }
    Ok(world)
}

const IN_THE_CLEAR: &str = "store/dev_a/active.tisty";

// Only as far as the steps go, with the machines still where they left them.
fn told_of(steps: &[Step]) -> World {
    let mut world = World::new(0);
    let first = began(&world);
    first.carry(Way::Both, Holds::Everywhere).unwrap();
    for (at, step) in steps.iter().enumerate() {
        world.takes(*step, at).unwrap();
        world.looked_at(&format!("step {at}, {step:?}")).unwrap();
    }
    world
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
    told(&[ON, switched, Step::Stale(0, 1, 1), done]);
}

#[test]
fn a_machine_handed_a_turned_key_is_let_in() {
    let rekey = Step::Rekeyed(0, Until::Done);
    let heard = [Step::Round(1), Step::Round(1), Step::Round(1)];
    let let_in = [Step::Asked, Step::Handed(1), Step::Took];
    assert!(
        told(&[&[ON, rekey], &heard[..], &let_in].concat())
            .handed
            .is_some()
    );
}

#[test]
fn a_switch_its_own_machine_never_heard_of_still_ends_the_key_before() {
    let hears = [
        ON,
        Step::Round(1),
        Step::Round(1),
        Step::Rekeyed(0, Until::Closed),
    ];
    let hands = [Step::Asked, Step::Handed(1), Step::Took];
    for after in 0..12 {
        let unheard = Step::Cut(0, after, Goes::Unheard);
        let switches = [unheard, Step::Rekeyed(0, Until::Switched)];
        told(&[&hears[..], &switches, &hands].concat());
    }
}

#[test]
fn a_machine_that_missed_two_keys_goes_on_with_the_third() {
    let rekey = Step::Rekeyed(0, Until::Done);
    let hears = [Step::Wrote(1), Step::Round(1), Step::Older];
    told(&[&[ON, Step::Round(1), Step::Older, rekey, rekey], &hears[..]].concat());
}

#[test]
fn what_an_older_build_is_shown_of_a_turned_cloud_always_stops_it() {
    let heard = [ON, Step::Round(1), Step::Older];
    for until in [
        Until::OneStep,
        Until::Copying,
        Until::Closed,
        Until::Switched,
        Until::Done,
    ] {
        let after = [Step::Rekeyed(0, until), Step::Older, Step::Older];
        told(&[&heard[..], &after].concat());
    }
}

#[test]
fn a_good_answer_is_kept_however_late_the_newcomer_hears_the_word() {
    let rekey = Step::Rekeyed(0, Until::Done);
    let asks = [
        ON,
        rekey,
        Step::Round(1),
        Step::Round(1),
        Step::Asked,
        Step::Handed(1),
    ];
    for ago in 1..5 {
        let hears = [Step::Stale(NEWCOMER, ago, 1), Step::Took, Step::Took];
        assert!(told(&[&asks[..], &hears].concat()).handed.is_some());
    }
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
        let hands = [Step::Asked, Step::Handed(1), Step::Took];
        let hears = [Step::Round(1), Step::Round(1)];
        let after = [&[rekey], &hands[..], &hears, &hands].concat();
        told(&[&heard[..], &after[..]].concat());
    }
}

const ON: Step = Step::Turned(0, Until::Done);

#[test]
fn a_cloud_whose_key_turned_stays_sealed_whoever_tries_to_turn_it_off() {
    let off = Until::Done;
    let hears = [Step::Round(1), Step::Round(1)];
    let world = told(
        &[
            &[ON, Step::Rekeyed(0, Until::Done), Step::Turned(0, off)],
            &hears[..],
            &[Step::Turned(1, off)],
        ]
        .concat(),
    );
    assert_eq!(in_force(&world.said()), Some(1));
}

#[test]
fn an_emptied_cloud_is_sealed_again_with_no_key_done_with() {
    let rekey = Step::Rekeyed(0, Until::Done);
    let hears = [Step::Round(0), Step::Round(0)];
    let back = [Step::Emptied(0), Step::Round(0), Step::Round(1), ON];
    let world = told(&[&[ON, rekey, rekey][..], &hears, &back, &[Step::Older]].concat());
    assert!(world.emptied);
    assert_eq!(in_force(&world.said()), Some(2));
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
            Step::Cut(0, cut, Goes::Cut),
            Step::GaveUp(0),
            Step::Crashed(0),
            Step::Orphaned(1),
            Step::Turned(1, Until::Done),
            Step::Rekeyed(1, Until::Done),
            Step::Emptied(1),
            Step::Round(1),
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

#[test]
fn a_file_of_another_program_never_keeps_a_turned_cloud_from_being_emptied() {
    let switched = Step::Rekeyed(0, Until::Done);
    let hears = [Step::Round(0), Step::Round(0)];
    assert!(
        told(
            &[
                &[ON, Step::Strayed, switched],
                &hears[..],
                &[Step::Emptied(0)]
            ]
            .concat()
        )
        .emptied
    );
}

#[test]
fn a_cloud_another_machine_emptied_already_is_come_back_to_all_the_same() {
    let hears = [1, 1, 0, 0].map(Step::Round);
    let twice = [Step::Emptied(1), Step::Emptied(0)];
    for before in [vec![ON], vec![ON, Step::Rekeyed(0, Until::Done)]] {
        assert!(told(&[&before[..], &hears, &twice].concat()).emptied);
    }
    // Someone may still be asking for its key.
    let asked = [Step::Emptied(1), Step::Asked, Step::Emptied(0), ON];
    assert!(told(&[&[ON], &hears[..], &asked].concat()).emptied);
}

#[test]
fn a_turn_given_up_by_another_copies_nothing_in_the_clear_on_the_word_from_before() {
    for reads in 1..4 {
        let mut world = told_of(&[
            ON,
            Step::Round(1),
            Step::Round(1),
            Step::Turned(1, Until::OneStep),
            Step::Orphaned(0),
        ]);
        assert_eq!(in_force(&world.said()), Some(0));
        assert!(!world.files().contains(&IN_THE_CLEAR.to_string()));

        world.takes(Step::Stale(1, 1, reads), 0).unwrap();
        world.takes(Step::Turned(1, Until::Copying), 0).unwrap();

        assert!(!world.files().contains(&IN_THE_CLEAR.to_string()));
        world.looked_at("on the word from before").unwrap();
    }
    let turned = Step::Turned(1, Until::OneStep);
    let resumed = [Step::Stale(1, 1, 1), Step::Rekeyed(1, Until::Done)];
    let given_up = [
        ON,
        Step::Round(1),
        Step::Round(1),
        turned,
        Step::Orphaned(0),
    ];
    told(&[&given_up[..], &resumed].concat());
}

#[test]
fn a_cloud_sealed_again_with_a_later_key_is_emptied_twice_and_still_ends() {
    let switched = Step::Rekeyed(0, Until::Switched);
    let turned = [ON, Step::Round(1), Step::Round(1), switched, switched];
    let again = [Step::Rekeyed(0, Until::Done), Step::Wrote(0), switched];
    let hears = [1, 0, 0].map(Step::Round);
    let empties = [
        Step::Emptied(0),
        Step::Round(0),
        ON,
        Step::Emptied(1),
        Step::Emptied(0),
    ];
    assert!(told(&[&turned[..], &again, &hears, &empties].concat()).emptied);
}

#[test]
fn a_change_of_key_goes_past_what_does_not_open_and_both_come_back() {
    let world = told(&[
        ON,
        Step::Round(1),
        Step::Damaged(true),
        Step::Damaged(false),
        Step::Rekeyed(0, Until::Switched),
        Step::Finished(1, true),
        Step::Rekeyed(0, Until::Done),
        Step::Rekeyed(1, Until::Done),
    ]);
    let there = held_by(&world.fake, Some(2), &Damaged::new());
    assert_eq!(
        there.get(&doc_name()).map(Vec::as_slice),
        Some(BODY.as_bytes())
    );
    assert!(there.values().any(|body| body == PICTURE));
    assert_eq!(world.watch().damaged.len(), 2);
}

#[test]
fn a_cloud_taken_to_the_clear_goes_past_what_does_not_open_and_both_come_back() {
    let world = told(&[
        ON,
        Step::Round(1),
        Step::WipedBehind(0),
        Step::Damaged(true),
        Step::Damaged(false),
        Step::Turned(0, Until::Done),
        Step::Round(1),
        Step::WipedBehind(0),
    ]);
    let there = held_by(&world.fake, None, &Damaged::new());
    assert_eq!(
        there.get(&doc_name()).map(Vec::as_slice),
        Some(BODY.as_bytes())
    );
    assert!(there.values().any(|body| body == PICTURE));
    assert_eq!(world.watch().damaged.len(), 2);
}

const CASES: u32 = 24;

fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(CASES)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]

    #[test]
    fn whatever_order_a_cloud_is_turned_emptied_cut_and_given_up_in_it_keeps_its_word((lag, steps) in lives()) {
        holds(lag, &steps)?;
    }
}
