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
    let held = Emptied::holding(&child).unwrap();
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

const TOLD: &str = "platform::system::lead::tests::telling_what_it_was_told";
const TOLD_AT: &str = "TISTY_LEAD_TOLD";

#[test]
#[ignore = "what a script of the tests runs, in a process of its own"]
fn telling_what_it_was_told() {
    let Some(at) = std::env::var_os(TOLD_AT) else {
        return;
    };
    let told: Vec<String> = std::env::args().skip(6).collect();
    std::fs::write(at, serde_json::to_vec(&told).unwrap()).unwrap();
}

/// What npm leaves of a program is a script, and the shell that runs it reads its parameters again.
#[test]
fn a_script_is_told_each_parameter_as_it_is_or_is_not_started() {
    let room = tempfile::tempdir().unwrap();
    let this = std::env::current_exe().unwrap();
    let hostile = [
        "--acp",
        "two words",
        "a&echo x>pwned",
        "a | echo x>pwned",
        "\"&echo x>pwned&\"",
        "\" & echo x>pwned & \"",
        "a\"b&echo x>pwned",
        "^&echo x>pwned",
        "%TISTY_LEAD_TOLD%",
        "%PATH:~0,1%",
        "!PATH!",
        "a^b",
        "(a)",
        "ends in \\",
        "\\\"&echo x>pwned",
        "",
    ];
    for ending in ["cmd", "bat"] {
        let script = room.path().join(format!("with a space.{ending}"));
        let line = format!(
            "@\"{}\" --exact {TOLD} --ignored --nocapture -- %*\r\n",
            this.display()
        );
        std::fs::write(&script, line).unwrap();
        for one in hostile {
            let told_at = room.path().join("told.json");
            let _ = std::fs::remove_file(&told_at);
            let mut command = Command::new(&script);
            command.args([one, "last"]).env(TOLD_AT, &told_at);
            command.current_dir(room.path()).stdin(Stdio::null());
            command.stdout(Stdio::null()).stderr(Stdio::null());

            if let Ok(mut held) = Current.led(command) {
                held.child.wait().unwrap();
                let told = std::fs::read(&told_at).unwrap_or_default();
                let told: Vec<String> = serde_json::from_slice(&told).unwrap_or_default();
                assert_eq!(told, [one, "last"], "{ending} {one}");
            }
            assert!(!room.path().join("pwned").exists(), "{ending} {one}");
        }
    }
}
