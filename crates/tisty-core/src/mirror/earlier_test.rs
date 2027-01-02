use super::super::parted::tests::{LIST, Old, Room, SETTINGS, room};
use super::super::{Act, Why};

const WORDS: &str = "{\n  \"new\": 1\n}";
const OLD: &str = "\"old\",\n    ";

fn with_old() -> String {
    SETTINGS.replace("\"mine\" //", &format!("{OLD}\"mine\" //"))
}

fn calling(goes: Result<(), Why>) -> Room {
    let mut room = room();
    room.file("s.json", &with_old());
    room.part("item", "s.json", LIST, WORDS);
    room.earlier = Some(Old { said: OLD, goes });
    room
}

#[test]
fn a_piece_takes_the_place_of_what_called_its_script_and_the_rest_stays() {
    let room = calling(Ok(()));
    assert_eq!(room.round(), [Act::Write]);
    let now = room.read("s.json");
    assert!(now.contains("\"new\": 1") && !now.contains("old"));
    assert!(now.contains("// mine") && now.contains("\"mine\", // why"));
    assert_eq!(room.round(), [Act::Rest]);
}

#[test]
fn while_the_piece_waits_what_was_there_goes_on() {
    let mut room = calling(Ok(()));
    room.ways.out = false;
    assert!(matches!(room.round()[..], [Act::Wait(_)]));
    assert_eq!(room.read("s.json"), with_old());
}

#[test]
fn where_it_cannot_go_well_nothing_changes() {
    let room = calling(Err(Why::Repeated));
    assert_eq!(room.round(), [Act::Wait(Why::Repeated)]);
    assert_eq!(room.read("s.json"), with_old());
}

#[test]
fn a_piece_that_stood_beside_it_is_left_alone_there() {
    let mut room = calling(Ok(()));
    let old = room.earlier.take();
    assert_eq!(room.round(), [Act::Write]);
    room.earlier = old;
    assert!(room.read("s.json").contains("old"));
    assert_eq!(room.round(), [Act::Write]);
    assert!(!room.read("s.json").contains("old"));
    assert_eq!(room.round(), [Act::Rest]);
}

#[test]
fn a_piece_beside_one_that_cannot_go_says_so() {
    let mut room = calling(Err(Why::Repeated));
    let old = room.earlier.take();
    assert_eq!(room.round(), [Act::Write]);
    room.earlier = old;
    let both = room.read("s.json");
    assert_eq!(room.round(), [Act::Wait(Why::Repeated)]);
    assert_eq!(room.read("s.json"), both);
    room.ways.out = false;
    assert_eq!(room.round(), [Act::Rest]);
}

#[test]
fn taking_the_piece_away_never_brings_back_what_it_took_the_place_of() {
    let mut room = calling(Ok(()));
    room.part(
        "other",
        "s.json",
        super::super::parted::tests::THEME,
        "\"dark\"",
    );
    let old = room.earlier.take();
    let item = room.all.remove(0);
    assert_eq!(room.round(), [Act::Write]);
    room.all.push(item);
    room.earlier = old;
    assert_eq!(room.round(), [Act::Rest, Act::Write]);
    assert_eq!(room.taken("item"), [Ok(true)]);
    assert_eq!(room.taken("other"), [Ok(true)]);
    let now = room.read("s.json");
    assert!(!now.contains("old") && !now.contains("new") && now.contains("\"mine\" // why"));
}
