use serde_json::Value;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, holding_in, of_docs, to};
use crate::plugins::kept::synced::whose;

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
fn a_mirror_that_came_from_another_computer_names_the_places_it_lacks_here() {
    for (granted, only_comes) in [(EVERY, false), (EVERY, true), (&["mirror.in"], false)] {
        let mut room = Room::new();
        let record = holding(granted);
        let mut union = to("{title}.md");
        union["of"] = json!({ "tags": ["none"] });
        union["ways"] = json!({ "out": false, "back": true });
        if only_comes {
            union = json!({ "of": {}, "to": [{ "place": "notes", "at": "" }],
                "ways": { "out": false, "back": true }, "comes": true });
        }
        room.keeps(&record, union);
        room.book = Book::fresh(&tisty_core::machine::here().unwrap());
        let cards = told(&room, &record);
        assert_eq!(stood(&cards), [MirrorState::Unplaced], "{granted:?}");
        assert_eq!(cards[0].may.first(), Some(&MirrorMay::Place));
        let [end] = cards[0].ends.as_slice() else {
            panic!("{cards:?}");
        };
        assert_eq!(json!(end.to), json!({ "place": "notes" }));
        assert_eq!(end.state, MirrorState::Unplaced);

        let at = room.folder("notes");
        room.gives("notes", &at, &["in"]);
        let cards = told(&room, &record);
        assert_eq!(
            stood(&cards),
            [MirrorState::Waiting],
            "its yes is still asked"
        );
        match granted.contains(&"docs.read") {
            true => asks_again(&cards, "notes"),
            // It chooses by what documents say, so to set it takes reading them.
            false => assert!(!cards[0].may.contains(&MirrorMay::Set)),
        }
    }
}

/// The one thing to do is to ask the person for the yes of that place.
fn asks_again(cards: &[MirrorCard], place: &str) {
    let [card] = cards else {
        panic!("{cards:?}");
    };
    let may = [MirrorMay::Set, MirrorMay::Pause, MirrorMay::Drop];
    assert_eq!(
        (card.state, card.may.as_slice()),
        (MirrorState::Waiting, &may[..])
    );
    let [end] = card.ends.as_slice() else {
        panic!("{cards:?}");
    };
    assert_eq!(json!(end.to), json!({ "place": place }));
    assert_eq!(end.state, MirrorState::Waiting);
}

#[test]
fn a_yes_that_is_not_in_force_here_is_offered_again_where_asking_can_give_it() {
    for granted in [EVERY, &["mirror.out"][..]] {
        let mut room = Room::new();
        let record = holding(granted);
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out"]);
        let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
        room.keeps(&record, union);
        let set = |cards: &[MirrorCard]| {
            let mut all = cards.iter();
            all.any(|one| one.may.contains(&MirrorMay::Set))
        };
        assert!(!set(&told(&room, &record)), "{granted:?}: it has it");

        let book = room.book.clone();
        room.book = Book::fresh(&tisty_core::machine::here().unwrap());
        asks_again(&told(&room, &record), "notes");
        let cards = told(&room, &holding(&["docs.read", "mirror.in"]));
        assert!(!set(&cards), "it may not set it: {cards:?}");

        // The same yes, over a place that leads elsewhere now.
        room.book = book;
        let other = room.folder("other");
        room.gives("notes", &other, &["out"]);
        asks_again(&told(&room, &record), "notes");
        room.book = Book::fresh(&tisty_core::machine::here().unwrap());
        room.drops(&doc);
        let cards = told(&room, &record);
        assert!(!set(&cards), "what it names is not there: {cards:?}");
    }
}

#[test]
fn what_a_file_says_is_told_to_who_may_bring_it_or_read_it() {
    for (uses, more) in [
        (["out", "in"], "mirror.in"),
        (["out", "read"], "files.read"),
    ] {
        for (words, state) in [
            ("other\n", MirrorState::ChangedOutside),
            ("# Trip\n", MirrorState::InStep),
        ] {
            let mut room = Room::new();
            let record = holding(&["mirror.out", "docs.read", more]);
            let doc = room.doc("Trip");
            let at = room.folder("notes");
            room.gives("notes", &at, &uses);
            std::fs::write(at.join("Trip.md"), words).unwrap();
            let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
            room.keeps(&record, union);
            let cards = told(&room, &record);
            assert_eq!(cards[0].state, state, "{more} {words:?}");
            assert!(cards[0].ends[0].changed_at.is_some());
        }
    }
}

