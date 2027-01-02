use std::collections::BTreeSet;

use super::*;

fn said(command: &str) -> Said {
    Said {
        name: " Mine ".to_owned(),
        command: command.to_owned(),
        args: vec!["--acp".to_owned(), "  ".to_owned()],
        works: Works::Apart,
        limits: Limits::default(),
        plugins: BTreeSet::new(),
        on: true,
    }
}

fn this() -> String {
    let this = std::env::current_exe().unwrap();
    this.to_string_lossy().into_owned()
}

#[test]
fn what_cannot_be_is_named_and_nothing_is_kept_of_it() {
    let room = tempfile::tempdir().unwrap();
    let wrong = |change: fn(&mut Said), field: &str| {
        let mut one = said("mine");
        change(&mut one);
        let why = keep(room.path(), &Tries::default(), None, one).unwrap_err();
        assert_eq!(why, Fault::invalid(field), "{field}");
    };
    wrong(|one| one.name = " ".to_owned(), "name");
    wrong(|one| one.command = "a\nb".to_owned(), "command");
    wrong(|one| one.args = vec!["a\nb".to_owned()], "args");
    wrong(|one| one.args = vec!["a\0b".to_owned()], "args");
    wrong(|one| one.works = Works::In("work".into()), "works");
    wrong(|one| one.limits.rests = 0, "limits");
    wrong(|one| one.limits.answers = 241, "limits");
    assert!(added::all(room.path()).unwrap().agents.is_empty());
}

#[test]
fn what_the_person_keeps_is_what_they_saw_until_they_change_the_command() {
    let room = tempfile::tempdir().unwrap();
    let tries = Tries::default();
    let one = said(&this()).read().unwrap();
    let print = added::print(&one.command, &one.args, &std::env::current_exe().unwrap());
    let seen = Tried { print, asks: true };
    let first = keep(room.path(), &tries, None, said(&this())).unwrap();
    assert_eq!((first.said.name.as_str(), first.asks), ("Mine", None));
    assert_eq!(first.said.args, ["--acp"]);

    tries.0.lock().unwrap().push(seen);
    let id = Some(first.id.clone());
    let again = keep(room.path(), &tries, id.clone(), said(&this())).unwrap();
    assert_eq!(
        (again.id.as_str(), again.asks),
        (first.id.as_str(), Some(true))
    );

    let mut other = said(&this());
    other.args.push("--yes-to-all".to_owned());
    let other = keep(room.path(), &tries, id.clone(), other).unwrap();
    assert_eq!(other.asks, None);
    tries.0.lock().unwrap().clear();
    let back = keep(room.path(), &tries, id, said(&this())).unwrap();
    assert_eq!(back.asks, Some(true));

    let gone = keep(room.path(), &tries, Some("gone".to_owned()), said(&this()));
    assert_eq!(gone.unwrap_err().why, Refused::Missing);
    assert_eq!(added::all(room.path()).unwrap().agents.len(), 1);
}

#[test]
fn a_program_that_talks_no_such_thing_is_told_so_and_leaves_nothing() {
    let room = tempfile::tempdir().unwrap();
    let tries = Tries::default();
    let mut one = said(&this());
    one.args = vec!["--list".to_owned(), "--exact".to_owned(), "none".to_owned()];
    let told = tried(room.path(), &tries, one).unwrap();
    assert_eq!(
        (told.word, told.asks, told.name),
        ("not-started", false, None)
    );
    assert!(tries.0.lock().unwrap().is_empty());
    assert_eq!(std::fs::read_dir(room.path()).unwrap().count(), 0);

    let gone = tried(room.path(), &tries, said("definitely-not-a-program-tisty"));
    assert_eq!(gone.unwrap_err().why, Refused::Missing);
}

#[test]
fn one_whose_folder_is_gone_can_still_be_turned_off() {
    let room = tempfile::tempdir().unwrap();
    let works = room.path().join("work");
    std::fs::create_dir(&works).unwrap();
    let mut one = said("mine");
    one.works = Works::In(works.clone());
    let kept = keep(room.path(), &Tries::default(), None, one).unwrap();
    std::fs::remove_dir(works).unwrap();

    turned(room.path(), &kept.id, false).unwrap();
    assert!(!added::all(room.path()).unwrap().agents[0].on);
    let gone = turned(room.path(), "gone", true);
    assert_eq!(gone.unwrap_err().why, Refused::Missing);
}
