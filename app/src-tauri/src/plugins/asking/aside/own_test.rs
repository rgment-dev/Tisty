use serde_json::{Value, json};
use std::path::Path;
use tisty_core::api::syncing::pieces::Kind;

use super::super::tests::{Desk, TOKEN};
use super::*;

const NOTES: &str = "\u{feff}head\r\nexport A=1\r\nexport B=2\r\ntail";
const LINE: (Kind, &str, &str) = (Kind::Line, "export", "export A=1");

fn yes(_: &Path) -> bool {
    true
}

fn taken(text: &str) -> (Desk, String) {
    let desk = Desk::new();
    desk.put("a.md", text);
    let id = desk.takes("a.md", LINE);
    (desk, id)
}

fn print_of(looked: &Looked) -> String {
    match looked {
        Looked::Ask { print, .. } => print.clone(),
        Looked::Settled => panic!("nothing asked"),
    }
}

fn looks(desk: &Desk, id: &str) -> Result<Option<Looked>, Refused> {
    look(&desk.paths(), &desk.room.book, id, &yes).map(|one| one.map(|(_, _, looked)| looked))
}

fn gives(desk: &Desk, id: &str, print: &str) -> Result<(), String> {
    back(&desk.paths(), &desk.room.book, (id, print), &yes).map_err(|why| why.code.to_string())
}

fn record(desk: &Desk, id: &str) -> Option<Vec<u8>> {
    std::fs::read(desk.paths().asides().join(format!("{id}.json"))).ok()
}

/// As Tisty leaves one when it is cut before its file is written.
fn cut(desk: &Desk, id: &str) -> Vec<u8> {
    let at = desk.paths().asides().join(format!("{id}.json"));
    let mut one: Value = serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
    one["out"] = false.into();
    std::fs::write(&at, one.to_string()).unwrap();
    std::fs::read(&at).unwrap()
}

#[test]
fn each_plugin_has_its_own_and_those_of_the_ones_gone_are_apart() {
    let (desk, id) = taken(NOTES);
    let paths = desk.paths();
    let installed = [desk.record.clone()];
    let here = of(&paths, &installed, Some(&desk.record.id)).unwrap();
    assert_eq!(here.iter().map(|one| &one.aside).collect::<Vec<_>>(), [&id]);
    assert_eq!(of(&paths, &installed, None).unwrap(), []);
    assert_eq!(of(&paths, &installed, Some("two.example")).unwrap(), []);

    assert_eq!(of(&paths, &[], Some(&desk.record.id)).unwrap(), []);
    assert_eq!(of(&paths, &[], None).unwrap(), here);

    let mut loose = desk.record.clone();
    loose.provenance = tisty_plugin::trust::Provenance::Loose;
    let installed = [loose];
    assert_eq!(of(&paths, &installed, Some(&desk.record.id)).unwrap(), []);
    assert_eq!(of(&paths, &installed, None).unwrap(), here);
}

#[test]
fn the_person_sees_the_words_covered_under_the_names_the_window_reads() {
    let desk = Desk::new();
    let was = format!("export API_TOKEN={TOKEN}\ntail\n");
    desk.put("a.md", &was);
    let shown = desk.shown("a.md", &was);
    let says = shown.lines().next().unwrap().to_owned();
    let id = desk.takes("a.md", (Kind::Line, "export", &says));
    let all = of(
        &desk.paths(),
        std::slice::from_ref(&desk.record),
        Some(&desk.record.id),
    )
    .unwrap();
    let told = serde_json::to_value(&all[0]).unwrap();
    let mut names: Vec<&String> = told.as_object().unwrap().keys().collect();
    names.sort();
    assert_eq!(names, ["aside", "asideAt", "at", "plugin", "says"]);
    assert_eq!(
        (&told["aside"], &told["plugin"], &told["says"]),
        (&json!(id), &json!(desk.record.id), &json!(says))
    );
    assert!(!told.to_string().contains(TOKEN), "{told}");

    let looked = looks(&desk, &id).unwrap().unwrap();
    let looked = serde_json::to_string(&looked).unwrap();
    assert!(!looked.contains(TOKEN), "{looked}");
}

#[test]
fn a_look_writes_nothing_and_the_yes_puts_it_back_to_the_byte() {
    let (desk, id) = taken(NOTES);
    let without = desk.file("a.md");
    let looked = looks(&desk, &id).unwrap().unwrap();
    assert_eq!(desk.file("a.md"), without);
    assert!(
        matches!(&looked, Looked::Ask { does: "gives", .. }),
        "{looked:?}"
    );
    assert_eq!(gives(&desk, &id, &print_of(&looked)), Ok(()));
    assert_eq!(desk.file("a.md"), NOTES);
    assert_eq!(desk.records(), 0);
    assert_eq!(
        gives(&desk, &id, &print_of(&looked)),
        Err("pieceAway".to_owned())
    );
    assert_eq!(desk.file("a.md"), NOTES);
}

