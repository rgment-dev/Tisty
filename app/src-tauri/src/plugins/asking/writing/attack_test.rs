use super::*;
use tisty_core::event::TaskAdd;

const SHEET: &str = "---\nview: notes\n---\n\n# Ideas\n\nLoose.\n\n> [!IDEA] 2026-12-20 09:30 · teal\n> Bread\n\n> [!IDEA] Groceries\n> milk\n\n> [!IDEA] 2026-12-22 08:00 · lime\n> Rye\n";
const BOOK: &str =
    "# Book\n\nFirst words.\n\n## Day 3\n\n> [!IDEA] pink\n> Marked\n\nMine.\n\n## Day 2\n\nTwo.\n";

fn next(who: Installed) -> Installed {
    Installed {
        api: "1.1.0".to_owned(),
        ..who
    }
}

fn newer() -> Installed {
    next(scribe())
}

fn keeper() -> Installed {
    let mut who = official("diary", Reach::Diary);
    who.granted.push(reads_the_diary());
    who
}

fn asks(room: &Room, who: &Installed, method: Method, args: Value) -> Result<Value, Fault> {
    crate::plugins::door::bridge::call_until(&room.session, who, method, &args, &|| false)
}

fn listed(room: &Room, who: &Installed, doc: &Doc) -> Value {
    asks(room, who, Method::DocsListEntries, json!({"id": doc.file})).unwrap()
}

fn writes(
    room: &Room,
    who: &Installed,
    method: Method,
    args: &Value,
    hand: &Hand,
) -> Result<Value, Fault> {
    call(&room.session, who, method, args, hand, &|| false).map(|one| one.said)
}

fn puts(room: &Room, who: &Installed, doc: &Doc, one: &Value, to: Value) -> Result<Value, Fault> {
    let mut args = json!({"id": doc.file, "entry": one["entry"], "print": one["print"]});
    args.as_object_mut()
        .unwrap()
        .extend(to.as_object().unwrap().clone());
    let hand = facing(&typed(who, "ideas"), &args);
    writes(room, who, Method::DocsUpdateEntry, &args, &hand)
}

fn on_disk(room: &Room, doc: &Doc, body: &str) {
    let at = room.paths().docs().join(format!("{}.md", doc.file));
    std::fs::write(at, body).unwrap();
}

fn flagged(room: &Room, doc: &Doc, idea: Idea, instead: Option<String>) {
    let d = Flag {
        instead,
        ..Flag::new("Still so?")
    };
    let id = doc.id;
    crate::held(&room.session)
        .commit(Op::IdeaFlag { id, idea, d })
        .unwrap();
}

fn idea(heading: &str, text: &str) -> Idea {
    Idea {
        heading: heading.to_owned(),
        text: text.to_owned(),
    }
}

fn marks_of(room: &Room, doc: &Doc) -> usize {
    let now = crate::held(&room.session);
    now.state.docs[&doc.id].ideas_flagged.len()
}

#[test]
fn a_plugin_of_the_first_api_still_cannot_empty_a_note() {
    let room = room();
    let (who, doc) = (scribe(), room.doc(SHEET));
    let one = json!({"entry": "1", "print": room.print(&who, &doc)});
    let said = puts(&room, &who, &doc, &one, json!({"text": "  "}));
    assert_eq!(
        (said.map_err(|fault| fault.why), room.body(&doc)),
        (Err(Refused::Invalid), SHEET.to_owned())
    );
}

#[test]
fn a_plugin_of_the_first_api_is_refused_what_it_was_refused_before() {
    let mut taken = Vec::new();
    for to in [json!({"hue": "blue"}), json!({"text": "x", "mark": null})] {
        let room = room();
        let (who, doc) = (scribe(), room.doc(SHEET));
        flagged(&room, &doc, idea("2026-12-20 09:30 · teal", "Bread"), None);
        let one = json!({"entry": "1", "print": room.print(&who, &doc)});
        if puts(&room, &who, &doc, &one, to.clone()).is_ok() {
            taken.push(to);
        }
    }
    let room = room();
    let (who, doc) = (scribe(), room.doc(SHEET));
    let args = json!({"id": doc.file});
    if asks(&room, &who, Method::DocsDraw, args).is_ok() {
        taken.push(json!("drawn with no print"));
    }
    assert_eq!(taken, Vec::<Value>::new());
}

