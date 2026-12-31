use super::*;
use crate::plugins::asking::placed::testing::CALLED;

#[test]
fn a_whole_drive_is_not_called_by_its_share() {
    let temp = std::env::temp_dir();
    let root = temp.ancestors().last().unwrap();
    assert_eq!(title_of(root, Path::new("/home/me"), CALLED), "Drive");
}
