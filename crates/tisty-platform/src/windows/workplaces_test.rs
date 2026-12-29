use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use super::plain;
use crate::Workplaces;
use crate::system::{System, system32};

fn cmd(words: &str) -> Command {
    let mut command = Command::new(system32().unwrap().join("cmd.exe"));
    command.args(["/d", "/c"]).raw_arg(words);
    command
}

fn run_in(real: &std::path::Path, words: &str) -> Output {
    let (mut command, _kept) = System.working_in(cmd(words), real).unwrap();
    command.output().unwrap()
}

#[test]
fn a_program_works_in_the_folder_written_as_any_program_takes_it() {
    let room = tempfile::tempdir().unwrap();
    let real = std::fs::canonicalize(room.path()).unwrap();

    let out = run_in(&real, "cd");

    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert_eq!(PathBuf::from(&said), plain(&real));
    assert!(!said.starts_with(r"\\?\"), "{said}");
}

#[test]
fn a_program_left_in_the_folder_does_not_run_for_its_name_alone() {
    let room = tempfile::tempdir().unwrap();
    let real = std::fs::canonicalize(room.path()).unwrap();
    std::fs::write(real.join("tisty-planted.cmd"), "@echo planted\r\n").unwrap();

    assert!(!run_in(&real, "tisty-planted").status.success());
    assert!(run_in(&real, r".\tisty-planted").status.success());
}

#[test]
fn a_link_in_the_folders_place_is_refused() {
    let room = tempfile::tempdir().unwrap();
    let room = std::fs::canonicalize(room.path()).unwrap();
    let (real, other) = (room.join("place"), room.join("other"));
    std::fs::create_dir(&other).unwrap();
    let linked = cmd(&format!(
        "mklink /J \"{}\" \"{}\"",
        plain(&real).display(),
        plain(&other).display()
    ))
    .output()
    .unwrap();
    assert!(linked.status.success() && real.exists(), "{linked:?}");

    assert!(System.working_in(cmd("cd"), &real).is_err());
}

#[test]
fn nobody_swaps_the_folder_between_the_look_and_the_start() {
    let room = tempfile::tempdir().unwrap();
    let above = std::fs::canonicalize(room.path()).unwrap().join("above");
    let real = above.join("place");
    std::fs::create_dir_all(&real).unwrap();

    let (_command, kept) = System.working_in(cmd("cd"), &real).unwrap();

    assert!(std::fs::rename(&real, above.join("aside")).is_err());
    assert!(std::fs::rename(&above, above.with_extension("aside")).is_err());
    drop(kept);
    assert!(std::fs::rename(&real, above.join("aside")).is_ok());
}
