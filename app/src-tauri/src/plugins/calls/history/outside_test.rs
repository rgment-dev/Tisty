use std::path::PathBuf;

use serde_json::{Value, json};
use tisty_core::api::syncing::linked;
use tisty_core::api::syncing::mirror::{Book, Finish};
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::family::testing::{Early, early};
use tisty_plugin::manifest::{Reach, Root};
use tisty_plugin::placed::{Placed, Places};
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;

use crate::plugins::door::pass::testing::passing;

use super::super::tests::{Page, Room, assistants, grant, holding, record, room};
use crate::plugins::kept::mirrors::clashes;
use crate::plugins::kept::placed::standing;

const READS: &[PlaceUse] = &[PlaceUse::Read];
const FILE: &str = "notes/style.txt";
const KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";

use super::*;

struct Lab {
    room: Room,
    outside: tempfile::TempDir,
    // The permissions of the mirrors wait for what else they open.
    _early: Early,
}

impl Lab {
    fn with(kind: PlaceKind, uses: &[PlaceUse]) -> Self {
        let lab = Self {
            room: room(),
            outside: tempfile::tempdir().unwrap(),
            _early: early(),
        };
        let folder = lab.outside.path().join("given");
        std::fs::create_dir(&folder).unwrap();
        let at = match kind {
            PlaceKind::Folder => folder,
            PlaceKind::Files => {
                std::fs::write(folder.join("one.txt"), "").unwrap();
                folder.join("one.txt")
            }
        };
        let mut all = Places::default();
        all.keep(Placed {
            id: "agents".to_owned(),
            title: "agents".to_owned(),
            kind,
            uses: uses.to_vec(),
            real: at.canonicalize().unwrap(),
            at,
            suggested: None,
            distro: None,
            endings: Vec::new(),
        });
        let kept = lab.room.paths().plugin_places();
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("scribe.json"), serde_json::to_vec(&all).unwrap()).unwrap();
        lab
    }

    fn new() -> Self {
        Self::with(PlaceKind::Folder, READS)
    }

    fn folder(&self) -> PathBuf {
        self.outside.path().join("given")
    }

    /// As a round of the mirrors says it: by where the place leads, said plainly.
    fn root_of(&self, file: &str) -> PathBuf {
        file.split('/').fold(self.root(), |at, step| at.join(step))
    }

    fn root(&self) -> PathBuf {
        PathBuf::from(standing::shown(&self.folder().canonicalize().unwrap()))
    }

    fn writes(&self, file: &str, says: &str) {
        let at = self.root_of(file);
        linked::write_over(&self.room.paths().mirrors(), &at, says.as_bytes(), None).unwrap();
    }

    /// A copy as a plugin names it.
    fn then(&self, n: &str) -> Value {
        self.named(FILE, n)
    }

    fn named(&self, file: &str, n: &str) -> Value {
        let (at, n) = (self.root_of(file), n.parse().unwrap());
        let key = VeilKey::here(&self.room.paths().private()).unwrap();
        let of = format!("scribe\0agents\0{file}");
        let bytes = linked::read_kept(&self.room.paths().mirrors(), &at, n).unwrap_or_default();
        let told = told_of(
            &key,
            &of,
            (file.rsplit('/').next().unwrap(), &bytes),
            &|| false,
        )
        .ok();
        let version = called(&key, &of, n, told.as_ref());
        json!({ "place": "agents", "file": file, "version": version })
    }

    fn call(&self, name: &str, args: Value) -> Result<Value, Fault> {
        self.room.call(&reader(), name, args)
    }

    fn no(&self, name: &str, args: Value) -> Refused {
        self.call(name, args).unwrap_err().why
    }

    fn copies(&self) -> Vec<Value> {
        let said = self
            .call("history.list", json!({ "of": now(FILE) }))
            .unwrap();
        said["items"].as_array().unwrap().clone()
    }
}

fn reader() -> Installed {
    holding(&["history.read", "history.restore", "files.read"])
}

fn now(file: &str) -> Value {
    json!({ "place": "agents", "file": file })
}

#[test]
fn a_file_of_a_place_has_the_copies_kept_each_time_it_was_written_over() {
    let lab = Lab::new();
    for says in ["one\n", "two\n", "three\n"] {
        lab.writes(FILE, says);
    }

    let copies = lab.copies();
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[1]["of"], lab.then("1"));
    assert_eq!(copies[1]["bytes"], 4);
    let got = lab
        .call("history.get", json!({ "of": copies[1]["of"] }))
        .unwrap();
    assert_eq!(got["text"], "one\n");

    let told = lab
        .call(
            "history.compare",
            json!({ "was": lab.then("1"), "now": now(FILE) }),
        )
        .unwrap();
    let changes: Vec<_> = told["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["text"])
        .collect();
    assert_eq!(changes, ["one", "three"]);
}

#[test]
fn nothing_told_of_a_file_says_where_it_is_or_a_key_it_holds() {
    let lab = Lab::new();
    lab.writes(FILE, &format!("uno\ntoken: {KEY}\n"));
    lab.writes(FILE, "uno\n");
    let calls = [
        ("history.list", json!({ "of": now(FILE) })),
        ("history.get", json!({ "of": lab.then("1") })),
        (
            "history.compare",
            json!({ "was": lab.then("1"), "now": now(FILE) }),
        ),
        (
            "history.compare",
            json!({ "was": { "text": "uno" }, "now": lab.then("1") }),
        ),
    ];
    let folder = standing::shown(&lab.folder().canonicalize().unwrap());
    for (name, args) in calls {
        let said = lab.call(name, args).unwrap().to_string();
        assert!(
            !said.contains(KEY) && !said.contains("ghp_"),
            "{name}: {said}"
        );
        assert!(
            !said.contains(&folder.replace('\\', "\\\\")),
            "{name}: {said}"
        );
    }
    let got = lab
        .call("history.get", json!({ "of": lab.then("1") }))
        .unwrap();
    assert_eq!(got["veiled"], 1);
}

