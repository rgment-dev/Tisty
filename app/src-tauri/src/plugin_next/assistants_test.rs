use tisty_core::Paths;
use tisty_plugin::bridge::served;
use tisty_plugin::permission::all;

use super::*;

fn holding(granted: &[&str]) -> Installed {
    let held: Vec<serde_json::Value> = granted
        .iter()
        .map(|id| serde_json::json!({ "id": id, "required": false, "reach": "everything" }))
        .collect();
    let record = serde_json::json!({
        "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": held, "granted": held,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

#[test]
fn each_permission_that_tells_it_is_enough_alone_and_the_answer_follows_the_person() {
    for one in KNOWS_OF_ASSISTANTS {
        let record = holding(&[one]);
        for let_in in [true, false] {
            let said = served(one).then_some(let_in);
            assert_eq!(told(&record, || let_in), said, "{one}");
        }
    }
    assert_eq!(told(&holding(&["docs.read"]), || true), Some(true));
}

#[test]
fn it_is_what_settings_shows_even_when_only_the_settings_remember_an_agent() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    assert!(!let_in(&Session::at(paths.clone()).unwrap()));

    tisty_core::agent::register(&paths).unwrap();
    assert!(let_in(&Session::at(paths.clone()).unwrap()));

    tisty_core::backup::set_aside(&paths, false).unwrap();
    let session = Session::at(paths).unwrap();
    assert!(session.config.agent_id.is_some());
    assert!(!let_in(&session));
}

#[test]
fn a_plugin_with_every_other_permission_is_told_nothing_and_nobody_looks() {
    let others: Vec<&str> = all()
        .map(|one| one.id)
        .filter(|id| !KNOWS_OF_ASSISTANTS.contains(id))
        .collect();
    for granted in [&others[..], &[]] {
        let looked = || panic!("nobody was to look");
        assert_eq!(told(&holding(granted), looked), None);
    }
}
