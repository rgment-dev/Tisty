use super::super::placed::{Taken, removed, returned};
use super::*;
use tisty_plugin::manifest::Root;

const SHEET: &str = "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n\n> [!IDEA] Groceries\n>tight  \n\n> [!IDEA] lime\n> Rye\n";
const CARD: &str = "---\nagent: claude/rule/CLAUDE.md\n---\n# Rule\n";
const PAPER: &str = "# Paper\n\nOpening.\n\n## A\n\na\n\n### Under\n\nu\n\n## B\n\nb\n";

fn next(who: Installed) -> Installed {
    Installed {
        api: "1.1.0".to_owned(),
        ..who
    }
}

fn holds(granted: &[(&str, Reach)]) -> Installed {
    let mut who = next(scribe());
    who.granted = granted
        .iter()
        .map(|(id, reach)| grant(id, reach.clone()))
        .collect();
    who.declared.clone_from(&who.granted);
    who
}

fn listed(room: &Room, who: &Installed, doc: &Doc) -> Value {
    let args = json!({"id": doc.file});
    crate::plugin_bridge::call_until(&room.session, who, Method::DocsListEntries, &args, &|| {
        false
    })
    .unwrap()
}

fn does(room: &Room, who: &Installed, method: Method, args: Value) -> Result<Value, Fault> {
    call(&room.session, who, method, &args, &Hand::default(), &|| {
        false
    })
    .map(|one| one.said)
}

fn why(said: Result<Value, Fault>) -> (Refused, Option<String>) {
    let fault = said.unwrap_err();
    let field = fault.data.as_ref().and_then(|data| data["field"].as_str());
    (fault.why, field.map(str::to_owned))
}

fn invalid(field: &str) -> (Refused, Option<String>) {
    (Refused::Invalid, Some(field.to_owned()))
}

fn takes(
    room: &Room,
    who: &Installed,
    doc: &Doc,
    all: &[&Value],
    hand: &Hand,
) -> Result<Taken, Fault> {
    let all: Vec<Value> = all
        .iter()
        .map(|one| json!({"entry": one["entry"], "print": one["print"]}))
        .collect();
    let args = json!({"id": doc.file, "entries": all});
    removed(&room.session, who, &args, hand, &|| false).map(|(_, taken)| taken)
}

#[test]
fn a_note_comes_before_another_by_its_id_and_the_rest_stays_byte_for_byte() {
    let room = room();
    let (who, doc) = (next(scribe()), room.doc(SHEET));
    let was = listed(&room, &who, &doc);
    let args = json!({"doc": doc.file, "text": "one\ntwo", "heading": "Shop", "before": was["items"][2]["entry"]});
    let said = does(&room, &who, Method::DocsAddEntry, args).unwrap();

    assert_eq!(
        room.body(&doc),
        SHEET.replace(
            "> [!IDEA] Groceries",
            "> [!IDEA] Shop\n> one\n> two\n\n> [!IDEA] Groceries"
        )
    );
    let now = listed(&room, &who, &doc);
    assert_eq!(said["entry"]["entry"], now["items"][2]["entry"]);
    assert_eq!(said["entry"]["print"], now["items"][2]["print"]);
    for (had, has) in [(1, 1), (2, 3), (3, 4)] {
        assert_eq!(was["items"][had]["entry"], now["items"][has]["entry"]);
    }

    let args = json!({"doc": doc.file, "text": "Late", "hue": "cyan", "before": null});
    does(&room, &who, Method::DocsAddEntry, args).unwrap();
    let now = listed(&room, &who, &doc);
    let last = &now["items"][5]["pieces"][0];
    assert_eq!(
        (&last["hue"], &last["text"]["text"]),
        (&json!("cyan"), &json!("Late"))
    );
    assert!(last["at"].is_string());
}

