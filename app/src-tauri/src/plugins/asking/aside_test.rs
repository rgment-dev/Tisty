use serde_json::{Value, json};
use tisty_core::api::syncing::linked::Fault as Trouble;
use tisty_core::api::syncing::pieces::{Kind, Refused as Unfit};
use tisty_plugin::calls::Cause;
use tisty_plugin::record::Installed;

use super::*;
use crate::making_links::link;
use crate::plugins::door::pass::testing::{pass, passing};
use crate::plugins::kept::placed::standing::Linux;
use crate::plugins::kept::synced::whose;
use crate::wiring::places::Registered;

#[path = "aside/room_test.rs"]
pub mod room;

use room::{Room, holding};

pub const BOTH: &[&str] = &["mirror.obeyed", "mirror.runnable"];
pub const TOKEN: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";
pub const OTHER_TOKEN: &str = "ghp_FAKEotherTOKEN0987654321zyxwvuts";
pub const LIST: &str = "{\n  // mine\n  \"list\": [\n    \"a\",\n    \"mine\"\n  ]\n}\n";
pub const NOTES: &str = "\u{feff}head\r\nexport A=1\r\nexport B=2\r\ntail";

pub struct Desk {
    pub room: Room,
    pub at: PathBuf,
    pub record: Installed,
}

impl Desk {
    pub fn new() -> Self {
        let room = Room::new();
        let at = room.folder("notes");
        room.gives("notes", &at, &["obeyed", "runnable"]);
        Self {
            room,
            at,
            record: holding(BOTH),
        }
    }

    pub fn paths(&self) -> Paths {
        self.room.paths()
    }

    pub fn put(&self, name: &str, text: &str) -> PathBuf {
        let at = self.at.join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, text).unwrap();
        at
    }

    pub fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.at.join(name)).unwrap()
    }

    pub fn gives(&self, uses: &[&str]) {
        self.room.gives("notes", &self.at, uses);
    }

    pub fn work(&self, record: &Installed, wish: &Wish, inside: &str) -> Result<Worked, Refused> {
        let paths = self.paths();
        let given = placed(&passing(record), &paths.private(), "notes")?;
        let pass = &passing(record);
        self.room.on(|here| {
            let on = On {
                here,
                unasked: &|_| None,
            };
            let kept = (&paths, &self.room.book);
            worked_out(kept, pass, &on, &given, (wish, inside))
        })
    }

    fn sheet(&self, wish: Wish, inside: &str) -> Result<Sheet, Refused> {
        let (spot, change) = self.work(&self.record, &wish, inside)?.expect("asked");
        Ok(Sheet {
            ticket: "sheet-1".to_owned(),
            pass: Arc::new(passing(&self.record)),
            wish,
            spot,
            change,
        })
    }

    fn yes_while(&self, sheet: &Sheet, still: bool) -> Answer<Value> {
        let work = || self.work(&self.record, &sheet.wish, &sheet.spot.inside);
        agreed(&self.paths(), sheet, &work, &|| still)
    }

    fn yes(&self, sheet: &Sheet) -> Answer<Value> {
        self.yes_while(sheet, true)
    }

    fn stopped(&self, sheet: &Sheet, still: bool) -> String {
        let why = self.yes_while(sheet, still).unwrap_err();
        why.code.to_string()
    }

    pub fn takes(&self, inside: &str, wish: (Kind, &str, &str)) -> String {
        let sheet = self.sheet(out(wish.0, wish.1, wish.2), inside).unwrap();
        let told = self.yes(&sheet).unwrap();
        told["aside"].as_str().unwrap().to_owned()
    }

    pub fn shown(&self, inside: &str, text: &str) -> String {
        let key = VeilKey::here(&self.paths().private()).unwrap();
        covered_as_read(&key, (&self.record.id, "notes", inside), text)
    }

    pub fn records(&self) -> usize {
        std::fs::read_dir(self.paths().asides()).map_or(0, |all| {
            all.flatten()
                .filter(|one| one.path().extension().is_some_and(|one| one == "json"))
                .count()
        })
    }

    fn places(&self, at: &Path, real: &Path, kind: &str, more: Value) {
        let mut one = json!({
            "id": "notes", "title": "Notes", "kind": kind, "uses": ["obeyed", "runnable"],
            "at": at, "real": real,
        });
        if let Some(more) = more.as_object() {
            one.as_object_mut().unwrap().extend(more.clone());
        }
        let kept = self.paths().plugin_places();
        std::fs::write(
            kept.join(format!("{}.json", self.record.id)),
            json!([one]).to_string(),
        )
        .unwrap();
    }

    /// Records as Tisty keeps them, for more than it is worth taking out one by one.
    pub fn seeds(&self, many: usize, filler: &str) {
        let home = self.paths().asides();
        std::fs::create_dir_all(&home).unwrap();
        let root = PathBuf::from(written(&self.at.canonicalize().unwrap()));
        for nth in 0..many {
            let start = format!("export N{nth:03} ");
            let said: String = start
                .chars()
                .chain(filler.chars().cycle())
                .take(19_999)
                .chain(std::iter::once('x'))
                .collect();
            let id = format!("{nth:026}");
            let one = json!({
                "v": 1, "id": id, "whose": whose(&self.record), "place": "notes",
                "root": root, "at": root.join("big.md"),
                "piece": { "kind": "line", "at": "export" },
                "said": said, "when": "2026-12-01T10:00:00Z",
                "was": format!("{said}\n"), "after": "", "out": true,
            });
            std::fs::write(home.join(format!("{id}.json")), one.to_string()).unwrap();
        }
    }
}

