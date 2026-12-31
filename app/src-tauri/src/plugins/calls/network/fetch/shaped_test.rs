use serde_json::json;
use tisty_plugin::record::Installed;

use super::super::tests::{asked, holding};
use super::*;

const AT: &str = "https://api.example.com/page";
const SECRET: &str = "ab_cd&ef_gh*ij_klmnopqrstuv";

fn hidden() -> Hidden {
    Hidden::of(&How::Whole, SECRET)
}

fn heading(kind: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(kind) = kind {
        headers.insert(CONTENT_TYPE, kind.parse().unwrap());
    }
    headers
}

fn given_at(
    form: AnswerForm,
    at: &str,
    headers: &HeaderMap,
    hidden: Option<&Hidden>,
    text: &str,
) -> Option<FileContent> {
    let url = Url::parse(at).unwrap();
    let from = From { url: &url, headers };
    tauri::async_runtime::block_on(shaped(form, from, text.as_bytes(), hidden))
}

fn given(form: AnswerForm, kind: &str, hidden: Option<&Hidden>, text: &str) -> Option<FileContent> {
    given_at(form, AT, &heading(Some(kind)), hidden, text)
}

fn markdown(kind: &str, hidden: Option<&Hidden>, text: &str) -> Option<String> {
    given(AnswerForm::Markdown, kind, hidden, text).map(|one| match one {
        FileContent::Markdown { text } => text,
        other => panic!("{other:?}"),
    })
}

fn data(kind: &str, hidden: Option<&Hidden>, text: &str) -> Option<Value> {
    given(AnswerForm::Data, kind, hidden, text).map(|one| match one {
        FileContent::Data { value } => value,
        other => panic!("{other:?}"),
    })
}

fn events(
    hidden: Option<&Hidden>,
    text: &str,
) -> Option<Vec<tisty_plugin::calls::files::FileEvent>> {
    given(AnswerForm::Events, "text/calendar", hidden, text).map(|one| match one {
        FileContent::Events { items } => items,
        other => panic!("{other:?}"),
    })
}