#[test]
fn each_call_on_a_file_takes_its_own_permission_and_no_other() {
    for uses in [READS, &[PlaceUse::Out]] {
        let lab = Lab::with(PlaceKind::Folder, uses);
        lab.writes(FILE, "one\n");
        lab.writes(FILE, "two\n");
        let reads = holding(&["history.read"]);
        assert_eq!(lab.versions(&reads), ["1"]);
        let call = |who: &Installed, name, args| lab.room.call(who, name, args);
        let got = call(&reads, "history.get", json!({ "of": lab.then("1") }));
        assert_eq!(got.unwrap()["text"], "one\n");
        let between = json!({ "was": lab.then("1"), "now": { "text": "two\n" } });
        call(&reads, "history.compare", between).unwrap();

        let keeps = holding(&["history.keep"]);
        let said = call(&keeps, "history.keep", json!({ "of": now(FILE) })).unwrap();
        assert_eq!(said["things"], json!([now(FILE)]), "it is not told which");
        assert_eq!(lab.versions(&reads), ["2", "1"]);
    }
}

#[test]
fn who_only_keeps_a_file_is_not_told_whether_it_changed() {
    let (lab, folder) = Lab::written_from_some(READS);
    let whole = |id| grant(id, Reach::Everything);
    let narrow = grant("history.read", Reach::Folder(folder));
    let sees_some = record(
        "scribe",
        Provenance::Reviewed,
        vec![whole("history.keep"), narrow],
    );
    for who in [holding(&["history.keep"]), sees_some] {
        for name in ["a", "b"] {
            let args = json!({ "of": now(FILE), "name": name });
            let said = lab.room.call(&who, "history.keep", args).unwrap();
            assert_eq!(said["things"], json!([now(FILE)]), "{name}");
        }
    }
}

#[test]
fn what_a_file_says_now_takes_files_read_and_no_history() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    let args = json!({ "was": { "text": "one\n" }, "now": now(FILE) });
    let compare = |who: &Installed| lab.room.call(who, "history.compare", args.clone());

    compare(&holding(&["files.read"])).unwrap();
    let said = compare(&holding(&["history.read"])).unwrap_err();
    assert_eq!(said.data.unwrap()["lacks"]["permission"], "files.read");
}

#[test]
fn a_file_goes_back_with_its_own_permission_and_the_one_that_writes_it() {
    let lab = Lab::written_twice(&[PlaceUse::Out]);
    let alone = asks(&lab, &holding(&["history.restore"]), lab.then("1")).unwrap_err();
    assert_eq!(alone.data.unwrap()["lacks"]["permission"], "mirror.out");

    let who = holding(&["history.restore", "mirror.out"]);
    let looked = asks(&lab, &who, lab.then("1")).unwrap();
    let over = looked["ticket"].as_str().unwrap();
    says_yes(&lab, &who, lab.then("1"), over).unwrap();
    assert_eq!(lab.says(FILE), "one\n");
}

#[test]
fn a_history_held_to_a_folder_gives_only_the_copies_of_its_documents_when_it_reads_no_file() {
    let (lab, folder) = Lab::written_from_some(READS);
    let narrow = |id| grant(id, Reach::Folder(folder.clone()));
    let with = |held| record("scribe", Provenance::Reviewed, held);

    let held = with(vec![narrow("history.read")]);
    assert_eq!(lab.versions(&held), ["5", "2"]);
    let whole = grant("history.read", Reach::Everything);
    let by_reading = with(vec![whole, narrow("docs.read")]);
    assert_eq!(lab.versions(&by_reading), ["5", "2"]);
}

#[test]
fn a_copy_of_a_document_that_is_nowhere_any_more_takes_reading_the_file() {
    let lab = Lab::with(PlaceKind::Folder, WRITES);
    lab.writes(FILE, "one\n");
    lab.writes_from("two\n", &["gone.md"]);
    lab.writes_from("three\n", &[]);

    assert_eq!(lab.versions(&reader()), ["2", "1"]);
    assert_eq!(lab.versions(&holding(&["history.read"])), ["1"]);
}

#[test]
fn a_place_only_to_bring_from_takes_its_mirror() {
    let list = json!({ "of": now(FILE) });
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");

    let other = json!({ "of": { "place": "other", "file": FILE } });
    assert_eq!(lab.no("history.list", other), Refused::Missing);

    let writer = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    writer.writes(FILE, "one\n");
    writer.writes(FILE, "two\n");
    let said = writer.call("history.list", list).unwrap_err();
    assert_eq!(said.data.unwrap()["lacks"]["permission"], "mirror.in");
}

#[test]
fn what_keeps_keys_or_is_a_folder_has_no_history() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    for file in [".ssh/config", "auth.json", ".git-credentials"] {
        lab.writes(file, "one\n");
        lab.writes(file, "two\n");
        assert_eq!(
            lab.no("history.list", json!({ "of": now(file) })),
            Refused::Unfit,
            "{file}"
        );
    }
    let whole = json!({ "of": { "place": "agents" } });
    assert_eq!(lab.no("history.list", whole), Refused::Unfit);
}

#[test]
fn a_folder_that_is_away_gives_the_copies_and_nothing_of_the_file() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");
    let first = lab.then("1");
    std::fs::remove_dir_all(lab.folder()).unwrap();

    assert_eq!(lab.copies().len(), 1);
    let got = lab.call("history.get", json!({ "of": first })).unwrap();
    assert_eq!(got["text"], "one\n");
    let compared = json!({ "was": first, "now": now(FILE) });
    assert_eq!(lab.no("history.compare", compared), Refused::Missing);
    let never = json!({ "of": now("rules/never.txt") });
    assert_eq!(lab.no("history.list", never), Refused::Missing);
}