pub fn out(kind: Kind, at: &str, says: &str) -> Wish {
    Wish::Out {
        piece: Piece {
            kind,
            at: at.to_owned(),
        },
        says: says.to_owned(),
    }
}

pub fn export(says: &str) -> Wish {
    out(Kind::Line, "export", says)
}

fn item(says: &str) -> Wish {
    out(Kind::Item, "list", says)
}

pub fn give(id: &str) -> Wish {
    Wish::Back { id: id.to_owned() }
}

fn long(lines: usize) -> String {
    let filler: String = (0..lines).map(|nth| format!("line {nth}\n")).collect();
    format!("{filler}export A=1\n{filler}")
}

#[test]
fn nothing_is_written_until_the_yes_and_then_every_other_byte_stays() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    assert_eq!(desk.file("a.md"), NOTES);
    assert_eq!(desk.records(), 0);

    let told = desk.yes(&sheet).unwrap();
    assert_eq!(told["answer"], "done");
    assert_eq!(desk.file("a.md"), NOTES.replace("export A=1\r\n", ""));
    let id = told["aside"].as_str().unwrap();
    let kept = aside::one(&desk.paths().asides(), id, &|_| true).unwrap();
    assert_eq!(kept.said, "export A=1");
    assert_eq!(kept.whose, whose(&desk.record));
}

#[test]
fn a_piece_goes_back_to_the_byte_only_on_a_yes() {
    let desk = Desk::new();
    desk.put("s.json", LIST);
    let id = desk.takes("s.json", (Kind::Item, "list", "\"mine\""));
    let without = desk.file("s.json");
    let sheet = desk.sheet(give(&id), "s.json").unwrap();
    assert_eq!(desk.file("s.json"), without);
    let told = desk.yes(&sheet).unwrap();
    assert_eq!(
        told,
        json!({
            "answer": "done", "things": [{ "place": "notes", "file": "s.json" }],
            "print": null, "review": null,
        })
    );
    assert_eq!(desk.file("s.json"), LIST);
    assert_eq!(desk.records(), 0);
}

