use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use super::*;
use crate::linked::tests::linked_folder;
use crate::veiled::{Hides, Seal, veiled};

const TOKEN: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";
const WORD: &str = "Tr0ub4dor3xK";

fn seal() -> Seal {
    Seal::new([7; 32], "place/log.jsonl")
}

fn at(by: &str) -> Cut {
    Cut::At(by.into())
}

// A time of its own for every writing, so the stamp always differs.
fn later() -> SystemTime {
    static TURN: AtomicU64 = AtomicU64::new(1);
    SystemTime::now() + Duration::from_secs(TURN.fetch_add(10, Ordering::Relaxed))
}

fn dated(at: &Path, when: SystemTime) {
    let file = File::options().write(true).open(at).unwrap();
    file.set_modified(when).unwrap();
}

struct Place {
    root: tempfile::TempDir,
    hides: Hides,
}

impl Place {
    fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
            hides: Hides::Known,
        }
    }

    fn file(&self) -> PathBuf {
        self.root.path().join("log.jsonl")
    }

    fn put(&self, bytes: impl AsRef<[u8]>) {
        std::fs::write(self.file(), bytes).unwrap();
        dated(&self.file(), later());
    }

    fn begin_at(
        &self,
        file: &Path,
        cut: &Cut,
        settled: bool,
        mark: Option<&Mark>,
    ) -> Result<Option<Reading>, Why> {
        let look = Look {
            root: self.root.path(),
            at: file,
            cut,
            settled,
            hides: self.hides,
            seal: seal(),
        };
        Reading::begin(look, mark)
    }

    fn read(
        &self,
        cut: &Cut,
        settled: bool,
        mark: Option<&Mark>,
    ) -> Result<Option<(Since, Vec<Part>)>, Why> {
        let Some(mut reading) = self.begin_at(&self.file(), cut, settled, mark)? else {
            return Ok(None);
        };
        let mut parts = Vec::new();
        while let Some(part) = reading.part()? {
            assert!(part.text.len() <= LONGEST_PART, "{}", part.text.len());
            parts.push(part);
        }
        Ok(Some((reading.since(), parts)))
    }
}

/// What whoever takes the parts holds after each reading.
#[derive(Default)]
struct Kept {
    text: String,
    veiled: usize,
    mark: Option<Mark>,
}

impl Kept {
    fn take(&mut self, place: &Place, cut: &Cut, settled: bool) -> Option<Since> {
        let read = place.read(cut, settled, self.mark.as_ref()).unwrap();
        let (since, parts) = read?;
        if since != Since::More {
            self.text.clear();
            self.veiled = 0;
        }
        // A line given before its end was written comes without it.
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        for part in parts {
            self.text.push_str(&part.text);
            self.veiled += part.veiled;
            self.mark = Some(part.mark);
        }
        Some(since)
    }

    fn says(&self, whole: &str, hides: Hides) {
        let said = veiled(whole, hides, &seal());
        assert_eq!(self.text, said.text, "of {whole:?}");
        assert_eq!(self.veiled, said.found.len(), "of {whole:?}");
    }
}

fn once(cut: &Cut, settled: bool, bytes: &[u8]) -> Result<Option<String>, Why> {
    let place = Place::new();
    place.put(bytes);
    let read = place.read(cut, settled, None)?;
    Ok(read.map(|(_, parts)| parts.into_iter().map(|one| one.text).collect()))
}

fn whole(text: &str) -> String {
    veiled(text, Hides::Known, &seal()).text
}

fn dashed(said: &str) -> String {
    let dashes = "-".repeat(5);
    format!("{dashes}{said}{dashes}")
}

fn row() -> String {
    format!("{}Qz09+/=a", "MIIEvQIB".repeat(8))
}

