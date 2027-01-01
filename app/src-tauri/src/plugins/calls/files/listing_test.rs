use std::path::PathBuf;

use tisty_plugin::calls::files::PlaceUse;
use tisty_plugin::calls::things::Inside;
use tisty_plugin::calls::{Cause, Lacks};

use super::*;
use crate::making_links::link;
use crate::plugins::kept::placed::reading::taken;
use crate::plugins::kept::placed::standing::Linux;

pub struct Lab {
    pub home: tempfile::TempDir,
    pub place: Placed,
}

fn none(_: &str) -> Option<PathBuf> {
    None
}

impl Lab {
    pub fn new() -> Self {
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

    pub fn put(&self, name: &str, says: impl AsRef<[u8]>) -> PathBuf {
        let at = self.place.at.join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, says).unwrap();
        at
    }

    pub fn here<T>(&self, look: impl FnOnce(&Here<'_>) -> T) -> T {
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

    pub fn take(&self, inside: &str) -> Result<Vec<u8>, Refused> {
        self.here(|here| taken(here, &self.place, Some(inside), 1_000_000, &|_| None))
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