#[test]
fn the_same_yes_twice_takes_the_piece_once() {
    let desk = Desk::new();
    desk.put("a.md", "export A=1\ntail\n");
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    desk.yes(&sheet).unwrap();
    assert_eq!(desk.stopped(&sheet, true), "pieceChanged");
    assert_eq!(desk.records(), 1);
    assert_eq!(desk.file("a.md"), "tail\n");
}

#[test]
fn a_yes_given_once_the_plugin_or_its_permission_is_gone_writes_nothing() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    assert_eq!(desk.stopped(&sheet, false), "stopped");
    assert_eq!(desk.file("a.md"), NOTES);
    assert_eq!(desk.records(), 0);
}

#[test]
fn a_yes_to_a_file_or_a_place_that_moved_writes_nothing() {
    let asked = |desk: &Desk| {
        desk.put("a.md", "export A=1\ntail\n");
        desk.sheet(export("export A=1"), "a.md").unwrap()
    };

    let desk = Desk::new();
    let sheet = asked(&desk);
    desk.put("a.md", "export A=1\ntail changed\n");
    assert_eq!(desk.stopped(&sheet, true), "pieceChanged");
    assert_eq!(desk.file("a.md"), "export A=1\ntail changed\n");

    let desk = Desk::new();
    let sheet = asked(&desk);
    std::fs::remove_file(desk.at.join("a.md")).unwrap();
    assert_eq!(desk.stopped(&sheet, true), "pieceAway");

    let desk = Desk::new();
    let sheet = asked(&desk);
    let other = desk.room.folder("other");
    std::fs::write(other.join("a.md"), "export A=1\ntail\n").unwrap();
    desk.room.gives("notes", &other, &["obeyed", "runnable"]);
    assert_eq!(
        desk.stopped(&sheet, true),
        "pieceChanged",
        "it leads elsewhere"
    );
    assert_eq!(desk.file("a.md"), "export A=1\ntail\n");

    let desk = Desk::new();
    let sheet = asked(&desk);
    desk.gives(&["read"]);
    assert_eq!(desk.stopped(&sheet, true), "pieceChanged");
    assert_eq!(desk.file("a.md"), "export A=1\ntail\n");
    assert_eq!(desk.records(), 0);
}

#[test]
fn a_change_far_from_the_piece_in_a_long_file_still_stops_the_yes() {
    let desk = Desk::new();
    let was = long(1_500);
    desk.put("a.md", &was);
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    let theirs = was.replacen("line 3\n", "line three\n", 1);
    desk.put("a.md", &theirs);
    assert_eq!(desk.stopped(&sheet, true), "pieceChanged");
    assert_eq!(desk.file("a.md"), theirs);
    assert_eq!(desk.records(), 0);
}

#[test]
fn the_file_is_untouched_when_the_words_cannot_be_kept_first() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    std::fs::write(desk.paths().asides(), "not a folder").unwrap();
    assert_eq!(desk.stopped(&sheet, true), "pieceUnwritten");
    assert_eq!(desk.file("a.md"), NOTES);
}

#[test]
fn a_write_that_fails_leaves_the_file_as_it_was_and_no_record_of_it() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    std::fs::create_dir_all(desk.paths().asides()).unwrap();
    std::fs::write(copies(&desk.paths()), "not a folder").unwrap();
    assert_eq!(desk.stopped(&sheet, true), "pieceUnwritten");
    assert_eq!(desk.file("a.md"), NOTES);
    assert_eq!(desk.records(), 0);
}

#[test]
fn a_way_back_that_fails_to_be_written_keeps_the_only_copy() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let id = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    let without = desk.file("a.md");
    let sheet = desk.sheet(give(&id), "a.md").unwrap();
    let before = copies(&desk.paths());
    std::fs::remove_dir_all(&before).unwrap();
    std::fs::write(&before, "not a folder").unwrap();
    assert_eq!(desk.stopped(&sheet, true), "pieceUnwritten");
    assert_eq!(desk.file("a.md"), without);
    let kept = aside::one(&desk.paths().asides(), &id, &|_| true).unwrap();
    assert_eq!(kept.said, "export A=1");
    std::fs::remove_file(&before).unwrap();
    desk.yes(&sheet).unwrap();
    assert_eq!(desk.file("a.md"), NOTES);
}

