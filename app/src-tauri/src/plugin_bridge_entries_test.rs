use std::collections::BTreeMap;

use serde_json::json;
use tisty_core::Op;
use tisty_core::event::{DeviceId, DocAdd, Event, Said};
use tisty_plugin::bridge::Method;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::plugin_bridge::answer;

const DECEMBER: &str = "# December\n\n## Saturday 26\n\nMine.\n\n> [!IDEA] 2026-12-26 10:11 · pink · right\n> Buy stamps\n\n**2026-12-26 11:30** · Helper\n\nDone.\n\n## Day 31\n\nLast.\n";

struct Room {
    tmp: tempfile::TempDir,
    state: State,
}

impl Room {
    fn new() -> Self {
        Self {
            tmp: tempfile::tempdir().unwrap(),
            state: State::default(),
        }
    }

    fn apply(&mut self, op: Op) {
        let when = "2026-12-01T00:00:00Z".parse().unwrap();
        self.state
            .apply(&Event::new(DeviceId("dev_a".into()), when, op));
    }

    fn kept(&mut self, body: &str, page_of: Option<Ulid>) -> (Ulid, String) {
        let id = Ulid::generate();
        let file = format!("pc-{}", self.state.docs.len() + 1);
        std::fs::write(self.tmp.path().join(format!("{file}.md")), body).unwrap();
        let d = DocAdd {
            file: file.clone(),
            order: "a0".into(),
            said: Some(Said::of(body)),
            page_of,
            ..DocAdd::default()
        };
        self.apply(Op::DocAdd { id, d });
        (id, file)
    }

    fn diary(&mut self, title: &str, body: &str) -> (Ulid, String) {
        let (book, _) = self.kept(&format!("---\ndiary: on\n---\n\n# {title}\n"), None);
        self.kept(body, Some(book))
    }

    fn ask(&self, by: &Installed, method: Method, args: Value) -> Result<Value, Refused> {
        answer(&self.state, self.tmp.path(), by, method, &args)
    }

    fn entries(&self, by: &Installed, file: &str) -> Result<Value, Refused> {
        self.ask(by, Method::DocsListEntries, json!({ "id": file }))
    }
}