#[test]
fn a_yes_to_another_print_or_to_a_file_changed_meanwhile_writes_nothing() {
    let (desk, id) = taken("one\nexport A=1\ntwo\n");
    let print = print_of(&looks(&desk, &id).unwrap().unwrap());
    let changed = Err("pieceChanged".to_owned());
    assert_eq!(gives(&desk, &id, "other"), changed);
    desk.put("a.md", "one\ntwo\nthree\n");
    assert_eq!(gives(&desk, &id, &print), changed);
    assert_eq!(desk.file("a.md"), "one\ntwo\nthree\n");
    assert_eq!(desk.records(), 1);
}

#[test]
fn a_change_far_from_the_piece_in_a_long_file_stops_the_yes_of_the_person() {
    let filler: String = (0..1_500).map(|nth| format!("line {nth}\n")).collect();
    let (desk, id) = taken(&format!("{filler}export A=1\n{filler}"));
    let print = print_of(&looks(&desk, &id).unwrap().unwrap());
    let theirs = desk.file("a.md").replacen("line 3\n", "line three\n", 1);
    desk.put("a.md", &theirs);
    let told = gives(&desk, &id, &print);
    let now = desk.file("a.md");
    let back = theirs.replacen("line 1499\nline 0\n", "line 1499\nexport A=1\nline 0\n", 1);
    assert!(now == theirs || now == back, "a byte was lost or moved");
    assert_eq!(
        (told, now == theirs),
        (Err("pieceChanged".to_owned()), true)
    );
}

#[test]
fn a_file_that_changed_takes_it_elsewhere_and_says_so() {
    let (desk, id) = taken(NOTES);
    desk.put("a.md", "all new\n");
    let looked = looks(&desk, &id).unwrap().unwrap();
    assert!(
        matches!(
            &looked,
            Looked::Ask {
                does: "givesElsewhere",
                ..
            }
        ),
        "{looked:?}"
    );
    assert_eq!(gives(&desk, &id, &print_of(&looked)), Ok(()));
    assert_eq!(desk.file("a.md"), "all new\nexport A=1\n");
}

#[test]
fn what_the_file_already_says_is_forgotten_with_nothing_asked() {
    let (desk, id) = taken(NOTES);
    desk.put("a.md", NOTES);
    assert_eq!(looks(&desk, &id), Ok(None));
    assert_eq!(desk.records(), 0);
    assert_eq!(desk.file("a.md"), NOTES);
}

#[test]
fn a_failure_to_write_keeps_the_words() {
    let (desk, id) = taken(NOTES);
    let without = desk.file("a.md");
    let print = print_of(&looks(&desk, &id).unwrap().unwrap());
    let before = copies(&desk.paths());
    std::fs::remove_dir_all(&before).unwrap();
    std::fs::write(&before, "not a folder").unwrap();
    assert_eq!(gives(&desk, &id, &print), Err("pieceUnwritten".to_owned()));
    assert_eq!(desk.file("a.md"), without);
    assert!(record(&desk, &id).is_some());
}

#[test]
fn a_place_that_is_gone_keeps_the_words() {
    let (desk, id) = taken(NOTES);
    std::fs::remove_dir_all(&desk.at).unwrap();
    assert_eq!(looks(&desk, &id), Err(Refused::Missing));
    assert!(record(&desk, &id).is_some());
    assert!(!desk.at.exists());
    let all = of(&desk.paths(), &[], None).unwrap();
    assert_eq!(all.len(), 1);
}

#[test]
fn a_place_that_is_asleep_is_never_touched() {
    let (desk, id) = taken(NOTES);
    let asleep = |_: &Path| false;
    let kept = record(&desk, &id);
    let told = look(&desk.paths(), &desk.room.book, &id, &asleep).map(|_| ());
    assert_eq!(told, Err(Refused::NotRunning));
    let told = back(&desk.paths(), &desk.room.book, (&id, "any"), &asleep);
    assert_eq!(told.unwrap_err().code.to_string(), "pieceAway");
    assert_eq!(record(&desk, &id), kept);
}

#[test]
fn an_asleep_place_is_not_read_for_one_cut_halfway_either() {
    let (desk, id) = taken(NOTES);
    let kept = cut(&desk, &id);
    desk.put("a.md", NOTES);
    let told = look(&desk.paths(), &desk.room.book, &id, &|_| false).map(|_| ());
    assert_eq!(told, Err(Refused::NotRunning));
    assert_eq!(record(&desk, &id), Some(kept));
}

#[test]
fn a_file_on_this_computer_is_awake() {
    let desk = Desk::new();
    assert!(awake(&desk.put("a.md", NOTES)));
}
