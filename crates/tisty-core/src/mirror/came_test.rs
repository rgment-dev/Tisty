use super::*;

fn seal() -> Seal {
    Seal::new([7; 32], "here")
}

fn reads(name: &str, bytes: &[u8]) -> Result<String, Why> {
    words_of(Path::new(name), bytes, &seal())
}

#[test]
fn a_file_is_the_same_document_each_time_and_no_other() {
    let one = born_of("a/b/c", "dev_a", "in/One.md", None);
    assert_eq!(one, born_of("a/b/c", "dev_a", "in/One.md", None));
    for other in [
        born_of("a/b/d", "dev_a", "in/One.md", None),
        born_of("a/b/c", "dev_b", "in/One.md", None),
        born_of("a/b/c", "dev_a", "in/Two.md", None),
        born_of("a/b", "c/dev_a", "in/One.md", None),
        born_of("a/b/c", "dev_a", "in/One.md", Some("1")),
    ] {
        assert_ne!(one, other);
    }
    let accents = ["canci\u{f3}n.md", "cancio\u{301}n.md"];
    if <tisty_platform::Current as tisty_platform::Facts>::NAMES_FOLD_CASE {
        let [a, b] = accents.map(|one| born_of("a/b/c", "dev_a", one, None));
        assert_eq!(a, b, "one file, however its name is written");
    }
}

#[test]
fn words_are_read_whichever_way_they_were_written() {
    let wide: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain("# Ñu\r\n".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    assert_eq!(reads("a.md", &wide).unwrap(), "# Ñu\n");
    assert_eq!(reads("a.txt", b"ca\xf1a\r\n").unwrap(), "caña\n");
    assert_eq!(reads("a.md", b"\xef\xbb\xbf# One").unwrap(), "# One\n");
    assert_eq!(reads("LICENSE", b"Words\n").unwrap(), "Words\n");
    assert_eq!(
        reads("a.rs", b"fn a() {}\n").unwrap(),
        "# a.rs\n\n```rs\nfn a() {}\n```\n"
    );
}

#[test]
fn what_is_no_text_is_no_document() {
    assert_eq!(reads("a.md", &[0; 64]), Err(Why::Unfit));
    assert_eq!(reads("a.md", b"One\0two\n"), Err(Why::Unfit));
    let noise: Vec<u8> = (0..=255).cycle().take(4_000).collect();
    assert_eq!(reads("a.txt", &noise), Err(Why::Unfit));
}

#[test]
fn every_value_of_a_file_of_variables_is_hidden() {
    let said = reads("prod.env", b"NAME=plain\nPORT=8080\n").unwrap();
    assert!(!said.contains("plain") && !said.contains("8080"), "{said}");
    assert!(said.contains("NAME"), "{said}");
}

#[test]
fn one_that_grows_as_it_becomes_a_document_is_too_big() {
    let whole = "a\n".repeat(BODY_AT_MOST as usize / 2);
    assert!(reads("a.md", whole.as_bytes()).is_ok());
    assert_eq!(reads("a.json", whole.as_bytes()), Err(Why::TooBig));
}

#[test]
fn one_with_no_words_is_empty_whichever_way_it_is_written() {
    for nothing in [
        &b" \n"[..],
        &[0xff, 0xfe],
        &[0xff, 0xfe, b'\n', 0],
        b"\xef\xbb\xbf",
    ] {
        assert_eq!(reads("a.txt", nothing), Err(Why::Emptied), "{nothing:?}");
    }
}

#[test]
fn what_two_computers_hid_reads_the_same() {
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let words = format!("# One\n\ntoken = {key}\nmore\n");
    let on = |key: u8| {
        let seal = Seal::new([key; 32], "it");
        words_of(Path::new("a.md"), words.as_bytes(), &seal).unwrap()
    };
    let (one, other) = (on(1), on(2));
    assert_ne!(one, other);
    assert!(same(&one, &other));
    assert!(!same(&one, &other.replace("more", "less")));
}

fn union(edit: impl FnOnce(&mut serde_json::Value)) -> Result<(), super::super::Unset> {
    let mut said = serde_json::json!({
        "of": {}, "to": [{ "place": "notes", "at": "" }],
        "ways": { "out": false, "back": true }, "comes": true,
    });
    edit(&mut said);
    serde_json::from_value::<Union>(said).unwrap().fits()
}

#[test]
fn one_that_brings_only_comes_in_and_from_folders_alone() {
    use super::super::{Astray, Unset};
    assert_eq!(union(|_| ()), Ok(()));
    assert_eq!(union(|one| one["to"][0]["at"] = "a {b}/c".into()), Ok(()));
    for out in [true, false] {
        let ways = serde_json::json!({ "out": out, "back": false });
        assert_eq!(union(|one| one["ways"] = ways), Err(Unset::NoWay));
    }
    let both = serde_json::json!({ "out": true, "back": true });
    assert_eq!(union(|one| one["ways"] = both), Err(Unset::Everything));
    let kinds = serde_json::json!({ "kinds": ["note"] });
    assert_eq!(union(|one| one["of"] = kinds), Err(Unset::Everything));
    for at in ["..", "a/../b", "/a", "a//b", "C:/a", "a\\b"] {
        let why = union(|one| one["to"][0]["at"] = at.into()).unwrap_err();
        assert!(matches!(why, Unset::At(Astray::Step(_))), "{at}: {why:?}");
    }
    let twice = |one: &mut serde_json::Value| {
        let first = one["to"][0].clone();
        one["to"].as_array_mut().unwrap().push(first);
    };
    assert_eq!(union(twice), Err(Unset::Twice));
    let head = |one: &mut serde_json::Value| {
        one["to"][0]["form"] = serde_json::json!({ "head": "Mine.\n" });
    };
    assert_eq!(union(head), Err(Unset::Targets));
}

#[test]
fn a_seal_never_tells_its_key() {
    assert_eq!(format!("{:?}", seal()), "Seal");
}