fn holding(granted: &[(&str, Reach)]) -> Installed {
    let granted: Vec<Grant> = granted
        .iter()
        .map(|(id, reach)| Grant {
            id: (*id).to_owned(),
            required: false,
            reach: reach.clone(),
            within: None,
        })
        .collect();
    Installed {
        id: "pages".to_owned(),
        name: "Pages".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Listed,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn reader() -> Installed {
    holding(&[("docs.read", Reach::Everything)])
}

fn diarist() -> Installed {
    holding(&[("docs.private", Reach::Type("diary".to_owned()))])
}

// What came with 1.1 is only more beside what 1.0 promised.
fn as_in_the_first_api(mut said: Value) -> Value {
    for item in said["items"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("print");
        for piece in item["pieces"].as_array_mut().unwrap() {
            let piece = piece.as_object_mut().unwrap();
            piece.retain(|name, _| !["print", "title", "hue", "mark"].contains(&name.as_str()));
        }
    }
    said
}

#[test]
fn a_month_of_the_diary_comes_by_days_with_who_wrote_each_piece() {
    let mut room = Room::new();
    let (_, page) = room.diary("Diary 2026", DECEMBER);
    let said = as_in_the_first_api(room.entries(&diarist(), &page).unwrap());
    let text = |text: &str| json!({ "text": text, "cut": false });
    assert_eq!(
        said,
        json!({
            "items": [
                { "entry": "0", "heading": "Saturday 26", "level": 2, "day": "2026-12-26", "pieces": [
                    { "entry": "0.0", "kind": "words", "text": text("Mine."), "via": null, "at": null },
                    { "entry": "0.1", "kind": "note", "text": text("Buy stamps"), "via": null, "at": "2026-12-26 10:11" },
                    { "entry": "0.2", "kind": "signed", "text": text("**2026-12-26 11:30** · Helper\n\nDone."), "via": "Helper", "at": "2026-12-26 11:30" },
                ] },
                { "entry": "1", "heading": "Day 31", "level": 2, "day": "2026-12-31", "pieces": [
                    { "entry": "1.0", "kind": "words", "text": text("Last."), "via": null, "at": null },
                ] },
            ],
            "next": null,
            "print": print_of_text(DECEMBER),
        })
    );
}

#[test]
fn a_day_no_calendar_has_and_a_page_of_no_month_say_no_day() {
    let mut room = Room::new();
    let (_, february) = room.diary("Diary 2026", "# February\n\n## Day 28\n\n## Day 30\n");
    let (_, loose) = room.diary("Diary 2025", "# Loose\n\n## Day 28\n");
    let days = |file: &str| {
        let said = room.entries(&diarist(), file).unwrap();
        let items = said["items"].as_array().unwrap();
        let days = items.iter().map(|one| one["day"].clone());
        days.collect::<Vec<_>>()
    };
    assert_eq!(days(&february), [json!("2026-02-28"), Value::Null]);
    assert_eq!(days(&loose), [Value::Null]);
}

#[test]
fn it_reaches_what_reading_the_document_reaches_and_no_more() {
    let mut room = Room::new();
    let (_, page) = room.diary("Diary 2026", DECEMBER);
    let (_, plain) = room.kept("# Trip\n\n## Bus\n\nAt nine.\n", None);
    let (shut, locked) = room.kept("# Shut\n\nWords.\n", None);
    room.apply(Op::DocLock { id: shut });
    let locked_too = holding(&[
        ("docs.read", Reach::Everything),
        ("docs.locked", Reach::Everything),
    ]);
    let mut answered = 0;
    for by in [reader(), diarist(), locked_too, holding(&[])] {
        for file in [&page, &plain, &locked, &"gone".to_owned()] {
            let read = room.ask(&by, Method::DocsGet, json!({ "id": file }));
            let cut = room.entries(&by, file);
            assert_eq!(
                cut.as_ref().map(|one| &one["print"]).map_err(Clone::clone),
                read.as_ref().map(|one| &one["print"]).map_err(Clone::clone),
                "{file}"
            );
            answered += usize::from(cut.is_ok());
        }
    }
    assert_eq!(answered, 4);
    assert!(room.entries(&reader(), &page).is_err());
    assert!(room.entries(&diarist(), &plain).is_err());
}

#[test]
fn many_entries_come_two_hundred_at_a_time_and_go_on_where_they_stopped() {
    let mut room = Room::new();
    let body: String = (0..201)
        .map(|nth| format!("## H{nth}\n\nw{nth}\n\n"))
        .collect();
    let (_, file) = room.kept(&body, None);
    let first = room.entries(&reader(), &file).unwrap();
    assert_eq!(first["items"].as_array().unwrap().len(), 200);
    assert_eq!(first["next"], "200");
    let args = json!({ "id": file, "after": "200" });
    let rest = room.ask(&reader(), Method::DocsListEntries, args).unwrap();
    assert_eq!(rest["items"][0]["entry"], "200");
    assert_eq!(rest["items"][0]["heading"], "H200");
    assert_eq!(rest["next"], Value::Null);
    assert_eq!(rest["print"], first["print"]);
    let args = json!({ "id": file, "after": "201" });
    let past = room.ask(&reader(), Method::DocsListEntries, args).unwrap();
    assert_eq!((&past["items"], &past["next"]), (&json!([]), &Value::Null));
}

#[test]
fn words_past_what_fits_wait_for_the_next_page_and_an_entry_longer_than_all_of_it_is_cut() {
    let mut room = Room::new();
    let long = "b".repeat(101_000);
    let longer = "a".repeat(LONGEST_BODY + 5);
    let body = format!("## A\n\n{long}\n\n## B\n\n{long}\n\n## C\n\n{longer}\n\n> [!IDEA]\n> n\n");
    let (_, file) = room.kept(&body, None);
    let mut after = Value::Null;
    for (heading, next) in [("A", json!("1")), ("B", json!("2")), ("C", Value::Null)] {
        let mut args = json!({ "id": file });
        if !after.is_null() {
            args["after"] = after;
        }
        let said = room.ask(&reader(), Method::DocsListEntries, args).unwrap();
        assert_eq!(said["items"].as_array().unwrap().len(), 1);
        assert_eq!(said["items"][0]["heading"], heading);
        assert_eq!(said["next"], next);
        after = said["next"].clone();
        let pieces = &said["items"][0]["pieces"];
        let text = pieces[0]["text"]["text"].as_str().unwrap();
        if heading == "C" {
            assert_eq!(text.len(), LONGEST_BODY);
            assert_eq!(pieces[0]["text"]["cut"], true);
            assert_eq!(pieces[1]["text"], json!({ "text": "", "cut": true }));
        } else {
            assert_eq!(text, long);
            assert_eq!(pieces[0]["text"]["cut"], false);
        }
    }
}
