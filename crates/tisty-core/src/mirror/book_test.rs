use super::*;

fn row(at: &Path, words: &str) -> Row {
    let print = printed(words.as_bytes());
    Row {
        from: String::new(),
        at: at.to_path_buf(),
        doc: "d".into(),
        said: print.clone(),
        file: print.clone(),
        before: Vec::new(),
        words: print,
        finish: Finish::default(),
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        shaped: false,
        part: None,
    }
}

#[test]
fn it_comes_back_as_it_was_kept_with_the_words_both_sides_said() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("a.md");
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    book.agree(home.path(), row(&at, "one\n"), "one\n").unwrap();
    book.choose(&at, "d", []);
    book.pause(
        Pause {
            mirror: "m".into(),
            doc: Some("d".into()),
            place: None,
        },
        true,
    );
    book.keep(home.path()).unwrap();

    let mut again = Book::open(home.path(), "dev_here").unwrap();
    assert_eq!(again, book);
    assert_eq!(again.words(home.path(), &at).as_deref(), Some("one\n"));
    assert!(again.paused("m", "d", "anywhere") && !again.paused("m", "other", "anywhere"));

    again
        .agree(home.path(), row(&at, "two\n"), "two\n")
        .unwrap();
    again.keep(home.path()).unwrap();
    assert_eq!(
        std::fs::read_dir(home.path().join(TEXTS)).unwrap().count(),
        1,
        "nobody names the first"
    );
}

#[test]
fn a_book_that_cannot_be_read_is_never_begun_again() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join(NAME);
    for (said, why) in [
        ("{", Unread::Damaged),
        ("{}", Unread::Damaged),
        (r#"{"v":2}"#, Unread::Newer),
    ] {
        std::fs::write(&at, said).unwrap();
        assert_eq!(Book::open(home.path(), "dev_here"), Err(why));
        assert_eq!(std::fs::read_to_string(&at).unwrap(), said);
    }
}

#[test]
fn words_damaged_on_the_disk_are_no_base() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("a.md");
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    book.agree(home.path(), row(&at, "one\n"), "one\n").unwrap();
    let text = home.path().join(TEXTS).join(printed(b"one\n"));
    std::fs::write(text, "other\n").unwrap();
    assert_eq!(book.words(home.path(), &at), None);
}

#[test]
fn going_back_to_a_backup_forgets_what_was_said_and_keeps_what_the_person_chose() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("a.md");
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    book.agree(home.path(), row(&at, "one\n"), "one\n").unwrap();
    let pause = Pause {
        mirror: "m".into(),
        doc: None,
        place: Some("p".into()),
    };
    book.pause(pause.clone(), true);
    book.choose(&at, "d", []);
    book.forget_bases();
    assert!(book.row(&at).is_none() && book.chosen(&at, []) == Some("d"));
    assert!(book.paused("m", "x", "p") && !book.paused("m", "x", "q"));
    book.pause(pause, false);
    assert!(!book.paused("m", "x", "p"));
}

#[test]
fn a_book_of_another_computer_says_yes_to_nothing_here() {
    let home = tempfile::tempdir().unwrap();
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    let grant = Grant {
        said: "print".into(),
        ..Grant::default()
    };
    book.grant("one/m", Some(grant));
    book.keep(home.path()).unwrap();
    let again = Book::open(home.path(), "dev_here").unwrap();
    assert!(again.granted("one/m", "print").is_some());
    let copied = Book::open(home.path(), "dev_other").unwrap();
    assert_eq!(copied, Book::fresh("dev_other"));
}

#[test]
fn a_yes_from_before_is_given_once_and_never_after_it_was_taken_back() {
    let home = tempfile::tempdir().unwrap();
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    let grant = || Grant {
        said: "print".into(),
        ..Grant::default()
    };
    assert!(book.began("one/m", grant()));
    assert!(book.granted("one/m", "print").is_some());
    book.grant("one/m", None);
    book.keep(home.path()).unwrap();
    let mut again = Book::open(home.path(), "dev_here").unwrap();
    assert!(!again.began("one/m", grant()));
    assert!(again.granted("one/m", "print").is_none());
    assert!(again.began("one/other", grant()));
    let mut other = Book::open(home.path(), "dev_other").unwrap();
    assert!(other.began("one/m", grant()), "each computer has its own");
}

#[test]
fn a_book_of_whole_files_says_nothing_of_pieces() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("a.md");
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    book.agree(home.path(), row(&at, "one\n"), "one\n").unwrap();
    book.keep(home.path()).unwrap();
    let said = std::fs::read(home.path().join(NAME)).unwrap();
    let said: serde_json::Value = serde_json::from_slice(&said).unwrap();
    assert!(said.get("begun").is_none(), "{said}");
    for one in said["rows"].as_object().unwrap().values() {
        assert!(one.get("part").is_none(), "{one}");
    }
}