// Each with secrets that take more than one line to tell.
fn spanning() -> Vec<String> {
    let begin = dashed("BEGIN PRIVATE KEY");
    let end = dashed("END PRIVATE KEY");
    let row = row();
    vec![
        format!("before\n{begin}\n{row}\n{row}\n{row}\n{end}\nafter\n"),
        format!("a: 1\npassword: |\n  {WORD}\n  h4nsel4ndGretel\nnext: {TOKEN}\n"),
        format!("x\npassword = \"\"\"\n{WORD}\nmore of it\n\"\"\"\nnext = 1\n"),
        format!(
            "| user | password |\n|---|---|\n| me | {WORD} |\n| you | h4nsel4ndGretel |\n\nend\n"
        ),
        format!("curl https://example.com \\\n  -u admin:{WORD} \\\n  --go\nend {TOKEN}\n"),
        format!("export DB_PASSWORD=\"abc123\n{WORD}\"\nend\n"),
        format!("password:\n\n  {WORD}\nend\n"),
    ]
}

const GONE: [&str; 6] = [
    WORD,
    "h4nsel4ndGretel",
    "FAKEsecret",
    "MIIEvQ",
    "more of it",
    "abc123",
];

fn nothing_uncovered(text: &str) {
    for gone in GONE {
        assert!(!text.contains(gone), "{gone} in {text:?}");
    }
}

#[test]
fn a_file_of_lines_comes_once_with_its_secrets_covered() {
    for text in [
        format!("one\ntwo {TOKEN}\nthree\n"),
        format!("one\r\ntwo PASSWORD={WORD}\r\nthree\r\n"),
        "canción niño 🦀\n日本語のテキスト\n".to_owned(),
        "\n\n  \n\r\n".to_owned(),
    ] {
        let place = Place::new();
        place.put(&text);
        let mut kept = Kept::default();

        assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::First));
        kept.says(&text, Hides::Known);
        assert_eq!(kept.take(&place, &Cut::Lines, false), None);
        assert_eq!(kept.take(&place, &Cut::Lines, true), None);
    }
}

#[test]
fn the_mark_a_program_opens_a_file_with_is_left_out() {
    for cut in [Cut::Lines, Cut::Nowhere, at("%")] {
        let said = once(&cut, true, "\u{feff}one\n%\ntwo\n".as_bytes());

        assert_eq!(said, Ok(Some("one\n%\ntwo\n".into())), "{cut:?}");
    }
}

#[test]
fn an_empty_file_has_nothing_to_give() {
    for cut in [Cut::Lines, Cut::Nowhere, at("%")] {
        for settled in [false, true] {
            assert_eq!(once(&cut, settled, b""), Ok(None));
        }
    }
}

#[test]
fn a_last_line_nobody_closed_waits_until_it_is_said_to_be_settled() {
    let place = Place::new();
    place.put("one\ntwo ñandú");
    let mut kept = Kept::default();

    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::First));
    assert_eq!(kept.text, "one\n");
    assert_eq!(kept.take(&place, &Cut::Lines, false), None);
    assert_eq!(kept.take(&place, &Cut::Lines, true), Some(Since::More));
    assert_eq!(kept.text, "one\ntwo ñandú");
    assert_eq!(kept.take(&place, &Cut::Lines, true), None);
}

#[test]
fn a_line_given_and_closed_later_by_its_end_alone_is_not_given_again() {
    for end in ["\n", "\r\n"] {
        let place = Place::new();
        place.put("one\ntwo");
        let mut kept = Kept::default();
        kept.take(&place, &Cut::Lines, true);

        place.put(format!("one\ntwo{end}"));
        assert_eq!(kept.take(&place, &Cut::Lines, false), None, "{end:?}");

        place.put(format!("one\ntwo{end}three\n"));
        assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::More));
        assert_eq!(kept.text, "one\ntwo\nthree\n");
    }
}

#[test]
fn a_line_given_that_grew_comes_again() {
    let place = Place::new();
    place.put("one\ntwo");
    let mut kept = Kept::default();
    kept.take(&place, &Cut::Lines, true);

    place.put("one\ntwo and a half\n");

    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::Again));
    assert_eq!(kept.text, "one\ntwo and a half\n");
}