#[test]
fn who_only_writes_there_is_told_the_same_whatever_is_in_the_file_and_after_it() {
    let said = |first: bool, found: Option<&str>| {
        let mut room = Room::new();
        let record = holding(EVERY);
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out"]);
        if let Some(words) = found {
            std::fs::write(at.join("Trip.md"), words).unwrap();
        }
        let mut union = of_docs(&room, &[&doc], "{title}.md", (true, false));
        union["first"] = first.into();
        room.keeps(&record, union);
        let mut all = vec![told(&room, &record)];
        room.rounds(&record);
        all.push(told(&room, &record));
        std::fs::write(at.join("Trip.md"), "mine\n").unwrap();
        all.push(told(&room, &record));
        std::fs::remove_file(at.join("Trip.md")).unwrap();
        all.push(told(&room, &record));
        room.archives(&doc, true);
        all.push(told(&room, &record));
        room.archives(&doc, false);
        let second = room.doc("Trip");
        let mut union = of_docs(&room, &[&doc, &second], "{title}.md", (true, false));
        // Whoever waits its first time leaves the file to the one that had it.
        union["first"] = true.into();
        room.keeps(&record, union);
        all.push(told(&room, &record));
        room.rounds(&record);
        all.push(told(&room, &record));
        room.titles(&doc, "Other");
        room.rounds(&record);
        all.push(told(&room, &record));
        room.drops(&doc);
        all.push(told(&room, &record));
        let shared = |cards: &[MirrorCard]| stood(cards) == [MirrorState::Shared; 2];
        assert!(all.iter().any(|one| shared(one)), "{all:?}");
        let all = json!(all).to_string();
        all.replace(&doc, "it").replace(&second, "the second")
    };
    for first in [false, true] {
        let nothing = said(first, None);
        assert_eq!(said(first, Some("# Trip\n")), nothing);
        assert_eq!(said(first, Some("other\n")), nothing);
        assert_eq!(said(first, Some("")), nothing);
    }
}

#[test]
fn a_file_it_may_not_compare_is_told_so_with_the_permission_it_lacks_and_the_rest_goes_on() {
    let docs = &["mirror.out", "mirror.in", "files.read"][..];
    let files = &["mirror.out", "docs.read"][..];
    for (may, uses, lacks) in [
        (EVERY, &["out", "in"][..], None),
        (docs, &["out", "in", "read"], Some("noDocs")),
        (files, &["out", "in", "read"], Some("noFiles")),
        (EVERY, &["out"], Some("noFiles")),
    ] {
        let mut room = Room::new();
        let doc = room.doc("Trip");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in"]);
        let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
        room.keeps(&holding(EVERY), union);
        room.rounds(&holding(EVERY));
        room.gives("notes", &at, uses);
        let record = holding(may);
        for words in ["# Trip\n", "theirs\n"] {
            std::fs::write(at.join("Trip.md"), words).unwrap();
            let card = &told(&room, &record)[0];
            let state = match (lacks, words) {
                (Some(_), _) => "unknown",
                (None, "theirs\n") => "changed-outside",
                (None, _) => "in-step",
            };
            assert_eq!(json!(card.state), json!(state), "{may:?} {uses:?}");
            assert_eq!(json!(card.ends[0].state), json!(state));
            assert_eq!(card.ends[0].changed_at.is_none(), lacks.is_some());
            if let Some(key) = lacks {
                assert_eq!(card.said, says(Looked::of(&room.session).lang, key));
                assert_eq!(card.ends[0].said, card.said);
                assert!(card.may.contains(&MirrorMay::Run));
            }
        }
    }
}

#[test]
fn a_place_it_may_not_read_hides_nothing_of_the_others() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let (open, shut) = (room.folder("notes"), room.folder("shut"));
    room.gives_all(&[("notes", &open, &["out", "in"]), ("shut", &shut, &["out"])]);
    let mut union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    let to = |place: &str| json!({ "place": place, "at": "{title}.md" });
    union["to"] = json!([to("notes"), to("shut")]);
    room.keeps(&record, union);
    room.rounds(&record);
    let states = |room: &Room| {
        let card = told(room, &record).remove(0);
        let ends: Vec<_> = card.ends.iter().map(|one| json!(one.state)).collect();
        (json!(card.state), ends)
    };
    assert_eq!(
        states(&room),
        (json!("unknown"), vec![json!("in-step"), json!("unknown")])
    );
    std::fs::write(open.join("Trip.md"), "theirs\n").unwrap();
    let changed = json!("changed-outside");
    assert_eq!(
        states(&room),
        (changed.clone(), vec![changed, json!("unknown")])
    );
}