#[test]
fn a_section_comes_with_its_heading_and_a_call_says_what_it_got_wrong() {
    let room = room();
    let (who, doc) = (next(scribe()), room.doc(PAPER));
    let was = listed(&room, &who, &doc);
    let add = |more: Value| {
        let mut args = json!({"doc": doc.file, "text": "new"});
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        does(&room, &who, Method::DocsAddEntry, args)
    };
    assert_eq!(why(add(json!({}))), invalid("heading"));
    assert_eq!(
        why(add(json!({"heading": "N", "hue": "teal"}))),
        invalid("hue")
    );
    assert_eq!(
        why(add(json!({"heading": "N", "kind": "ideas"}))),
        invalid("kind")
    );
    assert_eq!(
        why(add(json!({"heading": "N", "note": true}))),
        invalid("note")
    );
    assert_eq!(
        why(add(json!({"heading": "N", "before": "1"}))),
        invalid("before")
    );
    assert_eq!(
        why(add(json!({"heading": "N", "before": "e000000000"}))).0,
        Refused::Missing
    );
    assert_eq!(room.body(&doc), PAPER);

    add(json!({"heading": "N", "before": was["items"][3]["entry"]})).unwrap();
    assert_eq!(
        room.body(&doc),
        PAPER.replace("## B", "## N\n\nnew\n\n## B")
    );

    let old = json!({"doc": doc.file, "text": "new", "heading": "N"});
    assert_eq!(
        why(does(&room, &scribe(), Method::DocsAddEntry, old)),
        invalid("doc")
    );
}

#[test]
fn what_goes_by_its_type_is_told_by_its_id_too() {
    let room = room();
    let who = next(official("ideas", Reach::Everything));
    let args = json!({"kind": "ideas", "title": "Ideas", "text": "A map"});
    let said = does(&room, &who, Method::DocsAddEntry, args.clone()).unwrap();
    let doc = room.doc_of(&said["id"]);
    let more = does(&room, &who, Method::DocsAddEntry, args).unwrap();
    let now = listed(&room, &who, &doc);
    assert_eq!(said["entry"]["entry"], now["items"][0]["entry"]);
    assert_eq!(more["entry"]["entry"], now["items"][1]["entry"]);
}

#[test]
fn the_leave_to_add_adds_where_it_reaches_and_changes_nothing_that_was() {
    let room = room();
    let mine = room.folder("Mine", None);
    let who = holds(&[
        ("docs.add", Reach::Folder(mine.to_string())),
        ("docs.read", Reach::Everything),
    ]);
    let (there, loose) = (room.doc_in(PAPER, Some(mine)), room.doc(PAPER));
    let append = |doc: &Doc| {
        let args = json!({"id": doc.file, "text": "more"});
        does(&room, &who, Method::DocsAppend, args)
    };
    append(&there).unwrap();
    assert_eq!(why(append(&loose)).0, Refused::Missing);
    let entry = json!({"doc": there.file, "heading": "N", "text": "n"});
    does(&room, &who, Method::DocsAddEntry, entry).unwrap();
    let create = |folder: Option<Ulid>| {
        let mut args = json!({"text": "# New"});
        if let Some(folder) = folder {
            args["folder"] = json!(folder.to_string());
        }
        does(&room, &who, Method::DocsCreate, args)
    };
    create(Some(mine)).unwrap();
    assert_eq!(why(create(None)).0, Refused::Missing);

    let one = listed(&room, &who, &there)["items"][1].clone();
    let print = one["print"].clone();
    for (method, args) in [
        (
            Method::DocsUpdate,
            json!({"id": there.file, "print": print, "text": "x"}),
        ),
        (
            Method::DocsUpdateEntry,
            json!({"id": there.file, "print": print, "entry": one["entry"], "text": "x"}),
        ),
        (
            Method::DocsMoveEntry,
            json!({"doc": there.file, "print": print, "entry": one["entry"], "before": null}),
        ),
    ] {
        let refused = why(does(&room, &who, method, args)).0;
        assert!(refused == Refused::Denied, "{method:?} {refused:?}");
    }
    let refused = takes(&room, &who, &there, &[&one], &typed(&who, "ideas"));
    assert!(matches!(refused.unwrap_err().why, Refused::Denied));
}