#[test]
fn a_line_given_that_grew_and_has_more_after_it_loses_none_of_it() {
    let place = Place::new();
    place.put("one\ntwo");
    let mut kept = Kept::default();
    kept.take(&place, &Cut::Lines, true);

    place.put("one\ntwo and a half\nthree\n");
    kept.take(&place, &Cut::Lines, false);

    assert_eq!(kept.text, "one\ntwo and a half\nthree\n");
}

#[test]
fn a_line_given_that_grew_or_changed_without_being_closed_comes_again_when_settled() {
    for now in ["one\ntwo and", "one\ntwx", "one\ntw"] {
        let place = Place::new();
        place.put("one\ntwo");
        let mut kept = Kept::default();
        kept.take(&place, &Cut::Lines, true);

        place.put(now);

        assert_eq!(kept.take(&place, &Cut::Lines, true), Some(Since::Again));
        assert_eq!(kept.text, now);
    }
}

#[test]
fn what_is_written_after_comes_alone_by_one_line_by_many_and_by_half_of_one() {
    let place = Place::new();
    let mut text = format!("one {TOKEN}\n");
    place.put(&text);
    let mut kept = Kept::default();
    kept.take(&place, &Cut::Lines, false);

    for more in [
        format!("two PASSWORD={WORD}\n"),
        format!("three\nfour {TOKEN}\nfive\n"),
    ] {
        text.push_str(&more);
        place.put(&text);
        let before = kept.text.len();
        assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::More));
        assert!(!kept.text[before..].contains("one"));
        kept.says(&text, Hides::Known);
    }

    text.push_str("half a li");
    place.put(&text);
    assert_eq!(kept.take(&place, &Cut::Lines, false), None);
    text.push_str("ne\n");
    place.put(&text);
    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::More));
    kept.says(&text, Hides::Known);
}

#[test]
fn a_file_cut_nowhere_waits_until_settled_and_comes_whole_again_when_it_grows() {
    let place = Place::new();
    let text = format!("{{\n  \"password\": \"{WORD}\"\n}}\n");
    place.put(&text);
    let mut kept = Kept::default();

    assert_eq!(kept.take(&place, &Cut::Nowhere, false), None);
    assert_eq!(kept.take(&place, &Cut::Nowhere, true), Some(Since::First));
    kept.says(&text, Hides::Known);
    assert_eq!(kept.take(&place, &Cut::Nowhere, true), None);

    let grown = format!("{text}[]\n");
    place.put(&grown);
    assert_eq!(kept.take(&place, &Cut::Nowhere, true), Some(Since::Again));
    kept.says(&grown, Hides::Known);
}

#[test]
fn only_a_line_that_says_only_the_separator_cuts() {
    let cut = at("%");
    let place = Place::new();
    place.put("first\n%  \t\nsecond % not\n  %\n%% \nstill second\n%\r\nthird\n");
    let mut kept = Kept::default();

    kept.take(&place, &cut, false);

    assert_eq!(
        kept.text,
        "first\n%  \t\nsecond % not\n  %\n%% \nstill second\n%\r\n"
    );
    assert_eq!(kept.take(&place, &cut, true), Some(Since::More));
    assert!(kept.text.ends_with("%\r\nthird\n"));
}

#[test]
fn a_block_given_and_closed_later_by_the_separator_alone_is_not_given_again() {
    let cut = at("%");
    let place = Place::new();
    place.put("first\n%\nsecond\n");
    let mut kept = Kept::default();
    kept.take(&place, &cut, true);

    place.put("first\n%\nsecond\n%\n");
    assert_eq!(kept.take(&place, &cut, false), None);

    place.put("first\n%\nsecond\n%\nthird\n%\n");
    let read = place
        .read(&cut, false, kept.mark.as_ref())
        .unwrap()
        .unwrap();
    assert_eq!(read.0, Since::More);
    assert_eq!(read.1[0].text, "third\n%\n");
}