#[test]
fn a_file_whose_ending_does_not_come_is_told_the_same_whatever_it_says() {
    let said = |name: &str, words: &str| {
        let mut room = Room::new();
        let record = holding(EVERY);
        let doc = room.doc("Trip");
        room.brings_only("md");
        let file = name.replace("{title}", "Trip");
        std::fs::write(room.folder("notes").join(file), words).unwrap();
        let union = of_docs(&room, &[&doc], name, (true, false));
        room.keeps(&record, union);
        let mut all = vec![told(&room, &record)];
        room.rounds(&record);
        all.push(told(&room, &record));
        room.archives(&doc, true);
        all.push(told(&room, &record));
        let states: Vec<_> = all.iter().map(|one| stood(one)).collect();
        (json!(all).to_string().replace(&doc, "it"), states)
    };
    let same = |name| (said(name, "# Trip\n"), said(name, "other\n"));
    let (equal, other) = same("{title}.txt");
    assert_eq!(equal, other);
    let ((_, equal), (_, other)) = same("{title}.md");
    assert_ne!(equal, other, "what comes is read");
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
fn who_may_not_read_documents_is_told_no_name_of_a_file() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    let record = holding(&["mirror.out"]);
    room.keeps(&record, union);
    let cards = told(&room, &record);
    assert_eq!(json!(cards[0].of), json!({ "doc": doc }));
    assert_eq!(json!(cards[0].ends[0].to), json!({ "place": "notes" }));
    assert!(!json!(cards).to_string().contains("Trip"), "{cards:?}");
}

#[test]
fn how_files_stand_says_nothing_of_a_title_to_who_may_not_read_documents() {
    let said = |may: &[&str], titles: [&str; 2]| {
        let mut room = Room::new();
        let record = holding(may);
        let docs = titles.map(|title| room.doc(title));
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in", "read"]);
        std::fs::write(at.join("Kept.md"), "mine\n").unwrap();
        let ids = [docs[0].as_str(), docs[1].as_str()];
        let union = of_docs(&room, &ids, "{title}.md", (true, true));
        room.keeps(&record, union);
        let tells = |room: &Room| {
            let mut all: Vec<_> = told(room, &record)
                .iter()
                .map(|one| json!(one).to_string())
                .map(|one| one.replace(&docs[0], "one").replace(&docs[1], "other"))
                .collect();
            all.sort();
            all
        };
        let mut all = vec![tells(&room)];
        room.rounds(&record);
        all.push(tells(&room));
        room.titles(&docs[0], "Another");
        all.push(tells(&room));
        room.rounds(&record);
        all.push(tells(&room));
        all
    };
    let less = ["mirror.out", "mirror.in", "files.read"];
    let more = [&less[..], &["docs.read"]].concat();
    let plain = ["Trip", "Plans"];
    for titles in [
        ["Trip", "Trip"],
        ["Trip", "AGENTS"],
        ["Trip", "a: b"],
        ["Trip", "Kept"],
    ] {
        assert_eq!(said(&less, titles), said(&less, plain), "{titles:?}");
        assert_ne!(said(&more, titles), said(&more, plain), "{titles:?}");
    }
}

#[test]
fn a_mirror_that_chooses_by_a_field_tells_which_only_to_who_may_read_documents() {
    for (of, when) in [
        (json!({ "fields": { "mood": "sad" } }), json!({})),
        (json!({ "kinds": ["doc"] }), json!({ "mood": "sad" })),
    ] {
        let mut room = Room::new();
        room.writes("---\nmood: sad\n---\n# Trip\n");
        let at = room.folder("notes");
        room.gives("notes", &at, &["out"]);
        let record = holding(EVERY);
        let mut union = to("{title}.md");
        union["of"] = of;
        union["ways"] = json!({ "out": true, "back": false });
        union["to"][0]["when"] = when;
        room.keeps(&record, union);
        assert_eq!(told(&room, &record)[0].ends.len(), 1);
        let cards = told(&room, &holding(&["mirror.out"]));
        assert_eq!(cards.len(), 1);
        assert!(cards[0].of.is_none() && cards[0].ends.is_empty());
        assert_eq!(cards[0].state, MirrorState::Unknown);
        assert_eq!(
            cards[0].said,
            says(Looked::of(&room.session).lang, "noDocs")
        );
    }
}

#[test]
fn the_way_that_is_stopped_is_told_and_what_it_lacks() {
    let mut room = Room::new();
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    let whole = holding(EVERY);
    room.keeps(&whole, union);
    room.rounds(&whole);
    let end = |room: &Room, may: &[&str]| told(room, &holding(may))[0].ends[0].clone();
    let (rest, all) = (end(&room, EVERY), "docs.read");
    assert_eq!((rest.state, rest.stopped), (MirrorState::InStep, None));

    let out = end(&room, &["mirror.out", "files.read", all]);
    assert_eq!(out.stopped, Some(MirrorWay::In));
    let quiet = end(&room, &["mirror.out"]);
    assert_eq!(quiet.stopped, Some(MirrorWay::In), "by the place alone");

    let back = end(&room, &["mirror.in", all]);
    assert_eq!(back.state, MirrorState::InStep);
    assert_eq!(back.stopped, Some(MirrorWay::Out));
    assert!(back.said.starts_with(&rest.said) && back.said != rest.said);
    room.titles(&doc, "Trip\n\nMore.");
    let back = end(&room, &["mirror.in", all]);
    assert_eq!(
        (back.state, back.stopped),
        (MirrorState::Waiting, Some(MirrorWay::Out))
    );

    room.gives("notes", &at, &["in"]);
    assert_eq!(
        end(&room, EVERY).stopped,
        Some(MirrorWay::Out),
        "by its use"
    );
}

