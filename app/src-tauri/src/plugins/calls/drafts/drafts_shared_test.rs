use super::*;

#[test]
fn the_same_words_again_after_an_undo_are_written() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let print = room.print(&doc);
    let mine = BODY.replace("two", "two, mine");
    let ask = || said!({ "to": of(&doc), "text": mine, "print": print });
    let draft = held_as(&room, &who, PAGE, ask());
    assert_eq!(save(&room, &who, PAGE, &draft).unwrap()["answer"], "done");
    room.else_writes(&doc, BODY);
    assert_eq!(room.print(&doc), print, "undone");
    room.drafts
        .read_again(&key_of(&whose(&who)), PAGE.name, &print);
    let draft = held_as(&room, &who, PAGE, ask());
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    assert_eq!(room.body(&doc), mine);
    let gone = BODY.replace("two", "").replace("\n\n\n", "\n");
    let doc = room.doc(BODY);
    let print = room.print(&doc);
    let ask = || said!({ "to": of(&doc), "text": gone, "print": print });
    let draft = held_as(&room, &who, PAGE, ask());
    save(&room, &who, PAGE, &draft).unwrap();
    room.else_writes(&doc, BODY);
    room.drafts
        .read_again(&key_of(&whose(&who)), PAGE.name, &print);
    let more = gone.replace("one", "one, more");
    let args = said!({ "to": of(&doc), "text": more, "print": print });
    let draft = held_as(&room, &who, PAGE, args);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    assert_eq!(room.body(&doc), more, "what was taken out came back");
}

fn held_words(room: &Room, who: &Installed) -> BTreeSet<String> {
    let all = room.drafts.all(&key_of(&whose(who))).unwrap();
    all.iter().flat_map(|one| words(&one.text)).collect()
}

#[test]
fn what_is_held_is_still_there_once_its_plugin_is_reviewed() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let text = BODY.replace("one", "one, mine");
    let args = said!({ "to": of(&doc), "text": text, "print": room.print(&doc) });
    held_as(&room, &who, PAGE, args);
    let updated = plugin("scribe", Provenance::Reviewed, &[DOCS, "docs.read"]);
    room.again();
    turned(&paths_of(&room.session), &who, &updated);
    room.begins(&updated);
    assert_eq!(room.body(&doc), text);
    assert!(room.drafts.left().unwrap().is_empty());
}

#[test]
fn what_an_update_cut_halfway_leaves_is_kept_for_the_person() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let args = said!({ "to": of(&doc), "text": "mine", "print": room.print(&doc) });
    held_as(&room, &who, PAGE, args);
    room.again();
    room.begins(&plugin(
        "scribe",
        Provenance::Reviewed,
        &[DOCS, "docs.read"],
    ));
    assert_eq!(room.body(&doc), BODY);
    assert_eq!(room.drafts.left().unwrap()[0].text, "mine");
}

#[test]
fn one_removed_by_a_tisty_that_knows_no_drafts_leaves_none_to_the_next_of_its_id() {
    let mut room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let args = said!({ "to": of(&doc), "text": "private words", "print": room.print(&doc) });
    held_as(&room, &who, PAGE, args);
    let next = Installed {
        name: "Another".to_owned(),
        print: "def".to_owned(),
        ..scribe()
    };
    room.again();
    left_behind(&paths_of(&room.session).private(), &next.id);
    let read = room.texts(&next);
    room.begins(&next);
    assert!(read.is_empty(), "it reads {read:?}");
    assert_eq!(room.body(&doc), BODY);
}

#[test]
fn a_new_entry_like_one_taken_out_long_ago_still_goes_in_after_a_cut() {
    let mut room = room();
    let who = scribe();
    let first = said!({ "to": new_of("ideas", false), "text": "again" });
    let first = held_as(&room, &who, PAGE, first);
    save(&room, &who, PAGE, &first).unwrap();
    let file = {
        let now = held(&room.session);
        let of = |kept: &&Kept| policy::class_unread(&now.state, kept) == "ideas";
        now.state.papers().find(of).unwrap().file.clone()
    };
    let without = room.body(&file).replace("again", "other");
    room.else_writes(&file, &without);
    let args = said!({ "to": new_of("ideas", false), "text": "again" });
    let draft = held_as(&room, &who, PAGE, args);
    new_sent_and_cut(&room, &who, &draft, false);
    room.again();
    room.begins(&who);
    assert_eq!(room.body(&file).matches("again").count(), 1);
}

