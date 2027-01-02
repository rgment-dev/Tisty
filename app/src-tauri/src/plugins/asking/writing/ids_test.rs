use super::fields::sheet_with_a_mark;
use super::*;

const SHEET: &str = "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n> [!IDEA] Groceries\n> milk\n\n> [!IDEA] 2026-12-22 08:00 · lime\n>no space  \n";

fn newer() -> Installed {
    Installed {
        api: "1.1.0".to_owned(),
        ..scribe()
    }
}

impl Room {
    fn asks(&self, who: &Installed, method: Method, args: Value) -> Result<Value, Fault> {
        crate::plugins::door::bridge::call_until(&self.session, who, method, &args, &|| false)
    }

    fn entries(&self, who: &Installed, doc: &Doc) -> Value {
        self.asks(who, Method::DocsListEntries, json!({"id": doc.file}))
            .unwrap()
    }

    fn put(&self, who: &Installed, doc: &Doc, one: &Value, to: Value) -> Result<Value, Fault> {
        let mut args = json!({"id": doc.file, "entry": one["entry"], "print": one["print"]});
        args.as_object_mut()
            .unwrap()
            .extend(to.as_object().unwrap().clone());
        let hand = typed(who, "ideas");
        let method = Method::DocsUpdateEntry;
        call(&self.session, who, method, &args, &hand, &|| false).map(|one| one.said)
    }
}

#[test]
fn an_entry_goes_on_by_its_id_while_the_others_change() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let was = room.entries(&who, &doc);
    let bread = was["items"][1].clone();
    let more = SHEET.replace("Loose.", "Looser.\n\n> [!IDEA] pink\n> First");
    room.person_writes(&doc, &more);

    let told = room
        .put(&who, &doc, &bread, json!({"text": "Rye"}))
        .unwrap();

    let will = more.replace("> Bread", "> Rye");
    assert_eq!(room.body(&doc), will);
    assert_eq!(told["entry"]["entry"], bread["entry"]);
    let now = room.entries(&who, &doc);
    assert_eq!(now["items"][2]["entry"], bread["entry"]);
    assert_eq!(now["items"][2]["print"], told["entry"]["print"]);

    let late = room.put(&who, &doc, &bread, json!({"text": "Late"}));
    let fault = late.unwrap_err();
    assert_eq!(fault.why, Refused::Changed);
    assert_eq!(fault.data.unwrap()["print"], told["entry"]["print"]);
    assert_eq!(room.body(&doc), will);

    let whole = json!({"entry": bread["entry"], "print": now["print"]});
    room.put(&who, &doc, &whole, json!({"text": "Bread"}))
        .unwrap();
    assert_eq!(room.body(&doc), more);
}

#[test]
fn words_read_before_a_later_save_are_never_told_as_the_last_ones() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let was = room.entries(&who, &doc);
    let more = SHEET.replace("Loose.", "Looser.");
    room.person_writes(&doc, &more);
    let told = |now: &crate::Session| now.state.docs[&doc.id].print.clone();
    let last = told(&crate::held(&room.session));

    let by = tisty_core::api::documents::entries::By::Notes;
    let late = crate::held(&room.session).entries_named(&doc.file, SHEET, by);

    assert!(late.is_some());
    assert!(last.is_some());
    assert_eq!(told(&crate::held(&room.session)), last);
    let now = room.entries(&who, &doc);
    assert_eq!(now["items"][1]["entry"], was["items"][1]["entry"]);
}

#[test]
fn a_note_changes_its_colour_and_its_words_at_once_and_is_still_the_same() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let was = room.entries(&who, &doc);
    let mut expected = SHEET.to_owned();
    for (nth, old, new) in [
        (1, "teal\n> Bread", "blue\n> Else"),
        (2, "Groceries\n> milk", "blue\n> Groceries\n> Else"),
        (3, "lime\n>no space  ", "blue\n> Else"),
    ] {
        let one = &was["items"][nth];
        let to = json!({"text": "Else", "hue": "blue"});
        let told = room.put(&who, &doc, one, to).unwrap();
        expected = expected.replace(old, new);
        assert_eq!(room.body(&doc), expected);
        assert_eq!(told["entry"]["entry"], one["entry"], "{nth}");
    }
    let now = room.entries(&who, &doc);
    for nth in 0..4 {
        assert_eq!(now["items"][nth]["entry"], was["items"][nth]["entry"]);
    }
}

