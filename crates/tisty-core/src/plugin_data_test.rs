use jiff::ToSpan;
use serde_json::json;

use super::*;
use crate::event::{DeviceKind, DocAdd, FolderAdd, TaskAdd};
use crate::model::{Cadence, DateSpec, Repeat, Unit};

const KANBAN: &str = "kanban";
const MIRROR: &str = "mirror";

fn at(ms: i64) -> Timestamp {
    "2027-01-10T10:00:00Z".parse::<Timestamp>().unwrap() + ms.milliseconds()
}

fn who(name: &str) -> DeviceId {
    DeviceId(name.into())
}

fn ev(by: &str, ms: i64, op: Op) -> Event {
    Event::new(who(by), at(ms), op)
}

fn published(plugin: &str) -> Whose {
    Whose {
        plugin: plugin.into(),
        loose: false,
    }
}

fn by_hand(plugin: &str) -> Whose {
    Whose {
        plugin: plugin.into(),
        loose: true,
    }
}

fn kept(whose: Whose, drawer: &str, of: Option<Thing>, key: &str, value: Option<Value>) -> Op {
    Op::OwnKept {
        d: OwnKept {
            whose,
            drawer: drawer.into(),
            of,
            key: key.into(),
            value,
        },
    }
}

fn place(task: Ulid, value: Value) -> Op {
    kept(
        published(KANBAN),
        OWN,
        Some(Thing::Task(task)),
        "place",
        Some(value),
    )
}

fn task(id: Ulid) -> Op {
    Op::TaskAdd {
        id,
        d: TaskAdd::new("a card", "a0"),
    }
}

fn doc(id: Ulid, page_of: Option<Ulid>) -> Op {
    let said = json!({ "file": format!("dev_a-{id}"), "order": "a0", "page_of": page_of });
    Op::DocAdd {
        id,
        d: serde_json::from_value::<DocAdd>(said).unwrap(),
    }
}

fn slot(of: Option<Thing>, key: &str) -> Slot {
    Slot {
        of,
        key: key.into(),
    }
}

fn values(state: &State) -> Vec<Value> {
    state
        .held_for(&published(KANBAN), OWN)
        .map(|(_, held)| held.value.clone())
        .collect()
}

fn asking(state: &State, asked: Vec<(Slot, Option<Value>)>) -> Result<Vec<Op>, Refused> {
    state.keeping(&who("dev_a"), at(0), &published(KANBAN), OWN, asked)
}

// As the store reads it: whichever log came first, in one order.
fn told(events: &[Event]) -> State {
    let mut events = events.to_vec();
    crate::store::in_order(&mut events);
    State::replay(&events)
}

#[test]
fn two_computers_that_move_two_cards_at_once_keep_both_whichever_log_is_read_first() {
    let (one, other) = (Ulid::generate(), Ulid::generate());
    let mut events = vec![
        ev("dev_a", 1, task(one)),
        ev("dev_a", 2, task(other)),
        ev("dev_a", 3, place(one, json!(1))),
        ev("dev_a", 4, place(other, json!(2))),
        ev("dev_a", 10, place(one, json!(7))),
        ev("dev_b", 10, place(other, json!(8))),
    ];
    let forwards = told(&events);
    events.reverse();
    let backwards = told(&events);

    let place_of = |state: &State, id| {
        let all = state.plugin_data.drawer(&published(KANBAN), OWN).unwrap();
        all[&slot(Some(Thing::Task(id)), "place")].value.clone()
    };
    assert_eq!(place_of(&forwards, one), json!(7));
    assert_eq!(place_of(&forwards, other), json!(8));
    assert_eq!(forwards.plugin_data, backwards.plugin_data);
}

#[test]
fn deleting_what_a_value_hangs_from_takes_it_and_a_later_word_does_not_bring_it_back() {
    let id = Ulid::generate();
    let state = told(&[
        ev("dev_a", 1, task(id)),
        ev("dev_a", 2, place(id, json!(1))),
        ev("dev_b", 3, Op::TaskDelete { id }),
        ev("dev_a", 4, place(id, json!(2))),
    ]);

    assert!(state.plugin_data.is_empty());
}