#[test]
fn a_file_or_a_piece_a_mirror_has_is_said_to_be_kept() {
    let home = tempfile::tempdir().unwrap();
    let (whole, parted, begun) = (
        home.path().join("whole.json"),
        home.path().join("parted.json"),
        home.path().join("begun.json"),
    );
    let list = |at: &str| Piece {
        kind: crate::pieces::Kind::Item,
        at: at.to_owned(),
    };
    let mut book = Book::open(home.path(), "dev_here").unwrap();
    book.agree(home.path(), row(&whole, "one\n"), "one\n")
        .unwrap();
    let mut part = row(&parted, "\"x\"");
    part.part = Some(Parted {
        piece: list("list"),
        left: crate::pieces::Left::earlier("\"x\""),
    });
    book.lay(part);
    book.begun.insert(
        path_key(&begun),
        Begun {
            at: begun.clone(),
            key: String::new(),
            also: Vec::new(),
            row: None,
            file: None,
            bare: None,
        },
    );
    let mut key = row(&parted, "k");
    key.part = Some(Parted {
        piece: Piece {
            kind: crate::pieces::Kind::Key,
            at: "tool".to_owned(),
        },
        left: crate::pieces::Left::earlier("{\"all\": [1, 2]}"),
    });
    book.lay(key);
    let text = "{\"list\": [ \"x\" , \"y\"], \"tool\": {\"all\": [1, 2]}}";
    let without = |one: &str| text.replacen(one, "", 1);
    assert!(book.keeps(&whole, "one\ntwo\n", "one\n"));
    assert!(book.keeps(&parted, text, &without(" \"x\" ,")));
    assert!(book.keeps(&parted, text, &without(", 2")));
    assert!(!book.keeps(&parted, text, &without(", \"y\"")));
    assert!(book.keeps(&begun, text, text));
    assert!(!book.keeps(&home.path().join("free.json"), text, "{}"));
    let theirs = home.path().join("theirs.json");
    book.lay(Row {
        came: true,
        hid: 0,
        dropped: false,
        apart: false,
        ..row(&theirs, text)
    });
    assert!(!book.keeps(&theirs, text, "{}") && !book.made_there(&theirs, text, "{}"));
}

fn led(places: &[&str]) -> Grant {
    let to = |one: &&str| ((*one).to_owned(), PathBuf::from("out").join(one));
    Grant {
        said: "print".into(),
        roots: places.iter().map(to).collect(),
        ..Grant::default()
    }
}

fn by(loose: bool) -> Whose {
    Whose {
        plugin: "one".into(),
        loose,
    }
}

fn stopped(mirror: &str, place: Option<&str>) -> Pause {
    Pause {
        mirror: mirror.into(),
        doc: None,
        place: place.map(str::to_owned),
    }
}

#[test]
fn a_yes_is_to_each_place_where_it_led_and_to_no_other() {
    let grant = led(&["a"]);
    assert!(grant.reaches("a", Path::new("out/a")));
    assert!(!grant.reaches("a", Path::new("out/b")));
    assert!(!grant.reaches("b", Path::new("out/b")));
}

#[test]
fn asked_anew_every_yes_and_every_file_of_it_goes_and_what_they_stopped_stays() {
    let home = tempfile::tempdir().unwrap();
    let mut book = Book::fresh("dev_here");
    let (given, back, other) = ("one/given", "one/back", "other/m");
    for name in [given, back, other] {
        assert!(book.began(name, led(&["a"])));
        book.began_at(name, "b", PathBuf::from("out/b"));
        book.pause(stopped(name, None), true);
        let at = home.path().join(name.replace('/', "-"));
        let mut row = row(&at, "one\n");
        row.from = signed(name, "a");
        book.agree(home.path(), row, "one\n").unwrap();
    }
    book.grant(back, None);

    book.asks_anew(&by(false));

    assert!(book.granted(given, "print").is_none());
    assert!(book.granted(other, "print").is_some());
    let left: Vec<_> = book.rows().map(|row| row.from.as_str()).collect();
    assert_eq!(left, [signed(other, "a")]);
    for name in [given, back, other] {
        assert!(book.paused(name, "x", "a"), "{name}");
    }
    assert!(!book.began(back, led(&["a"])), "they had taken it back");
    assert!(book.began(given, led(&["a"])));
    book.began_at(given, "b", PathBuf::from("out/b"));
    let given = book.granted(given, "print").unwrap();
    assert!(given.reaches("b", Path::new("out/b")));
}

#[test]
fn a_yes_from_before_is_not_put_over_one_given_since() {
    let mut book = Book::fresh("dev_here");
    book.grant("one/m", Some(led(&["a", "c"])));
    assert!(book.began("one/m", led(&["a"])));
    let given = book.granted("one/m", "print").unwrap();
    assert!(given.reaches("c", Path::new("out/c")));
}

