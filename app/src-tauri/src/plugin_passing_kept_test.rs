use std::path::Path;

use super::super::readers::{Reader, Way};
use super::*;

const ID: &str = "home-board";

fn one(word: Word, readers: Readers) -> Kept {
    Kept {
        word,
        title: "notes".to_owned(),
        mark: "there".to_owned(),
        readers,
    }
}

fn kept(word: Word, readers: &Readers) -> tempfile::TempDir {
    let private = tempfile::tempdir().unwrap();
    keep(private.path(), ID, "notes", one(word, readers.clone())).unwrap();
    private
}

fn heard(private: &Path, now: &Readers) -> Option<Word> {
    said(private, ID, "notes", "there", now)
}

fn grown() -> Vec<Readers> {
    let mut way = Readers::default();
    way.own.ways.insert(Way::Sites);
    let mut site = Readers::default();
    site.own.sites.insert("example.org".to_owned());
    let mut other = Readers::default();
    other.others.insert("other".to_owned(), Reader::default());
    let agents = Readers {
        agents: true,
        ..Readers::default()
    };
    let travels = Readers {
        travels: true,
        ..Readers::default()
    };
    vec![way, site, other, agents, travels]
}

#[test]
fn what_was_said_of_a_place_comes_back() {
    for word in [Word::Covered, Word::LeftOut, Word::AsIs] {
        let private = kept(word, &Readers::default());
        assert_eq!(heard(private.path(), &Readers::default()), Some(word));
        assert_eq!(
            all(private.path(), ID).unwrap()["notes"],
            one(word, Readers::default())
        );
        assert_eq!(
            said(private.path(), ID, "another", "there", &Readers::default()),
            None
        );
    }
}

#[test]
fn a_place_that_leads_elsewhere_is_forgotten() {
    for word in [Word::Covered, Word::LeftOut, Word::AsIs] {
        let private = kept(word, &Readers::default());
        let now = Readers::default();
        assert_eq!(said(private.path(), ID, "notes", "elsewhere", &now), None);
        assert!(all(private.path(), ID).unwrap().is_empty());
    }
}

#[test]
fn as_it_is_is_forgotten_for_good_the_first_time_a_reader_or_a_way_is_new() {
    for now in grown() {
        let private = kept(Word::AsIs, &Readers::default());
        assert_eq!(heard(private.path(), &now), None, "{now:?}");
        assert!(all(private.path(), ID).unwrap().is_empty(), "{now:?}");
        assert_eq!(heard(private.path(), &Readers::default()), None);
    }
}

#[test]
fn as_it_is_stays_while_fewer_read_it() {
    let mut then = Readers {
        travels: true,
        ..Readers::default()
    };
    then.own.sites.insert("example.org".to_owned());
    then.others.insert("other".to_owned(), Reader::default());
    let private = kept(Word::AsIs, &then);
    assert_eq!(heard(private.path(), &Readers::default()), Some(Word::AsIs));
    assert_eq!(heard(private.path(), &then), Some(Word::AsIs));
}

#[test]
fn covered_and_left_out_hold_whoever_comes_to_read() {
    for word in [Word::Covered, Word::LeftOut] {
        for now in grown() {
            let private = kept(word, &Readers::default());
            assert_eq!(heard(private.path(), &now), Some(word), "{now:?}");
            assert!(!all(private.path(), ID).unwrap().is_empty());
        }
    }
}

#[test]
fn a_file_nobody_can_read_says_nothing_and_is_written_anew() {
    let private = kept(Word::AsIs, &Readers::default());
    std::fs::write(file(private.path(), ID), b"{ no").unwrap();
    assert!(all(private.path(), ID).is_err());
    assert_eq!(heard(private.path(), &Readers::default()), None);

    let new = one(Word::LeftOut, Readers::default());
    keep(private.path(), ID, "notes", new).unwrap();
    assert_eq!(
        heard(private.path(), &Readers::default()),
        Some(Word::LeftOut)
    );
}

#[test]
fn a_place_let_go_leaves_the_others() {
    let private = kept(Word::LeftOut, &Readers::default());
    let other = one(Word::Covered, Readers::default());
    keep(private.path(), ID, "other", other).unwrap();
    let_go(private.path(), ID, "notes").unwrap();
    let left: Vec<String> = all(private.path(), ID).unwrap().into_keys().collect();
    assert_eq!(left, ["other"]);
}

#[test]
fn a_removed_plugin_takes_what_was_said_of_it_along() {
    let private = kept(Word::AsIs, &Readers::default());
    forget(private.path(), ID).unwrap();
    assert!(!file(private.path(), ID).exists());
    assert!(all(private.path(), ID).unwrap().is_empty());
    forget(private.path(), ID).unwrap();
}
