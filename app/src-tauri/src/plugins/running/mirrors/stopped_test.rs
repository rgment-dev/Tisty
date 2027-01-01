use std::cell::RefCell;

use super::*;

const HERE: &str = "machine-here";

fn tells(data: &Path, crossed: Crossed, heard: Heard) -> Vec<&'static str> {
    let said = RefCell::new(Vec::new());
    told((data, HERE), crossed, |one| {
        said.borrow_mut().push(one);
        heard
    });
    said.into_inner()
}

#[test]
fn it_is_told_once_and_again_only_if_they_let_it_write_in_between() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    assert!(tells(data, Crossed::Settled, Heard::Done).is_empty());
    assert!(!at(data).exists(), "with nothing to tell nothing is kept");

    let said = ["agentsStoppedDenied"];
    assert_eq!(tells(data, Crossed::Denied, Heard::Done), said);
    assert!(tells(data, Crossed::Denied, Heard::Done).is_empty());
    tells(data, Crossed::Settled, Heard::Done);
    assert!(tells(data, Crossed::Denied, Heard::Done).is_empty());

    Stopped::let_write(data, HERE);
    assert_eq!(tells(data, Crossed::Denied, Heard::Done), said);
}

#[test]
fn what_could_not_be_told_is_told_later() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    for crossed in [Crossed::Denied, Crossed::Anew] {
        Stopped::asks_anew(data, HERE).unwrap();
        assert_eq!(tells(data, crossed, Heard::Later(None)).len(), 1);
        assert_eq!(tells(data, crossed, Heard::Done).len(), 1);
        assert!(tells(data, crossed, Heard::Done).is_empty());
    }
    assert!(Stopped::is_asked_anew(data, HERE));
    Stopped::answered(data, HERE);
    assert!(!Stopped::is_asked_anew(data, HERE));
}

#[test]
fn a_mark_of_another_computer_or_that_does_not_read_counts_for_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    told((data, "another"), Crossed::Denied, |_| Heard::Done);
    assert_eq!(tells(data, Crossed::Denied, Heard::Done).len(), 1);
    std::fs::write(at(data), "{").unwrap();
    assert_eq!(tells(data, Crossed::Denied, Heard::Done).len(), 1);
}
