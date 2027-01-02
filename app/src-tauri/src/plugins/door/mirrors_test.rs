use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::plugins::door::pass::testing::pass;
use crate::plugins::kept::approved::Approved;

const OUT: &str = "mirror.out";

fn holding(granted: &[Value]) -> Installed {
    let record = json!({
        "id": "mirrors", "name": "Mirrors", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": granted, "granted": granted,
    });
    Installed::read(record.to_string().as_bytes()).unwrap()
}

fn all(id: &str) -> Value {
    json!({ "id": id, "required": false, "reach": "everything" })
}

fn within(id: &str, folder: FolderId) -> Value {
    json!({ "id": id, "required": false, "reach": { "folder": folder.to_string() } })
}

fn doc_in(folder: FolderId) -> Kept {
    let kept = json!({
        "id": ulid::Ulid::generate().to_string(), "file": "dev_a-1", "order": "a0",
        "folder": folder.to_string(),
    });
    serde_json::from_value(kept).unwrap()
}

#[test]
fn a_call_and_the_plugin_as_it_stands_are_told_the_same() {
    let (near, far) = (ulid::Ulid::generate(), ulid::Ulid::generate());
    let state = State::default();
    let (here, there) = (doc_in(near), doc_in(far));
    let all_told = |who: &dyn Mirrored| {
        let of = |kept: &Kept| {
            [
                who.reaches(&state, kept, OUT),
                who.still_reaches(&state, kept, OUT),
                who.knows_of(&state, kept),
                who.goes_on_with(&state, kept),
            ]
        };
        (
            of(&here),
            of(&there),
            who.brings_to(&state, Lands::default()),
        )
    };
    let narrow = holding(&[all(OUT), within(DOCS, near)]);
    let wide = holding(&[all(OUT), all(BACK)]);
    for (record, told) in [
        (&narrow, ([true, true, true, false], [false; 4], false)),
        (&wide, ([true; 4], [true; 4], true)),
    ] {
        assert_eq!(all_told(&StandsNow::of(record)), told);
        assert_eq!(all_told(&pass(record, "mirror.list")), told);
    }
}

#[test]
fn a_call_ends_with_what_it_leaned_on_to_reach_a_document_of_a_mirror() {
    let kept = doc_in(ulid::Ulid::generate());
    let asked = pass(
        &holding(&[all(OUT), all(DOCS), all(LOCKED), all(BACK)]),
        "mirror.list",
    );
    assert!(asked.still_reaches(&State::default(), &kept, OUT));
    let stands = |granted: &[Value]| {
        let approved = Approved::default();
        assert!(approved.open(holding(granted)));
        asked.stands(&approved)
    };
    assert!(stands(&[all(OUT), all(DOCS), all(LOCKED)]));
    for taken in [OUT, DOCS, LOCKED] {
        let left = [OUT, DOCS, LOCKED].into_iter().filter(|one| *one != taken);
        assert!(!stands(&left.map(all).collect::<Vec<_>>()), "{taken}");
    }
}

fn saying(what: &str, under: &Path, into: &mut Vec<PathBuf>) {
    for one in std::fs::read_dir(under).unwrap().flatten() {
        let at = one.path();
        if at.is_dir() {
            saying(what, &at, into);
        } else if !at.to_string_lossy().ends_with("_test.rs")
            && std::fs::read_to_string(&at).is_ok_and(|code| code.contains(what))
        {
            into.push(at);
        }
    }
}

// A call goes by its pass: only the round, the window and who looks at every plugin's mirrors read one as it stands.
#[test]
fn a_plugin_is_read_as_it_stands_only_where_there_may_be_no_call() {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
    let mut all = Vec::new();
    saying("StandsNow::of", root, &mut all);
    saying("as_it_stands", root, &mut all);
    assert!(!all.is_empty());
    let of_the_window = ["answers/agents_drop_mirrored.rs", "plugins/running/bars.rs"];
    let of_mirrors = ["kept", "asking", "door"].map(|one| format!("plugins/{one}/mirrors"));
    let of_calls = ["dropping.rs", "list.rs", "naming.rs"];
    for at in all {
        let at = at.strip_prefix(root).unwrap();
        let round = at.starts_with("plugins/running/mirrors");
        let door = at == Path::new("plugins/door/mirrors.rs");
        let window = of_the_window.iter().any(|one| at == Path::new(one));
        let may = round || door || window || of_mirrors.iter().any(|one| at.starts_with(one));
        assert!(
            may && !of_calls.iter().any(|one| at.ends_with(one)),
            "{at:?}"
        );
    }
}

// What judges the others is handed on, and only who looks at them all takes it.
#[test]
fn only_who_looks_at_the_others_takes_what_judges_them() {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
    let mut all = Vec::new();
    saying(".judging()", root, &mut all);
    let all: Vec<_> = all
        .iter()
        .map(|at| at.strip_prefix(root).unwrap())
        .collect();
    assert_eq!(all, [Path::new("plugins/kept/mirrors/here.rs")]);
}
