use tisty_plugin::calls::files::PlaceUse;

use super::*;
use crate::making_links::link;
use crate::plugin_placed::standing::Linux;

struct Lab {
    home: tempfile::TempDir,
    place: Placed,
}

fn none(_: &str) -> Option<PathBuf> {
    None
}

impl Lab {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().join("notes");
        std::fs::create_dir(&at).unwrap();
        let place = Placed {
            id: "notes".to_owned(),
            title: "notes".to_owned(),
            kind: PlaceKind::Folder,
            uses: vec![PlaceUse::Read],
            real: at.canonicalize().unwrap(),
            at,
            suggested: None,
            distro: None,
        };
        Self { home, place }
    }

    fn put(&self, name: &str, says: impl AsRef<[u8]>) -> PathBuf {
        let at = self.place.at.join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, says).unwrap();
        at
    }

    fn here<T>(&self, look: impl FnOnce(&Here<'_>) -> T) -> T {
        look(&Here::with(
            self.home.path().to_owned(),
            &none,
            &|at| at.components().any(|one| one.as_os_str() == "tisty"),
            Linux {
                registered: &Vec::new,
                running: &Vec::new,
                inside: &|_| None,
            },
        ))
    }

    fn page(
        &self,
        inside: Option<&str>,
        wanted: Wanted,
    ) -> Result<(Vec<String>, Option<String>), Refused> {
        let none = |_: &Path| false;
        let all = self.here(|here| listed(here, &self.place, inside, wanted, &none, &|| false))?;
        let names = all.items.iter().map(|one| match &one.of {
            Thing::Place { file, .. } => file.as_ref().map_or("", Inside::as_str).to_owned(),
            _ => unreachable!(),
        });
        Ok((names.collect(), all.next))
    }

    fn all(&self) -> Vec<String> {
        self.page(None, every()).unwrap().0
    }

    fn take(&self, inside: &str) -> Result<Vec<u8>, Refused> {
        self.here(|here| taken(here, &self.place, Some(inside), TEXT_AT_MOST))
            .map(|(_, bytes)| bytes)
    }
}

fn every() -> Wanted {
    Wanted {
        endings: None,
        deep: true,
        after: None,
    }
}

#[test]
fn it_lists_what_is_below_by_its_way_from_the_place_and_leaves_out_what_is_shut() {
    let lab = Lab::new();
    for one in [
        "b.md",
        "a/x.TXT",
        "a/deep/y.md",
        ".ssh/config",
        "a/id_rsa",
        "tisty/doc.md",
        "auth.json",
    ] {
        lab.put(one, "x");
    }
    assert_eq!(lab.all(), ["a/deep/y.md", "a/x.TXT", "b.md"]);
    let shallow = Wanted {
        deep: false,
        ..every()
    };
    assert_eq!(lab.page(None, shallow).unwrap().0, ["b.md"]);
    let texts = Wanted {
        endings: Some(vec!["txt".into()]),
        ..every()
    };
    assert_eq!(lab.page(None, texts).unwrap().0, ["a/x.TXT"]);
    assert_eq!(
        lab.page(Some("a/deep"), every()).unwrap().0,
        ["a/deep/y.md"]
    );
    assert_eq!(lab.page(Some("b.md"), every()).unwrap().0, ["b.md"]);
    assert_eq!(lab.page(Some("tisty"), every()), Err(Refused::Unfit));
}

#[test]
fn a_long_list_comes_in_pages_that_neither_skip_nor_repeat() {
    let lab = Lab::new();
    for one in 0..MOST_LISTED + 7 {
        lab.put(&format!("{}/{one:04}.md", one % 3), "x");
    }
    lab.put("1.md", "x");
    let (mut told, mut after, mut pages) = (Vec::new(), None, 0);
    loop {
        let (names, next) = lab.page(None, Wanted { after, ..every() }).unwrap();
        told.extend(names);
        pages += 1;
        after = next;
        if after.is_none() {
            break;
        }
    }
    assert_eq!((told.len(), pages), (MOST_LISTED + 8, 2));
    assert!(told.is_sorted_by(|one, other| way_of(one) < way_of(other)));

    // One that ended on a folder goes on into it.
    let on = Wanted {
        after: Some("/2".to_owned()),
        ..every()
    };
    assert_eq!(lab.page(None, on).unwrap().0.first().unwrap(), "2/0002.md");
}

#[test]
fn what_a_link_leads_to_is_neither_listed_nor_read() {
    let lab = Lab::new();
    let outside = lab.home.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("private.md"), "mine").unwrap();
    lab.put("own.md", "x");
    if !link(&outside, &lab.place.at.join("way")) {
        return;
    }
    assert_eq!(lab.all(), ["own.md"]);
    assert_eq!(lab.take("way/private.md"), Err(Refused::For(Cause::Link)));
    assert_eq!(
        lab.page(Some("way"), every()),
        Err(Refused::For(Cause::Link))
    );
}

#[test]
fn only_one_way_to_write_a_file_reads_it_and_a_folder_of_keys_never_is() {
    let lab = Lab::new();
    lab.put("setup.md", "hello");
    lab.put(".aws/config", "x");
    lab.put("credentials", "x");
    assert_eq!(lab.take("setup.md").unwrap(), b"hello");
    for one in ["setup.md.", "setup.md ", "setup.md::$DATA", "nothing.md"] {
        assert!(lab.take(one).is_err(), "{one}");
    }
    for one in [".aws/config", "credentials"] {
        assert_eq!(lab.take(one), Err(Refused::Unfit), "{one}");
    }
    assert!(lab.take("credentials::$DATA").is_err());
}

