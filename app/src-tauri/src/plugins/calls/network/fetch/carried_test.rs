use std::cell::{Cell, RefCell};

use serde_json::json;
use tisty_plugin::record::Installed;

use super::super::tests::{asked, holding};
use super::*;
use crate::plugins::kept::promised;

const AT: &str = "https://api.example.com/v1";

fn later_one() -> Installed {
    Installed {
        api: "1.1.0".to_owned(),
        ..holding(&["api.example.com"])
    }
}

fn request(record: &Installed, method: &str, more: Value) -> Result<Asked, Fault> {
    let mut args = json!({"url": AT, "method": method});
    for (name, value) in more.as_object().unwrap() {
        args[name] = value.clone();
    }
    asked(record, &args)
}

fn post(more: Value) -> Asked {
    request(&later_one(), "POST", more).unwrap()
}

fn lima() -> Value {
    json!({"place": "inbox", "file": "2026/lima.jpg"})
}

fn notes() -> Value {
    json!({"attached": "notes.pdf"})
}

fn thing(said: Value) -> Thing {
    serde_json::from_value(said).unwrap()
}

fn leaving(name: &str, bytes: &[u8], veiled: u32) -> Result<Leaving, Fault> {
    Ok(Leaving {
        name: name.to_owned(),
        bytes: bytes.to_vec(),
        veiled,
    })
}

fn no_file(of: &Thing) -> Result<Leaving, Fault> {
    panic!("{of:?}")
}

fn lima_file(_: &Thing) -> Result<Leaving, Fault> {
    leaving("lima.jpg", &[1, 2, 3], 0)
}

fn boundary(asked: &Asked) -> String {
    let kind = asked.headers[CONTENT_TYPE].to_str().unwrap();
    let between = kind.strip_prefix("multipart/form-data; boundary=");
    between.unwrap().to_owned()
}

fn written(asked: &Asked) -> String {
    let body = asked.body.as_ref().unwrap();
    String::from_utf8(body.bytes.to_vec()).unwrap()
}

fn items(asked: &Asked) -> Vec<(What, &str, Vec<u8>)> {
    let shown = &asked.body.as_ref().unwrap().shown;
    shown
        .iter()
        .map(|one| (one.what, one.name.as_str(), one.bytes.to_vec()))
        .collect()
}

#[test]
fn only_one_of_body_bytes_file_and_parts_is_taken_and_the_one_too_many_is_named() {
    let parts = json!([{"name": "a", "text": "x"}]);
    let body = ("body", json!("hola"));
    let bytes = ("bytes", json!("aG9sYQ=="));
    let file = ("file", lima());
    let parts = ("parts", parts);
    for (sent, named) in [
        (vec![&body, &file], "file"),
        (vec![&body, &parts], "parts"),
        (vec![&body, &file, &parts], "file"),
        (vec![&bytes, &file], "file"),
        (vec![&bytes, &parts], "parts"),
        (vec![&file, &parts], "parts"),
        (vec![&bytes, &file, &parts], "file"),
    ] {
        let more: serde_json::Map<String, Value> = sent
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        let refused = request(&later_one(), "POST", more.into()).err();
        assert_eq!(refused, Some(Fault::invalid(named)), "{sent:?}");
    }
}

#[test]
fn a_get_or_a_head_brings_no_file_and_no_parts() {
    for method in ["GET", "HEAD"] {
        for (name, value) in [
            ("file", lima()),
            ("parts", json!([{"name": "a", "text": "x"}])),
            ("parts", json!([])),
        ] {
            let mut more = json!({});
            more[name] = value;
            let refused = request(&later_one(), method, more).err();
            assert_eq!(refused, Some(Fault::invalid(name)), "{method} {name}");
        }
    }
}

#[test]
fn a_form_with_no_parts_or_a_part_with_none_or_several_things_is_refused() {
    for parts in [
        json!([]),
        json!([{"name": "a"}]),
        json!([{"name": "a", "fileName": "a.txt"}]),
        json!([{"name": "a", "text": "x", "bytes": "aG9sYQ=="}]),
        json!([{"name": "a", "text": "x", "file": lima()}]),
        json!([{"name": "a", "bytes": "aG9sYQ==", "file": lima()}]),
        json!([{"name": "a", "text": "x", "bytes": "aG9sYQ==", "file": lima()}]),
        json!([{"name": "a", "bytes": "@@@@"}]),
        json!([{"name": "a", "text": "x"}, {"name": "b"}]),
    ] {
        let refused = request(&later_one(), "POST", json!({"parts": parts})).err();
        assert_eq!(refused, Some(Fault::invalid("parts")), "{parts}");
    }
}

