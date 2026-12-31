use std::sync::Barrier;

use super::*;
use crate::merge::bytes::{joined, written_over};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }
}

#[test]
fn in_a_text_that_ends_lines_both_ways_the_lines_nobody_touched_keep_their_end() {
    let there = "one\r\ntwo\r\nthree\n\nfour\n";
    let typed = "one\ntwo!\nthree\n\nfour\n";
    assert_eq!(
        written_over(there, typed),
        "one\r\ntwo!\r\nthree\n\nfour\n",
        "only `two` was touched"
    );
}

#[test]
fn a_loose_list_does_not_change_the_end_of_every_other_line() {
    let there = "first\r\n\r\n- a\r\n\r\n- b\n\nlast\r\n";
    let typed = "first\n\n- a\n\n- b\n\n- c\n\nlast\n";
    let whole = written_over(there, typed);
    assert!(
        whole.starts_with("first\r\n\r\n- a\r\n\r\n") && whole.ends_with("last\r\n"),
        "{whole:?}"
    );
}

#[test]
fn putting_in_and_taking_out_changes_no_gap_nobody_touched() {
    const GAPS: [&str; 4] = ["\n\n", "\n\n\n", "\n \n", "\n\n\n\n\n"];
    let mut dice = Dice(0x5DEE_CE66_D1CE_4E5B);
    let mut joins = 0;
    for turn in 0..6000 {
        let many = 6 + dice.roll(8);
        let parts: Vec<(String, &str)> = (0..many)
            .map(|nth| (format!("b{nth}"), GAPS[dice.roll(4)]))
            .collect();
        let mine_at = dice.roll(many / 2 - 1);
        let there_at = many / 2 + 1 + dice.roll(many - many / 2 - 1);
        let swapped = dice.roll(2) == 0;
        let (mine_at, there_at) = match swapped {
            true => (there_at, mine_at),
            false => (mine_at, there_at),
        };
        let (mine_does, there_does) = (dice.roll(3), dice.roll(3));
        let (front, tail) = (
            ["", "\u{feff}", "---\ntag: a\n---\n\n", "\n\n"][dice.roll(4)],
            ["", "\n", "\n\n\n"][dice.roll(3)],
        );
        let text = |mine: bool, there: bool| {
            let mut out: Vec<(String, &str)> = Vec::new();
            for (nth, (block, gap)) in parts.iter().enumerate() {
                let does = match nth {
                    _ if mine && nth == mine_at => Some(("mine", mine_does)),
                    _ if there && nth == there_at => Some(("there", there_does)),
                    _ => None,
                };
                match does {
                    None => out.push((block.clone(), gap)),
                    Some((who, 0)) => out.push((format!("{block} {who}"), gap)),
                    Some((who, 1)) => {
                        out.push((block.clone(), gap));
                        out.push((format!("{who} new"), gap));
                    }
                    Some(_) => {}
                }
            }
            let last = out.len() - 1;
            let all = out.iter().enumerate().map(|(nth, (block, gap))| {
                format!("{block}{}", if nth == last { tail } else { gap })
            });
            format!("{front}{}", all.collect::<String>())
        };
        let (base, mine, there) = (text(false, false), text(true, false), text(false, true));
        let Some(whole) = joined(&base, &mine, &there) else {
            continue;
        };
        joins += 1;
        assert_eq!(
            whole,
            text(true, true),
            "{turn}\n{base:?}\n{mine:?}\n{there:?}"
        );
    }
    assert!(joins > 5000, "only {joins} joined");
}