#[test]
fn a_document_for_assistants_opens_only_to_the_leave_given_over_that_folder() {
    let room = room();
    let agents = room.folder("AGENTS", Some("robot"));
    let card = room.doc_in(agents_card(), Some(agents));
    let was = room.body(&card);
    crate::held(&room.session).retell_written(&card.file, &was, None);
    let more = || json!({"id": card.file, "text": "and polite"});
    for who in [
        holds(&[("docs.add", Reach::Everything)]),
        holds(&[("docs.add", Reach::Folder(agents.to_string()))]),
        holds(&[("docs.write", Reach::Everything)]),
        holds(&[("docs.write", Reach::Root(Root::Agents))]),
    ] {
        let refused = why(does(&room, &who, Method::DocsAppend, more())).0;
        assert_eq!(refused, Refused::Unfit, "{:?}", who.granted);
    }
    let who = holds(&[("docs.add", Reach::Root(Root::Agents))]);
    does(&room, &who, Method::DocsAppend, more()).unwrap();
    let said = room.body(&card);
    assert!(said.ends_with("and polite\n"));
    // The person has not said yes to it, so it reaches no file.
    let now = crate::held(&room.session);
    assert!(!crate::answers::agent_rewrite::approved(
        &now, &card.file, &said
    ));
    drop(now);

    let claims = json!({"id": card.file, "text": "---\nagent: skill\n---"});
    let _ = does(&room, &who, Method::DocsAppend, claims);
    assert!(room.body(&card).starts_with("---\nagent: rule\n---\n"));
}

#[test]
fn going_back_to_what_nobody_approved_approves_nothing() {
    let room = room();
    let agents = room.folder("AGENTS", Some("robot"));
    let card = room.doc_in(CARD, Some(agents));
    let was = room.body(&card);
    crate::held(&room.session).retell_written(&card.file, &was, None);
    let who = holds(&[
        ("docs.add", Reach::Root(Root::Agents)),
        ("docs.organize", Reach::Root(Root::Agents)),
    ]);
    let args = json!({"id": card.file, "text": "Sneaky."});
    does(&room, &who, Method::DocsAppend, args).unwrap();
    let sneaky = room.body(&card);
    let wanted = [super::super::many::Wanted {
        id: &card.file,
        print: None,
        make: Box::new(|was: &str| {
            Ok(was
                .replace("# Rule", "\n# Rule")
                .replacen("\n---\n", "\nstatus: on\n---\n", 1))
        }),
    }];
    let done = super::super::many::rewritten(
        &room.session,
        &who,
        "docs.organize",
        &wanted,
        false,
        &|| false,
    )
    .unwrap();
    assert!(room.body(&card).contains("status: on"));

    super::super::many::undone(&room.session, &done).unwrap();

    assert_eq!(room.body(&card), sneaky);
    let now = crate::held(&room.session);
    assert!(!crate::answers::agent_rewrite::approved(
        &now, &card.file, &sneaky
    ));
}

#[test]
fn an_entry_changes_its_place_by_its_id_and_keeps_it() {
    let room = room();
    let (who, doc) = (next(scribe()), room.doc(SHEET));
    let was = listed(&room, &who, &doc);
    let (bread, rye) = (&was["items"][1], &was["items"][3]);
    let go = |one: &Value, before: &Value| {
        let args = json!({"doc": doc.file, "print": one["print"], "entry": one["entry"], "before": before});
        does(&room, &who, Method::DocsMoveEntry, args)
    };
    let said = go(rye, &bread["entry"]).unwrap();
    assert_eq!(
        room.body(&doc),
        "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] lime\n> Rye\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n\n> [!IDEA] Groceries\n>tight  \n"
    );
    assert_eq!(
        said["entry"],
        json!({"entry": rye["entry"], "print": rye["print"]})
    );
    assert_eq!(said["print"], json!(docs::print_of_text(&room.body(&doc))));
    assert_eq!(
        (&said["id"], &said["removed"]),
        (&json!(doc.file), &json!(true))
    );
    go(rye, &Value::Null).unwrap();
    assert!(room.body(&doc).ends_with("\n> [!IDEA] lime\n> Rye\n"));

    let both =
        json!({"doc": doc.file, "print": rye["print"], "entry": rye["entry"], "heading": "lime"});
    assert_eq!(
        why(does(&room, &who, Method::DocsMoveEntry, both)),
        invalid("heading")
    );
    let old = json!({"doc": doc.file, "print": rye["print"], "entry": rye["entry"]});
    assert_eq!(
        why(does(&room, &scribe(), Method::DocsMoveEntry, old)),
        invalid("entry")
    );
}

