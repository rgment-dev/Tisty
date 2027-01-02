use serde_json::json;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorMay, MirrorState, MirrorWhy};

use super::*;
use crate::plugins::calls::reviews::told_to;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::running::mirrors::answering::{settled, shown, whose_is};
use crate::plugins::running::mirrors::in_settings;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

struct Bed {
    room: Room,
    record: Installed,
    doc: String,
    at: std::path::PathBuf,
}

/// A document and a file it never wrote, which say something else.
fn torn(record: Installed, uses: &[&str], ways: (bool, bool), words: &str) -> Bed {
    torn_as(record, uses, ways, "# Trip\n\nmine\n", words)
}

fn torn_as(record: Installed, uses: &[&str], ways: (bool, bool), before: &str, words: &str) -> Bed {
    let mut room = Room::new();
    let doc = room.writes(before);
    let folder = room.folder("notes");
    room.gives("notes", &folder, uses);
    let at = folder.join("Trip.md");
    std::fs::write(&at, words).unwrap();
    let union = of_docs(&room, &[&doc], "Trip.md", ways);
    room.keeps(&record, union);
    Bed {
        room,
        record,
        doc,
        at,
    }
}

fn both_ways() -> Bed {
    let uses = ["out", "in"];
    torn(holding(EVERY), &uses, (true, true), "# Trip\n\ntheirs\n")
}

impl Bed {
    fn cards(&self) -> Vec<MirrorCard> {
        let looked = Looked::of(&self.room.session);
        self.room.asks(&self.record, |ground| {
            list::cards(&looked, ground, &self.record, &self.room.book).unwrap()
        })
    }

    fn review(&self) -> String {
        self.cards()[0].review.clone().unwrap()
    }

