use super::*;

#[test]
fn each_is_named_apart_from_one_of_the_same_name_in_a_distro() {
    for said in ["check.sh", "0a1b-2c/check.sh"] {
        assert_eq!(Which::read(said).said(), said);
    }
    assert_eq!(Which::read("check.sh").distro, None);
    assert_eq!(Which::read("0a1b/check.sh").distro.as_deref(), Some("0a1b"));
}