#[test]
fn a_mark_is_not_taken_off_a_note_by_naming_the_section_it_is_in() {
    let room = room();
    let body = BOOK.replace("## Day 3\n\n", "## Day 3\n\nBefore.\n\n");
    for body in [BOOK, &body] {
        let (who, doc) = (newer(), room.doc(body));
        flagged(&room, &doc, idea("pink", "Marked"), None);
        let section = listed(&room, &who, &doc)["items"][1].clone();
        assert_eq!(section["heading"], json!("Day 3"));
        let said = puts(&room, &who, &doc, &section, json!({"mark": null}));
        assert_eq!(
            (said.map_err(|fault| fault.why), marks_of(&room, &doc)),
            (Err(Refused::Invalid), 1),
            "{body}"
        );
    }
}

#[test]
fn the_mark_of_a_note_stays_on_its_twin_when_the_colour_of_one_changes() {
    let room = room();
    let twins = "---\nview: notes\n---\n\n> [!IDEA] pink\n> Same\n\n> [!IDEA] pink\n> Same\n";
    let (who, doc) = (newer(), room.doc(twins));
    flagged(&room, &doc, idea("pink", "Same"), None);
    let was = listed(&room, &who, &doc);
    let marked = |said: &Value| -> Vec<bool> {
        let all = said["items"].as_array().unwrap().iter();
        all.map(|one| one["pieces"][0]["mark"] != Value::Null)
            .collect()
    };
    assert_eq!(marked(&was), [true, true]);
    puts(&room, &who, &doc, &was["items"][1], json!({"hue": "blue"})).unwrap();
    assert_eq!(marked(&listed(&room, &who, &doc)), [true, true]);
}

fn instead_of(room: &Room, who: &Installed, instead: &str) -> Value {
    let doc = room.doc(SHEET);
    let on = idea("2026-12-20 09:30 · teal", "Bread");
    flagged(room, &doc, on, Some(instead.to_owned()));
    listed(room, who, &doc)["items"][1]["pieces"][0]["mark"]["instead"].clone()
}

#[test]
fn a_mark_says_the_same_of_what_is_out_of_reach_and_of_what_never_was() {
    let room = room();
    let folder = room.folder("Theirs", None);
    let secret = room.doc_in("# Secret plan\n\nx\n", Some(folder));
    let task = Ulid::generate();
    let d = TaskAdd::new("Secret task", "a0");
    crate::held(&room.session)
        .commit(Op::TaskAdd { id: task, d })
        .unwrap();
    let mine = room.folder("Mine", None);
    let who = next(within(mine));
    let mut who = who;
    for all in [&mut who.granted, &mut who.declared] {
        for one in all.iter_mut() {
            one.reach = Reach::Folder(mine.to_string());
        }
    }
    let told = |instead: &str| {
        let doc = room.doc_in(SHEET, Some(mine));
        let on = idea("2026-12-20 09:30 · teal", "Bread");
        flagged(&room, &doc, on, Some(instead.to_owned()));
        let said = listed(&room, &who, &doc);
        let one = &said["items"][1]["pieces"][0]["mark"]["instead"];
        (one["title"].clone(), one["gone"].clone())
    };
    let nothing = told("4nnctnme-0354");
    let no_task = told(&Ulid::generate().to_string());
    assert_eq!(told(&secret.file).0, Value::Null);
    assert_eq!(told(&task.to_string()).0, Value::Null);
    assert_eq!(
        (told(&secret.file), told(&task.to_string())),
        (nothing, no_task)
    );
}

#[test]
fn a_document_no_plugin_reads_is_told_as_one_it_cannot_find() {
    let room = room();
    let task = Ulid::generate();
    let d = TaskAdd::new("A task", "a0");
    crate::held(&room.session)
        .commit(Op::TaskAdd { id: task, d })
        .unwrap();
    let words = {
        let mut now = crate::held(&room.session);
        let made = tisty_core::docs::create(&now.paths.docs(), &now.config.device_id, "# W\n\nw\n")
            .unwrap();
        let id = Ulid::generate();
        let d = DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: None,
            said: None,
            file: made.id.clone(),
            order: made.id.clone(),
            folder: None,
            page_of: None,
            task_of: Some(task),
            edited: None,
            born_open: false,
        };
        now.commit(Op::DocAdd { id, d }).unwrap();
        made.id
    };
    let one = instead_of(&room, &newer(), &words);
    assert_eq!((&one["title"], &one["gone"]), (&Value::Null, &json!(true)));
}

