use std::collections::{BTreeMap, BTreeSet};
use std::sync::Barrier;

use tisty_core::event::TaskAdd;
use tisty_plugin::bridge::Method;

use super::*;

const PAGE: Page<'static> = Page {
    name: "page",
    hand: None,
    shown: None,
    block: None,
};
const TYPED: Page<'static> = Page {
    name: "typed",
    hand: Some("diary"),
    shown: None,
    block: None,
};
const PAGES: &str = "# Book\n\n## One\n\nfirst\n\nsecond\n\n## Two\n\nsame\n\n## Three\n\nsame\n";

fn writes() -> Installed {
    named_so("scribe")
}

fn named_so(id: &str) -> Installed {
    let mut who = plugin(id, Provenance::Loose, &[DOCS, "docs.read"]);
    let read = who.granted.iter().find(|one| one.id == "docs.read");
    let days = read.cloned().map(|one| Grant {
        id: "docs.private".to_owned(),
        reach: Reach::Type("diary".to_owned()),
        ..one
    });
    who.granted.extend(days);
    who.declared.clone_from(&who.granted);
    who.api = "1.1.0".to_owned();
    who
}

#[derive(Debug, Clone)]
struct One {
    id: String,
    print: String,
    words: String,
}

fn listed(room: &Room, who: &Installed, doc: &str) -> Vec<Value> {
    let args = said!({ "id": doc });
    let all = crate::plugins::door::bridge::call_until(
        &room.session,
        who,
        Method::DocsListEntries,
        &args,
        &|| false,
    );
    all.unwrap()["items"].as_array().unwrap().clone()
}

fn read_one(room: &Room, who: &Installed, doc: &str, id: &str) -> Option<One> {
    let said = room.at(who, PAGE, |desk| desk.entry(doc, id))?;
    Some(One {
        id: said.id,
        print: said.print,
        words: said.words,
    })
}

fn nth(room: &Room, who: &Installed, doc: &str, nth: usize) -> One {
    let all = listed(room, who, doc);
    read_one(room, who, doc, all[nth]["entry"].as_str().unwrap()).unwrap()
}

fn in_doc(doc: &str, entry: &str) -> Value {
    said!({ "of": { "doc": doc, "entry": entry } })
}

fn try_hold(
    room: &Room,
    who: &Installed,
    page: Page<'_>,
    (doc, entry): (&str, &str),
    text: &str,
    print: &str,
    draft: Option<&str>,
) -> Answer {
    let mut args = said!({ "to": in_doc(doc, entry), "text": text, "print": print });
    if let Some(draft) = draft {
        args["draft"] = draft.into();
    }
    room.call(who, page, "drafts.hold", args)
}

fn holds(
    room: &Room,
    who: &Installed,
    page: Page<'_>,
    of: (&str, &str),
    text: &str,
    print: &str,
) -> String {
    let one = try_hold(room, who, page, of, text, print, None).unwrap();
    one["draft"].as_str().unwrap().to_owned()
}

fn save(room: &Room, who: &Installed, page: Page<'_>, draft: &str) -> Answer {
    room.call(who, page, "drafts.save", said!({ "draft": draft }))
}

fn held_texts(room: &Room, who: &Installed) -> Vec<String> {
    let all = room.drafts.all(&key_of(&whose(who))).unwrap();
    all.into_iter().map(|one| one.text).collect()
}

fn entry_written_and_cut(room: &Room, who: &Installed, draft: &str) -> bool {
    room.at(who, Page::gone(), |desk| {
        let Ok((draft, _)) = desk.found(draft) else {
            return false;
        };
        let To::Entry { doc, entry } = &draft.to else {
            panic!("not of an entry")
        };
        let put = desk.as_put(&draft);
        let make = |one: &Said| match held_drafts::landing(&put, Some(&one.words)) {
            Landing::Takes(words) => Ok(words),
            _ => Err(Refused::Changed.into()),
        };
        let will = desk.docs().entry_would_say((doc, entry), &make);
        let will = will.map(|whole| docs::print_of_text(&whole));
        let had = usize::from(will.is_none_or(|will| desk.kept.ever_read(doc, &will)));
        let about =
            |whole: &str, _: &str| desk.sending(&draft, doc, docs::print_of_text(whole), had);
        let hand = desk.hand_of(&draft);
        let written = desk
            .docs()
            .entry_written((doc, entry), &hand, &make, &about);
        written.is_ok()
    })
}

fn diary(room: &Room, who: &Installed, words: &str) -> String {
    let args = said!({ "to": { "kind": "diary" }, "text": "start" });
    let new = room.call(who, PAGE, "drafts.hold", args).unwrap();
    let saved = save(room, who, PAGE, new["draft"].as_str().unwrap()).unwrap();
    let doc = saved["things"][0]["doc"].as_str().unwrap().to_owned();
    let body = room.body(&doc);
    let at = body.find("## ").unwrap();
    let line = body[at..].find('\n').unwrap() + at;
    room.else_writes(&doc, &format!("{}\n\n{words}\n", &body[..line]));
    doc
}

fn as_document(who: &Installed, room: &Room, doc: &str, text: &str, print: &str) -> Value {
    let args = said!({ "to": of(doc), "text": text, "print": print });
    room.call(who, PAGE, "drafts.hold", args).unwrap()
}