#[test]
fn a_block_given_that_got_more_lines_comes_again() {
    let cut = at("%");
    let place = Place::new();
    place.put("first\n%\nsecond\n");
    let mut kept = Kept::default();
    kept.take(&place, &cut, true);

    place.put("first\n%\nsecond\nand more\n%\n");

    assert_eq!(kept.take(&place, &cut, false), Some(Since::Again));
    assert_eq!(kept.text, "first\n%\nsecond\nand more\n%\n");
}

#[test]
fn half_a_letter_waits_while_the_file_is_written() {
    let place = Place::new();
    let all = "one\naño\n".as_bytes();
    let half = all.len() - 3;
    place.put(&all[..half]);
    let mut kept = Kept::default();

    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::First));
    assert_eq!(kept.text, "one\n");
    assert_eq!(
        place.read(&Cut::Lines, true, kept.mark.as_ref()).err(),
        Some(Why::NotText)
    );

    place.put(all);
    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::More));
    assert_eq!(kept.text, "one\naño\n");
}

#[test]
fn what_is_not_text_is_said_to_be_so() {
    let wide = |order: fn(u16) -> [u8; 2]| -> Vec<u8> {
        "\u{feff}one\ntwo\n"
            .encode_utf16()
            .flat_map(order)
            .collect()
    };
    for bytes in [
        b"one\n\xff\xfe two\n".to_vec(),
        b"one\0two\n".to_vec(),
        b"caf\xe9\n".to_vec(),
        wide(u16::to_le_bytes),
        wide(u16::to_be_bytes),
    ] {
        for cut in [Cut::Lines, Cut::Nowhere, at("%")] {
            assert_eq!(once(&cut, true, &bytes), Err(Why::NotText), "{bytes:?}");
        }
    }
}

fn filler(many: usize) -> String {
    let line = format!("{}\n", "plain words of a log ".repeat(50));
    let mut text = line.repeat(many / line.len());
    let left = many - text.len();
    if left > 0 {
        text.push_str(&"a ".repeat(left)[..left - 1]);
        text.push('\n');
    }
    text
}

#[test]
fn a_long_file_comes_in_parts_cut_at_line_ends_and_goes_on_from_any_of_them() {
    let place = Place::new();
    let text = format!(
        "{}{TOKEN}\n{}PASSWORD={WORD}\n{}{TOKEN}\n",
        filler(800_000),
        filler(900_000),
        filler(700_000)
    );
    place.put(&text);

    let (since, parts) = place.read(&Cut::Lines, false, None).unwrap().unwrap();

    assert_eq!(since, Since::First);
    assert!(parts.len() >= 3, "{}", parts.len());
    assert!(parts.iter().all(|one| one.text.ends_with('\n')));
    let said: String = parts.iter().map(|one| one.text.as_str()).collect();
    assert!(said == whole(&text));
    assert_eq!(parts.iter().map(|one| one.veiled).sum::<usize>(), 3);

    let (since, rest) = place
        .read(&Cut::Lines, false, Some(&parts[1].mark))
        .unwrap()
        .unwrap();
    assert_eq!(since, Since::More);
    assert!(rest == parts[2..]);

    let last = &parts.last().unwrap().mark;
    assert!(
        place
            .read(&Cut::Lines, false, Some(last))
            .unwrap()
            .is_none()
    );
}

#[test]
fn what_lies_between_two_separators_is_never_split_between_parts() {
    let cut = at("%");
    let place = Place::new();
    let block = format!("{}%\n", filler(400_000));
    let text = block.repeat(6);
    place.put(&text);

    let (_, parts) = place.read(&cut, false, None).unwrap().unwrap();

    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|one| one.text == block.repeat(2)));
}

