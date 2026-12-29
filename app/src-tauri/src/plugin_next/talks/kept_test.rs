use super::*;

#[test]
fn it_talked_until_what_it_keeps_is_gone_even_after_tisty_starts_again() {
    let room = tempfile::tempdir().unwrap();
    let plugin = "it-talked";
    assert!(!talked(plugin));

    talks(room.path(), plugin).unwrap();
    assert!(talked(plugin));
    known().remove(plugin);
    std::fs::write(file(room.path(), plugin), "half a").unwrap();
    remembered(room.path());

    assert!(talked(plugin));
    forget(room.path(), plugin).unwrap();
    assert!(!talked(plugin));
    remembered(room.path());
    assert!(!talked(plugin));
}