#[test]
fn a_document_in_the_trash_hides_its_values_and_gives_them_back_and_erased_takes_them_with_its_pages()
 {
    let (id, page) = (Ulid::generate(), Ulid::generate());
    let on = |thing, key: &str| kept(published(KANBAN), OWN, Some(thing), key, Some(json!(key)));
    let mut events = vec![
        ev("dev_a", 1, doc(id, None)),
        ev("dev_a", 2, doc(page, Some(id))),
        ev("dev_a", 3, on(Thing::Doc(id), "whole")),
        ev(
            "dev_a",
            4,
            on(Thing::Entry(id, "2027-01-10".into()), "entry"),
        ),
        ev("dev_a", 5, on(Thing::Doc(page), "page")),
        ev("dev_a", 6, Op::DocTrash { id, with: None }),
    ];
    assert_eq!(values(&told(&events)), Vec::<Value>::new());
    assert_eq!(
        told(&events)
            .plugin_data
            .usage(&published(KANBAN), OWN)
            .keys,
        3
    );

    let mut restored = events.clone();
    restored.push(ev("dev_a", 7, Op::DocRestore { id }));
    assert_eq!(values(&told(&restored)).len(), 3);

    events.push(ev("dev_a", 7, Op::DocPurge { id, thrown: at(6) }));
    assert!(told(&events).plugin_data.is_empty());
}

#[test]
fn deleting_a_folder_takes_its_own_values_and_leaves_those_of_what_it_held() {
    let (folder, inside) = (Ulid::generate(), Ulid::generate());
    let state = told(&[
        ev(
            "dev_a",
            1,
            Op::FolderAdd {
                id: folder,
                d: serde_json::from_value::<FolderAdd>(json!({ "name": "Recipes", "order": "a0" }))
                    .unwrap(),
            },
        ),
        ev("dev_a", 2, doc(inside, None)),
        ev(
            "dev_a",
            3,
            kept(
                published(KANBAN),
                OWN,
                Some(Thing::Folder(folder)),
                "hue",
                Some(json!("red")),
            ),
        ),
        ev(
            "dev_a",
            4,
            kept(
                published(KANBAN),
                OWN,
                Some(Thing::Doc(inside)),
                "hue",
                Some(json!("blue")),
            ),
        ),
        ev("dev_a", 5, Op::FolderDelete { id: folder }),
    ]);

    assert_eq!(values(&state), [json!("blue")]);
}

#[test]
fn a_plugin_installed_by_hand_never_shares_with_the_one_published_under_its_id() {
    let mine = kept(by_hand(KANBAN), OWN, None, "token", Some(json!("loose")));
    let theirs = kept(published(KANBAN), OWN, None, "token", Some(json!("listed")));
    let mut events = vec![ev("dev_a", 1, theirs), ev("dev_b", 2, mine)];
    assert_eq!(values(&told(&events)), [json!("listed")]);

    let d = OwnLetGo {
        whose: by_hand(KANBAN),
        drawer: None,
    };
    events.push(ev("dev_b", 3, Op::OwnLetGo { d }));
    let state = told(&events);

    assert_eq!(values(&state), [json!("listed")]);
    assert_eq!(state.held_for(&by_hand(KANBAN), OWN).count(), 0);
}

#[test]
fn letting_go_of_a_plugin_reaches_every_computer_and_what_it_keeps_afterwards_stands() {
    let on = |drawer, key: &str| kept(published(KANBAN), drawer, None, key, Some(json!(key)));
    let gone = |drawer: Option<&str>| Op::OwnLetGo {
        d: OwnLetGo {
            whose: published(KANBAN),
            drawer: drawer.map(str::to_owned),
        },
    };
    let mut events = vec![
        ev("dev_a", 1, on(OWN, "a")),
        ev("dev_b", 2, on(OWN, "b")),
        ev("dev_b", 3, on(MIRROR, "union")),
        ev("dev_a", 4, gone(Some(OWN))),
    ];
    let only_own = told(&events);
    assert!(values(&only_own).is_empty());
    assert_eq!(only_own.held_for(&published(KANBAN), MIRROR).count(), 1);

    events.push(ev("dev_a", 5, gone(None)));
    assert!(told(&events).plugin_data.is_empty());

    events.push(ev("dev_b", 6, on(OWN, "again")));
    assert_eq!(values(&told(&events)), [json!("again")]);
}