#[test]
fn what_cannot_be_cut_and_is_longer_than_a_part_waits() {
    let line = "a".repeat(LONGEST_PART);
    let block = format!("{}%\n", "a word\n".repeat(LONGEST_PART / 7 + 1));
    let marks = format!("PASSWORD={WORD}\n").repeat(LONGEST_PART / 30);
    for (cut, text) in [
        (Cut::Lines, format!("{line}\n")),
        (Cut::Lines, format!("{line}a")),
        (at("%"), block.clone()),
        (Cut::Nowhere, block),
        (Cut::Nowhere, marks),
    ] {
        assert_eq!(
            once(&cut, true, text.as_bytes()),
            Err(Why::TooLong),
            "{cut:?} {}",
            text.len()
        );
    }
    let fits = format!("{}\n", &line[1..]);
    assert_eq!(once(&Cut::Lines, false, fits.as_bytes()), Ok(Some(fits)));
}

#[test]
fn a_secret_over_several_lines_stays_covered_however_the_sessions_fall() {
    for hides in [Hides::Known, Hides::Every] {
        for text in spanning() {
            let lines: Vec<&str> = text.split_inclusive('\n').collect();
            for first in 1..lines.len() {
                for settled in [false, true] {
                    let mut place = Place::new();
                    place.hides = hides;
                    let mut kept = Kept::default();
                    place.put(lines[..first].concat());
                    kept.take(&place, &Cut::Lines, settled);
                    nothing_uncovered(&kept.text);

                    place.put(&text);
                    kept.take(&place, &Cut::Lines, settled);

                    nothing_uncovered(&kept.text);
                    kept.says(&text, hides);
                }
            }
        }
    }
}

#[test]
fn a_file_written_a_byte_at_a_time_says_what_the_whole_does() {
    let text = format!("año {TOKEN}\npassword: |\n  {WORD}\nx: 1\n");
    let place = Place::new();
    let mut kept = Kept::default();
    for end in 1..=text.len() {
        place.put(&text.as_bytes()[..end]);
        kept.take(&place, &Cut::Lines, false);
        nothing_uncovered(&kept.text);
    }
    kept.says(&text, Hides::Known);
}

#[test]
fn a_secret_that_straddles_two_parts_stays_covered() {
    let blocks = spanning();
    let mut open = 0;
    for block in [&blocks[0], &blocks[1], &blocks[3], &blocks[4]] {
        for inside in [1, 2, 3] {
            let lines: Vec<&str> = block.split_inclusive('\n').collect();
            let before = whole(&lines[..=inside].concat()).len();
            let text = format!("{}{block}{}", filler(LONGEST_PART - before), filler(2_000));
            let place = Place::new();
            place.put(&text);

            let (_, parts) = place.read(&Cut::Lines, false, None).unwrap().unwrap();

            assert_eq!(parts.len(), 2);
            open += usize::from(parts[0].mark.rest.is_none());
            let said: String = parts.iter().map(|one| one.text.as_str()).collect();
            nothing_uncovered(&said);
            assert!(said == whole(&text), "{inside} of {block:?}");
            let (since, rest) = place
                .read(&Cut::Lines, false, Some(&parts[0].mark))
                .unwrap()
                .unwrap();
            assert_eq!(since, Since::More);
            assert!(rest == parts[1..], "{inside} of {block:?}");
        }
    }
    assert!(open >= 3, "{open}");
}

#[test]
fn a_file_written_anew_comes_whole_again() {
    let first = "alpha\nbravo\ncharlie\n";
    for now in [
        "Alpha\nbravo\ncharlie\n",
        "alpha\nBravo\ncharlie\n",
        "alpha\nbravo\ncharliE\n",
        "alpha\nbravo\n",
        "zulu\n",
        "alpha\nbravo\ncharliE\ndelta\n",
    ] {
        for cut in [Cut::Lines, at("%")] {
            let place = Place::new();
            place.put(first);
            let mut kept = Kept::default();
            kept.take(&place, &cut, true);

            place.put(now);

            assert_eq!(kept.take(&place, &cut, true), Some(Since::Again), "{now:?}");
            assert_eq!(kept.text, now);
        }
    }
}