#[test]
fn words_a_plugin_closes_well_never_take_the_notes_after_them_from_the_sheet() {
    let mut lost = Vec::new();
    for text in ["```\n~~~\n```", "```js x``` is code"] {
        let room = room();
        let (who, doc) = (newer(), room.doc(SHEET));
        let was = listed(&room, &who, &doc);
        let said = puts(&room, &who, &doc, &was["items"][0], json!({"text": text}));
        let now = listed(&room, &who, &doc);
        let many = now["items"].as_array().unwrap().len();
        if many != 4 {
            lost.push((text, said.is_ok(), many));
        }
    }
    assert_eq!(lost, []);
}

#[test]
fn a_document_does_not_become_a_sheet_of_notes_by_its_first_words() {
    let room = room();
    let body = "Hello.\n\n## A\n\na\n";
    let (who, doc) = (newer(), room.doc(body));
    let one = listed(&room, &who, &doc)["items"][0].clone();
    let text = "---\nview: notes\n---\n\nHello.";
    let said = puts(&room, &who, &doc, &one, json!({"text": text}));
    assert_eq!(
        (said.map_err(|fault| fault.why), room.body(&doc)),
        (Err(Refused::Unfit), body.to_owned())
    );
}

#[test]
fn a_step_of_the_ids_is_signed_by_the_plugin_that_made_it() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let one = listed(&room, &who, &doc)["items"][1].clone();
    let before = room.log().len();
    puts(&room, &who, &doc, &one, json!({"text": "x", "hue": "blue"})).unwrap();
    let log = room.log();
    let unsigned: Vec<String> = log[before..]
        .iter()
        .filter(|one| one.via.is_none())
        .map(|one| format!("{:?}", one.op))
        .collect();
    assert!(unsigned.is_empty(), "{unsigned:?}");
}

#[test]
fn a_document_out_of_reach_answers_as_one_that_never_was() {
    let room = room();
    let said = room.diary(&keeper(), "start").unwrap().said;
    let page = room.doc_of(&said["id"]);
    let year = {
        let now = crate::held(&room.session);
        let up = now.state.docs[&page.id].page_of.unwrap();
        now.state.docs[&up].file.clone()
    };
    let locked = room.doc(SHEET);
    room.lock(locked.id);
    let shelved = room.doc(SHEET);
    let trashed = room.doc(SHEET);
    {
        let mut now = crate::held(&room.session);
        now.commit(Op::DocArchive { id: shelved.id }).unwrap();
        let id = trashed.id;
        now.commit(Op::DocTrash { id, with: None }).unwrap();
    }
    let who = newer();
    let hand = typed(&who, "ideas");
    let before = room.log().len();
    let mut told = Vec::new();
    let files = [
        ("month", &page.file),
        ("year", &year),
        ("locked", &locked.file),
        ("archived", &shelved.file),
        ("trashed", &trashed.file),
    ];
    for (name, file) in files {
        // That of the year is asked for in a test of its own.
        for entry in ["0", "e000000000", "zz"].iter().filter(|_| name != "year") {
            let of = |file: &str| {
                let args = json!({"id": file, "entry": entry, "print": "x", "text": "y"});
                writes(&room, &who, Method::DocsUpdateEntry, &args, &hand).unwrap_err()
            };
            let (one, never) = (of(file), of("4nnctnme-0354"));
            if one != never {
                told.push(format!("{name} {entry}: {:?} not {:?}", one.why, never.why));
            }
        }
        for method in [Method::DocsListEntries, Method::DocsDraw] {
            let why = asks(&room, &who, method, json!({"id": file})).map_err(|one| one.why);
            if why != Err(Refused::Missing) {
                told.push(format!("{name} {method:?}: {why:?}"));
            }
        }
    }
    assert_eq!(room.log().len(), before);
    assert!(told.is_empty(), "{told:#?}");
}