#[test]
fn a_part_with_a_field_of_its_own_or_one_part_too_many_is_invalid() {
    let one = json!({"name": "a", "text": "x"});
    let most: Vec<Value> = vec![one.clone(); MOST_PARTS];
    assert!(request(&later_one(), "POST", json!({"parts": most})).is_ok());
    let past: Vec<Value> = vec![one; MOST_PARTS + 1];
    for parts in [
        json!(past),
        json!([{"name": "a", "text": "x", "type": "text/plain"}]),
        json!([{"text": "x"}]),
        json!([{"name": "a", "file": lima(), "fileName": "b/c.txt"}]),
    ] {
        let refused = request(&later_one(), "POST", json!({"parts": parts})).err();
        assert_eq!(refused.map(|one| one.why), Some(Refused::Invalid));
    }
}

#[test]
fn a_form_takes_no_content_type_from_the_plugin() {
    let parts = json!([{"name": "a", "text": "x"}]);
    for name in ["content-type", "Content-Type"] {
        let more = json!({"parts": parts, "headers": {name: "multipart/form-data"}});
        let refused = request(&later_one(), "POST", more).err();
        assert_eq!(refused, Some(Fault::invalid("headers")), "{name}");
    }
    let other = json!({"parts": parts, "headers": {"x-a": "b"}});
    assert!(request(&later_one(), "POST", other).is_ok());
}

#[test]
fn a_plugin_made_for_the_first_minor_is_refused_a_file_and_parts_by_name() {
    let first = holding(&["api.example.com"]);
    for (name, value) in [
        ("file", lima()),
        ("parts", json!([{"name": "a", "text": "x"}])),
    ] {
        let mut more = json!({});
        more[name] = value;
        let refused = request(&first, "POST", more).err();
        assert_eq!(refused, Some(Fault::invalid(name)), "{name}");
    }
}

#[test]
fn a_plugin_made_for_the_first_minor_is_answered_without_veiled() {
    let answer = json!({"status": 200, "veiled": 3});
    let first = holding(&["api.example.com"]);
    let told = promised::to(first.speaks_next(), Method::NetworkFetch, answer.clone());
    assert_eq!(told, json!({"status": 200}));
    let told = promised::to(
        later_one().speaks_next(),
        Method::NetworkFetch,
        answer.clone(),
    );
    assert_eq!(told, answer);
}

#[test]
fn what_brings_nothing_reads_nothing_and_stays_as_it_was() {
    let (asked, veiled) = brought(post(json!({"body": "hola"})), &no_file).unwrap();
    assert_eq!(veiled, 0);
    assert_eq!(written(&asked), "hola");
    assert!(!asked.headers.contains_key(CONTENT_TYPE));
}

#[test]
fn the_files_of_the_person_it_names_are_told_in_their_order() {
    let asked = post(json!({"file": lima()}));
    assert_eq!(asked.brings.unwrap().files(), [thing(lima())]);
    let parts = json!([
        {"name": "a", "file": notes()},
        {"name": "b", "text": "x"},
        {"name": "c", "bytes": "aG9sYQ=="},
        {"name": "d", "file": lima()},
    ]);
    let asked = post(json!({"parts": parts}));
    let files = asked.brings.unwrap().files();
    assert_eq!(files, [thing(notes()), thing(lima())]);
}

#[test]
fn a_file_by_itself_goes_as_it_is_with_the_type_its_ending_says() {
    let asking = post(json!({"file": lima()}));
    let asked_for = RefCell::new(Vec::new());
    let reads = |of: &Thing| {
        asked_for.borrow_mut().push(of.clone());
        leaving("lima.JPG", &[0, 255, 13, 10], 2)
    };
    let (asked, veiled) = brought(asking, &reads).unwrap();
    assert_eq!(asked_for.into_inner(), [thing(lima())]);
    assert_eq!(veiled, 2);
    assert_eq!(asked.headers[CONTENT_TYPE], "image/jpeg");
    assert_eq!(&*asked.body.as_ref().unwrap().bytes, &[0, 255, 13, 10]);
    assert_eq!(
        items(&asked),
        [(What::File, "lima.JPG", vec![0, 255, 13, 10])]
    );
    assert!(asked.brings.is_none());
}

#[test]
fn a_file_of_no_known_ending_is_told_as_any_bytes() {
    let reads = |_: &Thing| leaving("lima", b"x", 0);
    let (asked, _) = brought(post(json!({"file": lima()})), &reads).unwrap();
    assert_eq!(asked.headers[CONTENT_TYPE], "application/octet-stream");
}

#[test]
fn a_file_keeps_the_content_type_the_plugin_says() {
    let more = json!({"file": lima(), "headers": {"Content-Type": "image/x-own"}});
    let (asked, _) = brought(post(more), &lima_file).unwrap();
    let said: Vec<&HeaderValue> = asked.headers.get_all(CONTENT_TYPE).iter().collect();
    assert_eq!(said, ["image/x-own"]);
}

