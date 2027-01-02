use std::cell::{Cell, RefCell};

use tisty_core::api::sharing::veiled::veiled;
use tisty_plugin::calls::mirror::ShapedOne;

use super::*;

const DOC: &str = "01J9ZC6Q3V8M4T2R7K5N1B0WXA-log-0001";
const TOKEN: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";

struct Ground {
    room: tempfile::TempDir,
    record: Installed,
    updated: Installed,
    asked: RefCell<Vec<(String, String)>>,
}

fn record(print: &str) -> Installed {
    let said = json!({
        "id": "logs", "name": "Logs", "version": "1.0.0", "api": "1.1.0", "print": print,
        "provenance": "reviewed", "declared": [], "granted": [],
    });
    Installed::read(said.to_string().as_bytes()).unwrap()
}

impl Ground {
    fn new() -> Self {
        Self {
            room: tempfile::tempdir().unwrap(),
            record: record("v1"),
            updated: record("v2"),
            asked: RefCell::default(),
        }
    }

    fn put(&self, file: &str, said: impl AsRef<[u8]>) {
        std::fs::write(self.room.path().join(file), said).unwrap();
    }

    fn wanted<'a>(&'a self, file: &str, words: &'a str, into: ShapeInto) -> Wanted<'a> {
        Wanted {
            from: "logs/notes/inbox",
            record: &self.record,
            mirror: "notes",
            place: "inbox",
            file: file.to_owned(),
            root: self.room.path(),
            at: self.room.path().join(file),
            doc: DOC,
            id: "one",
            words,
            there: shaping::print_of(self.room.path(), &self.room.path().join(file)).ok(),
            into,
            cut: &Cut::Lines,
            seal: Seal::new([7; 32], file),
        }
    }

    fn many(&self) -> usize {
        self.asked.borrow().len()
    }

    fn ask(
        &self,
        how: impl Fn(&MirrorShape) -> Result<Shaped, Unshaped>,
    ) -> impl Fn(&Wanted<'_>, &MirrorShape) -> Result<Shaped, Unshaped> {
        move |one, piece| {
            let said = (one.file.clone(), piece.text.clone());
            self.asked.borrow_mut().push(said);
            how(piece)
        }
    }
}

fn one(text: &str) -> ShapedOne {
    ShapedOne {
        key: None,
        text: text.to_owned(),
        fields: serde_json::from_value(json!({})).unwrap(),
    }
}

fn says(text: &str) -> Result<Shaped, Unshaped> {
    let items = vec![one(text)];
    Ok(Shaped { items })
}

fn loud(piece: &MirrorShape) -> Result<Shaped, Unshaped> {
    says(&piece.text.to_uppercase())
}

fn gave(forms: &Forms, file: &Wanted<'_>) -> Result<Gives, Trouble> {
    let known = &forms.known[&named(file)];
    match &known.trouble {
        Some(why) => Err(why.clone()),
        None => Ok(known.formed.gives.clone().unwrap()),
    }
}

fn formed<'f>(forms: &'f Forms, file: &Wanted<'_>) -> Option<&'f Formed> {
    let all = forms.of(std::slice::from_ref(file));
    all.into_values().next()
}

fn words(said: &str) -> Result<Gives, Trouble> {
    Ok(Gives::Words(said.to_owned()))
}

#[test]
fn a_file_is_turned_into_what_its_document_says_and_tied_to_both() {
    let ground = Ground::new();
    ground.put("a.log", "one\ntwo\n");
    let a = ground.wanted("a.log", "was", ShapeInto::Markdown);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    let formed = formed(&forms, &a).unwrap();
    assert_eq!(formed.gives, Ok(Gives::Words("ONE\nTWO\n".to_owned())));
    assert_eq!(formed.there, Some(printed(b"one\ntwo\n")));
    assert_eq!(formed.here, printed(b"was"));
}

#[test]
fn a_file_over_a_megabyte_goes_by_pieces_with_no_line_cut() {
    let ground = Ground::new();
    let line = format!("{}\n", "a".repeat(999));
    ground.put("a.log", line.repeat(4_000));
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let counts = |piece: &MirrorShape| says(&format!("{}\n", piece.text.lines().count()));
    forms.turn(std::slice::from_ref(&a), &ground.ask(counts));
    assert!(ground.many() > 4);
    let asked = ground.asked.borrow();
    assert!(
        asked
            .iter()
            .all(|(_, text)| text.ends_with('\n') && text.len() <= 900_000)
    );
    let Ok(Gives::Words(said)) = gave(&forms, &a) else {
        panic!("no words");
    };
    let lines: usize = said.lines().map(|one| one.parse::<usize>().unwrap()).sum();
    assert_eq!(lines, 4_000);
}