#[test]
fn the_page_of_the_year_answers_as_one_that_never_was_to_who_cannot_read_the_diary() {
    let room = room();
    let said = room.diary(&keeper(), "start").unwrap().said;
    let page = room.doc_of(&said["id"]);
    let year = {
        let now = crate::held(&room.session);
        let up = now.state.docs[&page.id].page_of.unwrap();
        now.state.docs[&up].file.clone()
    };
    let who = newer();
    let args = json!({"id": year, "entry": "0", "print": "x", "text": "y"});
    let hand = typed(&who, "ideas");
    let fault = writes(&room, &who, Method::DocsUpdateEntry, &args, &hand).unwrap_err();
    assert_eq!(fault.why, Refused::Missing);
}

#[test]
fn two_changes_to_one_day_leave_the_words_of_the_day_after_it() {
    let room = room();
    let who = next(keeper());
    let said = room.diary(&who, "start").unwrap().said;
    let page = room.doc_of(&said["id"]);
    let title = room.body(&page).lines().next().unwrap().to_owned();
    let month = format!("{title}\n\n## Tuesday 29\n\nMine.\n\n## Monday 28\n\nWords of the 28.\n");
    on_disk(&room, &page, &month);
    let hand = typed(&who, "diary");
    for (text, refused) in [
        ("```js x``` is code", Some(Refused::Unfit)),
        ("Done.", None),
    ] {
        let day = listed(&room, &who, &page)["items"][0].clone();
        let args =
            json!({"id": page.file, "entry": day["entry"], "print": day["print"], "text": text});
        let made = writes(&room, &who, Method::DocsUpdateEntry, &args, &hand);
        assert_eq!(made.err().map(|one| one.why), refused);
    }
    let left = room.body(&page);
    assert!(left.contains("Words of the 28."), "{left:?}");
}

#[test]
fn one_made_for_the_first_api_changes_no_entry_without_the_hand_of_the_person() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    flagged(&room, &doc, idea("2026-12-20 09:30 · teal", "Bread"), None);
    let one = listed(&room, &who, &doc)["items"][1].clone();
    let before = room.log().len();
    let print = docs::print_of_text(SHEET);
    let args = json!({"id": doc.file, "entry": "1", "print": print, "text": "x"});
    let none = Hand::default();
    let fault = writes(&room, &scribe(), Method::DocsUpdateEntry, &args, &none).unwrap_err();
    assert_eq!(fault.why, Refused::Denied);
    let mut reader = newer();
    reader.granted.retain(|one| one.id != "docs.write");
    for to in [json!({"hue": "blue"}), json!({"mark": null})] {
        assert!(puts(&room, &reader, &doc, &one, to).is_err());
    }
    assert_eq!((room.log().len(), room.body(&doc)), (before, SHEET.into()));
    assert_eq!(marks_of(&room, &doc), 1);
}

#[test]
fn a_colour_or_a_mark_goes_through_the_checks_of_the_words() {
    let room = room();
    let agents = room.folder("AGENTS", Some("robot"));
    let card = "---\nagent: rule\nview: notes\n---\n\n> [!IDEA] pink\n> Rule\n";
    let mut who = newer();
    for id in ["docs.locked", "docs.agents"] {
        let one = grant(id, Reach::Everything);
        who.declared.push(one.clone());
        who.granted.push(one);
    }
    let docs = [
        ("agents", room.doc_in(card, Some(agents))),
        ("claimed", room.doc(card)),
        ("linked", room.doc(SHEET)),
        ("locked", room.doc(SHEET)),
        ("archived", room.doc(SHEET)),
    ];
    book_of(&room, "another-plugin", &here(), &docs[2].1);
    room.lock(docs[3].1.id);
    let id = docs[4].1.id;
    crate::held(&room.session)
        .commit(Op::DocArchive { id })
        .unwrap();
    let mut passed = Vec::new();
    for (name, doc) in &docs {
        let body = room.body(doc);
        let nth = usize::from(body == SHEET);
        let on = brainstorm::ideas_on(&body).remove(0);
        flagged(&room, doc, on, None);
        let marks = marks_of(&room, doc);
        let one = json!({"entry": nth.to_string(), "print": docs::print_of_text(&body)});
        for to in [json!({"hue": "blue"}), json!({"mark": null})] {
            if puts(&room, &who, doc, &one, to.clone()).is_ok()
                || room.body(doc) != body
                || marks_of(&room, doc) != marks
            {
                passed.push(format!("{name} {to}"));
            }
        }
    }
    assert!(passed.is_empty(), "{passed:?}");
}

