use super::*;

fn notices(muted: &[&str]) -> Option<SectionState> {
    let muted: Vec<String> = muted.iter().map(|one| (*one).to_owned()).collect();
    stands(SettingsSection::Notices, &muted)
}

#[test]
fn notices_are_on_while_they_show_on_the_screen() {
    assert_eq!(notices(&[]), Some(SectionState::On));
    assert_eq!(notices(&["sound"]), Some(SectionState::On));
    assert_eq!(notices(&["sound", "screen"]), Some(SectionState::Off));
}

#[test]
fn a_page_with_nothing_to_turn_on_has_no_state() {
    for one in [
        SettingsSection::Window,
        SettingsSection::Writing,
        SettingsSection::Storage,
    ] {
        assert_eq!(stands(one, &[]), None, "{one:?}");
    }
}
