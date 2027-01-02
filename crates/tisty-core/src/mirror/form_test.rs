use super::*;
use crate::agents::{Card, Kind, doc_of, rendered};

fn form(part: Part, head: Option<&str>) -> Form {
    Form {
        part,
        head: head.map(str::to_owned),
    }
}

const FIXTURES: [(&str, &[u8]); 7] = [
    ("CLAUDE.md", include_bytes!("../agents/fixtures/CLAUDE.md")),
    ("AGENTS.md", include_bytes!("../agents/fixtures/AGENTS.md")),
    ("a/SKILL.md", include_bytes!("../agents/fixtures/SKILL.md")),
    (
        "a/notify.cmd",
        include_bytes!("../agents/fixtures/notify.cmd"),
    ),
    (
        "a/fields.sh",
        include_bytes!("../agents/fixtures/fields.sh"),
    ),
    (
        "b.md",
        include_bytes!("../agents/fixtures/copilot-instructions.md"),
    ),
    (
        "a/mixed.txt",
        include_bytes!("../agents/fixtures/mixed.txt"),
    ),
];

const TRICKY: [&str; 9] = [
    "",
    "\n",
    "a",
    "a\r\nb",
    "a\r\nb\r\n",
    "a\r\nb\n",
    "\u{feff}# One\n\n```sh\nls\n```\n",
    "a\rb\n",
    "```\nopen",
];

fn card_finish(card: &Card) -> Finish {
    Finish {
        endings: card.endings,
        bom: card.bom,
        open_end: card.open_end,
    }
}

#[test]
fn a_file_of_today_comes_out_the_same_to_the_last_byte() {
    let tricky = TRICKY
        .iter()
        .flat_map(|one| [("t.md", one.as_bytes()), ("t.sh", one.as_bytes())]);
    for (name, file) in FIXTURES.into_iter().chain(tricky) {
        let made = doc_of("claude", Kind::Skill, name, file).unwrap();
        for doc in [
            made.clone(),
            crate::docs::settled(&made),
            made.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let card = Card::of(&doc).unwrap();
            let part = match card.code() {
                true => Part::Code,
                false => Part::Body,
            };
            let ours = form(part, None).written(&doc, card_finish(&card));
            match rendered(&doc) {
                Ok(today) => assert_eq!(ours, Ok(today), "{name} {file:?}"),
                Err(_) => assert_eq!(ours, Err(Unfit::Fence), "{name} {file:?}"),
            }
        }
    }
}

#[test]
fn what_a_file_says_comes_back_and_goes_out_the_same() {
    let head = Some("---\napplyTo: \"**\"\n---\n");
    let docs = [
        (form(Part::Whole, None), "# Old\n"),
        (form(Part::Body, None), "---\ntitle: One\n---\n# Old\n"),
        (form(Part::Code, None), "---\nx: 1\n---\n\n```sh\nls\n```\n"),
        (
            form(Part::Whole, Some("<!-- made by hand -->\n")),
            "# Old\n",
        ),
        (form(Part::Body, head), "---\ntitle: One\n---\n# Old\n"),
    ];
    for (form, doc) in docs {
        for file in [
            "b\n",
            "b",
            "b\r\nc\r\n",
            "b\r\nc",
            "b\r\nc\n",
            "```\nin\n```\n",
            "\u{feff}b\n",
        ] {
            let bare = file.trim_start_matches('\u{feff}');
            let mark = &file[..file.len() - bare.len()];
            let top = form
                .head
                .as_deref()
                .map_or(String::new(), |head| ended_like(head, bare));
            let file = format!("{mark}{top}{bare}");
            let (words, finish) = form.brought(doc, file.as_bytes()).unwrap();
            assert_eq!(
                form.written(&words, finish).unwrap(),
                file.as_bytes(),
                "{form:?} {file:?}"
            );
            assert_eq!(front::span(&words), front::span(doc), "its own front stays");
        }
    }
}

