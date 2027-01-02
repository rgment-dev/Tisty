use serde_json::{Value, json};
use tisty_plugin::calls::Refused;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorMay, MirrorState, MirrorWay, MirrorWhy};

use super::*;
use crate::plugins::kept::mirrors::clashes::may_open;
use crate::plugins::kept::mirrors::here::tests::{
    EVERY, RUNS, Room, approves, holding, holding_as, of_docs,
};
use crate::plugins::kept::mirrors::list;
use crate::plugins::kept::mirrors::list::Looked;
use crate::plugins::kept::mirrors::naming::Yes;
use crate::plugins::running::mirrors::answering::{let_go, shown, whose_is};
use crate::plugins::running::mirrors::in_settings;
use tisty_plugin::record::Installed;

const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";
const HERE: &str = "one.example";

struct Bed {
    room: Room,
    record: Installed,
    doc: String,
}

/// A document that goes to those files, each of a place of its own, for a mirror that says so much more.
fn bed(record: Installed, uses: &[&str], words: &str, to: &[(&str, &str)], more: Value) -> Bed {
    let mut room = Room::new();
    let doc = room.writes(words);
    let folders: Vec<_> = to.iter().map(|(place, _)| room.folder(place)).collect();
    let given = to.iter().zip(&folders);
    let given: Vec<_> = given
        .map(|((place, _), at)| (*place, at.as_path(), uses))
        .collect();
    room.gives_all(&given);
    let mut union = of_docs(&room, &[&doc], "a.md", (true, false));
    let targets = to
        .iter()
        .map(|(place, at)| json!({ "place": place, "at": at }));
    union["to"] = targets.collect();
    for (key, value) in more.as_object().unwrap() {
        union[key] = value.clone();
    }
    room.keeps(&record, union);
    Bed { room, record, doc }
}

const TWO: &[(&str, &str)] = &[("notes", "Trip.md"), ("copy", "all/Trip.md")];
const ONE: &[(&str, &str)] = &[("notes", "Trip.md")];
const TRIP: &str = "# Trip\n\nmine\n";
const READS: &[&str] = &["out", "in", "read"];

fn first(to: &[(&str, &str)]) -> Bed {
    bed(holding(EVERY), READS, TRIP, to, json!({ "first": true }))
}

impl Bed {
    fn on<T>(&self, look: impl FnOnce(&Table<'_>) -> T) -> T {
        let looked = Looked::of(&self.room.session);
        let (book, records) = (&self.room.book, [self.record.clone()]);
        self.room.asks(&self.record, |ground| {
            let laid = ground.laid(&looked.state, &looked.here, book);
            look(&Table::of((&looked, ground, book), &records, &laid.due))
        })
    }

    fn cards(&self) -> Vec<MirrorCard> {
        let looked = Looked::of(&self.room.session);
        self.room.asks(&self.record, |ground| {
            list::cards(&looked, ground, &self.record, &self.room.book).unwrap()
        })
    }

    /// Why its only file stands so, which way it goes with a yes, and whether it names what to open.
    fn waits(&self) -> (MirrorWhy, Option<MirrorWay>, bool) {
        let cards = self.cards();
        let [end] = &cards[0].ends[..] else { panic!() };
        (end.why, end.asks, end.review.is_some())
    }

    fn told(&self) -> Vec<ClashTold> {
        self.on(|table| table.yeses(&self.id()))
    }

    fn id(&self) -> String {
        let (state, _) = self.room.now();
        let kept = state.docs.values().find(|one| one.file == self.doc);
        kept.unwrap().id.to_string()
    }

    fn shown(&self) -> YesShown {
        let [told] = &self.told()[..] else { panic!() };
        self.on(|table| table.yes_shown(&told.review, false))
            .unwrap()
    }

    fn says_yes(&self, shown: &YesShown) -> Answer<Chosen> {
        self.on(|table| table.let_go(&shown.review, &shown.print))
    }

    fn refused(&self, shown: &YesShown) -> &'static str {
        self.says_yes(shown).map(|_| ()).unwrap_err().code
    }

    /// The yes written down, and the round after it.
    fn agrees(&mut self) {
        let chosen = self.says_yes(&self.shown()).unwrap();
        for (one, told) in chosen.told {
            self.room.book.answer(one.spot(), told);
        }
        let record = self.record.clone();
        self.room.rounds(&record);
    }

    fn file(&self, name: &str) -> std::path::PathBuf {
        self.room.away.path().join(name)
    }

    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.file(name)).ok()
    }

    fn writes_over(&self, words: &str) {
        let (_, paths) = self.room.now();
        let at = tisty_core::docs::resolve(&paths.docs(), &self.doc).unwrap();
        std::fs::write(at, words).unwrap();
    }
}