#[test]
fn who_paused_it_is_told_in_words() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    room.keeps(&record, union);
    room.rounds(&record);
    let all = Pause {
        mirror: room.now().0.mirrors().next().unwrap().name(),
        doc: None,
        place: None,
    };
    let said = |room: &Room| {
        let card = told(room, &record).remove(0);
        assert_eq!(card.state, MirrorState::Paused);
        card.said
    };
    room.book.pause_aside(all.clone(), true);
    let its = said(&room);
    let tells = |room: &Room| json!(told(room, &record)[0].paused);
    let whole = |by: &str| json!({ "of": null, "place": null, "by": by });
    assert_eq!(tells(&room), json!([whole("plugin")]));
    room.book.pause(all.clone(), true);
    assert_ne!(said(&room), its);
    assert_eq!(tells(&room), json!([whole("person")]));

    let id = room.now().0.docs.values().next().unwrap().id.to_string();
    let one = |doc: Option<String>, place: Option<&str>| Pause {
        doc,
        place: place.map(str::to_owned),
        ..all.clone()
    };
    room.book.pause(all.clone(), false);
    room.book.pause_aside(one(Some(id), Some("notes")), true);
    room.book.pause_aside(one(Some("other".into()), None), true);
    room.book.pause_aside(one(None, Some("notes")), true);
    let place = json!({ "of": null, "place": "notes", "by": "plugin" });
    let thing = json!({ "of": { "doc": doc }, "place": "notes", "by": "plugin" });
    assert_eq!(tells(&room), json!([place, thing]), "not those of another");
    room.drops(&doc);
    let card = told(&room, &record).remove(0);
    assert!(card.of.is_none() && card.ends.len() == 1, "its file stays");
    assert_eq!(json!(card.paused), json!([place]));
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
    let of = |said| page(&state, &record, all.clone(), asked(said));
    assert_eq!(of(json!({ "mirror": "notes" })).unwrap().items.len(), 3);
    assert_eq!(
        of(json!({ "mirror": "none" })).unwrap_err().why,
        Refused::Missing
    );
    let one = of(json!({ "of": { "doc": docs[1] } })).unwrap().items;
    assert_eq!(json!(one[0].of), json!({ "doc": docs[1] }));
    let after = places_of(&all).remove(0);
    let rest = of(json!({ "after": after })).unwrap();
    assert_eq!((rest.items.len(), rest.next), (2, None));
    assert_eq!(
        of(json!({ "after": "x" })).unwrap_err().why,
        Refused::Invalid
    );
}

#[test]
fn cards_that_say_the_same_are_all_told_once_page_by_page() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    let one = told(&room, &record).remove(0);
    let state = Looked::of(&room.session).state;
    let all = vec![one; A_PAGE * 2 + 1];
    let (mut seen, mut said) = (Vec::new(), json!({}));
    loop {
        let one = page(&state, &record, all.clone(), asked(said)).unwrap();
        seen.push(one.items.len());
        let Some(next) = one.next else { break };
        said = json!({ "after": next });
        assert!(seen.len() < 4, "it goes round");
    }
    assert_eq!(seen, [A_PAGE, A_PAGE, 1]);
}

#[test]
fn each_way_it_may_stand_has_its_words_in_every_language() {
    let whys = [
        Why::Alike,
        Why::Arriving,
        Why::NotHere,
        Why::Unapproved,
        Why::Repeated,
        Why::Connects,
        Why::OnlyBack,
        Why::OnlyOut,
        Why::NotOut,
        Why::NotBack,
        Why::Others,
        Why::Asks,
        Why::Unshaped,
        Why::Runs,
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
        Why::Keys,
        Why::Marked,
        Why::Showing,
        Why::Barred,
        Why::Paused,
        Why::Archived,
        Why::Behind,
        Why::Unagreed,
        Why::Off,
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
        .chain([
            MirrorWhy::NoDocs,
            MirrorWhy::NoFiles,
            MirrorWhy::Emptied,
            MirrorWhy::PausedByIt,
            MirrorWhy::StrangerPiece,
        ])
        .map(key_of)
        .chain(["nothing"])
        .collect();
    for lang in ["en", "es", "fr"] {
        for key in &keys {
            let key = format!("core.mirror.{key}");
            assert_ne!(tisty_core::i18n::t(lang, &key), key, "{lang}");
        }
    }
}

#[test]
fn the_file_a_deleted_document_left_is_told_and_so_is_its_mirror() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.rounds(&record);
    assert!(at.join("Trip.md").exists());
    assert_eq!(stood(&told(&room, &record)), [MirrorState::InStep]);

    room.drops(&doc);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::Behind]);
    assert!(cards[0].of.is_none());
    let file = json!({ "place": "notes", "file": "Trip.md" });
    assert_eq!(json!(cards[0].ends[0].to), file);
}

