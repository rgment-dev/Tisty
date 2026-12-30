use super::*;

const AT: &str = "https://api.example.com/long";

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
    let (mut shelf, url, now) = (Shelf::default(), Url::parse(AT).unwrap(), Instant::now());
    let whole = "línea\n".repeat(PART / 3);
    let first = shelf.first("one", &url, said(whole.clone()), now);
    let (mut all, mut next) = (text_of(&first).to_owned(), first.next);
    while let Some(after) = next {
        let part = shelf.next("one", &url, &after, now).unwrap();
        assert!(text_of(&part).len() <= PART);
        all.push_str(text_of(&part));
        next = part.next;
    }
    assert!(all == whole);
    assert!(shelf.0.is_empty());
}
