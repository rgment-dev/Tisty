use std::path::{Path, PathBuf};

use super::super::Begun;
use super::*;
use crate::linked::path_key;
use crate::mirror::{Finish, Row};

fn row(at: &Path, doc: &str) -> Row {
    Row {
        at: at.to_path_buf(),
        doc: doc.into(),
        from: "p/a/notes".into(),
        said: "print".into(),
        file: "print".into(),
        before: Vec::new(),
        words: String::new(),
        finish: Finish::default(),
        came: false,
        hid: 0,
        dropped: false,
        apart: false,
        shaped: false,
        part: None,
    }
}

fn begun(at: &Path, row: Option<Row>) -> Begun {
    Begun {
        at: at.to_path_buf(),
        key: path_key(at),
        also: Vec::new(),
        row,
        file: None,
        bare: None,
    }
}

fn files(book: &Book) -> Vec<PathBuf> {
    book.files().map(Path::to_path_buf).collect()
}

#[test]
fn a_file_whose_words_were_forgotten_stays_only_where_it_was_of_those() {
    let home = tempfile::tempdir().unwrap();
    let [own, other, old] = ["own.md", "other.md", "old.md"].map(PathBuf::from);
    let mut book = Book::fresh("dev_here");
    for (at, doc) in [(&own, "own"), (&other, "other"), (&old, "own")] {
        book.known(at, doc, "p/a/notes", "print", Finish::default());
    }
    book.forget_bases();
    book.were_of.remove(&path_key(&old));
    book.keep(home.path()).unwrap();

    let mut book = Book::open(home.path(), "dev_here").unwrap();
    assert_eq!(
        files(&book.of_only(|doc| doc == "own")),
        std::slice::from_ref(&own)
    );
    assert_eq!(files(&book).len(), 3);
    book.lay(row(&own, "other"));
    assert!(files(&book.of_only(|doc| doc == "own")).is_empty());
}

#[test]
fn what_was_cut_halfway_stays_only_where_it_is_of_those() {
    let [own, other, leaves, left] = ["a.md", "b.md", "c.md", "d.md"].map(PathBuf::from);
    let mut book = Book::fresh("dev_here");
    book.lay(row(&leaves, "own"));
    book.lay(row(&left, "other"));
    for one in [
        begun(&own, Some(row(&own, "own"))),
        begun(&other, Some(row(&other, "other"))),
        begun(&leaves, None),
        begun(&left, None),
    ] {
        book.begun.insert(path_key(&one.at), one);
    }

    let only = book.of_only(|doc| doc == "own");
    let halfway = [&own, &other, &leaves, &left].map(|at| only.halfway(at));
    assert_eq!(halfway, [true, false, true, false]);
    assert_eq!(files(&only), [leaves]);
}

#[test]
fn a_file_of_several_cut_halfway_stays_while_one_of_them_is_of_those() {
    let [first, second] = ["a.md", "b.md"].map(PathBuf::from);
    let mut book = Book::fresh("dev_here");
    book.lay(row(&first, "other"));
    book.lay(row(&second, "own"));
    let both = Begun {
        also: vec![path_key(&second)],
        ..begun(&first, None)
    };
    book.begun.insert(path_key(&first), both);

    assert!(book.of_only(|doc| doc == "own").halfway(&first));
    assert!(!book.of_only(|doc| doc == "nobody").halfway(&first));
}