#[test]
fn a_yes_to_a_piece_that_calls_a_script_names_it() {
    let record = holding_as(
        RUNS,
        &[EVERY, &["mirror.runnable", "processes.keep"]].concat(),
    );
    let name = approves(&Room::new().now().1, RUNS);
    let to = json!([{
        "place": "notes", "at": "s.json", "part": { "kind": "key", "at": "run" },
        "calls": [{ "instead": "{check}", "script": name }],
    }]);
    let uses = &["out", "runnable"];
    let bed = bed(record, uses, "\"{check}\"\n", ONE, json!({ "to": to }));
    bed.room.gives_as_well();
    approves(&bed.room.now().1, RUNS);
    let shown = bed.shown();
    let scripts: Vec<_> = shown.scripts.iter().collect();
    let [one] = scripts[..] else { panic!() };
    assert_eq!((one.name.as_str(), one.yes), (name, Yes::Holds));
}

#[test]
fn a_document_is_asked_about_once_for_all_the_files_that_would_say_the_same() {
    let mut bed = first(TWO);
    let shown = bed.shown();
    assert_eq!((shown.by.as_str(), shown.title.as_str()), ("One", "Trip"));
    assert_eq!((shown.asks, shown.new), (Asks::Out, true));
    let files: Vec<_> = shown.files.iter().map(|one| one.file.as_str()).collect();
    assert_eq!(files, ["Trip.md", "all/Trip.md"]);
    assert_eq!(shown.whys, ["first"]);
    assert!(shown.yes.may && shown.after && !shown.veiled);
    let lines = shown.looked.lines.iter();
    let lines: Vec<_> = lines.map(|one| (one.side, one.text.as_str())).collect();
    assert_eq!(lines, [("file", "# Trip"), ("file", ""), ("file", "mine")]);

    let chosen = bed.says_yes(&shown).unwrap();
    assert_eq!(chosen.told.len(), 2);
    assert_eq!(chosen.tells.as_deref(), Some(HERE));
    assert_eq!(bed.read("notes/Trip.md"), None, "saying it writes nothing");
    bed.agrees();
    for file in ["notes/Trip.md", "copy/all/Trip.md"] {
        assert_eq!(bed.read(file).as_deref(), Some(TRIP), "{file}");
    }
    assert_eq!(bed.told(), []);
}

#[test]
fn files_that_would_say_something_else_are_asked_about_apart() {
    let to = json!([
        { "place": "notes", "at": "Trip.md" },
        { "place": "copy", "at": "Trip.md", "form": { "head": "Kept by One.\n" } },
    ]);
    let bed = bed(
        holding(EVERY),
        READS,
        TRIP,
        TWO,
        json!({ "first": true, "to": to }),
    );
    let told = bed.told();
    assert_eq!(told.len(), 2);
    assert_ne!(told[0].review, told[1].review);
}

#[test]
fn a_yes_is_for_what_the_person_saw_and_for_nothing_else() {
    let bed = first(TWO);
    let shown = bed.shown();
    bed.writes_over("# Trip\n\nlater\n");
    assert_eq!(bed.refused(&shown), "reviewChanged");
    bed.writes_over(TRIP);
    assert!(bed.says_yes(&shown).is_ok());

    std::fs::write(bed.file("copy").join("all"), "in the way").unwrap();
    assert!(
        bed.says_yes(&shown).is_err(),
        "one of its files is another now"
    );
}

#[test]
fn one_that_is_paused_or_answered_meanwhile_is_there_to_say_yes_to_no_more() {
    let mut bed = first(ONE);
    let shown = bed.shown();
    bed.agrees();
    assert_eq!(bed.refused(&shown), "clashGone");
    let told = bed.on(|table| table.yes_shown("o-else", false).map(|_| ()));
    assert_eq!(told.unwrap_err().code, "clashGone");
}

#[test]
fn words_that_are_not_the_persons_and_a_mirror_that_always_asks_are_told_and_wait_each_time() {
    let mut bed = bed(
        holding(EVERY),
        READS,
        TRIP,
        ONE,
        json!({ "asks": { "out": true, "back": false } }),
    );
    assert_eq!(bed.shown().whys, ["asks"]);
    assert!(!bed.shown().after);
    bed.agrees();
    assert_eq!(bed.read("notes/Trip.md").as_deref(), Some(TRIP));

    // Written with nobody telling who did.
    bed.writes_over("# Trip\n\nof who knows\n");
    let shown = bed.shown();
    assert_eq!(shown.whys, ["others", "asks"]);
    assert!(!shown.new);
    let sides: Vec<_> = shown.looked.lines.iter().map(|one| one.side).collect();
    assert_eq!(sides, ["same", "same", "tisty", "file"]);
}