#[test]
fn what_is_held_fits_where_it_is_going() {
    let room = room();
    let who = scribe();
    let doc = room.doc(BODY);
    let long = "漢".repeat(180_000);
    for to in [of(&doc), said!({ "kind": "ideas", "title": "Ideas" })] {
        let mut args = said!({ "to": to, "text": long });
        if to["of"].is_object() {
            args["print"] = room.print(&doc).into();
        }
        let Ok(one) = room.call(&who, PAGE, "drafts.hold", args) else {
            continue;
        };
        let saved = save(&room, &who, PAGE, one["draft"].as_str().unwrap());
        assert!(saved.is_ok(), "held, and never to be saved: {saved:?}");
    }
}

#[test]
fn two_pages_near_the_limit_may_both_go_on() {
    let room = room();
    let who = scribe();
    let body = format!("top\n\n{}\n\nend\n", "x".repeat(199_900));
    let doc = room.doc(&body);
    let print = room.print(&doc);
    let more = |at: &str| body.replace(at, &format!("{at} {}", "w".repeat(60)));
    let hold = |name, text: String, print: &str| {
        let args = said!({ "to": of(&doc), "text": text, "print": print });
        room.call(&who, Page::one(name), "drafts.hold", args)
    };
    hold("a", more("top"), &print).unwrap();
    let both = hold("b", more("end"), &print).unwrap();
    let text = both["text"].as_str().unwrap().to_owned();
    let on = hold(
        "b",
        text.replace("end", "end!"),
        both["print"].as_str().unwrap(),
    );
    assert!(on.is_ok(), "{:?}", on.err());
}

#[test]
fn a_new_entry_taken_out_before_the_next_start_stays_out() {
    let mut room = room();
    let who = scribe();
    let first = said!({ "to": new_of("ideas", false), "text": "first" });
    let first = held_as(&room, &who, PAGE, first);
    save(&room, &who, PAGE, &first).unwrap();
    let args = said!({ "to": new_of("ideas", false), "text": "regretted" });
    let draft = held_as(&room, &who, PAGE, args);
    new_sent_and_cut(&room, &who, &draft, true);
    let file = {
        let now = held(&room.session);
        let of = |kept: &&Kept| policy::class_unread(&now.state, kept) == "ideas";
        now.state.papers().find(of).unwrap().file.clone()
    };
    let other = plugin("other", Provenance::Loose, &[DOCS, "docs.read"]);
    let body = room.body(&file).replace("regretted", "");
    written_by(&room, &other, &file, &body);
    room.again();
    room.begins(&who);
    let body = room.body(&file);
    assert!(!body.contains("regretted"), "{body}");
}