#[test]
fn a_file_thrown_away_still_has_its_copies_and_one_never_there_has_none() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");
    std::fs::remove_file(lab.folder().join(FILE)).unwrap();

    assert_eq!(lab.copies().len(), 1);
    let never = lab
        .call("history.list", json!({ "of": now("never.txt") }))
        .unwrap();
    assert_eq!(never["items"], json!([]));
}

#[test]
fn a_file_chosen_by_itself_is_named_by_its_place_alone() {
    let lab = Lab::with(PlaceKind::Files, READS);
    lab.writes("one.txt", "one\n");
    lab.writes("one.txt", "two\n");

    let alone = json!({ "of": { "place": "agents" } });
    let said = lab.call("history.list", alone).unwrap();
    // The first copy is of the empty file that was chosen.
    assert_eq!(said["items"].as_array().unwrap().len(), 2);
    let more = json!({ "of": now("one.txt") });
    assert_eq!(lab.no("history.list", more), Refused::Missing);
}

#[test]
fn a_file_behind_a_link_is_not_followed() {
    let lab = Lab::new();
    let elsewhere = lab.outside.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("style.txt"), "theirs\n").unwrap();
    if !crate::making_links::link(&elsewhere, &lab.folder().join("notes")) {
        return;
    }

    let said = lab.no("history.list", json!({ "of": now(FILE) }));
    assert_eq!(said.word(), "unfit");
}

#[test]
fn a_version_is_named_where_one_is_needed_and_nowhere_else() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    for (name, of) in [("history.list", lab.then("1")), ("history.get", now(FILE))] {
        assert_eq!(
            lab.no(name, json!({ "of": of })),
            Refused::Invalid,
            "{name}"
        );
    }
}

#[test]
fn copies_kept_under_other_capitals_are_found_only_where_the_system_tells_none_apart() {
    use crate::platform::{Current, Facts};
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    lab.writes(FILE, "two\n");

    let other = json!({ "of": now("Notes/Style.txt") });
    let said = lab.call("history.list", other).unwrap();

    let found = said["items"].as_array().unwrap().len();
    assert_eq!(found, usize::from(Current::NAMES_FOLD_CASE));
}

impl Lab {
    fn writes_from(&self, says: &str, docs: &[&str]) {
        let at = self.root_of(FILE);
        let docs = Some(docs.iter().map(|one| (*one).to_owned()).collect());
        let home = self.room.paths().mirrors();
        linked::write_from(&home, &at, says.as_bytes(), None, &docs).unwrap();
    }

    fn versions(&self, who: &Installed) -> Vec<String> {
        let said = self
            .room
            .call(who, "history.list", json!({ "of": now(FILE) }));
        let said = said.unwrap();
        let all = said["items"].as_array().unwrap().iter();
        let kept: Vec<String> = (1..=20).map(|n| n.to_string()).collect();
        let number = |of: &Value| kept.iter().find(|n| self.then(n) == *of).unwrap().clone();
        all.map(|one| number(&one["of"])).collect()
    }

    /// Its five first copies come from: nobody knows, the folder, elsewhere, both and the folder.
    fn written_from_some(uses: &[PlaceUse]) -> (Self, String) {
        let lab = Self::with(PlaceKind::Folder, uses);
        let folder = lab.room.folder("Work");
        let here = lab.room.page_in("# Here\n", Some(folder)).file;
        let there = lab.room.page_in("# There\n", None).file;
        lab.writes(FILE, "before\n");
        lab.writes_from("one\n", &[&here]);
        lab.writes_from("two\n", &[&there]);
        lab.writes_from("three\n", &[&here, &there]);
        lab.writes_from("four\n", &[&here]);
        lab.writes_from("five\n", &[&there]);
        (lab, folder.to_string())
    }
}

#[test]
fn a_permission_held_to_a_folder_gives_the_copies_that_came_from_its_documents() {
    let (lab, folder) = Lab::written_from_some(WRITES);
    let whole = |id| grant(id, Reach::Everything);
    let within = |id| Grant {
        within: Some(folder.clone()),
        ..whole(id)
    };
    let narrow = |id| grant(id, Reach::Folder(folder.clone()));
    let with = |held: [Grant; 2]| {
        let mut all = ["files.read", "docs.read", "mirror.out"]
            .map(whole)
            .to_vec();
        all.extend(held);
        record("scribe", Provenance::Reviewed, all)
    };

    for who in [
        with(["history.read", "history.restore"].map(narrow)),
        with(["history.read", "history.restore"].map(within)),
    ] {
        assert_eq!(lab.versions(&who), ["5", "2", "1"]);
        let get = |version| {
            lab.room
                .call(&who, "history.get", json!({ "of": lab.then(version) }))
        };
        assert_eq!(get("2").unwrap()["text"], "one\n");
        for hidden in ["3", "4", "6"] {
            assert_eq!(get(hidden).unwrap_err().why, Refused::Missing, "{hidden}");
            let back = asks(&lab, &who, lab.then(hidden)).unwrap_err();
            assert_eq!(back.why, Refused::Missing, "{hidden}");
        }
        asks(&lab, &who, lab.then("2")).unwrap();
    }
    assert_eq!(lab.versions(&reader()), ["5", "4", "3", "2", "1"]);
    let whole = holding(&["history.read", "files.read", "docs.read"]);
    assert_eq!(lab.versions(&whole), ["5", "4", "3", "2", "1"]);
}

