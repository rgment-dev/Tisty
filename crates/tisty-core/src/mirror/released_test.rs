use serde_json::json;

use super::*;
use crate::event::{DocAdd, Event, OwnKept};
use crate::mirror::{Book, Union};

fn whose() -> Whose {
    Whose {
        plugin: "one.example".into(),
        loose: false,
    }
}

fn by() -> DeviceId {
    DeviceId("dev_here".into())
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

/// A document that two unions keep, the first one in two places.
struct World {
    state: State,
    doc: DocId,
    told: i64,
}

impl World {
    fn new() -> Self {
        let mut world = Self {
            state: State::default(),
            doc: DocId::from_parts(1, 1),
            told: 0,
        };
        let d = DocAdd {
            file: "trip".into(),
            order: "a0".into(),
            ..DocAdd::default()
        };
        let id = world.doc;
        world.says(vec![Op::DocAdd { id, d }]);
        world.sets("m", &["out", "more"]);
        world.sets("n", &["out"]);
        world
    }

    fn says(&mut self, ops: Vec<Op>) {
        for op in ops {
            self.told += 1;
            self.state.apply(&Event::new(by(), at(self.told), op));
        }
    }

    fn sets(&mut self, key: &str, places: &[&str]) {
        let to = places.iter();
        let to: Vec<_> = to
            .map(|place| json!({ "place": place, "at": "{title}.md" }))
            .collect();
        let union = json!({
            "of": { "docs": [self.doc] },
            "to": to,
            "ways": { "out": true, "back": true },
        });
        let union: Union = serde_json::from_value(union).unwrap();
        let all = vec![(key.to_owned(), Some(union))];
        let ops = self.state.mirroring(&by(), at(0), &whose(), all);
        self.says(ops.unwrap());
    }

    fn what(&self, key: &str, place: Option<&str>) -> Pause {
        Pause {
            mirror: crate::mirror::named(&whose(), key),
            doc: Some(self.doc.to_string()),
            place: place.map(str::to_owned),
        }
    }

    fn turns(&mut self, what: &Pause, out: bool) {
        let what = std::slice::from_ref(what);
        let ops = self.state.releasing(&by(), at(0), &whose(), (what, out));
        self.says(ops.unwrap());
    }

    fn says_raw(&mut self, key: &str, value: serde_json::Value) {
        let d = OwnKept {
            whose: whose(),
            drawer: RELEASED.into(),
            of: Some(Thing::Doc(self.doc)),
            key: key.to_owned(),
            value: Some(value),
        };
        self.says(vec![Op::OwnKept { d }]);
    }

    fn out(&self) -> Vec<Pause> {
        self.state.released().out.into_iter().collect()
    }
}

#[test]
fn only_what_was_taken_out_of_one_union_stands_still_and_no_name_is_said() {
    let mut world = World::new();
    let (one, all) = (world.what("m", Some("more")), world.what("m", None));
    world.turns(&one, true);
    assert_eq!(world.out(), std::slice::from_ref(&one));
    world.turns(&all, true);
    assert_eq!(world.out().len(), 2);
    let words = world.state.plugin_data.drawer(&whose(), RELEASED).unwrap();
    for slot in words.keys() {
        let digits = |one: char| one.is_ascii_hexdigit() || one == '.';
        assert!(slot.key.chars().all(digits), "{}", slot.key);
    }

    world.turns(&one, false);
    assert_eq!(world.out(), [all]);
    let back = world.state.released().back;
    assert_eq!(back.into_iter().map(|one| one.0).collect::<Vec<_>>(), [one]);
}

#[test]
fn one_that_cannot_be_read_stops_and_one_of_a_later_tisty_stops_every_union() {
    let mut world = World::new();
    let what = world.what("m", Some("out"));
    world.says_raw(&key(&what.mirror, Some("out")), json!({ "later": [1, 2] }));
    assert_eq!(world.out(), [what]);

    world.says_raw("2.something", json!(false));
    let mut book = Book::fresh("here");
    assert!(book.releases(world.state.released()));
    assert!(!book.releases(world.state.released()));
    let doc = world.doc.to_string();
    for (mirror, place) in [("m", "out"), ("m", "more"), ("n", "out")] {
        let mirror = crate::mirror::named(&whose(), mirror);
        assert!(book.paused(&mirror, &doc, place));
    }
    // What the person lets go on here does not take away a word of another kind.
    world.turns(&world.what("n", None), false);
    assert!(world.out().contains(&world.what("n", None)));
}

#[test]
fn it_is_gone_with_its_document_and_with_its_union() {
    let mut world = World::new();
    world.turns(&world.what("m", Some("out")), true);
    world.turns(&world.what("m", None), true);
    world.turns(&world.what("n", None), true);
    let mirror = world.what("m", None).mirror;
    let none = (world.state).releasing_none(&by(), at(0), &whose(), &mirror);
    world.says(none.unwrap());
    assert_eq!(world.out(), [world.what("n", None)]);

    let id = world.doc;
    world.says(vec![Op::DocTrash { id, with: None }]);
    assert_eq!(world.out().len(), 1, "in the trash it may come back");
    let thrown = world.state.trash[&id].at;
    world.says(vec![Op::DocPurge { id, thrown }]);
    assert_eq!(world.state.released(), Released::default());
}