/// As `crossed`, with the document locked, archived, in the trash and back while its sheets go on.
fn away(seed: u64, steps: usize) -> Result<(), String> {
    let mut room = room();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let doc = room.doc(&format!("{START}{STAYS}"));
    let all = ["scribe", "other"].map(|id| plugin(id, Provenance::Loose, &[DOCS, "docs.read"]));
    let mut sheets: Vec<Sheet> = Vec::new();
    let (mut count, mut owed) = (0, BTreeSet::new());
    let mut gone: Option<Op> = None;
    let mut story = Vec::new();
    for _ in 0..steps {
        let at = dice.roll(sheets.len().max(1));
        match dice.roll(30) {
            roll if sheets.is_empty() || (roll < 3 && sheets.len() < 4) => {
                if gone.is_none() {
                    sheets.push(opened(&room, &all, &doc, &mut dice, &mut count));
                }
            }
            0..17 => {
                count += 1;
                let sheet = &mut sheets[at];
                sheet.text = typed(&mut dice, &sheet.text, &format!("w{count:04}"));
                let mut args = said!({ "to": of(&doc), "text": sheet.text, "print": sheet.print });
                if let Some(draft) = &sheet.draft {
                    args["draft"] = draft.as_str().into();
                }
                let said = room.call(&all[sheet.who], Page::one(&sheet.name), "drafts.hold", args);
                story.push(format!("{} types {:?}: {said:?}", sheet.name, sheet.text));
                let Ok(one) = said else { continue };
                owed.extend(words(&sheet.text));
                sheet.draft = one["draft"].as_str().map(str::to_owned);
                if dice.roll(2) == 0 {
                    sheet.text = flat(one["text"].as_str().unwrap());
                    sheet.print = one["print"].as_str().unwrap().to_owned();
                }
            }
            17..20 => {
                let sheet = &mut sheets[at];
                let Some(draft) = &sheet.draft else { continue };
                let saved = save(&room, &all[sheet.who], Page::one(&sheet.name), draft);
                story.push(format!("{} saves: {saved:?}", sheet.name));
                let body = room.body(&doc);
                if saved.is_ok_and(|one| one["answer"] == "done")
                    && words(&sheet.text).is_subset(&words(&body))
                {
                    sheet.text = flat(&body);
                    sheet.print = docs::print_of_text(&body);
                    sheet.draft = None;
                    let who = key_of(&whose(&all[sheet.who]));
                    room.drafts.read_again(&who, &sheet.name, &sheet.print);
                }
            }
            20..22 => {
                let sheet = sheets.remove(at);
                room.closes(&all[sheet.who], &sheet.name);
                story.push(format!("{} closes", sheet.name));
            }
            22..24 if gone.is_none() => {
                count += 1;
                let word = format!("w{count:04}");
                let body = typed(&mut dice, &room.body(&doc), &word);
                written_by(&room, &all[dice.roll(2)], &doc, &body);
                owed.insert(word);
                story.push(format!("somebody else writes {body:?}"));
            }
            24..28 => {
                let mut now = held(&room.session);
                let id = now
                    .state
                    .papers()
                    .find(|one| one.file == doc)
                    .map(|one| one.id);
                let op = match gone.take() {
                    Some(back) => back,
                    None => {
                        let id = id.unwrap();
                        let (op, back) = match dice.roll(3) {
                            0 => (Op::DocLock { id }, Op::DocUnlock { id }),
                            1 => (Op::DocArchive { id }, Op::DocUnarchive { id }),
                            _ => (Op::DocTrash { id, with: None }, Op::DocRestore { id }),
                        };
                        gone = Some(back);
                        op
                    }
                };
                story.push(format!("{op:?}"));
                now.commit(op).unwrap();
            }
            28 => {
                sheets.clear();
                room.again();
                for who in &all {
                    room.begins(who);
                }
                story.push("cut".into());
            }
            _ => {}
        }
        let body = room.body(&doc);
        let mut there = words(&body);
        all.iter()
            .for_each(|who| there.extend(held_words(&room, who)));
        let lost: Vec<_> = owed.difference(&there).collect();
        let twice = words(&body)
            .into_iter()
            .find(|word| body.matches(word.as_str()).count() > 1);
        if !lost.is_empty() || twice.is_some() {
            return Err(format!(
                "{seed}: lost {lost:?}, twice {twice:?}\n{}\n{body:?}",
                story.join("\n")
            ));
        }
    }
    Ok(())
}