#[test]
fn a_folder_that_lost_all_it_had_is_not_told_as_one_that_is_away() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let docs = [room.doc("Trip"), room.doc("Diet")];
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&docs[0], &docs[1]], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.rounds(&record);
    for one in ["Trip.md", "Diet.md"] {
        std::fs::remove_file(at.join(one)).unwrap();
    }
    let said = |key| says(Looked::of(&room.session).lang, key);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::Missing; 2]);
    assert!(cards.iter().all(|one| one.said == said("emptied")));

    std::fs::remove_dir(&at).unwrap();
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::NoPlace], "all of it at once");
    assert_eq!(cards[0].said, said("noPlace"));
}

#[test]
fn a_mirror_whose_document_the_plugin_reaches_no_more_is_told_with_nothing_in_it() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union);
    room.rounds(&record);
    room.locks(&doc);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::InStep]);
    assert!(cards[0].of.is_none() && cards[0].ends.is_empty());
}

#[test]
fn the_folder_a_place_led_to_before_is_not_looked_at() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let (before, now) = (room.folder("before"), room.folder("now"));
    room.gives("notes", &before, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    room.keeps(&record, union.clone());
    room.rounds(&record);
    room.gives("notes", &now, &["out", "in"]);
    assert_eq!(stood(&told(&room, &record)), [MirrorState::Waiting]);
    room.keeps(&record, union);
    let cards = told(&room, &record);
    let ends = &cards[0].ends;
    let old = ends.iter().find(|one| one.state == MirrorState::Behind);
    let old = old.unwrap();
    assert_eq!(json!(old.to), json!({ "place": "notes" }));
    assert_eq!(old.changed_at, None);
}

#[test]
fn a_document_that_cannot_be_read_does_not_wait_for_a_yes() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    room.keeps(&record, union);
    let file = tisty_core::docs::resolve(&room.now().1.docs(), &doc).unwrap();
    let most = usize::try_from(tisty_core::docs::BODY_AT_MOST).unwrap();
    std::fs::write(file, "a".repeat(most + 1)).unwrap();
    assert_eq!(stood(&told(&room, &record)), [MirrorState::Cannot]);
}

#[test]
fn a_plugin_that_is_off_keeps_nothing() {
    let room = Room::new();
    let looked = Looked::of(&room.session);
    let mut other = holding(EVERY);
    other.id = "kanban-board".into();
    let cache = looked.paths.plugins();
    let at = cache.join(tisty_plugin::record::RECORDS);
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join("kanban-board.json"), json!(other).to_string()).unwrap();
    let ids = |community| {
        let all = crate::plugins::kept::wanted::all_wanted(&cache, community);
        all.into_iter().map(|one| one.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(true), ["kanban-board"]);
    assert!(ids(false).is_empty());
    let off = cache.join(tisty_plugin::record::TURNED_OFF);
    std::fs::create_dir_all(&off).unwrap();
    std::fs::write(off.join("kanban-board"), "").unwrap();
    assert!(ids(true).is_empty());
}

#[test]
fn one_that_may_not_go_to_the_file_shares_it_with_nobody() {
    let one = |why| tisty_core::api::syncing::mirror::Held {
        mirror: "one.example/notes".into(),
        place: Some("notes".into()),
        doc: Some(Of::Doc(ulid::Ulid::generate())),
        at: Some("AGENTS.md".into()),
        part: None,
        why,
    };
    let mut laid = Laid::default();
    laid.held = vec![one(Why::Unagreed), one(Why::Barred)];
    let there = |laid: &Laid| Rivals::of(laid).at(Path::new("AGENTS.md"), None, "").len();
    assert_eq!(there(&laid), 0);
    laid.held = vec![one(Why::Two), one(Why::Two)];
    assert_eq!(there(&laid), 2);
}

#[test]
fn a_folder_it_no_longer_sees_is_told_as_one_that_went() {
    let told_of = |gone: bool, written: bool| {
        let mut room = Room::new();
        let above = room.files(None);
        let mine = room.files(Some(above));
        let near = room.doc("Near");
        room.moves(&near, mine);
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "in"]);
        let mut union = to("{title}.md");
        union["of"] = json!({ "folder": above });
        union["ways"] = json!({ "out": true, "back": false });
        room.keeps(&holding(EVERY), union);
        if written {
            room.rounds(&holding(EVERY));
            assert!(at.join("Near.md").exists());
        }
        let less = holding_in(mine, &["mirror.out", "mirror.in", "docs.read"]);
        if gone {
            crate::held(&room.session)
                .commit(tisty_core::Op::FolderDelete { id: above })
                .unwrap();
        }
        let mut cards = told(&room, &less);
        for end in cards.iter_mut().flat_map(|one| &mut one.ends) {
            assert!(
                end.changed_at.take().is_some(),
                "each room has its own hour"
            );
        }
        let state = Looked::of(&room.session).state;
        let of = |id: ulid::Ulid| {
            let said = asked(json!({ "of": { "folder": id.to_string() } }));
            page(&state, &less, cards.clone(), said).unwrap().items
        };
        assert_eq!(of(above), of(ulid::Ulid::generate()));
        let cards = json!(cards).to_string();
        cards.replace(&near, "near")
    };
    for written in [false, true] {
        assert_eq!(told_of(false, written), told_of(true, written));
    }
    assert!(!told_of(false, false).contains("near"));
}

