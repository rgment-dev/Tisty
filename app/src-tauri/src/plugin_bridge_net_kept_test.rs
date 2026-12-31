use super::*;

const AT: &str = "https://api.example.com/long";

fn whose(plugin: &str) -> Whose {
    Whose {
        plugin: plugin.to_owned(),
        url: Url::parse(AT).unwrap(),
        account: None,
        secret: None,
    }
}

fn said(text: String) -> Fetched {
    Fetched {
        status: 200,
        headers: BTreeMap::new(),
        body: nothing(),
        content: Some(FileContent::Text { text }),
        next: None,
    }
}

fn text_of(said: &Fetched) -> &str {
    match &said.content {
        Some(FileContent::Text { text }) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_long_text_comes_whole_in_parts_and_then_is_let_go() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let whole = "línea\n".repeat(PART / 3);
    let first = shelf.first(whose("one"), said(whole.clone()), now);
    let (mut all, mut next) = (text_of(&first).to_owned(), first.next);
    while let Some(after) = next {
        let part = shelf.next(&whose("one"), &after, now).unwrap();
        assert!(text_of(&part).len() <= PART);
        all.push_str(text_of(&part));
        next = part.next;
    }
    assert!(all == whole);
    assert!(shelf.0.is_empty());
}

const PLAIN: Option<&str> = Some("text/plain");

fn shaped_as(
    form: AnswerForm,
    kind: Option<&str>,
    encoding: Option<&str>,
    hidden: Option<&Hidden>,
    bytes: &[u8],
) -> Option<FileContent> {
    let mut headers = HeaderMap::new();
    if let Some(kind) = kind {
        headers.insert(reqwest::header::CONTENT_TYPE, kind.parse().unwrap());
    }
    if let Some(encoding) = encoding {
        headers.insert(CONTENT_ENCODING, encoding.parse().unwrap());
    }
    tauri::async_runtime::block_on(shaped(form, &headers, bytes, hidden))
}

fn words(kind: Option<&str>, bytes: &[u8]) -> Option<String> {
    shaped_as(AnswerForm::Text, kind, None, None, bytes).map(|one| match one {
        FileContent::Text { text } => text,
        other => panic!("{other:?}"),
    })
}

#[test]
fn text_is_read_by_the_letters_its_content_type_names() {
    let latin = Some("text/plain; charset=iso-8859-1");
    assert_eq!(words(latin, b"a\xf1o").as_deref(), Some("año"));
    assert_eq!(
        words(PLAIN, "año\t\r\n".as_bytes()).as_deref(),
        Some("año\t\r\n")
    );
    assert_eq!(words(None, b"").as_deref(), Some(""));
}

#[test]
fn one_letter_in_a_hundred_that_is_none_is_still_text_and_two_are_not() {
    let with = |odd: &[u8]| [vec![b'a'; 100 - odd.len()], odd.to_vec()].concat();
    assert!(words(PLAIN, &with(b"\x01")).is_some());
    assert!(words(PLAIN, &with(b"\xff")).is_some());
    assert!(words(PLAIN, &with(b"\x01\x01")).is_none());
    assert!(words(PLAIN, &with(b"\xff\xff")).is_none());
    assert!(words(None, &[0; 64]).is_none());
}

#[test]
fn bytes_written_in_an_encoding_are_not_given_beside_a_secret() {
    let hidden = Hidden::of(&How::Whole, "a-secret-long-enough-to-hide");
    let given = |form, hidden| shaped_as(form, PLAIN, Some("br"), hidden, b"abc");
    assert_eq!(given(AnswerForm::Bytes, Some(&hidden)), None);
    assert!(given(AnswerForm::Bytes, None).is_some());
    assert_eq!(given(AnswerForm::Text, Some(&hidden)), None);
    assert!(given(AnswerForm::Text, None).is_some());
}

const SECRET: &str = "a-secret-long-enough-to-hide";

#[test]
fn a_secret_does_not_leave_read_by_letters_that_are_not_its_own() {
    let hidden = Hidden::of(&How::Whole, SECRET);
    let body = format!("you sent {SECRET}, twice: {SECRET}");
    for charset in ["utf-16", "utf-16be", "gbk", "iso-8859-1"] {
        let kind = format!("text/plain; charset={charset}");
        let said = shaped_as(
            AnswerForm::Text,
            Some(&kind),
            None,
            Some(&hidden),
            body.as_bytes(),
        );
        let Some(FileContent::Text { text }) = said else {
            continue;
        };
        let written = [
            text.as_bytes().to_vec(),
            text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        ];
        for back in written {
            let found = back
                .windows(SECRET.len())
                .any(|one| one == SECRET.as_bytes());
            assert!(!found, "{charset}");
        }
    }
}

#[test]
fn a_text_that_read_passes_twenty_megabytes_is_not_given() {
    let latin = Some("text/plain; charset=iso-8859-1");
    let half = vec![0xf1; LONGEST_FETCHED / 2];
    assert_eq!(
        words(latin, &half).map(|one| one.len()),
        Some(LONGEST_FETCHED)
    );
    let past = vec![0xf1; LONGEST_FETCHED / 2 + 1];
    assert_eq!(words(latin, &past), None);
}

fn parts(whole: &str) -> Vec<String> {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let first = shelf.first(whose("one"), said(whole.to_owned()), now);
    let (mut all, mut next) = (vec![text_of(&first).to_owned()], first.next);
    while let Some(after) = next {
        let part = shelf.next(&whose("one"), &after, now).unwrap();
        all.push(text_of(&part).to_owned());
        next = part.next;
    }
    assert!(shelf.0.is_empty());
    all
}

fn lengths(all: &[String]) -> Vec<usize> {
    all.iter().map(String::len).collect()
}

#[test]
fn a_text_of_just_one_part_is_not_kept_and_one_byte_more_is() {
    assert_eq!(lengths(&parts(&"a".repeat(PART))), [PART]);
    assert_eq!(lengths(&parts(&"a".repeat(PART + 1))), [PART, 1]);
}

#[test]
fn a_part_is_cut_at_the_end_of_a_line_or_else_between_two_letters() {
    let lined = format!("aaaa\n{}", "b".repeat(PART));
    assert_eq!(lengths(&parts(&lined)), [5, PART]);

    let split = format!("{}éb", "a".repeat(PART - 1));
    let all = parts(&split);
    assert_eq!(lengths(&all), [PART - 1, 3]);
    assert_eq!(all[1], "éb");

    let one_line = "a".repeat(PART * 2 + 5);
    assert_eq!(lengths(&parts(&one_line)), [PART, PART, 5]);
}

#[test]
fn every_part_tells_the_status_and_headers_of_the_answer() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let mut long = said("a".repeat(PART + 1));
    long.status = 203;
    long.headers = BTreeMap::from([("etag".to_owned(), "x".to_owned())]);
    let first = shelf.first(whose("one"), long, now);
    let part = shelf
        .next(&whose("one"), &first.next.unwrap(), now)
        .unwrap();
    assert_eq!((part.status, part.headers), (203, first.headers));
    assert_eq!(part.body, nothing());
}

