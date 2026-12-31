use tisty_plugin::calls::{Ask, By};

use super::*;
use crate::plugins::door::lacks::testing::{record, system};
use crate::plugins::kept::os_folders::testing::{bases, letting, untouched};

const NOTES: &str = "{home}/Documents/notes/**";
const SKILLS: &str = "{home}/.claude/skills/**";

#[test]
fn the_standing_of_a_method_looks_first_at_the_system_and_the_person() {
    let room = tempfile::tempdir().unwrap();
    let doors = untouched(room.path());
    let one = record(&["linked.read", "tasks.read"], &["tasks.read"], &[NOTES]);
    let told = |method| {
        bases(Path::new("/Users/ana"), |bases| {
            standing(&one, method, None, &doors, bases)
        })
    };
    assert_eq!(told(Method::TasksList), Ok(None));
    assert_eq!(
        told(Method::LinkedGet).unwrap().map(|one| one.by),
        Some(By::Person)
    );
}

#[test]
fn the_standing_of_one_file_is_that_of_its_folder() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let doors = untouched(home);
    let one = record(&["linked.read"], &["linked.read"], &[NOTES]);
    let told = |path| {
        bases(home, |bases| {
            standing(&one, Method::LinkedGet, Some(path), &doors, bases)
        })
    };
    assert_eq!(
        told("{home}/Documents/notes/a.md"),
        Ok(Some(system(Ask::Now)))
    );
    assert_eq!(
        told("{home}/Documents/else/a.md"),
        Err(Refused::Unapproved),
        "a name the person did not approve tells nothing of its folder"
    );
    assert_eq!(told("no such name"), Err(Refused::Invalid));
}

#[test]
fn with_no_file_named_one_place_within_reach_is_enough() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let told = |linked: &[&str]| {
        let one = record(&["linked.read"], &["linked.read"], linked);
        bases(home, |bases| {
            standing(&one, Method::LinkedList, None, &letting(room.path()), bases)
        })
    };
    assert_eq!(told(&[NOTES, SKILLS]), Ok(None));
    assert_eq!(told(&[NOTES]), Ok(Some(system(Ask::Now))));
    assert_eq!(
        told(&[]),
        Ok(None),
        "with none approved there is nothing barred"
    );
}

#[test]
fn only_an_approved_file_is_named() {
    let one = record(&["linked.read"], &["linked.read"], &[NOTES]);
    let home = std::env::temp_dir();
    let said = |path| bases(&home, |bases| named(&one, path, bases));
    assert_eq!(said(None), Ok(vec![NOTES.to_owned()]));
    let file = "{home}/Documents/notes/a.md";
    assert_eq!(said(Some(file)), Ok(vec![file.to_owned()]));
    assert_eq!(said(Some("{home}/.claude/x.md")), Err(Refused::Unapproved));
    assert_eq!(
        said(Some(NOTES)),
        Ok(vec![NOTES.to_owned()]),
        "a name is asked for as the list told it"
    );
    assert_eq!(
        said(Some("{home}/Documents/else/**")),
        Err(Refused::Invalid)
    );
}

#[test]
fn a_name_that_reaches_every_cloud_is_told_of_each_one() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let clouds = home.join("Library").join("CloudStorage");
    std::fs::create_dir_all(clouds.join("Dropbox")).unwrap();
    std::fs::create_dir_all(clouds.join("OneDrive")).unwrap();
    const CLOUDS: &str = "{home}/Library/CloudStorage/**";
    let one = record(&["linked.read"], &["linked.read"], &[CLOUDS]);
    let told = |doors: &Doors| {
        bases(home, |bases| {
            (
                standing(&one, Method::LinkedList, None, doors, bases),
                kept(&one.linked, doors, bases),
            )
        })
    };

    let (stands, folders) = told(&letting(home));
    assert_eq!(stands, Ok(Some(system(Ask::Now))));
    assert_eq!(folders.len(), 2);

    letting(home).knock(Some(home), [clouds.join("Dropbox")]);
    let (stands, folders) = told(&letting(home));
    assert_eq!(stands, Ok(None), "one of them is enough");
    let asks: Vec<_> = folders.iter().map(|one| one.ask).collect();
    assert_eq!(asks, [None, Some(Ask::Now)]);
}

#[test]
fn a_file_of_tisty_is_not_named_though_a_pattern_reaches_it() {
    let one = record(
        &["linked.read"],
        &["linked.read"],
        &["{home}/.tisty/data/**"],
    );
    let home = std::env::temp_dir();
    let file = "{home}/.tisty/data/docs/a.md";

    assert_eq!(
        bases(&home, |bases| named(&one, Some(file), bases)),
        Err(Refused::Unapproved)
    );
}