#[test]
fn disowning_a_plugin_drops_its_question_and_never_what_it_took_out() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    let sheet = desk.sheet(export("export B=2"), "a.md").unwrap();
    let asks = |plugin: &str, window: &str| (plugin.to_owned(), window.to_owned());
    let all = [
        asks("disowned.example", "main"),
        asks("disowned.example", "own"),
        asks("stays.example", "main"),
    ];
    for one in &all {
        waiting().insert(one.clone(), sheet.clone());
    }
    disown("disowned.example");
    assert!(!waiting().contains_key(&all[0]) && !waiting().contains_key(&all[1]));
    assert!(waiting().remove(&all[2]).is_some());
    assert_eq!(desk.records(), 1);
}

#[test]
fn one_answered_leaves_what_was_asked_since_and_what_another_window_asks() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let sheet = desk.sheet(export("export B=2"), "a.md").unwrap();
    let asks = |window: &str| ("answered.example".to_owned(), window.to_owned());
    let later = Sheet {
        ticket: "sheet-2".to_owned(),
        ..sheet.clone()
    };
    waiting().insert(asks("main"), later);
    waiting().insert(asks("own"), sheet);
    answered(&asks("main"), "sheet-1");
    assert!(waiting().contains_key(&asks("main")));
    answered(&asks("main"), "sheet-2");
    assert!(!waiting().contains_key(&asks("main")));
    assert!(waiting().remove(&asks("own")).is_some());
}

#[test]
fn what_runs_and_what_is_obeyed_each_take_their_permission_and_their_use() {
    for (inside, wish, permission, takes) in [
        ("s.json", item("\"mine\""), "mirror.runnable", "runnable"),
        ("a.txt", export("export A=1"), "mirror.runnable", "runnable"),
        (
            ".vscode/a.md",
            export("export A=1"),
            "mirror.runnable",
            "runnable",
        ),
        ("a.md", export("export A=1"), "mirror.obeyed", "obeyed"),
    ] {
        let desk = Desk::new();
        desk.put(
            inside,
            match inside.ends_with("json") {
                true => LIST,
                false => "export A=1\n",
            },
        );
        let other: Vec<&str> = BOTH
            .iter()
            .copied()
            .filter(|one| *one != permission)
            .collect();
        let told = desk.work(&holding(&other), &wish, inside);
        assert!(matches!(told, Err(Refused::Lacks(_))), "{inside}: {told:?}");
        let only = holding(&[permission]);
        for uses in [&["read"][..], &["out", "in"]] {
            desk.gives(uses);
            let told = desk.work(&only, &wish, inside);
            assert_eq!(told, Err(Refused::Unapproved), "{inside} {uses:?}");
        }
        desk.gives(&[takes]);
        assert!(desk.work(&only, &wish, inside).is_ok(), "{inside}");
    }
}

#[test]
fn a_place_that_moved_is_missing_or_was_never_given_is_not_written_in() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let wish = export("export A=1");
    let other = desk.room.folder("other").canonicalize().unwrap();
    std::fs::write(other.join("a.md"), NOTES).unwrap();
    desk.places(&desk.at, &other, "folder", json!({}));
    assert_eq!(
        desk.work(&desk.record, &wish, "a.md"),
        Err(Refused::Missing)
    );
    assert_eq!(desk.file("a.md"), NOTES);

    let gone = desk.at.join("gone");
    desk.places(&gone, &gone, "folder", json!({}));
    assert_eq!(
        desk.work(&desk.record, &wish, "a.md"),
        Err(Refused::Missing)
    );

    let file = desk.at.join("a.md").canonicalize().unwrap();
    desk.places(&desk.at.join("a.md"), &file, "files", json!({}));
    assert_eq!(
        desk.work(&desk.record, &wish, "a.md"),
        Err(Refused::Missing)
    );

    std::fs::remove_file(desk.paths().plugin_places().join("one.example.json")).unwrap();
    assert_eq!(
        desk.work(&desk.record, &wish, "a.md"),
        Err(Refused::Missing)
    );
    assert_eq!(desk.file("a.md"), NOTES);
}

