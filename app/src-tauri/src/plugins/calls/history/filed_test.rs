use std::path::PathBuf;

use tisty_core::api::sharing::veiled::{Hides, Seal, veiled};
use tisty_plugin::calls::history::LineChange;

use super::super::compared::{Side, differences};
use super::*;

struct Lab {
    folder: tempfile::TempDir,
    away: Option<Refused>,
}

fn words(bytes: &[u8]) -> Result<Told, Refused> {
    let says = String::from_utf8(bytes.to_vec()).map_err(|_| Refused::Unfit)?;
    let shown = veiled(&says, Hides::Known, &Seal::new([7; 32], "rules"));
    Ok(Told {
        print: linked::printed(bytes),
        covered: shown.text,
        veiled: u32::try_from(shown.found.len()).unwrap(),
    })
}

impl Lab {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            away: None,
        }
    }

    fn at(&self) -> PathBuf {
        self.folder.path().join("AGENTS.md")
    }

    fn home(&self) -> PathBuf {
        self.folder.path().join("mirrors")
    }

    fn writes(&self, says: &str) {
        linked::write_over(&self.home(), &self.at(), says.as_bytes(), None).unwrap();
    }

    fn on<T>(&self, does: impl FnOnce(&Filed<'_>) -> T) -> T {
        does(&Filed {
            home: &self.home(),
            at: &self.at(),
            place: "agents",
            file: Some("AGENTS.md"),
            words: &words,
            given: &|_| true,
            knows: true,
            called: &|n, _| n.to_string(),
            away: self.away,
            says: &|| linked::on_disk(&self.at()).map_err(|_| Refused::Failed),
        })
    }

    fn names(&self) -> Vec<String> {
        let all = self.on(|file| file.listed(None)).unwrap();
        all.items.iter().map(|one| version(&one.of)).collect()
    }
}

fn version(of: &Thing) -> String {
    let said = serde_json::to_value(of).unwrap();
    assert_eq!(said["place"], "agents");
    assert_eq!(said["file"], "AGENTS.md");
    said["version"].as_str().unwrap().to_owned()
}

#[test]
fn each_time_tisty_wrote_over_a_file_is_a_version_with_the_latest_first() {
    let lab = Lab::new();
    assert!(lab.names().is_empty());
    for says in ["one\n", "two\n", "three\n"] {
        lab.writes(says);
    }

    assert_eq!(lab.names(), ["2", "1"]);
    assert_eq!(lab.on(|file| file.then("1")).unwrap().covered, "one\n");
    assert_eq!(lab.on(|file| file.now()).unwrap().covered, "three\n");
    for none in ["3", "0", "01", "x", ""] {
        let said = lab.on(|file| file.then(none)).err().unwrap();
        assert_eq!(said.why, Refused::Missing, "{none}");
    }
}

#[test]
fn a_place_that_does_not_open_gives_the_copies_there_are_and_says_why_with_none() {
    let mut lab = Lab::new();
    lab.away = Some(Refused::NotRunning);
    let said = lab.on(|file| file.listed(None)).unwrap_err();
    assert_eq!(said.why, Refused::NotRunning);

    lab.writes("one\n");
    lab.writes("two\n");
    assert_eq!(lab.names(), ["1"]);
}

const ONE_KEY: &str = "ghp_1234567890abcdefghijklmnopqrstuvwx";
const OTHER_KEY: &str = "ghp_zyxwvutsrqponmlkjihgfedcba09876543";

fn holding(key: &str) -> Side {
    Side::File(words(format!("uno\ntoken: {key}\ndos\n").as_bytes()).unwrap())
}

#[test]
fn nothing_two_copies_hide_is_told_nor_whether_it_is_the_same() {
    let one = differences(holding(ONE_KEY), holding(ONE_KEY), 0).unwrap();
    let other = differences(holding(ONE_KEY), holding(OTHER_KEY), 0).unwrap();

    let said = serde_json::to_string(&other).unwrap();
    assert_eq!(serde_json::to_string(&one).unwrap(), said);
    assert_eq!(other.veiled, 1);
    assert!(!said.contains("ghp_"), "{said}");
}

#[test]
fn a_key_of_many_lines_stays_covered_with_all_that_comes_after_it() {
    let dashes = "-".repeat(5);
    let key = format!(
        "{dashes}BEGIN PRIVATE KEY{dashes}\n{}\n{}\nQ2de\n{dashes}END PRIVATE KEY{dashes}\n",
        "MIIEvQIBADANBgkq".repeat(4),
        "hkiG9w0BAQEFAASC".repeat(4),
    );
    let was = || Side::File(words(format!("uno\n{key}dos\n").as_bytes()).unwrap());
    let now = format!("uno\n{key}dos\npassword: {ONE_KEY}\n");
    let now = Side::File(words(now.as_bytes()).unwrap());

    for told in [differences(was(), was(), 0), differences(was(), now, 0)] {
        let said = serde_json::to_string(&told.unwrap()).unwrap();
        for hidden in ["MIIEvQ", "hkiG9w", "Q2de", "ghp_"] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
        assert!(said.contains("dos"), "{said}");
    }
}

#[test]
fn one_more_key_above_leaves_the_ones_below_as_they_were() {
    let below = format!("uno\ntoken: {ONE_KEY}\n");
    let was = Side::File(words(below.as_bytes()).unwrap());
    let now = Side::File(words(format!("other: {OTHER_KEY}\n{below}").as_bytes()).unwrap());

    let told = differences(was, now, 0).unwrap();

    let changes: Vec<_> = told.items.iter().map(|one| one.change).collect();
    assert_eq!(changes, [LineChange::Added, LineChange::Same]);
    assert_eq!(told.veiled, 2);
}

#[test]
fn neither_words_brought_nor_a_document_tell_whether_a_key_was_guessed() {
    let guesses: [fn(&str) -> Side; 3] = [
        |key| holding(key),
        |key| Side::Loose(format!("uno\ntoken: {key}\ndos\n")),
        |key| Side::Kept(format!("uno\ntoken: {key}\ndos\n")),
    ];
    for guess in guesses {
        let changes = |key| {
            let told = differences(guess(key), holding(ONE_KEY), 0).unwrap();
            let said: Vec<_> = told.items.iter().map(|one| one.change).collect();
            said
        };
        assert_eq!(changes(ONE_KEY), changes(OTHER_KEY));
    }
}

#[test]
fn a_document_and_a_file_that_say_the_same_differ_in_nothing_though_they_hide_a_key() {
    for says in ["uno\ntoken: KEY\ndos\n", "a = \"KEY\"\n", "KEY\n"] {
        let says = says.replace("KEY", ONE_KEY);
        let file = Side::File(words(says.as_bytes()).unwrap());
        let told = differences(Side::Kept(says.clone()), file, 0).unwrap();

        let changes: Vec<_> = told.items.iter().map(|one| one.change).collect();
        assert_eq!(changes, [LineChange::Same], "{told:?}");
        assert_eq!(told.veiled, 1, "{told:?}");
    }
}

#[test]
fn a_document_that_holds_a_mark_reads_as_the_same_words_brought() {
    let marked = words(format!("uno\ntoken: {ONE_KEY}\n").as_bytes()).unwrap();
    let doc = Side::Kept(marked.covered.clone());

    let told = differences(doc, Side::Loose(marked.covered), 0).unwrap();

    let changes: Vec<_> = told.items.iter().map(|one| one.change).collect();
    assert_eq!(changes, [LineChange::Same]);
}