#[test]
fn an_emptied_file_takes_nothing_away_and_comes_whole_once_it_says_something() {
    let place = Place::new();
    place.put("alpha\nbravo\n");
    let mut kept = Kept::default();
    kept.take(&place, &Cut::Lines, false);

    place.put("");
    assert_eq!(kept.take(&place, &Cut::Lines, false), None);
    assert_eq!(kept.text, "alpha\nbravo\n");

    place.put("charlie\n");
    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::Again));
    assert_eq!(kept.text, "charlie\n");
}

#[test]
fn a_separator_stuck_to_the_last_words_given_closes_nothing() {
    let place = Place::new();
    let mut kept = Kept::default();
    place.put("alpha");
    kept.take(&place, &at("=="), true);

    place.put("alpha==\nbravo\n==\n");
    assert_eq!(kept.take(&place, &at("=="), false), Some(Since::Again));
    assert_eq!(kept.text, "alpha==\nbravo\n==\n");
}

#[test]
fn a_file_of_the_same_length_and_time_is_not_read_again() {
    let place = Place::new();
    let when = later();
    place.put("alpha\n");
    dated(&place.file(), when);
    let mut kept = Kept::default();
    kept.take(&place, &Cut::Lines, false);

    std::fs::write(place.file(), "bravo\n").unwrap();
    dated(&place.file(), when);
    assert_eq!(kept.take(&place, &Cut::Lines, false), None);

    dated(&place.file(), later());
    assert_eq!(kept.take(&place, &Cut::Lines, false), Some(Since::Again));
    assert_eq!(kept.text, "bravo\n");
}

#[test]
fn a_file_touched_without_changes_gives_nothing() {
    for (cut, settled) in [(Cut::Lines, false), (Cut::Nowhere, true), (at("%"), true)] {
        let place = Place::new();
        place.put("alpha\n%\nbravo\n");
        let mut kept = Kept::default();
        kept.take(&place, &cut, settled);

        dated(&place.file(), later());

        assert_eq!(kept.take(&place, &cut, settled), None, "{cut:?}");
    }
}

#[test]
fn a_cut_changed_between_two_readings_brings_the_file_again() {
    let place = Place::new();
    place.put("alpha\n%\nbravo\n%\n");
    let mut kept = Kept::default();
    kept.take(&place, &Cut::Lines, false);

    for cut in [at("%"), at("--"), Cut::Lines] {
        assert_eq!(kept.take(&place, &cut, true), Some(Since::Again), "{cut:?}");
        assert_eq!(kept.text, "alpha\n%\nbravo\n%\n");
    }
}

#[test]
fn a_mark_holds_none_of_the_words() {
    let place = Place::new();
    place.put(format!(
        "alphaword {TOKEN}\npassword: |\n  {WORD}\nbravoword"
    ));

    for settled in [false, true] {
        let (_, parts) = place.read(&Cut::Lines, settled, None).unwrap().unwrap();
        let said = serde_json::to_string(&parts.last().unwrap().mark).unwrap();
        for word in ["alphaword", "bravoword", "password", WORD, TOKEN] {
            assert!(!said.contains(word), "{said}");
        }
        let back: Mark = serde_json::from_str(&said).unwrap();
        assert_eq!(back, parts.last().unwrap().mark);
    }
}

#[test]
fn a_file_or_a_folder_that_is_not_there_is_said() {
    let place = Place::new();
    let failed = |file: &Path| place.begin_at(file, &Cut::Lines, true, None).err();

    assert_eq!(failed(&place.file()), Some(Why::Gone));
    std::fs::create_dir(place.file()).unwrap();
    assert!(matches!(failed(&place.file()), Some(Why::Fault(_))));

    let nowhere = Place {
        root: tempfile::tempdir().unwrap(),
        hides: Hides::Known,
    };
    let file = nowhere.file();
    std::fs::remove_dir(nowhere.root.path()).unwrap();
    let read = nowhere.read(&Cut::Lines, true, None);
    assert_eq!(read.err(), Some(Why::NoPlace));
    assert!(!file.exists());
}

