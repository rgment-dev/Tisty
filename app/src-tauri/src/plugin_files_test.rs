use tisty_core::api::sharing::veiled::Seal;
use tisty_plugin::calls::files::PlaceUse;

use super::*;
use crate::making_links::link;
use crate::plugins::kept::placed::standing::Linux;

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
            endings: Vec::new(),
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
        let all =
            self.here(|here| listed(here, &self.place, inside, wanted, &|_| None, &|| false))?;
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
        self.here(|here| taken(here, &self.place, Some(inside), TEXT_AT_MOST, &|_| None))
            .map(|(_, bytes)| bytes)
    }
}

#[test]
fn what_the_system_would_ask_the_person_about_is_neither_listed_nor_read() {
    let lab = Lab::new();
    lab.put("Documents/a.md", "x");
    lab.put("b.md", "x");
    let lacks = Lacks::system(tisty_plugin::calls::Ask::Now);
    let unasked = |at: &Path| at.ends_with("Documents").then_some(lacks);
    lab.here(|here| {
        let list = |inside| listed(here, &lab.place, inside, every(), &unasked, &|| false);
        assert_eq!(list(None).unwrap().items.len(), 1);
        assert!(matches!(list(Some("Documents")), Err(Refused::Lacks(_))));
        let read = taken(here, &lab.place, Some("Documents/a.md"), 9, &unasked);
        assert!(matches!(read, Err(Refused::Lacks(_))));
    });
}

#[test]
fn a_list_that_takes_long_hands_back_what_it_has_and_goes_on_from_there() {
    let lab = Lab::new();
    for one in ["a/1.md", "a/2.md", "b/3.md"] {
        lab.put(one, "x");
    }
    let (mut told, mut last) = (Vec::new(), Vec::new());
    for _ in 0..20 {
        let more = lab.here(|here| {
            let mut walk = Walk {
                here,
                place: "notes",
                endings: None,
                deep: true,
                after: std::mem::take(&mut last),
                unasked: &|_| None,
                until: Instant::now(),
                stopped: &|| false,
                found: Vec::new(),
                looked: 0,
                last: Vec::new(),
            };
            let more = walk.through(&lab.place.real, &mut Vec::new());
            told.extend(walk.found.into_iter().map(|one| one.name));
            last = walk.last;
            more
        });
        if !more {
            break;
        }
    }
    assert_eq!(told, ["1.md", "2.md", "3.md"]);
}

#[test]
fn where_a_list_stops_says_nothing_of_what_is_shut() {
    let lab = Lab::new();
    for one in [
        ".ssh/known_hosts",
        "a.md",
        "id_rsa",
        "m/id_rsa",
        "m/n.md",
        "tisty/x",
        "z.md",
    ] {
        lab.put(one, "x");
    }
    let (mut told, mut stops) = (Vec::new(), Vec::new());
    let mut after = Vec::new();
    lab.here(|here| {
        loop {
            let mut walk = Walk {
                here,
                place: "notes",
                endings: None,
                deep: true,
                after: std::mem::take(&mut after),
                unasked: &|_| None,
                until: Instant::now(),
                stopped: &|| false,
                found: Vec::new(),
                looked: 0,
                last: Vec::new(),
            };
            let more = walk.through(&lab.place.real, &mut Vec::new());
            told.extend(walk.found.into_iter().map(|one| one.name));
            if !more || stops.len() > 20 {
                break;
            }
            stops.push(walk.last.join("/"));
            after = walk.last;
        }
    });
    assert_eq!(told, ["a.md", "n.md", "z.md"]);
    assert_eq!(stops, ["a.md", "m", "m/n.md"]);
}