#[test]
fn an_assistant_has_no_word_on_the_drawers_of_tisty_nor_empties_any() {
    let join = Op::DeviceJoin {
        d: who("dev_agent"),
        k: Some(DeviceKind::Agent),
        p: None,
    };
    let state = told(&[
        ev("dev_agent", 1, join),
        ev(
            "dev_a",
            2,
            kept(
                published(KANBAN),
                MIRROR,
                None,
                "union",
                Some(json!("mine")),
            ),
        ),
        ev(
            "dev_agent",
            3,
            kept(
                published(KANBAN),
                MIRROR,
                None,
                "union",
                Some(json!("theirs")),
            ),
        ),
        ev(
            "dev_agent",
            4,
            kept(published(KANBAN), MIRROR, None, "union", None),
        ),
        ev(
            "dev_agent",
            5,
            Op::OwnLetGo {
                d: OwnLetGo {
                    whose: published(KANBAN),
                    drawer: None,
                },
            },
        ),
    ]);

    let held: Vec<&Value> = state
        .held_for(&published(KANBAN), MIRROR)
        .map(|(_, one)| &one.value)
        .collect();
    assert_eq!(held, [&json!("mine")]);
}

#[test]
fn what_a_later_version_says_in_its_own_way_never_refuses_the_log_nor_passes_for_something_else() {
    let line = |d: Value| {
        let said = json!({
            "v": 20, "ts": "2027-01-10T10:00:00Z", "by": "dev_a", "opt": true, "op": "own.kept", "d": d
        });
        serde_json::from_value::<Event>(said).unwrap()
    };
    let base = json!({ "plugin": KANBAN, "drawer": OWN, "key": "k", "value": 1 });
    let with = |name: &str, value: Value| {
        let mut one = base.clone();
        one[name] = value;
        one
    };

    assert_eq!(values(&told(&[line(base.clone())])), [json!(1)]);
    for unread in [
        json!("nothing like it"),
        with("plugin", json!(7)),
        with("drawer", json!(["own"])),
        with("key", json!(null)),
        with("key", json!("")),
    ] {
        assert!(
            told(&[line(unread.clone())]).plugin_data.is_empty(),
            "{unread}"
        );
    }
    for later in [json!("zip"), json!(1), json!(null)] {
        let state = told(&[line(with("loose", later.clone()))]);
        assert!(
            values(&state).is_empty(),
            "{later} read as the published one"
        );
    }
    for later in [
        json!("talk:abc"),
        json!("task:no-id"),
        json!("entry:x"),
        json!({ "file": "a" }),
    ] {
        let state = told(&[line(with("of", later.clone()))]);
        assert!(
            values(&state).is_empty(),
            "{later} read as hung from nothing"
        );
        assert_eq!(
            state.plugin_data.usage(&published(KANBAN), OWN).keys,
            1,
            "{later}"
        );
    }
    let odd = serde_json::from_value::<OwnLetGo>(json!({ "plugin": KANBAN, "drawer": 3 })).unwrap();
    assert_eq!(
        odd.drawer.as_deref(),
        Some(""),
        "it would empty every drawer"
    );
}

#[test]
fn every_thing_is_written_as_it_is_read() {
    let id = Ulid::generate();
    for thing in [
        Thing::Task(id),
        Thing::Doc(id),
        Thing::Entry(id, "2027-01-10/a".into()),
        Thing::Folder(id),
        Thing::Unknown("talk:abc".into()),
    ] {
        assert_eq!(Thing::from(thing.to_string()), thing);
    }
}

