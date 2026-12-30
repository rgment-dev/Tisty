use tisty_core::Paths;
use tisty_plugin::calls::Refused;

use super::*;
use crate::housed::Housed;
use crate::recording::Form;

const WHO: &str = "voice-notes";

fn room() -> Housed<Mutex<Session>> {
    Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Mutex::new(Session::at(paths).unwrap())
    })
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
    let kept = kept(&session, &Mutex::default(), WHO, ("Grabación", &sound())).unwrap();

    assert!(kept.at.starts_with("attachments/"), "{}", kept.at);
    assert!(kept.at.ends_with(".m4a"), "{}", kept.at);
    let now = held(&session);
    let at = attach::resolve(&kept.at, now.paths.data()).unwrap();
    assert_eq!(std::fs::read(at).unwrap(), sound().bytes);
    assert!(now.state.kept.contains_key(&kept.at));

    let told = now.store.read_all().unwrap();
    let mine = told.iter().find(|one| {
        matches!(&one.op, tisty_core::Op::AttachKept { d } if d.at == kept.at && d.came.as_deref() == Some("plugin"))
    });
    let through = tisty_core::api::mcp::agent::through_plugin(WHO);
    assert_eq!(mine.unwrap().via, Some(through));
}

#[test]
fn with_a_no_the_plugin_is_told_of_no_file() {
    let settled = settled_as(accepted(Ended::Declined).unwrap().map(|_| unreachable!())).unwrap();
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
        assert_eq!(accepted(ended), Err(why));
    }
}

#[test]
fn a_file_it_kept_is_named_as_the_other_calls_take_it() {
    let session = room();
    let kept = kept(&session, &Mutex::default(), WHO, ("photo", &sound())).unwrap();
    let at = kept.at.clone();
    let settled = serde_json::to_value(settled_as(Some(kept)).unwrap()).unwrap();
    assert_eq!(settled["answer"], "done");
    assert_eq!(settled["things"], json!([{ "attached": at }]));
}
