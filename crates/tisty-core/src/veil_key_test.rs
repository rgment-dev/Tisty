use super::*;

#[test]
fn the_same_key_is_read_back_and_another_computer_has_its_own() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let print = |at: &Path| VeilKey::here(at).unwrap().print("a", b"one");
    assert_eq!(print(here.path()), print(here.path()));
    assert_ne!(print(here.path()), print(there.path()));
    let key = VeilKey::here(here.path()).unwrap();
    assert_ne!(key.print("a", b"one"), key.print("a", b"two"));
    assert_ne!(key.print("a", b"one"), key.print("b", b"one"));
}

#[test]
fn a_key_cut_short_is_made_again() {
    let here = tempfile::tempdir().unwrap();
    std::fs::write(kept(here.path()), b"short").unwrap();
    VeilKey::here(here.path()).unwrap();
    assert_eq!(std::fs::read(kept(here.path())).unwrap().len(), LONG);
}