#[test]
fn a_document_that_goes_away_and_comes_back_loses_no_word() {
    let mut wrong: Vec<String> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..4u64)
            .map(|hand| {
                scope.spawn(move || {
                    let mine = (1..=100u64).filter(|seed| seed % 4 == hand);
                    mine.filter_map(|seed| away(seed, 60).err())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hands
            .into_iter()
            .flat_map(|one| one.join().unwrap())
            .collect()
    });
    wrong.sort_by_key(String::len);
    assert!(
        wrong.is_empty(),
        "{} of 100; the shortest: {}",
        wrong.len(),
        wrong[0]
    );
}

struct Window {
    name: String,
    fenced: Fenced,
    text: String,
    draft: Option<String>,
}

fn in_window<T>(room: &Room, who: &Installed, one: &Window, run: impl FnOnce(&Desk<'_>) -> T) -> T {
    room.at(who, Page::one(&one.name), |desk| {
        run(&Desk {
            blocks: Blocks::Open(Box::new(one.fenced.clone())),
            kept: desk.kept.clone(),
            ..*desk
        })
    })
}

/// Windows over blocks that say the same, with blocks put in above them, words by others, closes and cuts.
fn blocks_crossed(seed: u64, steps: usize) -> Result<(), String> {
    let mut room = room();
    let who = drawer();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let doc = room.doc(&"```board\nsame\n```\n\ntext\n\n".repeat(3));
    let mut windows: Vec<Window> = Vec::new();
    let (mut count, mut owed) = (0, BTreeSet::new());
    let mut story = Vec::new();
    for _ in 0..steps {
        let at = dice.roll(windows.len().max(1));
        match dice.roll(24) {
            roll if windows.is_empty() || (roll < 3 && windows.len() < 3) => {
                count += 1;
                let many = sought_in(&room.body(&doc), Seek::Fence("board")).len();
                let nth = dice.roll(many);
                let fenced = room.fenced(&doc, nth);
                let text = fenced.was.clone();
                let name = format!("window{count}");
                story.push(format!("{name} over {nth}"));
                windows.push(Window {
                    name,
                    fenced,
                    text,
                    draft: None,
                });
            }
            0..12 => {
                count += 1;
                let one = &mut windows[at];
                one.text = format!("{}\nw{count:04}\n", one.text.trim_end());
                let mut args = said!({ "to": { "block": "open" }, "text": one.text });
                if let Some(draft) = &one.draft {
                    args["draft"] = draft.as_str().into();
                }
                let said = in_window(&room, &who, one, |desk| desk.answered("drafts.hold", &args));
                let said = said.map(|(value, _)| value).map_err(|fault| fault.why);
                story.push(format!("{} types {:?}: {said:?}", one.name, one.text));
                let Ok(said) = said else { continue };
                owed.extend(words(&one.text));
                one.draft = said["draft"].as_str().map(str::to_owned);
            }
            12..16 => {
                let one = &mut windows[at];
                let Some(draft) = &one.draft else { continue };
                let args = said!({ "draft": draft });
                let said = in_window(&room, &who, one, |desk| desk.answered("drafts.save", &args));
                let done = said.map(|(value, _)| value["answer"].clone());
                story.push(format!(
                    "{} saves: {:?}",
                    one.name,
                    done.as_ref().map_err(|f| &f.why)
                ));
                if done.is_ok_and(|one| one == "done") {
                    windows.remove(at);
                }
            }
            16..18 => {
                let one = windows.remove(at);
                room.closes(&who, &one.name);
                story.push(format!("{} closes", one.name));
            }
            18..22 => {
                count += 1;
                let body = room.body(&doc);
                let all = sought_in(&body, Seek::Fence("board"));
                let one = &all[dice.roll(all.len())];
                let start = body[..one.at.start].rfind("```board").unwrap_or(0);
                let new = match dice.roll(2) {
                    0 => format!(
                        "{}```board\nsame\n```\n\n{}",
                        &body[..start],
                        &body[start..]
                    ),
                    _ => {
                        owed.insert(format!("w{count:04}"));
                        let from = start + "```board\n".len();
                        format!("{}w{count:04}\n{}", &body[..from], &body[from..])
                    }
                };
                story.push(format!("somebody else writes {new:?}"));
                written_by(
                    &room,
                    &plugin("other", Provenance::Loose, &[DOCS, "docs.read"]),
                    &doc,
                    &new,
                );
            }
            22 => {
                windows.clear();
                room.again();
                room.begins(&who);
                story.push("cut".into());
            }
            _ => {}
        }
        let body = room.body(&doc);
        let mut there = words(&body);
        there.extend(held_words(&room, &who));
        let lost: Vec<_> = owed.difference(&there).collect();
        if !lost.is_empty() {
            return Err(format!(
                "{seed}: lost {lost:?}\n{}\n{body:?}",
                story.join("\n")
            ));
        }
    }
    Ok(())
}

#[test]
fn windows_over_blocks_that_say_the_same_lose_no_word() {
    let mut wrong: Vec<String> = (1..=60u64)
        .filter_map(|seed| blocks_crossed(seed, 50).err())
        .collect();
    wrong.sort_by_key(String::len);
    assert!(
        wrong.is_empty(),
        "{} of 60; the shortest: {}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn pages_that_write_at_the_same_time_lose_no_word_they_were_told_of() {
    for round in 0..6u64 {
        let mut room = room();
        let doc = room.doc(&format!("{START}{STAYS}"));
        let who = scribe();
        let owed = Mutex::new(BTreeSet::new());
        std::thread::scope(|scope| {
            for hand in 0..4u64 {
                let (room, doc, who, owed) = (&room, &doc, &who, &owed);
                scope.spawn(move || {
                    let mut dice = Dice(hand * 31 + round * 7 + 77);
                    let name = format!("page{hand}");
                    let page = Page::one(&name);
                    let mut text = room.body(doc);
                    let mut print = docs::print_of_text(&text);
                    let mut draft: Option<String> = None;
                    for turn in 0..30 {
                        let word = format!("w{hand}{turn:03}");
                        text = typed(&mut dice, &text, &word);
                        let mut args = said!({ "to": of(doc), "text": text, "print": print });
                        if let Some(draft) = &draft {
                            args["draft"] = draft.as_str().into();
                        }
                        let Ok(one) = room.call(who, page, "drafts.hold", args) else {
                            text = room.body(doc);
                            print = docs::print_of_text(&text);
                            draft = None;
                            continue;
                        };
                        owed.lock().unwrap().extend(words(&text));
                        text = one["text"].as_str().unwrap().to_owned();
                        print = one["print"].as_str().unwrap().to_owned();
                        draft = one["draft"].as_str().map(str::to_owned);
                        if dice.roll(3) == 0 {
                            let _ = save(room, who, page, draft.as_deref().unwrap());
                        }
                        if dice.roll(5) == 0 {
                            drop(room.closes(who, &name));
                            text = room.body(doc);
                            print = docs::print_of_text(&text);
                            draft = None;
                        }
                    }
                });
            }
            let (room, doc, owed) = (&room, &doc, &owed);
            scope.spawn(move || {
                let other = plugin("other", Provenance::Loose, &[DOCS, "docs.read"]);
                for turn in 0..20 {
                    let word = format!("w9{turn:03}");
                    let mut dice = Dice(turn + round + 3);
                    let body = room.body(doc);
                    let text = typed(&mut dice, &body, &word);
                    let args =
                        said!({ "id": doc, "text": text, "print": docs::print_of_text(&body) });
                    let method = tisty_plugin::bridge::Method::DocsUpdate;
                    if writing::testing::call(
                        &room.session,
                        &other,
                        method,
                        &args,
                        &Hand::default(),
                        &|| false,
                    )
                    .is_ok()
                    {
                        owed.lock().unwrap().insert(word);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(3));
                }
            });
        });
        for after in ["at once", "after a start"] {
            let body = room.body(&doc);
            let mut there = words(&body);
            there.extend(held_words(&room, &who));
            let owed = owed.lock().unwrap();
            let lost: Vec<_> = owed.difference(&there).collect();
            assert!(
                lost.is_empty(),
                "{round} {after}: lost {lost:?} of {}",
                owed.len()
            );
            drop(owed);
            room.again();
            room.begins(&who);
        }
    }
}

const LINES: &str = "# Book\n\nfirst\n\nsecond\n";

fn hold_of(
    room: &Room,
    page: Page<'_>,
    doc: &str,
    (text, print): (&str, &str),
    draft: Option<&str>,
) -> String {
    let mut args = said!({ "to": of(doc), "text": text, "print": print });
    if let Some(draft) = draft {
        args["draft"] = draft.into();
    }
    held_as(room, &scribe(), page, args)
}

#[test]
fn a_page_that_goes_on_after_its_save_does_not_take_out_what_the_other_page_typed() {
    for (names, after) in [(true, true), (false, true), (true, false), (false, false)] {
        let room = room();
        let who = scribe();
        let doc = room.doc(LINES);
        let was = room.print(&doc);
        let mine = LINES.replace("first", "first, mine");
        let draft = hold_of(&room, PAGE, &doc, (&mine, &was), None);
        let others = LINES.replace("second", "second, others");
        hold_of(&room, Page::one("other"), &doc, (&others, &was), None);
        let saved = save(&room, &who, PAGE, &draft).unwrap();
        assert!(room.body(&doc).contains("others"));

        let print = match after {
            true => saved["print"].as_str().unwrap(),
            false => &was,
        };
        let more = mine.replace("mine", "mine and more");
        let named = names.then_some(draft.as_str());
        let next = hold_of(&room, PAGE, &doc, (&more, print), named);
        save(&room, &who, PAGE, &next).unwrap();
        let both = more.replace("second", "second, others");
        assert_eq!(room.body(&doc), both, "{names} {after}");
    }
}

#[test]
fn a_save_said_twice_does_not_tell_a_print_the_page_never_read() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let mine = LINES.replace("first", "first, mine");
    let draft = hold_of(&room, PAGE, &doc, (&mine, &room.print(&doc)), None);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    let theirs = mine.replace("second", "second, theirs");
    room.else_writes(&doc, &theirs);
    let again = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(again, saved);

    let more = mine.replace("mine", "mine and more");
    let next = (more.as_str(), again["print"].as_str().unwrap());
    let next = hold_of(&room, PAGE, &doc, next, None);
    save(&room, &who, PAGE, &next).unwrap();
    assert_eq!(room.body(&doc), theirs.replace("mine", "mine and more"));
}

#[test]
fn a_page_that_saves_a_draft_it_only_read_does_not_take_out_what_was_typed_in_it_since() {
    for reads in [true, false] {
        let room = room();
        let who = scribe();
        let doc = room.doc(LINES);
        let was = room.print(&doc);
        let other = Page::one("other");
        let mine = LINES.replace("first", "first, mine");
        let draft = hold_of(&room, other, &doc, (&mine, &was), None);
        if reads {
            assert_eq!(room.items(&who, PAGE).len(), 1);
        }
        let others = mine.replace("second", "second, others");
        hold_of(&room, other, &doc, (&others, &was), Some(&draft));
        let saved = save(&room, &who, PAGE, &draft).unwrap();
        let print = saved["print"].as_str().unwrap();
        let more = mine.replace("mine", "mine and more");
        let next = hold_of(&room, PAGE, &doc, (&more, print), Some(&draft));
        let answer = save(&room, &who, PAGE, &next).unwrap()["answer"].clone();
        match reads {
            true => assert_eq!(room.body(&doc), others.replace("mine", "mine and more")),
            // Nobody knows what it had: it waits, and takes nothing out.
            false => assert_eq!((answer, room.body(&doc)), ("waiting".into(), others)),
        }
    }
}

#[test]
fn words_put_back_after_somebody_took_them_out_go_in_again() {
    for named in [true, false] {
        let room = room();
        let who = scribe();
        let doc = room.doc(LINES);
        let mine = LINES.replace("first", "first, mine");
        let draft = hold_of(&room, PAGE, &doc, (&mine, &room.print(&doc)), None);
        save(&room, &who, PAGE, &draft).unwrap();
        let without = LINES.replace("second", "second, theirs");
        room.else_writes(&doc, &without);
        let print = room.print(&doc);
        room.drafts
            .read_again(&key_of(&whose(&who)), PAGE.name, &print);

        let back = mine.replace("second", "second, theirs");
        let draft = named.then_some(draft.as_str());
        let next = hold_of(&room, PAGE, &doc, (&back, &print), draft);
        assert_eq!(save(&room, &who, PAGE, &next).unwrap()["answer"], "done");
        assert_eq!(room.body(&doc), back);
        room.else_writes(&doc, &without);
        let next = hold_of(&room, PAGE, &doc, (&mine, &print), Some(&next));
        assert_eq!(save(&room, &who, PAGE, &next).unwrap()["answer"], "done");
        assert_eq!(room.body(&doc), mine);
    }
}

#[test]
fn a_page_that_types_through_its_save_keeps_what_another_wrote_though_it_is_told_of_it() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let print = room.print(&doc);
    let mine = LINES.replace("first", "first, mine");
    let draft = hold_of(&room, PAGE, &doc, (&mine, &print), None);
    room.else_writes(&doc, &LINES.replace("second", "second, theirs"));
    let sent = room.drafts.one(&key_of(&whose(&who)), &draft).unwrap();
    assert!(doc_written_and_cut(&room, &who, &draft));
    let during = mine.replace("mine", "mine and more");
    hold_of(&room, PAGE, &doc, (&during, &print), Some(&draft));
    room.at(&who, PAGE, |desk| desk.kept.landed(&sent, None));
    let told = room.print(&doc);
    room.drafts
        .read_again(&key_of(&whose(&who)), PAGE.name, &told);

    let after = mine.replace("mine", "mine and more yet");
    let next = hold_of(&room, PAGE, &doc, (&after, &told), None);
    assert_eq!(save(&room, &who, PAGE, &next).unwrap()["answer"], "done");
    assert_eq!(room.body(&doc), after.replace("second", "second, theirs"));
}

#[test]
fn an_older_page_that_types_during_a_save_takes_out_nothing_it_never_read() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let was = room.print(&doc);
    let theirs = LINES.replace("first", "first, theirs");
    room.else_writes(&doc, &theirs);
    let mine = theirs.replace("second", "second, mine");
    let draft = hold_of(&room, PAGE, &doc, (&mine, &room.print(&doc)), None);
    let out = room.drafts.one(&key_of(&whose(&who)), &draft).unwrap();
    let older = LINES.replace("# Book", "# Book, hers");
    let held = hold_of(&room, Page::one("older"), &doc, (&older, &was), None);
    assert_eq!(held, draft);
    let saved = room.at(&who, PAGE, |desk| desk.in_doc(&out, &doc, Some(theirs)));
    assert!(saved.is_ok());
    assert_eq!(room.body(&doc), mine);

    save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(room.body(&doc), mine.replace("# Book", "# Book, hers"));
}

