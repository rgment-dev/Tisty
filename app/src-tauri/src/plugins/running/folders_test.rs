use tisty_core::model::FolderId;
use tisty_plugin::record::RECORDS;

use super::*;
use crate::plugins::kept::folders::testing::{self, INSTALLED, grant, record};

const TREE: Brings = Brings {
    card: false,
    tree: true,
};

struct Room {
    kept: testing::Room,
    folders: Folders,
    approved: Approved,
}

fn room() -> Room {
    let room = Room {
        kept: testing::room(),
        folders: Folders::default(),
        approved: Approved::default(),
    };
    room.on(&INSTALLED);
    room
}

impl Room {
    fn on(&self, ids: &[&str]) {
        let open: Vec<Installed> = ids.iter().map(|id| record(id)).collect();
        self.approved.keep(open.iter().cloned());
        self.folders.keep_those(open.iter().map(|one| (one, TREE)));
    }

    fn folder(&mut self, name: &str, parent: Option<FolderId>) -> FolderId {
        self.kept.folder(name, parent)
    }

    fn sight(&self) -> Sight<'_> {
        Sight::of(
            &self.kept.state,
            &self.kept.paths.private(),
            self.folders.offered(&self.approved),
            tisty_plugin::approved::installed(&self.kept.paths.plugins()),
            &|record| format!("{} here", record.name),
        )
    }

    fn choose(&self, folder: FolderId, plugin: Option<&str>) -> Answer<()> {
        let offered = self.folders.offered(&self.approved);
        self.kept.choose_among(&offered, folder, plugin)
    }

    fn follow(&self, folder: FolderId) {
        self.kept.follow(folder);
    }

    fn shows(&self, folder: FolderId) -> Option<String> {
        self.sight().way(folder).by.map(|by| by.plugin.id)
    }

    fn own(&self) -> Vec<String> {
        self.sight()
            .ways()
            .chosen
            .into_iter()
            .map(|way| way.name)
            .collect()
    }

    fn free(&self) -> Vec<String> {
        self.sight()
            .ways()
            .free
            .into_iter()
            .map(|one| one.name)
            .collect()
    }
}

#[test]
fn two_plugins_show_two_folders_and_leaving_one_to_tisty_leaves_the_other() {
    let mut room = room();
    let kitchen = room.folder("Kitchen", None);
    let work = room.folder("Work", None);

    room.choose(kitchen, Some("recipes")).unwrap();
    room.choose(work, Some("clients")).unwrap();
    assert_eq!(room.shows(kitchen).as_deref(), Some("recipes"));
    assert_eq!(room.shows(work).as_deref(), Some("clients"));

    room.choose(kitchen, None).unwrap();
    assert_eq!(room.shows(kitchen), None);
    assert_eq!(room.shows(work).as_deref(), Some("clients"));
    assert_eq!(room.own(), ["Work"]);
    assert_eq!(room.free(), ["Kitchen"]);
}

#[test]
fn a_folder_goes_as_the_nearest_one_above_that_says_until_it_says_its_own() {
    let mut room = room();
    let work = room.folder("Work", None);
    let clients = room.folder("Clients", Some(work));
    let old = room.folder("Old", Some(clients));

    room.choose(work, Some("clients")).unwrap();
    assert_eq!(room.shows(old).as_deref(), Some("clients"));
    let way = room.sight().way(old);
    assert!(!way.own);
    assert_eq!(way.above.unwrap().name, "Work");

    room.choose(clients, Some("recipes")).unwrap();
    assert_eq!(room.shows(old).as_deref(), Some("recipes"));

    room.choose(clients, None).unwrap();
    assert_eq!(room.shows(clients), None);
    assert_eq!(room.shows(old), None);
    assert_eq!(room.own(), ["Work", "Work / Clients"]);

    room.follow(clients);
    assert_eq!(room.shows(old).as_deref(), Some("clients"));
    assert_eq!(room.own(), ["Work"]);
}

