use super::*;
use crate::plugins::door::pass::testing::passing;

fn without(id: &str, mut who: Installed) -> Installed {
    who.granted.retain(|one| one.id != id);
    who
}

/// It writes everywhere and reads nowhere.
fn writer() -> Installed {
    without(
        "docs.read",
        plugin(
            WRITER,
            Provenance::Loose,
            Reach::Everything,
            &["tasks.write"],
        ),
    )
}

fn plain(room: &Room, doc: &Doc) -> String {
    docs::print_of_text(&room.body(doc))
}

fn told(said: &Written) -> String {
    said.said["print"].as_str().unwrap().to_owned()
}

fn since(fault: &Fault) -> String {
    assert_eq!(fault.why, Refused::Changed);
    fault.data.as_ref().unwrap()["print"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn with(doc: &Doc, print: &str, text: &str) -> Value {
    json!({"id": doc.file, "print": print, "text": text})
}

/// It is not written with that print, and the answer says the one that stands.
fn held_back(room: &Room, who: &Installed, doc: &Doc, print: &str) -> String {
    let was = room.body(doc);
    let fault = room.fault(who, Method::DocsUpdate, with(doc, print, "# Late\n"));
    assert_eq!(room.body(doc), was);
    since(&fault)
}

fn with_no_key(room: &Room) {
    let key = room.paths().private().join("veil-key");
    let _ = std::fs::remove_file(&key);
    std::fs::create_dir_all(&key).unwrap();
}

#[test]
fn each_write_answers_with_the_print_the_next_one_takes() {
    let room = room();
    for who in [writer(), scribe()] {
        let reads = who.granted.iter().any(|one| one.id == "docs.read");
        let made = room.create(&who, "# Notes\n\none", None).unwrap();
        let doc = room.doc_of(&made.said["id"]);
        let mut print = told(&made);
        for text in ["# Notes\n\ntwo", "# Notes\n\nthree"] {
            assert_eq!(print == plain(&room, &doc), reads);
            let args = with(&doc, &print, text);
            print = told(&room.run(&who, Method::DocsUpdate, args).unwrap());
            assert_eq!(room.body(&doc), format!("{text}\n"));
        }
        print = told(&room.append(&who, &doc, "more").unwrap());
        assert_eq!(print == plain(&room, &doc), reads);
        let args = with(&doc, &print, "# Notes\n\nfour");
        room.run(&who, Method::DocsUpdate, args).unwrap();
        assert_eq!(room.body(&doc), "# Notes\n\nfour\n");
    }
}

#[test]
fn what_changed_since_comes_with_the_print_that_stands_now() {
    let room = room();
    let who = writer();
    let doc = room.doc(OLD);
    let print = told(&room.append(&who, &doc, "more").unwrap());
    room.person_writes(&doc, "# Notes\n\nthe person came first");

    let now = held_back(&room, &who, &doc, &print);
    assert_ne!(now, print);
    assert_ne!(now, plain(&room, &doc));
    assert_eq!(held_back(&room, &who, &doc, ""), now);
    assert_eq!(held_back(&room, &who, &doc, &plain(&room, &doc)), now);
    let args = with(&doc, &now, "# Notes\n\nmine");
    room.run(&who, Method::DocsUpdate, args).unwrap();
    assert_eq!(room.body(&doc), "# Notes\n\nmine\n");
}

#[test]
fn a_print_is_of_one_plugin_and_one_document() {
    let room = room();
    let (who, other) = (
        writer(),
        Installed {
            id: "other".to_owned(),
            ..writer()
        },
    );
    let (doc, twin) = (room.doc(OLD), room.doc(OLD));
    let mine = held_back(&room, &who, &doc, "");

    assert_ne!(held_back(&room, &other, &doc, &mine), mine);
    assert_ne!(held_back(&room, &who, &twin, &mine), mine);
    assert!(
        room.run(&who, Method::DocsUpdate, with(&doc, &mine, "x"))
            .is_ok()
    );
}

#[test]
fn a_document_goes_by_the_print_docs_get_gives_wherever_it_answers() {
    let room = room();
    let folder = room.folder("Work", None);
    let (loose, inside) = (room.doc(OLD), room.doc_in(OLD, Some(folder)));
    let day = room.diary(&official("diary", Reach::Diary), "start");
    let day = room.doc_of(&day.unwrap().said["id"]);
    let reading = |reach| {
        let mut who = writer();
        who.granted.push(grant("docs.read", reach));
        who
    };
    let mut private = writer();
    private.granted.push(reads_the_diary());
    let all = [
        writer(),
        private,
        reading(Reach::Everything),
        reading(Reach::Folder(folder.to_string())),
        reading(Reach::Diary),
    ];
    let mut read = 0;
    for who in &all {
        for doc in [&loose, &inside, &day] {
            let now = crate::held(&room.session);
            let args = json!({"id": doc.file});
            let got = crate::plugin_bridge::answer(
                &now.state,
                &now.paths.docs(),
                who,
                Method::DocsGet,
                &args,
            );
            let whole = docs::read(&now.paths.docs(), &doc.file).unwrap();
            let print = passing(who).prints(&now, &doc.file).told(&whole);
            match got {
                Ok(got) => {
                    read += 1;
                    assert_eq!(got["print"], json!(print));
                }
                Err(_) => assert_ne!(print, docs::print_of_text(&whole)),
            }
        }
    }
    assert!((4..12).contains(&read), "{read}");
}

#[test]
fn a_print_from_before_its_permissions_changed_never_writes_over_other_words() {
    let room = room();
    let (reads, writes) = (scribe(), writer());
    let doc = room.doc(OLD);
    let (open, own) = (
        room.print(&reads, &doc),
        held_back(&room, &writes, &doc, ""),
    );

    assert_eq!(held_back(&room, &writes, &doc, &open), own);
    assert_eq!(held_back(&room, &reads, &doc, &own), open);
    room.person_writes(&doc, "# Notes\n\nthe person came first");
    for who in [&reads, &writes] {
        for print in [&open, &own] {
            held_back(&room, who, &doc, print);
        }
    }
}

#[test]
fn with_no_key_it_writes_and_is_told_no_print_and_who_reads_goes_on_as_always() {
    let room = room();
    let who = writer();
    let doc = room.doc(OLD);
    let before = held_back(&room, &who, &doc, "");
    with_no_key(&room);

    assert_eq!(told(&room.append(&who, &doc, "more").unwrap()), "");
    let was = room.body(&doc);
    assert!(was.contains("more"));
    for print in ["", before.as_str(), plain(&room, &doc).as_str()] {
        let refused = room.run(&who, Method::DocsUpdate, with(&doc, print, "late"));
        assert_eq!(refused.unwrap_err(), Refused::Failed);
        assert_eq!(room.body(&doc), was);
    }

    let said = room.rewrite(&scribe(), &doc, "# Notes\n\nnew").unwrap();
    assert_eq!(told(&said), plain(&room, &doc));
}

#[test]
fn an_entry_that_comes_and_one_that_goes_answer_with_the_print_the_next_write_takes() {
    let room = moves::seated();
    let who = writer();
    let said = room.jot(&who, "Ideas", "Bread").unwrap();
    let sheet = room.doc_of(&said.said["id"]);
    let print = told(&said);
    assert_eq!(print, held_back(&room, &who, &sheet, ""));
    let heading = brainstorm::ideas_on(&room.body(&sheet))[0].heading.clone();
    let moving = |print: &str| json!({"doc": sheet.file, "heading": heading, "print": print, "kind": "task"});

    let was = room.body(&sheet);
    let fault = room.fault(&who, Method::DocsMoveEntry, moving(&plain(&room, &sheet)));
    assert_eq!(since(&fault), print);
    assert_eq!(room.body(&sheet), was);
    room.run(&who, Method::DocsMoveEntry, moving(&print))
        .unwrap();
    assert!(!room.body(&sheet).contains("Bread"));
}

#[test]
fn an_entry_named_by_its_place_goes_by_the_print_of_its_document() {
    let room = room();
    let who = without("docs.read", official("diary", Reach::Diary));
    let said = room.diary(&who, "Bread").unwrap();
    let (doc, print) = (room.doc_of(&said.said["id"]), told(&said));
    let was = room.body(&doc);
    let args = |print: &str| json!({"id": doc.file, "print": print, "entry": "0.0", "text": "Rye"});

    let fault = room.fault(&who, Method::DocsUpdateEntry, args(&plain(&room, &doc)));
    assert_eq!(since(&fault), print);
    assert_eq!(room.body(&doc), was);
    let said = room.run(&who, Method::DocsUpdateEntry, args(&print));
    let now = told(&said.unwrap());
    assert_ne!(now, plain(&room, &doc));
    assert!(room.body(&doc).contains("Rye"));
    let gone = json!({"id": doc.file, "print": now, "entry": "0.0"});
    room.run(&who, Method::DocsDeleteEntry, gone).unwrap();
    assert!(!room.body(&doc).contains("Rye"));
}

#[cfg(tisty_flag = "plugin_api_next")]
mod by_id {
    use super::*;
    use tisty_core::api::documents::entries::{By, Named};

    const SHEET: &str = "---\nview: notes\n---\n\n# Sheet\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n> [!IDEA] Groceries\n> milk\n";

    fn next(who: Installed) -> Installed {
        Installed {
            api: "1.1.0".to_owned(),
            ..who
        }
    }

    fn named(room: &Room, doc: &Doc) -> Vec<Named> {
        let now = crate::held(&room.session);
        let kept = doc_named(&now.state, &doc.file).unwrap();
        now.entries_as_they_are(kept, &room_body(&now, doc), By::Notes)
            .named
    }

    fn room_body(now: &Session, doc: &Doc) -> String {
        docs::read(&now.paths.docs(), &doc.file).unwrap()
    }

    fn of(doc: &Doc, entry: &str, print: &str, text: &str) -> Value {
        json!({"id": doc.file, "print": print, "entry": entry, "text": text})
    }

    #[test]
    fn an_entry_answers_with_a_print_of_its_own_that_the_next_write_takes() {
        let room = room();
        let doc = room.doc(SHEET);
        let all = named(&room, &doc);
        let (bread, milk) = (&all[all.len() - 2], &all[all.len() - 1]);
        let who = next(writer());
        let puts = |entry: &str, print: &str, text: &str| {
            let args = of(&doc, entry, print, text);
            room.done(&who, Method::DocsUpdateEntry, &args)
        };

        let print = since(&puts(&bread.id, &bread.print, "Rye").unwrap_err());
        assert_ne!(print, bread.print);
        assert_eq!(since(&puts(&bread.id, "", "Rye").unwrap_err()), print);
        // That of one entry is not that of another.
        let other = since(&puts(&milk.id, &print, "Rye").unwrap_err());
        assert_ne!(other, print);
        assert_eq!(room.body(&doc), SHEET);

        let said = puts(&bread.id, &print, "Rye").unwrap();
        let entry = &said.said["entry"];
        let again = entry["print"].as_str().unwrap();
        assert_ne!(again, named(&room, &doc)[all.len() - 2].print);
        // The rest of the sheet changed, not this one.
        let said = puts(entry["entry"].as_str().unwrap(), again, "Oats").unwrap();
        // And the print of the whole document opens any of them.
        puts(&milk.id, &told(&said), "oil").unwrap();
        let now = room.body(&doc);
        assert!(now.contains("Oats") && now.contains("oil"), "{now}");
    }

    #[test]
    fn whoever_reads_goes_by_the_print_of_the_entry_as_it_is() {
        let room = room();
        let doc = room.doc(SHEET);
        let all = named(&room, &doc);
        let one = &all[all.len() - 1];
        let who = next(scribe());

        let args = of(&doc, &one.id, &one.print, "oil");
        let said = room.done(&who, Method::DocsUpdateEntry, &args).unwrap();
        let now = named(&room, &doc);
        let now = &now[now.len() - 1];
        assert_eq!(
            said.said["entry"],
            json!({"entry": now.id, "print": now.print})
        );
        assert_eq!(told(&said), plain(&room, &doc));
    }

    #[test]
    fn several_that_go_and_one_that_comes_are_told_alike() {
        let room = room();
        let doc = room.doc(SHEET);
        let all = named(&room, &doc);
        let who = next(writer());
        let whole = held_back(&room, &who, &doc, "");
        let taking = |print: &str| {
            let one = |one: &Named| json!({"entry": one.id, "print": print});
            json!({"id": doc.file, "entries": all.iter().rev().take(2).map(one).collect::<Vec<_>>()})
        };
        let takes = |print: &str| {
            let hand = Hand::default();
            super::super::super::placed::removed(
                &room.session,
                &passing(&who),
                &taking(print),
                &hand,
                &|| false,
            )
        };
        let Err(fault) = takes(&plain(&room, &doc)) else {
            panic!("that print is of whoever reads it");
        };
        since(&fault);
        assert_eq!(room.body(&doc), SHEET);
        let (written, _) = takes(&whole).unwrap();
        assert!(!room.body(&doc).contains("Bread"));

        let adds = json!({"id": doc.file, "print": told(&written), "text": "# Sheet\n\nEmpty"});
        room.done(&who, Method::DocsUpdate, &adds).unwrap();
        let said = room.jot(&who, "Sheet", "Rye").unwrap();
        let sheet = room.doc_of(&said.said["id"]);
        let entry = &said.said["entry"];
        let args = of(
            &sheet,
            entry["entry"].as_str().unwrap(),
            entry["print"].as_str().unwrap(),
            "Oats",
        );
        room.done(&who, Method::DocsUpdateEntry, &args).unwrap();
        assert!(room.body(&sheet).contains("Oats"));
    }
}