#[test]
fn a_page_that_reads_the_document_after_its_drafts_takes_out_nothing_typed_since() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let was = room.print(&doc);
    let other = Page::one("other");
    let more = LINES.replace("first", "first, more");
    let draft = hold_of(&room, other, &doc, (&more, &was), None);
    assert_eq!(room.items(&who, PAGE).len(), 1);

    let saved = LINES.replace("# Book", "# Book, saved");
    hold_of(&room, other, &doc, (&saved, &was), Some(&draft));
    let print = save(&room, &who, other, &draft).unwrap()["print"].clone();
    let print = print.as_str().unwrap();
    assert_eq!(room.body(&doc), saved);
    let back = saved.replace("first", "first, more");
    hold_of(&room, other, &doc, (&back, print), Some(&draft));

    let mine = saved.replace("second", "second, mine");
    let next = hold_of(&room, PAGE, &doc, (&mine, print), None);
    save(&room, &who, PAGE, &next).unwrap();
    assert_eq!(room.body(&doc), back.replace("second", "second, mine"));
}

#[test]
fn a_page_that_saves_a_listed_draft_saved_already_goes_on_from_what_it_was_given() {
    for reads in [false, true] {
        let room = room();
        let who = scribe();
        let doc = room.doc(LINES);
        let was = room.print(&doc);
        let mine = LINES.replace("first", "first, mine");
        let other = Page::one("other");
        let draft = hold_of(&room, other, &doc, (&mine, &was), None);
        assert_eq!(room.items(&who, PAGE).len(), 1);
        let both = mine.replace("second", "second, others");
        hold_of(&room, other, &doc, (&both, &was), Some(&draft));
        save(&room, &who, other, &draft).unwrap();
        let print = room.print(&doc);
        if reads {
            for one in [&print, "of one of its entries"] {
                room.drafts
                    .read_again(&key_of(&whose(&who)), PAGE.name, one);
            }
        }
        assert_eq!(
            save(&room, &who, PAGE, &draft).unwrap()["print"],
            print.as_str()
        );

        let has = if reads { &both } else { &mine };
        let more = has.replace("mine", "mine and more");
        let next = hold_of(&room, PAGE, &doc, (&more, &print), None);
        save(&room, &who, PAGE, &next).unwrap();
        assert_eq!(room.body(&doc), both.replace("mine", "mine and more"));
    }
}

