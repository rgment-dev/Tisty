use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use super::*;

const ID: &str = "calendar-board";
const ACCESS: &str = "access-nobody-may-read-this-one";
const REFRESH: &str = "refresh-nobody-may-read-this-one";
const NOW: i64 = 1_000_000;

fn account() -> Account {
    Account {
        at: Url::parse("https://accounts.example.com/authorize").unwrap(),
        client: "calendar-plugin".to_owned(),
        key_from: Url::parse("https://accounts.example.com/token").unwrap(),
        sites: vec!["api.example.com".to_owned()],
    }
}

fn keys(access: &str, refresh: Option<&str>, until: Option<i64>) -> Keys {
    Keys {
        access: access.to_owned(),
        refresh: refresh.map(str::to_owned),
        until,
    }
}

fn ending() -> Keys {
    keys(ACCESS, Some(REFRESH), Some(NOW))
}

fn entry(private: &Path, name: &str) -> Ulid {
    index(private, ID).unwrap().accounts[name].entry
}

fn in_the_system(entry: Ulid) -> Option<String> {
    plugin_secrets().unwrap().read(&key(ID, entry)).unwrap()
}

fn unrenewed(_: &Account, _: &str) -> Result<Keys, Keyless> {
    panic!("renewed a key that had not ended")
}

fn read(private: &Path, name: &str, now: i64) -> Result<String, Keyless> {
    told(private, ID, name, now, &unrenewed).map(|key| key.to_string())
}

#[test]
fn what_was_said_yes_to_is_told_back_by_its_name() {
    let room = tempfile::tempdir().unwrap();
    let name = keep(room.path(), ID, account(), &ending()).unwrap();
    assert_eq!(named(room.path(), ID, &name), Ok(account()));
    assert_eq!(all(room.path(), ID).unwrap()[&name], account());
    assert_eq!(named(room.path(), ID, "a-9"), Err(Keyless::Gone));
    assert_eq!(named(room.path(), "other", &name), Err(Keyless::Gone));
}

#[test]
fn a_name_let_go_is_never_given_again() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let first = keep(private, ID, account(), &ending()).unwrap();
    let second = keep(private, ID, account(), &ending()).unwrap();
    let_go(private, ID, &second).unwrap();
    let third = keep(private, ID, account(), &ending()).unwrap();
    let_go(private, ID, &first).unwrap();
    let_go(private, ID, &third).unwrap();
    let fourth = keep(private, ID, account(), &ending()).unwrap();
    assert_eq!([first, second, third, fourth], ["a-1", "a-2", "a-3", "a-4"]);
}

#[test]
fn letting_one_go_erases_its_key_and_no_other() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let one = keep(private, ID, account(), &ending()).unwrap();
    let two = keep(private, ID, account(), &ending()).unwrap();
    let (gone, stays) = (entry(private, &one), entry(private, &two));
    let_go(private, ID, &one).unwrap();
    let_go(private, ID, &one).unwrap();
    assert_eq!(in_the_system(gone), None);
    assert!(in_the_system(stays).is_some());
    assert_eq!(all(private, ID).unwrap().keys().collect::<Vec<_>>(), [&two]);
}

#[test]
fn twenty_are_kept_and_one_more_is_not() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    for _ in 0..MOST {
        keep(private, ID, account(), &ending()).unwrap();
    }
    let why = keep(private, ID, account(), &ending()).unwrap_err();
    assert_eq!((MOST, why.kind()), (20, ErrorKind::StorageFull));
    assert_eq!(all(private, ID).unwrap().len(), MOST);
}

#[test]
fn a_key_that_has_not_ended_is_told_without_renewing() {
    let room = tempfile::tempdir().unwrap();
    for until in [None, Some(NOW + AHEAD + 1)] {
        let kept = keys(ACCESS, Some(REFRESH), until);
        let name = keep(room.path(), ID, account(), &kept).unwrap();
        assert_eq!(read(room.path(), &name, NOW).as_deref(), Ok(ACCESS));
    }
}

