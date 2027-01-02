use serde_json::json;
use tisty_core::Op;
use tisty_core::event::{DocAdd, Filed, FolderAdd, Said};
use tisty_plugin::record::Installed;
use ulid::Ulid;

use super::*;
use crate::housed::Housed;
use crate::plugins::door::bridge::call_until;

struct Room {
    session: Housed<Mutex<Session>>,
}

fn room() -> Room {
    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Mutex::new(Session::at(paths).unwrap())
    });
    Room { session }
}

impl Room {
    fn made(&self, bodies: &[&str], under: DocAdd) -> Vec<(Ulid, String)> {
        let mut now = held(&self.session);
        let mut ops = Vec::new();
        let mut made = Vec::new();
        for (nth, body) in bodies.iter().enumerate() {
            let one =
                tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, body).unwrap();
            let id = Ulid::from_parts(1_700_000_000_000 + (now.state.docs.len() + nth) as u64, 7);
            let at = 1_700_000_000 + (now.state.docs.len() + nth) as i64;
            let at = Some(jiff::Timestamp::from_second(at).unwrap());
            let d = DocAdd {
                file: one.id.clone(),
                order: one.id.clone(),
                made: at,
                wrote: at,
                said: Some(Said::of(body)),
                ..under.clone()
            };
            ops.push(Op::DocAdd { id, d });
            made.push((id, one.id));
        }
        now.commit_all(ops).unwrap();
        made
    }

    fn doc(&self, body: &str) -> String {
        self.made(&[body], DocAdd::default()).remove(0).1
    }

    fn page(&self, body: &str, up: Ulid) -> String {
        let under = DocAdd {
            page_of: Some(up),
            ..DocAdd::default()
        };
        self.made(&[body], under).remove(0).1
    }

    fn folder(&self) -> Ulid {
        self.folder_in(None)
    }

    fn folder_in(&self, parent: Option<Ulid>) -> Ulid {
        let id = Ulid::generate();
        let d = FolderAdd {
            name: "Trips".into(),
            order: "a0".into(),
            parent,
            icon: None,
            color: None,
            computer: None,
        };
        held(&self.session).commit(Op::FolderAdd { id, d }).unwrap();
        id
    }

    fn asks(&self, who: &Installed, method: Method, args: Value) -> Result<Value, Fault> {
        call_until(&self.session, who, method, &args, &|| false)
    }

    fn lists(&self, args: Value) -> Value {
        self.asks(&reader(), Method::DocsList, args).unwrap()
    }

    fn finds(&self, args: Value) -> Vec<String> {
        ids(
            &self.asks(&reader(), Method::DocsSearch, args).unwrap(),
            "items",
        )
    }
}

