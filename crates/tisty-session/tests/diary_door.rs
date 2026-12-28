//! Who reads the diary, told by what each computer did and never by the order it is heard in, nor by a cache read
//! back once the app was closed.

use jiff::{SignedDuration, Timestamp};
use tisty_core::diary;
use tisty_core::event::{DocAdd, Event, Said};
use tisty_core::model::DocId;
use tisty_core::{DeviceId, Op, Paths, State, Store};
use tisty_session::ledger::{Desk, Ledger};

const HISTORIES: u64 = 100;

struct Dice(u64);

impl Dice {
    fn of(&mut self, faces: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % faces
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        match all.is_empty() {
            true => None,
            false => Some(all[self.of(all.len() as u64) as usize]),
        }
    }
}

struct Computer {
    name: DeviceId,
    /// On 1.60.0 a book is begun with no mark, and this field is dropped from what it brings.
    earlier: bool,
    at: Timestamp,
    knows: State,
    wrote: Vec<Event>,
}

/// Every document written anywhere, so that a computer can throw away or mark one of another.
#[derive(Default)]
struct Shelf {
    all: Vec<DocId>,
    plain: Vec<DocId>,
}

fn added(computer: &Computer, body: &str, born_open: bool) -> (DocId, Op) {
    let id = ulid::Ulid::generate();
    let file = format!("{}-{:04}", computer.name.0, computer.wrote.len());
    let d = DocAdd {
        file,
        order: "a0".into(),
        said: Some(Said::of(body)),
        born_open,
        ..DocAdd::default()
    };
    (id, Op::DocAdd { id, d })
}

fn does(computer: &Computer, shelf: &mut Shelf, dice: &mut Dice) -> Vec<Op> {
    let year = 2025 + dice.of(3) as i16;
    let body = diary::book(year, &diary::SPANISH);
    let any = dice.one_of(&shelf.all);
    match (dice.of(10), any) {
        (0..=2, _) => {
            let born = !computer.earlier && diary::born_open(&computer.knows);
            vec![added(computer, &body, born).1]
        }
        (3, _) => vec![added(computer, &body, false).1],
        (4, _) => {
            let (id, plain) = added(computer, "# Mine\n", false);
            shelf.plain.push(id);
            vec![plain]
        }
        (9, _) => {
            let d = Said::of("---\ndiary: on\n---\n\n# Mine\n");
            let one = dice.one_of(&shelf.plain);
            one.map(|id| Op::DocSaid { id, d }).into_iter().collect()
        }
        (5, _) => vec![Op::DiaryAgents {
            open: dice.of(3) == 0,
        }],
        (6, Some(id)) => vec![Op::DocTrash { id, with: None }],
        (7, Some(id)) => vec![Op::DocArchive { id }],
        (8, Some(id)) => vec![Op::DocDelete { id }],
        _ => Vec::new(),
    }
}

fn lives(computer: &mut Computer, shelf: &mut Shelf, dice: &mut Dice) {
    for _ in 0..dice.of(6) {
        computer.at += SignedDuration::from_secs(1 + dice.of(600) as i64);
        let ops = does(computer, shelf, dice);
        let batch = (ops.len() > 1).then(ulid::Ulid::generate);
        for (seq, op) in ops.into_iter().enumerate() {
            if let Op::DocAdd { id, .. } = &op {
                shelf.all.push(*id);
            }
            let event = Event {
                batch,
                seq: seq as u64,
                ..Event::new(computer.name.clone(), computer.at, op)
            };
            computer.knows.apply(&event);
            computer.wrote.push(event);
        }
    }
}

fn begins(event: &Event) -> Option<bool> {
    match &event.op {
        Op::DocAdd { d, .. } if d.said.as_ref().is_some_and(|one| one.diary) => Some(d.born_open),
        Op::DocSaid { d, .. } if d.diary => Some(false),
        _ => None,
    }
}

/// The rule, told apart from the code that keeps it.
fn ought_to_be_open(all: &[Event]) -> bool {
    let chosen = all
        .iter()
        .filter_map(|event| match event.op {
            Op::DiaryAgents { open } => Some(((event.timestamp, event.seq, &event.device), open)),
            _ => None,
        })
        .max_by_key(|one| one.0);
    let books: Vec<bool> = all.iter().filter_map(begins).collect();
    match chosen {
        Some((_, open)) => open,
        None => !books.is_empty() && books.iter().all(|born| *born),
    }
}

fn whole(paths: &Paths) -> bool {
    State::replay(&tisty_core::store::read_all(paths.store()).unwrap()).diary_open
}

#[test]
fn the_door_is_the_same_in_whatever_order_it_is_heard_and_after_closing_the_app() {
    let mut dice = Dice(0x5eed);
    let mut open = 0;
    for history in 0..HISTORIES {
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        let start = Timestamp::now() - SignedDuration::from_hours(1);
        let mut computers: Vec<Computer> = ["dev_a", "dev_b", "dev_c"]
            .into_iter()
            .enumerate()
            .map(|(nth, name)| Computer {
                name: DeviceId(name.into()),
                earlier: nth < 2 && dice.of(3) == 0,
                at: start + SignedDuration::from_mins(dice.of(40) as i64),
                knows: State::default(),
                wrote: Vec::new(),
            })
            .collect();
        let mut shelf = Shelf::default();
        for computer in &mut computers {
            lives(computer, &mut shelf, &mut dice);
        }

        let mut app = Ledger::open(paths.clone()).unwrap();
        let mut heard: Vec<Event> = Vec::new();
        let mut coming: Vec<_> = computers
            .iter()
            .map(|one| {
                one.wrote
                    .iter()
                    .cloned()
                    .collect::<std::collections::VecDeque<_>>()
            })
            .collect();
        while coming.iter().any(|one| !one.is_empty()) {
            let from = dice.of(3) as usize;
            let Some(event) = coming[from].pop_front() else {
                continue;
            };
            Store::open(paths.store(), event.device.clone())
                .unwrap()
                .append_event(&event)
                .unwrap();
            heard.push(event);
            if dice.of(4) == 0 {
                // The window saves something of its own between two changes.
                let (_, mine) = added(&computers[2], "# Not a diary\n", false);
                app.commit(mine).unwrap();
            }
            match dice.of(2) {
                0 => drop(app.reload().unwrap()),
                _ => app = Ledger::open(paths.clone()).unwrap(),
            }
            app.reload().unwrap();
            let ought = ought_to_be_open(&heard);
            assert_eq!(app.state().diary_open, ought, "{history}: {heard:#?}");
            assert_eq!(whole(&paths), ought, "{history}: {heard:#?}");
            app = Ledger::open(paths.clone()).unwrap();
            assert_eq!(
                app.state().diary_open,
                ought,
                "{history}, closed and opened: {heard:#?}"
            );
        }

        let ended = app.state().diary_open;
        open += u64::from(ended);
        let chosen = heard
            .iter()
            .any(|one| matches!(one.op, Op::DiaryAgents { .. }));
        let begun = |one: &&Computer| one.wrote.iter().any(|event| begins(event).is_some());
        if !chosen {
            let mut had = computers.iter().filter(begun).peekable();
            let each_open = had.peek().is_some() && had.all(|one| one.knows.diary_open);
            assert_eq!(ended, each_open, "{history}: {heard:#?}");
        }
    }
    assert!(
        open > HISTORIES / 20 && open < HISTORIES,
        "{open} of {HISTORIES}"
    );
}