#[test]
fn a_copy_gone_back_to_goes_on_coming_from_its_documents() {
    let (lab, folder) = Lab::written_from_some(WRITES);
    let back = holding(&[
        "history.read",
        "history.restore",
        "files.read",
        "docs.read",
        "mirror.out",
    ]);
    let looked = asks(&lab, &back, lab.then("2")).unwrap();
    says_yes(
        &lab,
        &back,
        lab.then("2"),
        looked["ticket"].as_str().unwrap(),
    )
    .unwrap();
    assert_eq!(lab.says(FILE), "one\n");

    let all = ["files.read", "docs.read"].map(|id| grant(id, Reach::Everything));
    let narrow = grant("history.read", Reach::Folder(folder));
    let who = record(
        "scribe",
        Provenance::Reviewed,
        all.into_iter().chain([narrow]).collect(),
    );
    assert_eq!(lab.versions(&who), ["5", "2", "1"]);
    lab.writes_from("six\n", &[]);
    assert_eq!(lab.versions(&who), ["7", "5", "2", "1"]);
}

impl Lab {
    /// As a round leaves it in its book, for a mirror of that plugin.
    fn keeps(&self, plugin: &str, place: &str, doc: &Page) {
        self.keeps_to(plugin, doc, json!({ "place": place, "at": FILE }));
    }

    /// The same, with fixed words above those of the document.
    fn keeps_under(&self, head: &str, doc: &Page) {
        let to = json!({ "place": "agents", "at": FILE, "form": { "head": head } });
        self.keeps_to("scribe", doc, to);
    }

    fn keeps_to(&self, plugin: &str, doc: &Page, to: Value) {
        let place = to["place"].as_str().unwrap().to_owned();
        self.leaves(plugin, &place, doc);
        let by = crate::plugins::kept::synced::whose(&record(plugin, Provenance::Reviewed, vec![]));
        let union = json!({
            "of": { "docs": [doc.id], "fields": {}, "kinds": [], "made_here": false },
            "to": [to],
            "ways": { "out": false, "back": true },
        });
        let union = serde_json::from_value(union).unwrap();
        let mut now = crate::held(&self.room.session);
        let (device, when) = (&now.config.device_id, jiff::Timestamp::now());
        let all = vec![("rules".to_owned(), Some(union))];
        let ops = now.state.mirroring(device, when, &by, all).unwrap();
        now.commit_all(ops).unwrap();
        let set = now.state.mirrors().find(|one| *one.whose == by).unwrap();
        let (name, said) = (set.name(), set.print());
        drop(now);
        let home = self.room.paths().mirrors();
        let mut book = Book::open(&home, &tisty_core::machine::here().unwrap()).unwrap();
        let yes = tisty_core::api::syncing::mirror::Grant {
            said,
            roots: [(place, self.root())].into(),
            ..Default::default()
        };
        book.grant(&name, Some(yes));
        book.keep(&home).unwrap();
    }

    /// The same, for a mirror that went away.
    fn leaves(&self, plugin: &str, place: &str, doc: &Page) {
        let at = self.root_of(FILE);
        let home = self.room.paths().mirrors();
        let mut book = Book::open(&home, &tisty_core::machine::here().unwrap()).unwrap();
        let from = format!("{plugin}/rules/{place}");
        book.known(
            &at,
            &doc.id.to_string(),
            &from,
            "a print",
            Finish::default(),
        );
        book.keep(&home).unwrap();
    }

    fn refuses(&self, who: &Installed) -> Refused {
        let said = self
            .room
            .call(who, "history.list", json!({ "of": now(FILE) }));
        said.unwrap_err().why
    }

    fn doc_in(&self, folder: &str) -> Page {
        let folder = folder.parse().unwrap();
        self.room.page_in("# Another\n", Some(folder))
    }
}

#[test]
fn who_brings_what_a_file_says_sees_the_copies_of_the_files_its_mirrors_keep() {
    let (lab, folder) = Lab::written_from_some(&[PlaceUse::In]);
    let who = holding(&["history.read", "mirror.in", "docs.read"]);
    let doc = lab.doc_in(&folder);
    assert!(lab.versions(&who).is_empty());
    lab.keeps("another", "agents", &doc);
    assert!(lab.versions(&who).is_empty(), "the mirror of another");
    lab.keeps("scribe", "elsewhere", &doc);
    assert!(lab.versions(&who).is_empty(), "a mirror of another place");

    lab.keeps("scribe", "agents", &doc);
    assert_eq!(lab.versions(&who), ["5", "4", "3", "2", "1"]);
    let mut narrow = who.clone();
    narrow.granted[2] = grant("docs.read", Reach::Folder(folder));
    assert_eq!(lab.versions(&narrow), ["5", "2", "1"]);
}

#[test]
fn what_the_older_permissions_turn_into_gives_the_copies_of_the_folder_of_agents_alone() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    let folder = assistants(&lab.room);
    let rule = lab.room.page_in("# Rule\n", Some(folder));
    let there = lab.room.page_in("# There\n", None);
    for (says, from) in [("one", &rule), ("two", &there), ("three", &rule)] {
        lab.writes_from(says, &[&from.file]);
    }
    let held = [
        grant("docs.read", Reach::Root(Root::Agents)),
        grant("history.read", Reach::Root(Root::Agents)),
        grant("mirror.in", Reach::Everything),
    ];
    let who = record("scribe", Provenance::Reviewed, held.to_vec());

    lab.keeps("scribe", "agents", &there);
    assert!(lab.versions(&who).is_empty());
    lab.keeps("scribe", "agents", &rule);
    assert_eq!(lab.versions(&who), ["1"]);
    let told = |version| {
        lab.room
            .call(&who, "history.get", json!({ "of": lab.then(version) }))
    };
    assert_eq!(told("1").unwrap()["text"], "one");
    assert_eq!(told("2").unwrap_err().why, Refused::Missing);
}