#[test]
fn a_place_in_a_linux_that_is_off_is_not_looked_at() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let real = desk.at.canonicalize().unwrap();
    let distro = json!({ "distro": { "name": "Ubuntu", "id": "{one}" } });
    desk.places(&desk.at, &real, "folder", distro);
    let given = placed(&passing(&desk.record), &desk.paths().private(), "notes").unwrap();
    let registered = || {
        vec![Registered {
            name: "Ubuntu".to_owned(),
            uid: 1000,
            id: "{one}".to_owned(),
        }]
    };
    let linux = Linux {
        registered: &registered,
        running: &Vec::new,
        inside: &|_| None,
    };
    let env = |_: &str| None;
    let here = Here::with(desk.at.clone(), &env, &|_| false, linux);
    let on = On {
        here: &here,
        unasked: &|_| None,
    };
    let piece = Piece {
        kind: Kind::Line,
        at: "export".to_owned(),
    };
    let told = spot(&passing(&desk.record), &on, &given, (&piece, "a.md"));
    assert_eq!(told, Err(Refused::NotRunning));
}

#[test]
fn a_link_on_the_way_is_not_followed() {
    let desk = Desk::new();
    let outside = desk.room.folder("outside");
    std::fs::write(outside.join("a.md"), NOTES).unwrap();
    assert!(link(&outside, &desk.at.join("in")), "no link to follow");
    let told = desk.work(&desk.record, &export("export A=1"), "in/a.md");
    assert_eq!(told, Err(Refused::For(Cause::Link)));
    let theirs = std::fs::read_to_string(outside.join("a.md")).unwrap();
    assert_eq!(theirs, NOTES);
}

#[test]
fn files_of_keys_and_ways_out_of_the_place_are_shut() {
    let desk = Desk::new();
    let beside = desk.room.folder("notes").join("../secret.md");
    std::fs::write(&beside, "export A=1\n").unwrap();
    for (inside, why) in [
        (".ssh/a.md", Refused::Unfit),
        (".aws/credentials.txt", Refused::Unfit),
        ("../secret.md", Refused::For(Cause::Link)),
        ("own/../../secret.md", Refused::Unfit),
    ] {
        if !inside.contains("..") {
            desk.put(inside, "export A=1\n");
        }
        let told = desk.work(&desk.record, &export("export A=1"), inside);
        assert_eq!(told, Err(why), "{inside}");
    }
    assert_eq!(std::fs::read_to_string(&beside).unwrap(), "export A=1\n");
}

#[test]
fn an_item_that_connects_a_server_is_not_set_aside() {
    let desk = Desk::new();
    let was = "{\"mcpServers\": {\"a\": {\"command\": \"x\", \"args\": [\"-y\"]}}}\n";
    desk.put("s.json", was);
    let wish = out(Kind::Item, "mcpServers.a.args", "\"-y\"");
    assert_eq!(
        desk.work(&desk.record, &wish, "s.json"),
        Err(Refused::Unfit)
    );
    assert_eq!(desk.file("s.json"), was);
}

#[test]
fn a_line_of_a_file_a_mirror_wrote_is_refused() {
    let mut desk = Desk::new();
    desk.gives(&["out", "obeyed"]);
    let was = "# Trip\n";
    desk.room.mirrors(&desk.record, &desk.at, "Trip.md", was);
    let wish = out(Kind::Line, "#", "# Trip");
    assert_eq!(
        desk.work(&desk.record, &wish, "Trip.md"),
        Err(Refused::Unfit)
    );
    assert_eq!(desk.file("Trip.md"), was);
}

