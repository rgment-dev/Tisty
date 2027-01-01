use super::*;
use crate::plugins::asking::placed::testing::*;

#[test]
fn what_is_kept_is_read_back_and_a_file_that_does_not_read_is_never_written_over() {
    let private = tempfile::tempdir().unwrap();
    let mut lab = Lab::new();
    lab.folder("notes");
    let (sheet, _) = lab
        .ask(&holding(&["files.read"]), notes(&["read"]))
        .unwrap();
    let chosen: Vec<Placed> = sheet.offers.values().cloned().collect();
    changed(private.path(), "board", |all| {
        kept(all, chosen.clone(), None)
    })
    .unwrap();
    lab.kept = read(private.path(), "board").unwrap();
    assert_eq!(lab.kept.get("notes"), chosen.first());
    assert_eq!(read(private.path(), "other").unwrap(), Places::default());

    std::fs::write(file(private.path(), "board"), "{ torn").unwrap();
    let again = changed(private.path(), "board", |all| kept(all, chosen, None));
    assert_eq!(again.unwrap_err(), Refused::Failed);
    let left = std::fs::read_to_string(file(private.path(), "board")).unwrap();
    assert_eq!(left, "{ torn");

    forget(private.path(), "board").unwrap();
    forget(private.path(), "board").unwrap();
    assert_eq!(read(private.path(), "board").unwrap(), Places::default());
}

#[test]
fn what_is_kept_goes_when_the_person_leaves_tisty() {
    let root = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(root.path().join("data"), root.path().join("config"));
    let kept = file(&paths.private(), "board");
    assert_eq!(kept.parent(), Some(paths.plugin_places().as_path()));
    assert!(paths.swept_on_leaving().contains(&paths.plugin_places()));
}

/// Why `files.read` is given with no question to who had `agents.import`: it reaches nothing by itself.
#[test]
fn a_permission_to_read_files_reads_none_until_a_place_is_chosen() {
    let record = holding(&["files.read", "files.pick"]);
    let none = Places::default();
    for place in ["notes", "a", "/", "C:", "~"] {
        assert_eq!(
            readable(&|id| granted(&record, id), &none, &none, place),
            Err(Refused::Missing)
        );
    }
}

#[test]
fn only_what_was_given_to_be_read_is_read_and_with_the_permission_for_it() {
    let mut lab = Lab::new();
    let at = lab.folder("notes");
    let one = |id: &str, kind, uses: &[PlaceUse]| Placed {
        id: id.to_owned(),
        title: String::new(),
        kind,
        uses: uses.to_vec(),
        at: at.clone(),
        real: at.clone(),
        suggested: None,
        distro: None,
        endings: Vec::new(),
    };
    lab.kept
        .keep(one("folder", PlaceKind::Folder, &[PlaceUse::Read]));
    lab.kept
        .keep(one("out", PlaceKind::Folder, &[PlaceUse::Out]));
    let mut once = Places::default();
    once.keep(one("file", PlaceKind::Files, &[PlaceUse::Read]));
    let read = |granted: &[&str], place: &str| {
        let record = holding(granted);
        readable(&|id| super::granted(&record, id), &lab.kept, &once, place).map(|one| one.id)
    };
    assert_eq!(read(&["files.read"], "folder").unwrap(), "folder");
    assert_eq!(read(&["files.pick"], "file").unwrap(), "file");
    assert!(matches!(
        read(&["files.pick"], "folder"),
        Err(Refused::Lacks(_))
    ));
    assert_eq!(read(&["files.read"], "out"), Err(Refused::Unapproved));
    assert_eq!(read(&["files.read"], "other"), Err(Refused::Missing));
}

#[test]
fn what_goes_takes_the_yes_to_its_mirrors_first() {
    use tisty_core::api::syncing::mirror::Grant;
    let private = tempfile::tempdir().unwrap();
    let home = private.path().join(MIRRORS);
    let here = tisty_core::machine::here().unwrap();
    let names = ["board/m", "loose:board/m", "other/m"];
    let agrees = || {
        let grant = Grant {
            said: "print".into(),
            roots: [("a".into(), "a".into()), ("b".into(), "b".into())].into(),
            ..Grant::default()
        };
        let mut book = Book::fresh(&here);
        for name in names {
            book.grant(name, Some(grant.clone()));
        }
        book.keep(&home).unwrap();
    };
    let reaches = |name: &str, place: &str| {
        let book = Book::open(&home, &here).unwrap();
        let grant = book.granted(name, "print");
        grant.is_some_and(|one| one.reaches(place, Path::new(place)))
    };

    agrees();
    taken_away(private.path(), "board", "a").unwrap();
    assert_eq!(names.map(|one| reaches(one, "a")), [false, false, true]);
    assert_eq!(names.map(|one| reaches(one, "b")), [true, true, true]);

    agrees();
    forget(private.path(), "board").unwrap();
    assert_eq!(names.map(|one| reaches(one, "b")), [false, false, true]);
    let paths = tisty_core::Paths::new("data", "config");
    assert_eq!(paths.mirrors(), paths.private().join(MIRRORS));
}

#[test]
fn what_was_said_yes_to_before_there_were_mirrors_goes_with_its_plugin_or_its_place() {
    use tisty_core::api::syncing::mirror::Grant;
    let here = tisty_core::machine::here().unwrap();
    let began = |private: &Path, name: &str| {
        let mut book = Book::open(&private.join(MIRRORS), &here).unwrap();
        let first = book.began(name, Grant::default());
        book.grant(name, Some(Grant::default()));
        book.began_at(name, "claude", "one".into());
        let reaches = (book.granted(name, "")).is_some_and(|one| one.roots.contains_key("claude"));
        (first, reaches)
    };
    let private = || tempfile::tempdir().unwrap();
    let (removed, taken, other) = (private(), private(), private());
    forget(removed.path(), "agents").unwrap();
    assert_eq!(began(removed.path(), "agents/claude-main"), (false, false));
    taken_away(taken.path(), "agents", "claude").unwrap();
    assert_eq!(began(taken.path(), "agents/claude-main"), (true, false));
    forget(other.path(), "board").unwrap();
    assert_eq!(began(other.path(), "agents/claude-main"), (true, true));
}