#[test]
fn a_page_that_goes_back_to_the_words_it_was_set_apart_from_goes_on_with_them() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let was = base("one\n");
    let hold = |who: &str, id: Option<&str>, text: &str, second| {
        drafts
            .hold(PLUGIN, who, says(id, &doc(), text, Some(&was)), at(second))
            .unwrap()
            .draft
    };
    let first = hold("first", None, "first\n", 1);
    let apart = hold("second", Some(&first.id), "second\n", 2);
    assert_ne!(first.id, apart.id);
    drafts.drop(PLUGIN, &apart.id).unwrap();

    let left = drafts.all(PLUGIN, "second").unwrap().remove(0);
    assert_eq!(left.id, first.id);
    let print = left.print();
    let to = doc();
    let said = Holding {
        print: Some(&print),
        ..says(Some(&left.id), &to, "first and on\n", None)
    };
    let next = drafts.hold(PLUGIN, "second", said, at(3)).unwrap().draft;

    assert_eq!(texts(room.path()), ["first and on\n"]);
    assert_eq!(next.id, first.id);
    assert_eq!(
        landing(&next, Some("one\n")),
        Landing::Takes("first and on\n".into())
    );
}

#[test]
fn words_held_before_their_document_was_there_go_in_it_once_it_is() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let first = drafts
        .hold(PLUGIN, "page", says(None, &new(), "words\n", None), at(1))
        .unwrap();
    let was = base("title\n");
    let moved = drafts
        .hold(
            PLUGIN,
            "page",
            says(Some(&first.draft.id), &doc(), "words\n", Some(&was)),
            at(2),
        )
        .unwrap();
    assert_eq!(moved.draft.to, doc());
    assert_eq!(
        landing(&moved.draft, Some("title\n")),
        Landing::Takes("words\n".into())
    );
}

#[test]
fn a_block_whose_words_went_in_without_their_last_line_end_is_still_known() {
    let room = tempfile::tempdir().unwrap();
    let drafts = again(room.path());
    let hold = |id: Option<&str>, text: &str, second| {
        let was = base("one\n");
        drafts
            .hold(
                PLUGIN,
                "page",
                says(id, &block(0), text, Some(&was)),
                at(second),
            )
            .unwrap()
            .draft
    };
    let first = hold(None, "mine", 1);
    drafts
        .sending(PLUGIN, &first.id, sent("mine", block(0)))
        .unwrap();
    hold(Some(&first.id), "mine and more", 2);
    let left = drafts.landed(PLUGIN, &first.id, None).unwrap().unwrap();
    // As a block is written: its last line always ends.
    let now = block_now(&left, "```board\nmine\n```\n");
    assert_eq!(
        landing(&left, now.as_deref()),
        Landing::Takes("mine and more".into())
    );
}

/// `left_behind` runs on a keeper of its own while the one of the app may still take a last word.
#[test]
fn a_word_answered_for_while_its_plugin_is_removed_is_somewhere() {
    let mut lost = Vec::new();
    for turn in 0..80 {
        let room = tempfile::tempdir().unwrap();
        let drafts = again(room.path());
        let was = base("one\n");
        let first = drafts
            .hold(PLUGIN, "page", says(None, &doc(), "a\n", Some(&was)), at(1))
            .unwrap();
        let id = first.draft.id;
        let start = Barrier::new(2);
        let answered = std::thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                let _ = again(room.path()).left_behind(PLUGIN);
            });
            start.wait();
            for _ in 0..(turn % 40) * 40 {
                std::hint::spin_loop();
            }
            let held = drafts.hold(
                PLUGIN,
                "page",
                says(Some(&id), &doc(), "a last\n", Some(&was)),
                at(2),
            );
            // Refused, the page says it again.
            held.is_ok()
        });
        let after = again(room.path());
        let mut all = after.all(PLUGIN, "later").unwrap();
        all.extend(after.left().unwrap());
        if answered && !all.iter().any(|one| one.text == "a last\n") {
            lost.push(turn);
        }
    }
    assert!(lost.is_empty(), "lost in {} of 80 turns", lost.len());
}

