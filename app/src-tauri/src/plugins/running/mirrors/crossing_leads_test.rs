use std::path::Path;

use super::tests::{Lab, next};
use super::*;
use crate::answers::agents_sync::tests::{doc_of_file, shared_rules_tests};
use crate::plugins::asking::mirrors::leaving::{foreseen, gone};
use crate::plugins::kept::mirrors::list::Looked;

const MEMORY: &str = ".gemini/GEMINI.md";

fn with_a_rule() -> (Lab, String) {
    let mut room = shared_rules_tests::rules_room();
    let file = shared_rules_tests::applied(&mut room, "a.md", "A.\n");
    let doc = doc_of_file(&room, &file).to_string();
    shared_rules_tests::applied(&mut room, "b.md", "B.\n");
    (Lab::of(room), doc)
}

/// Agents takes the files of a rule away through its mirrors.
fn leaves(lab: &Lab, doc: &str) {
    let looked = Looked::of(&lab.session);
    let docs = [doc.parse().unwrap()].into();
    let looks = &|look: Look<'_>| {
        lab.on(look);
        true
    };
    let leaving = foreseen(&looked, &next(), &docs, looks).unwrap().for_good();
    assert!(
        gone(&looked, &next(), &leaving, &|_| true, looks)
            .unwrap()
            .is_empty()
    );
}

fn memory(lab: &Lab) -> String {
    lab.says(MEMORY).unwrap()
}

#[test]
fn a_rule_taken_away_by_its_mirror_takes_its_line_out_of_geminis_file() {
    let (lab, doc) = with_a_rule();
    let was = "- remembered\n@shared-a.md\n@shared-b.md\n";
    assert_eq!(lab.goes(), Crossed::Settled);
    assert!(lab.over());
    lab.mirrors();
    assert_eq!(memory(&lab), was);

    held(&lab.session).drop_doc(&doc).unwrap();
    lab.mirrors();
    assert_eq!(memory(&lab), was, "its file still waits");
    leaves(&lab, &doc);
    lab.mirrors();
    assert_eq!(lab.says(".gemini/shared-a.md"), None);
    assert_eq!(memory(&lab), "- remembered\n@shared-b.md\n");
    lab.old_round();
    lab.mirrors();
    assert_eq!(memory(&lab), "- remembered\n@shared-b.md\n");
    assert_eq!(lab.says(".gemini/shared-b.md").unwrap(), "B.\n");
}

#[test]
fn with_what_is_not_over_or_may_not_write_no_line_moves() {
    for over in [false, true] {
        let (lab, doc) = with_a_rule();
        if over {
            assert_eq!(lab.goes(), Crossed::Settled);
            let mut ledger = lab.ledger();
            ledger.consent(false);
            ledger.keep(lab.paths().data()).unwrap();
        }
        held(&lab.session).drop_doc(&doc).unwrap();
        std::fs::remove_file(Path::new(&lab.home).join(".gemini/shared-a.md")).unwrap();
        let was = lab.files();
        *lab.record.borrow_mut() = match over {
            true => Some(next()),
            false => None,
        };
        lab.with(|one| one.after());
        assert!(lab.files() == was, "{over}");
    }
}
