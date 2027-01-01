use tisty_core::Paths;
use tisty_core::api::documents::attach::{self, Via};
use tisty_plugin::calls::Refused;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

use super::*;
use crate::held;
use crate::housed::Housed;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::synced::whose;
use crate::recording::Form;

const WHO: &str = "voice-notes";

fn room() -> Housed<Mutex<Session>> {
    Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Mutex::new(Session::at(paths).unwrap())
    })
}

fn recorder() -> Installed {
    let asked = json!({ "id": "device.record", "required": false, "reach": "everything" });
    let record = json!({
        "id": WHO, "name": "Voice notes", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": [asked], "granted": [asked],
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn sound() -> Taken {
    Taken {
        bytes: b"\0\0\0\x1cftypM4A its words".to_vec(),
        form: Form::Mp4,
    }
}

#[test]
fn what_the_person_accepts_is_kept_whole_and_signed_by_the_plugin_that_asked() {
    let session = room();
    let at = kept(
        &session,
        &Mutex::default(),
        &passing(&recorder()),
        ("Grabación", &sound()),
    )
    .unwrap();

    assert!(at.starts_with("attachments/"), "{at}");
    assert!(at.ends_with(".m4a"), "{at}");
    let now = held(&session);
    let laid = attach::resolve(&at, now.paths.data()).unwrap();
    assert_eq!(std::fs::read(laid).unwrap(), sound().bytes);
    assert!(now.state.kept.contains_key(&at));

    let told = now.store.read_all().unwrap();
    let mine = told.iter().find(|one| {
        matches!(&one.op, tisty_core::Op::AttachKept { d } if d.at == at && d.came.as_deref() == Some("plugin"))
    });
    let through = tisty_core::api::mcp::agent::through_plugin(WHO);
    assert_eq!(mine.unwrap().via, Some(through));
}

#[test]
fn with_a_no_the_plugin_is_told_of_no_file() {
    let settled = settled(Ended::Declined).unwrap();
    assert_eq!(settled.answer, Outcome::Declined);
    assert!(settled.things.is_empty());
}

#[test]
fn each_way_it_could_not_be_is_told_as_what_it_is() {
    for (ended, why) in [
        (Ended::Barred, Refused::Barred),
        (Ended::Absent, Refused::Absent),
        (Ended::Failed, Refused::Failed),
    ] {
        assert_eq!(settled(ended).unwrap_err(), why);
    }
}

#[test]
fn a_file_it_kept_is_named_as_the_other_calls_take_it() {
    let at = "attachments/recording-1a2b3c4d.m4a";
    let settled = serde_json::to_value(settled(Ended::Kept(at.into())).unwrap()).unwrap();
    assert_eq!(settled["answer"], "done");
    assert_eq!(settled["things"], json!([{ "attached": at }]));
}

#[test]
fn one_that_cannot_be_written_is_an_error_for_the_person_and_no_file_for_the_plugin() {
    let session = room();
    let data = held(&session).paths.data().to_path_buf();
    // A file where the folder of the attachments goes.
    std::fs::create_dir_all(&data).unwrap();
    let _ = std::fs::remove_dir_all(data.join("attachments"));
    std::fs::write(data.join("attachments"), "").unwrap();
    assert!(
        kept(
            &session,
            &Mutex::default(),
            &passing(&recorder()),
            ("recording", &sound())
        )
        .is_err()
    );
    assert!(held(&session).state.kept.is_empty());
}

#[test]
fn one_equal_to_a_file_the_plugin_does_not_see_gets_a_copy_of_its_own() {
    let session = room();
    let data = held(&session).paths.data().to_path_buf();
    std::fs::create_dir_all(&data).unwrap();
    let source = data.join("theirs.m4a");
    std::fs::write(&source, sound().bytes).unwrap();
    let theirs = attach::keep(&source, &data, u64::MAX).unwrap();
    held(&session).commit(theirs.told(Via::Window)).unwrap();
    let record = || {
        let said = ("recording", &sound());
        kept(&session, &Mutex::default(), &passing(&recorder()), said).unwrap()
    };

    let mine = record();

    assert_ne!(mine, theirs.at);
    assert_eq!(record(), mine);
    assert_eq!(held(&session).state.kept.len(), 2);
}

#[test]
fn one_recorded_for_a_plugin_installed_by_hand_is_marked_as_brought_by_one() {
    let session = room();
    let mut who = recorder();
    who.provenance = Provenance::Loose;
    let at = kept(
        &session,
        &Mutex::default(),
        &passing(&who),
        ("recording", &sound()),
    )
    .unwrap();

    assert_eq!(held(&session).state.brought.get(&at), Some(&whose(&who)));
}

#[test]
fn one_that_could_not_be_written_down_leaves_no_second_copy_when_tried_again() {
    let session = room();
    let record = || {
        let said = ("recording", &sound());
        kept(&session, &Mutex::default(), &passing(&recorder()), said)
    };
    let first = kept(
        &session,
        &Mutex::default(),
        &passing(&recorder()),
        (
            "seed",
            &Taken {
                bytes: b"\0\0\0\x1cftypM4A others".to_vec(),
                form: Form::Mp4,
            },
        ),
    )
    .unwrap();
    let (store, data) = {
        let now = held(&session);
        (now.paths.store(), now.paths.data().to_path_buf())
    };
    let mut all = std::fs::read_dir(&store).unwrap().flatten();
    let mine = all.find(|one| one.path().is_dir()).unwrap();
    let theirs = std::fs::OpenOptions::new()
        .write(true)
        .open(mine.path().join(".lock"))
        .unwrap();
    theirs.lock().unwrap();
    assert!(record().is_err());
    theirs.unlock().unwrap();

    let at = record().unwrap();

    let here: Vec<_> = std::fs::read_dir(data.join("attachments"))
        .unwrap()
        .collect();
    assert_eq!(here.len(), 2, "{first} and {at}: {here:?}");
}
