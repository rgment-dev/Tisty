use super::*;
use crate::manifest::Reach;
use crate::record::RECORDS;
use crate::runs::Stated;

const ID: &str = "kanban-board";

fn put_back(cache: &Path, record: &mut Installed) -> bool {
    super::put_back(cache, record, &|_, now| now)
}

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
    let old = Installed {
        declared: vec![grant("tasks.read")],
        ..record(&["tasks.read"])
    };
    keep(cache, &old).unwrap();
    assert!(!cache.join(GIVEN).join(format!("{ID}.json")).exists());
    forget(cache, ID).unwrap();
    assert!(forget(cache, "../out").is_err());
}

// Only talking asks for a review, and it may be held back.
#[cfg(tisty_flag = "plugin_talks")]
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
        declared: vec![grant("tasks.read")],
        ..record(&[])
    };
    assert!(!told(cache, older.clone()).stated.answers.is_some());
    keep(cache, &record(&[])).unwrap();
    let after = told(cache, older.clone());
    assert!(after.stated.answers.is_some());
    keep(cache, &after).unwrap();
    assert!(told(cache, older.clone()).stated.answers.is_some());

    std::fs::write(cache.join(GIVEN).join(format!("{ID}.json")), "{").unwrap();
    let unread = told(cache, older.clone());
    assert!(unread.stated.answers.is_some() && !unread.stated.tried);

    // Removed and put again it is new, and starts with nothing of before.
    forget(cache, ID).unwrap();
    assert!(!told(cache, older).stated.answers.is_some());
}

#[test]
fn a_record_that_was_not_written_leaves_the_answers_of_the_one_on_disk() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    std::fs::create_dir_all(cache.join(RECORDS)).unwrap();
    let write = |record: &Installed| {
        let at = cache.join(RECORDS).join(format!("{ID}.json"));
        std::fs::write(at, serde_json::to_vec(record).unwrap())
    };
    let fails = || Err::<(), io::Error>(ErrorKind::PermissionDenied.into());
    let now = |record: &Installed| told(cache, record.clone()).stated.answers;

    let old = Installed {
        api: "1.0.0".to_owned(),
        print: "old".to_owned(),
        declared: vec![grant("tasks.read")],
        ..record(&["tasks.read"])
    };
    assert!(beside(cache, &record(&["tasks.close"]), fails).is_err());
    assert!(now(&old).is_none());

    beside(cache, &old, || write(&old)).unwrap();
    assert!(beside(cache, &record(&["tasks.close"]), fails).is_err());
    assert!(now(&old).is_none());

    let new = record(&["tasks.close"]);
    beside(cache, &new, || write(&new)).unwrap();
    assert_eq!(now(&old), Some(Answers::to(&new)));
}

#[test]
fn what_the_person_took_away_in_an_older_tisty_takes_with_it_what_came_from_there() {
    let given = ["agents.write", "docs.add", "tasks.close"];
    let asked = |id: &str| grant(id);
    let next = Installed {
        declared: given.iter().map(|id| asked(id)).collect(),
        ..record(&given)
    };
    let answers = Answers::to(&next);
    let older = |granted: &[&str]| Installed {
        api: "1.0.0".to_owned(),
        print: "older".to_owned(),
        declared: vec![asked("agents.write")],
        ..record(granted)
    };
    let said = |now: &Installed, id: &str| answers.of(now, &next.print, &asked(id)).unwrap();
    for id in given {
        assert!(said(&older(&["agents.write"]), id).is_some(), "{id}");
    }
    let off = older(&[]);
    assert_eq!(said(&off, "agents.write"), None);
    assert_eq!(said(&off, "docs.add"), None);
    assert!(said(&off, "tasks.close").is_some());

    // It was off already when they gave the other, so nothing was taken away since.
    let apart = Installed {
        granted: vec![asked("docs.add")],
        ..next.clone()
    };
    let answers = Answers::to(&apart);
    let kept = answers.of(&off, &next.print, &asked("docs.add")).unwrap();
    assert!(kept.is_some());

    // The same package, which the older Tisty left with only what it knows.
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    keep(cache, &next).unwrap();
    let mut left = Installed {
        granted: Vec::new(),
        ..next.clone()
    };
    assert!(put_back(cache, &mut left));
    let back: Vec<&str> = left.granted.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(back, ["tasks.close"]);
}

#[test]
fn what_came_from_two_of_them_goes_only_with_the_last_one_on() {
    let next = record(&["mirror.in"]);
    let answers = Answers::to(&next);
    let sources = ["agents.resolve", "agents.import"];
    let older = |granted: &[&str]| Installed {
        api: "1.0.0".to_owned(),
        print: "older".to_owned(),
        declared: sources.map(grant).to_vec(),
        ..record(granted)
    };
    let said = |now: &Installed| answers.of(now, &next.print, &grant("mirror.in")).unwrap();
    for one in sources {
        assert!(said(&older(&[one])).is_some(), "{one}");
    }
    assert!(said(&older(&sources)).is_some());
    assert_eq!(said(&older(&[])), None);
}

#[test]
fn what_was_answered_before_an_older_tisty_took_it_away_is_asked_again() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    let older = Installed {
        api: "1.0.0".to_owned(),
        print: "older".to_owned(),
        ..record(&[])
    };
    let next = record(&["tasks.close"]);
    let removed = cache.join(REMOVED);
    let answers = || told(cache, older.clone()).stated.answers;
    let taken_away = || {
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::create_dir_all(&removed).unwrap();
        std::fs::write(removed.join(ID), "").unwrap();
        std::fs::remove_file(removed.join(ID)).unwrap();
    };
    let hour = std::time::Duration::from_secs(3600);
    for ahead in [false, true] {
        keep(cache, &next).unwrap();
        if ahead {
            let file = cache.join(GIVEN).join(format!("{ID}.json"));
            let file = std::fs::File::options().write(true).open(file).unwrap();
            file.set_modified(std::time::SystemTime::now() + hour)
                .unwrap();
        }
        assert_eq!(answers(), Some(Answers::to(&next)), "{ahead}");
        taken_away();
        assert_eq!(answers(), Some(Answers::default()), "{ahead}");
    }
}

#[test]
fn what_nobody_asked_for_is_told_of_that_package_and_is_no_answer() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path();
    for api in ["1.0.0", "1.1.0"] {
        let mut now = record(&["tasks.read"]);
        now.api = api.to_owned();
        now.stated.unasked = vec![grant("tasks.close")];
        keep(cache, &now).unwrap();

        let mut read = now.clone();
        read.stated.unasked.clear();
        let same = told(cache, read.clone());
        assert!(same.is_unasked(&grant("tasks.close")), "{api}");
        assert!(!same.is_unasked(&grant("tasks.change")), "{api}: a no");

        let said = Answers::to(&now);
        assert_eq!(said.of(&now, "abc", &grant("tasks.close")), None, "{api}");
        let no = said.of(&now, "abc", &grant("tasks.change"));
        assert_eq!(no, Some(None), "{api}");

        read.print = "another".to_owned();
        assert!(
            !told(cache, read).is_unasked(&grant("tasks.close")),
            "{api}"
        );
    }
}
