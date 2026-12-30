use super::*;

fn taken(room: &Path) -> (usize, u64) {
    let taken = file::taken(&room.join(PLUGIN), "").unwrap();
    (taken.others, taken.by_others)
}

fn filled(room: &Path, files: usize) -> Vec<String> {
    let home = room.join(PLUGIN);
    let names = (0..files).map(|_| Ulid::generate().to_string());
    let one = |id: String| {
        let draft = Draft {
            id: id.clone(),
            plugin: PLUGIN.into(),
            to: new(),
            text: "x".into(),
            base: None,
            at: at(0),
            closed: WhenClosed::Save,
            whole: false,
            sent: None,
            by: By::default(),
        };
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(file::named(&home, &id), file::headed(&draft).unwrap()).unwrap();
        id
    };
    names.map(one).collect()
}

#[test]
fn a_full_house_refuses_a_new_one_and_keeps_room_for_the_words_of_one_begun() {
    let room = tempfile::tempdir().unwrap();
    let all = filled(room.path(), MOST - SPARE);
    let drafts = again(room.path());
    assert!(matches!(
        drafts.hold(PLUGIN, "page", says(None, &new(), "y", None), at(1)),
        Err(Refused::Full)
    ));
    let id = all[0].as_str();
    for (page, text) in [("page", "xy"), ("stranger", "z")] {
        let held = drafts.hold(PLUGIN, page, says(Some(id), &new(), text, None), at(2));
        assert!(held.is_ok(), "{text}");
    }
    drafts.sending(PLUGIN, id, sent("xy", doc())).unwrap();
    drafts.landed(PLUGIN, id, None).unwrap();
    let held = drafts.hold(PLUGIN, "page", says(Some(id), &new(), "xyz", None), at(3));
    assert!(held.is_ok());
    let long = "x".repeat(MOST_CHARS + 1);
    assert!(matches!(
        drafts.hold(PLUGIN, "page", says(Some(id), &new(), &long, None), at(4)),
        Err(Refused::TooBig)
    ));
}

#[test]
fn words_that_fit_nowhere_stop_at_the_most_a_plugin_holds_and_none_held_is_lost() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base("before"));
    let first = drafts.hold(PLUGIN, "page", says(None, &to, "0", Some(&was)), at(0));
    let id = first.unwrap().draft.id;
    let mut held = vec!["0".to_owned()];
    for turn in 1..=(MOST as i64 + 20) {
        let (text, print) = (format!("words {turn}"), format!("{turn:064}"));
        let said = Holding {
            print: Some(&print),
            base: None,
            ..says(Some(&id), &to, &text, None)
        };
        match drafts.hold(PLUGIN, "page", said, at(turn)) {
            Ok(_) => held.push(text),
            Err(why) => assert!(matches!(why, Refused::Full), "{why:?}"),
        }
    }
    held.sort();
    assert_eq!(taken(room.path()).0, MOST);
    assert_eq!(texts(room.path()), held);
}

#[test]
fn a_draft_takes_little_more_room_than_its_words_however_often_they_change() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (to, was) = (doc(), base("before"));
    let long = |turn: usize| ["\u{1f600}", "\u{1f4a5}"][turn % 2].repeat(MOST_CHARS / 2);
    let mut id = None;
    for turn in 0..30 {
        let text = long(turn);
        let said = says(id.as_deref(), &to, &text, Some(&was));
        id = Some(
            drafts
                .hold(PLUGIN, "page", said, at(turn as i64))
                .unwrap()
                .draft
                .id,
        );
        assert!(taken(room.path()).1 < 5 * long(0).len() as u64);
    }
    assert_eq!(texts(room.path()), [long(29)]);
    // Nor however often it goes out and does not land.
    for turn in 0..30 {
        let goes = Sent {
            print: format!("{turn}"),
            ..sent(&long(0), to.clone())
        };
        drafts
            .sending(PLUGIN, id.as_deref().unwrap(), goes)
            .unwrap();
        assert!(taken(room.path()).1 < 9 * long(0).len() as u64);
    }
    assert_eq!(texts(room.path()), [long(29)]);
}

