use super::*;

// One test for all of it: what leaves and who stays are of the whole program.
#[test]
fn tisty_stays_once_for_the_window_whose_change_was_refused_as_it_left() {
    asked_by("main", noted);
    assert_eq!(
        who_stays(),
        None,
        "nobody was leaving, so its window says it"
    );

    crate::unfiled::leaves();
    asked_by("main", || {});
    assert_eq!(who_stays(), None);
    asked_by("quick", || {
        noted();
        kept();
    });
    assert_eq!(who_stays(), None, "kept for the next start");
    noted();
    asked_by("main", || {});
    assert_eq!(who_stays(), None, "what came before is not of this one");

    asked_by("main", || {
        let _ = crate::answers::papers::unwritten(tisty_core::Error::AlreadyRunning);
    });
    assert_eq!(who_stays().as_deref(), Some("main"), "a document too");

    asked_by("view-1", noted);
    asked_by("main", || {});
    assert_eq!(who_stays().as_deref(), Some("view-1"));
    assert_eq!(who_stays(), None);
}
