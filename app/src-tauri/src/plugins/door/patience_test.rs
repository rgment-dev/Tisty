use super::*;

#[test]
fn only_what_changes_something_of_the_person_or_of_the_plugin_waits() {
    for method in [
        Method::DocsUpdate,
        Method::DocsAppend,
        Method::DocsAddEntry,
        Method::DocsCreate,
        Method::DocsUnflag,
        Method::DocsMoveEntry,
        Method::TasksCreate,
        Method::TasksAddNote,
        Method::StoreSet,
        Method::StoreDelete,
    ] {
        assert!(waits(method), "{method:?}");
    }
    for method in [
        Method::DocsGet,
        Method::DocsSearch,
        Method::TasksList,
        Method::StoreGet,
        Method::StoreList,
        Method::UiSetItems,
        Method::TreeShow,
    ] {
        assert!(!waits(method), "{method:?}");
    }
}

#[test]
fn what_only_reads_waits_longer_than_the_window() {
    for method in READS {
        assert!(!waits(*method), "{method:?}");
        assert!(patience(*method).is_some(), "{method:?}");
    }
    for door in tisty_plugin::family::doors() {
        let wait = patience(Method::Next(door)).unwrap();
        assert_eq!(wait.lined, door.does != Does::Reads, "{}", door.name);
    }
    let longest = Duration::from_millis(30_000);
    assert!(READING > longest);
    assert!(patience(Method::NetworkFetch).is_none());
}