#[test]
fn a_form_is_written_byte_for_byte_between_the_boundary_its_header_names() {
    let parts = json!([
        {"name": "title", "text": "Lima"},
        {"name": "raw", "bytes": BASE64_STANDARD.encode(b"a\r\nb\0")},
        {"name": "photo", "file": lima()},
        {"name": "doc", "file": notes(), "fileName": "plan.txt"},
        {"name": "note", "text": "hola", "fileName": "note.md"},
    ]);
    let reads = |of: &Thing| match of {
        Thing::Attached { .. } => leaving("notes.pdf", b"PDF", 0),
        _ => leaving("lima.jpg", b"JPG", 0),
    };
    let (asked, _) = brought(post(json!({"parts": parts})), &reads).unwrap();
    let between = boundary(&asked);
    assert!(between.starts_with("part-") && between.len() <= 70);
    let expected = [
        format!("--{between}\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nLima\r\n"),
        format!("--{between}\r\nContent-Disposition: form-data; name=\"raw\"\r\n\r\na\r\nb\0\r\n"),
        format!(
            "--{between}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"lima.jpg\"\r\nContent-Type: image/jpeg\r\n\r\nJPG\r\n"
        ),
        format!(
            "--{between}\r\nContent-Disposition: form-data; name=\"doc\"; filename=\"plan.txt\"\r\nContent-Type: text/plain\r\n\r\nPDF\r\n"
        ),
        format!(
            "--{between}\r\nContent-Disposition: form-data; name=\"note\"; filename=\"note.md\"\r\nContent-Type: text/markdown\r\n\r\nhola\r\n"
        ),
        format!("--{between}--\r\n"),
    ]
    .concat();
    assert_eq!(written(&asked), expected);
}

#[test]
fn two_forms_do_not_share_their_boundary() {
    let of = || {
        let parts = json!([{"name": "a", "text": "x"}]);
        boundary(&brought(post(json!({"parts": parts})), &no_file).unwrap().0)
    };
    assert_ne!(of(), of());
}

#[test]
fn what_is_shown_of_a_form_is_what_goes_in_the_same_order() {
    let parts = json!([
        {"name": "title", "text": "Lima"},
        {"name": "raw", "bytes": "aG9sYQ=="},
        {"name": "photo", "file": lima()},
        {"name": "named", "bytes": "aG9sYQ==", "fileName": "a.bin"},
    ]);
    let (asked, _) = brought(post(json!({"parts": parts})), &lima_file).unwrap();
    assert_eq!(
        items(&asked),
        [
            (What::Text, "\"title\"", b"Lima".to_vec()),
            (What::File, "\"raw\"", b"hola".to_vec()),
            (What::File, "\"photo\": lima.jpg", vec![1, 2, 3]),
            (What::File, "\"named\": a.bin", b"hola".to_vec()),
        ]
    );
    let whole = asked.body.as_ref().unwrap().bytes.to_vec();
    let whole = String::from_utf8(whole).unwrap();
    let between = format!("--{}", boundary(&asked));
    let gone: Vec<Vec<u8>> = whole
        .split(between.as_str())
        .filter_map(|one| one.split_once("\r\n\r\n"))
        .map(|(_, held)| held.strip_suffix("\r\n").unwrap().as_bytes().to_vec())
        .collect();
    let shown: Vec<Vec<u8>> = items(&asked).into_iter().map(|one| one.2).collect();
    assert_eq!(gone, shown);
}

#[test]
fn a_field_named_like_a_field_with_its_file_is_not_shown_as_one() {
    let parts = json!([
        {"name": "a: b.pdf", "text": "x"},
        {"name": "a", "text": "x", "fileName": "b.pdf"},
        {"name": "a\": b.pdf", "text": "x"},
    ]);
    let (asked, _) = brought(post(json!({"parts": parts})), &no_file).unwrap();
    let shown: Vec<(What, &str)> = items(&asked)
        .into_iter()
        .map(|(what, name, _)| (what, name))
        .collect();
    assert_eq!(
        shown,
        [
            (What::Text, "\"a: b.pdf\""),
            (What::File, "\"a\": b.pdf"),
            (What::Text, "\"a%22: b.pdf\""),
        ]
    );
}

#[test]
fn quotes_line_ends_and_backslashes_are_escaped_in_a_name_and_in_a_file() {
    let odd = "a\"b\r\nc\\d";
    let written_as = "a%22b%0D%0Ac%5Cd";
    let mut asking = post(json!({}));
    asking.brings = Some(Brings::Parts(vec![Part {
        name: odd.to_owned(),
        called: Some(format!("{odd}.txt")),
        holds: Holds::Text("x".to_owned()),
    }]));
    let (asked, _) = brought(asking, &no_file).unwrap();
    let between = boundary(&asked);
    assert_eq!(
        written(&asked),
        format!(
            "--{between}\r\nContent-Disposition: form-data; name=\"{written_as}\"; filename=\"{written_as}.txt\"\r\nContent-Type: text/plain\r\n\r\nx\r\n--{between}--\r\n"
        )
    );
    assert!(
        items(&asked)[0]
            .1
            .starts_with(&format!("\"{written_as}\": "))
    );
}