#[test]
fn null_is_kept_as_a_value_and_only_a_key_left_out_is_let_go() {
    let written = kept(published(KANBAN), OWN, None, "k", Some(Value::Null));
    let line = serde_json::to_string(&ev("dev_a", 1, written)).unwrap();
    let state = told(&[serde_json::from_str(&line).unwrap()]);
    assert_eq!(values(&state), [Value::Null]);

    let gone = asking(&state, vec![(slot(None, "k"), None)]).unwrap();
    let line = serde_json::to_string(&ev("dev_a", 2, gone[0].clone())).unwrap();
    let mut state = state;
    state.apply(&serde_json::from_str(&line).unwrap());
    assert!(state.plugin_data.is_empty());
}

#[test]
fn what_already_stands_is_not_written_again() {
    let state = told(&[ev(
        "dev_a",
        1,
        kept(published(KANBAN), OWN, None, "k", Some(json!({ "a": 1 }))),
    )]);

    let same = vec![
        (slot(None, "k"), Some(json!({ "a": 1 }))),
        (slot(None, "never there"), None),
    ];
    assert_eq!(asking(&state, same).unwrap(), []);
    let other = vec![(slot(None, "k"), Some(json!({ "a": 2 })))];
    assert_eq!(asking(&state, other).unwrap().len(), 1);
}

#[test]
fn a_key_a_value_or_a_thing_that_does_not_fit_is_refused_and_nothing_of_the_lot_is_written() {
    let state = State::default();
    let fits = "x".repeat(LARGEST_VALUE - 2);
    let over = "x".repeat(LARGEST_VALUE - 1);
    let one = |key: &str, value: &str| (slot(None, key), Some(json!(value)));

    assert_eq!(asking(&state, vec![one("k", &fits)]).unwrap().len(), 1);
    assert_eq!(
        asking(&state, vec![one("a", "1"), one("k", &over)]),
        Err(Refused::TooBig)
    );
    for key in ["", "a\nb", &"k".repeat(LONGEST_KEY + 1)] {
        assert_eq!(
            asking(&state, vec![one("a", "1"), one(key, "1")]),
            Err(Refused::Invalid)
        );
    }
    let strange = slot(Some(Thing::Unknown("talk:abc".into())), "k");
    assert_eq!(
        asking(&state, vec![(strange, Some(json!(1)))]),
        Err(Refused::Invalid)
    );
}

fn filled(by: &str, first: usize, count: usize, bytes: usize) -> Vec<Event> {
    (first..first + count)
        .map(|n| {
            let value = json!("x".repeat(bytes));
            let op = kept(published(KANBAN), OWN, None, &format!("k{n}"), Some(value));
            ev(by, n as i64, op)
        })
        .collect()
}

#[test]
fn a_full_drawer_takes_no_more_and_still_lets_go_and_shrinks() {
    // Two computers that filled it apart, past its size between them.
    let mut events = filled("dev_a", 0, 40, 16_000);
    events.extend(filled("dev_b", 100, 40, 16_000));
    let state = told(&events);
    assert!(state.plugin_data.usage(&published(KANBAN), OWN).bytes > LARGEST_DRAWER);

    let more = vec![(slot(None, "new"), Some(json!(1)))];
    assert_eq!(asking(&state, more.clone()), Err(Refused::Full));
    assert!(asking(&state, vec![(slot(None, "k0"), Some(json!("small")))]).is_ok());
    assert!(asking(&state, vec![(slot(None, "k0"), None)]).is_ok());

    let elsewhere = state.keeping(&who("dev_a"), at(0), &published(KANBAN), MIRROR, more);
    assert!(elsewhere.is_ok(), "one drawer filled another");
}

#[test]
fn a_drawer_holds_so_many_keys_and_one_over_is_refused() {
    let state = told(&filled("dev_a", 0, MOST_KEYS, 1));

    let over = vec![(slot(None, "new"), Some(json!(1)))];
    assert_eq!(asking(&state, over), Err(Refused::Full));
    let swapped = vec![
        (slot(None, "k0"), None),
        (slot(None, "new"), Some(json!(1))),
    ];
    assert!(asking(&state, swapped).is_ok());
}