#[test]
fn a_place_that_is_gone_or_leads_elsewhere_now_reads_nothing() {
    let mut lab = Lab::new();
    lab.put("a.md", "x");
    let real = std::mem::replace(&mut lab.place.real, lab.home.path().join("other"));
    assert_eq!(lab.take("a.md"), Err(Refused::For(Cause::Link)));
    lab.place.real = real;
    std::fs::remove_dir_all(&lab.place.at).unwrap();
    assert_eq!(lab.take("a.md"), Err(Refused::Missing));
}

#[test]
fn one_larger_than_it_takes_is_told_so() {
    let lab = Lab::new();
    lab.put("a.md", "12345");
    let take = |most| lab.here(|here| taken(here, &lab.place, Some("a.md"), most).map(|_| ()));
    assert_eq!((take(4), take(5)), (Err(Refused::TooBig), Ok(())));
}

fn seal() -> Seal {
    Seal::new([7; 32], "one")
}

fn text(name: &str, says: &[u8], after: Option<&str>) -> Result<Given, Refused> {
    given(name, says, FileForm::Text, after, "p1", &seal())
}

fn words_of(one: &Given) -> &str {
    match &one.content {
        FileContent::Text { text } => text,
        other => panic!("{other:?}"),
    }
}

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

#[test]
fn a_key_is_covered_in_the_words_and_in_the_bytes_alike() {
    let says = format!("before\ntoken = {TOKEN}\nafter\n");
    let one = text("a.md", says.as_bytes(), None).unwrap();
    assert!(!words_of(&one).contains(TOKEN) && words_of(&one).ends_with("after\n"));
    assert_eq!((one.veiled, one.unchecked), (1, false));

    let read = |says: &[u8]| given("a.md", says, FileForm::Bytes, None, "p1", &seal());
    let bytes = |one: Given| match one.content {
        FileContent::Bytes { bytes } => STANDARD.decode(bytes).unwrap(),
        other => panic!("{other:?}"),
    };
    let one = read(says.as_bytes()).unwrap();
    assert_eq!(one.veiled, 1);
    assert!(!String::from_utf8(bytes(one)).unwrap().contains(TOKEN));

    // With two bytes for each letter it reads the same.
    let wide: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(says.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    assert_eq!(read(&wide).unwrap().veiled, 1);

    let plain = b"\xef\xbb\xbfhello\r\n";
    assert_eq!(bytes(read(plain).unwrap()), plain);
    let image: Vec<u8> = (0..=255).cycle().take(4_096).collect();
    let one = read(&image).unwrap();
    assert!(one.unchecked);
    assert_eq!(bytes(one), image);
    assert_eq!(text("a.png", &image, None).err(), Some(Refused::Unfit));
}

#[test]
fn a_few_empty_letters_do_not_take_a_text_past_the_veil() {
    let says = format!("{}\0token = {TOKEN}\n", "words and more words\n".repeat(20));
    let one = given(
        "a.log",
        says.as_bytes(),
        FileForm::Bytes,
        None,
        "p1",
        &seal(),
    )
    .unwrap();
    assert_eq!((one.veiled, one.unchecked), (1, false));
}

#[test]
fn a_talk_of_four_megabytes_comes_whole_and_a_longer_text_in_parts_that_join() {
    let line = |one: usize| format!("{{\"n\":{one},\"said\":\"ñandú {}\"}}\n", "x".repeat(80));
    let talk: String = (0..40_000).map(line).collect();
    assert!(talk.len() > 4 * 1024 * 1024);
    let one = text("talk.jsonl", talk.as_bytes(), None).unwrap();
    assert!(one.next.is_none() && words_of(&one) == talk);

    let long = talk.repeat(3);
    let (mut joined, mut from, mut parts) = (String::new(), Some(0), 0);
    while let Some(at) = from {
        let (one, next) = part(&long, at).unwrap();
        assert!(one.ends_with('\n'));
        joined.push_str(one);
        parts += 1;
        from = next;
    }
    assert!(joined == long && parts == 3);
    assert_eq!(text("a", b"x", Some("0.p2")).err(), Some(Refused::Changed));
    for bad in ["", "x.p1", "9.p1", "-1.p1"] {
        assert_eq!(
            text("a", b"x", Some(bad)).err(),
            Some(Refused::Invalid),
            "{bad}"
        );
    }
}

#[test]
fn a_key_over_the_cut_shows_on_neither_side() {
    let body = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7\n";
    let head = "a line of words\n";
    let many = (PART - 400) / head.len();
    let says = format!(
        "{}-----BEGIN PRIVATE KEY-----\n{}-----END PRIVATE KEY-----\n{}",
        head.repeat(many),
        body.repeat(40),
        head.repeat(200)
    );
    let one = text("a.txt", says.as_bytes(), None).unwrap();
    let two = text("a.txt", says.as_bytes(), one.next.as_deref());
    assert!(!words_of(&one).contains("MIIEv"));
    assert!(two.is_ok_and(|two| !words_of(&two).contains("MIIEv")) || one.next.is_none());
}

#[test]
fn a_file_of_variables_shows_no_value() {
    let one = text(".env.local", b"COLOR=blue\n", None).unwrap();
    assert!(!words_of(&one).contains("blue") && one.veiled == 1);
}