#[test]
fn who_brings_what_a_file_says_keeps_only_a_file_of_its_mirrors() {
    let (lab, folder) = Lab::written_from_some(&[PlaceUse::In]);
    let who = holding(&["history.read", "history.keep", "mirror.in", "docs.read"]);
    let keeps = |file: &str| {
        lab.room
            .call(&who, "history.keep", json!({ "of": now(file) }))
    };
    for file in [FILE, "rules/none.txt"] {
        assert_eq!(keeps(file).unwrap_err().why, Refused::Missing, "{file}");
    }
    lab.keeps("scribe", "agents", &lab.doc_in(&folder));
    assert_eq!(keeps(FILE).unwrap()["answer"], "done");
}

#[test]
fn a_name_somebody_else_gave_stays_though_its_copy_is_not_told_of() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    let folder = lab.room.folder("Work").to_string();
    let doc = lab.doc_in(&folder);
    lab.writes(FILE, "one\n");
    let named = lab.root_of(FILE);
    let home = lab.room.paths().mirrors();
    let there = lab.room.page_in("# There\n", None).file;
    let copy = linked::keep(&home, &named, b"one\n", Some(&Some([there].into()))).unwrap();
    linked::name(&home, &named, copy, "theirs").unwrap();
    linked::say_from(&home, &named, &Some([doc.file.clone()].into())).unwrap();
    lab.keeps("scribe", "agents", &doc);

    let mut who = holding(&["history.read", "history.keep", "mirror.in", "docs.read"]);
    who.granted[3] = grant("docs.read", Reach::Folder(folder));
    assert!(lab.versions(&who).is_empty());
    let args = json!({ "of": now(FILE), "name": "mine" });
    let said = lab.room.call(&who, "history.keep", args).unwrap_err();
    assert_eq!(said.why, Refused::Unfit);
    let kept = linked::kept(&home, &named);
    assert_eq!(kept[0].name.as_deref(), Some("theirs"));
}

#[test]
fn a_copy_of_a_document_that_is_gone_is_judged_as_it_was_or_as_the_file() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    let folder = lab.room.folder("Work").to_string();
    let doc = lab.doc_in(&folder);
    let [thrown, there] =
        [Some(folder.parse().unwrap()), None].map(|into| lab.room.page_in("# Thrown\n", into));
    for (says, from) in [
        ("one", "nobody-0001"),
        ("two", &thrown.file),
        ("three", &there.file),
        ("four", &doc.file),
    ] {
        lab.writes_from(says, &[from]);
    }
    lab.room.throw_out(&thrown);
    lab.room.throw_out(&there);
    let mut who = holding(&["history.read", "mirror.in", "docs.read"]);
    who.granted[2] = grant("docs.read", Reach::Folder(folder));

    assert!(lab.versions(&who).is_empty(), "no mirror of its keeps it");
    lab.keeps("scribe", "agents", &doc);
    assert_eq!(lab.versions(&who), ["2", "1"]);
}

#[test]
fn a_file_a_mirror_kept_once_is_no_longer_of_who_brings_what_it_says() {
    let (lab, folder) = Lab::written_from_some(&[PlaceUse::In]);
    let who = holding(&["history.read", "mirror.in", "docs.read"]);
    let doc = lab.doc_in(&folder);
    lab.leaves("scribe", "agents", &doc);
    assert!(lab.versions(&who).is_empty());
    lab.keeps("scribe", "agents", &doc);
    assert_eq!(lab.versions(&who), ["5", "4", "3", "2", "1"]);
}

#[test]
fn a_page_thrown_away_with_the_one_it_hung_from_is_judged_by_both() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::Read]);
    let mother = lab.room.page_in("---\ndiary: on\n---\n\nmine\n", None);
    let page = lab.room.page_in("# Page\n", None);
    lab.room.hang(&page, &mother);
    lab.writes_from("one", &[&page.file]);
    lab.writes_from("two", &[]);
    let who = holding(&["history.read", "files.read", "docs.read"]);
    assert!(lab.versions(&who).is_empty());
    lab.room.throw_out(&page);
    lab.room.throw_out(&mother);
    assert!(lab.versions(&who).is_empty());
}

#[test]
fn what_is_done_with_a_copy_stays_where_its_own_permission_reaches() {
    let (lab, folder) = Lab::written_from_some(WRITES);
    let all = [
        "history.keep",
        "history.restore",
        "files.read",
        "docs.read",
        "mirror.out",
    ];
    let does = |who: &Installed, version: &str| {
        let keeps = json!({ "of": lab.then(version) });
        let kept = lab.room.call(who, "history.keep", keeps);
        [kept, asks(&lab, who, lab.then(version))].map(|one| one.map(|_| ()).map_err(|one| one.why))
    };
    assert_eq!(does(&holding(&all), "2"), [Ok(()), Ok(())]);
    let mut narrow = holding(&all);
    narrow.granted[3] = grant("docs.read", Reach::Folder(folder));
    assert_eq!(does(&narrow, "3"), [Err(Refused::Missing); 2]);
    assert_eq!(does(&narrow, "2"), [Ok(()), Ok(())]);
}

#[test]
fn a_copy_of_a_document_locked_when_it_was_thrown_away_is_for_who_may_see_what_is_locked() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    let folder = lab.room.folder("Work").to_string();
    let doc = lab.doc_in(&folder);
    let locked = lab.room.page_in("# Locked\n", None);
    lab.writes_from("one", &[&locked.file]);
    lab.writes_from("two", &[&doc.file]);
    lab.keeps("scribe", "agents", &doc);
    lab.room.lock(&locked);
    lab.room.throw_out(&locked);

    let mut may = vec!["history.read", "mirror.in", "docs.read"];
    assert!(lab.versions(&holding(&may)).is_empty());
    may.push("docs.locked");
    assert_eq!(lab.versions(&holding(&may)), ["1"]);
}

