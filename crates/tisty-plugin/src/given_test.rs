use super::*;
use crate::manifest::Reach;
use crate::record::RECORDS;
use crate::runs::Stated;

const ID: &str = "kanban-board";

fn grant(id: &str) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }
}

fn record(granted: &[&str]) -> Installed {
    Installed {
        id: ID.to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Loose,
        sealed_by: None,
        declared: ["tasks.read", "tasks.change", "tasks.close", "talks.open"]
            .map(grant)
            .to_vec(),
        granted: granted.iter().copied().map(grant).collect(),
        guides: Default::default(),
        linked: Vec::new(),
        stated: Stated::default(),
    }
}

fn ids(record: &Installed) -> Vec<&str> {
    record.granted.iter().map(|one| one.id.as_str()).collect()
}

#[test]
fn what_an_older_tisty_takes_out_of_the_record_comes_back_and_what_the_person_took_back_does_not() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    let whole = record(&["tasks.read", "tasks.change", "tasks.close"]);
    keep(cache, &whole).unwrap();
    assert!(!put_back(cache, &mut whole.clone()));

    let mut older = record(&["tasks.read"]);
    assert!(put_back(cache, &mut older));
    assert_eq!(ids(&older), ["tasks.read", "tasks.change", "tasks.close"]);

    keep(cache, &record(&["tasks.read", "tasks.close"])).unwrap();
    let mut without = record(&["tasks.read"]);
    assert!(put_back(cache, &mut without));
    assert_eq!(ids(&without), ["tasks.read", "tasks.close"]);

    // What 1.0 knows is only of the record: an older Tisty may have taken it back for the person.
    assert!(put_back(cache, &mut record(&[])));
    let mut nothing = record(&[]);
    put_back(cache, &mut nothing);
    assert_eq!(ids(&nothing), ["tasks.close"]);
}

#[test]
fn it_holds_for_the_very_package_it_was_given_to_and_for_what_that_one_asks() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    keep(cache, &record(&["tasks.change", "tasks.close"])).unwrap();

    let mut other = record(&[]);
    other.print = "another".to_owned();
    assert!(!put_back(cache, &mut other));

    let mut fewer = record(&[]);
    fewer.declared = vec![grant("tasks.close")];
    assert!(put_back(cache, &mut fewer));
    assert_eq!(ids(&fewer), ["tasks.close"]);

    std::fs::write(cache.join(GIVEN).join(format!("{ID}.json")), "{").unwrap();
    assert!(!put_back(cache, &mut record(&[])));
}

#[test]
fn nothing_is_kept_of_who_never_went_over_and_was_given_nothing_new() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    let record = |granted: &[&str]| Installed {
        api: "1.0.0".to_owned(),
        ..record(granted)
    };
    keep(cache, &record(&["tasks.close"])).unwrap();
    assert!(cache.join(GIVEN).join(format!("{ID}.json")).exists());
    keep(cache, &record(&["tasks.read"])).unwrap();
    assert!(!cache.join(GIVEN).join(format!("{ID}.json")).exists());
    forget(cache, ID).unwrap();
    assert!(forget(cache, "../out").is_err());
}

#[test]
fn who_makes_a_plugin_may_try_what_only_a_reviewed_one_has_until_its_files_change() {
    use crate::permission::rule_of;
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    let kept = |record: &Installed| {
        std::fs::create_dir_all(cache.join(RECORDS)).unwrap();
        let text = serde_json::to_vec(record).unwrap();
        assert!(!String::from_utf8_lossy(&text).contains("tried"));
        std::fs::write(cache.join(RECORDS).join(format!("{ID}.json")), text).unwrap();
        crate::approved::record(cache, ID).unwrap()
    };
    let may =
        |record: &Installed, id: &str| record.stated.lets(record.provenance, rule_of(id).unwrap());

    let mut mine = record(&[]);
    assert!(!may(&kept(&mine), "talks.open"));
    mine.stated.tried = true;
    keep(cache, &mine).unwrap();
    assert!(may(&kept(&mine), "talks.open"));
    assert!(!may(&kept(&mine), "settings.tisty"));
    assert!(crate::approved::installed(cache)[0].stated.tried);

    let changed = Installed {
        print: "another".to_owned(),
        ..mine.clone()
    };
    assert!(!may(&kept(&changed), "talks.open"));
    for level in [Provenance::Listed, Provenance::Reviewed] {
        let sealed = Installed {
            provenance: level,
            ..mine.clone()
        };
        assert!(!kept(&sealed).stated.tried, "{level:?}");
    }

    mine.stated.tried = false;
    keep(cache, &mine).unwrap();
    assert!(!may(&kept(&mine), "talks.open"));
}

#[test]
fn a_plugin_that_went_over_once_is_known_whatever_version_an_older_tisty_put_after() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    let older = Installed {
        api: "1.0.0".to_owned(),
        print: "another".to_owned(),
        ..record(&[])
    };
    assert!(!told(cache, older.clone()).stated.went_over);
    keep(cache, &record(&[])).unwrap();
    let after = told(cache, older.clone());
    assert!(after.stated.went_over);
    keep(cache, &after).unwrap();
    assert!(told(cache, older.clone()).stated.went_over);

    std::fs::write(cache.join(GIVEN).join(format!("{ID}.json")), "{").unwrap();
    let unread = told(cache, older.clone());
    assert!(unread.stated.went_over && !unread.stated.tried);

    // Removed and put again it is new, and starts with nothing of before.
    forget(cache, ID).unwrap();
    assert!(!told(cache, older).stated.went_over);
}