#[test]
fn a_hand_never_comes_back_through_joins_landings_or_going_apart() {
    let mut dice = Dice(0x1234_5678_9ABC_DEF1);
    for turn in 0..400 {
        let room = tempfile::tempdir().unwrap();
        let mut drafts = again(room.path());
        let was = base("p0\n\np1\n\np2\n");
        let mut texts_of = [was.text.clone(), was.text.clone(), was.text.clone()];
        let mut prints: [Option<String>; 3] = [None, None, None];
        let mut ids: [Option<String>; 3] = [None, None, None];
        let mut others: Vec<String> = Vec::new();
        for step in 0..14 {
            let who = dice.roll(3);
            let word = format!("w{step:02}");
            let hand = dice.roll(3) > 0;
            if !hand {
                others.push(word.clone());
            }
            let mut parts: Vec<String> = texts_of[who].split("\n\n").map(str::to_owned).collect();
            let at_part = dice.roll(parts.len());
            parts[at_part] = format!("{word} {}", parts[at_part]);
            texts_of[who] = parts.join("\n\n");
            let to = doc();
            let name = format!("page{who}");
            let said = Holding {
                print: Some(prints[who].as_deref().unwrap_or(&was.print)),
                by: match hand {
                    true => By {
                        hand: Some("diary".into()),
                        shown: None,
                        talks: false,
                    },
                    false => By::default(),
                },
                ..says(ids[who].as_deref(), &to, &texts_of[who], Some(&was))
            };
            let held = drafts.hold(PLUGIN, &name, said, at(step)).unwrap().draft;
            if dice.roll(2) == 0 {
                texts_of[who].clone_from(&held.text);
                prints[who] = Some(held.print());
            }
            ids[who] = Some(held.id);
            if dice.roll(6) == 0 {
                drafts = again(room.path());
            }
            for one in again(room.path()).all(PLUGIN, "looks").unwrap() {
                let theirs = others.iter().find(|word| one.text.contains(*word));
                assert!(
                    one.by.hand.is_none() || theirs.is_none(),
                    "{turn} {step}: {theirs:?} passes for the person's in {:?}",
                    one.text
                );
            }
        }
    }
}

#[test]
fn a_page_whose_words_only_hold_the_letters_of_a_draft_does_not_take_its_lines_out() {
    for (first, second) in [
        ("art\n\none\n", "start the party\n\none\n"),
        ("one\n\nart\n", "one, and art of mine\n"),
        ("one\n\na\n", "a dog\n\none\n"),
    ] {
        let room = tempfile::tempdir().unwrap();
        let drafts = again(room.path());
        let was = base("one\n");
        let held = drafts
            .hold(
                PLUGIN,
                "first",
                says(None, &doc(), first, Some(&was)),
                at(1),
            )
            .unwrap();
        // It was given the draft, and goes on from the document.
        drafts.all(PLUGIN, "second").unwrap();
        let to = doc();
        let said = Holding {
            print: Some(&was.print),
            ..says(Some(&held.draft.id), &to, second, Some(&was))
        };
        drafts.hold(PLUGIN, "second", said, at(2)).unwrap();
        let word = first.replace("one", "").trim().to_owned();
        let all = texts(room.path());
        let there = |text: &String| text.lines().any(|line| line.trim() == word);
        assert!(all.iter().any(there), "{first:?} {second:?}: {all:?}");
    }
}

#[test]
fn a_page_that_takes_another_draft_by_its_print_goes_on_from_it() {
    for lands in [false, true] {
        let room = tempfile::tempdir().unwrap();
        let drafts = again(room.path());
        let (was, to) = (base("one line\n"), doc());
        let theirs = says(None, &to, "one line of a\n", Some(&was));
        let theirs = drafts.hold(PLUGIN, "a", theirs, at(1)).unwrap().draft;
        let mine = says(Some(&theirs.id), &to, "one line of b\n", Some(&was));
        let mine = drafts.hold(PLUGIN, "b", mine, at(2)).unwrap().draft;
        assert_ne!(mine.id, theirs.id);
        if lands {
            let sent = sent("one line of b\n", doc());
            drafts.sending(PLUGIN, &mine.id, sent).unwrap();
            drafts.landed(PLUGIN, &mine.id, None).unwrap();
        }
        drafts.all(PLUGIN, "b").unwrap();
        let print = theirs.print();
        let mut said = says(Some(&theirs.id), &to, "one line of a, and on\n", None);
        said.print = Some(&print);
        let held = drafts.hold(PLUGIN, "b", said, at(9)).unwrap().draft;
        assert_eq!(held.id, theirs.id, "landed: {lands}");
        assert!(held.base.is_some(), "landed: {lands}");
    }
}
