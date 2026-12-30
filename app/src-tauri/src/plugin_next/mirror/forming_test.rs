use std::cell::{Cell, RefCell};

use tisty_plugin::calls::mirror::ShapedOne;

use super::*;

const DOC: &str = "01J9ZC6Q3V8M4T2R7K5N1B0WXA-log-0001";
const TOKEN: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";

struct Ground {
    room: tempfile::TempDir,
    asked: RefCell<Vec<(String, String)>>,
}

impl Ground {
    fn new() -> Self {
        Self {
            room: tempfile::tempdir().unwrap(),
            asked: RefCell::default(),
        }
    }

    fn put(&self, file: &str, said: impl AsRef<[u8]>) {
        std::fs::write(self.room.path().join(file), said).unwrap();
    }

    fn wanted<'a>(&'a self, file: &'a str, words: &'a str, into: ShapeInto) -> Wanted<'a> {
        Wanted {
            from: "logs/notes/inbox",
            plugin: "logs",
            print: "v1",
            mirror: "notes",
            place: "inbox",
            file,
            root: self.room.path(),
            at: self.room.path().join(file),
            doc: DOC,
            words,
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
            let said = (one.file.to_owned(), piece.text.clone());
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

fn gave(turned: &Turned<'_>, file: &Wanted<'_>) -> Result<Gives, Unformed> {
    turned.forms[&(file.from, file.at.as_path())].gives.clone()
}

fn words(said: &str) -> Result<Gives, Unformed> {
    Ok(Gives::Words(said.to_owned()))
}

#[test]
fn a_file_is_turned_into_what_its_document_says_and_tied_to_both() {
    let ground = Ground::new();
    ground.put("a.log", "one\ntwo\n");
    let a = ground.wanted("a.log", "was", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    let formed = turned.forms[&(a.from, a.at.as_path())];
    assert_eq!(formed.gives, words("ONE\nTWO\n"));
    assert_eq!(formed.there, Some(printed(b"one\ntwo\n")));
    assert_eq!(formed.here, printed(b"was"));
    assert!(!turned.more);
}

#[test]
fn a_file_over_a_megabyte_goes_by_pieces_with_no_line_cut() {
    let ground = Ground::new();
    let line = format!("{}\n", "a".repeat(999));
    ground.put("a.log", line.repeat(4_000));
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let counts = |piece: &MirrorShape| says(&format!("{}\n", piece.text.lines().count()));
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(counts));
    assert!(ground.many() > 4);
    let asked = ground.asked.borrow();
    assert!(
        asked
            .iter()
            .all(|(_, text)| text.ends_with('\n') && text.len() <= 900_000)
    );
    let Ok(Gives::Words(said)) = gave(&turned, &a) else {
        panic!("no words");
    };
    let lines: usize = said.lines().map(|one| one.parse::<usize>().unwrap()).sum();
    assert_eq!(lines, 4_000);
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
    let turned = forms.turn(&all, &ground.ask(how));
    let bad = Err(Unformed::Shape(Unshaped::Wrong("shape")));
    assert_eq!(gave(&turned, &all[0]), bad);
    assert_eq!(gave(&turned, &all[1]), words("GOOD\n"));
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
    let turned = forms.turn(std::slice::from_ref(&a), &ask);
    assert_eq!(gave(&turned, &a), words("MENDED\n"));
    let other_words = ground.wanted("a.log", "moved", ShapeInto::Markdown);
    forms.turn(&[other_words], &ask);
    let updated = Wanted {
        print: "v2",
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
    let turned = forms.turn(&all, &ask);
    for one in &all {
        let why = Err(Unformed::Shape(Unshaped::Shut));
        assert_eq!(gave(&turned, one), why);
    }
    assert_eq!(ground.many(), 1);
    shut.set(false);
    let turned = forms.turn(&all, &ask);
    assert_eq!(gave(&turned, &all[0]), words("A\n"));
    assert_eq!(gave(&turned, &all[1]), words("B\n"));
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
    assert!(turned.more && turned.forms.is_empty());
    assert_eq!(ground.many(), 0);
}

#[test]
fn a_secret_of_the_file_reaches_the_plugin_covered() {
    let ground = Ground::new();
    ground.put("a.log", format!("token: {TOKEN}\nfine\n"));
    let a = ground.wanted("a.log", "", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let as_it_is = |piece: &MirrorShape| says(&piece.text);
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(as_it_is));
    let Ok(Gives::Words(said)) = gave(&turned, &a) else {
        panic!("no words");
    };
    assert!(!ground.asked.borrow()[0].1.contains(TOKEN));
    assert!(holds_a_mark(&said) && said.ends_with("fine\n"));
}

#[test]
fn a_document_with_a_secret_or_a_mark_never_goes_to_its_file() {
    let ground = Ground::new();
    let mark = veiled(
        &format!("token: {TOKEN}"),
        Hides::Known,
        &Seal::new([7; 32], "a"),
    );
    for words in [format!("token: {TOKEN}"), mark.text] {
        let a = ground.wanted("a.log", &words, ShapeInto::File);
        let mut forms = Forms::default();
        let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
        assert_eq!(gave(&turned, &a), Err(Unformed::Covered));
    }
    assert_eq!(ground.many(), 0);
}

#[test]
fn a_document_makes_a_file_that_is_not_there_yet() {
    let ground = Ground::new();
    let a = ground.wanted("new.log", "hello", ShapeInto::File);
    let mut forms = Forms::default();
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    let formed = turned.forms[&(a.from, a.at.as_path())];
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
    let turned = forms.turn(std::slice::from_ref(&a), &ask);
    assert_eq!(gave(&turned, &a), Err(Unformed::Read(Why::Changed)));
    let turned = forms.turn(std::slice::from_ref(&a), &ask);
    assert_eq!(gave(&turned, &a), words("ONE\nTWO\n"));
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
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(how));
    assert_eq!(gave(&turned, &a), words("---\nwho: Eva\n---\nHi\nBye\n"));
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
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(keyed));
    assert_eq!(gave(&turned, &a), Err(Unformed::Read(Why::Bad)));
    let mut forms = Forms::default();
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(long));
    assert_eq!(gave(&turned, &a), Err(Unformed::Read(Why::TooBig)));
}

#[test]
fn a_file_with_no_words_gives_none_and_asks_nobody() {
    let ground = Ground::new();
    ground.put("a.log", "");
    let a = ground.wanted("a.log", "was", ShapeInto::Markdown);
    let mut forms = Forms::default();
    let turned = forms.turn(std::slice::from_ref(&a), &ground.ask(loud));
    assert_eq!(gave(&turned, &a), words(""));
    assert_eq!(ground.many(), 0);
}