#[test]
fn a_piece_with_nothing_to_bring_adds_nothing_and_a_whole_file_of_them_waits() {
    let ground = Ground::new();
    let noise = format!("tool {}\n", "a".repeat(994)).repeat(1_000);
    ground.put("a.log", format!("Hi\n{noise}Bye\n"));
    ground.put("b.log", &noise);
    let all = ["a.log", "b.log"].map(|one| ground.wanted(one, "", ShapeInto::Markdown));
    let talk = |piece: &MirrorShape| {
        let said: String = (piece.text.lines())
            .filter(|one| !one.starts_with("tool"))
            .map(|one| format!("{one}\n"))
            .collect();
        match said.is_empty() {
            true => Err(Unshaped::Empty),
            false => says(&said),
        }
    };
    let mut forms = Forms::default();
    forms.turn(&all, &ground.ask(talk));
    assert!(ground.many() >= 4);
    assert_eq!(gave(&forms, &all[0]), words("Hi\nBye\n"));
    let empty = Err(Trouble::Shape(Unshaped::Empty));
    assert_eq!(gave(&forms, &all[1]), empty);
}

#[test]
fn a_bad_answer_holds_its_own_file_and_no_other() {
    let ground = Ground::new();
    ground.put("a.log", "bad\n");
    ground.put("b.log", "good\n");
    let all = ["a.log", "b.log"].map(|one| ground.wanted(one, "", ShapeInto::Markdown));
    let how = |piece: &MirrorShape| match piece.text.starts_with("bad") {
        true => Err(Unshaped::Wrong("shape")),
        false => loud(piece),
    };
    let mut forms = Forms::default();
    forms.turn(&all, &ground.ask(how));
    let bad = Err(Trouble::Shape(Unshaped::Wrong("shape")));
    assert_eq!(gave(&forms, &all[0]), bad);
    assert_eq!(gave(&forms, &all[1]), words("GOOD\n"));
}

#[test]
fn nobody_is_asked_twice_of_what_did_not_change() {
    let ground = Ground::new();
    ground.put("a.log", "bad\n");
    ground.put("b.log", "good\n");
    let how = |piece: &MirrorShape| match piece.text.starts_with("bad") {
        true => Err(Unshaped::Refused("Not a log".into())),
        false => loud(piece),
    };
    let ask = ground.ask(how);
    let mut forms = Forms::default();
    for _ in 0..3 {
        let all = ["a.log", "b.log"].map(|one| ground.wanted(one, "", ShapeInto::Markdown));
        forms.turn(&all, &ask);
    }
    assert_eq!(ground.many(), 2);

    ground.put("a.log", "mended\n");
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    forms.turn(std::slice::from_ref(&a), &ask);
    assert_eq!(gave(&forms, &a), words("MENDED\n"));
    let other_words = ground.wanted("a.log", "moved", ShapeInto::Markdown);
    forms.turn(&[other_words], &ask);
    let updated = Wanted {
        record: &ground.updated,
        ..ground.wanted("a.log", "moved", ShapeInto::Markdown)
    };
    forms.turn(&[updated], &ask);
    assert_eq!(ground.many(), 5);
}

#[test]
fn a_plugin_that_is_shut_is_asked_once_a_time_and_again_the_next() {
    let ground = Ground::new();
    ground.put("a.log", "a\n");
    ground.put("b.log", "b\n");
    let shut = Cell::new(true);
    let how = |piece: &MirrorShape| match shut.get() {
        true => Err(Unshaped::Shut),
        false => loud(piece),
    };
    let ask = ground.ask(how);
    let all = ["a.log", "b.log"].map(|one| ground.wanted(one, "", ShapeInto::Markdown));
    let mut forms = Forms::default();
    forms.turn(&all, &ask);
    for one in &all {
        let why = Err(Trouble::Shape(Unshaped::Shut));
        assert_eq!(gave(&forms, one), why);
    }
    assert_eq!(ground.many(), 1);
    shut.set(false);
    forms.turn(&all, &ask);
    assert_eq!(gave(&forms, &all[0]), words("A\n"));
    assert_eq!(gave(&forms, &all[1]), words("B\n"));
}