#[test]
fn what_is_no_long_text_passes_as_it_is() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let mut picture = said(String::new());
    picture.content = Some(FileContent::Bytes {
        bytes: "A".repeat(PART + 4),
    });
    assert_eq!(shelf.first(whose("one"), picture.clone(), now), picture);
    picture.content = None;
    assert_eq!(shelf.first(whose("one"), picture.clone(), now), picture);
    assert!(shelf.0.is_empty());
}

fn why(said: Result<Fetched, Fault>) -> Refused {
    said.unwrap_err().why
}

#[test]
fn a_part_is_given_only_to_what_asked_for_it_and_by_its_name() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let text = format!("{}é", "a".repeat(PART));
    let mine = whose("one");
    let after = shelf.first(mine.clone(), said(text), now).next.unwrap();
    let (id, _) = after.split_once('.').unwrap();

    for other in [
        whose("two"),
        Whose {
            url: Url::parse("https://api.example.com/other").unwrap(),
            ..mine.clone()
        },
        Whose {
            account: Some("a-1".to_owned()),
            ..mine.clone()
        },
        Whose {
            secret: Some("token".to_owned()),
            ..mine.clone()
        },
    ] {
        let said = shelf.next(&other, &after, now);
        assert_eq!(why(said), Refused::Missing, "{other:?}");
    }
    let unknown = format!("x.{PART}");
    assert_eq!(why(shelf.next(&mine, &unknown, now)), Refused::Missing);
    for wrong in [
        id.to_owned(),
        format!("{id}.x"),
        format!("{id}.-1"),
        format!("{id}.{}", PART + 1),
        format!("{id}.{}", PART + 100),
    ] {
        let said = shelf.next(&mine, &wrong, now);
        assert_eq!(said.err(), Some(Fault::invalid("after")), "{wrong}");
    }
    assert!(shelf.next(&mine, &after, now).is_ok());
    assert_eq!(why(shelf.next(&mine, &after, now)), Refused::Missing);
}

