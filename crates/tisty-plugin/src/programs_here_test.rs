use serde_json::{Value, json};

use super::*;
use crate::install::{Path, choose};
use crate::manifest::{Manifest, read};
use crate::package::Package;
use crate::trust::Provenance;
use crate::update::{Update, update};
use crate::{Admission, admit};

fn said(version: &str, permissions: Value) -> Vec<u8> {
    json!({
        "id": "films", "name": "Films", "version": version, "api": "1.1.0",
        "description": "Trims films.",
        "author": {"name": "Ana", "url": "https://example.com"},
        "repository": "https://example.com/films", "license": "MIT", "tisty": ">=1.0.0",
        "platforms": ["windows", "macos", "linux"],
        "permissions": permissions, "contributes": {},
    })
    .to_string()
    .into_bytes()
}

fn asking(programs: Value) -> Value {
    json!([{ "id": PROGRAMS, "why": "To trim them.", "required": false, "programs": programs }])
}

fn manifest(programs: Value) -> Result<Manifest, Refusal> {
    read(&said("1.0.0", asking(programs)))
}

fn unfitting(id: &str) -> Refusal {
    Refusal::Unfitting {
        id: id.to_owned(),
        field: "programs",
    }
}

fn admitted(version: &str, permissions: Value) -> Admission {
    let files = [
        ("manifest.json".to_owned(), said(version, permissions)),
        ("app.js".to_owned(), b"x".to_vec()),
    ];
    let package = Package::from_contents(files.into()).unwrap();
    admit(&package, Provenance::Listed).unwrap()
}

fn installed(programs: Value) -> Installed {
    let admission = admitted("1.0.0", asking(programs));
    choose(&admission, Path::All, true, &[]).unwrap().unwrap()
}

#[test]
fn the_names_are_kept_in_order_and_given_back() {
    let read = manifest(json!(["yt-dlp", "ffmpeg", "g++", "python3.12"])).unwrap();
    let kept = ["ffmpeg", "g++", "python3.12", "yt-dlp"].map(str::to_owned);
    assert_eq!(read.permissions[0].reach, Reach::Hosts(kept.to_vec()));
    let record = installed(json!(["yt-dlp", "ffmpeg"]));
    assert_eq!(given(&record), ["ffmpeg", "yt-dlp"].into());
}

#[test]
fn a_name_that_is_not_bare_or_comes_twice_is_refused_whole() {
    let many: Vec<String> = (0..=MOST).map(|n| format!("p{n}")).collect();
    for wrong in [
        json!([]),
        json!(many),
        json!(["ffmpeg", "ffmpeg"]),
        json!(["ffmpeg", "FFmpeg"]),
        json!([""]),
        json!(["."]),
        json!([".."]),
        json!(["ffmpeg."]),
        json!(["-rf"]),
        json!(["bin/ffmpeg"]),
        json!(["..\\ffmpeg"]),
        json!(["C:ffmpeg"]),
        json!(["two words"]),
        json!(["*"]),
        json!(["$HOME"]),
        json!(["ñu"]),
        json!(["a".repeat(LONGEST + 1)]),
    ] {
        assert_eq!(
            manifest(wrong.clone()).unwrap_err(),
            unfitting(PROGRAMS),
            "{wrong}"
        );
    }
    assert!(manifest(json!(["a".repeat(LONGEST)])).is_ok());
}

#[test]
fn the_permission_says_which_and_no_other_takes_them() {
    let bare = json!([{ "id": PROGRAMS, "why": "To trim them.", "required": false }]);
    assert_eq!(read(&said("1.0.0", bare)).unwrap_err(), unfitting(PROGRAMS));
    let other = json!([{
        "id": "store.own", "why": "It needs it.", "required": false, "programs": ["ffmpeg"],
    }]);
    assert_eq!(
        read(&said("1.0.0", other)).unwrap_err(),
        unfitting("store.own")
    );
}

#[test]
fn a_version_that_names_one_more_asks_again_and_gets_it_only_with_a_yes() {
    let was = installed(json!(["ffmpeg"]));
    let more = admitted("1.1.0", asking(json!(["ffmpeg", "yt-dlp"])));
    let Update::Paused(paused) = update(&was, &more).unwrap() else {
        panic!("it went on without asking");
    };
    assert_eq!(paused.asks.len(), 1);
    assert_eq!(paused.asks[0].id, PROGRAMS);
    assert!(!given(&paused.record).contains("yt-dlp"));

    let was = installed(json!(["ffmpeg", "yt-dlp"]));
    let fewer = admitted("1.1.0", asking(json!(["ffmpeg"])));
    let Update::Ready(record) = update(&was, &fewer).unwrap() else {
        panic!("it asked for less");
    };
    assert_eq!(given(&record), ["ffmpeg"].into());
}

#[test]
fn taken_away_it_names_none() {
    let mut record = installed(json!(["ffmpeg"]));
    record.granted.clear();
    assert!(given(&record).is_empty());
}