#[test]
fn one_that_is_always_late_is_let_be_after_some_tries() {
    let ground = Ground::new();
    ground.put("a.log", "a\n");
    let ask = ground.ask(|_: &MirrorShape| Err(Unshaped::Late));
    let mut forms = Forms::default();
    for _ in 0..6 {
        let a = ground.wanted("a.log", "", ShapeInto::Markdown);
        forms.turn(&[a], &ask);
    }
    assert_eq!(ground.many(), usize::from(MOST_TRIES));
}

#[test]
fn what_is_left_for_another_time_is_said_and_was_not_asked() {
    let ground = Ground::new();
    ground.put("a.log", "a\n");
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let turned = forms.turn_until(std::slice::from_ref(&a), Instant::now(), &ground.ask(loud));
    assert!(turned.more && !turned.again && forms.known.is_empty());
    assert_eq!(ground.many(), 0);
}

#[test]
fn a_secret_of_the_file_reaches_the_plugin_covered() {
    let ground = Ground::new();
    ground.put("a.log", format!("token: {TOKEN}\nfine\n"));
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let as_it_is = |piece: &MirrorShape| says(&piece.text);
    forms.turn(std::slice::from_ref(&a), &ground.ask(as_it_is));
    let Ok(Gives::Words(said)) = gave(&forms, &a) else {
        panic!("no words");
    };
    assert!(!ground.asked.borrow()[0].1.contains(TOKEN));
    assert!(holds_a_mark(&said) && said.ends_with("fine\n"));
    let formed = formed(&forms, &a).unwrap();
    assert_eq!((formed.hid, formed.bare), (1, false));
}

#[test]
fn a_secret_the_person_lets_in_reaches_the_plugin_as_it_is_and_one_it_leaves_out_is_counted() {
    let ground = Ground::new();
    ground.put("a.log", format!("token: {TOKEN}\nfine\n"));
    let covered = ground.wanted("a.log", "", ShapeInto::Markdown);
    let bare = Wanted {
        seal: Seal::open(),
        ..ground.wanted("a.log", "", ShapeInto::Markdown)
    };
    let as_it_is = |piece: &MirrorShape| says(&piece.text);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&bare), &ground.ask(as_it_is));
    let given = formed(&forms, &bare).unwrap();
    assert_eq!((given.hid, given.bare), (0, true));
    let said = format!("token: {TOKEN}\nfine\n");
    assert_eq!(given.gives, Ok(Gives::Words(said)));
    assert!(formed(&forms, &covered).is_none(), "it may not any more");

    let mut forms = Forms::default();
    let without = |_: &MirrorShape| says("fine\n");
    forms.turn(std::slice::from_ref(&bare), &ground.ask(without));
    assert_eq!(formed(&forms, &bare).unwrap().hid, 1);

    // Written since the person said so, it is looked at again before its plugin reads it.
    let asked = ground.many();
    ground.put("a.log", format!("token: {TOKEN}\nother\n"));
    forms.turn(std::slice::from_ref(&bare), &ground.ask(as_it_is));
    assert!(formed(&forms, &bare).is_none());
    assert_eq!(ground.many(), asked);
}

#[test]
fn a_document_let_out_with_its_secret_is_turned_as_it_is_and_one_with_a_mark_never() {
    let ground = Ground::new();
    let mark = veiled(
        &format!("token: {TOKEN}"),
        Hides::Known,
        &Seal::new([7; 32], "a"),
    );
    let turned = |words: &str| {
        let a = ground.wanted("a.log", words, ShapeInto::File);
        let mut forms = Forms::default();
        forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
        gave(&forms, &a)
    };
    assert_eq!(turned(&mark.text), Err(Trouble::Covered));
    assert_eq!(ground.many(), 0);
    let made = turned(&format!("token: {TOKEN}")).unwrap();
    let Gives::File(made) = made else { panic!() };
    assert!(
        String::from_utf8(made)
            .unwrap()
            .contains(&TOKEN.to_uppercase())
    );
}

#[test]
fn a_document_makes_a_file_that_is_not_there_yet() {
    let ground = Ground::new();
    let a = ground.wanted("new.log", "hello", ShapeInto::File);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    let formed = formed(&forms, &a).unwrap();
    assert_eq!(formed.there, None);
    assert_eq!(formed.gives, Ok(Gives::File(b"HELLO".to_vec())));
}