#[test]
fn with_no_room_left_on_the_disk_only_what_takes_more_is_refused() {
    let room = tempfile::tempdir().unwrap();
    let ids = filled(room.path(), 2);
    let home = room.path().join(PLUGIN);
    let whole = std::fs::read(file::named(&home, &ids[1])).unwrap();
    let most = std::fs::File::options()
        .write(true)
        .open(file::named(&home, &ids[1]))
        .unwrap();
    most.set_len(MOST_BYTES - whole.len() as u64).unwrap();
    drop(most);
    let drafts = again(room.path());
    drafts.all(PLUGIN, "page").unwrap();
    let long = "word ".repeat(2000);
    for (draft, text) in [(None, "y"), (Some(ids[0].as_str()), long.as_str())] {
        let held = drafts.hold(PLUGIN, "page", says(draft, &new(), text, None), at(1));
        assert!(matches!(held, Err(Refused::Full)), "{held:?}");
    }
    let held = drafts.hold(
        PLUGIN,
        "page",
        says(Some(&ids[0]), &new(), "z", None),
        at(2),
    );
    assert_eq!(held.unwrap().draft.text, "z");
    assert!(texts(room.path()).contains(&"z".to_owned()));
}

#[test]
fn closing_without_saving_lets_go_of_what_was_asked_about_and_of_nothing_else() {
    fn ask<'a>(text: &'a str, was: &'a Base, to: &'a To) -> Holding<'a> {
        Holding {
            closed: WhenClosed::Ask,
            ..says(None, to, text, Some(was))
        }
    }
    let was = base("a\n");
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let hold = |page: &str, said: Holding<'_>| drafts.hold(PLUGIN, page, said, at(1)).unwrap();
    let asked = hold("one/a", ask("a asked\n", &was, &block(0))).draft;
    hold("one/a", ask("a doc\n", &was, &doc()));
    hold("one/a", says(None, &block(1), "a kept\n", Some(&was)));
    hold("two/b", ask("a other\n", &was, &block(2)));
    let shared = hold("one/a", ask("a shared\n", &was, &block(3))).draft;
    let (print, to) = (shared.print(), block(3));
    let both = Holding {
        draft: Some(&shared.id),
        print: Some(&print),
        ..ask("a shared\n", &was, &to)
    };
    hold("two/b", both);
    let mine = |page: &str| page.starts_with("one/");
    assert_eq!(drafts.unwanted(mine).unwrap(), [PLUGIN, PLUGIN]);
    assert!(matches!(
        drafts.one(PLUGIN, &asked.id),
        Err(Refused::Missing)
    ));
    let left = ["a doc\n", "a kept\n", "a other\n", "a shared\n"];
    assert_eq!(texts(room.path()), left);
    // What was to be saved by itself is not, now nor at the next start.
    let all = again(room.path()).all(PLUGIN, "later").unwrap();
    let kept = all.iter().find(|one| one.text == "a kept\n").unwrap();
    assert_eq!(kept.closed, WhenClosed::Keep);
    assert!(drafts.unwanted(mine).unwrap().is_empty());
}

#[test]
fn a_page_that_took_no_words_of_a_draft_lets_go_of_none() {
    let room = tempfile::tempdir().unwrap();
    let was = base("a\n");
    let to = block(0);
    let held = Holding {
        closed: WhenClosed::Ask,
        ..says(None, &to, "a left\n", Some(&was))
    };
    again(room.path())
        .hold(PLUGIN, "before", held, at(1))
        .unwrap();
    let drafts = again(room.path());
    drafts.all(PLUGIN, "page").unwrap();
    assert!(drafts.unwanted(|_| true).unwrap().is_empty());
    assert_eq!(texts(room.path()), ["a left\n"]);
}

#[test]
fn a_page_that_names_its_draft_and_gives_no_print_goes_on_though_its_place_changed() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let (was, now) = (base("two\n"), base("two\nmine\n"));
    let hold = |draft: Option<&str>, text: &str, now: &Base| {
        let to = block(0);
        let said = Holding {
            print: None,
            ..says(draft, &to, text, Some(now))
        };
        drafts.hold(PLUGIN, "page", said, at(1)).unwrap().draft.id
    };
    let id = hold(None, "two\nmine\nlater\n", &was);
    let next = hold(Some(&id), "two\nmine\nlater on\n", &now);
    assert_eq!(next, id);
    assert_eq!(texts(room.path()), ["two\nmine\nlater on\n"]);
}