#[test]
fn a_piece_the_mirror_now_holds_is_refused_and_still_kept() {
    let mut desk = Desk::new();
    desk.gives(&["out", "obeyed"]);
    desk.put("Trip.md", "# Trip\nmine\n");
    let id = desk.takes("Trip.md", (Kind::Line, "#", "# Trip"));
    std::fs::remove_file(desk.at.join("Trip.md")).unwrap();
    let was = "# Trip\n";
    desk.room.mirrors(&desk.record, &desk.at, "Trip.md", was);
    assert_eq!(
        desk.work(&desk.record, &give(&id), "Trip.md"),
        Err(Refused::Unfit)
    );
    assert_eq!(desk.records(), 1);
    assert_eq!(desk.file("Trip.md"), was);
}

#[test]
fn a_piece_the_file_says_again_has_nothing_to_ask() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let id = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    desk.put("a.md", NOTES);
    assert_eq!(desk.work(&desk.record, &give(&id), "a.md"), Ok(None));
    assert_eq!(desk.file("a.md"), NOTES);
}

#[test]
fn what_came_from_one_file_goes_back_to_no_other_when_the_place_leads_elsewhere() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let id = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    let other = desk.room.folder("other");
    std::fs::write(other.join("a.md"), "theirs\n").unwrap();
    desk.room.gives("notes", &other, &["obeyed", "runnable"]);
    assert_eq!(
        desk.work(&desk.record, &give(&id), "a.md"),
        Err(Refused::Missing)
    );
    assert_eq!(desk.records(), 1);
}

#[test]
fn past_two_hundred_the_plugin_takes_no_more_out() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    desk.seeds(MOST_ASIDE - 1, "word ");
    let wish = export("export A=1");
    assert!(desk.work(&desk.record, &wish, "a.md").is_ok());
    desk.seeds(MOST_ASIDE, "word ");
    assert_eq!(desk.work(&desk.record, &wish, "a.md"), Err(Refused::Full));
    assert_eq!(desk.file("a.md"), NOTES);
}

fn holds_the_change(was: &str, now: &str) {
    let (shown_was, shown_now) = around(was, now);
    let whole = (0..=was.len()).any(|from| {
        let at =
            |text: &str, shown: &str| text.get(from..).is_some_and(|rest| rest.starts_with(shown));
        at(was, &shown_was)
            && at(now, &shown_now)
            && was.get(..from) == now.get(..from)
            && was[from + shown_was.len()..] == now[from + shown_now.len()..]
    });
    assert!(
        whole,
        "{was:?} to {now:?} shown as {shown_was:?} and {shown_now:?}"
    );
}

#[test]
fn what_is_shown_of_a_long_file_holds_the_whole_change() {
    let lines: Vec<String> = (0..300).map(|nth| format!("l{}\n", nth % 3)).collect();
    let was = lines.concat();
    for from in [0, 1, 39, 40, 41, 150, 298, 299] {
        for many in [1, 2, 90] {
            let to = (from + many).min(lines.len());
            let now = format!("{}{}", lines[..from].concat(), lines[to..].concat());
            holds_the_change(&was, &now);
            holds_the_change(&now, &was);
            holds_the_change(was.trim_end(), now.trim_end());
        }
    }
    let ends = format!("new\n{}new\n", lines[1..299].concat());
    holds_the_change(&was, &ends);
    holds_the_change(&was, &was);
    holds_the_change(&was, "");
}