fn rolls(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |most| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % most as u64).unwrap()
    }
}

#[test]
fn an_id_given_of_words_written_by_another_program_never_goes_to_a_note_put_in_later() {
    let room = room();
    let (who, sheet) = (newer(), "---\nview: notes\n---\n\n> [!IDEA]\n> One\n");
    let doc = room.doc(sheet);
    room.person_writes(&doc, &sheet.replace("One", "One, mine"));
    let first = room.body(&doc);
    listed(&room, &who, &doc);
    on_disk(&room, &doc, &format!("{first}\n> [!IDEA]\n> Two\n"));
    let two = listed(&room, &who, &doc)["items"][1]["entry"].clone();
    on_disk(
        &room,
        &doc,
        &format!("{first}\n> [!IDEA]\n> Three\n\n> [!IDEA]\n> Two\n"),
    );
    let now = listed(&room, &who, &doc);
    let says = |nth: usize| &now["items"][nth]["pieces"][0]["text"]["text"];
    assert_eq!((says(1), says(2)), (&json!("Three"), &json!("Two")));
    let led = [1, 2].map(|nth| now["items"][nth]["entry"] == two);
    assert!(!led[0], "the id of Two leads to Three: {now:#}");
}

/// The word that tells a note from any other, which no change here takes from it.
fn tag_of(said: &str) -> Option<String> {
    let mut words = said.split(|one: char| !one.is_ascii_alphanumeric());
    words
        .find(|one| one.starts_with("tag") && one.len() > 3)
        .map(str::to_owned)
}

fn another_writes(room: &Room, doc: &Doc, body: &str, noticed: bool) {
    on_disk(room, doc, body);
    if noticed {
        crate::held(&room.session).reread(&doc.file, body);
    }
}

#[test]
fn fuzz_an_id_leads_to_its_own_note_through_changes_by_plugin_and_by_another_program() {
    an_id_leads_to_its_own_note(false);
}

#[test]
fn fuzz_an_id_leads_to_its_own_note_once_tisty_notices_what_the_other_program_wrote() {
    an_id_leads_to_its_own_note(true);
}

fn an_id_leads_to_its_own_note(noticed: bool) {
    let heads = ["", " pink", " 2026-12-20 09:30 · teal", " Title", " blue"];
    let mut wrong = Vec::new();
    let mut nowhere = 0;
    for seed in 1..=8_u64 {
        let mut roll = rolls(seed * 7919);
        let room = room();
        let who = newer();
        let mut tags = 0;
        let mut note = |roll: &mut dyn FnMut(usize) -> usize| {
            tags += 1;
            format!("> [!IDEA]{}\n> say tag{tags}", heads[roll(heads.len())])
        };
        let mut notes: Vec<String> = (0..4).map(|_| note(&mut roll)).collect();
        let whole = |notes: &[String]| format!("---\nview: notes\n---\n\n{}\n", notes.join("\n\n"));
        let doc = room.doc(&whole(&notes));
        let mut known: BTreeMap<String, String> = BTreeMap::new();
        let mut steps = vec![whole(&notes)];
        for _ in 0..12 {
            let said = listed(&room, &who, &doc);
            for one in said["items"].as_array().unwrap() {
                let words = one["pieces"][0]["text"]["text"].as_str().unwrap();
                let tag = tag_of(words).unwrap();
                let id = one["entry"].as_str().unwrap().to_owned();
                let was = known.entry(id.clone()).or_insert_with(|| tag.clone());
                if *was != tag {
                    wrong.push(format!("{seed} {id}: {was} is now {tag} {steps:#?}"));
                }
            }
            let nth = roll(notes.len());
            match roll(6) {
                0 => {
                    let at = roll(notes.len() + 1);
                    notes.insert(at, note(&mut roll));
                    another_writes(&room, &doc, &whole(&notes), noticed);
                }
                1 if notes.len() > 1 => {
                    notes.remove(nth);
                    another_writes(&room, &doc, &whole(&notes), noticed);
                }
                2 => {
                    let one = notes.remove(nth);
                    let at = roll(notes.len() + 1);
                    notes.insert(at, one);
                    another_writes(&room, &doc, &whole(&notes), noticed);
                }
                3 => {
                    notes[nth].push_str(" more");
                    another_writes(&room, &doc, &whole(&notes), noticed);
                }
                _ => {
                    let one = &said["items"][nth];
                    let words = one["pieces"][0]["text"]["text"].as_str().unwrap();
                    let to = match roll(3) {
                        0 => json!({"text": format!("{words} plus")}),
                        1 => json!({"hue": "violet"}),
                        _ => json!({"hue": "lime", "text": format!("{words} both")}),
                    };
                    let told = puts(&room, &who, &doc, one, to).unwrap();
                    if told["entry"]["entry"] != one["entry"] {
                        nowhere += 1;
                    }
                    let body = room.body(&doc);
                    let from = body.find("> [!IDEA]").unwrap();
                    notes = body[from..]
                        .trim_end()
                        .split("\n\n")
                        .map(str::to_owned)
                        .collect();
                }
            }
            steps.push(whole(&notes));
        }
    }
    assert!(
        wrong.is_empty() && nowhere == 0,
        "{nowhere} {}\n{}",
        wrong.len(),
        wrong.first().cloned().unwrap_or_default()
    );
}

