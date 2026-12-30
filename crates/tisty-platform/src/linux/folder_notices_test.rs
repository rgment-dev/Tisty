use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

use super::near;
use crate::watching::{Heard, watch};

const MOUNTS: &str = r"22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw
40 22 0:35 / /mnt/c rw,noatime - 9p drvfs rw,dirsync
41 22 0:36 / /home/ana/nas rw - nfs4 10.0.0.2:/all rw
42 22 0:37 / /home/ana/My\040Drive rw - fuse.rclone drive: rw
43 41 8:2 / /home/ana/nas/disk rw - ext4 /dev/sdb1 rw
44 22 0:38 / /data rw - nfs 10.0.0.2:/data rw
45 44 8:3 / /data rw - xfs /dev/sdc1 rw";

#[test]
fn a_disk_of_this_computer_gives_notice_and_what_another_writes_to_does_not() {
    for (at, gives) in [
        ("/home/ana/notes", true),
        ("/mnt/c/Users/ana", false),
        ("/mnt/camera", true),
        ("/home/ana/nas/photos", false),
        ("/home/ana/My Drive/scans", false),
        ("/home/ana/nas/disk/photos", true),
    ] {
        assert_eq!(near(MOUNTS, Path::new(at)), gives, "{at}");
    }
}

#[test]
fn of_two_mounts_on_one_folder_the_last_is_the_one_seen() {
    assert!(near(MOUNTS, Path::new("/data/notes")));
}

#[test]
fn a_place_no_mount_holds_is_looked_at() {
    assert!(!near("", Path::new("/home/ana")));
}

#[test]
fn a_link_is_not_followed_out_of_the_folder() {
    let (room, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::os::unix::fs::symlink(outside.path(), room.path().join("out")).unwrap();
    let (hears, heard) = channel();
    let _watch = watch(
        room.path(),
        || true,
        |_| true,
        move |one| {
            let _ = hears.send(one);
        },
    )
    .unwrap();
    let long = Duration::from_secs(20);
    assert_eq!(heard.recv_timeout(long), Ok(Heard::Standing));
    std::fs::write(outside.path().join("one.md"), "one").unwrap();
    assert!(heard.recv_timeout(Duration::from_secs(4)).is_err());
    std::fs::write(room.path().join("two.md"), "two").unwrap();
    assert_eq!(heard.recv_timeout(long), Ok(Heard::Changed));
}
