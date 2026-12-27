use super::*;
use crate::fakes::Fake;

#[test]
fn a_place_withheld_takes_a_word_and_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("one");
    std::fs::write(&from, b"bytes").unwrap();
    let place = Guarded::withheld(Fake::webdav());

    for name in ["docs/a-0001.md", "attachments/foto.jpg", NAMED] {
        assert!(
            matches!(
                place.put(name, &from, Expect::Absent),
                Err(Hitch::Barred(_))
            ),
            "{name}"
        );
    }
    assert!(place.renamed("docs/a-0001.md", "docs/b-0001.md").is_err());
    assert!(
        place
            .put(tisty_core::moved::NAMED, &from, Expect::Any)
            .is_ok()
    );

    let there: Vec<String> = place
        .list("")
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(there, [tisty_core::moved::NAMED]);
}

#[test]
fn a_place_guarded_takes_copies_until_it_may_not() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("one");
    std::fs::write(&from, b"bytes").unwrap();
    let left = std::sync::atomic::AtomicUsize::new(2);
    let place = Guarded::asking(
        Fake::webdav(),
        Box::new(move || {
            use std::sync::atomic::Ordering::SeqCst;
            match left.try_update(SeqCst, SeqCst, |one| one.checked_sub(1)) {
                Ok(_) => Ok(()),
                Err(_) => Err(Hitch::Barred(Trouble::Sealing("there".into()))),
            }
        }),
    );

    let put = |name: &str| place.put(name, &from, Expect::Absent);
    assert!(put("docs/a-0001.md").is_ok());
    assert!(put("docs/b-0001.md").is_ok());
    assert!(matches!(
        put("docs/c-0001.md"),
        Err(Hitch::Barred(Trouble::Sealing(_)))
    ));
    assert_eq!(place.list("docs").unwrap().len(), 2);
}
