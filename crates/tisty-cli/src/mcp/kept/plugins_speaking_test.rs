use super::*;

#[test]
fn the_officials_this_build_knows_are_the_ones_fixed_and_no_other() {
    let window = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src-tauri");
    let fixed = tisty_plugin::published::prints(&window).unwrap();
    let carried: Vec<(String, String)> = PRINTS
        .iter()
        .map(|(id, print)| ((*id).to_owned(), (*print).to_owned()))
        .collect();

    assert_eq!(carried, fixed);
}

#[test]
fn no_release_profile_turns_debug_assertions_on_so_a_release_never_takes_the_officials_of_a_test() {
    let workspace = include_str!("../../../../../Cargo.toml");
    let mut in_release = false;
    for line in workspace.lines().map(str::trim) {
        if line.starts_with('[') {
            in_release = line.starts_with("[profile.release");
        } else if in_release {
            assert!(!line.starts_with("debug-assertions"), "{line}");
        }
    }
}
