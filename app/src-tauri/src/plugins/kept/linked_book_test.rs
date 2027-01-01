use super::*;

const HERE: &str = "machine-a";

fn led(bytes: &[u8], doc: &str) -> Led {
    Led {
        print: linked::printed(bytes),
        doc: doc.to_owned(),
    }
}

fn book_of(files: &[(&Path, Led)]) -> Book {
    Book {
        machine: HERE.to_owned(),
        files: files
            .iter()
            .map(|(at, led)| ((*at).to_owned(), led.clone()))
            .collect(),
    }
}

#[test]
fn a_book_round_trips_through_its_json_file() {
    let folder = tempfile::tempdir().unwrap();
    let book = book_of(&[(Path::new("/x/a.md"), led(b"one", "doc-1"))]);
    std::fs::write(folder.path().join(BOOK), serde_json::to_vec(&book).unwrap()).unwrap();

    assert_eq!(Book::open(folder.path(), HERE), book);
}

#[test]
fn a_book_of_another_machine_opens_empty() {
    let folder = tempfile::tempdir().unwrap();
    let book = book_of(&[(Path::new("/x/a.md"), led(b"one", "doc-1"))]);
    std::fs::write(folder.path().join(BOOK), serde_json::to_vec(&book).unwrap()).unwrap();

    let opened = Book::open(folder.path(), "machine-b");

    assert!(opened.files.is_empty());
    assert_eq!(opened.machine, "machine-b");
}

#[test]
fn a_book_opened_with_an_empty_here_opens_empty() {
    let folder = tempfile::tempdir().unwrap();
    let mut book = book_of(&[(Path::new("/x/a.md"), led(b"one", "doc-1"))]);
    book.machine = String::new();
    std::fs::write(folder.path().join(BOOK), serde_json::to_vec(&book).unwrap()).unwrap();

    assert!(Book::open(folder.path(), "").files.is_empty());
}

#[test]
fn a_missing_book_file_opens_empty() {
    let folder = tempfile::tempdir().unwrap();

    let opened = Book::open(folder.path(), HERE);

    assert!(opened.files.is_empty());
    assert_eq!(opened.machine, HERE);
}

#[test]
fn a_broken_book_file_opens_empty() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join(BOOK), b"{ not json").unwrap();

    assert!(Book::open(folder.path(), HERE).files.is_empty());
}

#[test]
fn the_folder_of_a_plugin_lies_beside_its_store_and_is_named_by_it() {
    let one = folder(Path::new("/p"), "kanban-board");

    assert_eq!(
        one,
        Path::new("/p").join("addon-linked").join("kanban-board")
    );
}

#[test]
fn a_plugin_disowned_loses_its_book_and_leaves_the_copies() {
    let private = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mine = folder(private.path(), "disowned");
    let other = folder(private.path(), "other");
    let at = home.path().join("a.md");
    std::fs::write(&at, b"now").unwrap();
    linked::keep(&mine, &at, b"before", None).unwrap();
    for one in [&mine, &other] {
        book_of(&[(&at, led(b"now", "doc-1"))]).save(one).unwrap();
    }

    disown(private.path(), "disowned");

    assert!(!mine.join(BOOK).exists());
    assert!(Book::open(&mine, HERE).doc(&at).is_none());
    assert_eq!(linked::kept(&mine, &at).len(), 1);
    assert!(Book::open(&other, HERE).doc(&at).is_some());
}

#[test]
fn disowning_a_plugin_that_wrote_nothing_is_harmless() {
    let private = tempfile::tempdir().unwrap();

    disown(private.path(), "never-wrote");

    assert!(!private.path().exists() || !private.path().join("addon-linked").exists());
}