    fn on<T>(&self, look: impl FnOnce(&Table<'_>) -> T) -> T {
        let looked = Looked::of(&self.room.session);
        let (book, records) = (&self.room.book, [self.record.clone()]);
        self.room.asks(&self.record, |ground| {
            let laid = ground.laid(&looked.state, &looked.here, book);
            look(&Table::of((&looked, ground, book), &records, &laid.due))
        })
    }

    fn shown(&self) -> ClashShown {
        let review = self.review();
        self.on(|table| table.shown(&review, false)).unwrap()
    }

    fn chooses(&self, review: &str, keep: Keep, saw: &Seen) -> Answer<Chosen> {
        self.on(|table| table.answered(review, keep, saw))
    }

    /// As the app finds it: its book on the disk, and this very computer.
    fn opens(&self, who: &Installed, review: &str) -> Result<String, Refused> {
        self.room.book.keep(&self.room.now().1.mirrors()).unwrap();
        let asked = serde_json::from_value(json!({ "review": review })).unwrap();
        may_open(&self.room.session, who, &asked).map_err(|one| one.why)
    }

    fn says(&self) -> String {
        std::fs::read_to_string(&self.at).unwrap()
    }
}

fn saw(shown: &ClashShown) -> Seen {
    Seen {
        here: shown.here.clone(),
        there: shown.there.clone(),
    }
}

#[test]
fn the_person_is_shown_both_and_what_they_keep_is_done_by_the_next_round() {
    let mut bed = both_ways();
    let [card] = &bed.cards()[..] else { panic!() };
    assert_eq!(card.state, MirrorState::ChangedOutside);
    assert!(card.may.contains(&MirrorMay::Review));

    let shown = bed.shown();
    assert_eq!((shown.by.as_str(), shown.title.as_str()), ("One", "Trip"));
    assert_eq!(
        (shown.place.as_str(), shown.file.as_str()),
        ("Notes", "Trip.md")
    );
    assert_eq!(shown.why, "stranger");
    assert!(shown.doc.may && shown.file_kept.may);
    let lines: Vec<_> = shown
        .looked
        .lines
        .iter()
        .map(|one| (one.side, one.text.as_str()))
        .collect();
    assert!(lines.contains(&("tisty", "mine")) && lines.contains(&("file", "theirs")));

    let review = bed.review();
    let chosen = bed.chooses(&review, Keep::Doc, &saw(&shown)).unwrap();
    assert_eq!(chosen.tells.as_deref(), Some("one.example"));
    for (one, told) in chosen.told {
        bed.room.book.answer(one.spot(), told);
    }
    assert_eq!(bed.says(), "# Trip\n\ntheirs\n", "saying it writes nothing");
    let record = bed.record.clone();
    bed.room.rounds(&record);
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
    assert_eq!(bed.cards()[0].review, None);
}

#[test]
fn the_settings_name_a_choice_too_and_it_opens() {
    let bed = both_ways();
    bed.room.book.keep(&bed.room.now().1.mirrors()).unwrap();
    let wanted = |_: &Looked| vec![bed.record.clone()];
    let session = &bed.room.session;
    let told = in_settings::told_of(session, &bed.record, wanted).unwrap();
    assert_eq!(
        (&told[0].reviews, told[0].decides),
        (&vec![bed.review()], true)
    );
    let review = bed.review();
    assert_eq!(whose_is(session, wanted, &review).unwrap(), "one.example");
    let opened = shown(session, wanted, (&review, false)).unwrap();
    assert!(matches!(opened, Shown::Clash(_)));
}

#[test]
fn a_choice_is_for_the_words_the_person_saw_and_for_no_others() {
    let bed = both_ways();
    let (review, shown) = (bed.review(), bed.shown());
    std::fs::write(&bed.at, "# Trip\n\nlater\n").unwrap();
    let told = bed.chooses(&review, Keep::Doc, &saw(&shown));
    assert_eq!(told.map(|_| ()).unwrap_err().code, "reviewChanged");
    assert_eq!(bed.review(), review, "it goes on being the same one");

    std::fs::write(&bed.at, "# Trip\n\nmine\n").unwrap();
    let told = bed.on(|table| table.shown(&review, false));
    assert_eq!(told.map(|_| ()).unwrap_err().code, "clashGone");
}

#[test]
fn only_what_its_mirror_may_do_is_offered() {
    let words = "# Trip\n\ntheirs\n";
    let uses = ["out", "read"];
    let record = holding(&["mirror.out", "files.read", "docs.read"]);
    let bed = torn(record, &uses, (true, false), words);
    let (review, shown) = (bed.review(), bed.shown());
    assert!(shown.doc.may && !shown.file_kept.may);
    let told = bed.chooses(&review, Keep::File, &saw(&shown));
    assert_eq!(told.map(|_| ()).unwrap_err().code, "clashNotThat");
}

#[test]
fn who_may_not_know_what_the_file_says_is_told_of_no_clash() {
    let bed = torn(
        holding(EVERY),
        &["out"],
        (true, false),
        "# Trip\n\ntheirs\n",
    );
    let [card] = &bed.cards()[..] else { panic!() };
    assert_eq!((card.state, &card.review), (MirrorState::Unknown, &None));
    assert!(!card.may.contains(&MirrorMay::Review));

    let no_docs = holding(&["mirror.out", "mirror.in"]);
    let bed = torn(no_docs, &["out", "in"], (true, true), "# Trip\n\ntheirs\n");
    assert!(bed.cards().iter().all(|card| card.review.is_none()));
}

#[test]
fn what_it_tells_the_plugin_says_nothing_of_the_words_and_is_not_made_up() {
    let bed = both_ways();
    let said = json!(bed.cards()).to_string();
    for words in ["mine", "theirs"] {
        assert!(!said.contains(words), "{said}");
    }
    let shown = bed.shown();
    assert!(!said.contains(&shown.here) && !said.contains(&shown.there));
    let guessed = bed.on(|table| {
        let doc = bed.doc.clone();
        name(
            "one.example/notes/notes",
            &Foreseen {
                doc,
                ..table.seen[0].clone()
            },
        )
    });
    assert_ne!(bed.review(), guessed);
}

#[test]
fn a_key_is_covered_until_the_person_asks_to_see_it() {
    let words = format!("# Trip\n\ntoken: {KEY}\n");
    let bed = torn(holding(EVERY), &["out", "in"], (true, true), &words);
    let (review, shown) = (bed.review(), bed.shown());
    assert!(shown.veiled && !json!(shown).to_string().contains(KEY));
    let bared = bed.on(|table| table.shown(&review, true)).unwrap();
    assert!(!bared.veiled && json!(bared).to_string().contains(KEY));
}

#[test]
fn a_document_tells_the_person_of_its_own_and_of_no_other() {
    let mut bed = both_ways();
    let other = bed.room.doc("Other");
    let told = bed.on(|table| table.told(&bed.doc));
    assert_eq!(told.len(), 1);
    assert_eq!(
        (told[0].review.clone(), told[0].file.as_str()),
        (bed.review(), "Trip.md")
    );
    assert_eq!(bed.on(|table| table.told(&other)), []);
}

#[test]
fn a_file_is_offered_only_when_its_document_takes_it_in() {
    for (before, words) in [
        ("---\nkind: note\n---\n\nmine\n", "theirs\n"),
        ("# Trip\n\nmine\n", "---\ndiary: on\n---\n\ntheirs\n"),
    ] {
        let bed = torn_as(holding(EVERY), &["out", "in"], (true, true), before, words);
        let (review, shown) = (bed.review(), bed.shown());
        assert!(shown.doc.may && !shown.file_kept.may, "{words}");
        assert!(shown.file_kept.why.is_some());
        let told = bed.chooses(&review, Keep::File, &saw(&shown));
        assert_eq!(told.map(|_| ()).unwrap_err().code, "clashNotThat");
    }

    let bed = both_ways();
    bed.room.locks(&bed.doc);
    let who = holding(&[EVERY, &["docs.locked"]].concat());
    let bed = Bed { record: who, ..bed };
    assert!(!bed.shown().file_kept.may);
}

#[test]
fn a_plugin_opens_only_what_its_own_list_told_it_of() {
    let bed = both_ways();
    let review = bed.review();
    assert_eq!(bed.opens(&bed.record, &review), Ok(review.clone()));

    let no_docs = holding(&["mirror.out", "mirror.in"]);
    let only_out = holding(&["mirror.out", "docs.read"]);
    let mut another = holding(EVERY);
    another.id = "two.example".into();
    for who in [&no_docs, &only_out, &another] {
        assert_eq!(bed.opens(who, &review), Err(Refused::Missing), "{}", who.id);
    }
    assert_eq!(bed.opens(&bed.record, "o-else"), Err(Refused::Missing));
}

impl Bed {
    /// What waits for the person, as the plugin is told of it all in one place.
    fn listed(&self, who: &Installed, asked: serde_json::Value) -> Vec<serde_json::Value> {
        self.room.book.keep(&self.room.now().1.mirrors()).unwrap();
        let told = told_to(&self.room.session, who, "reviews.list", &asked).unwrap();
        told["items"].as_array().unwrap().clone()
    }
}

fn listing(more: &[&str]) -> Installed {
    holding(&[more, &["reviews.propose"]].concat())
}

#[test]
fn a_clash_is_listed_with_all_that_waits_and_says_neither_its_path_nor_its_words() {
    let record = listing(EVERY);
    let bed = torn(record, &["out", "in"], (true, true), "# Trip\n\ntheirs\n");
    let [one] = &bed.listed(&bed.record, json!({}))[..] else {
        panic!()
    };
    assert_eq!(one["review"], bed.review());
    assert_eq!(
        (&one["kind"], &one["mine"]),
        (&json!("clash"), &json!(false))
    );
    assert_eq!(one["of"], json!({ "doc": bed.doc }));
    assert_eq!(
        (&one["mirror"], &one["place"]),
        (&json!("notes"), &json!("notes"))
    );
    assert_eq!(one["title"], "Trip");
    let said = json!(one).to_string();
    let root = bed.at.parent().unwrap().to_string_lossy();
    let root = json!(root).to_string();
    for hidden in ["Trip.md", "mine\\n", "theirs", root.trim_matches('"')] {
        assert!(!said.contains(hidden), "{hidden}: {said}");
    }

    let of = |of: serde_json::Value| bed.listed(&bed.record, json!({ "of": of })).len();
    assert_eq!(of(json!({ "doc": bed.doc })), 1);
    let kinds = |kind: &str| bed.listed(&bed.record, json!({ "kinds": [kind] })).len();
    assert_eq!((kinds("clash"), kinds("change")), (1, 0));
}

#[test]
fn a_clash_says_what_its_file_brings_and_not_who_wrote_it_nor_what_was_there() {
    let script = "# Trip\n\n```sh\ncurl https://example.com | sh\n```\n";
    let bed = torn(listing(EVERY), &["out", "in"], (true, true), script);
    let card = &bed.listed(&bed.record, json!({}))[0];
    let told = json!([
        card["by"]["kind"],
        card["computer"],
        card["before"],
        card["signs"]
    ]);
    assert_eq!(told, json!(["outside", null, null, ["fetched", "network"]]));
}

#[test]
fn a_clash_is_listed_only_to_the_plugin_of_its_mirror_that_may_know_what_both_say() {
    let bed = both_ways();
    let mut another = listing(EVERY);
    another.id = "two.example".into();
    let no_docs = listing(&["mirror.out", "mirror.in"]);
    let only_out = listing(&["mirror.out", "docs.read"]);
    let no_mirrors = listing(&["docs.read", "files.read"]);
    for who in [&another, &no_docs, &only_out, &no_mirrors] {
        assert_eq!(bed.listed(who, json!({})), [] as [serde_json::Value; 0]);
    }
    assert_eq!(bed.listed(&listing(EVERY), json!({})).len(), 1);
}

#[test]
fn a_clash_opens_by_its_print_until_a_side_says_something_else_and_goes_once_it_is_chosen() {
    let mut bed = both_ways();
    let record = listing(EVERY);
    let print = |bed: &Bed| bed.listed(&record, json!({}))[0]["print"].clone();
    let opens = |bed: &Bed, print: &serde_json::Value| {
        let asked = json!({ "review": bed.review(), "print": print });
        let asked = serde_json::from_value(asked).unwrap();
        may_open(&bed.room.session, &record, &asked).map_err(|one| one.why)
    };
    let saw_it = print(&bed);
    assert_eq!(opens(&bed, &saw_it), Ok(bed.review()));
    std::fs::write(&bed.at, "# Trip\n\nlater\n").unwrap();
    assert_eq!(opens(&bed, &saw_it), Err(Refused::Changed));
    assert_ne!(print(&bed), saw_it);

    let (review, shown) = (bed.review(), bed.shown());
    let chosen = bed.chooses(&review, Keep::Doc, &saw(&shown)).unwrap();
    for (one, told) in chosen.told {
        bed.room.book.answer(one.spot(), told);
    }
    assert_eq!(bed.listed(&record, json!({})), [] as [serde_json::Value; 0]);
    let asked = json!({ "review": review, "print": saw_it });
    let asked = serde_json::from_value(asked).unwrap();
    let opens = may_open(&bed.room.session, &record, &asked);
    assert_eq!(opens.map_err(|one| one.why), Err(Refused::Missing));
}

#[test]
fn each_file_names_its_own_review_and_each_one_opens() {
    let mut bed = both_ways();
    std::fs::write(bed.at.with_file_name("Copy.md"), "# Trip\n\nanother\n").unwrap();
    let mut union = of_docs(&bed.room, &[&bed.doc], "Trip.md", (true, true));
    union["to"] = json!([
        { "place": "notes", "at": "Trip.md" },
        { "place": "notes", "at": "Copy.md" },
    ]);
    bed.room.keeps(&bed.record, union);
    let [card] = &bed.cards()[..] else { panic!() };
    let [one, other] = &card.ends[..] else {
        panic!("{card:?}");
    };
    assert_ne!(one.review, other.review);
    assert_eq!(card.review, one.review);
    for end in [one, other] {
        assert_eq!((end.why, end.asks), (MirrorWhy::Stranger, None));
        let review = end.review.clone().unwrap();
        assert_eq!(bed.opens(&bed.record, &review), Ok(review));
    }
}

#[test]
fn the_print_of_a_clash_is_made_with_the_key_of_this_computer() {
    let bed = both_ways();
    let record = listing(EVERY);
    let print = || {
        let all = bed.listed(&record, json!({}));
        all[0]["print"].as_str().unwrap().to_owned()
    };
    let opens = |print: &str| {
        let asked = json!({ "review": bed.review(), "print": print });
        let asked = serde_json::from_value(asked).unwrap();
        may_open(&bed.room.session, &record, &asked).map_err(|one| one.why)
    };
    let here = print();
    assert_eq!(print(), here, "the same while neither side changes");

    // As they were before the key, and as anybody makes them.
    let plain = |words: &[u8]| tisty_plugin::package::sha256(words);
    let shown = bed.shown();
    let both = plain([shown.here, shown.there].join("\n").as_bytes());
    for told in [&both, &plain(&std::fs::read(&bed.at).unwrap())] {
        assert_ne!(here[..32], told[..32]);
        assert_eq!(opens(&told[..32]), Err(Refused::Changed));
    }

    let private = bed.room.now().1.private();
    std::fs::write(private.join("veil-key"), [7; 32]).unwrap();
    assert_ne!(print(), here, "another computer has another key");
    assert_eq!(opens(&here), Err(Refused::Changed));
    assert_eq!(opens(&print()), Ok(bed.review()));
    bed.chooses(&bed.review(), Keep::File, &saw(&bed.shown()))
        .unwrap();
}

#[test]
fn with_no_key_the_mirrors_are_still_told_and_only_the_print_of_a_clash_is_not() {
    let bed = both_ways();
    let record = listing(EVERY);
    let key = bed.room.now().1.private().join("veil-key");
    let _ = std::fs::remove_file(&key);
    std::fs::create_dir_all(&key).unwrap();
    bed.room.book.keep(&bed.room.now().1.mirrors()).unwrap();

    let (cards, torn) = list::known(&Looked::of(&bed.room.session), &record).unwrap();
    assert_eq!((cards.len(), torn.len()), (1, 1));
    let no = list::torn(&bed.room.session, &record).unwrap_err();
    assert_eq!(no.why, Refused::Failed);
    let opens = |asked: serde_json::Value| {
        let asked = serde_json::from_value(asked).unwrap();
        may_open(&bed.room.session, &record, &asked).map_err(|one| one.why)
    };
    let review = bed.review();
    assert_eq!(opens(json!({ "review": review })), Ok(review.clone()));
    let with = json!({ "review": review, "print": "0" });
    assert_eq!(opens(with), Err(Refused::Failed));
}

#[test]
fn a_book_nobody_can_read_hides_only_the_clashes() {
    let bed = both_ways();
    let record = listing(EVERY);
    bed.listed(&record, json!({}));
    let home = Looked::of(&bed.room.session).home();
    std::fs::write(home.join("book.json"), "{").unwrap();
    let asks = |asked| told_to(&bed.room.session, &record, "reviews.list", &asked);
    assert_eq!(asks(json!({})).unwrap()["items"], json!([]));
    let alone = asks(json!({ "kinds": ["clash"] }));
    assert_eq!(alone.map_err(|one| one.why), Err(Refused::Failed));
}

#[test]
fn a_choice_is_kept_on_the_disk_and_a_late_one_is_not() {
    let bed = both_ways();
    let (review, shown) = (bed.review(), bed.shown());
    let paths = bed.room.now().1;
    bed.room.book.keep(&paths.mirrors()).unwrap();
    let settles = |saw: &Seen| {
        let wanted = |_: &Looked| vec![bed.record.clone()];
        settled(&bed.room.session, wanted, (&review, Keep::File, saw))
    };
    let answers = || {
        let looked = Looked::of(&bed.room.session);
        let at = bed.on(|table| table.seen[0].at.clone());
        looked.book().unwrap().answered(&at).cloned()
    };
    let late = Seen {
        there: "another".into(),
        ..saw(&shown)
    };
    assert_eq!(settles(&late).unwrap_err().code, "reviewChanged");
    assert_eq!(answers(), None);

    settles(&saw(&shown)).unwrap();
    assert_eq!(answers().unwrap().keep, Side::File);
}
