use std::process::Stdio;

use windows::Win32::Foundation::WAIT_OBJECT_0;

use super::*;

#[allow(unsafe_code)]
fn is_gone(one: &OwnedHandle) -> bool {
    // SAFETY: the handle is ours, and nobody waits.
    unsafe { WaitForSingleObject(HANDLE(one.as_raw_handle()), 0) == WAIT_OBJECT_0 }
}

#[test]
fn letting_go_comes_back_once_every_one_of_many_is_gone() {
    let mut command = Command::new("cmd");
    command
        .args([
            "/d",
            "/c",
            "for /L %i in (1,1,80) do @start /b ping -n 60 127.0.0.1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
    let held = Emptied(Job::holding(&child).unwrap());
    let began = Instant::now();
    while held.numbers().len() < 80 {
        assert!(began.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    }
    let all = held.all();
    assert!(all.iter().filter(|one| !is_gone(one)).count() >= 80);

    drop(held);

    assert_eq!(all.iter().filter(|one| !is_gone(one)).count(), 0);
    child.wait().unwrap();
}
