use std::path::Path;

use super::System;
use crate::FolderNotices;

#[test]
fn only_what_is_mounted_from_outside_is_looked_at() {
    assert!(System.gives_notice(Path::new("/Users/ana/Documents")));
    assert!(!System.gives_notice(Path::new("/Volumes/USB/photos")));
    assert!(!System.gives_notice(Path::new("/Network/Servers/all")));
}
