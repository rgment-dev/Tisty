use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::*;

const PLUGIN: &str = "app.example.notes";
const ROOM: &str = "TISTY_TEST_DRAFTS";
const TOLD: &str = "told.txt";

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

fn doc() -> To {
    To::Doc { doc: "d1".into() }
}

fn hold(drafts: &HeldDrafts, id: Option<&str>, text: &str, second: i64) -> Draft {
    hold_over(drafts, id, None, text, second)
}

fn hold_over(
    drafts: &HeldDrafts,
    id: Option<&str>,
    took: Option<&Draft>,
    text: &str,
    second: i64,
) -> Draft {
    let took = took.map(Draft::print);
    let base = Base {
        twin: None,
        text: "before".into(),
        print: crate::docs::print_of_text("before"),
    };
    let to = doc();
    let said = Holding {
        draft: id,
        to: &to,
        text,
        print: Some(took.as_deref().unwrap_or(&base.print)),
        base: Some(&base),
        closed: WhenClosed::Save,
        whole: false,
        by: By::default(),
    };
    drafts.hold(PLUGIN, "page", said, at(second)).unwrap().draft
}

fn sent(text: &str) -> Sent {
    Sent {
        text: text.into(),
        doc: "d1".into(),
        print: crate::docs::print_of_text(text),
        to: doc(),
        had: 0,
        at: None,
        over: None,
    }
}

fn file_of(room: &Path, id: &str) -> PathBuf {
    file::named(&room.join(PLUGIN), id)
}

/// The words after each step, with a save in the middle, and the file they left.
fn written(room: &Path) -> (String, Vec<String>, Vec<u8>) {
    let drafts = HeldDrafts::of(room.to_owned());
    let texts = [
        "ñ",
        "ño",
        "ño 👩‍👧",
        "ño 👩‍👧‍👦\r\n\"quoted\" \\ and more",
        "ño and more",
        "",
        "from the start",
    ];
    let mut id = None;
    for (second, text) in texts.iter().enumerate() {
        let held = hold(&drafts, id.as_deref(), text, second as i64);
        if second == 3 {
            drafts.sending(PLUGIN, &held.id, sent(texts[2])).unwrap();
        }
        id = Some(held.id);
    }
    let id = id.unwrap();
    let bytes = std::fs::read(file_of(room, &id)).unwrap();
    (id, texts.map(str::to_owned).to_vec(), bytes)
}

#[test]
fn cut_at_any_byte_it_reads_the_last_words_said_whole_and_takes_more() {
    let room = tempfile::tempdir().unwrap();
    let (id, texts, bytes) = written(room.path());
    let at = file_of(room.path(), &id);
    let head = bytes.iter().position(|one| *one == b'\n').unwrap() + 1;
    let mut last = 0;
    for cut in head..=bytes.len() {
        std::fs::write(&at, &bytes[..cut]).unwrap();
        let read = HeldDrafts::of(room.path().to_owned());
        let draft = read.one(PLUGIN, &id).unwrap();
        let step = texts.iter().position(|one| *one == draft.text).unwrap();
        assert!(step >= last, "{cut}");
        last = step;
        let whole = bytes[head..cut].iter().filter(|one| **one == b'\n').count();
        assert_eq!(step, if whole > 3 { whole - 1 } else { whole }, "{cut}");
        assert_eq!(draft.sent.is_some(), whole > 3, "{cut}");
        if cut % 7 == 0 || cut == bytes.len() {
            let next = format!("{} and on", draft.text);
            hold_over(&read, Some(&id), Some(&draft), &next, 60);
            let after = HeldDrafts::of(room.path().to_owned());
            assert_eq!(after.one(PLUGIN, &id).unwrap().text, next, "{cut}");
        }
    }
    assert_eq!(last, texts.len() - 1);
}

#[test]
fn a_tail_of_nonsense_takes_nothing_with_it() {
    let room = tempfile::tempdir().unwrap();
    let (id, texts, bytes) = written(room.path());
    let far = br#"{"at":"2026-12-29T00:00:00Z","from":900,"to":901,"put":"x"}"#;
    let tails: [&[u8]; 6] = [
        &[0; 512],
        b"\n",
        b"{\"at\":\"\xf0\x9f",
        b"\xf0\x9f\n",
        &[far.as_slice(), b"\n"].concat(),
        far,
    ];
    for tail in tails {
        std::fs::write(file_of(room.path(), &id), [&bytes, tail].concat()).unwrap();
        let read = HeldDrafts::of(room.path().to_owned());
        let draft = read.all(PLUGIN, "page").unwrap().remove(0);
        assert_eq!(draft.text, *texts.last().unwrap());
        hold_over(&read, Some(&id), Some(&draft), "from the start on", 60);
        let after = HeldDrafts::of(room.path().to_owned());
        assert_eq!(after.one(PLUGIN, &id).unwrap().text, "from the start on");
    }
}