#[test]
fn a_file_that_would_not_go_out_the_same_is_refused_instead_of_losing_words() {
    let body = form(Part::Body, None);
    assert_eq!(
        body.brought("# No front\n", b"---\na: 1\n---\nb\n"),
        Err(Unfit::Drifts)
    );
    assert_eq!(body.brought("a\n", b"\xff\xfe"), Err(Unfit::NotText));
    let headed = form(Part::Whole, Some("# Tools\n"));
    assert_eq!(headed.brought("a\n", b"# Tolls\na\n"), Err(Unfit::Headless));
    assert_eq!(
        form(Part::Code, None).written("words\n", Finish::default()),
        Err(Unfit::Fence)
    );
    let fronted = form(Part::Whole, Some("---\na: 1\n---\n"));
    assert_eq!(
        fronted.written("---\nb: 1\n---\nc\n", Finish::default()),
        Err(Unfit::Fronted)
    );
}

#[test]
fn a_fixed_head_goes_in_the_endings_of_the_file_and_never_over_an_empty_one() {
    let form = form(Part::Whole, Some("# Tools\n"));
    let crlf = Finish {
        endings: Endings::Crlf,
        bom: true,
        open_end: false,
    };
    assert_eq!(
        form.written("a\n", crlf).unwrap(),
        "\u{feff}# Tools\r\na\r\n".as_bytes()
    );
    assert_eq!(form.written("", Finish::default()).unwrap(), b"");
    assert_eq!(found(&form, "\u{feff}# Tools\r\na\r\n".as_bytes()), crlf);
}

#[test]
fn a_shape_takes_the_body_of_markdown_and_the_code_of_the_rest() {
    let shape: Shape = serde_json::from_str(r#"{ "as": "by-extension", "head": "x\n" }"#).unwrap();
    for (at, part) in [
        ("a.md", Part::Body),
        ("a.MDC", Part::Body),
        ("a.sh", Part::Code),
        ("md", Part::Code),
    ] {
        assert_eq!(shape.of(Path::new(at)).part, part, "{at}");
    }
    let said = |json: &str| serde_json::from_str::<Shape>(json);
    assert_eq!(
        said(r#"{ "as": "body" }"#)
            .unwrap()
            .of(Path::new("a.sh"))
            .part,
        Part::Body
    );
    assert_eq!(said("{}").unwrap().of(Path::new("a.sh")), Form::default());
    assert!(said(r#"{ "as": "other" }"#).is_err());
    let back = serde_json::to_string(&shape).unwrap();
    assert_eq!(said(&back).unwrap(), shape);
}

#[test]
fn a_new_file_is_as_the_document_says_in_the_words_it_was_told() {
    let born = Born {
        field: "how".into(),
        crlf: Some("win".into()),
        as_is: Some("mixed".into()),
        bom: Some("mark".into()),
        open_end: None,
    };
    assert!(born.fits());
    let finish = born.finish("---\nHow: [win, mark]\n---\na\n");
    let wanted = Finish {
        endings: Endings::Crlf,
        bom: true,
        open_end: false,
    };
    assert_eq!(finish, wanted);
    assert_eq!(born.finish("---\nhow: mixed\n---\n").endings, Endings::AsIs);
    assert_eq!(born.finish("---\nother: win\n---\n"), Finish::default());
    assert_eq!(born.finish("words\n"), Finish::default());
    let nothing = Born {
        field: "how".into(),
        ..Born::default()
    };
    let twice = Born {
        as_is: Some("win".into()),
        ..born.clone()
    };
    let nowhere = Born {
        field: String::new(),
        ..born
    };
    assert!(!nothing.fits() && !twice.fits() && !nowhere.fits());
}

#[test]
fn a_file_that_could_not_be_brought_is_read_all_the_same() {
    let form = form(Part::Body, Some("> Kept.\n\n"));
    let doc = "---\na: b\n---\nmine\n";
    let read = |file| form.read(Some(doc), file);
    for file in [
        "> Kept.\n\ntheirs\n",
        "> Kept.\n\ntheirs\r\n",
        "theirs\n",
        "\u{feff}theirs\r\n",
    ] {
        assert_eq!(read(file), "---\na: b\n---\ntheirs\n");
        assert_eq!(form.read(None, file), "theirs\n");
    }
    assert_eq!(read("---\nc: d\n---\ntheirs\n"), "---\nc: d\n---\ntheirs\n");
}
