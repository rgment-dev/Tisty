use tisty_core::model::List;
use tisty_plugin::trust::Provenance;

use super::*;
use crate::plugins::running::installing::tests::{
    ID, grant, granted_ids, linked_cache, record, world,
};

#[test]
fn a_picked_list_that_exists_is_kept_in_the_grant() {
    let (state, list, _) = world();
    let mut one = grant("tasks.write", Reach::Everything);

    narrow(&mut one, Some(&list), &state).unwrap();

    assert_eq!(one.within, Some(list));
}

#[test]
fn a_picked_folder_that_exists_is_kept_in_the_grant() {
    let (state, _, folder) = world();
    let mut one = grant("docs.read", Reach::Everything);

    narrow(&mut one, Some(&folder), &state).unwrap();

    assert_eq!(one.within, Some(folder));
}

#[test]
fn a_picked_id_that_is_gone_or_not_an_id_gives_scope_gone() {
    let (state, list, folder) = world();
    let unknown = ulid::Ulid::generate().to_string();
    let cases = [
        ("tasks.write", unknown.clone()),
        ("docs.write", unknown),
        ("tasks.write", "not-an-id".to_owned()),
        ("docs.write", list),
        ("tasks.write", folder),
    ];
    for (id, picked) in cases {
        let mut one = grant(id, Reach::Everything);

        let refusal = narrow(&mut one, Some(&picked), &state).unwrap_err();

        assert_eq!(refusal.code, "scopeGone", "{id} {picked}");
        assert!(one.within.is_none());
    }
}

#[test]
fn no_pick_is_fine_when_the_grant_reaches_everything() {
    let (state, _, _) = world();
    let mut one = grant("tasks.read", Reach::Everything);

    narrow(&mut one, None, &state).unwrap();

    assert!(one.within.is_none());
}

#[test]
fn no_pick_for_a_grant_reaching_one_list_gives_scope_missing() {
    let (state, _, _) = world();
    let mut one = grant("tasks.read", Reach::List("Work".to_owned()));

    assert_eq!(
        narrow(&mut one, None, &state).unwrap_err().code,
        "scopeMissing"
    );
}

#[test]
fn a_grant_with_no_narrowing_is_left_alone_even_with_a_pick() {
    let (state, list, _) = world();
    let mut one = grant("links.read", Reach::Everything);

    narrow(&mut one, Some(&list), &state).unwrap();
    narrow(&mut one, Some(&"garbage".to_owned()), &state).unwrap();

    assert!(one.within.is_none());
}

#[test]
fn a_private_type_offers_no_place_and_keeps_none() {
    let (state, _, folder) = world();
    let mut diary = grant("docs.private", Reach::Type("diary".to_owned()));

    assert_eq!(chosen_as("docs.private", &diary.reach), None);
    assert_eq!(chosen_as("docs.read", &Reach::Everything), Some("folder"));
    narrow(&mut diary, Some(&folder), &state).unwrap();
    assert!(diary.within.is_none());
}

fn approved_in(file: &Path) -> Vec<String> {
    let record: Installed = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    record.linked
}

fn named(patterns: &[&str]) -> Vec<String> {
    patterns.iter().map(|one| (*one).to_owned()).collect()
}

#[test]
fn approving_a_linked_pattern_the_manifest_names_writes_it_to_the_record() {
    let (cache, file) = linked_cache();
    let returned =
        approved_linked(cache.path(), ID, &named(&["{home}/.claude/CLAUDE.md"])).unwrap();
    assert_eq!(returned.linked, named(&["{home}/.claude/CLAUDE.md"]));
    assert_eq!(approved_in(&file), returned.linked);
}