#[test]
fn a_plugin_turned_off_shows_nothing_and_finds_its_folder_again() {
    let mut room = room();
    let work = room.folder("Work", None);
    let clients = room.folder("Clients", Some(work));
    room.choose(work, Some("clients")).unwrap();
    room.choose(clients, Some("recipes")).unwrap();

    room.on(&["clients"]);
    let by = room.sight().way(clients).by.unwrap();
    assert!(by.asleep);
    assert_eq!(by.plugin.name, "Name of recipes here");

    room.on(&["recipes", "clients"]);
    assert!(!room.sight().way(clients).by.unwrap().asleep);
}

#[test]
fn what_no_longer_stands_is_not_shown_and_lets_the_one_above_say() {
    let mut room = room();
    let work = room.folder("Work", None);
    let clients = room.folder("Clients", Some(work));
    room.choose(work, Some("clients")).unwrap();
    room.choose(clients, Some("recipes")).unwrap();

    let gone = room.kept.paths.plugins().join(RECORDS).join("recipes.json");
    std::fs::remove_file(gone).unwrap();
    assert_eq!(room.shows(clients).as_deref(), Some("clients"));

    room.kept.state.folders.remove(&work);
    assert_eq!(room.shows(clients), None);
    assert!(room.own().is_empty());
}

#[test]
fn agents_an_unknown_folder_and_a_plugin_nobody_offers_are_refused() {
    let mut room = room();
    let agents = room.kept.agents();
    let rules = room.folder("Rules", Some(agents));
    let kitchen = room.folder("Kitchen", None);

    assert!(room.choose(agents, Some("recipes")).is_err());
    assert!(room.choose(rules, Some("recipes")).is_err());
    assert!(room.choose(FolderId::generate(), Some("recipes")).is_err());
    assert!(room.choose(kitchen, Some("stranger")).is_err());
    room.on(&["clients"]);
    assert!(room.choose(kitchen, Some("recipes")).is_err());

    assert_eq!(room.free(), ["Kitchen"]);
    assert!(room.kept.nothing_said());
}

#[test]
fn an_archived_folder_is_not_offered_and_keeps_what_was_said() {
    let mut room = room();
    let work = room.folder("Work", None);
    room.folder("Clients", Some(work));
    room.choose(work, Some("clients")).unwrap();

    room.kept.state.folders.get_mut(&work).unwrap().archived = true;

    assert!(room.free().is_empty());
    assert_eq!(room.own(), ["Work"]);
}

#[test]
fn folders_that_hold_each_other_end_the_walk() {
    let mut room = room();
    let one = room.folder("One", None);
    let other = room.folder("Other", Some(one));
    room.kept.state.folders.get_mut(&one).unwrap().parent = Some(other);

    assert_eq!(room.shows(one), None);
    room.choose(one, Some("recipes")).unwrap();
    assert_eq!(room.shows(other).as_deref(), Some("recipes"));
}

#[test]
fn every_plugin_is_called_as_in_the_language_of_the_window() {
    let mut room = room();
    let work = room.folder("Work", None);
    let clients = room.folder("Clients", Some(work));
    room.choose(work, Some("clients")).unwrap();

    let ways = room.sight().ways();
    let names: Vec<&str> = ways.offered.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Name of recipes here", "Name of clients here"]);
    assert_eq!(
        ways.chosen[0].by.as_ref().unwrap().plugin.name,
        "Name of clients here"
    );
    let above = room.sight().way(clients).above.unwrap();
    assert_eq!(above.by.plugin.name, "Name of clients here");
}

#[test]
fn each_part_a_plugin_brings_goes_by_its_own_permission() {
    let with = |ids: &[&str]| Installed {
        granted: ids.iter().map(|id| grant(id)).collect(),
        ..record("recipes")
    };
    let card = Brings {
        card: true,
        tree: false,
    };
    let both = Brings { card: true, ..TREE };
    assert!(TREE.lets(&with(&[trees::PERMISSION])));
    assert!(!TREE.lets(&with(&[cards::PERMISSION])));
    assert!(card.lets(&with(&[cards::PERMISSION])));
    assert!(!card.lets(&with(&[trees::PERMISSION])));
    assert!(both.lets(&with(&[cards::PERMISSION])));
    assert!(!both.lets(&with(&[])));
    assert!(!Brings::of(&Contributes::default()).tree);
}
