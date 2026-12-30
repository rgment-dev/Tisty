use super::*;
use crate::wiring::places::Os;

fn here(home: &std::path::Path) -> Place {
    Place {
        distro: None,
        os: Os::Linux,
        home: home.to_path_buf(),
        config: home.join(".config"),
        dsh: home.join(".dsh"),
        appdata: None,
        local: None,
        bins: Vec::new(),
        command: "/opt/tisty".to_string(),
        open: true,
        packaged: false,
        mount: String::new(),
        copilot: None,
    }
}

#[test]
fn a_call_is_known_however_it_is_written_and_what_does_not_read_is_no_answer() {
    let says = |text: &str| commands_of(text, "guard.sh").map(|all| !all.is_empty());
    for text in [
        r#"{"command":"/opt/tisty run-hook --name guard.sh --agent codex"}"#,
        r#"{"command":"tisty  run-hook --name \"guard.sh\" --agent codex"}"#,
        r#"{"command":"cmd /c \"C:\\tisty.exe run-hook --name guard.sh\""}"#,
        r#"{"a":{"b":[{"command":"tisty","args":["run-hook","--name","guard.sh"]}]}}"#,
        r#"{"command":["tisty","run-hook","--name=guard.sh"]}"#,
        "// mine\n{\"x\":\"cd a && tisty run-hook --name guard.sh | tee log\",}",
    ] {
        assert_eq!(says(text), Some(true), "{text}");
    }
    for text in [
        "",
        "{}",
        r#"{"command":"bash ~/hooks/guard.sh"}"#,
        r#"{"command":"tisty run-hook --name other-guard.sh --agent codex"}"#,
        r#"{"command":"tisty run-hook --name other.sh","script":"/x/guard.sh"}"#,
        r#"{"command":"tisty run-script --name kanban:guard.sh"}"#,
    ] {
        assert_eq!(says(text), Some(false), "{text}");
    }
    assert_eq!(says(r#"{"x": 1 "hooks": {}}"#), None);
    let said = commands_of(
        r#"{"a":[{"type":"command","command":"tisty","args":["run-hook","--name","guard.sh"]},{"command":"x; tisty run-hook --name 'guard.sh'"}]}"#,
        "guard.sh",
    );
    let both = [
        "tisty run-hook --name guard.sh",
        "x; tisty run-hook --name 'guard.sh'",
    ];
    assert_eq!(said.unwrap(), both);
}

#[test]
fn files_go_back_to_what_they_said_one_that_was_not_there_or_is_gone_too() {
    let home = tempfile::tempdir().unwrap();
    let place = here(home.path());
    let at = |leaf: &str| home.path().join(leaf);
    let [changed, gone, new] = ["changed.json", "gone.json", "new.json"].map(at);
    for one in [&changed, &gone] {
        std::fs::write(one, "{ \"mine\": 1 }\n").unwrap();
    }
    let before = Before::of([changed.clone(), gone.clone(), new.clone()]).unwrap();
    std::fs::write(&changed, "{}").unwrap();
    std::fs::remove_file(&gone).unwrap();
    std::fs::write(&new, "{}").unwrap();

    before.again(&place);

    let said = |at: &std::path::Path| std::fs::read_to_string(at).unwrap_or_default();
    assert_eq!(said(&changed), "{ \"mine\": 1 }\n");
    assert_eq!(said(&gone), "{ \"mine\": 1 }\n");
    assert_eq!(said(&new), "");
}