fn brings(room: &mut Room, record: &Installed, uses: &[&str], files: &[&str]) {
    let at = room.folder("notes");
    room.gives("notes", &at, uses);
    for name in files {
        let at = at.join(name);
        std::fs::write(&at, format!("# {name}\n")).unwrap();
        let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let file = std::fs::File::options().write(true).open(at).unwrap();
        file.set_modified(ago).unwrap();
    }
    let union = json!({
        "of": {}, "to": [{ "place": "notes", "at": "" }],
        "ways": { "out": false, "back": true }, "comes": true,
    });
    room.keeps(record, union);
}

#[test]
fn each_file_that_comes_in_is_counted_before_it_is_a_document_and_named_only_to_who_reads() {
    let mut room = Room::new();
    let record = holding(&["mirror.in", "docs.read"]);
    brings(&mut room, &record, &["in"], &["One.md", "Two.md"]);
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::ToWrite; 2]);
    assert!(
        cards
            .iter()
            .all(|one| one.of.is_none() && one.way == MirrorWay::In)
    );
    let mut to: Vec<_> = cards.iter().map(|one| json!(one.ends[0].to)).collect();
    to.sort_by_key(ToString::to_string);
    let file = |name: &str| json!({ "place": "notes", "file": name });
    assert_eq!(to, [file("One.md"), file("Two.md")]);

    let cards = told(&room, &holding(&["mirror.in"]));
    assert_eq!(cards.len(), 2);
    let said = json!(cards).to_string();
    assert!(!said.contains("One") && !said.contains("Two"), "{said}");
}

#[test]
fn what_came_to_a_folder_the_plugin_does_not_read_is_told_by_its_file_alone() {
    let mut room = Room::new();
    let (seen, other) = (room.files(None), room.files(None));
    let whole = holding(&["mirror.in"]);
    brings(&mut room, &whole, &["in"], &["One.md"]);
    let from = "one.example/notes/notes";
    let device = held(&room.session).config.device_id.0.clone();
    let id = tisty_core::api::syncing::mirror::born_of(from, &device, "One.md", None);
    let body = "# One.md\n";
    {
        let mut now = held(&room.session);
        let made = tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body);
        let made = made.unwrap();
        let d = tisty_core::event::DocAdd {
            file: made.id.clone(),
            order: made.id,
            said: Some(tisty_core::event::Said::of(body)),
            folder: Some(other),
            ..Default::default()
        };
        now.commit(tisty_core::Op::DocAdd { id, d }).unwrap();
    }
    let reads = json!([
        { "id": "mirror.in", "required": false, "reach": "everything" },
        { "id": "docs.read", "required": false, "reach": { "folder": seen.to_string() } },
    ]);
    let mut record = json!(whole);
    record["declared"] = reads.clone();
    record["granted"] = reads;
    let record = Installed::read(record.to_string().as_bytes()).unwrap();
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::InStep]);
    assert!(cards[0].of.is_none(), "{cards:?}");
    assert_eq!(json!(cards[0].ends[0].to)["file"], json!("One.md"));
}

#[test]
fn each_piece_of_a_file_is_told_apart_with_what_else_holds_it() {
    let mut room = Room::new();
    let record = holding(&["mirror.out", "docs.read", "files.read"]);
    let doc = room.writes("Say hello.\n");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "read"]);
    std::fs::write(at.join("list.md"), "# Trip\n\nold\n").unwrap();
    let mut union = of_docs(&room, &[&doc], "list.md", (true, false));
    let to = |title: &str| {
        let part = json!({ "kind": "section", "at": title });
        json!({ "place": "notes", "at": "list.md", "part": part })
    };
    union["to"] = json!([to("Plan"), to("Trip")]);
    room.keeps(&record, union);
    room.rounds(&record);
    let cards = told(&room, &record);
    let [card] = cards.as_slice() else {
        panic!("{cards:?}");
    };
    let ends: Vec<_> = (card.ends.iter())
        .map(|one| json!([one.part, one.state, one.against, one.rivals]))
        .collect();
    let part = |at: &str| json!({ "kind": "section", "at": at });
    assert_eq!(
        json!(ends),
        json!([
            [part("Plan"), "in-step", null, []],
            [part("Trip"), "changed-outside", "foreign", []],
        ])
    );
    assert!(card.review.is_none(), "there is nothing to choose");

    let writes = holding(&["mirror.out", "docs.read"]);
    let ends = json!(told(&room, &writes)[0].ends);
    assert!(ends.to_string().contains("Trip") && !ends.to_string().contains("foreign"));
}