#[test]
fn only_a_note_is_left_empty_or_coloured_and_something_has_to_change() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let was = room.entries(&who, &doc);
    let put = |nth: usize, to: Value| {
        let said = room.put(&who, &doc, &was["items"][nth], to);
        said.map_err(|fault| (fault.why, fault.data.map(|one| one["field"].clone())))
    };
    let wrong = |field: &str| Err((Refused::Invalid, Some(json!(field))));
    assert_eq!(put(0, json!({"text": " "})), wrong("text"));
    assert_eq!(put(0, json!({"hue": "blue"})), wrong("hue"));
    assert_eq!(put(0, json!({"mark": null})), wrong("mark"));
    assert_eq!(put(1, json!({})), wrong("text"));
    assert_eq!(room.body(&doc), SHEET);

    put(1, json!({"text": ""})).unwrap();
    assert_eq!(room.body(&doc), SHEET.replace("\n> Bread", ""));
}

#[test]
fn one_made_for_the_first_api_is_told_what_it_always_was() {
    let room = room();
    let (who, doc) = (scribe(), room.doc(SHEET));
    let before = room.log().len();
    let said = room.entries(&who, &doc);

    assert_eq!(said["items"][2]["entry"], "2");
    assert_eq!(said["items"][2]["print"], Value::Null);
    let piece = &said["items"][2]["pieces"][0];
    assert_eq!(
        (&piece["entry"], &piece["text"]["text"]),
        (&json!("2.0"), &json!("Groceries\nmilk"))
    );
    assert_eq!(room.log().len(), before);

    let one = json!({"entry": "2", "print": said["print"]});
    room.put(&who, &doc, &one, json!({"text": "Bread"}))
        .unwrap();
    assert_eq!(
        room.body(&doc),
        SHEET.replace("[!IDEA] Groceries\n> milk", "[!IDEA]\n> Bread")
    );
}

#[test]
fn the_title_of_a_note_comes_apart_and_stays_when_its_words_change() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let one = room.entries(&who, &doc)["items"][2].clone();
    let piece = &one["pieces"][0];
    assert_eq!(
        (&piece["title"], &piece["text"]["text"]),
        (&json!("Groceries"), &json!("milk"))
    );

    room.put(&who, &doc, &one, json!({"text": "bread"}))
        .unwrap();
    assert_eq!(room.body(&doc), SHEET.replace("> milk", "> bread"));
}

#[test]
fn a_mark_goes_with_the_colour_and_is_taken_off_alone() {
    let room = room();
    let who = newer();
    let (doc, idea) = sheet_with_a_mark(&room, &who);
    let find = |said: &Value| {
        let all = said["items"].as_array().unwrap().clone();
        let its = |one: &&Value| one["pieces"][0]["mark"] != Value::Null;
        all.iter().find(its).cloned()
    };
    let marked = find(&room.entries(&who, &doc)).unwrap();
    let (said, was) = (marked["pieces"][0]["mark"].clone(), room.body(&doc));
    assert_eq!(marked["heading"], json!(idea.heading));

    // The note is given a colour by chance, and only another one changes it.
    let hue = match was.contains("· blue") {
        true => "teal",
        false => "blue",
    };
    room.put(&who, &doc, &marked, json!({"hue": hue})).unwrap();
    let now = find(&room.entries(&who, &doc)).unwrap();
    assert_eq!(
        (&now["entry"], &now["pieces"][0]["mark"]),
        (&marked["entry"], &said)
    );
    assert_ne!(room.body(&doc), was);

    let coloured = room.body(&doc);
    room.put(&who, &doc, &now, json!({"mark": null})).unwrap();
    assert_eq!(find(&room.entries(&who, &doc)), None);
    assert_eq!(room.body(&doc), coloured);
    let file = doc.file.clone();
    let left = crate::held(&room.session);
    let kept = left
        .state
        .docs
        .values()
        .find(|one| one.file == file)
        .unwrap();
    assert!(kept.ideas_flagged.is_empty());
}