#[test]
fn what_changed_in_the_file_is_brought_in_with_a_yes_of_its_own() {
    let mut bed = bed(
        holding(EVERY),
        READS,
        TRIP,
        ONE,
        json!({ "ways": { "out": true, "back": true }, "asks": { "out": false, "back": true } }),
    );
    let record = bed.record.clone();
    bed.room.rounds(&record);
    std::fs::write(bed.file("notes/Trip.md"), "# Trip\n\ntheirs\n").unwrap();
    assert_eq!(bed.told()[0].asks, Asks::In);
    let shown = bed.shown();
    assert_eq!(
        (shown.asks, shown.whys.as_slice()),
        (Asks::In, &["asks"][..])
    );
    assert!(shown.yes.may && !shown.after && !shown.new);
    let chosen = bed.says_yes(&shown).unwrap();
    assert_eq!(chosen.told[0].1.keep, Side::File);

    std::fs::write(bed.file("notes/Trip.md"), "---\ndiary: on\n---\n\ntheirs\n").unwrap();
    let shown = bed.shown();
    assert!(!shown.yes.may && shown.yes.why.is_some());
    assert_eq!(bed.refused(&shown), "clashNotThat");
}

#[test]
fn the_lines_a_program_would_run_are_told_and_marked_whatever_the_length() {
    let head = "---\nname: x\nhooks: y\n---\n";
    let end = "Now: !`date`\n```!\nwhoami\n```\n";
    for many in [1, 2_000] {
        let words = format!("{head}{}{end}", "Words.\n".repeat(many));
        let bed = bed(holding(EVERY), READS, &words, ONE, json!({}));
        let shown = bed.shown();
        assert_eq!(shown.whys, ["runs"]);
        assert!(!shown.after);
        let runs = shown.runs.iter();
        let runs: Vec<_> = runs
            .map(|one| (one.kind, one.at, one.lines.len()))
            .collect();
        let after = 5 + many;
        let all = [
            ("header", 1, 4),
            ("line", after, 1),
            ("block", after + 1, 3),
        ];
        assert_eq!(runs, all);
        assert_eq!(shown.runs[1].lines, ["Now: !`date`"]);
        match shown.looked.lines.is_empty() {
            true => assert_eq!((many, shown.marks.len()), (2_000, 0)),
            false => assert_eq!(shown.marks, [0, 1, 2, 3, 5, 6, 7, 8]),
        }
    }
}

#[test]
fn a_file_that_is_run_by_its_name_says_so() {
    let record = holding(&[EVERY, &["mirror.runnable"]].concat());
    let uses = ["out", "read", "runnable"];
    let bed = bed(record, &uses, TRIP, &[("notes", "Trip.sh")], json!({}));
    let shown = bed.shown();
    assert_eq!(shown.whys, ["file"]);
    assert!(shown.runs.is_empty() && shown.yes.may && !shown.after);
}

#[test]
fn a_key_is_covered_in_all_that_is_shown_until_the_person_asks_to_see_it() {
    let words = format!("# Trip\n\nNow: !`login --token {KEY}`\ntoken: {KEY}\n");
    let bed = bed(holding(EVERY), READS, &words, ONE, json!({}));
    let shown = bed.shown();
    assert!(shown.veiled && !json!(shown).to_string().contains(KEY));
    let bared = bed
        .on(|table| table.yes_shown(&shown.review, true))
        .unwrap();
    assert!(!bared.veiled && bared.runs[0].lines[0].contains(KEY));
    assert_eq!(bared.print, shown.print, "it is the same question");
}

#[test]
fn what_waits_says_which_way_it_would_go() {
    let out = (MirrorWhy::First, Some(MirrorWay::Out), true);
    assert_eq!(first(ONE).waits(), out);

    let always =
        json!({ "ways": { "out": true, "back": true }, "asks": { "out": true, "back": true } });
    let mut bed = bed(holding(EVERY), READS, TRIP, ONE, always);
    let asks = |way| (MirrorWhy::Asks, Some(way), true);
    assert_eq!(bed.waits(), asks(MirrorWay::Out));
    bed.agrees();
    assert_eq!(bed.waits(), (MirrorWhy::InStep, None, false));
    std::fs::write(bed.file("notes/Trip.md"), "# Trip\n\ntheirs\n").unwrap();
    assert_eq!(bed.waits(), asks(MirrorWay::In));
    bed.writes_over("# Trip\n\nof who knows\n");
    assert_eq!(bed.waits(), (MirrorWhy::Both, None, true));
}