#[test]
fn a_file_too_long_to_compare_still_shows_the_line_that_leaves() {
    let desk = Desk::new();
    desk.put("a.md", &long(1_500));
    let sheet = desk.sheet(export("export A=1"), "a.md").unwrap();
    let looked = seen("t", "asides", &sheet.spot.at, &sheet.change);
    let said = serde_json::to_value(&looked).unwrap();
    let gone: Vec<&Value> = said["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["side"] != "same")
        .collect();
    assert_eq!(gone, [&json!({ "side": "tisty", "text": "export A=1" })]);
}

#[test]
fn what_the_window_is_shown_has_the_names_it_reads() {
    let shown = Shown {
        sheet: "s".to_owned(),
        looked: None,
        done: Some(Value::Null),
    };
    let said = serde_json::to_value(shown).unwrap();
    assert_eq!(said, json!({ "sheet": "s", "looked": null, "done": null }));
}

#[test]
fn a_line_out_is_asked_as_asides_and_a_way_back_by_where_it_goes() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let taking = desk.sheet(export("export A=1"), "a.md").unwrap();
    assert_eq!(does(&taking.wish, &taking.change), "asides");
    let id = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    let back = desk.sheet(give(&id), "a.md").unwrap();
    assert_eq!(does(&back.wish, &back.change), "gives");
    desk.put("a.md", "all new\n");
    let elsewhere = desk.sheet(give(&id), "a.md").unwrap();
    assert_eq!(does(&elsewhere.wish, &elsewhere.change), "givesElsewhere");
}

#[test]
fn why_it_was_not_done_is_said_to_the_plugin_and_to_the_person() {
    for (why, plugin, person) in [
        (Why::Refused(Unfit::Gone), Refused::Changed, "pieceChanged"),
        (
            Why::Fault(Trouble::Changed),
            Refused::Changed,
            "pieceChanged",
        ),
        (Why::Kept, Refused::Unfit, "pieceUnfit"),
        (Why::NotText, Refused::For(Cause::NotText), "pieceChanged"),
        (Why::Away, Refused::Behind, "pieceAway"),
        (Why::NoPlace, Refused::Missing, "pieceAway"),
        (Why::Missing, Refused::Missing, "pieceAway"),
        (
            Why::Fault(Trouble::Linked),
            Refused::For(Cause::Link),
            "pieceChanged",
        ),
        (Why::Fault(Trouble::TooBig), Refused::Unfit, "pieceUnfit"),
        (Why::Unread, Refused::Failed, "pieceUnwritten"),
    ] {
        let told = refused(why.clone());
        assert_eq!(told, plugin, "{why:?}");
        assert_eq!(not_done(&told).code.to_string(), person, "{why:?}");
    }
    assert_eq!(not_done(&Refused::Full).code.to_string(), "pieceFull");
}

#[test]
fn a_yes_stands_on_the_permission_its_piece_takes_and_on_no_other() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let mut record = holding(&["files.watch", "mirror.obeyed", "mirror.runnable"]);
    let asked = pass(&record, "files.setAside");
    let given = placed(&asked, &desk.paths().private(), "notes").unwrap();
    desk.room.on(|here| {
        let on = On {
            here,
            unasked: &|_| None,
        };
        let kept = (&desk.paths(), &desk.room.book);
        let wish = export("export A=1");
        assert!(worked_out(kept, &asked, &on, &given, (&wish, "a.md")).is_ok());
    });
    let approved = Approved::default();
    let stands_without = |record: &mut Installed, gone: &str| {
        record.granted.retain(|one| one.id != gone);
        approved.open(record.clone());
        asked.stands(&approved)
    };
    assert!(stands_without(&mut record, "none"));
    assert!(stands_without(&mut record, "mirror.runnable"));
    assert!(!stands_without(&mut record, "mirror.obeyed"));
}

fn forgets(desk: &Desk, record: &Installed, id: &str) -> Result<Sheet, Refused> {
    let (spot, change) = losing(&desk.paths(), &passing(record), id)?;
    Ok(Sheet {
        ticket: "sheet-1".to_owned(),
        pass: Arc::new(passing(record)),
        wish: Wish::Forget { id: id.to_owned() },
        spot,
        change,
    })
}

