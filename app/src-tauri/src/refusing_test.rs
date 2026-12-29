use super::*;

#[test]
fn a_machine_behind_a_peer_is_refused_naming_the_peer() {
    let said = blamed(
        "store",
        "a write was refused",
        tisty_core::Error::BehindAPeer {
            version: 21,
            device: "dev_b".into(),
        },
    );

    assert_eq!(said.code, "writesBehind");
    assert_eq!(said.name.as_deref(), Some("dev_b"));
}

#[test]
fn a_copy_that_could_not_be_kept_is_refused_saying_why() {
    let said = blamed(
        "store",
        "a write was refused",
        tisty_core::Error::NotKeptBefore {
            why: "the disk is full".into(),
        },
    );

    assert_eq!(said.code, "notKeptBefore");
    assert_eq!(said.name.as_deref(), Some("the disk is full"));
}

#[test]
fn a_busy_store_is_told_in_words_of_its_own_and_never_in_those_of_the_core() {
    let busy = || tisty_core::Error::AlreadyRunning;

    for said in [
        blamed("store", "a write was refused", busy()),
        Refusal::from(busy()),
        or_behind(&busy(), Refusal::about("cannotWrite", busy().to_string())),
    ] {
        assert_eq!((said.code, said.name), ("storeBusy", None));
    }
}

const LANGUAGES: [&str; 3] = ["es", "en", "fr"];
const CAUSES: [Cause; 4] = [Cause::Damaged, Cause::Newer, Cause::Denied, Cause::Stuck];
const WHY: &str = "expected ident at line 1 column 2";

fn left_by(cause: Cause) -> NotPutBack {
    NotPutBack {
        at: std::path::PathBuf::from("data").join(".replaced-9"),
        cause,
        why: WHY.into(),
    }
}

#[test]
fn what_was_not_put_back_is_told_with_its_folder_and_never_with_the_technical_reason() {
    for lang in LANGUAGES {
        for cause in CAUSES {
            for itself in [false, true] {
                let left = left_by(cause);

                let told = not_put_back_words(lang, &left, itself);

                let at = left.at.display().to_string();
                assert!(told.contains(&at), "{lang} {cause:?}: {told}");
                assert!(!told.contains("{{"), "{lang} {cause:?}: {told}");
                assert!(!told.contains(WHY), "{lang} {cause:?}: {told}");
            }
        }
    }
}

#[test]
fn what_an_update_does_not_solve_says_whom_to_write_to() {
    for lang in LANGUAGES {
        for cause in [Cause::Damaged, Cause::Denied, Cause::Stuck] {
            let told = not_put_back_words(lang, &left_by(cause), true);

            assert!(
                told.contains("rgment@tisty.app"),
                "{lang} {cause:?}: {told}"
            );
        }
    }
}

#[test]
fn each_cause_is_told_in_words_of_its_own() {
    for lang in LANGUAGES {
        let told: std::collections::BTreeSet<_> = CAUSES
            .iter()
            .map(|cause| not_put_back_words(lang, &left_by(*cause), true))
            .collect();

        assert_eq!(told.len(), CAUSES.len(), "{lang}: {told:?}");
    }
}

#[test]
fn a_copy_that_does_not_update_itself_says_who_does_only_when_an_update_is_what_it_takes() {
    for lang in LANGUAGES {
        let how = native::text(lang, "behindHow");
        assert!(!how.is_empty(), "{lang}");

        let by_hand = not_put_back_words(lang, &left_by(Cause::Newer), false);
        let by_itself = not_put_back_words(lang, &left_by(Cause::Newer), true);

        assert!(by_hand.ends_with(how), "{lang}: {by_hand}");
        assert!(!by_itself.contains(how), "{lang}: {by_itself}");
    }
}
