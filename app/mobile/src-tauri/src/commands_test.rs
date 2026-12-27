// The pull requests build the phone in debug alone, so what a release registers is read here from the list itself.

const DEBUG_ALONE: &str = "#[cfg(debug_assertions)]";

fn registered_in_a_release() -> Vec<&'static str> {
    let (_, list) = include_str!("lib.rs")
        .split_once("generate_handler![")
        .expect("the phone registers its commands");
    let (list, _) = list.split_once("])").expect("the list of commands ends");
    let lines: Vec<&str> = list.lines().map(str::trim).collect();
    lines
        .iter()
        .enumerate()
        .filter(|(at, line)| line.ends_with(',') && (*at == 0 || lines[at - 1] != DEBUG_ALONE))
        .map(|(_, line)| line.trim_end_matches(','))
        .collect()
}

#[test]
fn a_release_registers_no_command_that_joins_without_a_key_or_trusts_any() {
    let registered = registered_in_a_release();

    assert!(registered.contains(&"phone_join"), "{registered:?}");
    for debug in ["phone_connect", "phone_trust", "phone_probe_link"] {
        assert!(!registered.contains(&debug), "a release registers {debug}");
    }
}