#[test]
fn who_may_know_what_the_file_says_is_told_that_it_waits_and_nobody_else() {
    let bed = first(ONE);
    let [card] = &bed.cards()[..] else { panic!() };
    assert_eq!(card.state, MirrorState::Waiting);
    assert!(card.may.contains(&MirrorMay::Review));
    assert_eq!(card.review, Some(bed.shown().review));
    let said = json!(card).to_string();
    assert!(!said.contains("mine") && !said.contains(&bed.shown().print));

    let blind = self::bed(
        holding(EVERY),
        &["out"],
        TRIP,
        ONE,
        json!({ "first": true }),
    );
    let [card] = &blind.cards()[..] else { panic!() };
    assert_eq!((card.state, &card.review), (MirrorState::Unknown, &None));
    assert_eq!(blind.waits(), (MirrorWhy::NoFiles, None, false));
    assert!(!card.may.contains(&MirrorMay::Review));
    let shown = blind.shown();
    assert_eq!(blind.says_yes(&shown).unwrap().tells, None);
}

#[test]
fn a_plugin_opens_what_its_list_told_it_of_and_a_document_tells_only_its_own() {
    let mut bed = first(ONE);
    let review = bed.shown().review;
    bed.room.book.keep(&bed.room.now().1.mirrors()).unwrap();
    let asked = serde_json::from_value(json!({ "review": review })).unwrap();
    let opens = |who: &Installed| may_open(&bed.room.session, who, &asked).map_err(|one| one.why);
    assert_eq!(opens(&bed.record), Ok(review.clone()));
    assert_eq!(
        opens(&holding(&["mirror.out", "docs.read"])),
        Err(Refused::Missing)
    );

    let other = bed.room.doc("Other");
    assert_eq!(bed.on(|table| table.told(&bed.doc)).len(), 1);
    assert_eq!(bed.on(|table| table.told(&other)), []);
}

#[test]
fn the_settings_name_every_file_that_waits_and_whose_it_is_and_each_opens() {
    let bed = first(TWO);
    bed.room.book.keep(&bed.room.now().1.mirrors()).unwrap();
    let session = &bed.room.session;
    let wanted = |_: &Looked| vec![bed.record.clone()];
    let told = in_settings::told_of(session, &bed.record, wanted).unwrap();
    assert_eq!((told[0].reviews.len(), told[0].decides), (2, true));
    for review in &told[0].reviews {
        assert_eq!(whose_is(session, wanted, review).unwrap(), HERE);
        assert!(shown(session, wanted, (review, false)).is_ok());
    }
    let gone = whose_is(session, wanted, "o-another").unwrap_err();
    assert_eq!(gone.code, "clashGone");
}

#[test]
fn a_yes_is_kept_on_the_disk_whole_and_a_late_one_is_not() {
    let bed = first(TWO);
    let shown = bed.shown();
    let home = bed.room.now().1.mirrors();
    bed.room.book.keep(&home).unwrap();
    let settles = |print: &str| {
        let wanted = |_: &Looked| vec![bed.record.clone()];
        let_go(&bed.room.session, wanted, (&shown.review, print))
    };
    let answers = || {
        let book = Looked::of(&bed.room.session).book().unwrap();
        let ats = bed.on(|table| {
            table
                .seen
                .iter()
                .map(|one| one.at.clone())
                .collect::<Vec<_>>()
        });
        ats.iter().filter(|at| book.answered(*at).is_some()).count()
    };
    assert_eq!(settles("another").unwrap_err().code, "reviewChanged");
    assert_eq!(answers(), 0);
    assert_eq!(settles(&shown.print).unwrap().as_deref(), Some(HERE));
    assert_eq!(answers(), 2);
}

#[test]
fn a_first_time_over_a_file_that_says_the_same_still_shows_all_that_goes_out() {
    for many in [1, 2_000] {
        let words = format!("# Trip\n\n{}", "mine\n".repeat(many));
        let bed = bed(holding(EVERY), READS, &words, ONE, json!({ "first": true }));
        std::fs::write(bed.file("notes/Trip.md"), &words).unwrap();
        let shown = bed.shown();
        assert!(shown.same && !shown.new && shown.after);
        let said = json!(shown.looked);
        match many {
            1 => assert_eq!(said["lines"][2], json!({ "side": "same", "text": "mine" })),
            _ => assert_eq!(said["long"]["comes"], json!(words.trim_end())),
        }
    }
}

#[test]
fn a_yes_that_opens_the_folders_of_one_mirror_says_so_though_another_asks_each_time() {
    let one = |whys: &[&'static str], after| Group {
        whose: None,
        waits: Waiting {
            keep: Side::Doc,
            was: None,
            will: TRIP.into(),
            runs: Vec::new(),
            whys: Vec::new(),
        },
        file: false,
        whys: whys.to_vec(),
        after,
        becomes: None,
        leaves: None,
        act: Act::Write,
        files: Vec::new(),
    };
    for (first, then) in [(true, false), (false, true)] {
        let (mut one, other) = (one(&["first"], first), one(&["asks"], then));
        assert!(one.alike(&other));
        one.joined(other);
        assert_eq!(
            (one.whys.as_slice(), one.after),
            (&["first", "asks"][..], true)
        );
    }
}

#[path = "yeses_gone_test.rs"]
mod gone;