#[test]
fn a_draft_given_after_its_document_was_read_is_what_the_page_goes_on_from() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let was = room.print(&doc);
    let other = Page::one("other");
    let mine = LINES.replace("first", "first, mine");
    let draft = hold_of(&room, other, &doc, (&mine, &was), None);
    assert_eq!(room.items(&who, PAGE).len(), 1);

    let both = mine.replace("second", "second, others");
    let print = docs::print_of_text(&both);
    room.drafts
        .read_again(&key_of(&whose(&who)), PAGE.name, &print);
    assert_eq!(room.items(&who, PAGE).len(), 1);
    hold_of(&room, other, &doc, (&both, &was), Some(&draft));
    save(&room, &who, other, &draft).unwrap();
    assert_eq!(room.print(&doc), print);

    save(&room, &who, PAGE, &draft).unwrap();
    let more = mine.replace("mine", "mine and more");
    let next = hold_of(&room, PAGE, &doc, (&more, &print), None);
    save(&room, &who, PAGE, &next).unwrap();
    assert_eq!(room.body(&doc), both.replace("mine", "mine and more"));
}

#[test]
fn a_page_that_goes_on_with_a_listed_new_entry_it_saved_writes_it_once() {
    let room = room();
    let who = scribe();
    let to = said!({ "kind": "ideas", "title": "Ideas" });
    let args = said!({ "to": to, "text": "begun" });
    let draft = held_as(&room, &who, Page::one("other"), args);
    assert_eq!(room.items(&who, PAGE).len(), 1);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    let doc = saved["things"][0]["doc"].as_str().unwrap().to_owned();

    let args =
        said!({ "draft": draft, "to": to, "text": "begun and more", "print": saved["print"] });
    let next = held_as(&room, &who, PAGE, args);
    let _ = save(&room, &who, PAGE, &next);
    assert_eq!(room.body(&doc).matches("begun").count(), 1);
}