#[test]
fn a_save_said_twice_does_not_tell_a_print_the_page_never_read() {
    let mut wrong = Vec::new();
    for whole in [true, false] {
        let room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let one = nth(&room, &who, &doc, 0);
        let mine = |more: &str| match whole {
            true => PAGES.replace("first", &format!("first, mine{more}")),
            false => format!("first, mine{more}\n\nsecond"),
        };
        let hold = |text: &str, print: &str| match whole {
            true => as_document(&who, &room, &doc, text, print)["draft"]
                .as_str()
                .unwrap()
                .to_owned(),
            false => holds(&room, &who, PAGE, (&doc, &one.id), text, print),
        };
        let print = match whole {
            true => room.print(&doc),
            false => one.print.clone(),
        };
        let draft = hold(&mine(""), &print);
        save(&room, &who, PAGE, &draft).unwrap();
        room.else_writes(&doc, &room.body(&doc).replace("second", "second, theirs"));
        let again = save(&room, &who, PAGE, &draft).unwrap();
        assert_eq!(again["answer"], "done");

        let next = hold(&mine(" and more"), again["print"].as_str().unwrap());
        let saved = save(&room, &who, PAGE, &next).unwrap();
        let body = room.body(&doc);
        if !body.contains("theirs") {
            wrong.push(format!("whole {whole}: {} {body:?}", saved["answer"]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_page_that_goes_on_after_its_save_does_not_take_out_what_the_other_page_typed() {
    let mut wrong = Vec::new();
    for whole in [true, false] {
        for (names, after) in [(true, true), (false, true), (true, false), (false, false)] {
            let room = room();
            let who = writes();
            let doc = room.doc(PAGES);
            let one = nth(&room, &who, &doc, 0);
            let text = |words: &str| match whole {
                true => PAGES.replace("first\n\nsecond", words),
                false => words.to_owned(),
            };
            let was = match whole {
                true => room.print(&doc),
                false => one.print.clone(),
            };
            let hold = |page: Page<'_>, words: &str, print: &str, draft: Option<&str>| {
                let to = match whole {
                    true => of(&doc),
                    false => in_doc(&doc, &one.id),
                };
                let mut args = said!({ "to": to, "text": text(words), "print": print });
                if let Some(draft) = draft {
                    args["draft"] = draft.into();
                }
                let held = room.call(&who, page, "drafts.hold", args).unwrap();
                held["draft"].as_str().unwrap().to_owned()
            };
            let draft = hold(PAGE, "first, mine\n\nsecond", &was, None);
            hold(Page::one("other"), "first\n\nsecond, others", &was, None);
            let saved = save(&room, &who, PAGE, &draft).unwrap();
            assert_eq!(saved["answer"], "done");
            assert!(room.body(&doc).contains("others"));
            let print = match after {
                true => saved["print"].as_str().unwrap(),
                false => &was,
            };
            let named = names.then_some(draft.as_str());
            let next = hold(PAGE, "first, mine and more\n\nsecond", print, named);
            let answer = save(&room, &who, PAGE, &next).unwrap()["answer"].clone();
            if !room.body(&doc).contains("others") {
                wrong.push(format!(
                    "whole {whole}, names it {names}, told print {after}: {answer}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "taken out: {wrong:#?}");
}

#[test]
fn a_page_that_saves_a_draft_it_only_read_does_not_take_out_what_was_typed_in_it_since() {
    let mut wrong = Vec::new();
    for whole in [true, false] {
        let room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let one = nth(&room, &who, &doc, 0);
        let hold = |page: Page<'_>, words: &str, print: &str, draft: Option<&str>| {
            let (to, text) = match whole {
                true => (of(&doc), PAGES.replace("first\n\nsecond", words)),
                false => (in_doc(&doc, &one.id), words.to_owned()),
            };
            let mut args = said!({ "to": to, "text": text, "print": print });
            if let Some(draft) = draft {
                args["draft"] = draft.into();
            }
            let held = room.call(&who, page, "drafts.hold", args).unwrap();
            held["draft"].as_str().unwrap().to_owned()
        };
        let was = match whole {
            true => room.print(&doc),
            false => one.print.clone(),
        };
        let other = Page::one("other");
        let draft = hold(other, "first, mine\n\nsecond", &was, None);
        assert_eq!(room.items(&who, PAGE).len(), 1);
        hold(other, "first, mine\n\nsecond, others", &was, Some(&draft));
        let saved = save(&room, &who, PAGE, &draft).unwrap();
        assert!(room.body(&doc).contains("others"));
        let print = saved["print"].as_str().unwrap();
        let next = hold(PAGE, "first, mine and more\n\nsecond", print, Some(&draft));
        let answer = save(&room, &who, PAGE, &next).unwrap()["answer"].clone();
        if !room.body(&doc).contains("others") {
            wrong.push(format!("whole {whole}: {answer}"));
        }
    }
    assert!(wrong.is_empty(), "taken out: {wrong:#?}");
}

#[test]
fn words_put_back_after_somebody_took_them_out_go_in_again() {
    let mut wrong = Vec::new();
    for whole in [true, false] {
        {
            let room = room();
            let who = writes();
            let doc = room.doc(PAGES);
            let two = nth(&room, &who, &doc, 1);
            let (text, print) = match whole {
                true => (PAGES.replacen("same", "mine", 1), room.print(&doc)),
                false => ("mine".to_owned(), two.print.clone()),
            };
            let hold = || match whole {
                true => as_document(&who, &room, &doc, &text, &print),
                false => try_hold(&room, &who, PAGE, (&doc, &two.id), &text, &print, None).unwrap(),
            };
            let first = hold();
            save(&room, &who, PAGE, first["draft"].as_str().unwrap()).unwrap();
            room.else_writes(&doc, PAGES);
            for one in [&room.print(&doc), &two.print] {
                room.drafts
                    .read_again(&key_of(&whose(&who)), PAGE.name, one);
            }
            let next = hold();
            let saved = save(&room, &who, PAGE, next["draft"].as_str().unwrap()).unwrap();
            let there = room.body(&doc).contains("mine");
            let kept = held_texts(&room, &who);
            if !there && kept.is_empty() {
                wrong.push(format!("whole {whole}: {}", saved["answer"]));
            }
        }
    }
    assert!(wrong.is_empty(), "said and nowhere: {wrong:#?}");
}

#[test]
fn a_save_answered_as_another_writes_never_lets_the_page_take_that_out() {
    let mut lost = 0;
    let turns = 150;
    for turn in 0..turns {
        let room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let one = nth(&room, &who, &doc, 0);
        let of = (doc.as_str(), one.id.as_str());
        let draft = holds(&room, &who, PAGE, of, "first, mine\n\nsecond", &one.print);
        let start = Barrier::new(2);
        let saved = std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                std::thread::sleep(std::time::Duration::from_micros(turn * 200));
                loop {
                    let body = room.body(&doc);
                    let since = Some(docs::print_of_text(&body));
                    let body = body.replace("second", "second, theirs");
                    let done = crate::answers::laying::saved(
                        &room.session,
                        doc.clone(),
                        body,
                        None,
                        since,
                        None,
                    );
                    if done.is_ok() && room.body(&doc).contains("theirs") {
                        break;
                    }
                }
            });
            start.wait();
            save(&room, &who, PAGE, &draft).unwrap()
        });
        if saved["answer"] != "done" {
            continue;
        }
        let print = saved["print"].as_str().unwrap();
        let text = "first, mine and more\n\nsecond";
        let next = holds(&room, &who, PAGE, of, text, print);
        save(&room, &who, PAGE, &next).unwrap();
        lost += usize::from(!room.body(&doc).contains("theirs"));
    }
    assert_eq!(lost, 0, "of {turns}");
}

#[test]
fn a_save_tells_the_print_of_what_it_wrote() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let one = nth(&room, &who, &doc, 0);
    let of = (doc.as_str(), one.id.as_str());
    let draft = holds(&room, &who, PAGE, of, "first, mine\n\nsecond", &one.print);
    let saved = save(&room, &who, PAGE, &draft).unwrap();
    let wrote = read_one(&room, &who, &doc, &one.id).unwrap().print;
    assert_eq!(saved["print"], wrote.as_str());
    room.else_writes(&doc, &room.body(&doc).replace("second", "second, theirs"));
    let again = save(&room, &who, PAGE, &draft).unwrap();
    assert_eq!(again, saved);
}

#[test]
fn a_page_that_saves_an_entry_while_it_closes_writes_it_once() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let id = nth(&room, &who, &doc, 0).id;
    for turn in 0..40 {
        let now = read_one(&room, &who, &doc, &id).unwrap();
        room.drafts
            .read_again(&key_of(&whose(&who)), PAGE.name, &now.print);
        let word = format!("entry{turn:03}");
        let text = format!("{}\n\n{word}", now.words);
        let draft = holds(&room, &who, PAGE, (&doc, &id), &text, &now.print);
        let start = Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                let _ = save(&room, &who, PAGE, &draft);
            });
            start.wait();
            room.closes(&who, PAGE.name);
        });
        let body = room.body(&doc);
        assert_eq!(body.matches(&word).count(), 1, "{turn} {body}");
        assert!(held_texts(&room, &who).is_empty(), "{turn}");
    }
}

