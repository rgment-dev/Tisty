use super::testing::{key, watch};
use super::*;

#[test]
fn with_nobody_left_watching_nothing_is_wanted() {
    let watches = Watches::default();
    assert!(!watches.any());
    watches.begin(key("main", "a", "1"), watch(false)).unwrap();
    watches.begin(key("doc", "a", "1"), watch(false)).unwrap();
    let again = watches.begin(key("main", "a", "1"), watch(false));
    assert_eq!(again, Err(Refused::Invalid));
    watches.forget("doc");
    assert!(watches.any());
    watches.end(|one| *one == key("main", "a", "1"));
    assert!(!watches.any());
}

#[test]
fn a_plugin_that_watches_too_much_leaves_room_to_the_others() {
    let watches = Watches::default();
    for nth in 0..MOST_OF_A_PLUGIN {
        let one = key("main", "a", &nth.to_string());
        watches.begin(one, watch(false)).unwrap();
    }
    let full = watches.begin(key("doc", "a", "more"), watch(false));
    assert_eq!(full, Err(Refused::Full));
    assert!(watches.begin(key("main", "b", "1"), watch(false)).is_ok());
}

#[test]
fn whoever_watches_hears_of_the_links_read_after_a_save_and_no_more() {
    let watches = Watches::default();
    watches.owes_links("nobody");
    watches.begin(key("main", "a", "1"), watch(false)).unwrap();
    watches.begin(key("main", "b", "1"), watch(false)).unwrap();
    watches.end(|one| one.plugin == "b");
    assert_eq!(watches.links_owed(), ["a"]);
    assert_eq!(watches.links_owed(), ["a"]);
    assert!(watches.links_owed().is_empty());
    watches.owes_links("a");
    assert_eq!(watches.links_owed(), ["a"]);
}