const OWN_ALONE: &[&str] = &["mirror.out", "files.read", "store.own"];

fn keeps_entry(room: &mut Room, record: &Installed) {
    room.stores("entry", "words\n");
    let mut union = to("entry.md");
    union["of"] = json!({});
    union["own"] = json!(["entry"]);
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps_as("own", record, union);
}

/// The person let what the plugin keeps go out by itself.
fn lets_entry_out(room: &mut Room, record: &Installed) {
    use tisty_core::model::Hand;
    let by = whose(record);
    let (state, _) = room.now();
    let set = state.mirrors().find(|set| set.key == "own").unwrap();
    let mut grant = room
        .book
        .granted(&set.name(), &set.print())
        .unwrap()
        .clone();
    grant.hands.insert(Hand::Plugin(by.plugin.clone()));
    room.book.grant(&set.name(), Some(grant));
}

fn of_entry(room: &Room, record: &Installed) -> Value {
    let mut cards = told(room, record);
    cards.retain(|card| card.mirror == "own");
    json!(cards)
}

#[test]
fn what_a_plugin_keeps_for_itself_is_compared_without_reading_documents() {
    let mut room = Room::new();
    let record = holding(OWN_ALONE);
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "read"]);
    keeps_entry(&mut room, &record);
    lets_entry_out(&mut room, &record);
    let state = |room: &Room| of_entry(room, &record)[0]["state"].clone();
    assert_eq!(state(&room), "to-write");
    room.rounds(&record);
    assert_eq!(state(&room), "in-step");
    room.stores("entry", "other words\n");
    assert_eq!(state(&room), "to-write");
    std::fs::write(at.join("entry.md"), "theirs\n").unwrap();
    assert_eq!(state(&room), "changed-both");
    room.stores("entry", "words\n");
    assert_eq!(state(&room), "changed-outside");

    room.gives("notes", &at, &["out"]);
    let card = &of_entry(&room, &record)[0];
    assert_eq!(card["state"], "unknown");
    assert_eq!(
        card["said"],
        says(Looked::of(&room.session).lang, "noFiles")
    );
}

#[test]
fn a_document_that_goes_to_the_same_file_as_what_a_plugin_keeps_is_not_told_of() {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Doc {
        Elsewhere,
        First,
        Chosen,
        PutAway,
    }
    let said = |how: Doc, found: Option<&str>| {
        let mut room = Room::new();
        let every = holding(&[EVERY, OWN_ALONE].concat());
        let record = holding(OWN_ALONE);
        let title = if how == Doc::Elsewhere {
            "Trip"
        } else {
            "entry"
        };
        let doc = room.doc(title);
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "read"]);
        let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
        room.keeps(&every, union);
        room.rounds(&every);
        keeps_entry(&mut room, &every);
        lets_entry_out(&mut room, &every);
        let file = at.join("entry.md");
        let spot = PathBuf::from(crate::plugins::kept::placed::standing::shown(
            &at.canonicalize().unwrap().join("entry.md"),
        ));
        match how {
            Doc::Chosen => {
                let row = room.book.row(&*spot).unwrap().doc.clone();
                let own = Of::own(&whose(&record), "entry").to_string();
                room.book.choose(&*spot, &row, [own.as_str()]);
            }
            Doc::PutAway => room.archives(&doc, true),
            _ => {}
        }
        match found {
            Some(words) => std::fs::write(&file, words).unwrap(),
            None => drop(std::fs::remove_file(&file)),
        }
        let known = of_entry(&room, &every);
        let mut card = of_entry(&room, &record);
        assert!(!card.to_string().contains(&doc), "{card}");
        if found.is_some() {
            assert!(card[0]["ends"][0]["changedAt"].take().is_string());
        }
        // It names the file by where it is, which is another folder each time.
        for review in ["/0/review", "/0/ends/0/review"] {
            let review = card.pointer_mut(review).unwrap();
            *review = review.is_string().into();
        }
        (known[0]["state"].clone(), card)
    };
    for (found, state) in [
        (None, "to-write"),
        (Some("words\n"), "in-step"),
        (Some("# entry\n"), "changed-outside"),
        (Some("theirs\n"), "changed-outside"),
    ] {
        let (_, nothing) = said(Doc::Elsewhere, found);
        assert_eq!(nothing[0]["state"], state);
        for how in [Doc::First, Doc::Chosen, Doc::PutAway] {
            let (known, card) = said(how, found);
            assert_eq!(card, nothing, "{how:?} {found:?}");
            assert_eq!(known, "shared", "{how:?} {found:?}");
        }
    }
}