#[test]
fn a_page_goes_on_over_no_draft_it_was_not_given() {
    let room = room();
    let who = scribe();
    let (doc, another) = (room.doc(LINES), room.doc("another\n"));
    let theirs = LINES.replace("first", "first, theirs");
    let draft = hold_of(
        &room,
        Page::one("other"),
        &doc,
        (&theirs, &room.print(&doc)),
        None,
    );
    let asked = said!({ "of": { "doc": another } });
    let given = room.call(&who, PAGE, "drafts.get", asked).unwrap();
    assert!(given["items"].as_array().unwrap().is_empty());

    let mine = LINES.replace("second", "second, mine");
    let args = said!({ "to": of(&doc), "text": mine, "draft": draft });
    let held = room.call(&who, PAGE, "drafts.hold", args).unwrap();
    assert_eq!(held["text"], theirs.replace("second", "second, mine"));
}

#[test]
fn a_save_said_twice_tells_its_print_though_the_page_read_the_document_since() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let mine = LINES.replace("first", "first, mine");
    let draft = hold_of(&room, PAGE, &doc, (&mine, &room.print(&doc)), None);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    let print = room.print(&doc);
    assert_eq!(saved["print"], print.as_str());
    room.drafts
        .read_again(&key_of(&whose(&who)), PAGE.name, &print);
    assert_eq!(save(&room, &who, PAGE, &draft).unwrap(), saved);
}