#[test]
fn one_about_to_end_is_renewed_once_and_the_new_refresh_is_kept() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let kept = keys(ACCESS, Some(REFRESH), Some(NOW + AHEAD));
    let name = keep(private, ID, account(), &kept).unwrap();
    let asked = Mutex::new(Vec::new());
    let renew = |of: &Account, refresh: &str| {
        locked(&asked).push((of.clone(), refresh.to_owned()));
        Ok(keys(
            "second-access",
            Some("second-refresh"),
            Some(NOW + 3600),
        ))
    };

    for _ in 0..2 {
        let key = told(private, ID, &name, NOW, &renew).unwrap();
        assert_eq!(*key, "second-access");
    }
    assert_eq!(*locked(&asked), [(account(), REFRESH.to_owned())]);

    told(private, ID, &name, NOW + 3600, &renew).unwrap();
    assert_eq!(locked(&asked)[1].1, "second-refresh");
}

#[test]
fn the_old_refresh_is_kept_when_the_service_gives_none() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let name = keep(private, ID, account(), &ending()).unwrap();
    let asked = Mutex::new(Vec::new());
    let renew = |_: &Account, refresh: &str| {
        locked(&asked).push(refresh.to_owned());
        Ok(keys("second-access", None, Some(NOW)))
    };
    told(private, ID, &name, NOW, &renew).unwrap();
    told(private, ID, &name, NOW, &renew).unwrap();
    assert_eq!(*locked(&asked), [REFRESH, REFRESH]);
}

#[test]
fn two_calls_at_once_renew_only_once() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let name = keep(private, ID, account(), &ending()).unwrap();
    let times = AtomicUsize::new(0);
    let renew = |_: &Account, _: &str| {
        times.fetch_add(1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(400));
        Ok(keys("second-access", None, Some(NOW + 3600)))
    };
    let call = || told(private, ID, &name, NOW, &renew).unwrap().to_string();

    let said = thread::scope(|scope| {
        let first = scope.spawn(call);
        while times.load(Ordering::SeqCst) == 0 {
            thread::yield_now();
        }
        let second = scope.spawn(call);
        [first.join().unwrap(), second.join().unwrap()]
    });

    assert_eq!(said, ["second-access", "second-access"]);
    assert_eq!(times.load(Ordering::SeqCst), 1);
}

#[test]
fn a_refusal_by_the_service_lets_the_account_go() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let name = keep(private, ID, account(), &ending()).unwrap();
    let sealed = entry(private, &name);

    let said = told(private, ID, &name, NOW, &|_, _| Err(Keyless::Gone));

    assert_eq!(said.err(), Some(Keyless::Gone));
    assert_eq!(named(private, ID, &name), Err(Keyless::Gone));
    assert_eq!(in_the_system(sealed), None);
}

#[test]
fn one_that_ended_with_nothing_to_renew_it_is_let_go() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let kept = keys(ACCESS, None, Some(NOW));
    let name = keep(private, ID, account(), &kept).unwrap();
    assert_eq!(read(private, &name, NOW), Err(Keyless::Gone));
    assert!(all(private, ID).unwrap().is_empty());
}

#[test]
fn a_renewal_that_failed_or_was_stopped_keeps_the_account() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let name = keep(private, ID, account(), &ending()).unwrap();
    let sealed = entry(private, &name);
    let before = in_the_system(sealed);
    for why in [Keyless::Failed, Keyless::Stopped] {
        let said = told(private, ID, &name, NOW, &|_, _| Err(why));
        assert_eq!(said.err(), Some(why));
        assert_eq!(named(private, ID, &name), Ok(account()));
        assert_eq!(in_the_system(sealed), before);
    }
}

#[test]
fn one_let_go_while_the_service_answers_is_not_sealed_again() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let name = keep(private, ID, account(), &ending()).unwrap();
    let sealed = entry(private, &name);

    let said = told(private, ID, &name, NOW, &|_, _| {
        let_go(private, ID, &name).unwrap();
        Ok(keys("second-access", None, None))
    });

    assert_eq!(said.err(), Some(Keyless::Gone));
    assert_eq!(in_the_system(sealed), None);
    assert!(all(private, ID).unwrap().is_empty());
}