#[test]
fn the_name_a_file_has_on_disk_is_escaped_too() {
    let parts = json!([{"name": "photo", "file": lima()}]);
    let reads = |_: &Thing| leaving("x\"\r\nContent-Type: text/html\\.jpg", b"y", 0);
    let (asked, _) = brought(post(json!({"parts": parts})), &reads).unwrap();
    let whole = written(&asked);
    assert!(whole.contains("filename=\"x%22%0D%0AContent-Type: text/html%5C.jpg\"\r\n"));
    assert_eq!(whole.matches("\r\nContent-Type:").count(), 1);
}

#[test]
fn the_secrets_covered_in_every_file_are_added_up() {
    let parts = json!([
        {"name": "a", "file": notes()},
        {"name": "b", "text": "x"},
        {"name": "c", "file": lima()},
        {"name": "d", "file": lima()},
    ]);
    let count = Cell::new(0);
    let reads = |_: &Thing| {
        count.set(count.get() + 1);
        leaving("a.txt", b"x", [2, 3, 0][count.get() - 1])
    };
    let (_, veiled) = brought(post(json!({"parts": parts})), &reads).unwrap();
    assert_eq!((count.get(), veiled), (3, 5));
}

#[test]
fn a_count_of_covered_secrets_does_not_wrap_around() {
    let parts = json!([{"name": "a", "file": notes()}, {"name": "b", "file": lima()}]);
    let reads = |_: &Thing| leaving("a.txt", b"x", u32::MAX);
    let (_, veiled) = brought(post(json!({"parts": parts})), &reads).unwrap();
    assert_eq!(veiled, u32::MAX);
}

#[test]
fn a_file_that_cannot_be_read_ends_the_request_and_no_other_is_read() {
    let parts = json!([
        {"name": "a", "file": notes()},
        {"name": "b", "file": lima()},
        {"name": "c", "file": notes()},
    ]);
    let count = Cell::new(0);
    let reads = |_: &Thing| {
        count.set(count.get() + 1);
        match count.get() {
            2 => Err(Refused::Changed.into()),
            _ => leaving("a.txt", b"x", 0),
        }
    };
    let refused = brought(post(json!({"parts": parts})), &reads).err();
    assert_eq!(refused, Some(Refused::Changed.into()));
    assert_eq!(count.get(), 2);

    let gone = |_: &Thing| -> Result<Leaving, Fault> { Err(Refused::Missing.into()) };
    let refused = brought(post(json!({"file": lima()})), &gone).err();
    assert_eq!(refused, Some(Refused::Missing.into()));
}

#[test]
fn a_file_of_all_that_may_be_brought_goes_and_one_byte_more_does_not() {
    let of = |long: usize| {
        let reads = move |_: &Thing| leaving("a.bin", &vec![0; long], 0);
        brought(post(json!({"file": lima()})), &reads).err()
    };
    assert_eq!(of(LONGEST_BROUGHT), None);
    assert_eq!(of(LONGEST_BROUGHT + 1), Some(Refused::TooBig.into()));
}

#[test]
fn the_files_of_a_form_are_weighed_together() {
    let parts = json!([{"name": "a", "file": notes()}, {"name": "b", "file": lima()}]);
    let reads = |_: &Thing| leaving("a.bin", &vec![0; LONGEST_BROUGHT / 2 + 1], 0);
    let refused = brought(post(json!({"parts": parts})), &reads).err();
    assert_eq!(refused, Some(Refused::TooBig.into()));
}

#[test]
fn the_text_of_a_part_goes_as_it_was_written_even_when_there_is_none() {
    for text in ["", " a ", "a\r\nb\n"] {
        let parts = json!([{"name": "a", "text": text}]);
        let (asked, _) = brought(post(json!({"parts": parts})), &no_file).unwrap();
        assert_eq!(items(&asked), [(What::Text, "\"a\"", text.into())]);
        assert!(written(&asked).contains(&format!("\r\n\r\n{text}\r\n--")));
    }
}

#[test]
fn a_part_with_more_text_than_a_body_takes_is_too_big() {
    let said = |long: usize| {
        let parts = json!([{"name": "a", "text": "a".repeat(long)}]);
        request(&later_one(), "POST", json!({"parts": parts})).err()
    };
    assert_eq!(said(LONGEST_SENT), None);
    assert_eq!(
        said(LONGEST_SENT + 1).map(|one| one.why),
        Some(Refused::TooBig)
    );
}
