use std::path::PathBuf;

use super::super::Begun;
use super::*;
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
        shaped: false,
        part: None,
    }
}

fn begun(at: &Path, row: Option<Row>) -> Begun {
    Begun {
        at: at.to_path_buf(),
        key: path_key(at),
        row,
        file: None,
        bare: None,
    }
}

fn files(book: &Book) -> Vec<PathBuf> {
    book.files().map(Path::to_path_buf).collect()
}

#[test]
fn a_file_whose_words_were_forgotten_stays_only_for_what_had_been_there() {
    let [own, other, lone] = ["own.md", "other.md", "lone.md"].map(PathBuf::from);
    let mut book = Book::fresh("dev_here");
    book.known(&own, "own", "p/a/notes", "print", Finish::default());
    book.known(&other, "other", "p/b/notes", "print", Finish::default());
    book.known(&lone, "other", "p/b/notes", "print", Finish::default());
    book.forget_bases();

    let goes = [
        (own.as_path(), "p/a/notes", "own"),
        (other.as_path(), "p/a/more", "own"),
    ];
    let only = book.of_only(|doc| doc == "own", goes);
    assert_eq!(files(&only), [own]);
    assert_eq!(files(&book).len(), 3);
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

    let only = book.of_only(|doc| doc == "own", []);
    let halfway = [&own, &other, &leaves, &left].map(|at| only.halfway(at));
    assert_eq!(halfway, [true, false, true, false]);
    assert_eq!(files(&only), [leaves]);
}