fn forgotten(desk: &Desk, sheet: &Sheet, id: &str, still: bool) -> Answer<Value> {
    let work = || losing(&desk.paths(), &sheet.pass, id).map(Some);
    agreed(&desk.paths(), sheet, &work, &|| still)
}

#[test]
fn a_piece_is_let_go_only_on_a_yes_and_even_when_its_file_and_its_place_are_gone() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let id = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    std::fs::remove_dir_all(&desk.at).unwrap();
    std::fs::remove_dir_all(desk.paths().plugin_places()).unwrap();
    let sheet = forgets(&desk, &desk.record, &id).unwrap();
    assert_eq!(does(&sheet.wish, &sheet.change), "forgets");
    let stopped = forgotten(&desk, &sheet, &id, false).unwrap_err();
    assert_eq!(stopped.code.to_string(), "stopped");
    assert_eq!(desk.records(), 1);

    let told = forgotten(&desk, &sheet, &id, true).unwrap();
    assert_eq!(told["answer"], "done");
    assert_eq!(told["things"][0]["file"], "a.md");
    assert_eq!(desk.records(), 0);
    assert!(!desk.at.exists());
    assert!(forgotten(&desk, &sheet, &id, true).is_err());
}

#[test]
fn letting_a_piece_go_leaves_its_file_as_it_is_and_the_others_kept() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let first = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    let second = desk.takes("a.md", (Kind::Line, "export", "export B=2"));
    let without = desk.file("a.md");
    let sheet = forgets(&desk, &desk.record, &first).unwrap();
    forgotten(&desk, &sheet, &first, true).unwrap();
    assert_eq!(desk.file("a.md"), without);
    assert_eq!(desk.records(), 1);
    assert!(aside::one(&desk.paths().asides(), &second, &|_| true).is_ok());
}

#[test]
fn only_who_set_a_piece_aside_lets_it_go_and_with_the_permission_it_took() {
    let desk = Desk::new();
    desk.put("s.json", LIST);
    let id = desk.takes("s.json", (Kind::Item, "list", "\"mine\""));
    let mut other = desk.record.clone();
    other.id = "two.example".into();
    assert_eq!(forgets(&desk, &other, &id).err(), Some(Refused::Missing));
    let less = holding(&["mirror.obeyed"]);
    assert!(forgets(&desk, &less, &id).is_err());
    assert!(forgets(&desk, &holding(&["mirror.runnable"]), &id).is_ok());
}

#[test]
fn what_is_let_go_is_shown_whole_with_its_secret_covered() {
    let desk = Desk::new();
    let was = "env:\n  - name: DB_PASSWORD\n    value: Tr0ub4dor3xK\n";
    desk.put("a.md", was);
    let shown = desk.shown("a.md", was);
    let says = shown.lines().nth(2).unwrap().trim().to_owned();
    let id = desk.takes("a.md", (Kind::Line, "value", &says));
    let sheet = forgets(&desk, &desk.record, &id).unwrap();
    let looked = asked_to_lose("t", "forgets", &sheet.spot.at, &sheet.change.said).with_veils();
    let told = serde_json::to_value(&looked).unwrap();
    assert_eq!(told["lines"], json!([{ "side": "tisty", "text": says }]));
    assert!(!told.to_string().contains("Tr0ub4dor3xK"), "{told}");
}

#[test]
fn a_long_piece_let_go_is_shown_to_its_last_line() {
    let words = "one\n".repeat(5_000) + "last";
    let looked = asked_to_lose("t", "forgets", Path::new("a.md"), &words);
    let told = serde_json::to_value(&looked).unwrap();
    assert_eq!(told["cut"], false);
    let lines = told["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 5_001);
    assert_eq!(lines[5_000]["text"], "last");
}
