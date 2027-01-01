use tisty_core::api::sharing::veiled::{self, Hides, Seal};
use tisty_plugin::record::Installed;

use super::super::here::tests::{EVERY, Room, holding, holding_as, of_docs};
use super::*;
use crate::plugins::kept::synced::whose;

struct Bed {
    room: Room,
    record: Installed,
    at: PathBuf,
}

/// A document already written in its folder, beside another file that says nothing of it.
fn written() -> Bed {
    let mut room = Room::new();
    let doc = room.writes("# Trip\n\nmine\n");
    let folder = room.folder("notes");
    room.gives("notes", &folder, &["out", "in"]);
    let record = holding(EVERY);
    room.keeps(&record, of_docs(&room, &[&doc], "Trip.md", (true, true)));
    let mut bed = Bed {
        room,
        record,
        at: folder.join("Trip.md"),
    };
    bed.rounds();
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
    bed
}

impl Bed {
    fn rounds(&mut self) {
        let record = self.record.clone();
        self.room.rounds(&record);
    }

    fn says(&self) -> String {
        std::fs::read_to_string(&self.at).unwrap()
    }

    fn told(&self, by: &Installed, only_gone: bool) -> Vec<(Spotted, Told)> {
        let looked = Looked::of(&self.room.session);
        let (book, records) = (&self.room.book, [self.record.clone()]);
        self.room.asks(&self.record, |ground| {
            let laid = ground.laid(&looked.state, &looked.here, book);
            let table = Table::of((&looked, ground, book), &records, &laid.due);
            said(&table, &whose(by), &[&self.at], only_gone)
        })
    }

    /// How many files it was written down for.
    fn stays(&mut self, only_gone: bool) -> usize {
        let told = self.told(&self.record, only_gone);
        let many = told.len();
        for (one, said) in told {
            self.room.book.answer(one.spot(), said);
        }
        many
    }
}

#[test]
fn a_document_kept_over_what_somebody_wrote_in_its_file_is_written_by_the_next_round() {
    for back in [true, false] {
        let mut bed = written();
        let doc = bed.room.now().0.docs.values().next().unwrap().file.clone();
        let mut union = of_docs(&bed.room, &[&doc], "Trip.md", (true, back));
        union["asks"] = serde_json::json!({ "out": false, "back": back });
        let record = bed.record.clone();
        bed.room.keeps(&record, union);
        std::fs::write(&bed.at, "# Trip\n\ntheirs\n").unwrap();
        bed.rounds();
        assert_eq!(bed.says(), "# Trip\n\ntheirs\n", "nobody chose yet");

        assert_eq!(bed.stays(true), 0, "nobody took it away");
        assert_eq!(bed.stays(false), 1);

        bed.rounds();
        assert_eq!(bed.says(), "# Trip\n\nmine\n");
    }
}

#[test]
fn a_file_taken_away_is_written_again_once_it_is_asked_for() {
    let mut bed = written();
    std::fs::remove_file(&bed.at).unwrap();
    bed.rounds();
    assert!(!bed.at.exists());

    assert_eq!(bed.stays(true), 1);

    bed.rounds();
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
}

#[test]
fn a_folder_left_with_none_of_its_files_has_them_again_too() {
    let mut bed = written();
    let other = bed.room.writes("# Boat\n");
    let record = bed.record.clone();
    let union = of_docs(&bed.room, &[&other], "Boat.md", (true, true));
    bed.room.keeps_as("boats", &record, union);
    bed.rounds();
    let boat = bed.at.with_file_name("Boat.md");
    assert!(boat.exists());
    std::fs::remove_file(&boat).unwrap();
    std::fs::remove_file(&bed.at).unwrap();

    assert_eq!(bed.stays(true), 1);

    bed.rounds();
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
    assert!(!boat.exists(), "only what was asked for");
}

#[test]
fn nothing_is_told_of_a_file_that_waits_for_nobody_nor_of_what_another_plugin_keeps() {
    let bed = written();
    assert!(bed.told(&bed.record, false).is_empty());

    std::fs::remove_file(&bed.at).unwrap();
    assert!(
        bed.told(&holding_as("two.example", EVERY), false)
            .is_empty()
    );
}

#[test]
fn a_document_kept_over_a_file_it_could_never_take_in_is_written_too() {
    let key = "# Trip\n\nkey: ghp_1234567890abcdefghijklmnopqrstuvwx\n";
    let marked = veiled::veiled(key, Hides::Known, &Seal::new([0; 32], "x")).text;
    for theirs in [&b"# Trip\n\n\xff\xfe\n"[..], marked.as_bytes()] {
        let mut bed = written();
        std::fs::write(&bed.at, theirs).unwrap();
        bed.rounds();
        assert_eq!(std::fs::read(&bed.at).unwrap(), theirs);

        assert_eq!(bed.stays(false), 1);

        bed.rounds();
        assert_eq!(bed.says(), "# Trip\n\nmine\n");
    }
}

#[test]
fn what_was_told_and_not_written_yet_is_told_again_and_not_refused() {
    let mut bed = written();
    std::fs::write(&bed.at, "# Trip\n\ntheirs\n").unwrap();
    assert_eq!((bed.stays(false), bed.stays(false)), (1, 1));
    bed.rounds();
    assert_eq!(bed.says(), "# Trip\n\nmine\n");

    std::fs::remove_file(&bed.at).unwrap();
    assert_eq!((bed.stays(true), bed.stays(true)), (1, 1));
}