#[test]
fn a_file_this_release_cannot_read_is_never_written_over() {
    let room = tempfile::tempdir().unwrap();
    let (id, _, bytes) = written(room.path());
    let later = String::from_utf8(bytes)
        .unwrap()
        .replacen("\"v\":1", "\"v\":2", 1);
    for said in [later.as_bytes(), b"", b"half a hea", &[0; 64]] {
        std::fs::write(file_of(room.path(), &id), said).unwrap();
        let read = HeldDrafts::of(room.path().to_owned());
        assert!(read.settled(PLUGIN, |_| true).unwrap().is_empty());
        let first = hold(&read, Some(&id), "new words", 60);
        let next = hold(&read, Some(&id), "new words on", 61);
        assert_ne!(first.id, id);
        assert_eq!(first.id, next.id);
        assert_eq!(std::fs::read(file_of(room.path(), &id)).unwrap(), said);
        let after = HeldDrafts::of(room.path().to_owned());
        let left = after.all(PLUGIN, "later").unwrap();
        assert_eq!((left.len(), left[0].text.as_str()), (1, "new words on"));
        after.drop(PLUGIN, &next.id).unwrap();
    }
}

#[test]
fn a_save_cut_at_any_step_loses_nothing_and_never_lands_twice() {
    for typed_after in [false, true] {
        for step in 0..4 {
            let room = tempfile::tempdir().unwrap();
            let drafts = HeldDrafts::of(room.path().to_owned());
            let id = hold(&drafts, None, "words", 1).id;
            let mut place = "before".to_owned();
            if step >= 1 {
                drafts.sending(PLUGIN, &id, sent("words")).unwrap();
            }
            if typed_after {
                hold(&drafts, Some(&id), "words, more", 2);
            }
            if step >= 2 {
                place = "words".into();
            }
            if step >= 3 {
                drafts.landed(PLUGIN, &id, None).unwrap();
            }
            drop(drafts);
            let next = HeldDrafts::of(room.path().to_owned());
            let print = crate::docs::print_of_text(&place);
            let left = next.settled(PLUGIN, |sent| sent.print == print).unwrap();
            let last = if typed_after { "words, more" } else { "words" };
            match left.as_slice() {
                [] => assert_eq!(place, last, "{step}"),
                [one] => {
                    assert_ne!(place, last, "{step}");
                    let lands = Landing::Takes(last.into());
                    assert_eq!(landing(one, Some(&place)), lands, "{step}");
                }
                _ => panic!("{step}"),
            }
        }
    }
}

#[test]
fn what_died_before_getting_its_name_is_swept_and_read_by_nobody() {
    let room = tempfile::tempdir().unwrap();
    let (id, _, bytes) = written(room.path());
    let half = room.path().join(PLUGIN).join(format!("{id}.999.0.tmp"));
    std::fs::write(&half, &bytes[..40]).unwrap();
    let next = HeldDrafts::of(room.path().to_owned());
    assert_eq!(next.all(PLUGIN, "page").unwrap().len(), 1);
    assert_eq!(next.settled(PLUGIN, |_| false).unwrap().len(), 1);
    assert!(!half.exists());
}

#[test]
fn a_draft_typed_for_long_is_written_whole_again_and_reads_the_same() {
    let room = tempfile::tempdir().unwrap();
    let drafts = HeldDrafts::of(room.path().to_owned());
    let mut text = String::from("start");
    let id = hold(&drafts, None, &text, 0).id;
    for second in 1..1_100 {
        text.push(char::from(b'a' + (second % 26) as u8));
        hold(&drafts, Some(&id), &text, second);
    }
    drafts.closed(|who| who == "page");
    let bytes = std::fs::read(file_of(room.path(), &id)).unwrap();
    assert!(bytes.iter().filter(|one| **one == b'\n').count() < 200);
    let next = HeldDrafts::of(room.path().to_owned());
    assert_eq!(next.one(PLUGIN, &id).unwrap().text, text);
}

#[test]
fn a_page_that_types_until_it_is_killed() {
    let Ok(room) = std::env::var(ROOM) else {
        return;
    };
    let mut told = std::fs::File::create(Path::new(&room).join(TOLD)).unwrap();
    let drafts = HeldDrafts::of(room.into());
    let mut id = hold(&drafts, None, "0", 0).id;
    for turn in 1..1_000_000 {
        let text = format!("{}{turn}", "ñ".repeat(turn % 300));
        id = hold(&drafts, Some(&id), &text, 1).id;
        writeln!(told, "{turn}").unwrap();
    }
}

fn last_told(room: &Path) -> usize {
    let told = std::fs::read_to_string(room.join(TOLD)).unwrap_or_default();
    let whole = told.rfind('\n').map_or("", |end| &told[..end]);
    whole
        .lines()
        .next_back()
        .map_or(0, |one| one.parse().unwrap())
}

#[test]
fn a_process_killed_while_it_writes_keeps_every_word_it_answered_for() {
    let (_, module) = module_path!().split_once("::").unwrap();
    for after in [1, 40, 700, 1_050] {
        let room = tempfile::tempdir().unwrap();
        let mut page = Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(format!("{module}::a_page_that_types_until_it_is_killed"))
            .env(ROOM, room.path())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        while last_told(room.path()) < after && page.try_wait().unwrap().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        page.kill().unwrap();
        page.wait().unwrap();
        let last = last_told(room.path());
        assert!(last >= after, "{last}");
        let left = HeldDrafts::of(room.path().to_owned())
            .all(PLUGIN, "next")
            .unwrap();
        assert_eq!(left.len(), 1);
        let read: usize = left[0].text.trim_start_matches('ñ').parse().unwrap();
        assert!(read == last || read == last + 1, "{read} {last}");
    }
}
