use std::collections::BTreeSet;

use proptest::prelude::*;
use tisty_share_proto::cloud::CloudKey;
use tisty_share_proto::seed::Seed;
use tisty_sync::{Sealing, Turn};

use super::sealing::Cutting;
use super::*;
use crate::{Stepped, Turning};

const CLOUD: &str = "store_one";
const SETTLING: usize = 40;

#[derive(Debug, Clone)]
enum Step {
    Wrote(usize),
    Round(usize),
    Turned,
    Rekeyed,
    Cut(usize),
    Crashed,
    GaveUp,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        3 => (0usize..2).prop_map(Step::Wrote),
        3 => (0usize..2).prop_map(Step::Round),
        4 => Just(Step::Turned),
        3 => Just(Step::Rekeyed),
        1 => (0usize..8).prop_map(Step::Cut),
        1 => Just(Step::Crashed),
        1 => Just(Step::GaveUp),
    ];
    proptest::collection::vec(step, 1..28)
}

fn key(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), turned)
}

struct World {
    setting: Setting,
    fake: Arc<Fake>,
    // What the machines go through, so a cut never lands on the test's own reads.
    cutting: Arc<Cutting>,
    devices: [String; 2],
    turning: Option<Turning>,
}

impl World {
    fn new() -> Self {
        let (setting, fake) = each_kind(|fake| fake).remove(0);
        let devices = ["dev_a".to_string(), "dev_b".to_string()];
        let (one, two) = (desk(&setting, &devices[0]), desk(&setting, &devices[1]));
        one.vouches_for(&two);
        two.vouches_for(&one);
        Self {
            setting,
            cutting: Cutting::over(&fake),
            fake,
            devices,
            turning: None,
        }
    }

    fn plain(&self) -> Arc<dyn Remote> {
        self.cutting.clone()
    }

    fn said(&self) -> String {
        let mut said = Vec::new();
        match self.fake.fetch(tisty_sync::NAMED, 0, &mut said) {
            Ok(_) => String::from_utf8_lossy(&said).into_owned(),
            Err(_) => String::new(),
        }
    }

    fn word(&self) -> Sealing {
        match self.said() {
            said if said.is_empty() => Sealing::Unsaid,
            said => tisty_sync::sealing_in(&said),
        }
    }

    // The turn of the key the word names, even mid turn.
    fn turn_named(&self) -> u32 {
        tisty_sync::sealed_in(&self.said()).map_or(0, |word| tisty_sync::sealed_turn(&word).1)
    }

    // A machine reads the cloud the way its word says, as the app's `seal_the_cloud` does.
    fn desk(&self, at: usize) -> Desk {
        let base = desk(&self.setting, &self.devices[at]);
        let remote: Arc<dyn Remote> = match self.word() {
            Sealing::Sealed(_) | Sealing::Copying(Turn::Off | Turn::Rekey) => Arc::new(
                crate::Sealed::new(self.plain(), key(self.turn_named()), CLOUD),
            ),
            _ => self.plain(),
        };
        Desk {
            here: base.here,
            carrier: Arc::new(Cloud::over(
                remote,
                home_of(&self.setting, &self.devices[at]),
            )),
        }
    }

    fn home(&self) -> PathBuf {
        home_of(&self.setting, &self.devices[0])
    }

    // The journal names its key only by what it opens, so every turn a run can reach is tried.
    fn resumed(&self) -> Option<Turning> {
        Turning::left(&self.home())?;
        (0..32).find_map(|turned| {
            Turning::resume(self.plain(), &self.home(), key(turned)).or_else(|| {
                let keys = (key(turned), key(turned + 1));
                Turning::resume_rekey(self.plain(), &self.home(), keys)
            })
        })
    }

    fn turned(&mut self) {
        let way = match self.word() {
            Sealing::Sealed(_) => Turn::Off,
            _ => Turn::On,
        };
        let turned = tisty_sync::key_turn_in(&self.said());
        self.stepped(|world| {
            Turning::begin(
                world.plain(),
                &world.home(),
                key(turned),
                CLOUD,
                &world.devices[0],
                way,
            )
        });
    }

    fn rekeyed(&mut self) {
        let from = self.turn_named();
        self.stepped(|world| {
            Turning::rekey(
                world.plain(),
                &world.home(),
                (key(from), key(from + 1)),
                CLOUD,
                &world.devices[0],
            )
        });
    }

