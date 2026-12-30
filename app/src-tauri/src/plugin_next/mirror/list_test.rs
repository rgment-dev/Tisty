use serde_json::Value;

use super::super::here::tests::{EVERY, Room, holding, of_docs, to};
use super::*;

fn told(room: &Room, record: &Installed) -> Vec<MirrorCard> {
    let looked = Looked::of(&room.session);
    room.asks(record, |ground| {
        cards(&looked, ground, record, &room.book).unwrap()
    })
}

fn stood(cards: &[MirrorCard]) -> Vec<MirrorState> {
    cards.iter().map(|one| one.state).collect()
}

fn asked(said: Value) -> MirrorList {
    serde_json::from_value(said).unwrap()
}

#[test]
fn each_thing_is_told_by_the_place_and_never_by_where_it_is() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "all/{title}.md", (true, true));
    room.keeps(&record, union);
    let cards = told(&room, &record);
    let [card] = cards.as_slice() else {
        panic!("{cards:?}");
    };
    assert_eq!((card.mirror.as_str(), card.way), ("notes", MirrorWay::Both));
    assert_eq!(json!(card.of), json!({ "doc": doc }));
    assert_eq!(card.state, MirrorState::ToWrite);
    let to = json!({ "place": "notes", "file": "all/Trip.md" });
    assert_eq!(json!(card.ends[0].to), to);
    assert!(card.may.contains(&MirrorMay::Run));
    let folder = room.away.path().file_name().unwrap();
    let whole = json!(cards).to_string();
    assert!(!whole.contains(folder.to_str().unwrap()), "{whole}");
}

#[test]
fn a_mirror_with_nothing_or_with_no_place_is_told_too() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let mut union = to("{title}.md");
    union["of"] = json!({ "tags": ["none"] });
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps(&record, union);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::Unplaced]);
    assert_eq!(json!(cards[0].ends[0].to), json!({ "place": "notes" }));
    assert!(cards[0].may.contains(&MirrorMay::Place));

    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::InStep]);
    assert!(cards[0].of.is_none() && cards[0].ends.is_empty());
}

#[test]
fn what_a_file_says_is_told_only_to_who_may_bring_it() {
    for (words, reads) in [
        ("other\n", Some(MirrorState::ChangedOutside)),
        ("# Trip\n", Some(MirrorState::InStep)),
        ("other\n", None),
        ("# Trip\n", None),
    ] {
        let mut room = Room::new();
        let record = holding(EVERY);
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        let uses: &[&str] = if reads.is_some() {
            &["out", "in"]
        } else {
            &["out"]
        };
        room.gives("notes", &at, uses);
        std::fs::write(at.join("Trip.md"), words).unwrap();
        let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
        room.keeps(&record, union);
        let cards = told(&room, &record);
        assert_eq!(
            cards[0].state,
            reads.unwrap_or(MirrorState::Waiting),
            "{words:?}"
        );
        assert_eq!(cards[0].ends[0].changed_at.is_some(), reads.is_some());
    }
}

#[test]
fn two_that_go_to_one_file_name_each_other() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let (one, other) = (room.doc("Trip"), room.doc("Trip"));
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&one, &other], "{title}.md", (true, false));
    room.keeps(&record, union);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::Shared; 2]);
    for card in &cards {
        let mine = card.of.as_ref().unwrap();
        let [rival] = card.ends[0].rivals.as_slice() else {
            panic!("{card:?}");
        };
        assert_ne!(rival, mine);
    }
}

#[test]
fn a_plugin_is_told_nothing_of_the_mirrors_of_another() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    let mut other = record;
    other.id = "two.example".into();
    assert_eq!(told(&room, &other), []);
}

#[test]
fn a_list_is_asked_by_mirror_by_thing_and_by_page() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let docs: Vec<String> = (0..3).map(|n| room.doc(&format!("Trip {n}"))).collect();
    let names: Vec<&str> = docs.iter().map(String::as_str).collect();
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &names, "{title}.md", (true, false));
    room.keeps(&record, union);
    let all = told(&room, &record);
    let state = Looked::of(&room.session).state;
    let of = |said| page(&state, all.clone(), asked(said));
    assert_eq!(of(json!({ "mirror": "notes" })).unwrap().items.len(), 3);
    assert_eq!(
        of(json!({ "mirror": "none" })).unwrap_err().why,
        Refused::Missing
    );
    let one = of(json!({ "of": { "doc": docs[1] } })).unwrap().items;
    assert_eq!(json!(one[0].of), json!({ "doc": docs[1] }));
    let after = place_of(&all[0]);
    let rest = of(json!({ "after": after })).unwrap();
    assert_eq!((rest.items.len(), rest.next), (2, None));
    assert_eq!(
        of(json!({ "after": "x" })).unwrap_err().why,
        Refused::Invalid
    );
}

#[test]
fn each_way_it_may_stand_has_its_words_in_every_language() {
    let whys = [
        Why::OnlyBack,
        Why::OnlyOut,
        Why::Others,
        Why::Asks,
        Why::Both,
        Why::Gone,
        Why::Stranger,
        Why::Older,
        Why::Emptied,
        Why::Blank,
        Why::Elsewhere,
        Why::First,
        Why::Two,
        Why::Covered,
        Why::NoPlace,
        Why::Away,
        Why::Linked,
        Why::Secret,
        Why::Barred,
        Why::Paused,
        Why::Archived,
        Why::Behind,
        Why::Unagreed,
        Why::Astray,
        Why::Moved,
        Why::Unchosen,
        Why::Shut,
        Why::Failed,
    ];
    let acts = whys
        .map(Act::Wait)
        .into_iter()
        .chain([Act::Rest, Act::Write]);
    let keys: BTreeSet<&str> = acts
        .map(|act| stands(act).1)
        .chain(["waits", "nothing"])
        .collect();
    for lang in ["en", "es", "fr"] {
        for key in &keys {
            let key = format!("core.mirror.{key}");
            assert_ne!(tisty_core::i18n::t(lang, &key), key, "{lang}");
        }
    }
}
