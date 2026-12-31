use crate::{Current, FileIdentity, FolderMark, conformance};

#[test]
fn file_identity_keeps_the_contract() {
    let room = tempfile::tempdir().unwrap();
    let one = room.path().join("one");
    let link = room.path().join("link");
    let other = room.path().join("other");
    std::fs::write(&one, "one").unwrap();
    std::fs::hard_link(&one, &link).unwrap();
    std::fs::write(&other, "other").unwrap();

    conformance::file_identity(&Current, &one, &link, &other);
    assert_eq!(Current.told_apart(&one), Current.told_apart(&link));
    assert_ne!(Current.told_apart(&one), Current.told_apart(&other));
}

#[test]
fn a_path_that_is_not_there_is_told_apart_by_nothing() {
    let room = tempfile::tempdir().unwrap();

    assert_eq!(Current.told_apart(&room.path().join("gone")), None);
}

#[test]
fn a_mark_is_volume_and_index_in_hexadecimal_and_none_without_an_index() {
    assert_eq!(super::mark(0x1f, 0xa).as_deref(), Some("1f:a"));
    assert_eq!(super::mark(0x1f, 0), None);
}

#[test]
fn a_folder_is_the_same_by_its_index_and_date_whatever_its_disk_goes_by() {
    let one = |mark: &str, born| FolderMark {
        mark: mark.into(),
        born,
    };
    let was = one("1f:a", Some(7));
    assert!(was.is(&one("2e:a", Some(7))));
    assert!(!was.is(&one("1f:a", Some(8))), "its index was given again");
    assert!(!was.is(&one("1f:b", Some(7))));
    for (was, now) in [(None, Some(7)), (Some(7), None), (None, None)] {
        assert!(one("1f:a", was).is(&one("1f:a", now)));
        assert!(!one("1f:a", was).is(&one("2e:a", now)));
    }
}

#[test]
fn a_date_the_system_does_not_keep_is_no_date() {
    use std::time::{Duration, UNIX_EPOCH};
    let day = Duration::from_secs(86_400);
    let fat = UNIX_EPOCH + 3_652 * day;
    for none in [
        UNIX_EPOCH,
        UNIX_EPOCH - day,
        fat,
        fat + day / 2,
        fat - day / 2,
    ] {
        assert_eq!(super::nanos(none), None);
    }
    let made = UNIX_EPOCH + 20_000 * day;
    assert_eq!(super::nanos(made), Some(1_728_000_000_000_000_000));
}

#[test]
fn a_folder_keeps_its_mark_when_it_is_renamed() {
    let room = tempfile::tempdir().unwrap();
    let (one, two) = (room.path().join("one"), room.path().join("two"));
    std::fs::create_dir(&one).unwrap();
    let was = Current.folder_mark(&one).unwrap();
    assert_eq!(Some(&was.mark), Current.told_apart(&one).as_ref());
    std::fs::rename(&one, &two).unwrap();
    std::fs::create_dir(&one).unwrap();
    assert!(was.is(&Current.folder_mark(&two).unwrap()));
    assert!(!was.is(&Current.folder_mark(&one).unwrap()));
}
