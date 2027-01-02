use serde_json::json;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::kept::mirrors::list;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";
const HEAD: &str = "> Kept here by another program.\n\n";

struct Bed {
    room: Room,
    record: Installed,
    at: std::path::PathBuf,
}

/// A document with its own front matter and a file that Tisty never wrote, which a mirror keeps without it and under a
/// header.
fn bed(record: Installed, ways: (bool, bool), (doc, file): (&str, &str)) -> Bed {
    let mut room = Room::new();
    let doc = room.writes(&format!("---\nplace: shore\n---\n{doc}"));
    let folder = room.folder("notes");
    room.gives("notes", &folder, &["out", "in"]);
    let at = folder.join("Trip.md");
    std::fs::write(&at, file).unwrap();
    let mut union = of_docs(&room, &[&doc], "Trip.md", ways);
    union["to"][0]["form"] = json!({ "as": "body", "head": HEAD });
    room.keeps(&record, union);
    room.book.keep(&room.now().1.mirrors()).unwrap();
    Bed { room, record, at }
}

fn headed(words: &str) -> String {
    format!("{HEAD}{words}")
}

impl Bed {
    fn review(&self) -> String {
        let looked = Looked::of(&self.room.session);
        let cards = self.room.asks(&self.record, |ground| {
            list::cards(&looked, ground, &self.record, &self.room.book).unwrap()
        });
        cards[0].review.clone().unwrap()
    }

    fn says(&self, who: &Installed, review: &str, reads: bool) -> Result<String, Refused> {
        let reads = |_: &str| reads;
        waiting(&self.room.session, who, review, (&reads, &|| false)).map_err(|one| one.why)
    }
}

#[test]
fn a_clash_is_compared_as_the_document_would_say_it() {
    let file = headed("# Trip\n\ntheirs\n");
    let bed = bed(holding(EVERY), (true, true), ("# Trip\n\nmine\n", &file));
    let says = bed.says(&bed.record, &bed.review(), true).unwrap();
    assert_eq!(says, "---\nplace: shore\n---\n# Trip\n\ntheirs\n");
}

#[test]
fn a_file_without_the_header_is_compared_too() {
    let bed = bed(
        holding(EVERY),
        (true, true),
        ("# Trip\n\nmine\n", "# Trip\r\n\r\ntheirs\r\n"),
    );
    let says = bed.says(&bed.record, &bed.review(), true).unwrap();
    assert_eq!(says, "---\nplace: shore\n---\n# Trip\n\ntheirs\n");
}

#[test]
fn nothing_of_a_document_goes_to_who_may_not_read_it() {
    let file = headed("# Trip\n\ntheirs\n");
    let bed = bed(holding(EVERY), (true, true), ("# Trip\n\nmine\n", &file));
    let says = bed.says(&bed.record, &bed.review(), false).unwrap();
    assert_eq!(says, "# Trip\n\ntheirs\n");
}

#[test]
fn the_keys_of_a_clash_are_covered() {
    let file = headed(&format!("# Trip\n\ntoken: {KEY}\n"));
    let bed = bed(holding(EVERY), (true, true), ("# Trip\n\nmine\n", &file));
    for reads in [true, false] {
        let says = bed.says(&bed.record, &bed.review(), reads).unwrap();
        assert!(says.contains("# Trip") && !says.contains(KEY), "{says}");
    }
}

#[test]
fn a_review_it_was_not_told_of_is_missing() {
    let file = headed("# Trip\n\ntheirs\n");
    let bed = bed(holding(EVERY), (true, true), ("# Trip\n\nmine\n", &file));
    let review = bed.review();
    let blind = holding(&["mirror.out", "docs.read"]);
    assert_eq!(bed.says(&blind, &review, true), Err(Refused::Missing));
    let other = bed.says(&bed.record, "o-nothing", true);
    assert_eq!(other, Err(Refused::Missing));

    std::fs::write(&bed.at, headed("# Trip\n\nmine\n")).unwrap();
    assert_eq!(bed.says(&bed.record, &review, true), Err(Refused::Missing));
}

#[test]
fn what_waits_to_go_out_is_nothing_to_compare() {
    let (mut room, record) = (Room::new(), holding(EVERY));
    let doc = room.writes("# Trip\n\nmine\n");
    let folder = room.folder("notes");
    room.gives("notes", &folder, &["out", "in"]);
    let mut union = of_docs(&room, &[&doc], "Trip.md", (true, false));
    union["first"] = json!(true);
    room.keeps(&record, union);
    room.book.keep(&room.now().1.mirrors()).unwrap();
    let at = folder.join("Trip.md");
    let bed = Bed { room, record, at };
    let says = bed.says(&bed.record, &bed.review(), true);
    assert_eq!(says, Err(Refused::Unfit));
}

#[test]
fn what_it_keeps_itself_is_compared_the_same_whatever_else_goes_there() {
    let says = |title: &str| {
        let mut room = Room::new();
        let own = ["mirror.out", "files.read", "store.own"];
        let record = holding(&own);
        let doc = room.doc(title);
        let folder = room.folder("notes");
        room.gives("notes", &folder, &["out", "in", "read"]);
        let union = of_docs(&room, &[&doc], "{title}.md", (true, false));
        room.keeps(&holding(&[EVERY, &own].concat()), union);
        room.stores("entry", "mine\n");
        let ways = json!({ "out": true, "back": false });
        let to = json!([{ "place": "notes", "at": "entry.md" }]);
        room.keeps_as(
            "own",
            &record,
            json!({ "of": {}, "own": ["entry"], "to": to, "ways": ways }),
        );
        room.book.keep(&room.now().1.mirrors()).unwrap();
        let at = folder.join("entry.md");
        std::fs::write(&at, "theirs\n").unwrap();
        let bed = Bed { room, record, at };
        let looked = Looked::of(&bed.room.session);
        let cards = bed.room.asks(&bed.record, |ground| {
            list::cards(&looked, ground, &bed.record, &bed.room.book).unwrap()
        });
        let mut reviews = cards.iter().filter(|one| one.mirror == "own");
        let review = reviews.find_map(|one| one.review.clone()).unwrap();
        bed.says(&bed.record, &review, false)
    };
    assert_eq!(says("Trip"), Ok("theirs\n".to_owned()));
    assert_eq!(says("entry"), says("Trip"));
}