#[test]
fn entries_are_drawn_by_their_ids_with_no_print() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let was = room.entries(&who, &doc);
    let one = &was["items"][1]["entry"];
    room.person_writes(&doc, &SHEET.replace("Loose.", "Looser."));

    let drawn = room
        .asks(
            &who,
            Method::DocsDraw,
            json!({"id": doc.file, "entries": [one]}),
        )
        .unwrap();

    assert_eq!(&drawn["items"][0]["entry"], one);
    let html = drawn["items"][0]["html"].as_str().unwrap();
    assert!(
        html.contains("Bread") && html.contains(one.as_str().unwrap()),
        "{html}"
    );
    assert_eq!(drawn["print"], json!(docs::print_of_text(&room.body(&doc))));
    let old = json!({"id": doc.file, "print": was["print"], "entries": [one]});
    let late = room.asks(&who, Method::DocsDraw, old).unwrap_err();
    assert_eq!(late.why, Refused::Changed);
}

#[test]
fn an_id_leads_nowhere_in_another_document_or_out_of_reach() {
    let room = room();
    let who = newer();
    let folder = room.folder("Mine", None);
    let doc = room.doc_in(SHEET, Some(folder));
    let other = room.doc("# Other\n\n## A\n\na\n");
    let one = room.entries(&who, &doc)["items"][1].clone();
    let why = |who: &Installed, doc: &Doc, one: &Value| {
        room.put(who, doc, one, json!({"text": "x"}))
            .unwrap_err()
            .why
    };
    assert_eq!(why(&who, &other, &one), Refused::Missing);
    let mut unknown = one.clone();
    unknown["entry"] = json!("e000000000");
    assert_eq!(why(&who, &doc, &unknown), Refused::Missing);
    let elsewhere = Installed {
        api: "1.1.0".to_owned(),
        ..within(room.folder("Theirs", None))
    };
    assert_eq!(why(&elsewhere, &doc, &one), Refused::Missing);
    assert_eq!(room.body(&doc), SHEET);
}

#[test]
fn a_locked_document_tells_its_entries_and_takes_no_change() {
    let room = room();
    let mut who = newer();
    let locked = grant("docs.locked", Reach::Everything);
    who.declared.push(locked.clone());
    who.granted.push(locked);
    let doc = room.doc(SHEET);
    room.lock(doc.id);
    let one = room.entries(&who, &doc)["items"][1].clone();
    assert_eq!(room.entries(&who, &doc)["items"][1]["entry"], one["entry"]);
    let fault = room
        .put(&who, &doc, &one, json!({"text": "x"}))
        .unwrap_err();
    assert_eq!(fault.why, Refused::Locked);
}

#[test]
fn every_byte_around_a_note_reaches_the_disk_as_it_was() {
    let windows = SHEET.replace('\n', "\r\n");
    let mixed = SHEET.replace("teal\n> Bread", "teal\r\n> Bread");
    let spaced = SHEET.replace("\n\n>", "\n\n\n\n>") + "\n\n";
    for body in [windows, mixed, spaced, format!("\u{feff}{SHEET}")] {
        let room = room();
        let (who, doc) = (newer(), room.doc(SHEET));
        let at = room.paths().docs().join(format!("{}.md", doc.file));
        std::fs::write(&at, &body).unwrap();
        let one = room.entries(&who, &doc)["items"][1].clone();
        room.put(&who, &doc, &one, json!({"text": "Rye"})).unwrap();
        let left = std::fs::read_to_string(&at).unwrap();
        assert_eq!(left, body.replace("Bread", "Rye"));
    }
}

#[test]
fn one_made_for_the_first_minor_is_told_its_folders_as_it_always_was() {
    let room = room();
    room.folder("Recipes", None);
    let asks = |who: Installed| room.asks(&who, Method::DocsListFolders, json!({})).unwrap();

    let first = asks(scribe());
    assert_eq!(first["items"][0]["name"], "Recipes");
    assert!(first["items"][0].get("shown").is_none(), "{first}");
    assert_eq!(asks(newer())["items"][0]["shown"], false);
}