#[test]
fn after_a_copy_comes_back_a_lost_file_of_another_is_not_told_of() {
    let said = |title: Option<&str>, first: bool| {
        let mut room = Room::new();
        let every = holding(&[EVERY, OWN_ALONE].concat());
        let record = holding(OWN_ALONE);
        let at = room.folder("notes");
        room.gives("notes", &at, &["out", "read"]);
        let own = |room: &mut Room| {
            keeps_entry(room, &every);
            lets_entry_out(room, &every);
        };
        if first {
            own(&mut room);
            room.rounds(&every);
        }
        if let Some(title) = title {
            let doc = room.doc(title);
            let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
            room.keeps(&every, union);
            room.rounds(&every);
        }
        if !first {
            own(&mut room);
        }
        room.book.forget_bases();
        for file in std::fs::read_dir(&at).unwrap() {
            std::fs::remove_file(file.unwrap().path()).unwrap();
        }
        of_entry(&room, &record)
    };
    for (first, state) in [(false, "to-write"), (true, "missing")] {
        let nothing = said(None, first);
        assert_eq!(nothing[0]["state"], state);
        for title in ["Trip", "entry"] {
            assert_eq!(said(Some(title), first), nothing, "{title} {first}");
        }
    }
}

#[test]
fn a_plugin_is_told_that_two_things_it_keeps_go_to_one_file() {
    let mut room = Room::new();
    let every = holding(&[EVERY, OWN_ALONE].concat());
    let record = holding(OWN_ALONE);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "read"]);
    keeps_entry(&mut room, &every);
    room.stores("other", "more\n");
    let mut union = of_docs(&room, &[&doc], "{title}.md", (true, false));
    union["own"] = json!(["other"]);
    union["to"][0]["at"] = json!("entry.md");
    room.keeps(&every, union);
    let card = &of_entry(&room, &record)[0];
    assert_eq!(card["state"], "shared");
    assert_eq!(card["ends"][0]["rivals"], json!([{ "own": "other" }]));
}

#[test]
fn what_waits_for_the_person_is_told_though_another_file_of_the_place_changed() {
    let mut room = Room::new();
    let record = holding(OWN_ALONE);
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "read"]);
    room.stores("entry", "words\n");
    std::fs::write(at.join("b.md"), "theirs\n").unwrap();
    let mut union = to("a.md");
    union["of"] = json!({});
    union["own"] = json!(["entry"]);
    union["ways"] = json!({ "out": true, "back": false });
    let other = json!({ "place": "notes", "at": "b.md" });
    union["to"].as_array_mut().unwrap().push(other);
    room.keeps_as("own", &record, union);
    lets_entry_out(&mut room, &record);
    room.rounds(&record);
    std::fs::write(at.join("a.md"), "changed\n").unwrap();
    let card = &of_entry(&room, &record)[0];
    assert_eq!(card["ends"].as_array().unwrap().len(), 1);
    assert!(card["review"].is_string(), "{card}");
    assert!(card["ends"][0]["review"].is_null(), "{card}");
}

#[test]
fn what_the_person_leaves_out_of_this_computer_is_paused_and_asks_for_no_place() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let mut union = to("{title}.md");
    union["of"] = json!({ "tags": ["none"] });
    union["ways"] = json!({ "out": true, "back": false });
    room.keeps(&record, union.clone());
    let name = mirror_of(&whose(&record), "notes");
    room.book.leave_out(&name, "notes");
    let cards = told(&room, &record);
    assert_eq!(stood(&cards), [MirrorState::Paused]);
    assert!(!cards[0].may.contains(&MirrorMay::Place), "{cards:?}");
}

#[test]
fn a_place_left_out_hides_nothing_of_the_others() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let mut union = to("{title}.md");
    union["of"] = json!({ "tags": ["none"] });
    union["ways"] = json!({ "out": true, "back": false });
    let mut other = union["to"][0].clone();
    other["place"] = json!("other");
    union["to"].as_array_mut().unwrap().push(other);
    room.keeps(&record, union);
    let name = mirror_of(&whose(&record), "notes");
    room.book.ungrant_all(&whose(&record));
    room.book.leave_out(&name, "other");
    assert_eq!(stood(&told(&room, &record)), [MirrorState::Unplaced]);

    let at = room.folder("notes");
    room.gives("notes", &at, &["out"]);
    assert_eq!(
        stood(&told(&room, &record)),
        [MirrorState::Waiting],
        "it still waits for its yes"
    );
}

#[test]
fn what_its_plugin_reaches_no_more_is_not_offered_as_a_yes_to_ask_for() {
    let mut room = Room::new();
    let folder = room.files(None);
    let other = room.files(None);
    let every = holding(EVERY);
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let mut union = to("{title}.md");
    union["of"] = json!({ "folder": folder });
    union["ways"] = json!({ "out": true, "back": true });
    union["comes"] = json!(true);
    room.keeps(&every, union);
    let narrowed = holding_in(other, EVERY);
    let cards = told(&room, &narrowed);
    assert_eq!(stood(&cards), [MirrorState::Waiting], "{cards:?}");
    assert!(!cards[0].may.contains(&MirrorMay::Set), "{cards:?}");
}