#[test]
fn approving_a_linked_pattern_the_manifest_does_not_name_is_not_offered_and_changes_nothing() {
    let (cache, file) = linked_cache();
    let before = std::fs::read(&file).unwrap();
    let refusal = approved_linked(
        cache.path(),
        ID,
        &named(&["{home}/.claude/CLAUDE.md", "{home}/.ssh/**"]),
    )
    .unwrap_err();
    assert_eq!(refusal.code, "notOffered");
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[test]
fn approving_linked_patterns_of_a_tampered_package_is_gone() {
    let (cache, file) = linked_cache();
    let before = std::fs::read(&file).unwrap();
    let package = cache.path().join(tisty_plugin::record::PACKAGES).join(ID);
    std::fs::write(package.join("app.js"), b"changed").unwrap();
    let refusal =
        approved_linked(cache.path(), ID, &named(&["{home}/.claude/CLAUDE.md"])).unwrap_err();
    assert_eq!(refusal.code, "gone");
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[test]
fn approving_linked_patterns_of_a_missing_package_is_gone() {
    let (cache, _) = linked_cache();
    std::fs::remove_dir_all(cache.path().join(tisty_plugin::record::PACKAGES).join(ID)).unwrap();
    let refusal =
        approved_linked(cache.path(), ID, &named(&["{home}/.claude/CLAUDE.md"])).unwrap_err();
    assert_eq!(refusal.code, "gone");
}

#[test]
fn approving_linked_patterns_of_an_unknown_plugin_is_gone() {
    let (cache, _) = linked_cache();
    let refusal = approved_linked(
        cache.path(),
        "other-one",
        &named(&["{home}/.claude/CLAUDE.md"]),
    )
    .unwrap_err();
    assert_eq!(refusal.code, "gone");
}

#[test]
fn a_pattern_the_person_takes_back_leaves_the_record_at_once() {
    let (cache, file) = linked_cache();
    let both = named(&["{home}/.claude/CLAUDE.md", "{home}/.claude/skills/**"]);
    approved_linked(cache.path(), ID, &both).unwrap();

    let returned = withdrawn_linked(cache.path(), ID, "{home}/.claude/CLAUDE.md").unwrap();
    assert_eq!(returned.linked, named(&["{home}/.claude/skills/**"]));
    assert_eq!(approved_in(&file), returned.linked);

    let refusal = withdrawn_linked(cache.path(), ID, "{home}/.claude/CLAUDE.md").unwrap_err();
    assert_eq!(refusal.code, "notOffered");
}

fn asking_twice(list: &str) -> (Installed, String, String) {
    let (all, work) = (Reach::Everything, Reach::List("Work".to_owned()));
    let mut kept = record(ID, "1.0.0", Provenance::Loose);
    kept.declared = vec![
        grant("tasks.read", all.clone()),
        grant("tasks.read", work.clone()),
        grant("docs.read", all.clone()),
        grant("links.read", all.clone()),
    ];
    let mut narrowed = grant("tasks.read", work.clone());
    narrowed.within = Some(list.to_owned());
    kept.granted = vec![narrowed, grant("links.read", all.clone())];
    (
        kept,
        key_of("tasks.read", &all),
        key_of("tasks.read", &work),
    )
}

#[test]
fn turning_a_permission_on_gives_that_reach_alone_and_leaves_the_rest_as_it_was() {
    let (state, list, _) = world();
    let (before, all, _) = asking_twice(&list);

    let after = switched(before.clone(), &all, true, false, None, &state).unwrap();

    let mut expected = before;
    expected
        .granted
        .push(grant("tasks.read", Reach::Everything));
    assert_eq!(after, expected);
}

#[test]
fn turning_a_permission_off_takes_that_reach_alone_and_leaves_the_rest_as_it_was() {
    let (state, list, _) = world();
    let (mut before, all, work) = asking_twice(&list);
    before.granted.push(grant("tasks.read", Reach::Everything));

    let without_all = switched(before.clone(), &all, false, false, None, &state).unwrap();
    let without_work = switched(before.clone(), &work, false, false, None, &state).unwrap();

    let mut expected = before.clone();
    expected.granted.remove(2);
    assert_eq!(without_all, expected);
    let mut expected = before;
    expected.granted.remove(0);
    assert_eq!(without_work, expected);
}

#[test]
fn a_permission_turned_on_keeps_only_a_place_that_is_there() {
    let (mut state, list, folder) = world();
    let shelved = ulid::Ulid::generate();
    let mut old = List::new(shelved, "Old", "a1");
    old.archived = true;
    state.lists.insert(shelved, old);
    let (before, all, _) = asking_twice(&list);
    let on = |within: &str| {
        let within = within.to_owned();
        switched(before.clone(), &all, true, false, Some(&within), &state)
    };

    let after = on(&list).unwrap();
    assert_eq!(after.granted.last().unwrap().within, Some(list));

    let gone = ulid::Ulid::generate().to_string();
    for within in [gone, folder, shelved.to_string(), "not-an-id".to_owned()] {
        assert_eq!(on(&within).unwrap_err().code, "scopeGone", "{within}");
    }
}

#[test]
fn a_permission_for_one_place_is_not_turned_on_until_the_place_is_told() {
    let (state, list, _) = world();
    let (mut before, _, work) = asking_twice(&list);
    before.granted.clear();

    let refusal = switched(before.clone(), &work, true, false, None, &state).unwrap_err();
    assert_eq!(refusal.code, "scopeMissing");

    let after = switched(before, &work, true, false, Some(&list), &state).unwrap();
    assert_eq!(after.granted.len(), 1);
    assert_eq!(after.granted[0].within, Some(list));
}

#[test]
fn only_what_is_asked_and_off_turns_on_and_only_what_is_on_turns_off() {
    let (state, list, _) = world();
    let (before, all, work) = asking_twice(&list);
    let undeclared = key_of("tasks.write", &Reach::Everything);
    let elsewhere = key_of("docs.read", &Reach::Folder("Notes".to_owned()));

    for (key, on) in [
        (&work, true),
        (&undeclared, true),
        (&elsewhere, true),
        (&"tasks.read".to_owned(), true),
        (&all, false),
        (&undeclared, false),
        (&"tasks.read".to_owned(), false),
    ] {
        let refusal = switched(before.clone(), key, on, true, Some(&list), &state).unwrap_err();
        assert_eq!(refusal.code, "notOffered", "{key} {on}");
    }
}

#[test]
fn a_critical_permission_turns_on_only_once_its_warning_was_read() {
    let (state, _, _) = world();
    let key = key_of("linked.read", &Reach::Everything);
    let switch = |provenance, read| {
        let mut kept = record(ID, "1.0.0", provenance);
        kept.declared = vec![grant("linked.read", Reach::Everything)];
        switched(kept, &key, true, read, None, &state)
    };

    for provenance in [Provenance::Loose, Provenance::Listed, Provenance::Reviewed] {
        let unread = switch(provenance, false).unwrap_err();
        assert_eq!(unread.code, "warningUnread");
        let after = switch(provenance, true).unwrap();
        assert_eq!(granted_ids(&after), ["linked.read"]);
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_plugin_is_let_to_send_on_the_yes_of_the_person_only_when_it_asks_for_it() {
    let (state, _, _) = world();
    let key = key_of("sends.confirmed", &Reach::Everything);
    let mut before = record(ID, "1.1.0", Provenance::Reviewed);
    let refused = |kept: &Installed, on, read| {
        switched(kept.clone(), &key, on, read, None, &state)
            .unwrap_err()
            .code
    };
    assert_eq!(refused(&before, true, true), "notOffered");

    before.declared = vec![grant("sends.confirmed", Reach::Everything)];
    assert_eq!(refused(&before, true, false), "warningUnread");
    assert_eq!(refused(&before, false, true), "notOffered");

    let on = switched(before.clone(), &key, true, true, None, &state).unwrap();
    assert_eq!(granted_ids(&on), ["sends.confirmed"]);

    let off = switched(on, &key, false, false, None, &state).unwrap();
    assert_eq!(off, before);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn taking_reading_back_lets_no_other_permission_reach_further() {
    use crate::plugins::door::mirrors::StandsNow;
    use crate::plugins::kept::mirrors::Mirrored;
    let (mut state, _, folder) = world();
    let id = ulid::Ulid::generate();
    let d = tisty_core::event::DocAdd {
        file: "far".to_owned(),
        ..Default::default()
    };
    state.apply(&tisty_core::Event::new(
        tisty_core::event::DeviceId("one".to_owned()),
        jiff::Timestamp::now(),
        tisty_core::Op::DocAdd { id, d },
    ));
    let mut before = record(ID, "1.1.0", Provenance::Reviewed);
    let reading = Grant {
        within: Some(folder.clone()),
        ..grant("docs.read", Reach::Everything)
    };
    before.granted = vec![reading, grant("mirror.out", Reach::Everything)];
    before.declared.clone_from(&before.granted);
    let reaches =
        |record: &Installed| StandsNow::of(record).reaches(&state, &state.docs[&id], "mirror.out");
    assert!(!reaches(&before));

    let key = key_of("docs.read", &Reach::Everything);
    let after = switched(before, &key, false, false, None, &state).unwrap();
    assert!(!reaches(&after));
    assert_eq!(after.granted[0].within, Some(folder));
}
