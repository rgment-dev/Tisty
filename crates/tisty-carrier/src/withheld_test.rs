use super::*;
use crate::fakes::Fake;

#[test]
fn a_place_withheld_takes_a_word_and_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("one");
    std::fs::write(&from, b"bytes").unwrap();
    let place = Withheld(Fake::webdav());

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
