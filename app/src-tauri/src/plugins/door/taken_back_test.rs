use std::collections::BTreeMap;

use tisty_core::model::{Folder, FolderId};
use tisty_plugin::manifest::Root;
use tisty_plugin::trust::Provenance;

use super::*;

struct Tree {
    state: State,
    life: String,
    work: String,
    other: String,
    agents: String,
    skills: String,
}

fn tree() -> Tree {
    let mut state = State::default();
    let mut folder = |name: &str, parent: Option<&str>, icon: Option<&str>| {
        let id = FolderId::generate();
        let parent = parent.map(|one| one.parse().unwrap());
        let icon = icon.map(str::to_owned);
        let new = Folder::new(id, name, "a0");
        state.folders.insert(
            id,
            Folder {
                parent,
                icon,
                ..new
            },
        );
        id.to_string()
    };
    let life = folder("Life", None, None);
    let work = folder("Work", Some(&life), None);
    let other = folder("Other", None, None);
    let agents = folder(agents::FOLDER, None, Some(agents::ICON));
    let skills = folder("Skills", Some(&agents), None);
    Tree {
        state,
        life,
        work,
        other,
        agents,
        skills,
    }
}

fn whole(id: &str) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }
}

fn within(id: &str, folder: &str) -> Grant {
    Grant {
        within: Some(folder.to_owned()),
        ..whole(id)
    }
}

fn in_agents(id: &str) -> Grant {
    Grant {
        reach: Reach::Root(Root::Agents),
        ..whole(id)
    }
}

fn holding(granted: &[Grant]) -> Installed {
    Installed {
        id: "one".to_owned(),
        name: "One".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: granted.to_vec(),
        granted: granted.to_vec(),
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

/// What stays given once its reading is taken back.
fn without_reading(state: &State, read: Grant, given: &[Grant]) -> Vec<Grant> {
    let before = holding(&[&[read], given].concat());
    let mut after = before.clone();
    after.granted.remove(0);
    widening_nothing(state, &before, after, &[]).granted
}

#[test]
fn each_one_judged_with_reading_keeps_the_folder_reading_held_it_to() {
    let tree = tree();
    for id in BOUND {
        let stays = |given: Grant| {
            without_reading(&tree.state, within(DOCS, &tree.work), &[given])
                .pop()
                .map(|one| one.within)
        };
        let held = Some(Some(tree.work.clone()));
        assert_eq!(stays(whole(id)), held, "{id}");
        assert_eq!(stays(within(id, &tree.life)), held, "{id}");
        assert_eq!(stays(within(id, &tree.work)), held, "{id}");
        assert_eq!(stays(within(id, &tree.other)), None, "{id}");
    }
    let narrower = within("mirror.out", &tree.work);
    let kept = without_reading(
        &tree.state,
        within(DOCS, &tree.life),
        std::slice::from_ref(&narrower),
    );
    assert_eq!(kept, [narrower]);
}

#[test]
fn what_is_not_judged_with_reading_or_was_never_held_stays_as_it_was() {
    let tree = tree();
    let apart = [whole("docs.write"), whole("activity.read")];
    let kept = without_reading(&tree.state, within(DOCS, &tree.work), &apart);
    assert_eq!(kept, apart);
    let open = [whole("mirror.out")];
    assert_eq!(without_reading(&tree.state, whole(DOCS), &open), open);

    let before = holding(&[within(DOCS, &tree.work), whole(DOCS), open[0].clone()]);
    let mut after = before.clone();
    after.granted.remove(0);
    let left = widening_nothing(&tree.state, &before, after.clone(), &[]);
    assert_eq!(left, after, "it still reads");
}

#[test]
fn one_over_agents_stays_only_when_all_of_it_was_read() {
    let tree = tree();
    let given = [in_agents("reviews.propose")];
    let left = |read: Grant| without_reading(&tree.state, read, &given);
    assert_eq!(left(within(DOCS, &tree.agents)), given);
    assert_eq!(left(in_agents(DOCS)), given);
    assert_eq!(left(within(DOCS, &tree.skills)), []);
    assert_eq!(left(within(DOCS, &tree.work)), []);
}

#[test]
fn what_comes_with_the_new_version_is_left_alone_only_when_the_person_chose_it() {
    let tree = tree();
    let before = holding(&[within(DOCS, &tree.skills), in_agents("agents.write")]);
    let mut after = before.clone();
    let given = in_agents("mirror.out");
    after.granted = vec![before.granted[1].clone(), given.clone()];
    let left =
        |chosen: &[Grant]| widening_nothing(&tree.state, &before, after.clone(), chosen).granted;
    assert_eq!(left(&[]), before.granted[1..]);
    assert_eq!(left(&[given]), after.granted);
}

#[test]
fn reading_only_agents_holds_the_rest_to_that_folder() {
    let tree = tree();
    let kept = without_reading(&tree.state, in_agents(DOCS), &[whole("mirror.out")]);
    assert_eq!(kept, [within("mirror.out", &tree.agents)]);
}

#[test]
fn a_version_tisty_brings_without_the_reading_is_written_down_held() {
    let tree = tree();
    let cache = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(cache.path().join(tisty_plugin::record::RECORDS)).unwrap();
    let before = holding(&[within(DOCS, &tree.work), whole("mirror.out")]);
    let mut now = before.clone();
    now.declared.remove(0);
    now.granted.remove(0);
    crate::plugins::kept::record::recorded(cache.path(), now).unwrap();
    settled(&tree.state, &[before], cache.path(), |held| {
        crate::plugins::kept::record::recorded(cache.path(), held).unwrap();
    });
    let kept = tisty_plugin::approved::record(cache.path(), "one").unwrap();
    assert_eq!(kept.granted, [within("mirror.out", &tree.work)]);
}
