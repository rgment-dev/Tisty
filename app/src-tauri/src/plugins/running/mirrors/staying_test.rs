use tisty_core::api::sharing::veiled::{self, Hides, Seal};
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, holding_as, of_docs};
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

    fn seen<T>(&self, look: impl FnOnce(&Table<'_>) -> T) -> T {
        let looked = Looked::of(&self.room.session);
        let (book, records) = (&self.room.book, [self.record.clone()]);
        self.room.asks(&self.record, |ground| {
            let laid = ground.laid(&looked.state, &looked.here, book);
            look(&Table::of((&looked, ground, book), &records, &laid.due))
        })
    }

    fn told(&self, by: &Installed, only_gone: bool) -> Vec<(Spotted, Told)> {
        self.seen(|table| said(table, &whose(by), &[&self.at], only_gone))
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

#[test]
fn a_folder_left_to_what_was_there_is_written_no_more_until_it_may_be_again() {
    let mut bed = written();
    let folder = bed.at.parent().unwrap().to_owned();
    let parts = |bed: &Bed, by: &Installed, folder: &Path| {
        bed.seen(|table| going_to(table, &whose(by), folder))
    };
    assert!(parts(&bed, &bed.record, &folder.with_file_name("other")).is_empty());
    assert!(parts(&bed, &holding_as("two.example", EVERY), &folder).is_empty());

    let all = parts(&bed, &bed.record, &folder);
    assert_eq!(all.len(), 1);
    for (left, says) in [(true, "mine"), (false, "ours")] {
        paused(&mut bed.room.book, &all, left);
        let doc = bed.room.now().0.docs.values().next().unwrap().file.clone();
        bed.room.types(&doc, "# Trip\n\nours\n");
        bed.rounds();
        assert_eq!(bed.says(), format!("# Trip\n\n{says}\n"));
    }
}

#[test]
fn a_folder_goes_over_what_was_there_only_when_every_file_of_it_does() {
    let mut bed = written();
    let folder = bed.at.parent().unwrap().to_owned();
    let by = whose(&bed.record);
    let all = bed.seen(|table| going_to(table, &by, &folder));
    paused(&mut bed.room.book, &all, true);
    std::fs::write(&bed.at, "# Trip\n\ntheirs\n").unwrap();
    bed.rounds();
    let nobodys = folder.join("Nobodys.md");
    let over = |bed: &Bed, files: &[&Path]| {
        let told = bed.seen(|table| all_over(table, &by, &folder, files));
        told.map(|(parts, told)| (parts.len(), told.len()))
    };

    assert_eq!(over(&bed, &[&bed.at, &nobodys]), None);
    assert_eq!(over(&bed, &[&bed.at]), Some((1, 1)));

    let (parts, told) = bed
        .seen(|table| all_over(table, &by, &folder, &[&bed.at]))
        .unwrap();
    paused(&mut bed.room.book, &parts, false);
    for (one, said) in told {
        bed.room.book.answer(one.spot(), said);
    }
    bed.rounds();
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
}

#[test]
fn the_document_chosen_for_a_file_is_the_one_that_goes_in_it() {
    let mut bed = written();
    let other = bed.room.writes("# Boat\n");
    let record = bed.record.clone();
    let union = of_docs(&bed.room, &[&other], "Trip.md", (true, true));
    bed.room.keeps_as("boats", &record, union);
    bed.rounds();
    assert_eq!(bed.says(), "# Trip\n\nmine\n");
    let id = |file: &str| {
        let (state, _) = bed.room.now();
        let mut all = state.docs.values();
        all.find(|one| one.file == file).unwrap().id
    };

    let all = [(bed.at.clone(), id(&other))];
    let told = bed.seen(|table| over_others(table, &whose(&record), &all));
    assert_eq!(told.len(), 1);
    for (one, over) in told {
        assert_eq!(over.len(), 1);
        let over = over.iter().map(String::as_str);
        bed.room.book.choose(one.spot(), &one.doc, over);
    }

    bed.rounds();
    assert_eq!(bed.says(), "# Boat\n");
}