#[test]
fn whoever_goes_takes_every_yes_along_and_none_of_another() {
    let mut book = Book::fresh("dev_here");
    let names = ["one/m", "loose:one/m", "one-more/m"];
    for name in names {
        assert!(book.began(name, led(&["a"])));
        book.pause(stopped(name, None), true);
        book.let_out(name, "d");
    }
    book.ungrant_all(&by(false));
    for (name, stays) in names.into_iter().zip([false, true, true]) {
        assert_eq!(book.granted(name, "print").is_some(), stays, "{name}");
        assert_eq!(book.paused(name, "x", "a"), stays, "{name}");
        assert_eq!(book.been(name, "d"), stays, "{name}");
        assert!(!book.began(name, led(&["a"])), "{name} was given once");
    }
}

#[test]
fn a_place_taken_away_leaves_the_others_of_the_same_union() {
    let mut book = Book::fresh("dev_here");
    book.grant("one/m", Some(led(&["a", "b"])));
    book.grant("loose:one/m", Some(led(&["a"])));
    for place in ["a", "b"] {
        book.pause(stopped("one/m", Some(place)), true);
        book.came_by(&format!("one/m/{place}"), place);
    }
    book.ungrant_place(&by(false), "a");
    let grant = book.granted("one/m", "print").unwrap();
    assert!(!grant.reaches("a", Path::new("out/a")));
    assert!(grant.reaches("b", Path::new("out/b")));
    assert!(!book.paused("one/m", "d", "a") && book.paused("one/m", "d", "b"));
    assert!(!book.been("one/m", "a") && book.been("one/m", "b"));
    let loose = book.granted("loose:one/m", "print").unwrap();
    assert!(loose.reaches("a", Path::new("out/a")));
}

#[test]
fn there_is_no_yes_to_take_where_there_is_no_book_or_it_is_damaged() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("mirrors");
    let take = || Book::take_back(&at, "dev_here", |book| book.ungrant_all(&by(false)));
    assert_eq!(take(), Ok(()));
    assert!(!at.exists());
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join(NAME), "{ torn").unwrap();
    assert_eq!(take(), Ok(()));
    std::fs::write(at.join(NAME), r#"{"v":9}"#).unwrap();
    assert_eq!(take(), Err(Unread::Newer));
}

#[test]
fn what_was_let_out_and_taken_back_during_a_round_stays_back() {
    let home = tempfile::tempdir().unwrap();
    let mut book = Book::fresh("dev_here");
    book.let_out("one/m", "old");
    book.keep(home.path()).unwrap();
    let was = book.clone();
    book.came_by("one/m/a", "new");
    Book::take_back(home.path(), "dev_here", |now| now.ungrant_all(&by(false))).unwrap();
    book.settle(home.path(), &was).unwrap();
    assert!(!book.been("one/m", "old") && book.been("one/m", "new"));
}

#[test]
fn what_a_plugin_paused_goes_with_it_and_with_its_place() {
    let by = Whose {
        plugin: "one".into(),
        loose: false,
    };
    let there = Pause {
        mirror: "one/m".into(),
        doc: None,
        place: Some("a".into()),
    };
    let takes: [fn(&mut Book, &Whose); 2] = [
        |book, by| book.ungrant_place(by, "a"),
        |book, by| book.ungrant_all(by),
    ];
    for take in takes {
        let mut book = Book::fresh("dev_here");
        book.pause_aside(there.clone(), true);
        assert!(book.paused("one/m", "d", "a"));
        take(&mut book, &by);
        assert!(!book.paused("one/m", "d", "a"));
    }
}

#[test]
fn a_place_left_out_of_this_computer_is_so_until_it_is_chosen_or_all_is_taken_back() {
    let by = |plugin: &str| Whose {
        plugin: plugin.into(),
        loose: false,
    };
    let (mine, other) = (by("one.example"), by("two.example"));
    let (notes, theirs) = (named(&mine, "notes"), named(&other, "notes"));
    let mut book = Book::default();
    book.leave_out(&notes, "a");
    book.leave_out(&theirs, "a");
    let why = |book: &Book, place: &str, why: Why| book.answered_here(&notes, place, why);
    assert_eq!(why(&book, "a", Why::Unchosen), Why::NotHere);
    assert_eq!(why(&book, "b", Why::Unchosen), Why::Unchosen);
    assert_eq!(why(&book, "a", Why::Moved), Why::Moved, "it was chosen");

    book.take_in(&mine, "a");
    assert_eq!(why(&book, "a", Why::Unchosen), Why::Unchosen);
    assert!(book.left_out(&theirs, "a"));
    book.ungrant_all(&other);
    assert!(!book.left_out(&theirs, "a"));
}