    fn stepped(&mut self, begin: impl FnOnce(&Self) -> Result<Turning, Hitch>) {
        let Some(mut turning) = self
            .turning
            .take()
            .or_else(|| self.resumed())
            .or_else(|| begin(self).ok())
        else {
            return;
        };
        match turning.step() {
            Ok(Stepped::Done | Stepped::GaveUp) => {}
            _ => self.turning = Some(turning),
        }
    }

    fn gave_up(&mut self) {
        let turning = self.turning.take().or_else(|| self.resumed());
        if let Some(turning) = turning {
            let _ = turning.abort(|| Ok(()));
        }
    }

    fn settled(&mut self) -> bool {
        for _ in 0..SETTLING {
            if self.turning.is_none() && Turning::left(&self.home()).is_none() {
                return true;
            }
            self.turned();
        }
        false
    }

    fn files(&self) -> Vec<String> {
        self.fake
            .list("")
            .unwrap()
            .into_iter()
            .map(|one| one.name)
            .collect()
    }

    fn in_the_clear(&self) -> BTreeSet<String> {
        self.files()
            .into_iter()
            .filter(|name| !sealed_away(name) && !crate::sealed::stays_plain(name, false))
            .collect()
    }

    // Whether the word says the place is sealed, or is going from one key to the next.
    fn kept_sealed(&self) -> bool {
        let said = self.said();
        matches!(self.word(), Sealing::Sealed(_)) || tisty_sync::turn_in(&said) == Some(Turn::Rekey)
    }

    fn looked_at(&self, clear: &BTreeSet<String>, at: usize) -> Result<(), TestCaseError> {
        for name in self.files().iter().filter(|name| sealed_away(name)) {
            if name.ends_with("/sealed.mark") {
                continue;
            }
            let mut said = Vec::new();
            self.fake.fetch(name, 0, &mut said).unwrap();
            prop_assert!(
                tisty_share_proto::cloud::is_sealed(&said),
                "step {at}: {name} is not sealed"
            );
        }
        if self.kept_sealed() {
            let came: Vec<String> = self.in_the_clear().difference(clear).cloned().collect();
            prop_assert!(came.is_empty(), "step {at}: came in the clear: {came:?}");
        }
        if tisty_sync::key_turn_in(&self.said()) > 0 {
            prop_assert!(
                self.fake.copies_of("sealed/sealed.mark") == 1,
                "step {at}: the mark of the first key is gone"
            );
        }
        Ok(())
    }
}

fn sealed_away(name: &str) -> bool {
    name.split_once('/')
        .is_some_and(|(top, _)| crate::sealed::is_folder(top))
}

fn holds(steps: &[Step]) -> Result<(), TestCaseError> {
    let mut world = World::new();
    let mut written = BTreeSet::from(["lo que abrio el almacen".to_string()]);
    let first = world.desk(0);
    first.wrote("lo que abrio el almacen");
    prop_assert!(first.carry(Way::Both, Holds::Everywhere).is_ok());
    prop_assert!(world.desk(1).carry(Way::Both, Holds::Everywhere).is_ok());
    for (at, step) in steps.iter().enumerate() {
        let clear = world.in_the_clear();
        match step {
            Step::Wrote(on) => {
                let title = format!("lo escrito en el paso {at}");
                world.desk(*on).wrote(&title);
                written.insert(title);
            }
            Step::Round(on) => {
                let _ = world.desk(*on).carry(Way::Both, Holds::Everywhere);
            }
            Step::Turned => world.turned(),
            Step::Rekeyed => world.rekeyed(),
            Step::Cut(after) => world.cutting.cut_after(*after),
            Step::Crashed => world.turning = None,
            Step::GaveUp => world.gave_up(),
        }
        world.looked_at(&clear, at)?;
    }
    prop_assert!(world.settled(), "a turning never ended: {:?}", world.word());
    prop_assert!(
        matches!(
            world.word(),
            Sealing::Plain | Sealing::Unsaid | Sealing::Sealed(_)
        ),
        "the place was left mid turn: {:?}",
        world.word()
    );
    for _ in 0..4 {
        for at in 0..2 {
            let done = world.desk(at).carry(Way::Both, Holds::Everywhere);
            prop_assert!(done.is_ok(), "a round failed once settled: {done:?}");
        }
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
    Ok(())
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
    fn writing_rounds_turns_rekeys_cuts_crashes_and_giving_up_never_lose_or_invent_a_task(steps in steps()) {
        holds(&steps)?;
    }
}