#[test]
fn a_third_long_answer_of_a_plugin_lets_go_of_its_first_and_of_nobody_elses() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let mut kept = |plugin: &str| {
        let text = "a".repeat(PART + 1);
        let after = shelf.first(whose(plugin), said(text), now).next.unwrap();
        (plugin.to_owned(), after)
    };
    let all = [kept("two"), kept("one"), kept("one"), kept("one")];
    let still: Vec<bool> = all
        .iter()
        .map(|(plugin, after)| shelf.next(&whose(plugin), after, now).is_ok())
        .collect();
    assert_eq!(still, [true, false, true, true]);
}

#[test]
fn what_is_kept_goes_five_minutes_after_it_was_kept_however_often_it_is_read() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let text = "a".repeat(PART * 3);
    let first = shelf.first(whose("one"), said(text), now).next.unwrap();
    let just = LASTS - std::time::Duration::from_millis(1);

    let second = shelf.next(&whose("one"), &first, now + just).unwrap();
    let late = shelf.next(&whose("one"), &second.next.unwrap(), now + LASTS);
    assert_eq!(why(late), Refused::Missing);
    assert!(shelf.0.is_empty());
}

#[test]
fn past_all_that_may_be_kept_whoever_keeps_the_most_makes_room() {
    let (mut shelf, now) = (Shelf::default(), Instant::now());
    let mut keep = |id: &str, plugin: &str, long: usize| {
        let one = Long {
            id: id.to_owned(),
            whose: whose(plugin),
            status: 200,
            headers: BTreeMap::new(),
            text: "a".repeat(long),
            since: now,
        };
        shelf.keep(one, now);
        shelf.0.iter().map(|one| one.id.clone()).collect::<Vec<_>>()
    };
    keep("small", "one", 1);
    keep("big", "two", MOST_KEPT / 2);
    let all = keep("bigger", "two", MOST_KEPT / 2 - 1);
    assert_eq!(all, ["small", "big", "bigger"]);
    assert_eq!(keep("new", "three", 1), ["small", "bigger", "new"]);
}

#[test]
fn what_is_kept_for_a_plugin_that_is_removed_goes_and_nothing_of_another() {
    let long = |plugin: &str| {
        let after = first(whose(plugin), said("a".repeat(PART + 1))).next;
        (whose(plugin), after.unwrap())
    };
    let (gone, its) = long("removed-board");
    let (stays, other) = long("staying-board");

    forget("removed-board");

    assert_eq!(why(next(&gone, &its)), Refused::Missing);
    assert!(next(&stays, &other).is_ok());
}
