use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::{Grant, Installed};
use tisty_plugin::trust::Provenance;

use super::*;
use crate::plugins::door::pass::testing::passing;

const LONG: Duration = Duration::from_secs(20);

fn record(names: &[&str]) -> Installed {
    let grant = Grant {
        id: PROGRAMS.to_owned(),
        required: false,
        reach: Reach::Hosts(names.iter().map(|one| (*one).to_owned()).collect()),
        within: None,
    };
    Installed {
        id: "films".to_owned(),
        name: "Films".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Listed,
        sealed_by: None,
        declared: vec![grant.clone()],
        granted: vec![grant],
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: Default::default(),
    }
}

fn names(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| (*one).to_owned()).collect()
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

#[test]
fn it_says_only_whether_each_one_is_there() {
    let asked = ["no-such-program-tisty", "cmd", "sh"];
    let args = json!({ "names": asked });
    let all = found(
        &passing(&record(&asked)),
        &args,
        &Looking::default(),
        &|| false,
    )
    .unwrap()
    .items;
    let said: Vec<&str> = all.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(said, asked);
    assert!(!all[0].found);
    assert!(all[1].found || all[2].found);
}

#[test]
fn one_the_person_did_not_agree_to_is_denied_with_the_rest() {
    let args = json!({ "names": ["ffmpeg", "yt-dlp"] });
    let refused = found(
        &passing(&record(&["ffmpeg"])),
        &args,
        &Looking::default(),
        &|| false,
    )
    .unwrap_err();
    assert_eq!(refused, Refused::Lacks(Lacks::unnamed(PROGRAMS)));

    let mut without = record(&["ffmpeg", "yt-dlp"]);
    without.granted.clear();
    assert!(found(&passing(&without), &args, &Looking::default(), &|| false).is_err());
}

#[test]
fn no_name_or_too_many_is_no_question() {
    let many: Vec<&str> = vec!["ffmpeg"; 21];
    for wrong in [json!([]), json!(many)] {
        let args = json!({ "names": wrong });
        let refused = found(
            &passing(&record(&["ffmpeg"])),
            &args,
            &Looking::default(),
            &|| false,
        )
        .unwrap_err();
        assert_eq!(refused, Fault::invalid("names"));
    }
}

#[test]
fn a_folder_that_never_answers_holds_back_no_other() {
    let looks = |at: &PathBuf, name: &str| {
        if at.ends_with("gone") {
            std::thread::sleep(LONG);
        }
        name == "ffmpeg"
    };
    let folders = vec![folder("gone"), folder("here")];
    let began = Instant::now();
    let within = Duration::from_millis(300);
    let asked = names(&["ffmpeg", "yt-dlp"]);
    let here = there(
        folders,
        &asked,
        Arc::new(looks),
        &Looking::default(),
        within,
        &|| false,
    )
    .unwrap();
    assert_eq!(here, ["ffmpeg".to_owned()].into());
    assert!(began.elapsed() < LONG / 2);
}

#[test]
fn taken_back_while_it_looks_it_says_nothing() {
    let looks = |_: &PathBuf, _: &str| {
        std::thread::sleep(LONG);
        true
    };
    let said = there(
        vec![folder("gone")],
        &names(&["ffmpeg"]),
        Arc::new(looks),
        &Looking::default(),
        LONG,
        &|| true,
    );
    assert_eq!(said, Err(Refused::Cancelled));
}

#[test]
fn a_folder_is_looked_in_once_and_never_one_said_halfway() {
    let seen = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&seen);
    let looks = move |_: &PathBuf, _: &str| {
        counted.fetch_add(1, Ordering::SeqCst);
        false
    };
    let folders = vec![folder("a"), PathBuf::from("bin"), folder("a")];
    there(
        folders,
        &names(&["ffmpeg"]),
        Arc::new(looks),
        &Looking::default(),
        LONG,
        &|| false,
    )
    .unwrap();
    assert_eq!(seen.load(Ordering::SeqCst), 1);
}

#[test]
fn asked_again_and_again_a_silent_folder_holds_one_look() {
    let seen = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&seen);
    let looks: Arc<Looks> = Arc::new(move |at: &PathBuf, _: &str| {
        if at.ends_with("gone") {
            counted.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(LONG);
        }
        true
    });
    let looking = Looking::default();
    for _ in 0..5 {
        let folders = vec![folder("gone"), folder("here")];
        let asked = names(&["ffmpeg"]);
        let here = there(folders, &asked, Arc::clone(&looks), &looking, LONG, &|| {
            false
        });
        assert_eq!(here.unwrap().len(), 1);
    }
    assert!(seen.load(Ordering::SeqCst) <= 1);
}

#[test]
fn one_found_before_its_folder_goes_silent_is_said() {
    let looks = |_: &PathBuf, name: &str| {
        if name != "ffmpeg" {
            std::thread::sleep(LONG);
        }
        true
    };
    let asked = names(&["ffmpeg", "yt-dlp"]);
    let within = Duration::from_millis(500);
    let looking = Looking::default();
    let here = there(
        vec![folder("slow")],
        &asked,
        Arc::new(looks),
        &looking,
        within,
        &|| false,
    );
    assert_eq!(here.unwrap(), ["ffmpeg".to_owned()].into());
}