#[test]
fn a_first_entry_not_written_is_not_taken_for_one_an_older_document_says() {
    let room = room();
    let who = scribe();
    let words = said!({ "to": new_of("ideas", false), "text": "the same" });
    let older = held_as(&room, &who, PAGE, words);
    save(&room, &who, PAGE, &older).unwrap();
    let sent = |at: Timestamp| Sent {
        text: "the same".to_owned(),
        doc: String::new(),
        print: String::new(),
        to: To::New {
            kind: "ideas".to_owned(),
            title: None,
            note: false,
            fields: std::collections::BTreeMap::new(),
        },
        had: 0,
        at: Some(at),
        over: None,
    };
    let reads = |at: Timestamp| room.at(&who, PAGE, |desk| desk.kept.reads(&sent(at)));
    assert!(reads(Timestamp::UNIX_EPOCH));
    assert!(!reads(Timestamp::now()));
}

#[test]
fn a_save_of_words_typed_and_taken_out_tells_the_print_the_page_had() {
    let room = room();
    let who = scribe();
    let doc = room.doc(LINES);
    let print = room.print(&doc);
    let mine = LINES.replace("first", "first, mine");
    let draft = hold_of(&room, PAGE, &doc, (&mine, &print), None);
    hold_of(&room, PAGE, &doc, (LINES, &print), Some(&draft));
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(
        (&saved["answer"], &saved["print"]),
        (&"done".into(), &print.as_str().into())
    );
    assert_eq!(room.body(&doc), LINES);
}

#[test]
fn a_first_entry_written_right_before_a_cut_is_not_written_again() {
    for kind in ["ideas", "diary"] {
        let mut room = room();
        let who = scribe();
        let args = said!({ "to": new_of(kind, false), "text": "the very first" });
        let draft = held_as(&room, &who, PAGE, args);
        new_sent_and_cut(&room, &who, &draft, true);
        let sent = room
            .drafts
            .one(&key_of(&whose(&who)), &draft)
            .unwrap()
            .sent
            .unwrap();
        // A month of the diary is there before its first words; the sheet of ideas is made with them.
        assert_eq!(sent.doc.is_empty(), kind == "ideas", "{kind}");
        room.again();
        room.begins(&who);
        assert!(held_words(&room, &who).is_empty());
        let now = held(&room.session);
        let root = now.paths.docs();
        let bodies = now
            .state
            .papers()
            .filter_map(|kept| docs::read(&root, &kept.file).ok());
        let times: usize = bodies
            .map(|body| body.matches("the very first").count())
            .sum();
        assert_eq!(times, 1, "{kind}");
    }
}