#[test]
fn a_file_is_there_only_under_its_own_name() {
    let lab = Lab::new();
    lab.put(".ssh/known_hosts", "x");
    lab.put("note~1.md", "x");
    assert_eq!(lab.take("note~1.md").unwrap(), b"x");
    for other in [
        "SSH~1/known_hosts",
        "SSH~1/nothing",
        ".ssh./known_hosts",
        "NOTE~9.md",
    ] {
        assert_eq!(lab.take(other).err(), Some(Refused::Missing), "{other}");
    }
    lab.put("keys~1.kdbx", "x");
    for shut in ["keys~1.kdbx", "keys~2.kdbx"] {
        assert_eq!(lab.take(shut).err(), Some(Refused::Unfit), "{shut}");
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
    // Whether something is there past it is not told either.
    for one in ["way", "way/private.md", "way/nothing.md"] {
        assert_eq!(lab.take(one), Err(Refused::For(Cause::Link)), "{one}");
    }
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
    for one in [
        ".aws/config",
        ".aws/nothing",
        "credentials",
        ".ssh/id_none",
        "id_rsa",
    ] {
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
    let take =
        |most| lab.here(|here| taken(here, &lab.place, Some("a.md"), most, &|_| None).map(|_| ()));
    assert_eq!((take(4), take(5)), (Err(Refused::TooBig), Ok(())));
}

fn seals(nth: usize) -> Seal {
    Seal::new([7; 32], nth.to_string())
}

fn text(name: &str, says: &[u8], after: Option<&str>) -> Result<Given, Refused> {
    given(name, says, FileForm::Text, after, "p1", &seals, &|| false)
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

    let read = |says: &[u8]| given("a.md", says, FileForm::Bytes, None, "p1", &seals, &|| false);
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
fn a_few_empty_letters_or_two_ways_to_write_them_do_not_take_a_text_past_the_veil() {
    let says = format!("{}\0token = {TOKEN}\n", "words and more words\n".repeat(20));
    let read =
        |says: &[u8], name: &str| given(name, says, FileForm::Bytes, None, "p1", &seals, &|| false);
    let one = read(says.as_bytes(), "a.log").unwrap();
    assert_eq!((one.veiled, one.unchecked), (1, false));

    // Whichever of them the most of the file takes.
    let wide = |says: &str| {
        let letters = says.encode_utf16().flat_map(u16::to_le_bytes);
        letters.collect::<Vec<u8>>()
    };
    let token = format!("token = {TOKEN}\r\n");
    let log = "words and more words\n".repeat(600);
    let mostly_narrow = [log.clone().into_bytes(), wide(&token)].concat();
    let short = [b"words\n".to_vec(), wide(&token)].concat();
    let mostly_wide = [vec![0xff, 0xfe], wide(&log), token.into_bytes()].concat();
    let both = [
        vec![0xff, 0xfe],
        wide("contraseña: Zr7kPq2mX9\n"),
        format!("token = {TOKEN}\n").into_bytes(),
    ]
    .concat();
    for one in [mostly_narrow, mostly_wide, both] {
        assert_eq!(read(&one, "a.log").err(), Some(Refused::Unfit));
        assert_eq!(text("a.log", &one, None).err(), Some(Refused::Unfit));
    }
    // One it does make sense of is covered.
    let shown = text("a.log", &short, None).unwrap();
    assert!(!words_of(&shown).contains(TOKEN) && shown.veiled == 1);
}

#[test]
fn variables_and_private_keys_in_a_folder_come_covered_or_do_not_come() {
    let lab = Lab::new();
    let body = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASC\n".repeat(8);
    let pem = |of: &str| format!("-----BEGIN {of}-----\n{body}-----END {of}-----\n");
    let variables = "# portal\nUSER=ana\nPIN=4821\nexport NOTE=\"two words\"\n";
    let hidden = [
        (".env", variables.to_owned()),
        ("app/.env.local", variables.to_owned()),
        ("server.pem", pem("RSA PRIVATE KEY")),
        ("server.key", pem("PRIVATE KEY")),
        ("locked.pem", pem("ENCRYPTED PRIVATE KEY")),
        ("deploy.txt", pem("OPENSSH PRIVATE KEY")),
    ];
    let forms = [
        FileForm::Text,
        FileForm::Bytes,
        FileForm::Markdown,
        FileForm::Table,
        FileForm::Data,
        FileForm::Events,
        FileForm::Preview,
    ];
    for (name, says) in &hidden {
        lab.put(name, says);
        let shut = *name != "deploy.txt";
        assert_eq!(
            lab.take(name).err(),
            shut.then_some(Refused::Unfit),
            "{name}"
        );
        // A copy of it kept in Tisty is covered all the same.
        let bytes = says.as_bytes();
        let leaf = name.rsplit('/').next().unwrap();
        for form in forms {
            let Ok(got) = given(leaf, bytes, form, None, "p1", &seals, &|| false) else {
                continue;
            };
            let words = match got.content {
                FileContent::Text { text } | FileContent::Markdown { text } => text,
                FileContent::Bytes { bytes } => {
                    String::from_utf8(STANDARD.decode(bytes).unwrap()).unwrap()
                }
                other => panic!("{name}: {other:?}"),
            };
            assert!(got.veiled > 0 && !got.unchecked, "{name}");
            for one in ["MIIEvQ", "ana", "4821", "two words"] {
                assert!(!words.contains(one), "{name}: {words}");
            }
        }
    }
    // A certificate is told to everybody, so it is read as it is, unless its name may be that of a key.
    for name in ["site.crt", "site.pem"] {
        lab.put(name, pem("CERTIFICATE"));
        assert_eq!(
            text(name, pem("CERTIFICATE").as_bytes(), None)
                .unwrap()
                .veiled,
            0
        );
    }
    assert!(lab.take("site.crt").is_ok());
    assert_eq!(lab.take("site.pem").err(), Some(Refused::Unfit));
}

fn shaped_as(name: &str, says: &[u8], form: FileForm) -> Result<Given, Refused> {
    given(name, says, form, None, "p1", &seals, &|| false)
}

#[test]
fn a_page_comes_as_markdown_with_a_key_cut_by_its_tags_covered() {
    let (one, two) = TOKEN.split_at(10);
    let says = format!("<h1>Trip</h1><p>token {one}<span>{two}</span></p><p>{TOKEN}</p>");
    let got = shaped_as("a.html", says.as_bytes(), FileForm::Markdown).unwrap();
    let FileContent::Markdown { text } = got.content else {
        panic!("another form");
    };
    assert!(text.starts_with("# Trip") && !text.contains(two), "{text}");
    assert_eq!(got.veiled, 2);
    let plain = shaped_as("a.md", b"# Trip\n", FileForm::Markdown).unwrap();
    assert_eq!(
        plain.content,
        FileContent::Markdown {
            text: "# Trip\n".to_owned()
        }
    );
    for (name, says) in [("a.docx", b"no zip".as_slice()), ("a.png", &[0, 1, 2, 3])] {
        assert_eq!(
            shaped_as(name, says, FileForm::Markdown).err(),
            Some(Refused::Unfit)
        );
    }
}

#[test]
fn rows_and_values_come_covered_and_only_from_a_file_that_has_them() {
    let rows = shaped_as("a.csv", b"who,password\nana,Zr7kPq2mX9\n", FileForm::Table).unwrap();
    assert!(rows.veiled > 0 && !format!("{:?}", rows.content).contains("Zr7k"));
    let says = br#"{"password":"Zr7kPq2mX9","a":1}"#;
    let data = shaped_as("a.json", says, FileForm::Data).unwrap();
    assert!(data.veiled > 0 && !format!("{:?}", data.content).contains("Zr7k"));
    assert_eq!(
        shaped_as("a.json", says, FileForm::Table).err(),
        Some(Refused::Unfit)
    );
    assert_eq!(
        shaped_as("a.csv", b"a,b", FileForm::Data).err(),
        Some(Refused::Unfit)
    );
    let more = given(
        "a.json",
        says,
        FileForm::Data,
        Some("0.p1"),
        "p1",
        &seals,
        &|| false,
    );
    assert_eq!(more.err(), Some(Refused::Invalid));
}

#[test]
fn a_calendar_comes_as_its_events() {
    let says = b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Trip\r\nDTSTART;VALUE=DATE:20261221\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let got = shaped_as("a.ics", says, FileForm::Events).unwrap();
    let FileContent::Events { items } = got.content else {
        panic!("another form");
    };
    assert_eq!(
        (items[0].title.as_str(), items[0].starts_at.as_str()),
        ("Trip", "2026-12-21")
    );
    assert_eq!((&items[0].ends_at, &items[0].location), (&None, &None));
    assert_eq!(
        shaped_as("a.ics", b"hello", FileForm::Events).err(),
        Some(Refused::Unfit)
    );
}

#[test]
fn a_preview_is_made_anew_and_only_of_a_picture() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(1_280, 320)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let got = shaped_as("a.png", &png.into_inner(), FileForm::Preview).unwrap();
    assert!(got.unchecked);
    let FileContent::Preview {
        width,
        height,
        media,
        ..
    } = got.content
    else {
        panic!("another form");
    };
    assert_eq!((width, height, media.as_str()), (640, 160, "image/jpeg"));
    let avif = shaped_as("a.avif", b"any", FileForm::Preview).unwrap();
    assert!(matches!(
        avif.content,
        FileContent::Preview { width: 0, .. }
    ));
    let vector = shaped_as("a.svg", b"<svg/>", FileForm::Text).unwrap();
    assert!(matches!(vector.content, FileContent::Text { .. }));
    for (name, says) in [
        ("a.md", b"hello".as_slice()),
        ("a.heic", b"no picture"),
        ("a.SVG", b"<svg/>"),
    ] {
        assert_eq!(
            shaped_as(name, says, FileForm::Preview).err(),
            Some(Refused::Unfit)
        );
    }
}

fn wide(says: &str) -> Vec<u8> {
    let letters = says.encode_utf16().flat_map(u16::to_le_bytes);
    [0xff, 0xfe].into_iter().chain(letters).collect()
}

#[test]
fn a_text_of_two_bytes_a_letter_with_secrets_is_covered_and_given() {
    let says = [
        "password: Zr7kPq2mX9\n",
        "PASSWORD=Zr7kPq2mX9\r\nuser=ana\r\n",
        "{\"password\": \"Zr7kPq2mX9\", \"token\": \"Qx9fLm3nB7\"}",
        "contraseña = Zr7kPq2mX9\napi_key = Qx9fLm3nB7wE4r\n",
        "curl -u ana:Zr7kPq2mX9 https://ana:Zr7kPq2mX9@example.com\n",
        "export TOKEN='Zr7kPq2mX9'\n",
    ];
    for one in says {
        let got = text("a.log", &wide(one), None).unwrap_or_else(|why| panic!("{one}: {why:?}"));
        let words = words_of(&got);
        assert!(!words.contains("Zr7kPq2mX9") && got.veiled > 0, "{words}");
    }
}

#[test]
fn a_mark_of_two_bytes_over_words_of_one_hides_nothing_from_the_veil() {
    let says = [vec![0xff, 0xfe], format!("token = {TOKEN}\n").into_bytes()].concat();
    assert_eq!(text("a.log", &says, None).err(), Some(Refused::Unfit));
}

#[test]
fn a_text_cut_in_the_middle_of_a_letter_keeps_the_others() {
    let whole = "año, niño, señal\n".repeat(20);
    let cut = &whole.as_bytes()[2..];
    let one = text("a.log", cut, None).unwrap();
    assert!(words_of(&one).ends_with("año, niño, señal\n"));
}

#[test]
fn a_file_of_variables_written_the_old_way_covers_all_of_them_too() {
    let old = b"# contrase\xf1a del portal\nPORTAL=juanito77\nPIN=4821\n";
    let one = text(".env", old, None).unwrap();
    assert!(words_of(&one).starts_with("# contraseña") && one.veiled == 2);
    let read = |says: &[u8]| given(".env", says, FileForm::Bytes, None, "p1", &seals, &|| false);
    assert_eq!(read(old).unwrap().veiled, 2);
    assert_eq!(read(&[0, 1, 2, 3, 200, 201]).err(), Some(Refused::Unfit));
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

const PASSED: &str = "hunter2hunter2";

fn in_each_form() -> Vec<(&'static str, FileForm, String)> {
    let ics = format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART:20260101T100000Z\r\nSUMMARY:Door\r\n\
         DESCRIPTION:password: {PASSED}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    vec![
        (
            "a.log",
            FileForm::Text,
            format!("password = {PASSED}\nok\n"),
        ),
        ("a.md", FileForm::Markdown, format!("password: {PASSED}\n")),
        (
            "a.html",
            FileForm::Markdown,
            format!("<p>password: {PASSED}</p>"),
        ),
        (
            "a.csv",
            FileForm::Table,
            format!("user,password\nana,{PASSED}\n"),
        ),
        (
            "a.json",
            FileForm::Data,
            format!("{{\"password\":\"{PASSED}\"}}"),
        ),
        (
            "a.jsonl",
            FileForm::Data,
            format!("{{\"password\":\"{PASSED}\"}}\n"),
        ),
        (
            "a.toml",
            FileForm::Data,
            format!("password = \"{PASSED}\"\n"),
        ),
        (
            "a.xml",
            FileForm::Data,
            format!("<password>{PASSED}</password>"),
        ),
        ("a.ics", FileForm::Events, ics),
        ("a.log", FileForm::Bytes, format!("password = {PASSED}\n")),
    ]
}

fn said_by(one: &Given) -> String {
    match &one.content {
        FileContent::Bytes { bytes } => String::from_utf8(STANDARD.decode(bytes).unwrap()).unwrap(),
        other => serde_json::to_string(other).unwrap(),
    }
}

#[test]
fn every_form_covers_a_password_and_as_it_is_gives_what_the_file_says() {
    for (name, form, says) in in_each_form() {
        let read = |seals: Seals<'_>| {
            given(name, says.as_bytes(), form, None, "p1", seals, &|| false)
                .unwrap_or_else(|why| panic!("{name}: {why:?}"))
        };
        let covered = read(&seals);
        let hidden = said_by(&covered);
        assert!(covered.veiled > 0, "{name}");
        assert!(!hidden.contains(PASSED), "{name}: {hidden}");

        let open = read(&|_| Seal::open());
        let bare = said_by(&open);
        assert_eq!(open.veiled, 0, "{name}");
        assert!(
            bare.contains(PASSED) && !bare.contains('•'),
            "{name}: {bare}"
        );
        match &open.content {
            FileContent::Text { text } => assert_eq!(text, &says),
            FileContent::Markdown { text } if name == "a.md" => assert_eq!(text, &says),
            FileContent::Bytes { .. } => assert_eq!(bare, says),
            FileContent::Table { rows } => {
                assert_eq!(rows, &[["user", "password"], ["ana", PASSED]]);
            }
            FileContent::Data { value } => {
                let one = json!({ "password": PASSED });
                let expected = match name {
                    "a.jsonl" => json!([one]),
                    "a.xml" => {
                        json!({ "tag": "password", "attributes": {}, "inside": [PASSED] })
                    }
                    _ => one,
                };
                assert_eq!(value, &expected, "{name}");
            }
            FileContent::Events { items } => {
                assert_eq!(items[0].text, Some(format!("password: {PASSED}")));
            }
            _ => {}
        }
    }
}

#[test]
fn a_script_is_read_as_text_from_where_the_plugin_may_read_and_nowhere_else() {
    let lab = Lab::new();
    lab.put("save.sh", "\u{feff}exit 0\r\n");
    lab.put("raw.sh", [0xff, 0xfe, 0x00]);
    lab.put("long.sh", " ".repeat(SCRIPTS_AT_MOST + 1));
    lab.put("tisty/own.sh", "exit 0");
    let reads = |inside| lab.here(|here| script_in(here, &lab.place, Some(inside), &|_| None));

    let (said, at) = reads("save.sh").unwrap();
    assert_eq!(said, "exit 0\r\n");
    assert!(same(&at, &lab.place.real.join("save.sh")));
    assert_eq!(reads("raw.sh").unwrap_err(), Refused::Unfit);
    assert_eq!(reads("long.sh").unwrap_err(), Refused::TooBig);
    assert_eq!(reads("tisty/own.sh").unwrap_err(), Refused::Unfit);
    assert_eq!(reads("none.sh").unwrap_err(), Refused::Missing);
}

#[test]
fn a_read_nobody_waits_for_ends_in_the_middle_in_every_form() {
    use std::cell::Cell;
    let line = "a,b,c\n";
    let long = line.repeat(100_000);
    let page = format!("<p>{}</p>", "word\n".repeat(100_000));
    let mut odd = vec![0, 1, 2, 3, b'\n'];
    odd.extend(long.bytes().flat_map(|one| [one, 1]));
    let forms: [(&str, &[u8], FileForm); 5] = [
        ("a.txt", long.as_bytes(), FileForm::Text),
        ("a.bin", &odd, FileForm::Bytes),
        ("a.csv", long.as_bytes(), FileForm::Table),
        ("a.html", page.as_bytes(), FileForm::Markdown),
        ("a.md", long.as_bytes(), FileForm::Markdown),
    ];
    for (name, says, form) in forms {
        let looks = Cell::new(0);
        let gone = || {
            looks.set(looks.get() + 1);
            looks.get() > 3
        };
        let got = given(name, says, form, None, "p1", &seals, &gone);
        assert_eq!(got.err(), Some(Refused::Cancelled), "{name}");
        assert_eq!(looks.get(), 4, "{name}");
    }
}

#[test]
fn a_part_of_one_covered_and_of_one_as_it_is_never_go_on_with_each_other() {
    let says = format!("password = {PASSED}\n") + &"a line of words\n".repeat(PART / 16 + 1);
    let open = format!("p1{OPEN}");
    let bare = |_: usize| Seal::open();
    let read = |after: Option<&str>, print: &str, seals: Seals<'_>| {
        given(
            "a.log",
            says.as_bytes(),
            FileForm::Text,
            after,
            print,
            seals,
            &|| false,
        )
    };
    let covered = read(None, "p1", &seals).unwrap();
    let as_is = read(None, &open, &bare).unwrap();
    let (hidden_next, bare_next) = (covered.next.unwrap(), as_is.next.unwrap());
    assert!(bare_next.ends_with(OPEN) && !hidden_next.ends_with(OPEN));

    assert_eq!(
        read(Some(&bare_next), "p1", &seals).err(),
        Some(Refused::Changed)
    );
    assert_eq!(
        read(Some(&hidden_next), &open, &bare).err(),
        Some(Refused::Changed)
    );
    assert!(read(Some(&bare_next), &open, &bare).is_ok());
}

#[test]
fn whoever_waits_for_its_turn_leaves_once_nobody_waits_for_it() {
    let turn = Mutex::new(());
    let taken = alone(&turn, &|| false).unwrap();
    assert_eq!(alone(&turn, &|| true).err(), Some(Refused::Cancelled));
    let from = Instant::now();
    let later = || from.elapsed() > Duration::from_millis(100);
    assert_eq!(alone(&turn, &later).err(), Some(Refused::Cancelled));
    drop(taken);
    assert!(alone(&turn, &|| true).is_ok());
}

#[test]
fn a_page_that_would_grow_to_many_times_its_size_is_told_too_big() {
    let opened: String = (0..200).map(|nth| format!("<b id=x{nth}>")).collect();
    let says = format!("<p>{opened}start{}", "<p>line".repeat(5_000));
    let got = shaped_as("a.html", says.as_bytes(), FileForm::Markdown);
    assert_eq!(got.err(), Some(Refused::TooBig));
}