fn plugin(id: &str, api: &str, reach: &Value) -> Installed {
    let held = json!([{ "id": "docs.read", "required": false, "reach": reach }]);
    let record = json!({
        "id": id, "name": "Kanban", "version": "1.0.0", "api": api,
        "print": "abc", "provenance": "loose", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn reader() -> Installed {
    plugin("kanban-board", "1.1.0", &json!("everything"))
}

fn ids(said: &Value, held: &str) -> Vec<String> {
    let all = said[held].as_array().unwrap().iter();
    all.map(|one| one["id"].as_str().unwrap().to_owned())
        .collect()
}

const DRAFT: &str = "---\nstatus: draft\ndays: 3\n---\n\n---\nname: trip\n---\n\n# Trip\n";

#[test]
fn a_list_says_of_each_header_what_reading_the_document_says() {
    let room = room();
    let both = room.doc(DRAFT);
    let bare = room.doc("# Bare\n");

    let listed = room.lists(json!({ "fields": true }));

    for (nth, id) in [&both, &bare].into_iter().enumerate() {
        let read = room.asks(&reader(), Method::DocsGet, json!({ "id": id }));
        let read = read.unwrap();
        let one = &listed["items"][nth];
        assert_eq!(one["id"], json!(id));
        assert_eq!(one["fields"], read["fields"]);
        assert_eq!(one["wordsFields"], read["wordsFields"]);
    }
    assert_eq!(listed["items"][0]["fields"]["status"], "draft");
    assert_eq!(listed["items"][0]["wordsFields"]["name"], "trip");
    assert_eq!(room.lists(json!({}))["items"][0]["fields"], Value::Null);
}

#[test]
fn a_filter_lets_in_what_meets_it_and_names_apart_what_nobody_can_tell() {
    let room = room();
    let draft = room.doc(DRAFT);
    room.doc("---\nstatus: done\n---\n\n# Done\n");
    let lost = room.doc("---\nstatus: draft\n---\n\n# Lost\n");
    let docs = held(&room.session).paths.docs();
    std::fs::remove_file(docs.join(format!("{lost}.md"))).unwrap();

    let said = room.lists(json!({ "every": { "fields": { "status": "draft" } } }));

    assert_eq!(ids(&said, "items"), [draft]);
    assert_eq!(said["apart"], json!([{ "id": lost, "why": "unread" }]));
}

#[test]
fn every_document_comes_once_whichever_page_it_is_on() {
    let room = room();
    let (up, _) = room.made(&["# Book\n"], DocAdd::default()).remove(0);
    let bodies = vec!["---\nstatus: draft\n---\n\n# Page\n"; MOST_ITEMS + 3];
    let under = DocAdd {
        page_of: Some(up),
        ..DocAdd::default()
    };
    let made: Vec<String> = room
        .made(&bodies, under)
        .into_iter()
        .map(|(_, file)| file)
        .collect();
    let book = held(&room.session).state.docs[&up].file.clone();
    let every = json!({ "parent": book, "fields": { "status": "draft" } });

    let first = room.lists(json!({ "every": every }));
    let rest = room.lists(json!({ "every": every, "after": first["next"] }));

    assert_eq!(ids(&first, "items").len(), MOST_ITEMS);
    assert_eq!(rest["next"], Value::Null);
    assert_eq!([ids(&first, "items"), ids(&rest, "items")].concat(), made);
}

fn positions(said: &Value) -> Vec<u64> {
    let all = said["items"].as_array().unwrap().iter();
    all.map(|one| one["position"].as_u64().unwrap()).collect()
}

fn put(room: &Room, orders: &[&str], under: &DocAdd) {
    let made = room.made(&vec!["# Trip\n"; orders.len()], under.clone());
    let ops = made.into_iter().zip(orders).map(|((id, _), order)| {
        let order = Some((*order).to_owned());
        Op::DocMove {
            id,
            d: Filed {
                order,
                ..Filed::default()
            },
        }
    });
    held(&room.session).commit_all(ops.collect()).unwrap();
}

#[test]
fn each_document_says_where_the_person_left_it_whatever_the_list_leaves_out() {
    let room = room();
    put(&room, &["c", "a", "b", "b"], &DocAdd::default());

    let all = room.lists(json!({}));
    let after = json!({ "after": key_at(&room, 1) });

    assert_eq!(positions(&all), [3, 0, 1, 2]);
    assert_eq!(positions(&room.lists(after)), [1, 2]);
}

#[test]
fn a_position_counts_nothing_the_plugin_may_not_read() {
    let room = room();
    let folder = room.folder();
    let inside = DocAdd {
        folder: Some(folder),
        ..DocAdd::default()
    };
    put(&room, &["a", "c"], &DocAdd::default());
    put(&room, &["d", "b"], &inside);
    let reach = json!({ "folder": folder.to_string() });
    let narrow = plugin("kanban-board", "1.1.0", &reach);

    let said = room.asks(&narrow, Method::DocsList, json!({})).unwrap();

    assert_eq!(positions(&said), [1, 0]);
}

fn key_at(room: &Room, nth: usize) -> String {
    let now = held(&room.session);
    now.state.docs.keys().nth(nth).unwrap().to_string()
}

#[test]
fn what_is_out_of_reach_is_neither_told_nor_a_way_to_ask() {
    let room = room();
    let folder = room.folder();
    let (up, book) = room.made(&["# Secret trip\n"], DocAdd::default()).remove(0);
    let page = room.page("# Rome\n", up);
    let inside = DocAdd {
        folder: Some(folder),
        ..DocAdd::default()
    };
    let seen = room.made(&["# Rome too\n"], inside).remove(0).1;
    let narrow = plugin(
        "kanban-board",
        "1.1.0",
        &json!({ "folder": folder.to_string() }),
    );
    let asks = |method, args| room.asks(&narrow, method, args).unwrap();

    let pages = json!({ "every": { "parent": book } });
    assert_eq!(
        ids(&asks(Method::DocsList, pages.clone()), "items"),
        [""; 0]
    );
    assert_eq!(
        ids(&asks(Method::DocsList, json!({})), "items"),
        std::slice::from_ref(&seen)
    );
    let titles = |query: &str| json!({ "query": query, "in": "titles" });
    assert_eq!(
        ids(&asks(Method::DocsSearch, titles("rome")), "items"),
        [seen]
    );
    assert_eq!(
        ids(&asks(Method::DocsSearch, titles("secret")), "items"),
        [""; 0]
    );
    assert_eq!(ids(&room.lists(pages), "items"), [page]);
}

#[test]
fn a_folder_above_those_it_reads_is_answered_as_one_that_is_not_there() {
    let room = room();
    let above = room.folder();
    let its = room.folder_in(Some(above));
    let below = room.folder_in(Some(its));
    let within = |folder: Ulid| DocAdd {
        folder: Some(folder),
        ..DocAdd::default()
    };
    room.made(&["# Beside\n"], within(above));
    let mine = room.made(&["# Trip\n"], within(its)).remove(0).1;
    let deep = room.made(&["# Trip to Lima\n"], within(below)).remove(0).1;
    let who = plugin(
        "kanban-board",
        "1.1.0",
        &json!({ "folder": its.to_string() }),
    );

    let asks = |folder: Ulid| {
        let at = json!(folder.to_string());
        [
            (Method::DocsList, json!({ "folder": at })),
            (Method::DocsList, json!({ "every": { "folder": at } })),
            (
                Method::DocsSearch,
                json!({ "query": "trip", "every": { "folder": at } }),
            ),
            (
                Method::DocsSearch,
                json!({ "query": "trip", "in": "titles", "every": { "folder": at } }),
            ),
        ]
        .map(|(method, args)| room.asks(&who, method, args).unwrap())
    };
    assert_eq!(asks(above), asks(Ulid::generate()));
    for said in asks(above) {
        assert_eq!(said["items"], json!([]));
    }
    for said in asks(its) {
        let mut all = ids(&said, "items");
        all.sort();
        let mut both = [mine.clone(), deep.clone()];
        both.sort();
        assert_eq!(all, both);
    }
    for said in asks(below) {
        assert_eq!(ids(&said, "items"), std::slice::from_ref(&deep));
    }
}

#[test]
fn titles_go_from_the_closest_to_the_one_only_the_document_above_names() {
    let room = room();
    let body = "---\nlang: es\n---\n\n# Trip to Rome\n";
    let (up, book) = room.made(&[body], DocAdd::default()).remove(0);
    let page = room.page("# Hotels\n", up);
    let exact = room.doc("# Rome\n");
    let inner = room.doc("# Food of Rome\n");
    let opens = room.doc("# Rome by night\n");
    room.doc("# Paris\n\nNothing like rome.\n");

    let found = room.finds(json!({ "query": "rome", "in": "titles" }));
    assert_eq!(
        found,
        [exact, opens.clone(), inner, book.clone(), page.clone()]
    );

    let args = json!({ "query": "hotels rome", "in": "titles" });
    let said = room.asks(&reader(), Method::DocsSearch, args).unwrap();
    assert_eq!(ids(&said, "items"), [page]);
    let above = json!({ "id": book, "title": "Trip to Rome", "language": "es" });
    assert_eq!(said["items"][0]["above"], above);
}

#[test]
fn a_blank_search_of_titles_gives_what_changed_last_and_never_waits_its_turn() {
    let room = room();
    room.doc("# First\n");
    let second = room.doc("# Second\n");
    let third = room.doc("# Third\n");

    for _ in 0..40 {
        let found = room.finds(json!({ "query": " ", "in": "titles", "limit": 2 }));
        assert_eq!(found, [third.clone(), second.clone()]);
    }
}

#[test]
fn a_search_of_words_keeps_to_the_filter() {
    let room = room();
    let draft = room.doc("---\nstatus: draft\n---\n\n# One\n\nA harbour.\n");
    room.doc("---\nstatus: done\n---\n\n# Two\n\nA harbour.\n");
    let who = plugin("harbour-board", "1.1.0", &json!("everything"));

    let args = json!({ "query": "harbour", "every": { "fields": { "status": "draft" } } });
    let said = room.asks(&who, Method::DocsSearch, args).unwrap();

    assert_eq!(ids(&said, "items"), [draft]);
    assert_eq!(said["items"][0]["line"], "A harbour.");
    assert_eq!(said["items"][0]["above"], Value::Null);
}

#[test]
fn a_plugin_made_for_1_0_is_answered_as_it_was_and_refused_what_came_later() {
    let room = room();
    let doc = room.doc("# Trip\n");
    let old = plugin("old-board", "1.0.0", &json!("everything"));
    let mut card = json!({
        "id": doc, "title": "Trip", "folder": null, "pageOf": null, "kind": "doc", "tags": [],
        "language": null, "createdAt": "2023-11-14T22:13:20Z", "changedAt": "2023-11-14T22:13:20Z",
        "locked": false, "archived": false, "flagged": false,
    });

    let listed = room.asks(&old, Method::DocsList, json!({})).unwrap();
    assert_eq!(listed, json!({ "items": [card], "next": null }));
    let got = json!({ "id": doc });
    let whole = room.asks(&old, Method::DocsGet, got.clone()).unwrap();
    assert_eq!(whole.get("by"), None, "{whole}");
    let whole = room.asks(&reader(), Method::DocsGet, got).unwrap();
    let person = json!({ "kind": "person", "name": null });
    assert_eq!(whole["by"], person, "{whole}");
    let found = json!({ "items": [{ "doc": { "id": doc, "by": person } }] });
    let old_found = crate::plugins::kept::promised::to(false, Method::DocsListBlocks, found);
    assert_eq!(old_found, json!({ "items": [{ "doc": { "id": doc } }] }));

    card["line"] = Value::Null;
    let found = room.asks(&old, Method::DocsSearch, json!({ "query": "trip" }));
    assert_eq!(found.unwrap(), json!({ "items": [card], "more": false }));

    for (method, args) in [
        (Method::DocsList, json!({ "fields": true })),
        (Method::DocsList, json!({ "every": {} })),
        (Method::DocsSearch, json!({ "query": "", "in": "titles" })),
        (Method::DocsSearch, json!({ "query": "", "every": {} })),
    ] {
        let refused = room.asks(&old, method, args.clone()).unwrap_err();
        assert_eq!(refused.why, Refused::Invalid, "{args}");
    }
}

#[test]
fn no_document_is_opened_while_the_snapshot_of_the_state_is_held() {
    let room = room();
    room.doc(DRAFT);
    room.doc("# Two\n\nA quay.\n");
    let who = plugin("quay-board", "1.1.0", &json!("everything"));
    for (method, args) in [
        (Method::DocsList, json!({ "fields": true })),
        (Method::DocsSearch, json!({ "query": "quay" })),
    ] {
        let holders = std::cell::RefCell::new(Vec::new());
        let looks = || {
            let count = Arc::strong_count(&held(&room.session).state);
            holders.borrow_mut().push(count);
            false
        };
        call_until(&room.session, &who, method, &args, &looks).unwrap();

        // Each is asked for once more right before it opens, and once when the answer is made.
        let holders = holders.into_inner();
        let last = &holders[holders.len() - 3..];
        assert_eq!(last, [1, 1, 1], "{method:?} {holders:?}");
    }
}