#[test]
fn a_computer_that_wrote_its_share_of_the_day_writes_again_the_next_and_never_stops_another() {
    let lot = MOST_A_DAY / 16_000;
    let events: Vec<Event> = (0..lot)
        .map(|n| {
            let value = json!(format!("{n:0>15900}"));
            let op = kept(published(KANBAN), OWN, None, "same", Some(value));
            ev("dev_a", n as i64, op)
        })
        .collect();
    let state = told(&events);
    assert_eq!(state.plugin_data.usage(&published(KANBAN), OWN).keys, 1);

    let more = || vec![(slot(None, "same"), Some(json!("y".repeat(15_000))))];
    let by = |name: &str, now| state.keeping(&who(name), now, &published(KANBAN), OWN, more());
    assert_eq!(by("dev_a", at(5_000)), Err(Refused::Spent));
    assert!(by("dev_b", at(5_000)).is_ok());
    assert!(by("dev_a", at(24 * 3_600_000)).is_ok());
    assert!(by("dev_a", at(-24 * 3_600_000)).is_ok());
    let gone = state.keeping(
        &who("dev_a"),
        at(5_000),
        &published(KANBAN),
        OWN,
        vec![(slot(None, "same"), None)],
    );
    assert!(gone.is_ok(), "a spent day kept what the plugin lets go of");
}

fn weekly(id: Ulid) -> Op {
    let mut d = TaskAdd::new("Water the plants", "a0");
    d.date = Some(DateSpec::all_day(jiff::civil::date(2027, 1, 10), "UTC"));
    d.repeat = Some(Repeat::due(Cadence {
        every: 1,
        unit: Unit::Week,
    }));
    Op::TaskAdd { id, d }
}

#[test]
fn the_next_turn_of_a_routine_keeps_what_hung_from_the_last_and_taking_it_back_takes_it_too() {
    let id = Ulid::generate();
    let mut state = told(&[
        ev("dev_a", 1, weekly(id)),
        ev("dev_a", 2, place(id, json!(3))),
        ev(
            "dev_a",
            3,
            kept(
                published(KANBAN),
                MIRROR,
                Some(Thing::Task(id)),
                "union",
                Some(json!(1)),
            ),
        ),
    ]);
    let before = state.clone();
    let ops = state.completing(id, at(10).to_zoned_datetime(jiff::tz::TimeZone::UTC));
    let back = crate::undo::inverse_all(&before, &ops).expect("a turn can be taken back");
    for (n, op) in ops.iter().enumerate() {
        state.apply(&ev("dev_a", 20 + n as i64, op.clone()));
    }

    let next = state
        .tasks
        .values()
        .find(|one| one.id != id)
        .expect("the next turn")
        .id;
    let all = state.plugin_data.drawer(&published(KANBAN), OWN).unwrap();
    assert_eq!(all[&slot(Some(Thing::Task(next)), "place")].value, json!(3));
    assert_eq!(state.plugin_data.usage(&published(KANBAN), MIRROR).keys, 1);

    for (n, op) in back.into_iter().enumerate() {
        state.apply(&ev("dev_a", 50 + n as i64, op));
    }
    let left = state.plugin_data.drawer(&published(KANBAN), OWN).unwrap();
    assert_eq!(
        left.keys().collect::<Vec<_>>(),
        [&slot(Some(Thing::Task(id)), "place")]
    );

    // Done again, the turn is born under another id, and what hung from it follows.
    let again = state.afresh(ops);
    for (n, op) in again.into_iter().enumerate() {
        state.apply(&ev("dev_a", 80 + n as i64, op));
    }
    let born = state
        .tasks
        .values()
        .find(|one| one.id != id)
        .expect("the turn again")
        .id;
    assert_ne!(born, next);
    let all = state.plugin_data.drawer(&published(KANBAN), OWN).unwrap();
    assert_eq!(all[&slot(Some(Thing::Task(born)), "place")].value, json!(3));
}

#[test]
fn it_is_optional_steps_out_of_the_way_of_undo_and_names_no_entity() {
    let op = kept(published(KANBAN), OWN, None, "k", Some(json!(1)));
    let gone = Op::OwnLetGo {
        d: OwnLetGo {
            whose: published(KANBAN),
            drawer: None,
        },
    };
    for one in [op, gone] {
        assert!(one.is_optional(), "an earlier release would refuse the log");
        assert!(one.settles());
        assert_eq!(ev("dev_a", 1, one).entity_id(), None);
    }
}