#[test]
fn a_file_written_while_it_is_turned_waits_and_is_turned_again() {
    let ground = Ground::new();
    ground.put("a.log", "one\n");
    let first = Cell::new(true);
    let how = |piece: &MirrorShape| {
        if first.replace(false) {
            ground.put("a.log", "one\ntwo\n");
        }
        loud(piece)
    };
    let ask = ground.ask(how);
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ask);
    assert_eq!(gave(&forms, &a), Err(Trouble::Read(Why::Changed)));
    forms.turn(std::slice::from_ref(&a), &ask);
    assert_eq!(gave(&forms, &a), words("ONE\nTWO\n"));
}

#[test]
fn its_fields_go_in_the_header_and_those_of_the_last_piece_win() {
    let ground = Ground::new();
    ground.put("a.log", "one\n");
    let how = |_: &MirrorShape| {
        let with = |text: &str, who: &str| ShapedOne {
            fields: serde_json::from_value(json!({ "who": who })).unwrap(),
            ..one(text)
        };
        let items = vec![with("Hi\n", "Ana"), with("Bye\n", "Eva")];
        Ok(Shaped { items })
    };
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(how));
    assert_eq!(gave(&forms, &a), words("---\nwho: Eva\n---\nHi\nBye\n"));
}

#[test]
fn several_documents_or_one_too_long_wait_for_now() {
    let ground = Ground::new();
    ground.put("a.log", "one\n");
    let keyed = |_: &MirrorShape| {
        let with = |key: &str| ShapedOne {
            key: Some(key.to_owned()),
            ..one("x")
        };
        let items = vec![with("a"), with("b")];
        Ok(Shaped { items })
    };
    let long = |_: &MirrorShape| says(&"a".repeat(500 * 1024 + 1));
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(keyed));
    assert_eq!(gave(&forms, &a), Err(Trouble::Read(Why::Bad)));
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(long));
    assert_eq!(gave(&forms, &a), Err(Trouble::Read(Why::TooBig)));
}

#[test]
fn a_file_with_no_words_gives_none_and_asks_nobody() {
    let ground = Ground::new();
    ground.put("a.log", "");
    let a = ground.wanted("a.log", "was", ShapeInto::Markdown);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    assert_eq!(gave(&forms, &a), words(""));
    assert_eq!(ground.many(), 0);
}

#[test]
fn a_round_goes_again_only_when_something_new_came_of_asking() {
    let ground = Ground::new();
    ground.put("a.log", "a\n");
    let turned = |forms: &mut Forms, how: fn(&MirrorShape) -> Result<Shaped, Unshaped>| {
        let a = ground.wanted("a.log", "", ShapeInto::Markdown);
        let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(how));
        (turned.again, formed(forms, &a).is_some())
    };
    let mut forms = Forms::default();
    assert_eq!(turned(&mut forms, |_| Err(Unshaped::Shut)), (false, false));
    assert_eq!(turned(&mut forms, |_| Err(Unshaped::Late)), (false, false));
    assert_eq!(turned(&mut forms, loud), (true, true));
    assert_eq!(turned(&mut forms, loud), (false, true), "known already");

    let mut forms = Forms::default();
    let wrong = |_: &MirrorShape| Err(Unshaped::Wrong("shape"));
    assert_eq!(
        turned(&mut forms, wrong),
        (true, true),
        "that it waits is new"
    );
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let said = &formed(&forms, &a).unwrap().gives;
    assert_eq!(*said, Err(mirror::Why::Unshaped));
}

#[test]
fn what_was_turned_for_another_version_or_the_other_way_is_not_known() {
    let ground = Ground::new();
    ground.put("a.log", "a\n");
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    assert!(formed(&forms, &a).is_some());
    let updated = Wanted {
        record: &ground.updated,
        ..ground.wanted("a.log", "", ShapeInto::Markdown)
    };
    assert!(formed(&forms, &updated).is_none());
    let back = ground.wanted("a.log", "", ShapeInto::File);
    assert!(formed(&forms, &back).is_none());
}

#[test]
fn a_file_that_takes_too_long_is_late_and_no_more_of_it_is_asked() {
    let ground = Ground::new();
    ground.put("a.log", "one\n");
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let late = words_of(&a, Instant::now(), &ground.ask(loud));
    assert_eq!(late, Err(Trouble::Shape(Unshaped::Late)));
    assert_eq!(ground.many(), 0);
}
