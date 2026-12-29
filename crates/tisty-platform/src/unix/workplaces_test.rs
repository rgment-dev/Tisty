use std::os::unix::fs::symlink;
use std::process::Command;

use crate::{Current, Workplaces};

fn pwd() -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "pwd -P; printf '%s' \"$SAID\""]);
    command.env("SAID", "a b");
    command
}

#[test]
fn a_program_works_in_the_folder_with_its_words_and_its_variables() {
    let room = tempfile::tempdir().unwrap();
    let real = std::fs::canonicalize(room.path()).unwrap().join("a 'b' $c");
    std::fs::create_dir(&real).unwrap();

    let (mut command, _kept) = Current.working_in(pwd(), &real).unwrap();
    let out = command.output().unwrap();

    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(said, format!("{}\na b", real.display()));
}

#[test]
fn a_link_in_the_folders_place_is_refused() {
    let room = tempfile::tempdir().unwrap();
    let room = std::fs::canonicalize(room.path()).unwrap();
    std::fs::create_dir(room.join("other")).unwrap();
    symlink(room.join("other"), room.join("place")).unwrap();

    assert!(Current.working_in(pwd(), &room.join("place")).is_err());
}

#[test]
fn a_folder_swapped_after_the_look_is_never_worked_in() {
    let room = tempfile::tempdir().unwrap();
    let room = std::fs::canonicalize(room.path()).unwrap();
    let place = room.join("place");
    std::fs::create_dir(room.join("other")).unwrap();
    std::fs::create_dir(&place).unwrap();
    let (mut command, _kept) = Current.working_in(pwd(), &place).unwrap();

    std::fs::remove_dir(&place).unwrap();
    symlink(room.join("other"), &place).unwrap();
    let out = command.output().unwrap();

    assert_eq!(out.status.code(), None);
    assert!(out.stdout.is_empty(), "{out:?}");
}