#[test]
fn a_value_hangs_only_from_what_is_there_and_can_always_be_let_go() {
    let (there, gone) = (Ulid::generate(), Ulid::generate());
    let state = told(&[
        ev("dev_a", 1, task(there)),
        ev("dev_a", 2, place(gone, json!(1))),
    ]);
    let hung = |thing| slot(Some(thing), "place");
    let set = |thing| asking(&state, vec![(hung(thing), Some(json!(2)))]);

    assert_eq!(set(Thing::Task(there)).unwrap().len(), 1);
    for thing in [
        Thing::Task(gone),
        Thing::Doc(there),
        Thing::Entry(gone, "a".into()),
        Thing::Folder(gone),
    ] {
        assert_eq!(set(thing.clone()), Err(Refused::Missing), "{thing}");
    }
    let let_go = asking(&state, vec![(hung(Thing::Task(gone)), None)]);
    assert_eq!(let_go.unwrap().len(), 1);
}

#[test]
fn what_hangs_from_closed_tasks_stays_and_fills_nothing() {
    let (open, closed) = (Ulid::generate(), Ulid::generate());
    let mut events = vec![ev("dev_a", 0, task(open)), ev("dev_a", 1, task(closed))];
    events.extend((0..MOST_KEYS).map(|n| {
        let thing = Some(Thing::Task(closed));
        let key = format!("k{n}");
        let op = kept(published(KANBAN), OWN, thing, &key, Some(json!(1)));
        ev("dev_a", 2 + n as i64, op)
    }));
    let one = || vec![(slot(Some(Thing::Task(open)), "place"), Some(json!(1)))];
    assert_eq!(asking(&told(&events), one()), Err(Refused::Full));

    let done = Op::TaskDone {
        id: closed,
        filled: false,
    };
    events.push(ev("dev_a", 20_000, done));
    let state = told(&events);

    assert!(asking(&state, one()).is_ok());
    let whole = state.plugin_data.usage(&published(KANBAN), OWN);
    assert_eq!(whole.keys, MOST_KEYS);
    let taken = state.room_taken(&published(KANBAN), OWN);
    assert_eq!(taken, Usage::default());
}

#[test]
fn what_is_let_go_of_tistys_own_drawers_says_when_and_nobody_elses_does() {
    let whose = published(KANBAN);
    let put =
        |drawer: &str, ms, value| ev("mac", ms, kept(whose.clone(), drawer, None, "k", value));
    let slot = Slot {
        of: None,
        key: "k".into(),
    };
    let mut all = vec![
        put(MIRROR, 1, Some(json!(1))),
        put(OWN, 2, Some(json!(1))),
        put(MIRROR, 3, None),
        put(OWN, 4, None),
        put(MIRROR, 5, None),
    ];
    let state = State::replay(&all);
    let gone = |state: &State, drawer| {
        let gone = state.plugin_data.last_gone(&whose, drawer, &slot);
        gone.map(|one| one.at)
    };
    assert_eq!(
        gone(&state, MIRROR),
        Some(at(3)),
        "gone already, it does not go again"
    );
    assert_eq!(gone(&state, OWN), None);
    all.push(put(MIRROR, 6, Some(json!(1))));
    assert_eq!(gone(&State::replay(&all), MIRROR), Some(at(3)));
    let d = OwnLetGo {
        whose: whose.clone(),
        drawer: None,
    };
    all.push(ev("mac", 7, Op::OwnLetGo { d }));
    assert_eq!(gone(&State::replay(&all), MIRROR), Some(at(7)));
}

#[test]
fn nothing_hangs_from_an_entry_with_no_id() {
    let id = Ulid::generate();
    let state = told(&[ev("dev_a", 0, doc(id, None))]);
    let of = Some(Thing::Entry(id, String::new()));
    let asked = asking(&state, vec![(slot(of, "k"), Some(json!(1)))]);
    assert!(matches!(asked, Err(Refused::Invalid)));
}