#[test]
fn one_whose_key_the_system_no_longer_has_is_gone() {
    let room = tempfile::tempdir().unwrap();
    let name = keep(room.path(), ID, account(), &ending()).unwrap();
    let sealed = entry(room.path(), &name);
    plugin_secrets().unwrap().forget(&key(ID, sealed)).unwrap();
    assert_eq!(read(room.path(), &name, 0), Err(Keyless::Gone));
}

#[test]
fn forgetting_a_plugin_erases_every_key_and_the_file_of_it_alone() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let one = keep(private, ID, account(), &ending()).unwrap();
    let two = keep(private, ID, account(), &ending()).unwrap();
    keep(private, "other", account(), &ending()).unwrap();
    let sealed = [entry(private, &one), entry(private, &two)];
    let mut held = whose(private);
    held.sort_unstable();
    assert_eq!(held, [ID, "other"]);

    forget(private, ID).unwrap();

    assert_eq!(sealed.map(in_the_system), [None, None]);
    assert!(!file(private, ID).exists());
    assert_eq!(whose(private), ["other"]);
    assert_eq!(all(private, "other").unwrap().len(), 1);
    forget(private, ID).unwrap();
}

#[test]
fn an_index_that_cannot_be_read_is_never_taken_for_an_empty_one() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    std::fs::create_dir_all(folder(private)).unwrap();
    std::fs::write(file(private, ID), b"{").unwrap();
    std::fs::create_dir_all(file(private, "other")).unwrap();
    for id in [ID, "other"] {
        assert!(keep(private, id, account(), &ending()).is_err(), "{id}");
        assert!(all(private, id).is_err(), "{id}");
        assert_eq!(named(private, id, "a-1"), Err(Keyless::Failed), "{id}");
        assert!(let_go(private, id, "a-1").is_err(), "{id}");
    }
    assert_eq!(std::fs::read(file(private, ID)).unwrap(), b"{");

    assert!(forget(private, "other").is_err());
    forget(private, ID).unwrap();
    assert!(!file(private, ID).exists());
}

#[test]
fn no_key_is_written_beside_it_or_told_by_any_of_it() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let name = keep(private, ID, account(), &ending()).unwrap();
    let mut said = vec![
        std::fs::read_to_string(file(private, ID)).unwrap(),
        format!("{:?}", index(private, ID).unwrap()),
        format!("{:?}", all(private, ID)),
        format!("{:?}", named(private, ID, &name)),
    ];
    for why in [Keyless::Failed, Keyless::Stopped, Keyless::Gone] {
        let told = told(private, ID, &name, NOW, &|_, _| Err(why));
        said.push(format!("{told:?}"));
    }
    for _ in 0..=MOST {
        if let Err(why) = keep(private, ID, account(), &ending()) {
            said.push(format!("{why:?} {why}"));
        }
    }
    for one in said {
        assert!(!one.contains(ACCESS), "{one}");
        assert!(!one.contains(REFRESH), "{one}");
    }
}

#[test]
fn signed_in_to_again_those_that_went_elsewhere_are_let_go() {
    let room = tempfile::tempdir().unwrap();
    let private = room.path();
    let same = keep(private, ID, account(), &ending()).unwrap();
    let url = |said: &str| Url::parse(said).unwrap();
    let fewer = Account {
        sites: vec!["old.example.com".to_owned()],
        ..account()
    };
    let moved = Account {
        key_from: url("https://old.example.com/token"),
        ..account()
    };
    let other = Account {
        at: url("https://other.example.com/authorize"),
        ..fewer.clone()
    };
    let old = [fewer, moved].map(|one| {
        let name = keep(private, ID, one, &ending()).unwrap();
        entry(private, &name)
    });
    let other = keep(private, ID, other, &ending()).unwrap();

    outgrown(private, ID, &account()).unwrap();

    let left: Vec<String> = all(private, ID).unwrap().into_keys().collect();
    assert_eq!(left, [same, other]);
    assert!(old.into_iter().all(|one| in_the_system(one).is_none()));
}