#[test]
fn who_reads_the_file_is_told_of_the_copies_of_nobody_knows_whom() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::Read]);
    let folder = lab.room.folder("Work").to_string();
    let doc = lab.doc_in(&folder);
    lab.writes(FILE, "one");
    lab.writes_from("two", &["nobody-0001"]);
    lab.writes_from("three", &[&doc.file]);
    let mut reads = holding(&["history.read", "files.read", "docs.read"]);
    reads.granted[0] = grant("history.read", Reach::Folder(folder));
    assert_eq!(lab.versions(&reads), ["2", "1"]);

    reads.granted.remove(1);
    assert_eq!(lab.versions(&reads), ["3"; 0]);
}

#[test]
fn copies_of_a_place_only_to_bring_from_take_mirror_in() {
    let (lab, folder) = Lab::written_from_some(&[PlaceUse::In]);
    lab.keeps("scribe", "agents", &lab.doc_in(&folder));
    assert_eq!(lab.refuses(&reader()), Refused::Denied);
    let neither = holding(&["history.read", "docs.read"]);
    assert_eq!(lab.refuses(&neither), Refused::Denied);
    let no_history = holding(&["mirror.in", "docs.read"]);
    assert_eq!(lab.refuses(&no_history), Refused::Denied);
}

#[test]
fn what_a_file_said_before_any_document_is_told_of_with_what_its_mirror_keeps() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    let folder = lab.room.folder("Work").to_string();
    let doc = lab.doc_in(&folder);
    let there = lab.room.page_in("# There\n", None);
    lab.writes_from("before\n", &[]);
    lab.writes_from("one\n", &[&doc.file]);
    lab.writes_from("two\n", &[&doc.file]);
    let mut who = holding(&["history.read", "mirror.in", "docs.read"]);
    who.granted[0] = grant("history.read", Reach::Folder(folder));

    lab.keeps("scribe", "agents", &there);
    assert!(lab.versions(&who).is_empty(), "kept from out of the folder");
    lab.keeps("scribe", "agents", &doc);
    assert_eq!(lab.versions(&who), ["2", "1"]);
    let args = json!({ "of": now(FILE) });
    let said = lab.room.call(&who, "history.list", args).unwrap();
    let first: Vec<_> = said["items"].as_array().unwrap().iter().collect();
    assert_eq!(
        (&first[0]["first"], &first[1]["first"]),
        (&json!(false), &json!(true))
    );
}

#[test]
fn a_file_chosen_for_this_time_is_compared_and_has_no_copies() {
    let lab = Lab::new();
    lab.writes(FILE, "one\n");
    let mut chosen = Places::default();
    let kept = std::fs::read(lab.room.paths().plugin_places().join("scribe.json")).unwrap();
    let all: Places = serde_json::from_slice(&kept).unwrap();
    chosen.keep(Placed {
        id: "picked".to_owned(),
        ..all.get("agents").unwrap().clone()
    });
    let who = holding(&["history.read", "files.read", "files.pick"]);
    let for_once = || chosen.clone();
    let pass = passing(&who);
    let mut past = lab.room.past(&pass);
    past.for_once = &for_once;

    let of = json!({ "place": "picked", "file": FILE });
    let args = json!({ "was": { "text": "one\n" }, "now": of });
    let told = past.answered("history.compare", &args).unwrap();
    assert_eq!(told["items"][0]["change"], "same");
    let said = past.answered("history.list", &json!({ "of": of }));
    assert_eq!(said.unwrap_err().why, Refused::Missing);
}

#[test]
fn the_header_of_tisty_is_no_difference() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::Read, PlaceUse::In]);
    let who = holding(&["history.read", "files.read", "mirror.in", "docs.read"]);
    let doc = lab.room.page_in("# Style\n\nshort\n", None);
    lab.writes(FILE, "> Kept by another.\n\n# Style\n\nlong\n");
    lab.writes(FILE, "> Kept by another.\n\n# Style\n\nshort\n");
    let changes = |was: Value, now: Value| {
        let args = json!({ "was": was, "now": now });
        let told = lab.room.call(&who, "history.compare", args).unwrap();
        let all = told["items"].as_array().unwrap().iter();
        all.filter(|one| one["change"] != "same")
            .map(|one| one["text"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let kept = json!({ "doc": doc.file });
    assert_eq!(changes(kept.clone(), now(FILE)), ["> Kept by another.\n"]);

    lab.keeps_under("> Kept by another.\n\n", &doc);
    assert!(changes(kept.clone(), now(FILE)).is_empty());
    assert!(changes(now(FILE), kept.clone()).is_empty());
    let then = lab.then("1");
    assert_eq!(changes(then, kept), ["long", "short"]);

    let another = lab.room.page_in("# Style\n\nshort\n", None);
    let another = json!({ "doc": another.file });
    assert_eq!(changes(another, now(FILE)), ["> Kept by another.\n"]);
}

#[test]
fn what_waits_in_a_mirror_is_compared_by_its_review() {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::In]);
    let who = holding(&["mirror.in", "docs.read"]);
    let doc = lab.room.page_in("# Style\n\nshort\n", None);
    lab.writes(FILE, "> Kept by another.\n\n# Style\n\nlong\n");
    lab.keeps_under("> Kept by another.\n\n", &doc);
    let (from, id) = ("scribe/rules/agents", doc.id.to_string());
    let review = clashes::named_by(from, &id, &lab.root_of(FILE), None);
    let args = json!({ "was": { "doc": doc.file }, "now": { "review": review } });
    let told = lab.room.call(&who, "history.compare", args).unwrap();
    let texts: Vec<_> = told["items"].as_array().unwrap().iter().collect();
    let texts: Vec<_> = texts
        .iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["# Style\n", "short", "long"]);
}