#[test]
fn a_stale_print_never_writes_over_words_the_plugin_did_not_see() {
    let room = room();
    let (who, doc) = (newer(), room.doc(SHEET));
    let was = listed(&room, &who, &doc);
    for (nth, old, new) in [
        (0, "Loose.", "Loose, and mine."),
        (1, "> Bread", "> Bread and mine"),
        (2, "> milk", "> milk\n\nmine under it"),
        (2, "Groceries", "Mine"),
        (3, "lime", "lime · left"),
    ] {
        let body = SHEET.replace(old, new);
        on_disk(&room, &doc, &body);
        for to in [
            json!({"text": "x"}),
            json!({"hue": "blue"}),
            json!({"text": "x", "hue": "pink"}),
        ] {
            let said = puts(&room, &who, &doc, &was["items"][nth], to);
            assert!(said.is_err(), "{new}");
            assert_eq!(room.body(&doc), body);
        }
    }
}

#[test]
fn a_note_of_two_alike_is_never_changed_for_the_other() {
    let room = room();
    let twins = "---\nview: notes\n---\n\n> [!IDEA] pink\n> Same\n\n> [!IDEA] blue\n> Between\n\n> [!IDEA] pink\n> Same\n";
    let (who, doc) = (newer(), room.doc(twins));
    let was = listed(&room, &who, &doc);
    let first = was["items"][0].clone();
    // Another program takes the first of them out.
    on_disk(
        &room,
        &doc,
        &twins.replacen("> [!IDEA] pink\n> Same\n\n", "", 1),
    );
    let left = room.body(&doc);
    let said = puts(&room, &who, &doc, &first, json!({"text": "Mine"}));
    assert_eq!(
        (said.map_err(|one| one.why), room.body(&doc)),
        (Err(Refused::Missing), left)
    );
}

#[test]
fn a_day_changes_only_by_the_hand_of_the_person_and_any_other_entry_with_no_click() {
    let room = room();
    let who = next(keeper());
    let page = room.doc_of(&room.diary(&who, "Mine").unwrap().said["id"]);
    let day = listed(&room, &who, &page)["items"][0].clone();
    let none = Hand::default();
    let with = |doc: &Doc, one: &Value| json!({"id": doc.file, "entry": one["entry"], "print": one["print"], "text": "Other"});
    let fault = writes(
        &room,
        &who,
        Method::DocsUpdateEntry,
        &with(&page, &day),
        &none,
    );
    assert_eq!(fault.unwrap_err().why, Refused::Denied);
    assert!(room.body(&page).contains("Mine"));

    let doc = room.doc(SHEET);
    let one = listed(&room, &newer(), &doc)["items"][1].clone();
    writes(
        &room,
        &newer(),
        Method::DocsUpdateEntry,
        &with(&doc, &one),
        &none,
    )
    .unwrap();
    assert!(room.body(&doc).contains("> Other"));
}
