use std::path::Path;

use super::{System, letter};
use crate::FolderNotices;

#[test]
fn only_a_disk_with_a_letter_may_give_notice() {
    for (at, on) in [
        (r"C:\Users\ana", Some(b'C')),
        (r"\\?\D:\photos", Some(b'D')),
        (r"\\server\share\photos", None),
        (r"\\?\UNC\server\share\photos", None),
        (r"\\wsl.localhost\Ubuntu\home\ana", None),
        (r"photos", None),
    ] {
        assert_eq!(letter(Path::new(at)), on, "{at}");
    }
}

#[test]
fn any_disk_but_the_one_windows_runs_from_is_looked_at() {
    assert!(!System.gives_notice(Path::new(r"\\?\1:\photos")));
}

#[test]
fn the_disk_windows_runs_from_gives_notice_however_it_is_written() {
    let root = std::env::var("SystemRoot").unwrap();
    assert!(System.gives_notice(Path::new(&root)));
    assert!(System.gives_notice(Path::new(&root.to_lowercase())));
    assert!(System.gives_notice(&Path::new(&root).canonicalize().unwrap()));
}