const WRITES: &[PlaceUse] = &[PlaceUse::Read, PlaceUse::Out];

fn writer() -> Installed {
    holding(&[
        "history.read",
        "history.keep",
        "history.restore",
        "files.read",
        "mirror.out",
    ])
}

fn asks(lab: &Lab, who: &Installed, of: Value) -> Result<Value, Fault> {
    lab.room.call(who, "history.restore", json!({ "of": of }))
}

fn says_yes(lab: &Lab, who: &Installed, of: Value, over: &str) -> Result<Value, Refused> {
    let asked = tisty_plugin::calls::read(&json!({ "of": of })).unwrap();
    let pass = passing(who);
    let past = lab.room.past(&pass);
    let (settled, stirred) = past.restored(&asked, over).map_err(|fault| fault.why)?;
    assert!(stirred.is_none());
    Ok(serde_json::to_value(settled).unwrap())
}

impl Lab {
    fn written_twice(uses: &[PlaceUse]) -> Self {
        let lab = Self::with(PlaceKind::Folder, uses);
        lab.writes(FILE, "one\n");
        lab.writes(FILE, "two\n");
        lab
    }

    fn says(&self, file: &str) -> String {
        std::fs::read_to_string(self.folder().join(file)).unwrap()
    }
}

#[test]
fn going_back_to_a_copy_is_shown_first_and_keeps_what_the_file_said() {
    let lab = Lab::written_twice(WRITES);

    let looked = asks(&lab, &writer(), lab.then("1")).unwrap();
    assert_eq!(
        (&looked["kind"], &looked["does"]),
        (&json!("ask"), &json!("restores"))
    );
    assert!(looked["at"].as_str().unwrap().ends_with("style.txt"));
    assert_eq!(lab.says(FILE), "two\n");

    let over = looked["ticket"].as_str().unwrap();
    let said = says_yes(&lab, &writer(), lab.then("1"), over).unwrap();
    assert_eq!(said["answer"], "done");
    assert_eq!(said["things"], json!([now(FILE)]));
    assert_eq!(lab.says(FILE), "one\n");
    let kept = lab
        .call("history.get", json!({ "of": lab.then("2") }))
        .unwrap();
    assert_eq!(kept["text"], "two\n");
}

#[test]
fn a_file_that_changed_after_it_was_shown_is_not_written_over() {
    let lab = Lab::written_twice(WRITES);
    let looked = asks(&lab, &writer(), lab.then("1")).unwrap();
    std::fs::write(lab.folder().join(FILE), "mine\n").unwrap();

    let over = looked["ticket"].as_str().unwrap();
    let said = says_yes(&lab, &writer(), lab.then("1"), over);
    assert_eq!(said.unwrap_err(), Refused::Changed);
    assert_eq!(lab.says(FILE), "mine\n");
}

#[test]
fn a_file_that_is_gone_comes_back_and_one_that_says_it_already_asks_nothing() {
    let lab = Lab::written_twice(WRITES);
    std::fs::remove_file(lab.folder().join(FILE)).unwrap();

    let looked = asks(&lab, &writer(), lab.then("1")).unwrap();
    says_yes(
        &lab,
        &writer(),
        lab.then("1"),
        looked["ticket"].as_str().unwrap(),
    )
    .unwrap();
    assert_eq!(lab.says(FILE), "one\n");

    let said = asks(&lab, &writer(), lab.then("1")).unwrap();
    assert_eq!(said["said"]["answer"], "done", "{said}");
}

#[test]
fn going_back_takes_a_place_given_to_write_in_and_its_permission() {
    let only_read = Lab::written_twice(READS);
    let said = asks(&only_read, &writer(), only_read.then("1")).unwrap_err();
    assert_eq!(said.why, Refused::Unapproved);

    let lab = Lab::written_twice(WRITES);
    let said = asks(&lab, &reader(), lab.then("1")).unwrap_err();
    assert_eq!(said.data.unwrap()["lacks"]["permission"], "mirror.out");
    let over = asks(&lab, &writer(), lab.then("1")).unwrap()["ticket"].clone();
    let said = says_yes(&lab, &reader(), lab.then("1"), over.as_str().unwrap());
    assert_eq!(said.unwrap_err(), Refused::Denied);
    assert_eq!(lab.says(FILE), "two\n");
}

#[test]
fn what_another_program_obeys_or_runs_takes_a_yes_of_its_own() {
    for (file, permission, takes) in [
        ("AGENTS.md", "mirror.obeyed", PlaceUse::Obeyed),
        (
            ".git/hooks/pre-commit",
            "mirror.runnable",
            PlaceUse::Runnable,
        ),
        ("pom.xml", "mirror.runnable", PlaceUse::Runnable),
    ] {
        let lab = |uses: &[PlaceUse]| {
            let lab = Lab::with(PlaceKind::Folder, uses);
            lab.writes(file, "one\n");
            lab.writes(file, "two\n");
            lab
        };
        let asked = |lab: Lab, who: &Installed| asks(&lab, who, lab.named(file, "1"));
        let said = asked(lab(WRITES), &writer()).unwrap_err();
        assert_eq!(said.data.unwrap()["lacks"]["permission"], permission);

        let all = [
            "history.restore",
            "history.read",
            "files.read",
            "mirror.out",
        ];
        let who = holding(&[&all[..], &[permission]].concat());
        let said = asked(lab(WRITES), &who).unwrap_err();
        assert_eq!(said.why, Refused::Unapproved, "{file}");
        let given = lab(&[PlaceUse::Read, PlaceUse::Out, takes]);
        assert_eq!(asked(given, &who).unwrap()["kind"], "ask", "{file}");
    }
}

