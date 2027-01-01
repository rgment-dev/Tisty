use std::collections::BTreeMap;

use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;

use super::*;

fn granted(id: &str, permissions: &[&str]) -> Installed {
    let grant = |permission: &&str| Grant {
        id: (*permission).to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    };
    Installed {
        id: id.to_owned(),
        name: format!("The {id}"),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::ReviewedToChangeTisty,
        sealed_by: None,
        declared: Vec::new(),
        granted: permissions.iter().map(grant).collect(),
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn nowhere() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn of(private: &Path, record: &Installed, all: &[Installed], so: (bool, bool)) -> Readers {
    Readers::of(
        private,
        &Outlets::now(record),
        all,
        (Toward::Read, so.0, so.1),
    )
}

fn alone(record: &Installed) -> Readers {
    of(nowhere().path(), record, &[], (false, false))
}

#[test]
fn each_permission_that_takes_something_away_gives_its_way() {
    let mut tried = BTreeSet::new();
    for (nth, (permission, way)) in WAYS.iter().enumerate() {
        let record = granted(&format!("way-alone-{nth}"), &[permission]);
        // One that still waits is given to nobody.
        if !holds(&record, permission) {
            continue;
        }
        let readers = alone(&record);
        assert_eq!(readers.own.ways, [*way].into(), "{permission}");
        assert!(readers.may_send(), "{permission}");
        tried.insert(*way);
    }
    for way in [Way::Sites, Way::Shares, Way::Runs, Way::Writes] {
        assert!(tried.contains(&way), "{way:?}");
    }
    let none = alone(&granted("way-none", &["docs.read", "secrets.pass"]));
    assert!(none.own.ways.is_empty() && !none.may_send());
}

#[test]
fn a_plugin_that_talked_once_still_has_that_way() {
    let private = nowhere();
    let record = granted("passing-readers-talked", &[]);
    assert!(
        of(private.path(), &record, &[], (false, false))
            .own
            .ways
            .is_empty()
    );

    crate::plugins::kept::talked::keep(private.path(), &record.id).unwrap();
    let readers = of(private.path(), &record, &[], (false, false));
    assert_eq!(readers.own.ways, [Way::Talks].into());
}

#[test]
fn others_read_only_what_this_one_may_leave_in_tisty() {
    let all = [
        granted("others-asker", &["docs.write", "docs.read"]),
        granted("others-docs", &["docs.read"]),
        granted("others-tasks", &["tasks.read", "network.fetch"]),
        granted("others-neither", &["network.fetch", "docs.write"]),
    ];
    for keeps in KEEPS {
        let asker = granted("others-asker", &[keeps]);
        if !holds(&asker, keeps) {
            continue;
        }
        let readers = of(nowhere().path(), &asker, &all, (false, false));
        let named: Vec<&str> = readers.others.keys().map(String::as_str).collect();
        assert_eq!(named, ["others-docs", "others-tasks"], "{keeps}");
        assert_eq!(readers.others["others-tasks"].ways, [Way::Sites].into());
        assert!(readers.may_send());
    }
    for read in READS {
        let other = [granted("others-reads", &[read])];
        let asker = granted("others-asker", &["docs.write"]);
        let readers = of(nowhere().path(), &asker, &other, (false, false));
        assert_eq!(readers.others.len(), 1, "{read}");
    }
    let asker = granted("others-asker", &["docs.read"]);
    let readers = of(nowhere().path(), &asker, &all, (false, false));
    assert!(readers.others.is_empty());
}

#[test]
fn agents_and_other_computers_read_what_is_left_in_tisty() {
    let read = |permissions: &[&str], so| {
        let record = granted("travels", permissions);
        let readers = of(nowhere().path(), &record, &[], so);
        (readers.agents, readers.travels)
    };
    assert_eq!(read(&["docs.write"], (true, true)), (true, true));
    assert_eq!(read(&["docs.write"], (false, false)), (false, false));
    assert_eq!(read(&["store.synced"], (true, true)), (false, true));
    assert_eq!(read(&["store.synced"], (true, false)), (false, false));
    assert_eq!(read(&["docs.read"], (true, true)), (false, false));
}

#[test]
fn the_sites_of_the_manifest_and_those_the_person_gave_are_named() {
    let private = nowhere();
    let kept = private.path().join("addon-given-sites");
    std::fs::create_dir_all(&kept).unwrap();
    let given = r#"[{"site":"https://given.example.org","local":false}]"#;
    std::fs::write(kept.join("sites.json"), given).unwrap();

    let mut record = granted("sites", &["network.fetch", SITE]);
    record.granted[0].reach = Reach::Hosts(vec![
        "https://a.example.com/x  https://b.example.com:8443".to_owned(),
        "c.example.com".to_owned(),
    ]);
    let readers = of(private.path(), &record, &[], (false, false));
    let sites: Vec<&str> = readers.own.sites.iter().map(String::as_str).collect();
    assert_eq!(
        sites,
        [
            "a.example.com",
            "b.example.com",
            "c.example.com",
            "https://given.example.org"
        ]
    );

    let without = of(
        private.path(),
        &granted("sites", &["network.fetch"]),
        &[],
        (false, false),
    );
    assert!(without.own.sites.is_empty());
}

#[test]
fn a_program_it_may_ask_about_is_no_site() {
    let mut record = granted("films", &[PROGRAMS]);
    record.granted[0].reach = Reach::Hosts(vec!["ffmpeg".to_owned()]);
    let own = alone(&record).own;
    assert!(own.sites.is_empty() && own.ways.is_empty());
}

#[test]
fn a_site_it_opens_without_asking_is_a_way_out() {
    let private = nowhere();
    crate::plugins::kept::sites::keep(private.path(), "opens", "open.example.org").unwrap();
    let read = |permissions: &[&str]| {
        let record = granted("opens", permissions);
        of(private.path(), &record, &[], (false, false))
    };
    let opens = read(&["docs.write", "ui.open"]);
    assert_eq!(opens.own.ways, [Way::Sites].into());
    assert_eq!(opens.own.sites, ["open.example.org".to_owned()].into());
    assert!(opens.may_send());
    assert!(!read(&["docs.write"]).may_send());

    let other = granted("asks-each-time", &["docs.write", "ui.open"]);
    let asks = of(private.path(), &other, &[], (false, false));
    assert!(!asks.may_send() && asks.own.sites.is_empty());
}

#[test]
fn what_could_send_it_away_is_a_way_or_an_agent() {
    let mut readers = Readers {
        travels: true,
        ..Readers::default()
    };
    readers.own.sites.insert("example.org".to_owned());
    readers.others.insert("other".to_owned(), Reader::default());
    assert!(!readers.may_send());

    let mut own = readers.clone();
    own.own.ways.insert(Way::Runs);
    let mut other = readers.clone();
    other
        .others
        .get_mut("other")
        .unwrap()
        .ways
        .insert(Way::Shares);
    let agents = Readers {
        agents: true,
        ..readers
    };
    assert!(own.may_send() && other.may_send() && agents.may_send());
}

#[test]
fn within_holds_only_while_nobody_and_nothing_is_new() {
    let mut then = Readers {
        agents: true,
        travels: true,
        ..Readers::default()
    };
    then.own.ways.insert(Way::Sites);
    then.own.sites.insert("example.org".to_owned());
    then.others.insert("other".to_owned(), Reader::default());
    assert!(then.within(&then));
    assert!(Readers::default().within(&then));

    let nothing = Readers::default();
    let mut grown = vec![];
    let mut way = then.clone();
    way.own.ways.insert(Way::Writes);
    grown.push(way);
    let mut site = then.clone();
    site.own.sites.insert("example.com".to_owned());
    grown.push(site);
    let mut plugin = then.clone();
    plugin.others.insert("new".to_owned(), Reader::default());
    grown.push(plugin);
    let mut theirs = then.clone();
    theirs
        .others
        .get_mut("other")
        .unwrap()
        .ways
        .insert(Way::Runs);
    grown.push(theirs);
    let mut their_site = then.clone();
    let their = their_site.others.get_mut("other").unwrap();
    their.sites.insert("example.net".to_owned());
    grown.push(their_site);
    for now in grown {
        assert!(!now.within(&then), "{now:?}");
    }
    let agents = Readers {
        agents: true,
        ..Readers::default()
    };
    let travels = Readers {
        travels: true,
        ..Readers::default()
    };
    assert!(!agents.within(&nothing) && !travels.within(&nothing));
}

#[test]
fn what_a_mirror_brings_in_is_read_by_all_that_read_documents() {
    let all = [
        granted("in-reads", &["docs.read"]),
        granted("in-sends", &["docs.read", "network.fetch"]),
        granted("in-mirrors", &["docs.read", "mirror.out"]),
        granted("in-neither", &["network.fetch"]),
    ];
    let asker = granted("in-asker", &["mirror.in", "mirror.out"]);
    let read = Readers::of(
        nowhere().path(),
        &Outlets::now(&asker),
        &all,
        (Toward::In, true, true),
    );
    let named: Vec<&str> = read.others.keys().map(String::as_str).collect();
    assert_eq!(named, ["in-mirrors", "in-reads", "in-sends"]);
    assert!(read.agents && read.travels);
    assert!(read.own.ways.is_empty());
    assert!(read.others["in-mirrors"].ways.is_empty());
    assert_eq!(read.others["in-sends"].ways, [Way::Sites].into());

    let alone = &all[..1];
    let quiet = Readers::of(
        nowhere().path(),
        &Outlets::now(&asker),
        alone,
        (Toward::In, false, false),
    );
    assert!(!quiet.may_send());
}

#[test]
fn what_a_plugin_makes_a_file_with_is_read_by_that_plugin_and_by_whoever_reads_what_it_keeps() {
    let all = [granted("shaped-reads", &["docs.read"])];
    let quiet = granted("shaper", &["mirror.out"]);
    let sends = granted("shaper", &["mirror.out", "network.fetch"]);
    for (record, ways) in [(quiet, BTreeSet::new()), (sends, [Way::Sites].into())] {
        let read = Readers::of(
            nowhere().path(),
            &Outlets::now(&record),
            &all,
            (Toward::Shaped, true, true),
        );
        assert_eq!(read.own.name, "The shaper");
        assert_eq!(read.may_send(), !ways.is_empty());
        assert_eq!(read.own.ways, ways);
        assert!(read.others.is_empty() && !read.agents && !read.travels);
    }
    let keeps = granted("shaper", &["mirror.out", "docs.write"]);
    let read = Readers::of(
        nowhere().path(),
        &Outlets::now(&keeps),
        &all,
        (Toward::Shaped, true, true),
    );
    assert!(read.others.contains_key("shaped-reads") && read.agents && read.travels);
    assert!(read.may_send());
    let synced = granted("shaper", &["mirror.out", "store.synced"]);
    let read = Readers::of(
        nowhere().path(),
        &Outlets::now(&synced),
        &all,
        (Toward::Shaped, true, true),
    );
    assert!(read.travels && !read.agents);
}