#[test]
fn a_file_behind_a_linked_folder_is_not_read() {
    let place = Place::new();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("log.jsonl"), "theirs\n").unwrap();
    let linked = place.root.path().join("linked");
    linked_folder(&linked, elsewhere.path());

    let read = place.begin_at(&linked.join("log.jsonl"), &Cut::Lines, true, None);

    assert_eq!(read.err(), Some(Why::Linked));
}

#[test]
fn a_file_larger_than_may_be_read_is_said_to_be_too_big() {
    let place = Place::new();
    let file = File::create(place.file()).unwrap();
    file.set_len(LARGEST + 1).unwrap();
    drop(file);

    let read = place.read(&Cut::Lines, true, None);

    assert_eq!(read.err(), Some(Why::TooBig));
}

#[test]
fn marks_are_kept_read_and_forgotten_each_file_apart() {
    let place = Place::new();
    let home = tempfile::tempdir().unwrap();
    let marks = Marks::of(&home.path().join("marks"));
    let one = place.file();
    let other = place.root.path().join("other.jsonl");
    place.put("alpha\n");
    let (_, parts) = place.read(&Cut::Lines, false, None).unwrap().unwrap();
    let mark = parts[0].mark.clone();

    assert_eq!(marks.read(&one), None);
    marks.forget(&one).unwrap();
    marks.keep(&one, &mark).unwrap();
    assert_eq!(marks.read(&one), Some(mark.clone()));
    assert_eq!(marks.read(&other), None);

    let second = Mark {
        cut: Cut::Nowhere,
        ..mark.clone()
    };
    marks.keep(&other, &second).unwrap();
    assert_eq!(marks.read(&one), Some(mark));
    marks.forget(&one).unwrap();
    assert_eq!(marks.read(&one), None);
    assert_eq!(marks.read(&other), Some(second));

    std::fs::write(named(&home.path().join("marks"), &other), "{\"cut\":").unwrap();
    assert_eq!(marks.read(&other), None);
}

fn one(key: Option<&str>, text: &str, fields: &[(&str, u64)]) -> One {
    One {
        key: key.map(str::to_owned),
        text: text.to_owned(),
        fields: fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), serde_json::json!(value)))
            .collect(),
    }
}

#[test]
fn what_has_one_key_is_put_together_in_the_order_it_came() {
    let parts = vec![
        vec![
            one(Some("a"), "first", &[("n", 1), ("m", 7)]),
            one(Some("b"), "other\n", &[]),
        ],
        vec![one(Some("a"), "second\n", &[("n", 2)])],
        vec![one(Some("a"), "", &[]), one(Some("a"), "third", &[])],
    ];

    assert_eq!(
        joined(parts, 1_000),
        Ok(vec![
            one(Some("a"), "first\nsecond\nthird", &[("n", 2), ("m", 7)]),
            one(Some("b"), "other\n", &[]),
        ])
    );
    let alone = vec![vec![one(None, "x", &[])], vec![one(None, "y", &[])]];
    assert_eq!(joined(alone, 10), Ok(vec![one(None, "x\ny", &[])]));
    assert_eq!(joined(Vec::new(), 10), Ok(Vec::new()));
}