#[test]
fn a_key_is_covered_on_both_sides_of_what_the_person_is_shown() {
    let lab = Lab::with(PlaceKind::Folder, WRITES);
    let other = KEY.replace('1', "9");
    for key in [KEY, other.as_str()] {
        lab.writes(FILE, &format!("uno\ntoken: {key}\n"));
    }

    let looked = asks(&lab, &writer(), lab.then("1")).unwrap();
    let said = looked.to_string();
    assert!(!said.contains(KEY) && !said.contains(&other), "{said}");
    assert_eq!(looked["veiled"], true);
}

#[test]
fn going_back_is_of_words_alone_and_of_a_place_that_opens() {
    let lab = Lab::written_twice(WRITES);
    let first = lab.then("1");
    std::fs::write(lab.folder().join(FILE), [0, 159, 146, 150, 0, 1]).unwrap();
    let said = asks(&lab, &writer(), first.clone()).unwrap_err();
    assert_eq!(said.why, Refused::Unfit);

    std::fs::remove_dir_all(lab.folder()).unwrap();
    let said = asks(&lab, &writer(), first).unwrap_err();
    assert_eq!(said.why, Refused::Missing);
}

#[test]
fn a_version_of_a_file_is_kept_now_and_named_once() {
    let lab = Lab::written_twice(READS);
    let keeps = |args: Value| lab.room.call(&writer(), "history.keep", args);

    let said = keeps(json!({ "of": now(FILE), "name": "Before" })).unwrap();
    assert_eq!(said["things"], json!([lab.then("2")]));
    keeps(json!({ "of": lab.then("2"), "name": "Before" })).unwrap();
    let other = keeps(json!({ "of": lab.then("2"), "name": "Mine" }));
    assert_eq!(other.unwrap_err().why, Refused::Unfit);
    let always = keeps(json!({ "of": now(FILE), "when": "always" }));
    assert_eq!(always.unwrap_err().why, Refused::Unfit);
    let said = lab
        .room
        .call(&reader(), "history.keep", json!({ "of": now(FILE) }));
    assert_eq!(said.unwrap_err().why, Refused::Denied);
}

#[test]
fn the_versions_of_a_file_with_a_name_are_so_many() {
    let lab = Lab::with(PlaceKind::Folder, READS);
    let keeps = |nth: usize| {
        lab.writes(FILE, &format!("line {nth}\n"));
        let args = json!({ "of": now(FILE), "name": format!("one {nth}") });
        lab.room.call(&writer(), "history.keep", args)
    };
    for nth in 0..linked::KEPT_AT_MOST {
        keeps(nth).unwrap();
    }
    assert_eq!(keeps(linked::KEPT_AT_MOST).unwrap_err().why, Refused::Full);
}

/// Neither fits inside an id, which is made of hexadecimal digits.
const RIGHT: &str = "zq-4821";
const WRONG: &str = "zq-4822";

/// All that a plugin is told once it writes a file with a guess of the key it had, and has it kept.
fn told_after_guessing(guess: &str) -> String {
    let lab = Lab::with(PlaceKind::Folder, &[PlaceUse::Read, PlaceUse::Out]);
    let says = |pin: &str| format!("uno\npassword: {pin}\ndos\n");
    lab.writes(FILE, "first\n");
    lab.writes(FILE, &says(RIGHT));
    lab.writes(FILE, "between\n");
    let had = lab.copies()[0]["of"].clone();
    std::fs::write(lab.root_of(FILE), says(guess)).unwrap();

    let who = writer();
    let ok = |name: &str, args: Value| lab.room.call(&who, name, args).unwrap();
    let kept = ok("history.keep", json!({ "of": now(FILE) }));
    let copy = kept["things"][0].clone();
    assert_eq!(copy, had);
    let named = ok("history.keep", json!({ "of": copy, "name": "mine" }));
    let mut listed = ok("history.list", json!({ "of": now(FILE) }));
    let at = listed["items"][0]["at"].clone();
    for one in listed["items"].as_array_mut().unwrap() {
        one["at"] = Value::Null;
    }
    let mut got = ok("history.get", json!({ "of": copy }));
    got["text"] = json!(unnumbered(got["text"].as_str().unwrap()));
    let compared = ok("history.compare", json!({ "was": had, "now": now(FILE) }));
    assert_eq!(compared["items"].as_array().unwrap().len(), 1, "{compared}");
    assert_eq!(compared["veiled"], 1, "{compared}");
    std::fs::write(lab.root_of(FILE), "after\n").unwrap();
    ok("history.keep", json!({ "of": now(FILE) }));
    let later = ok("history.list", json!({ "of": now(FILE) }));
    let last = later["items"].as_array().unwrap().last().unwrap();
    assert_eq!(later["items"][1]["at"], at);
    let said = json!([named, listed, got, compared, last["bytes"], later["next"]]).to_string();
    assert!(!said.contains(RIGHT) && !said.contains(guess), "{said}");
    let key = |of: &Value| of["version"].as_str().unwrap().to_owned();
    let mut said = said.replace(&key(&had), "had");
    said = said.replace(&key(&last["of"]), "first");
    said.replace(got["print"].as_str().unwrap(), "print")
}

#[test]
fn nothing_of_a_file_tells_whether_its_key_was_guessed() {
    assert_eq!(told_after_guessing(RIGHT), told_after_guessing(WRONG));
}
