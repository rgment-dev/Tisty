use tisty_plugin::placed::Places;

use super::*;
use crate::plugin_placed::standing::Linux;

fn placed(id: &str, at: &Path) -> Placed {
    Placed {
        id: id.to_owned(),
        title: "Notes".to_owned(),
        kind: PlaceKind::Folder,
        uses: vec![PlaceUse::Read],
        at: at.to_owned(),
        real: at.canonicalize().unwrap_or_else(|_| at.to_owned()),
        suggested: None,
        distro: None,
        endings: Vec::new(),
    }
}

fn on_here<T>(running: &[&str], look: impl FnOnce(&Here<'_>) -> T) -> T {
    let running: Vec<String> = running.iter().map(|one| (*one).to_owned()).collect();
    let ubuntu = || {
        vec![crate::wiring::places::Registered {
            name: "Ubuntu".to_owned(),
            id: "{1}".to_owned(),
            uid: 1000,
        }]
    };
    let linux = Linux {
        registered: &ubuntu,
        running: &|| running.clone(),
        inside: &|_| panic!("looked inside a distribution"),
    };
    let here = Here::with(std::env::temp_dir(), &|_| None, &|_| false, linux);
    look(&here)
}

#[test]
fn only_a_folder_given_to_be_read_is_told_of_and_its_going_away_too() {
    let room = tempfile::tempdir().unwrap();
    let there = placed("notes", room.path());
    let told = |one: &Placed| on_here(&[], |here| stands(here, one));
    assert!(told(&there));
    assert!(told(&placed("gone", &room.path().join("gone"))));

    let written = Placed {
        uses: vec![PlaceUse::Out],
        ..there.clone()
    };
    assert!(!told(&written));
    let file = Placed {
        kind: PlaceKind::Files,
        ..there.clone()
    };
    assert!(!told(&file));
    let elsewhere = Placed {
        real: room.path().join("another"),
        ..there
    };
    assert!(!told(&elsewhere));
}

#[test]
fn one_in_a_distribution_that_is_stopped_is_left_alone() {
    let stopped = Placed {
        distro: Some(Distro {
            name: "Ubuntu".to_owned(),
            id: "{1}".to_owned(),
        }),
        ..placed(
            "inside",
            Path::new(r"\\wsl.localhost\Ubuntu\home\ana\notes"),
        )
    };
    assert!(!on_here(&[], |here| stands(here, &stopped)));
}

#[test]
fn keys_and_what_tisty_writes_itself_are_never_told_of() {
    let home = std::env::temp_dir().join("home");
    let own = vec![home.join("Tisty")];
    let told = |inside: &str| counts(&own, &home.join(inside));
    assert!(told("notes/one.md") && told("notes"));
    assert!(told("Tisty-notes/one.md"));
    for one in [
        ".ssh/config",
        ".ssh",
        "notes/id_ed25519",
        "vault.kdbx",
        ".config/gh/hosts.yml",
        "Tisty/events.jsonl",
        "Tisty",
    ] {
        assert!(!told(one), "{one}");
    }
}

#[test]
fn a_folder_that_never_rests_is_told_further_and_further_apart_until_it_does() {
    let began = Instant::now();
    let at = |minutes: u64| began + Duration::from_mins(minutes);
    let mut pause = Pause::after(None, at(0));
    assert!(!pause.over(at(0)) && pause.over(at(1)));
    let mut told = Vec::new();
    for minute in 1..=30 {
        if pause.over(at(minute)) {
            pause = Pause::after(Some(&pause), at(minute));
            told.push(minute);
        }
    }
    assert_eq!(told, [1, 3, 7, 12, 17, 22, 27]);
    let rested = Pause::after(Some(&pause), at(60));
    assert!(rested.over(at(61)));
}

fn waiting(places: &[&str], since: Instant) -> Waits {
    Waits {
        plugin: "notes-reader".to_owned(),
        places: places.iter().map(|one| (*one).to_owned()).collect(),
        since,
    }
}

#[test]
fn what_no_page_could_hear_or_nobody_answered_is_told_again() {
    let began = Instant::now();
    let mut kept = Kept::default();
    kept.waiting
        .insert("t1".to_owned(), waiting(&["a", "b"], began));
    assert!(kept.waits("notes-reader") && !kept.waits("another"));
    kept.ended("t1", &["a".to_owned(), "b".to_owned()], None);
    assert!(kept.again.is_empty() && !kept.waits("notes-reader"));

    kept.waiting.insert("t2".to_owned(), waiting(&["a"], began));
    kept.ended("t2", &[], None);
    kept.ended("t2", &["a".to_owned()], None);
    assert_eq!(kept.again.len(), 1);

    kept.waiting.insert("t3".to_owned(), waiting(&["b"], began));
    kept.silent(began + WITHIN);
    assert!(kept.waits("notes-reader"));
    kept.silent(began + WITHIN + EVERY);
    assert_eq!(kept.again.len(), 2);
}

#[test]
fn what_the_person_gives_or_takes_back_is_noticed_by_its_turn() {
    let room = tempfile::tempdir().unwrap();
    let before = plugin_placed::turns();
    plugin_placed::forget(room.path(), "notes-reader").unwrap();
    assert!(plugin_placed::turns() > before);
    assert_eq!(
        plugin_placed::read(room.path(), "notes-reader").unwrap(),
        Places::default()
    );
}

#[test]
fn a_folder_that_changes_stirs_and_a_key_in_it_does_not() {
    let room = tempfile::tempdir().unwrap();
    let ear = listens(&placed("notes", room.path()), &[]).unwrap();
    let stirs = |within: Duration| {
        let until = Instant::now() + within;
        while Instant::now() < until {
            if ear.stirred.swap(false, Ordering::AcqRel) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    };
    assert!(stirs(Duration::from_secs(20)), "it starts to listen");
    std::fs::write(room.path().join("id_ed25519"), "key").unwrap();
    assert!(!stirs(Duration::from_secs(4)), "a key");
    std::fs::write(room.path().join("one.md"), "one").unwrap();
    assert!(stirs(Duration::from_secs(40)), "a note");
}

#[test]
fn a_place_given_anew_or_a_new_folder_of_tisty_is_listened_to_anew() {
    let room = tempfile::tempdir().unwrap();
    let place = placed("notes", room.path());
    let ear = listens(&place, &[]).unwrap();
    assert!(ear.is_for(&place, &[]));
    assert!(!ear.is_for(&place, &[place.real.join("Tisty")]));
    // One of Tisty that has nothing to do with it may come and go.
    let far = std::env::temp_dir().join("elsewhere-of-tisty");
    assert!(ear.is_for(&place, &[far]));
    let elsewhere = Placed {
        real: room.path().join("another"),
        ..place
    };
    assert!(!ear.is_for(&elsewhere, &[]));
}

#[test]
fn what_cannot_be_judged_when_it_is_told_is_not_forgotten() {
    let room = tempfile::tempdir().unwrap();
    let ear = listens(&placed("notes", room.path()), &[]).unwrap();
    ear.stirred.store(true, Ordering::Release);
    let key = ("notes-reader".to_owned(), "notes".to_owned());
    let mut listening = Listening::default();
    listening.ears.insert(key, ear);
    assert!(listening.judged(room.path(), "another", None).is_empty());
    assert_eq!(listening.ears.len(), 1);
    assert!(
        listening
            .judged(room.path(), "notes-reader", None)
            .is_empty()
    );
    assert!(listening.ears.is_empty(), "it is listened to anew");
}

#[test]
fn a_page_that_goes_silent_is_told_once_more_and_after_the_others() {
    let began = Instant::now();
    let both = || vec!["a".to_owned(), "b".to_owned()];
    let mut kept = Kept::default();
    let tells = |kept: &mut Kept, places: &[&str]| {
        kept.waiting.insert("t".to_owned(), waiting(places, began));
        kept.again.clear();
    };
    tells(&mut kept, &["a", "b"]);
    kept.ended("t", &[], Some("a"));
    assert_eq!(kept.again.len(), 2);
    assert_eq!(kept.in_turn("notes-reader", both()), ["b", "a"]);
    assert_eq!(kept.in_turn("another", both()), ["a", "b"]);

    tells(&mut kept, &["b", "a"]);
    kept.ended("t", &["b".to_owned()], Some("a"));
    assert!(kept.again.is_empty() && kept.silenced.is_empty());
}

#[test]
fn a_folder_listened_to_anew_is_told_of_even_if_it_is_gone() {
    let room = tempfile::tempdir().unwrap();
    let gone = placed("notes", &room.path().join("gone"));
    let key = ("notes-reader".to_owned(), "notes".to_owned());
    let wanted = || BTreeMap::from([(key.clone(), gone.clone())]);
    let stirred = |one: &Listening| one.ears[&key].stirred.load(Ordering::Acquire);
    let mut listening = Listening::default();
    listening.listens_to(wanted(), &[]);
    assert!(!stirred(&listening), "it was never there");
    listening.listens_to(wanted(), &[]);
    assert!(!stirred(&listening), "nothing changed");
    listening.listens_to(wanted(), &[gone.real.join("Tisty")]);
    assert!(stirred(&listening), "it is listened to anew");
}