#[test]
fn what_cannot_be_put_together_is_refused() {
    let long = "ñ".repeat(200);
    let longer = "ñ".repeat(201);
    assert!(joined(vec![vec![one(Some(&long), "x", &[])]], 10).is_ok());
    for bad in [
        vec![one(Some(""), "x", &[])],
        vec![one(Some("  "), "x", &[])],
        vec![one(Some("a\nb"), "x", &[])],
        vec![one(Some("a\u{7}"), "x", &[])],
        vec![one(Some(&longer), "x", &[])],
        vec![one(Some("a"), "x\0", &[])],
        vec![one(Some("a"), "x", &[]), one(None, "y", &[])],
        vec![one(None, "y", &[]), one(Some("a"), "x", &[])],
        vec![one(None, "123456", &[]), one(None, "7890", &[])],
    ] {
        assert_eq!(joined(vec![bad.clone()], 10), Err(Why::Bad), "{bad:?}");
    }
    let many = |most: usize| -> Vec<Vec<One>> {
        vec![
            (0..most)
                .map(|nth| one(Some(&nth.to_string()), "x", &[]))
                .collect(),
        ]
    };
    assert!(joined(many(MOST_ONES), 10).is_ok());
    assert_eq!(joined(many(MOST_ONES + 1), 10), Err(Why::Bad));
}

#[test]
fn any_growth_of_any_lines_says_what_the_whole_does() {
    let pieces: Vec<String> = [
        "words of a log\n",
        "canción 🦀\n",
        "\n",
        "%\n",
        "% not a separator\n",
        "next: 1\n",
        "password: |\n",
        "  Tr0ub4dor3xK\n",
        "password = \"\"\"\n",
        "\"\"\"\n",
        "| user | password |\n",
        "|---|---|\n",
        "| me | Tr0ub4dor3xK |\n",
        "curl https://example.com \\\n",
        "  -u admin:Tr0ub4dor3xK\n",
        "DB_PASSWORD=Tr0ub4dor3xK\n",
    ]
    .iter()
    .map(|one| (*one).to_owned())
    .chain([
        format!("see {TOKEN}\n"),
        format!("{}\n", dashed("BEGIN PRIVATE KEY")),
        format!("{}\n", row()),
        format!("{}\n", dashed("END PRIVATE KEY")),
    ])
    .collect();
    let mut seed: u64 = 11;
    let mut next = |most: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % most
    };
    let bare = |text: &str| -> String {
        text.split_inclusive('\n')
            .filter(|line| line.trim_end() != "%")
            .collect()
    };
    for round in 0..60 {
        let text: String = (0..1 + next(30))
            .map(|_| pieces[next(pieces.len())].as_str())
            .collect();
        let cut = if round % 2 == 0 { Cut::Lines } else { at("%") };
        let place = Place::new();
        let mut kept = Kept::default();
        let mut end = 0;
        while end < text.len() {
            end = (end + 1 + next(120)).min(text.len());
            while !text.is_char_boundary(end) {
                end += 1;
            }
            if next(2) == 0 {
                end = text[..end].rfind('\n').map_or(end, |found| found + 1);
            }
            let written = &text[..end];
            place.put(written);
            let settled = written.ends_with('\n') && next(3) == 0;
            let since = kept.take(&place, &cut, settled);
            if cut == Cut::Lines {
                assert_ne!(since, Some(Since::Again), "{written:?}");
                let lines = written.rfind('\n').map_or("", |found| &written[..=found]);
                kept.says(lines, Hides::Known);
            }
        }
        place.put(&text);
        kept.take(&place, &cut, true);

        assert_eq!(bare(&kept.text), bare(&whole(&text)), "{cut:?} of {text:?}");
    }
}

#[test]
fn a_long_log_that_grows_by_one_line_is_read_far_faster_than_the_first_time() {
    let place = Place::new();
    let mut text = filler(4 * 1024 * 1024);
    place.put(&text);
    let began = Instant::now();
    let (_, parts) = place.read(&Cut::Lines, false, None).unwrap().unwrap();
    let first = began.elapsed();
    let mark = &parts.last().unwrap().mark;
    assert!(mark.rest.is_some());
    text.push_str("one more\n");
    place.put(&text);

    let began = Instant::now();
    let (since, more) = place.read(&Cut::Lines, false, Some(mark)).unwrap().unwrap();
    let then = began.elapsed();

    assert_eq!(since, Since::More);
    assert_eq!(more[0].text, "one more\n");
    if first > Duration::from_millis(250) {
        assert!(then * 5 < first, "{then:?} after {first:?}");
    }
}