fn calendar(lines: &str) -> String {
    let today = jiff::ZonedDateTime::now().date().strftime("%Y%m%d");
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n{lines}DTSTART;VALUE=DATE:{today}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[test]
fn a_page_of_html_comes_as_markdown() {
    let page = "<html><body><h1>Title</h1><p>Some <strong>bold</strong> words</p></body></html>";
    let said = markdown("text/html; charset=utf-8", None, page).unwrap();
    assert!(said.contains("# Title"), "{said}");
    assert!(said.contains("**bold**"), "{said}");
    assert!(!said.contains("<p>"), "{said}");
}

#[test]
fn plain_text_comes_as_markdown_as_it_was_written() {
    let text = "# Title\n\n<b>not a tag</b> and a \\_mark\n";
    assert_eq!(markdown("text/plain", None, text).as_deref(), Some(text));
    assert_eq!(markdown("text/markdown", None, text).as_deref(), Some(text));
}

#[test]
fn the_type_comes_from_the_header_first() {
    let url = Url::parse("https://api.example.com/a.toml").unwrap();
    for (kind, ending_of) in [
        ("text/html; charset=utf-8", "html"),
        ("application/xhtml+xml", "html"),
        ("APPLICATION/JSON", "json"),
        ("text/json", "json"),
        ("application/jsonl", "jsonl"),
        ("application/ndjson", "jsonl"),
        ("application/x-ndjson", "jsonl"),
        ("application/x-jsonlines", "jsonl"),
        ("application/toml", "toml"),
        ("application/xml", "xml"),
        ("text/xml", "xml"),
        ("application/ld+json", "json"),
        ("application/rss+xml", "xml"),
    ] {
        let headers = heading(Some(kind));
        let from = From {
            url: &url,
            headers: &headers,
        };
        assert_eq!(ending(from, "<!doctype html>"), ending_of, "{kind}");
    }
}

#[test]
fn the_type_comes_from_the_address_when_the_header_says_nothing_known() {
    for (at, ending_of) in [
        ("https://api.example.com/a.html", "html"),
        ("https://api.example.com/a.HTM", "htm"),
        ("https://api.example.com/a.json?as=.toml", "json"),
        ("https://api.example.com/a.jsonl", "jsonl"),
        ("https://api.example.com/b/a.toml#x.xml", "toml"),
        ("https://api.example.com/a.xml", "xml"),
        ("https://api.example.com/a.md", "md"),
    ] {
        let url = Url::parse(at).unwrap();
        for kind in [None, Some("application/octet-stream"), Some("text/plain")] {
            let headers = heading(kind);
            let from = From {
                url: &url,
                headers: &headers,
            };
            assert_eq!(ending(from, "<html>"), ending_of, "{at} {kind:?}");
        }
    }
}

#[test]
fn the_type_comes_from_how_it_begins_when_nothing_else_tells() {
    for at in [
        AT,
        "https://api.example.com/a.php",
        "https://a.html.example.com/",
    ] {
        let url = Url::parse(at).unwrap();
        let headers = heading(None);
        let of = |text: &str| {
            let from = From {
                url: &url,
                headers: &headers,
            };
            ending(from, text)
        };
        assert_eq!(of("\n  <!DOCTYPE html><p>"), "html", "{at}");
        assert_eq!(of("<HTML lang=\"es\">"), "html", "{at}");
        assert_eq!(of("{\"a\":1}"), "json", "{at}");
        assert_eq!(of("<a/>"), "json", "{at}");
        assert_eq!(of(""), "json", "{at}");
    }
}

#[test]
fn the_events_of_a_calendar_come_one_by_one() {
    let said =
        calendar("UID:a-1\r\nSUMMARY:Call Ana\r\nLOCATION:Lima\r\nDESCRIPTION:Bring notes\r\n");
    let all = events(None, &said).unwrap();
    let [one] = &all[..] else {
        panic!("{all:?}");
    };
    let today = jiff::ZonedDateTime::now().date().to_string();
    assert_eq!(one.title, "Call Ana");
    assert_eq!(one.location.as_deref(), Some("Lima"));
    assert_eq!(one.text.as_deref(), Some("Bring notes"));
    assert_eq!(one.starts_at, today);
}

#[test]
fn values_come_from_each_way_to_write_them_by_the_type_the_site_says() {
    let same = json!({"name": "Ana", "size": 3});
    let written = same.to_string();
    for kind in ["application/json", "application/vnd.a+json"] {
        assert_eq!(data(kind, None, &written), Some(same.clone()), "{kind}");
    }
    let toml = "name = \"Ana\"\nsize = 3\n";
    assert_eq!(data("application/toml", None, toml), Some(same));
    let lines = "{\"a\":1}\n{\"a\":2}\n";
    let both = json!([{"a": 1}, {"a": 2}]);
    assert_eq!(data("application/x-ndjson", None, lines), Some(both));
    let tag = json!({"tag": "a", "attributes": {"x": "1"}, "inside": ["hi"]});
    for kind in ["text/xml", "application/atom+xml"] {
        let xml = "<a x=\"1\">hi</a>";
        assert_eq!(data(kind, None, xml), Some(tag.clone()), "{kind}");
    }
}

#[test]
fn what_does_not_fit_the_form_gives_nothing() {
    for (form, kind, text) in [
        (AnswerForm::Data, "application/json", "{"),
        (AnswerForm::Data, "application/json", "<a/>"),
        (AnswerForm::Data, "application/xml", "<a>"),
        (AnswerForm::Data, "application/toml", "="),
        (AnswerForm::Data, "application/jsonl", "{}\nx"),
        (AnswerForm::Data, "text/plain", "hello"),
        (AnswerForm::Events, "text/calendar", "hello"),
        (AnswerForm::Events, "application/json", "{}"),
    ] {
        assert_eq!(given(form, kind, None, text), None, "{form:?} {text}");
    }
}

#[test]
fn what_is_too_long_to_be_opened_is_given_only_as_text() {
    let string = |letters: usize| format!("\"{}\"", "a".repeat(letters));
    let most = string(OPENED_AT_MOST - 2);
    let past = string(OPENED_AT_MOST - 1);
    assert!(data("application/json", None, &most).is_some());
    assert_eq!(data("application/json", None, &past), None);
    assert_eq!(markdown("text/plain", None, &past), None);
    let said = calendar(&format!("DESCRIPTION:{past}\r\n"));
    assert_eq!(events(None, &said), None);
    assert!(given(AnswerForm::Text, "text/plain", None, &past).is_some());
}

#[test]
fn an_encoded_answer_to_a_secret_is_not_opened_into_any_form() {
    for (form, kind, text) in [
        (AnswerForm::Markdown, "text/plain", "hello".to_owned()),
        (AnswerForm::Data, "application/json", "{}".to_owned()),
        (
            AnswerForm::Events,
            "text/calendar",
            calendar("SUMMARY:a\r\n"),
        ),
    ] {
        let mut headers = heading(Some(kind));
        headers.insert(CONTENT_ENCODING, "br".parse().unwrap());
        let key = hidden();
        let beside = given_at(form, AT, &headers, Some(&key), &text);
        assert_eq!(beside, None, "{form:?}");
        let alone = given_at(form, AT, &headers, None, &text);
        assert!(alone.is_some(), "{form:?}");
    }
}

#[test]
fn a_key_behind_escapes_of_json_is_covered_in_values_and_in_names() {
    let escaped: String = SECRET
        .chars()
        .map(|one| format!("\\u{:04x}", one as u32))
        .collect();
    let text = format!("{{\"note\":[\"{escaped}\"],\"{escaped}\":1}}");
    assert!(!text.contains(SECRET));
    let value = data("application/json", Some(&hidden()), &text);
    assert_eq!(value, Some(json!({"note": ["[secret]"], "[secret]": 1})));
}

#[test]
fn a_key_behind_entities_of_xml_is_covered() {
    let escaped: String = SECRET
        .chars()
        .map(|one| format!("&#x{:x};", one as u32))
        .collect();
    let text = format!("<a k=\"{escaped}\">{escaped}</a>");
    assert!(!text.contains(SECRET));
    let value = data("application/xml", Some(&hidden()), &text);
    let covered = json!({"tag": "a", "attributes": {"k": "[secret]"}, "inside": ["[secret]"]});
    assert_eq!(value, Some(covered));
}

#[test]
fn a_key_split_by_the_fold_of_a_calendar_line_is_covered() {
    let (one, two) = SECRET.split_at(11);
    let folded = format!("{one}\r\n {two}");
    let said = calendar(&format!(
        "UID:{folded}\r\nSUMMARY:{folded}\r\nLOCATION:{folded}\r\nDESCRIPTION:{folded}\r\n"
    ));
    assert!(!said.contains(SECRET));
    let all = events(Some(&hidden()), &said).unwrap();
    let [one] = &all[..] else {
        panic!("{all:?}");
    };
    assert_eq!(one.title, "[secret]");
    assert_eq!(one.location.as_deref(), Some("[secret]"));
    assert_eq!(one.text.as_deref(), Some("[secret]"));
    let whole = format!("{all:?}");
    assert!(!whole.contains(SECRET), "{whole}");
}

#[test]
fn a_key_never_leaves_in_markdown_behind_its_marks() {
    let ways = [
        SECRET.to_owned(),
        SECRET.replace('&', "&amp;"),
        SECRET.replace('&', "&#38;"),
        SECRET.replace('_', "&#95;").replace('&', "&#x26;"),
        SECRET.replace("cd", "c<span></span>d"),
    ];
    for way in ways {
        let page = format!("<html><body><p>you sent {way} here</p></body></html>");
        let open = markdown("text/html", None, &page).unwrap();
        assert!(open.replace('\\', "").contains("you sent"), "{way}: {open}");
        if let Some(said) = markdown("text/html", Some(&hidden()), &page) {
            let bare = said.replace('\\', "").replace("&amp;", "&");
            assert!(!bare.contains(SECRET), "{way}: {said}");
        }
    }
}

#[test]
fn markdown_that_shows_the_key_once_its_backslashes_are_gone_is_not_given() {
    let marked = SECRET.replace('_', "\\_").replace('*', "\\*");
    assert!(!marked.contains(SECRET));
    let text = format!("you sent {marked}");
    assert!(markdown("text/markdown", None, &text).is_some());
    assert_eq!(markdown("text/markdown", Some(&hidden()), &text), None);
}

#[test]
fn a_long_markdown_comes_in_parts_that_are_markdown_too() {
    let whole = "line\n".repeat(1_200_000);
    let content = given(AnswerForm::Markdown, "text/markdown", None, &whole);
    let record = Installed {
        id: "shaped-board".to_owned(),
        ..holding(&["api.example.com"])
    };
    let asking = asked(&record, &json!({"url": AT})).unwrap();
    let whose = super::super::going::whose(&asking);
    let long = Fetched {
        status: 200,
        headers: BTreeMap::new(),
        body: parts::nothing(),
        content,
        next: None,
        veiled: 0,
    };
    let part_of = |said: &Fetched| match &said.content {
        Some(FileContent::Markdown { text }) => text.clone(),
        other => panic!("{:.80}", format!("{other:?}")),
    };
    let first = parts::first(whose.clone(), long);
    let (mut all, mut next, mut parts) = (part_of(&first), first.next, 1);
    while let Some(after) = next {
        let part = parts::next(&whose, &after).unwrap();
        all.push_str(&part_of(&part));
        (next, parts) = (part.next, parts + 1);
    }
    assert!(parts > 1);
    assert!(all == whole);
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
        headers.insert(CONTENT_TYPE, kind.parse().unwrap());
    }
    if let Some(encoding) = encoding {
        headers.insert(CONTENT_ENCODING, encoding.parse().unwrap());
    }
    let url = Url::parse(AT).unwrap();
    let from = From {
        url: &url,
        headers: &headers,
    };
    tauri::async_runtime::block_on(shaped(form, from, bytes, hidden))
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
    let hidden = hidden();
    let given = |form, hidden| shaped_as(form, PLAIN, Some("br"), hidden, b"abc");
    assert_eq!(given(AnswerForm::Bytes, Some(&hidden)), None);
    assert!(given(AnswerForm::Bytes, None).is_some());
    assert_eq!(given(AnswerForm::Text, Some(&hidden)), None);
    assert!(given(AnswerForm::Text, None).is_some());
}

#[test]
fn a_secret_does_not_leave_read_by_letters_that_are_not_its_own() {
    let hidden = hidden();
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

#[test]
fn a_key_with_quotes_is_hidden_however_a_page_writes_them() {
    let hidden = Hidden::of(&How::Whole, "ab\"cd<ef>gh&ij_klmnopq");
    for said in [
        "ab\"cd&lt;ef&gt;gh&amp;ij_klmnopq",
        "ab&quot;cd&lt;ef&gt;gh&amp;ij_klmnopq",
    ] {
        let page = format!("<p title=\"{said}\">{said}</p>");
        let Some(FileContent::Text { text }) =
            given(AnswerForm::Text, "text/html", Some(&hidden), &page)
        else {
            panic!("no text");
        };
        assert_eq!(text, format!("<p title=\"{HIDDEN}\">{HIDDEN}</p>"));
    }
}