#[test]
fn an_entry_written_before_a_cut_and_changed_since_is_not_written_again() {
    let mut wrong = Vec::new();
    for (how, from, to) in [
        ("theirs beside", "second", "second, theirs"),
        ("taken out", "first, mine", "first"),
        ("over it", "first, mine", "first, mine, and theirs"),
        ("another entry", "## Three\n\nsame", "## Three\n\nother"),
        (
            "gone",
            "## One\n\nfirst, mine\n\nsecond\n\n",
            "## Zero\n\nz\n\n",
        ),
    ] {
        let mut room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let one = nth(&room, &who, &doc, 0);
        let of = (doc.as_str(), one.id.as_str());
        let draft = holds(&room, &who, PAGE, of, "first, mine\n\nsecond", &one.print);
        assert!(entry_written_and_cut(&room, &who, &draft));
        let after = room.body(&doc).replace(from, to);
        assert_ne!(after, room.body(&doc), "{how}");
        room.else_writes(&doc, &after);
        room.again();
        room.begins(&who);
        let kept = held_texts(&room, &who);
        if room.body(&doc) != after || !kept.is_empty() {
            wrong.push(format!("{how}: {:?} holds {kept:?}", room.body(&doc)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum As {
    Headings,
    Notes,
    Days,
}

type Told<'a> = [(&'a str, &'a str)];

fn body_as(kind: As, all: &Told<'_>) -> String {
    let each = all.iter().map(|(name, words)| match kind {
        As::Headings => format!("## {name}\n\n{words}\n"),
        As::Notes => format!("> [!IDEA] {name}\n> {words}\n"),
        As::Days => format!("## {name}\n\n{words}\n"),
    });
    each.collect::<Vec<_>>().join("\n")
}

struct Case<'a> {
    how: &'a str,
    was: &'a Told<'a>,
    held: usize,
    steps: &'a [&'a Told<'a>],
    /// Where the words may go, by the place of the entry at the end.
    may: &'a [usize],
}

const CASES: &[Case<'static>] = &[
    Case {
        how: "the first of two alike goes, held on it",
        was: &[("A", "same"), ("C", "c"), ("A", "same")],
        held: 0,
        steps: &[&[("C", "c"), ("A", "same")]],
        may: &[],
    },
    Case {
        how: "the first of two alike goes, held on the other",
        was: &[("A", "same"), ("C", "c"), ("A", "same")],
        held: 2,
        steps: &[&[("C", "c"), ("A", "same")]],
        may: &[1],
    },
    Case {
        how: "moved to the end",
        was: &[("A", "same"), ("B", "same"), ("C", "same")],
        held: 0,
        steps: &[&[("B", "same"), ("C", "same"), ("A", "same")]],
        may: &[2],
    },
    Case {
        how: "renamed, then a new one under its old name",
        was: &[("A", "same"), ("B", "b")],
        held: 0,
        steps: &[
            &[("D", "same"), ("B", "b")],
            &[("A", "same"), ("D", "same"), ("B", "b")],
        ],
        may: &[1],
    },
    Case {
        how: "gone, then another under its name",
        was: &[("A", "same"), ("B", "b")],
        held: 0,
        steps: &[&[("B", "b")], &[("A", "else"), ("B", "b")]],
        may: &[],
    },
    Case {
        how: "gone and put back",
        was: &[("A", "same"), ("B", "b")],
        held: 0,
        steps: &[&[("B", "b")], &[("A", "same"), ("B", "b")]],
        may: &[0],
    },
    Case {
        how: "swapped names",
        was: &[("A", "a"), ("B", "b")],
        held: 0,
        steps: &[&[("B", "a"), ("A", "b")]],
        may: &[0, 1],
    },
    Case {
        how: "copied above with other words",
        was: &[("A", "same"), ("B", "b")],
        held: 0,
        steps: &[&[("A", "new"), ("A", "same"), ("B", "b")]],
        may: &[1],
    },
    Case {
        how: "one alike put above and the held one gone",
        was: &[("A", "same"), ("B", "same")],
        held: 1,
        steps: &[
            &[("B", "same"), ("A", "same"), ("B", "same")],
            &[("B", "same"), ("A", "same")],
        ],
        may: &[],
    },
];

#[test]
fn words_go_to_their_own_entry_or_wait_whatever_the_others_do() {
    let mut wrong = Vec::new();
    for kind in [As::Headings, As::Notes, As::Days] {
        for case in CASES {
            let room = room();
            let who = writes();
            let (mut names, mut head) = (BTreeMap::new(), "# Book\n\n".to_owned());
            let doc = match kind {
                As::Days => {
                    let doc = diary(&room, &who, "x");
                    let body = room.body(&doc);
                    let at = body.find("## ").unwrap();
                    let line = body[at + 3..].lines().next().unwrap().to_owned();
                    head = body[..at].to_owned();
                    let day: String = line.chars().filter(char::is_ascii_digit).collect();
                    for (nth, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
                        names.insert(name, line.replacen(&day, &format!("{}", nth + 2), 1));
                    }
                    doc
                }
                As::Notes => {
                    head = "---\nview: notes\n---\n\n# Book\n\n".to_owned();
                    room.doc("# Book\n")
                }
                As::Headings => room.doc("# Book\n"),
            };
            let named = |all: &Told<'_>| -> String {
                let all: Vec<(&str, &str)> = all
                    .iter()
                    .map(|(name, words)| (names.get(name).map_or(*name, String::as_str), *words))
                    .collect();
                format!("{head}{}", body_as(kind, &all))
            };
            room.else_writes(&doc, &named(case.was));
            let one = nth(&room, &who, &doc, case.held);
            let text = format!("{} mine", one.words);
            let draft = holds(&room, &who, TYPED, (&doc, &one.id), &text, &one.print);
            for step in case.steps {
                room.else_writes(&doc, &named(step));
            }
            let saved = save(&room, &who, TYPED, &draft);
            let now: Vec<bool> = listed(&room, &who, &doc)
                .iter()
                .map(|one| one["pieces"].to_string().contains("mine"))
                .collect();
            let there: Vec<usize> = (0..now.len()).filter(|at| now[*at]).collect();
            let kept = held_texts(&room, &who).len();
            let well = match there.as_slice() {
                [] => {
                    kept == 1 && saved.as_ref().is_ok_and(|one| one["answer"] != "done")
                        || kept == 1 && saved.is_err()
                }
                [at] => case.may.contains(at) && kept == 0,
                _ => false,
            };
            if !well {
                wrong.push(format!(
                    "{kind:?}, {}: {saved:?} at {there:?}, {kept} held\n{}",
                    case.how,
                    room.body(&doc)
                ));
            } else if there.is_empty() && !case.may.is_empty() {
                eprintln!("{kind:?}, {}: waits, {saved:?}", case.how);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn words_that_would_be_another_entry_are_kept_and_change_nothing() {
    let room = room();
    let who = writes();
    let doc = room.doc(PAGES);
    let one = nth(&room, &who, &doc, 0);
    let of = (doc.as_str(), one.id.as_str());
    let text = "first\n\nsecond\n\n## Sub\n\nx";
    let draft = holds(&room, &who, PAGE, of, text, &one.print);
    let refused = save(&room, &who, PAGE, &draft).unwrap_err();
    assert_eq!(refused, Refused::Unfit);
    assert_eq!(room.body(&doc), PAGES);
    assert_eq!(held_texts(&room, &who), [text]);
}

#[test]
fn every_byte_of_the_document_nobody_typed_in_stays() {
    let mut wrong = Vec::new();
    let front = "---\nview: page\nkey:  'a'\n---\n\n# Book\n\n";
    let cases: Vec<(&str, String, &str, &str)> = vec![
        ("crlf", PAGES.replace('\n', "\r\n"), "first", "first, mine"),
        ("bom", format!("\u{feff}{PAGES}"), "first", "first, mine"),
        (
            "fields",
            format!("{front}## One\n\nfirst\n\n\n\nsecond\n\n\n## Two\n\nsame  \n\n\n"),
            "first",
            "first, mine",
        ),
        (
            "both ends of a line in one entry",
            "# B\r\n\r\n## One\r\n\r\nfirst\r\nnext\nlast\n\nsecond\r\n\r\n## Two\n\nt\n"
                .to_owned(),
            "second",
            "second, mine",
        ),
        (
            "both ends of a line apart",
            "# B\n\n## One\n\nfirst\n\n## Two\r\n\r\nt\r\n".to_owned(),
            "first",
            "first, mine",
        ),
        (
            "notes among the words",
            "# B\n\n## One\n\nfirst\n\n> [!IDEA] n\n> note\n\nsecond\n\n## Two\n\nt\n".to_owned(),
            "first",
            "first, mine",
        ),
        (
            "blank lines around a note",
            "# B\n\n## One\n\nfirst\n\n\n\nsecond\n\n\n\n> [!IDEA] n\n> note\n\n\n\n## Two\n\nt\n"
                .to_owned(),
            "first",
            "first, mine",
        ),
        (
            "two blanks at the end of the last line",
            "# B\n\n## One\n\nfirst\n\nsecond  \n\n## Two\n\nt\n".to_owned(),
            "first",
            "first, mine",
        ),
        (
            "a note with bare marks",
            "---\nview: notes\n---\n\n# B\n\n> [!IDEA] n\n>first\n>second\n\n> [!IDEA] o\n>o\n"
                .to_owned(),
            "first",
            "first, mine",
        ),
        (
            "a first line that is code",
            "# B\n\n## One\n\n    code\n\nfirst\n\n## Two\n\nt\n".to_owned(),
            "first",
            "first, mine",
        ),
    ];
    for (how, body, from, to) in cases {
        let room = room();
        let who = writes();
        let doc = room.doc("# x\n");
        let at = paths_of(&room.session).docs().join(format!("{doc}.md"));
        std::fs::write(&at, &body).unwrap();
        let all = listed(&room, &who, &doc);
        let Some(one) = all.iter().find_map(|one| {
            let one = read_one(&room, &who, &doc, one["entry"].as_str()?)?;
            one.words.contains(from).then_some(one)
        }) else {
            wrong.push(format!("{how}: no entry says it: {all:?}"));
            continue;
        };
        let text = one.words.replace(from, to);
        let draft = holds(&room, &who, PAGE, (&doc, &one.id), &text, &one.print);
        let saved = save(&room, &who, PAGE, &draft);
        let (now, will) = (
            std::fs::read_to_string(&at).unwrap(),
            body.replace(from, to),
        );
        if now != will {
            wrong.push(format!("{how}: {saved:?}\n  is   {now:?}\n  not  {will:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn a_day_signed_by_another_keeps_its_signature_and_its_bytes() {
    let room = room();
    let who = writes();
    let month = "Mine.\n\n> [!IDEA] 2026-12-26 10:11 · pink\n> Buy stamps\n\n**2026-12-26 11:30** · Helper\n\nWhat it did.";
    let doc = diary(&room, &who, month);
    let was = room.body(&doc);
    let day = nth(&room, &who, &doc, 0);
    let text = day.words.replace("Mine.", "Mine, more.");
    let draft = holds(&room, &who, TYPED, (&doc, &day.id), &text, &day.print);
    let saved = save(&room, &who, TYPED, &draft).unwrap();
    assert_eq!(saved["answer"], "done");
    assert_eq!(room.body(&doc), was.replace("Mine.", "Mine, more."));
}

#[test]
fn nothing_of_a_plugin_goes_in_a_day_the_person_did_not_type() {
    let mut wrong = Vec::new();
    for way in 0..5 {
        let room = room();
        let who = writes();
        let doc = diary(&room, &who, "start");
        let one = nth(&room, &who, &doc, 0);
        let of = (doc.as_str(), one.id.as_str());
        let mut args =
            said!({ "to": in_doc(&doc, &one.id), "text": "by the plugin", "print": one.print });
        let alone = Page::one("alone");
        match way {
            0 => {}
            1 => {
                let held = holds(&room, &who, TYPED, of, "start, typed", &one.print);
                args["draft"] = held.into();
            }
            2 => {
                holds(&room, &who, TYPED, of, "start, typed", &one.print);
                room.items(&who, alone);
                args["text"] = "start, typed\n\nby the plugin".into();
            }
            3 => {
                args.as_object_mut().unwrap().remove("print");
                args["was"] = "start".into();
            }
            _ => {
                let typed = holds(&room, &who, TYPED, of, "start, typed", &one.print);
                save(&room, &who, TYPED, &typed).unwrap();
                args["draft"] = typed.into();
                args.as_object_mut().unwrap().remove("print");
            }
        }
        let held = room.call(&who, alone, "drafts.hold", args).unwrap();
        let saved = save(&room, &who, alone, held["draft"].as_str().unwrap());
        room.closes(&who, alone.name);
        room.closes(&who, TYPED.name);
        if room.body(&doc).contains("by the plugin") {
            wrong.push(format!("{way}: {saved:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn told_of(room: &Room, doc: &str) -> Ulid {
    let now = held(&room.session);
    now.state.papers().find(|one| one.file == doc).unwrap().id
}

fn does(room: &Room, op: Op) {
    held(&room.session).commit(op).unwrap();
}

#[test]
fn an_entry_of_a_document_that_is_shut_takes_nothing_and_says_why() {
    let mut wrong = Vec::new();
    for how in ["locked", "archived", "in the trash", "out of reach"] {
        let room = room();
        let who = writes();
        let doc = room.doc(PAGES);
        let one = nth(&room, &who, &doc, 1);
        let of = (doc.as_str(), one.id.as_str());
        let draft = holds(&room, &who, PAGE, of, "mine", &one.print);
        let whole = as_document(
            &who,
            &room,
            &doc,
            &format!("{PAGES}\nmore\n"),
            &room.print(&doc),
        );
        let id = told_of(&room, &doc);
        let mut asks = who.clone();
        match how {
            "locked" => does(&room, Op::DocLock { id }),
            "archived" => does(&room, Op::DocArchive { id }),
            "in the trash" => does(&room, Op::DocTrash { id, with: None }),
            _ => asks.granted.retain(|one| one.reach == Reach::Diary),
        }
        let saved = save(&room, &asks, PAGE, &draft).map_err(|why| format!("{why:?}"));
        let as_doc = save(&room, &asks, PAGE, whole["draft"].as_str().unwrap())
            .map_err(|why| format!("{why:?}"));
        if saved != as_doc {
            wrong.push(format!("{how}: {saved:?} and of its document {as_doc:?}"));
        }
        let fresh = try_hold(&room, &asks, Page::one("new"), of, "new", &one.print, None);
        if fresh.is_ok() {
            wrong.push(format!("{how}: held anew {fresh:?}"));
        }
        let more = try_hold(
            &room,
            &asks,
            PAGE,
            of,
            "mine, more",
            &one.print,
            Some(&draft),
        );
        let kept = held_texts(&room, &who).contains(&"mine, more".to_owned());
        if kept != (how != "out of reach") {
            wrong.push(format!("{how}: typed on {more:?}, kept {kept}"));
        }
        if room.body(&doc) != PAGES {
            wrong.push(format!("{how}: written"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_locked_document_opened_to_the_plugin_is_told_as_locked_and_not_as_missing_a_hand() {
    let room = room();
    let mut who = writes();
    who.granted.push(Grant {
        id: "docs.locked".to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    });
    who.declared.clone_from(&who.granted);
    let doc = room.doc(PAGES);
    let one = nth(&room, &who, &doc, 1);
    let draft = holds(&room, &who, PAGE, (&doc, &one.id), "mine", &one.print);
    let whole = as_document(
        &who,
        &room,
        &doc,
        &format!("{PAGES}\nmore\n"),
        &room.print(&doc),
    );
    does(
        &room,
        Op::DocLock {
            id: told_of(&room, &doc),
        },
    );
    let of_doc = save(&room, &who, PAGE, whole["draft"].as_str().unwrap());
    let of_entry = save(&room, &who, PAGE, &draft);
    assert_eq!(of_entry, of_doc);
}

#[test]
fn neither_the_year_nor_the_words_of_a_task_take_an_entry() {
    let room = room();
    let who = writes();
    let page = diary(&room, &who, "start");
    let year = {
        let now = held(&room.session);
        let page = now.state.papers().find(|one| one.file == page).unwrap();
        now.state.docs[&page.page_of.unwrap()].file.clone()
    };
    let task = Ulid::generate();
    does(
        &room,
        Op::TaskAdd {
            id: task,
            d: TaskAdd::new("A task", "a0"),
        },
    );
    let words = {
        let mut now = held(&room.session);
        let (root, device) = (now.paths.docs(), now.config.device_id.clone());
        let made = docs::create(&root, &device, PAGES).unwrap();
        let d = DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: None,
            said: None,
            file: made.id.clone(),
            order: made.id.clone(),
            folder: None,
            page_of: None,
            task_of: Some(task),
            edited: None,
            born_open: false,
        };
        let id = Ulid::generate();
        now.commit(Op::DocAdd { id, d }).unwrap();
        made.id
    };
    for doc in [&year, &words] {
        let body = room.body(doc);
        let lines: Vec<&str> = body.lines().collect();
        let ids = room.at(&who, PAGE, |desk| {
            let now = held(desk.kept.session);
            let kept = now.state.docs.values().find(|one| one.file == *doc)?;
            let by = Cut::of(policy::class_unread(&now.state, kept), &body);
            let read = now.entries_as_they_are(kept, &body, by);
            Some(
                read.named
                    .iter()
                    .map(|one| one.id.clone())
                    .collect::<Vec<_>>(),
            )
        });
        let ids = ids.unwrap_or_default();
        for id in ids.iter().map(String::as_str).chain(["e000000000"]) {
            let args = said!({ "to": in_doc(doc, id), "text": "mine", "was": "same" });
            let as_doc = room.call(
                &who,
                TYPED,
                "drafts.hold",
                said!({ "to": of(doc), "text": "mine", "was": body }),
            );
            let entry = room.call(&who, TYPED, "drafts.hold", args);
            eprintln!(
                "{doc} {id}: {entry:?} / {as_doc:?} of {} lines",
                lines.len()
            );
            if let Ok(one) = entry {
                let _ = save(&room, &who, TYPED, one["draft"].as_str().unwrap());
            }
        }
        if doc == &year {
            assert_eq!(room.body(doc), body);
        }
    }
}

#[test]
fn a_false_was_takes_out_no_word_of_another_that_it_does_not_name() {
    let room = room();
    let who = writes();
    let mut wrong = Vec::new();
    for (was, text) in [
        ("", "mine"),
        ("first", "mine"),
        ("nothing like it", "mine"),
        ("nothing\n\nlike it", ""),
        ("second", "second"),
    ] {
        let doc = room.doc(PAGES);
        let one = nth(&room, &who, &doc, 0);
        let args = said!({ "to": in_doc(&doc, &one.id), "text": text, "was": was });
        let held = room.call(&who, PAGE, "drafts.hold", args).unwrap();
        let saved = save(&room, &who, PAGE, held["draft"].as_str().unwrap());
        let body = room.body(&doc);
        let whole = ["first", "second"]
            .into_iter()
            .filter(|one| !was.contains(one))
            .all(|one| body.contains(one));
        if !whole {
            wrong.push(format!("{was:?} {text:?}: {saved:?}\n{body}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn an_answer_of_done_means_the_document_says_the_words() {
    let mut wrong = Vec::new();
    for text in [
        "  first",
        "    first\n\nsecond",
        "first\n\nsecond\n\n",
        "---\n\nfirst\n\n---",
        "---\na: b\n---\n\nfirst",
        "# Top\n\nfirst",
        "Top\n===\n\nfirst",
        "> [!IDEA] x\n> y",
        "**2026-12-26 11:30** · Helper\n\nfirst",
        "## 30 of it\n\nfirst",
        "first\r\n\r\nsecond, mine",
        "first\u{a0}\n\u{a0}\nsecond",
        "- a\n    - b\n\n      c",
        "<div>\nfirst",
    ] {
        for days in [false, true] {
            let room = room();
            let who = writes();
            let doc = match days {
                true => diary(&room, &who, "first\n\nsecond"),
                false => room.doc(PAGES),
            };
            let one = nth(&room, &who, &doc, 0);
            let draft = holds(&room, &who, TYPED, (&doc, &one.id), text, &one.print);
            let Ok(saved) = save(&room, &who, TYPED, &draft) else {
                assert_eq!(held_texts(&room, &who).len(), 1, "{text:?}");
                continue;
            };
            if saved["answer"] != "done" {
                continue;
            }
            let body = room.body(&doc);
            let lines = |text: &str| -> Vec<String> {
                text.lines()
                    .map(|one| one.trim_end().trim_start_matches('#').to_owned())
                    .filter(|one| !one.trim().is_empty())
                    .collect()
            };
            let (said, there) = (lines(text), lines(&body));
            if !there.windows(said.len()).any(|some| some == said) {
                wrong.push(format!("days {days} {text:?}\n{body}"));
            }
            let second = holds(
                &room,
                &who,
                TYPED,
                (&doc, &one.id),
                text,
                saved["print"].as_str().unwrap_or_default(),
            );
            let _ = save(&room, &who, TYPED, &second);
            if room.body(&doc) != body {
                wrong.push(format!("again, days {days} {text:?}\n{}", room.body(&doc)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }
}

fn flat(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn words(text: &str) -> BTreeSet<String> {
    let all = text.split_whitespace().filter(|one| one.starts_with('w'));
    all.map(str::to_owned).collect()
}

fn typed(dice: &mut Dice, text: &str, word: &str) -> String {
    let mut parts: Vec<String> = text.split("\n\n").map(str::to_owned).collect();
    let at = dice.roll(parts.len());
    match dice.roll(4) {
        0 => parts.insert(at + 1, word.to_owned()),
        1 => parts[at] = format!("{word} {}", parts[at]),
        _ => parts[at] = format!("{} {word}", parts[at]),
    }
    parts.join("\n\n")
}

/// The part of a document that has that mark, and which other marks are there.
fn part_of(body: &str, mark: &str, kind: As) -> Option<String> {
    let body = flat(body);
    let start = match kind {
        As::Notes => "\n> [!IDEA]",
        _ => "\n## ",
    };
    body.split(start)
        .skip(1)
        .find(|one| one.split_whitespace().any(|one| one == mark))
        .map(str::to_owned)
}

struct Sheet {
    who: usize,
    name: String,
    entry: String,
    mark: String,
    text: String,
    print: String,
    draft: Option<String>,
}

fn blocks_of(body: &str, kind: As) -> (String, Vec<String>) {
    let start = match kind {
        As::Notes => "\n> [!IDEA]",
        _ => "\n## ",
    };
    let mut all: Vec<String> = Vec::new();
    let mut rest = body;
    let first = rest.find(start).unwrap_or(rest.len());
    let head = rest[..first].to_owned();
    rest = &rest[first..];
    while !rest.is_empty() {
        let next = rest[1..].find(start).map_or(rest.len(), |at| at + 1);
        all.push(rest[..next].to_owned());
        rest = &rest[next..];
    }
    (head, all)
}

fn mark_in(text: &str) -> String {
    let mut all = text.split_whitespace();
    all.find(|one| one.len() == 3 && one.starts_with("m0"))
        .unwrap_or_default()
        .to_owned()
}

fn sheet_on(
    room: &Room,
    all: &[Installed],
    (who, name): (usize, &str),
    (doc, kind): (&str, As),
    dice: &mut Dice,
) -> Option<Sheet> {
    let page = Page::one(name);
    let listing = listed(room, &all[who], doc);
    let entries: Vec<One> = listing
        .iter()
        .filter_map(|one| read_one(room, &all[who], doc, one["entry"].as_str()?))
        .collect();
    if entries.is_empty() {
        return None;
    }
    let one = entries[dice.roll(entries.len())].clone();
    let part = listing
        .iter()
        .find(|other| other["entry"] == one.id.as_str())
        .unwrap();
    let mark = match kind {
        As::Notes => mark_in(part["heading"].as_str().unwrap()),
        _ => mark_in(&one.words),
    };
    let mut sheet = Sheet {
        who,
        name: name.to_owned(),
        entry: one.id.clone(),
        mark,
        text: one.words,
        print: one.print,
        draft: None,
    };
    let left = room
        .call(&all[who], page, "drafts.get", in_doc(doc, &one.id))
        .unwrap();
    let left = left["items"].as_array().unwrap();
    if let Some(one) = left.last().filter(|_| dice.roll(3) > 0) {
        sheet.text = one["text"].as_str().unwrap().to_owned();
        sheet.print = one["print"].as_str().unwrap().to_owned();
        sheet.draft = one["draft"].as_str().map(str::to_owned);
    }
    Some(sheet)
}

fn crossed(seed: u64, steps: usize, names: bool) -> Result<usize, String> {
    let mut room = room();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let kind = [As::Headings, As::Notes][seed as usize % 2];
    let crlf = seed.is_multiple_of(3);
    let ended = |text: &str| match crlf {
        true => flat(text).replace('\n', "\r\n"),
        false => flat(text),
    };
    let start = match kind {
        As::Notes => {
            "---\nview: notes\n---\n\n# B\n\n> [!IDEA] m01\n> a\n>\n> b\n\n> [!IDEA] m02\n> a\n>\n> b\n\n> [!IDEA] m03\n> a\n\n> [!IDEA] m04\n> a\n".to_owned()
        }
        _ => "# B\n\n## S\n\nm01\n\na\n\nb\n\n## S\n\nm02\n\na\n\nb\n\n> [!IDEA] n\n> stays\n\n## T\n\nm03\n\na\n\n## U\n\nm04\n".to_owned(),
    };
    let doc = room.doc(&ended(&start));
    let all = ["scribe", "other"].map(named_so);
    let mut sheets: Vec<Sheet> = Vec::new();
    let mut owed: BTreeSet<(String, String)> = BTreeSet::new();
    let mut away: Vec<String> = Vec::new();
    let (mut count, mut landed) = (0, 0);
    let mut story: Vec<String> = Vec::new();
    for _ in 0..steps {
        let many = sheets.len();
        let at = dice.roll(many.max(1));
        let roll = if many == 0 { 0 } else { dice.roll(34) };
        match roll {
            0..4 if many < 5 => {
                count += 1;
                let who = dice.roll(2);
                let name = format!("sheet{count}");
                let Some(sheet) = sheet_on(&room, &all, (who, &name), (&doc, kind), &mut dice)
                else {
                    continue;
                };
                story.push(format!(
                    "{name} of {who} opens {} {:?}",
                    sheet.mark, sheet.text
                ));
                sheets.push(sheet);
            }
            0..13 => {
                count += 1;
                let sheet = &mut sheets[at];
                let word = format!("w{count:04}{}", sheet.mark);
                sheet.text = typed(&mut dice, &sheet.text, &word);
                story.push(format!("{} types {:?}", sheet.name, sheet.text));
            }
            13..22 => {
                let sheet = &mut sheets[at];
                let held = try_hold(
                    &room,
                    &all[sheet.who],
                    Page::one(&sheet.name),
                    (&doc, &sheet.entry),
                    &sheet.text,
                    &sheet.print,
                    sheet.draft.as_deref(),
                );
                story.push(format!("{} holds {held:?}", sheet.name));
                let one = match held {
                    Ok(one) => one,
                    Err(_) if read_one(&room, &all[sheet.who], &doc, &sheet.entry).is_none() => {
                        continue;
                    }
                    Err(why) => {
                        return Err(format!("{seed}: refused {why:?}\n{}", story.join("\n")));
                    }
                };
                owed.extend(
                    words(&sheet.text)
                        .into_iter()
                        .map(|one| (one, sheet.mark.clone())),
                );
                sheet.draft = one["draft"].as_str().map(str::to_owned);
                if dice.roll(2) == 0 {
                    sheet.text = one["text"].as_str().unwrap().to_owned();
                    sheet.print = one["print"].as_str().unwrap().to_owned();
                }
            }
            22..25 => {
                let sheet = &mut sheets[at];
                let Some(draft) = sheet.draft.clone() else {
                    continue;
                };
                let kept = room.drafts.one(&key_of(&whose(&all[sheet.who])), &draft);
                let page = Page::one(&sheet.name);
                let saved = save(&room, &all[sheet.who], page, &draft);
                story.push(format!("{} saves {draft}: {saved:?}", sheet.name));
                let Ok(saved) = saved.filter_done() else {
                    continue;
                };
                landed += 1;
                let part = part_of(&room.body(&doc), &sheet.mark, kind).unwrap_or_default();
                let first = kept.is_ok();
                if let Ok(kept) = kept
                    && !words(&kept.text).is_subset(&words(&part))
                {
                    return Err(format!(
                        "{seed}: done and not there {:?}\n{part}\n{}",
                        kept.text,
                        story.join("\n")
                    ));
                }
                match dice.roll(3) {
                    0 => {
                        let now = read_one(&room, &all[sheet.who], &doc, &sheet.entry).unwrap();
                        if words(&sheet.text).is_subset(&words(&now.words)) {
                            let key = key_of(&whose(&all[sheet.who]));
                            for one in listed(&room, &all[sheet.who], &doc) {
                                let print = one["print"].as_str().unwrap();
                                room.drafts.read_again(&key, &sheet.name, print);
                            }
                            sheet.text = now.words;
                            sheet.print = now.print;
                            sheet.draft = None;
                            story.push(format!("{} reads again {:?}", sheet.name, sheet.text));
                        }
                    }
                    1 if first || !names => {
                        sheet.print = saved["print"].as_str().unwrap().to_owned();
                        sheet.draft = sheet.draft.take().filter(|_| names);
                        story.push(format!("{} goes on from its print", sheet.name));
                    }
                    _ => {}
                }
            }
            25..27 => {
                let sheet = sheets.remove(at);
                room.closes(&all[sheet.who], &sheet.name);
                story.push(format!("{} closes", sheet.name));
            }
            27..29 => {
                count += 1;
                let who = &all[dice.roll(2)];
                let entries = listed(&room, who, &doc);
                let one = &entries[dice.roll(entries.len())];
                let one = read_one(&room, who, &doc, one["entry"].as_str().unwrap()).unwrap();
                let (head, blocks) = blocks_of(&flat(&room.body(&doc)), kind);
                let at = dice.roll(blocks.len());
                let mut blocks = blocks;
                let mark = mark_in(&blocks[at]);
                let word = format!("w{count:04}{mark}");
                blocks[at] = match kind {
                    As::Notes => blocks[at].replacen("\n> a", &format!("\n> a {word}"), 1),
                    _ => blocks[at].replacen(&mark, &format!("{mark} {word}"), 1),
                };
                room.else_writes(&doc, &ended(&(head + &blocks.concat())));
                if room.body(&doc).contains(&word) {
                    owed.insert((word.clone(), mark));
                }
                story.push(format!("else writes {word}, not {}", one.id));
            }
            29 | 30 => {
                let (head, mut blocks) = blocks_of(&flat(&room.body(&doc)), kind);
                let last = blocks.len() - 1;
                if !blocks[last].ends_with("\n\n") && !blocks[last].ends_with("\n") {
                    blocks[last].push('\n');
                }
                let from = dice.roll(blocks.len());
                let one = blocks.remove(from);
                let to = dice.roll(blocks.len() + 1);
                blocks.insert(to, one);
                room.else_writes(&doc, &ended(&(head + &blocks.concat())));
                story.push(format!("moved {from} to {to}"));
            }
            31 => {
                let (head, mut blocks) = blocks_of(&flat(&room.body(&doc)), kind);
                if let Some(back) = away.pop() {
                    let to = dice.roll(blocks.len() + 1);
                    owed.extend(words(&back).into_iter().map(|one| (one, mark_in(&back))));
                    story.push(format!("{} put back at {to}", mark_in(&back)));
                    blocks.insert(to, back);
                } else if blocks.len() > 2 {
                    let gone = blocks.remove(dice.roll(blocks.len()));
                    let there = words(&gone);
                    owed.retain(|(word, _)| !there.contains(word));
                    story.push(format!("{} taken out", mark_in(&gone)));
                    away.push(gone);
                }
                room.else_writes(&doc, &ended(&(head + &blocks.concat())));
            }
            32 => {
                let named = sheets[at].draft.clone();
                if let Some(draft) = named
                    && dice.roll(2) == 0
                {
                    let landed = entry_written_and_cut(&room, &all[sheets[at].who], &draft);
                    story.push(format!("{draft} written {landed}"));
                }
                sheets.clear();
                room.again();
                for who in &all {
                    room.begins(who);
                }
                story.push("cut".into());
            }
            _ => {}
        }
        let body = room.body(&doc);
        let mut kept = BTreeSet::new();
        for who in &all {
            for text in held_texts(&room, who) {
                kept.extend(words(&text));
            }
        }
        let told = |what: &str| {
            Err(format!(
                "{seed} {kind:?}: {what}\n{}\n{body}",
                story.join("\n")
            ))
        };
        let there = words(&body);
        for (word, mark) in &owed {
            if !there.contains(word) && !kept.contains(word) {
                return told(&format!("lost {word}"));
            }
            if there.contains(word)
                && !part_of(&body, mark, kind).is_some_and(|part| words(&part).contains(word))
            {
                return told(&format!("{word} is in another entry"));
            }
        }
        if let Some(twice) = there
            .iter()
            .find(|one| body.matches(one.as_str()).count() > 1)
        {
            return told(&format!("{twice} twice"));
        }
        if body != ended(&body) {
            return told("the ends of its lines changed");
        }
        if kind == As::Headings
            && part_of(&body, "m02", kind).is_some_and(|part| !part.contains("> stays"))
        {
            return told("the note went");
        }
    }
    Ok(landed)
}

trait Done {
    fn filter_done(self) -> Answer;
}

impl Done for Answer {
    fn filter_done(self) -> Answer {
        self.and_then(|one| match one["answer"] == "done" {
            true => Ok(one),
            false => Err(Refused::Changed),
        })
    }
}

fn at_random(names: bool) {
    let all: Vec<Result<usize, String>> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..4u64)
            .map(|hand| {
                scope.spawn(move || {
                    let mine = (1..=320u64).filter(|seed| seed % 4 == hand);
                    mine.map(|seed| crossed(seed, 70, names))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let all = hands.into_iter().flat_map(|one| one.join().unwrap());
        all.collect()
    });
    let landed: usize = all.iter().filter_map(|one| one.as_ref().ok()).sum();
    let mut wrong: Vec<String> = all.into_iter().filter_map(Result::err).collect();
    eprintln!("{landed} saves went in");
    wrong.sort_by_key(String::len);
    let each: Vec<&str> = wrong.iter().filter_map(|one| one.lines().next()).collect();
    assert!(
        wrong.is_empty(),
        "{} of 320: {each:#?}\nthe shortest: {}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn entries_typed_at_random_by_pages_that_name_it_and_save_it_once_lose_no_word_and_mix_none() {
    at_random(true);
}

#[test]
fn entries_typed_at_random_by_pages_that_name_none_after_a_save_lose_no_word_and_mix_none() {
    at_random(false);
}

#[test]
fn a_new_entry_that_could_never_go_in_a_page_of_the_diary_is_not_held() {
    let room = room();
    let who = writes();
    let page = diary(&room, &who, "words");
    let args = said!({ "to": { "doc": page }, "text": "Rye" });
    let held = room.call(&who, PAGE, "drafts.hold", args);
    assert_eq!(held, Err(Refused::Unfit));
    assert!(room.texts(&who).is_empty());
}