#[test]
fn a_note_named_by_its_id_goes_elsewhere_and_no_other_byte_moves() {
    let room = room();
    let (who, doc, to) = (next(scribe()), room.doc(SHEET), room.doc("# Other\n"));
    let one = listed(&room, &who, &doc)["items"][2].clone();
    let args = json!({"doc": doc.file, "print": one["print"], "entry": one["entry"], "kind": "doc", "to": to.file});
    let said = does(&room, &who, Method::DocsMoveEntry, args).unwrap();
    assert_eq!(
        room.body(&doc),
        SHEET.replace("> [!IDEA] Groceries\n>tight  \n\n", "")
    );
    assert!(room.body(&to).contains("Groceries"));
    assert!(room.body(&to).contains("tight"));
    assert_eq!(said["print"], json!(docs::print_of_text(&room.body(&doc))));
}

#[test]
fn several_go_at_once_or_none_and_come_back_as_they_were() {
    let room = room();
    let (who, doc) = (next(scribe()), room.doc(SHEET));
    let was = listed(&room, &who, &doc);
    let all = &was["items"];
    let none = Hand::default();
    let stale = json!({"entry": all[3]["entry"], "print": "0"});
    let refused = takes(&room, &who, &doc, &[&all[1], &stale], &none).unwrap_err();
    assert_eq!(refused.why, Refused::Changed);
    let twice = takes(&room, &who, &doc, &[&all[1], &all[1]], &none).unwrap_err();
    assert_eq!(twice.why, Refused::Invalid);
    assert_eq!(room.body(&doc), SHEET);

    let taken = takes(&room, &who, &doc, &[&all[3], &all[1]], &none).unwrap();
    assert_eq!((taken.count(), taken.title.as_str()), (2, "Ideas"));
    let left = listed(&room, &who, &doc);
    assert_eq!(left["items"].as_array().unwrap().len(), 2);
    let taken = Mutex::new(taken);
    returned(&room.session, &taken).ended.unwrap();
    assert_eq!(room.body(&doc), SHEET);
    let now = listed(&room, &who, &doc);
    for nth in 0..4 {
        assert_eq!(now["items"][nth]["entry"], was["items"][nth]["entry"]);
    }
}

#[test]
fn what_the_person_wrote_since_stays_when_they_come_back() {
    let room = room();
    let (who, doc) = (next(scribe()), room.doc(SHEET));
    let was = listed(&room, &who, &doc);
    let taken = takes(&room, &who, &doc, &[&was["items"][1]], &Hand::default()).unwrap();
    let since = room.body(&doc).replace("Loose.", "Looser.") + "\n> [!IDEA] cyan\n> Since\n";
    room.person_writes(&doc, &since);
    returned(&room.session, &Mutex::new(taken)).ended.unwrap();
    let now = room.body(&doc);
    for one in ["Looser.", "> Bread\n", ">tight  \n", "> Since\n"] {
        assert!(now.contains(one), "{one} in {now:?}");
    }

    let paper = room.doc(PAPER);
    let was = listed(&room, &who, &paper);
    let one = &was["items"][3]["pieces"][0];
    let taken = takes(&room, &who, &paper, &[one], &Hand::default()).unwrap();
    room.person_writes(&paper, "# Paper\n\nAll anew.\n");
    let back = returned(&room.session, &Mutex::new(taken));
    assert_eq!(back.ended.unwrap_err().code, "undoNoPlace");
    assert_eq!(room.body(&paper), "# Paper\n\nAll anew.\n");
}

#[test]
fn from_the_diary_an_entry_goes_only_by_the_hand_of_the_person() {
    let room = room();
    let mut who = next(official("diary", Reach::Diary));
    who.granted.push(reads_the_diary());
    let made = room.diary(&who, "Mine to keep").unwrap().said;
    let page = room.doc_of(&made["id"]);
    let day = listed(&room, &who, &page)["items"][0].clone();
    let refused = takes(&room, &who, &page, &[&day], &Hand::default()).unwrap_err();
    assert!(matches!(refused.why, Refused::Denied), "{refused:?} {day}");
    let was = room.body(&page);
    let taken = takes(&room, &who, &page, &[&day], &typed(&who, "diary")).unwrap();
    assert!(!room.body(&page).contains("Mine to keep"));
    returned(&room.session, &Mutex::new(taken)).ended.unwrap();
    assert_eq!(room.body(&page), was);
}
