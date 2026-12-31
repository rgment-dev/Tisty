use std::collections::BTreeSet;

use jiff::ToSpan;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use serde_json::json;

use super::*;
use crate::event::{
    DeviceId, DeviceKind, DocAdd, Draft, DraftFile, DraftMade, Event, FolderAdd, Op,
    Proposal as Offered,
};
use crate::merge::lines::Hand;
use crate::merge::{Pick, blocks};
use crate::state::State;

fn desk() -> (tempfile::TempDir, Paths, Shelf) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path().join("data"), dir.path().join("config"));
    let shelf = Shelf::of(&paths);
    (dir, paths, shelf)
}

fn at(seconds: i64) -> Timestamp {
    "2027-01-10T10:00:00Z".parse::<Timestamp>().unwrap() + seconds.seconds()
}

fn published(plugin: &str) -> Whose {
    Whose {
        plugin: plugin.into(),
        loose: false,
    }
}

fn by_hand(plugin: &str) -> Whose {
    Whose {
        plugin: plugin.into(),
        loose: true,
    }
}

fn some_doc() -> Thing {
    Thing::Doc(Ulid::generate())
}

fn changing<'a>(
    by: &'a Whose,
    of: &'a Thing,
    now: &'a str,
    read: &'a str,
    text: &'a str,
) -> Asked<'a> {
    Asked {
        by,
        of: Some(of),
        text,
        now: Some(now),
        read: Some(read),
        why: None,
        at: at(0),
        through: None,
        taken: None,
        instead: None,
    }
}

fn making<'a>(by: &'a Whose, text: &'a str) -> Asked<'a> {
    Asked {
        by,
        of: None,
        text,
        now: None,
        read: None,
        why: None,
        at: at(0),
        through: None,
        taken: None,
        instead: None,
    }
}

fn put(shelf: &Shelf, asked: &Asked<'_>) -> Ulid {
    match shelf.propose(asked).unwrap() {
        Proposed::As(id) => id,
        other => panic!("not kept: {other:?}"),
    }
}

fn card(id: Ulid, by: &Whose, of: Option<Thing>, text: &str, bytes: u64) -> Card {
    Card {
        id,
        by: by.clone(),
        of,
        title: "seeded".into(),
        why: None,
        at: at(0),
        print: print_of_text(text),
        base: None,
        bytes,
        agreed: None,
        through: None,
        taken: None,
        left: false,
    }
}

fn seeded(shelf: &Shelf, by: &Whose, of: Option<Thing>, text: &str, bytes: u64) -> Ulid {
    let id = Ulid::generate();
    shelf
        .laid(&card(id, by, of, text, bytes), text, None)
        .unwrap();
    id
}

fn waiting(shelf: &Shelf) -> BTreeSet<Ulid> {
    shelf.cards().unwrap().iter().map(|one| one.id).collect()
}

fn files_in(shelf: &Shelf) -> BTreeSet<String> {
    std::fs::read_dir(&shelf.folder)
        .map(|all| {
            all.map(|one| one.unwrap().file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_change_over_a_document_or_an_entry_keeps_the_words_and_what_they_were_written_over() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let id = Ulid::generate();
    for of in [Thing::Doc(id), Thing::Entry(id, "2027-01-10".into())] {
        let read = print_of_text("before\n");
        let asked = Asked {
            why: Some("tidier"),
            at: at(5),
            ..changing(&by, &of, "before\n", &read, "# After\n")
        };
        let kept = shelf.read(put(&shelf, &asked)).unwrap();

        assert_eq!(kept.text, "# After\n");
        assert_eq!(kept.base.as_deref(), Some("before\n"));
        assert_eq!(kept.card.of, Some(of));
        assert_eq!(kept.card.title, "After");
        assert_eq!(kept.card.why.as_deref(), Some("tidier"));
        assert_eq!(kept.card.at, at(5));
        assert_eq!(kept.card.print, print_of_text("# After\n"));
        assert_eq!(kept.card.base, Some(read));
        assert_eq!(kept.card.bytes, 15);
    }
}

#[test]
fn something_new_can_go_in_a_folder_or_nowhere_and_has_no_base() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let folder = Thing::Folder(Ulid::generate());
    for of in [None, Some(folder)] {
        let asked = Asked {
            of: of.as_ref(),
            ..making(&by, "fresh\n")
        };
        let kept = shelf.read(put(&shelf, &asked)).unwrap();

        assert_eq!(kept.base, None);
        assert_eq!(kept.card.base, None);
        assert_eq!(kept.card.of, of);
        assert_eq!(kept.card.bytes, 6);
    }
}

#[test]
fn a_change_saying_what_is_already_there_leaves_nothing_to_decide() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let of = some_doc();
    let read = print_of_text("same\n");

    let asked = changing(&by, &of, "same\n", &read, "same\n");

    assert_eq!(shelf.propose(&asked).unwrap(), Proposed::Same);
    assert_eq!(files_in(&shelf), BTreeSet::new());
}

#[test]
fn a_change_over_words_the_plugin_did_not_read_is_refused() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let of = some_doc();
    let read = print_of_text("what it read\n");

    let asked = changing(&by, &of, "what it says now\n", &read, "mine\n");

    assert_eq!(shelf.propose(&asked).unwrap(), Proposed::Changed);
    assert_eq!(files_in(&shelf), BTreeSet::new());
}

#[test]
fn what_no_proposal_can_be_about_is_unfit() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let now = "now\n";
    let read = print_of_text(now);
    let doc = some_doc();
    let task = Thing::Task(Ulid::generate());
    let unknown = Thing::Unknown("sheet".into());
    let folder = Thing::Folder(Ulid::generate());
    let asked = |of, now, read| Asked {
        of,
        now,
        read,
        ..making(&by, "words\n")
    };

    for unfit in [
        asked(Some(&task), Some(now), Some(read.as_str())),
        asked(Some(&task), None, None),
        asked(Some(&unknown), Some(now), Some(read.as_str())),
        asked(Some(&unknown), None, None),
        asked(None, Some(now), None),
        asked(None, None, Some(read.as_str())),
        asked(None, Some(now), Some(read.as_str())),
        asked(Some(&folder), Some(now), None),
        asked(Some(&doc), None, None),
        asked(Some(&doc), None, Some(read.as_str())),
    ] {
        assert_eq!(shelf.propose(&unfit).unwrap(), Proposed::Unfit, "{unfit:?}");
    }
    assert_eq!(files_in(&shelf), BTreeSet::new());
}

#[test]
fn words_of_the_longest_length_are_taken_and_one_byte_more_is_too_long() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let fits = "a".repeat(LONGEST);
    let over = "a".repeat(LONGEST + 1);

    assert_eq!(
        shelf.propose(&making(&by, &over)).unwrap(),
        Proposed::TooLong
    );
    assert_eq!(files_in(&shelf), BTreeSet::new());
    let id = put(&shelf, &making(&by, &fits));
    assert_eq!(shelf.read(id).unwrap().text.len(), LONGEST);
}

#[test]
fn the_same_proposal_twice_answers_the_same_id() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let of = some_doc();
    let read = print_of_text("base\n");
    let asked = changing(&by, &of, "base\n", &read, "next\n");

    let first = put(&shelf, &asked);
    let again = put(
        &shelf,
        &Asked {
            at: at(90),
            ..asked
        },
    );

    assert_eq!(first, again);
    assert_eq!(waiting(&shelf), BTreeSet::from([first]));
}

#[test]
fn another_target_base_or_words_is_another_proposal() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let (one, other) = (some_doc(), some_doc());
    let (read, later) = (print_of_text("base\n"), print_of_text("later\n"));

    let ids = BTreeSet::from([
        put(&shelf, &changing(&by, &one, "base\n", &read, "next\n")),
        put(&shelf, &changing(&by, &other, "base\n", &read, "next\n")),
        put(&shelf, &changing(&by, &one, "later\n", &later, "next\n")),
        put(&shelf, &changing(&by, &one, "base\n", &read, "else\n")),
    ]);

    assert_eq!(ids.len(), 4);
    assert_eq!(waiting(&shelf), ids);
}

#[test]
fn a_plugin_that_has_the_most_waiting_is_full_and_others_are_not() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    for n in 0..MOST - 1 {
        seeded(&shelf, &by, None, &format!("{n}\n"), 1);
    }

    let last = put(&shelf, &making(&by, "last\n"));

    assert_eq!(
        shelf.propose(&making(&by, "one more\n")).unwrap(),
        Proposed::Full
    );
    assert_eq!(put(&shelf, &making(&by, "last\n")), last);
    put(&shelf, &making(&by_hand("notes"), "one more\n"));
    put(&shelf, &making(&published("other"), "one more\n"));
    assert_eq!(waiting(&shelf).len(), MOST + 2);
    assert!(shelf.settle(last, true).unwrap());
    put(&shelf, &making(&by, "one more\n"));
}

#[test]
fn a_plugin_is_full_by_the_weight_of_what_waits_and_others_are_not() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let held = seeded(&shelf, &by, None, "heavy\n", ROOM - 10);

    assert_eq!(
        shelf.propose(&making(&by, "0123456789x")).unwrap(),
        Proposed::Full
    );
    let last = put(&shelf, &making(&by, "0123456789"));
    assert_eq!(shelf.propose(&making(&by, "y")).unwrap(), Proposed::Full);
    assert_eq!(put(&shelf, &making(&by, "0123456789")), last);
    put(&shelf, &making(&by_hand("notes"), "y"));
    assert!(shelf.settle(held, true).unwrap());
    put(&shelf, &making(&by, "y"));
}

#[test]
fn the_weight_of_a_change_counts_its_base_too() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    seeded(&shelf, &by, None, "heavy\n", ROOM - 9);
    let of = some_doc();
    let read = print_of_text("12345");

    let asked = changing(&by, &of, "12345", &read, "67890");

    assert_eq!(shelf.propose(&asked).unwrap(), Proposed::Full);
}

#[test]
fn nearly_the_longest_words_add_up_to_full() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let most = ROOM / LONGEST as u64;
    seeded(&shelf, &by, None, "heavy\n", (most - 3) * LONGEST as u64);
    let big = |letter: &str| letter.repeat(LONGEST);

    for letter in ["a", "b", "c"] {
        put(&shelf, &making(&by, &big(letter)));
    }

    assert_eq!(shelf.propose(&making(&by, "d")).unwrap(), Proposed::Full);
}

#[test]
fn only_whoever_proposed_takes_it_back() {
    let (_dir, _paths, shelf) = desk();
    let real = published("notes");
    let loose = by_hand("notes");
    let other = published("other");
    let mine = put(&shelf, &making(&real, "same words\n"));
    let theirs = put(&shelf, &making(&loose, "same words\n"));
    assert_ne!(mine, theirs);

    assert!(!shelf.take_back(mine, &loose).unwrap());
    assert!(!shelf.take_back(mine, &other).unwrap());
    assert!(!shelf.take_back(theirs, &real).unwrap());
    assert!(!shelf.take_back(Ulid::generate(), &real).unwrap());
    assert_eq!(waiting(&shelf), BTreeSet::from([mine, theirs]));

    assert!(shelf.take_back(mine, &real).unwrap());
    assert!(!shelf.take_back(mine, &real).unwrap());
    assert_eq!(waiting(&shelf), BTreeSet::from([theirs]));
}

#[test]
fn settling_removes_the_card_and_both_texts_once() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let of = some_doc();
    let read = print_of_text("base\n");
    let id = put(&shelf, &changing(&by, &of, "base\n", &read, "next\n"));
    assert_eq!(files_in(&shelf).len(), 3);

    assert!(shelf.settle(id, true).unwrap());

    assert_eq!(files_in(&shelf), BTreeSet::from([format!("{id}.ended")]));
    assert!(!shelf.settle(id, true).unwrap());
}

#[test]
fn what_a_plugin_removed_proposed_stays_and_is_of_nobody_that_comes_under_its_id() {
    let (_dir, _paths, shelf) = desk();
    let real = published("notes");
    let one = put(&shelf, &making(&real, "one\n"));
    let decided = put(&shelf, &making(&real, "two\n"));
    assert!(shelf.settle(decided, true).unwrap());
    let loose = put(&shelf, &making(&by_hand("notes"), "one\n"));

    assert_eq!(shelf.left_by(&real).unwrap(), 1);

    assert_eq!(waiting(&shelf), BTreeSet::from([one, loose]));
    assert_eq!(shelf.became(one, &real).unwrap(), Became::Gone);
    assert_eq!(shelf.became(decided, &real).unwrap(), Became::Gone);
    assert!(!shelf.take_back(one, &real).unwrap());
    assert_eq!(shelf.undecided(&real).unwrap(), 0);
    let left = shelf.read(one).unwrap();
    assert_eq!(left.text, "one\n");
    assert_eq!(Waits::from(left.card).by, By::Removed("notes".into()));
    assert_ne!(put(&shelf, &making(&real, "one\n")), one);
    assert!(shelf.settle(one, false).unwrap());
    assert!(!files_in(&shelf).contains(&format!("{one}.ended")));
    assert_eq!(shelf.left_by(&real).unwrap(), 1);
    assert_eq!(shelf.undecided(&by_hand("notes")).unwrap(), 1);
}

#[test]
fn an_empty_shelf_has_nothing_to_tell_or_sweep() {
    let (_dir, _paths, shelf) = desk();

    assert_eq!(shelf.cards().unwrap(), Vec::new());
    assert_eq!(shelf.read(Ulid::generate()), None);
    assert_eq!(shelf.swept(at(0), |_| true).unwrap(), 0);
    assert!(!shelf.settle(Ulid::generate(), true).unwrap());
    assert_eq!(shelf.left_by(&published("notes")).unwrap(), 0);
}

#[test]
fn sweeping_takes_what_is_about_something_erased_and_leaves_the_rest() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let (erased, kept) = (Ulid::generate(), Ulid::generate());
    let on = |of: Option<Thing>, text: &str| seeded(&shelf, &by, of, text, 1);
    on(Some(Thing::Doc(erased)), "doc\n");
    on(Some(Thing::Entry(erased, "day".into())), "entry\n");
    on(Some(Thing::Folder(erased)), "folder\n");
    let stay = BTreeSet::from([on(Some(Thing::Doc(kept)), "kept\n"), on(None, "nowhere\n")]);

    assert_eq!(shelf.swept(at(0), |id| id == erased).unwrap(), 3);

    assert_eq!(waiting(&shelf), stay);
    assert_eq!(files_in(&shelf).len(), 4);
}

#[test]
fn words_no_card_claims_go_once_they_are_older_than_a_day() {
    let (_dir, _paths, shelf) = desk();
    std::fs::create_dir_all(&shelf.folder).unwrap();
    let now = at(0);
    let made = |age: SignedDuration, random: u128| {
        let ms = (now - age).as_millisecond();
        Ulid::from_parts(u64::try_from(ms).unwrap(), random)
    };
    let old = made(UNCLAIMED + SignedDuration::from_millis(1), 1);
    let just = made(UNCLAIMED, 2);
    let young = made(SignedDuration::from_mins(1), 3);
    for id in [old, just, young] {
        for part in [WORDS, BASE] {
            std::fs::write(shelf.at(id, part), "orphan").unwrap();
        }
    }
    std::fs::write(shelf.folder.join("notes.txt"), "not ours").unwrap();

    assert_eq!(shelf.swept(now, |_| false).unwrap(), 0);

    let mut left = BTreeSet::from(["notes.txt".to_string()]);
    for id in [just, young] {
        left.insert(format!("{id}.{WORDS}"));
        left.insert(format!("{id}.{BASE}"));
    }
    assert_eq!(files_in(&shelf), left);
}

#[test]
fn a_card_that_cannot_be_read_is_not_listed_and_stays_with_its_words() {
    let (_dir, _paths, shelf) = desk();
    std::fs::create_dir_all(&shelf.folder).unwrap();
    let id = Ulid::from_parts(1_000, 7);
    for part in [CARD, WORDS, BASE] {
        std::fs::write(shelf.at(id, part), "{ torn").unwrap();
    }

    assert_eq!(shelf.cards().unwrap(), Vec::new());
    assert_eq!(shelf.read(id), None);
    assert!(!shelf.take_back(id, &published("notes")).unwrap());
    assert_eq!(shelf.swept(at(0), |_| true).unwrap(), 0);
    assert_eq!(files_in(&shelf).len(), 3);
}

#[test]
fn words_or_base_changed_or_gone_on_the_disk_read_as_nothing() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let of = some_doc();
    let read = print_of_text("base\n");
    let id = put(&shelf, &changing(&by, &of, "base\n", &read, "next\n"));
    for (part, was) in [(WORDS, "next\n"), (BASE, "base\n")] {
        std::fs::write(shelf.at(id, part), "tampered\n").unwrap();
        assert_eq!(shelf.read(id), None);
        std::fs::remove_file(shelf.at(id, part)).unwrap();
        assert_eq!(shelf.read(id), None);
        std::fs::write(shelf.at(id, part), was).unwrap();
        assert!(shelf.read(id).is_some());
    }
}

#[test]
fn a_shelf_that_cannot_be_read_refuses_to_propose_and_leaves_the_disk_as_it_was() {
    let (_dir, _paths, shelf) = desk();
    std::fs::create_dir_all(shelf.folder.parent().unwrap()).unwrap();
    std::fs::write(&shelf.folder, "a file where the folder goes").unwrap();

    assert!(shelf.cards().is_err());
    assert!(
        shelf
            .propose(&making(&published("notes"), "words\n"))
            .is_err()
    );

    assert!(shelf.folder.is_file());
}

#[test]
fn a_card_that_cannot_be_written_leaves_nothing_waiting() {
    let (_dir, _paths, shelf) = desk();
    let id = Ulid::generate();
    std::fs::create_dir_all(shelf.at(id, CARD)).unwrap();
    let held = card(id, &published("notes"), None, "words\n", 6);

    assert!(shelf.laid(&held, "words\n", Some("base\n")).is_err());

    assert_eq!(shelf.cards().unwrap(), Vec::new());
    assert_eq!(shelf.read(id), None);
    assert_eq!(files_in(&shelf).len(), 3);
    shelf.emptied(id);
    assert_eq!(files_in(&shelf), BTreeSet::from([format!("{id}.{CARD}")]));
}

fn proposal(base: Option<&str>, text: &str) -> Proposal {
    Proposal {
        card: Card {
            base: base.map(print_of_text),
            ..card(Ulid::generate(), &published("notes"), None, text, 0)
        },
        text: text.into(),
        base: base.map(str::to_string),
    }
}

const BASE_WORDS: &str = "one\n\ntwo\n\nthree\n";

fn shown(lands: &Lands) -> (String, Option<String>) {
    (print_of_text(&lands.text), lands.over.clone())
}

fn agreeing(
    proposal: &Proposal,
    now: Option<&str>,
    picks: &[Pick],
    seen: &(String, Option<String>),
) -> std::result::Result<Lands, NotLanded> {
    let shown = Shown {
        text: &seen.0,
        over: seen.1.as_deref(),
    };
    agreed(proposal, now, picks, shown)
}

#[test]
fn something_new_takes_its_words_over_nothing_whatever_is_there() {
    let new = proposal(None, "fresh\n");
    for now in [None, Some("anything\n")] {
        assert_eq!(landing(&new, now), Landing::Takes("fresh\n"));
        assert_eq!(
            lands(&new, now, &[]),
            Ok(Lands {
                text: "fresh\n".into(),
                over: None,
                uneven: false,
            })
        );
    }
}

fn ordinary(text: &str) -> Landing<'static> {
    Landing::Joins(text.into())
}

#[test]
fn a_line_each_side_took_a_different_copy_of_joins_uneven() {
    let change = proposal(Some("A\nx\nA\n"), "A\nx\n");
    let lands = lands(&change, Some("x\nA\n"), &[]).unwrap();
    assert_eq!((lands.text.as_str(), lands.uneven), ("x\n", true));
}

#[test]
fn a_paragraph_each_side_moved_elsewhere_comes_twice_and_is_uneven() {
    let change = proposal(Some("p\n\na\n\nb\n\nc\n"), "a\n\nb\n\nc\n\np\n");
    let lands = lands(&change, Some("a\n\np\n\nb\n\nc\n"), &[]).unwrap();
    let twice = blocks(&lands.text).iter().filter(|one| *one == "p").count();
    assert_eq!((twice, lands.uneven), (2, true));
}

#[test]
fn a_picked_text_says_it_is_uneven_and_an_ordinary_one_does_not() {
    let picked = |base, text, now| {
        let change = proposal(Some(base), text);
        lands(&change, Some(now), &[Pick::Mine]).unwrap()
    };
    let lost = picked("A\nx\nA\nm\nq\n", "A\nx\nm\nQ2\n", "x\nA\nm\nQ1\n");
    assert_eq!((lost.text.as_str(), lost.uneven), ("x\nm\nQ1\n", true));
    let whole = picked("a\nm\nq\n", "A\nm\nQ2\n", "a\nm\nQ1\n");
    assert_eq!((whole.text.as_str(), whole.uneven), ("A\nm\nQ1\n", false));
}

#[test]
fn a_change_lands_by_what_the_thing_says_now() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntwo\n\nTHREE\n");

    assert_eq!(
        landing(&change, Some("one\n\ntwo\n\nTHREE\n")),
        Landing::There
    );
    assert_eq!(
        landing(&change, Some(BASE_WORDS)),
        Landing::Takes("one\n\ntwo\n\nTHREE\n")
    );
    assert_eq!(
        landing(&change, Some("ONE\n\ntwo\n\nthree\n")),
        ordinary("ONE\n\ntwo\n\nTHREE\n")
    );
    let Landing::Torn(pieces) = landing(&change, Some("one\n\ntwo\n\nmine\n")) else {
        panic!("not torn");
    };
    let torn: Vec<_> = pieces.iter().filter(|one| one.hand == Hand::Torn).collect();
    assert_eq!(torn.len(), 1);
    assert_eq!(
        (torn[0].was, torn[0].mine, torn[0].theirs),
        ("three\n", "mine\n", "THREE\n")
    );
    assert_eq!(landing(&change, None), Landing::Lost);
}

#[test]
fn a_document_that_already_holds_all_the_proposal_says_is_there() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntwo\n\nTHREE\n");

    assert_eq!(
        landing(&change, Some("ONE\n\ntwo\n\nTHREE\n")),
        Landing::There
    );
}

#[test]
fn once_the_joining_of_changes_in_place_is_written_the_proposal_is_there() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntwo\n\nTHREE\n");
    let Landing::Joins(whole) = landing(&change, Some("ONE\n\ntwo\n\nthree\n")) else {
        panic!("not joined");
    };

    assert_eq!(landing(&change, Some(&whole)), Landing::There);
}

#[test]
fn a_blank_run_inside_pre_survives_a_joining() {
    let said =
        |first: &str, last: &str| format!("{first}\n\n<pre>\na\n\n\n\nb\n</pre>\n\n{last}\n");
    let base = said("intro", "tail");
    let change = proposal(Some(&base), &said("intro", "theirs"));
    let now = said("mine", "tail");

    assert_eq!(
        landing(&change, Some(&now)),
        ordinary(&said("mine", "theirs"))
    );
}

#[test]
fn a_torn_landing_names_the_other_lines_the_proposal_changes_or_deletes() {
    let base = "one\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n";
    let change = proposal(Some(base), "theirs\n\ntwo\n\nTHREE\n\nfour\n\nsix\n");
    let now = "mine\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n";

    let Landing::Torn(pieces) = landing(&change, Some(now)) else {
        panic!("not torn");
    };

    let theirs: Vec<_> = pieces
        .iter()
        .filter(|one| one.hand == Hand::Theirs)
        .map(|one| (one.was, one.theirs))
        .collect();
    assert_eq!(theirs, vec![("three\n", "THREE\n"), ("\nfive\n", "")]);
}

#[test]
fn two_changes_of_the_front_matter_are_torn() {
    let said = |who: &str| format!("---\nstate: {who}\n---\n\nbody\n");
    let base = said("base");
    let change = proposal(Some(&base), &said("theirs"));
    let now = said("mine");

    assert!(matches!(landing(&change, Some(&now)), Landing::Torn(_)));
    assert_eq!(lands(&change, Some(&now), &[]), Err(NotLanded::Unpicked));
    assert_eq!(
        lands(&change, Some(&now), &[Pick::Theirs]).unwrap().text,
        said("theirs")
    );
}

#[test]
fn what_cannot_land_says_why() {
    let change = proposal(Some(BASE_WORDS), "one\n\nnext\n\nthree\n");

    assert_eq!(
        lands(&change, Some("one\n\nnext\n\nthree\n"), &[]),
        Err(NotLanded::There)
    );
    assert_eq!(lands(&change, None, &[]), Err(NotLanded::Lost));
}

#[test]
fn what_lands_names_the_words_it_would_be_written_over() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntwo\n\nTHREE\n");
    let now = "ONE\n\ntwo\n\nthree\n";

    assert_eq!(
        lands(&change, Some(now), &[]),
        Ok(Lands {
            text: "ONE\n\ntwo\n\nTHREE\n".into(),
            over: Some(print_of_text(now)),
            uneven: false,
        })
    );
}

#[test]
fn picks_where_nothing_is_torn_are_refused() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntwo\n\nTHREE\n");
    for now in [BASE_WORDS, "ONE\n\ntwo\n\nthree\n"] {
        assert_eq!(
            lands(&change, Some(now), &[Pick::Mine]),
            Err(NotLanded::Unpicked)
        );
    }
}

#[test]
fn a_torn_change_needs_one_pick_for_each_place_and_gives_the_picked_words() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntheirs\n\nthree\n");
    let now = "one\n\nmine\n\nthree\n";
    for picks in [vec![], vec![Pick::Mine, Pick::Mine]] {
        assert_eq!(lands(&change, Some(now), &picks), Err(NotLanded::Unpicked));
    }
    for (pick, text) in [
        (Pick::Mine, now),
        (Pick::Theirs, "one\n\ntheirs\n\nthree\n"),
        (Pick::Both, "one\n\nmine\ntheirs\n\nthree\n"),
    ] {
        let landed = lands(&change, Some(now), &[pick]).unwrap();
        assert_eq!(landed.text, text);
        assert_eq!(landed.over, Some(print_of_text(now)));
    }
}

#[test]
fn a_yes_gives_exactly_the_shown_words_and_refuses_anything_else() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntheirs\n\nthree\n");
    let now = "one\n\nmine\n\nthree\n";
    let seen = lands(&change, Some(now), &[Pick::Theirs]).unwrap();
    let prints = shown(&seen);

    assert_eq!(
        agreeing(&change, Some(now), &[Pick::Theirs], &prints),
        Ok(seen)
    );
    assert_eq!(
        agreeing(&change, Some(now), &[Pick::Mine], &prints),
        Err(NotLanded::Changed)
    );
    assert_eq!(
        agreeing(&change, Some(now), &[], &prints),
        Err(NotLanded::Unpicked)
    );
    assert_eq!(
        agreeing(
            &change,
            Some("one\n\nmine\n\nthree\n\nfour\n"),
            &[Pick::Theirs],
            &prints
        ),
        Err(NotLanded::Changed)
    );
}

#[test]
fn a_yes_is_refused_when_the_document_changed_under_the_same_words() {
    let change = proposal(Some(BASE_WORDS), "one\n\ntheirs\n\nthree\n");
    let prints = shown(&lands(&change, Some(BASE_WORDS), &[]).unwrap());
    let now = "one\n\nsomething\n\nthree\n";

    assert_eq!(
        agreeing(&change, Some(now), &[Pick::Theirs], &prints),
        Err(NotLanded::Changed)
    );
}

const PARAGRAPHS: [&str; 6] = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta"];

fn said(paragraphs: &[String]) -> String {
    format!("{}\n", paragraphs.join("\n\n"))
}

fn edited(base: Vec<String>, mark: &'static str) -> impl Strategy<Value = Vec<String>> {
    let edit = (0..6usize, 0..4usize);
    proptest::collection::vec(edit, base.len() + 1).prop_map(move |edits| {
        let mut out = Vec::new();
        for (at, (what, which)) in edits.into_iter().enumerate() {
            let new = format!("{mark} {}", PARAGRAPHS[which]);
            let old = base.get(at).cloned();
            match what {
                0 => out.push(new),
                1 => {
                    out.push(new);
                    out.extend(old);
                }
                2 => {}
                _ => out.extend(old),
            }
        }
        out
    })
}

fn three_ways() -> impl Strategy<Value = (String, String, String)> {
    proptest::collection::vec(proptest::sample::select(PARAGRAPHS.to_vec()), 1..6)
        .prop_map(|base| base.into_iter().map(str::to_string).collect::<Vec<_>>())
        .prop_flat_map(|base| {
            (
                Just(said(&base)),
                edited(base.clone(), "mine").prop_map(|one| said(&one)),
                edited(base, "theirs").prop_map(|one| said(&one)),
            )
        })
}

#[test]
fn the_generated_documents_reach_every_way_of_landing_that_has_words() {
    let mut runner = TestRunner::deterministic();
    let (mut takes, mut joins, mut torn) = (0, 0, 0);
    for _ in 0..512 {
        let (base, now, text) = three_ways().new_tree(&mut runner).unwrap().current();
        match landing(&proposal(Some(&base), &text), Some(&now)) {
            Landing::Takes(_) => takes += 1,
            Landing::Joins(_) => joins += 1,
            Landing::Torn(_) => torn += 1,
            _ => {}
        }
    }

    assert!(
        takes > 0 && joins > 20 && torn > 20,
        "{takes} {joins} {torn}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 2_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn what_was_written_since_is_still_there_in_what_takes_or_joins(
        (base, now, text) in three_ways()
    ) {
        let change = proposal(Some(&base), &text);
        let landed = landing(&change, Some(&now));
        let whole = match landed {
            Landing::Takes(whole) => Some(whole.to_string()),
            Landing::Joins(text) => Some(text),
            _ => None,
        };
        if let Some(whole) = whole {
            let (was, kept) = (blocks(&base), blocks(&whole));
            for one in blocks(&now) {
                prop_assert!(was.contains(&one) || kept.contains(&one), "{one:?} in {whole:?}");
            }
        }
    }

    #[test]
    fn a_yes_is_taken_only_for_the_prints_of_what_lands_over_that_very_document(
        (base, now, text) in three_ways(),
        (_, other, _) in three_ways(),
        seen_over_other in any::<bool>(),
        picks in proptest::collection::vec(
            proptest::sample::select(vec![Pick::Mine, Pick::Theirs, Pick::Both]),
            0..4,
        ),
    ) {
        let change = proposal(Some(&base), &text);
        let seen_on = if seen_over_other { &other } else { &now };
        let torn = match landing(&change, Some(seen_on)) {
            Landing::Torn(all) => all.len(),
            _ => 0,
        };
        let mut seen_picks = picks.clone();
        seen_picks.resize(torn, Pick::Theirs);
        let Ok(seen) = lands(&change, Some(seen_on), &seen_picks) else {
            return Ok(());
        };
        let prints = shown(&seen);

        for picked in [&seen_picks, &picks] {
            let truly = lands(&change, Some(&now), picked);
            let answered = agreeing(&change, Some(&now), picked, &prints);
            match &truly {
                Ok(lands) if shown(lands) == prints => prop_assert_eq!(&answered, &truly),
                Ok(_) => prop_assert_eq!(answered, Err(NotLanded::Changed)),
                Err(_) => prop_assert_eq!(&answered, &truly),
            }
        }
    }
}

fn device(name: &str) -> DeviceId {
    DeviceId(name.into())
}

const HERE: &str = "dev_here";
const AGENT: &str = "dev_agent";

fn event(by: &str, seconds: i64, op: Op) -> Event {
    Event::new(device(by), at(seconds), op)
}

fn doc_added(id: Ulid) -> Op {
    let said = json!({ "file": format!("dev_a-{id}"), "order": "a0" });
    Op::DocAdd {
        id,
        d: serde_json::from_value::<DocAdd>(said).unwrap(),
    }
}

fn agent_joined() -> [Event; 2] {
    let join = Op::DeviceJoin {
        d: device(AGENT),
        k: Some(DeviceKind::Agent),
        p: None,
    };
    let host = Op::DeviceHost {
        d: device(AGENT),
        of: device(HERE),
        p: None,
    };
    [event(AGENT, 0, join), event(AGENT, 1, host)]
}

fn agent_change(id: Ulid, body: &str) -> Op {
    Op::DocProposal {
        id,
        d: Offered {
            body: Some(body.into()),
            base: None,
            settles: None,
            taken: false,
        },
    }
}

fn agent_draft(id: Ulid, computer: &str) -> Op {
    let made = DraftMade {
        kind: "rule".into(),
        name: "style".into(),
        whom: "here".into(),
        assistant: None,
        computer: device(computer),
        files: vec![DraftFile {
            path: "style".into(),
            text: "# Style\n".into(),
        }],
        hook: None,
    };
    Op::AgentDraft {
        id,
        d: Draft {
            made: Some(made),
            settles: None,
            taken: false,
        },
    }
}

fn names(waits: &[Waits]) -> Vec<Name> {
    waits.iter().map(|one| one.name.clone()).collect()
}

fn other_waits(name: &str, at_second: i64, of: Option<Thing>) -> Waits {
    Waits {
        name: Name::Other(name.into()),
        kind: Kind::Clash,
        of,
        by: By::Outside,
        at: at(at_second),
        print: String::new(),
        title: name.into(),
        why: None,
    }
}

#[test]
fn a_card_waits_as_a_change_or_as_something_new() {
    let by = published("notes");
    let id = Ulid::generate();
    let new = card(id, &by, None, "words\n", 6);
    let change = Card {
        base: Some("was".into()),
        ..new.clone()
    };

    assert_eq!(Waits::from(new).kind, Kind::New);
    let waits = Waits::from(change);
    assert_eq!(waits.kind, Kind::Change);
    assert_eq!(waits.name, Name::Proposed(id));
    assert_eq!(waits.by, By::Plugin(by));
}

#[test]
fn what_agents_left_waits_as_changes_and_the_drafts_of_this_computer() {
    let (doc, draft, away) = (Ulid::generate(), Ulid::generate(), Ulid::generate());
    let mut events = agent_joined().to_vec();
    events.extend([
        event(HERE, 2, doc_added(doc)),
        event(AGENT, 3, agent_change(doc, "# Renamed\n")),
        event(AGENT, 4, agent_draft(draft, HERE)),
        event(AGENT, 5, agent_draft(away, "dev_far")),
    ]);
    let state = State::replay(&events);

    let here = of_agents(&state, &device(HERE));

    assert_eq!(
        names(&here),
        vec![Name::AgentChange(doc), Name::AgentDraft(draft)]
    );
    assert_eq!(here[0].kind, Kind::Change);
    assert_eq!(here[0].of, Some(Thing::Doc(doc)));
    assert_eq!(here[0].title, "Renamed");
    assert_eq!(here[0].print, print_of_text("# Renamed\n"));
    assert_eq!(here[1].kind, Kind::New);
    assert_eq!(here[1].of, None);
    assert_eq!(here[1].title, "style");
    assert_eq!(
        here[1].by,
        By::Agent {
            on: device(AGENT),
            via: None
        }
    );
    assert_eq!(
        names(&of_agents(&state, &device("dev_far"))),
        vec![Name::AgentChange(doc)]
    );
}

#[test]
fn every_kind_of_waiting_is_in_one_list_newest_first_and_without_what_is_gone() {
    let (_dir, _paths, shelf) = desk();
    let (doc, gone, folder, draft) = (
        Ulid::generate(),
        Ulid::generate(),
        Ulid::generate(),
        Ulid::generate(),
    );
    let mut events = agent_joined().to_vec();
    let folder_said = json!({ "name": "Recipes", "order": "a0" });
    events.extend([
        event(HERE, 2, doc_added(doc)),
        event(HERE, 3, doc_added(gone)),
        event(
            HERE,
            4,
            Op::FolderAdd {
                id: folder,
                d: serde_json::from_value::<FolderAdd>(folder_said).unwrap(),
            },
        ),
        event(AGENT, 30, agent_change(doc, "agent\n")),
        event(AGENT, 10, agent_draft(draft, HERE)),
        event(HERE, 50, Op::DocDelete { id: gone }),
    ]);
    crate::store::in_order(&mut events);
    let state = State::replay(&events);
    let by = published("notes");
    let proposed = |of: Option<Thing>, seconds| {
        let asked = Asked {
            of: of.as_ref(),
            at: at(seconds),
            ..making(&by, "words\n")
        };
        put(&shelf, &asked)
    };
    let in_folder = proposed(Some(Thing::Folder(folder)), 40);
    let nowhere = proposed(None, 20);
    let orphan = proposed(Some(Thing::Folder(Ulid::generate())), 60);

    let cards = shelf.cards().unwrap().into_iter().map(Waits::from);
    let all = cards.chain(of_agents(&state, &device(HERE))).chain([
        other_waits("clash", 25, Some(Thing::Doc(doc))),
        other_waits("lost", 70, Some(Thing::Doc(gone))),
    ]);
    let page = listed(&state, all, |_| true, None, 10);

    assert_eq!(
        names(&page.waits),
        vec![
            Name::Proposed(in_folder),
            Name::AgentChange(doc),
            Name::Other("clash".into()),
            Name::Proposed(nowhere),
            Name::AgentDraft(draft),
        ]
    );
    assert_eq!(page.next, None);
    assert!(waiting(&shelf).contains(&orphan));
}

fn many() -> Vec<Waits> {
    (0..300u32)
        .map(|n| {
            let id = Ulid::from_parts(1_000, u128::from(299 - n));
            let name = match n % 4 {
                0 => Name::Proposed(id),
                1 => Name::AgentChange(id),
                2 => Name::AgentDraft(id),
                _ => Name::Other(format!("{n:03}")),
            };
            Waits {
                name,
                at: at(if n < 150 { 500 } else { i64::from(n) }),
                ..other_waits("x", 0, None)
            }
        })
        .collect()
}

fn in_order(all: &[Waits]) -> Vec<Name> {
    let mut sorted = all.to_vec();
    sorted.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.name.cmp(&b.name)));
    names(&sorted)
}

#[test]
fn pages_are_full_of_what_may_be_seen() {
    let all = many();
    let may = |one: &Waits| one.at != at(500);
    let seen: Vec<Waits> = all.iter().filter(|one| may(one)).cloned().collect();
    let state = State::default();
    let mut walked = Vec::new();
    let mut after = None;
    loop {
        let page = listed(&state, all.clone(), may, after.as_ref(), 40);
        walked.extend(names(&page.waits));
        if page.next.is_none() {
            break;
        }
        assert_eq!(page.waits.len(), 40);
        after = page.next;
    }

    assert_eq!(walked, in_order(&seen));
}

#[test]
fn a_page_that_holds_the_last_one_has_no_next() {
    let all: Vec<Waits> = many().into_iter().take(50).collect();
    let state = State::default();

    assert_eq!(listed(&state, all.clone(), |_| true, None, 50).next, None);
    assert!(listed(&state, all, |_| true, None, 49).next.is_some());
}

#[test]
fn the_pages_give_each_once_in_order_whether_or_not_the_cursor_s_own_was_decided() {
    let expected = in_order(&many());
    let state = State::default();
    for decided in [false, true] {
        let mut all = many();
        let mut walked = Vec::new();
        let mut after: Option<After> = None;
        loop {
            let page = listed(&state, all.clone(), |_| true, after.as_ref(), 50);
            walked.extend(names(&page.waits));
            let Some(next) = page.next else {
                break;
            };
            assert_eq!(page.waits.len(), 50);
            if decided {
                let named = page.waits.last().unwrap().name.clone();
                all.retain(|one| one.name != named);
            }
            after = Some(next.to_string().parse().unwrap());
        }

        assert_eq!(walked, expected, "decided: {decided}");
    }
}

#[test]
fn a_cursor_still_holds_after_its_proposal_was_settled_on_the_shelf() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    for n in 0..5 {
        let text = format!("{n}\n");
        put(&shelf, &making(&by, &text));
    }
    let state = State::default();
    let page = |after: Option<&After>| {
        let all = shelf.cards().unwrap().into_iter().map(Waits::from);
        listed(&state, all, |_| true, after, 2)
    };
    let first = page(None);
    let Name::Proposed(last) = first.waits[1].name else {
        panic!("not a proposal");
    };
    assert!(shelf.settle(last, true).unwrap());

    let second = page(first.next.as_ref());
    let third = page(second.next.as_ref());

    let walked: BTreeSet<Name> = [first.waits, second.waits, third.waits]
        .iter()
        .flat_map(|one| names(one))
        .collect();
    assert_eq!(walked.len(), 5);
    assert_eq!(third.next, None);
}

#[test]
fn names_and_cursors_go_to_text_and_back() {
    let id = Ulid::generate();
    for name in [
        Name::Proposed(id),
        Name::AgentChange(id),
        Name::AgentDraft(id),
        Name::Other("a/b-c".into()),
    ] {
        assert_eq!(name.to_string().parse(), Ok(name.clone()));
        let text = format!("-1234567890/{name}");
        let after: After = text.parse().unwrap();
        assert_eq!(after.to_string(), text);
    }
}

#[test]
fn garbage_is_neither_a_name_nor_a_cursor() {
    for said in ["", "p-", "c-nope", "d-", "o-", "x-1", "plain", "P-01"] {
        assert_eq!(said.parse::<Name>(), Err(()), "{said:?}");
        assert_eq!(format!("12/{said}").parse::<After>(), Err(()), "{said:?}");
    }
    for said in [
        "",
        "12",
        "/o-a",
        "12/",
        "soon/o-a",
        "1.5/o-a",
        "170000000000000000000000000000/o-a",
        "999999999999999999999999999999999999999999/o-a",
    ] {
        assert_eq!(said.parse::<After>(), Err(()), "{said:?}");
    }
}

#[test]
fn a_long_reason_is_cut_and_one_that_turns_or_breaks_the_line_is_cleaned() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let long = "w".repeat(40 * 1024 * 1024);
    let why = |text: &str, why: &str| {
        let asked = Asked {
            why: Some(why),
            ..making(&by, text)
        };
        shelf.read(put(&shelf, &asked)).unwrap().card.why
    };

    assert_eq!(why("one\n", &long), Some("w".repeat(LONGEST_WHY)));
    assert_eq!(
        why("two\n", "first\r\nsecond\n\u{202e}third\u{2066}\u{7}"),
        Some("first second third".into())
    );
    assert_eq!(why("three\n", "\u{202e}\n \t"), None);
}

#[test]
fn an_entry_with_no_name_or_too_long_a_one_is_unfit() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let id = Ulid::generate();
    let read = print_of_text("now\n");
    let ask = |length: usize| {
        let of = Thing::Entry(id, "e".repeat(length));
        shelf
            .propose(&changing(&by, &of, "now\n", &read, "next\n"))
            .unwrap()
    };

    assert_eq!(ask(0), Proposed::Unfit);
    assert_eq!(ask(LONGEST_ENTRY + 1), Proposed::Unfit);
    assert!(matches!(ask(LONGEST_ENTRY), Proposed::As(_)));
    assert!(matches!(ask(1), Proposed::As(_)));
}

#[test]
fn cards_that_claim_the_largest_weight_make_the_plugin_full_without_failing() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    seeded(&shelf, &by, None, "one\n", u64::MAX);
    seeded(&shelf, &by, None, "two\n", u64::MAX);

    assert_eq!(
        shelf.propose(&making(&by, "more\n")).unwrap(),
        Proposed::Full
    );
    assert_eq!(shelf.undecided(&by).unwrap(), 2);
    assert_eq!(shelf.swept(at(0), |_| false).unwrap(), 0);
    put(&shelf, &making(&published("other"), "more\n"));
}

fn broken_every_way(shelf: &Shelf, by: &Whose, of: &Thing) -> Vec<(Ulid, String)> {
    let read = print_of_text("base\n");
    [
        (WORDS, None),
        (WORDS, Some("altered")),
        (BASE, None),
        (BASE, Some("altered")),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, (part, with))| {
        let text = format!("next {n}\n");
        let id = put(shelf, &changing(by, of, "base\n", &read, &text));
        match with {
            Some(with) => std::fs::write(shelf.at(id, part), with).unwrap(),
            None => std::fs::remove_file(shelf.at(id, part)).unwrap(),
        }
        (id, text)
    })
    .collect()
}

#[test]
fn a_broken_proposal_is_replaced_when_the_same_words_are_sent_again() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let of = some_doc();
    let read = print_of_text("base\n");

    for (broken, text) in broken_every_way(&shelf, &by, &of) {
        let again = put(&shelf, &changing(&by, &of, "base\n", &read, &text));

        assert_ne!(again, broken);
        assert!(shelf.read(again).is_some());
        assert!(!waiting(&shelf).contains(&broken));
    }
    assert_eq!(shelf.undecided(&by).unwrap(), 4);
    assert_eq!(files_in(&shelf).len(), 12);
}

#[test]
fn a_broken_proposal_does_not_count_against_the_one_that_replaces_it() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    for n in 0..MOST - 1 {
        seeded(&shelf, &by, None, &format!("{n}\n"), 1);
    }
    let broken = put(&shelf, &making(&by, "last\n"));
    std::fs::remove_file(shelf.at(broken, WORDS)).unwrap();

    assert_eq!(
        shelf.propose(&making(&by, "other\n")).unwrap(),
        Proposed::Full
    );
    let again = put(&shelf, &making(&by, "last\n"));

    assert_ne!(again, broken);
    assert_eq!(shelf.undecided(&by).unwrap(), MOST);
}

#[test]
fn sweeping_takes_what_lost_or_altered_its_words() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let broken = broken_every_way(&shelf, &by, &some_doc());
    let whole = put(&shelf, &making(&by, "whole\n"));

    assert_eq!(shelf.swept(at(0), |_| false).unwrap(), broken.len());

    assert_eq!(waiting(&shelf), BTreeSet::from([whole]));
    assert_eq!(files_in(&shelf).len(), 2);
}

#[test]
fn sweeping_keeps_what_only_cannot_be_read_right_now() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let id = put(&shelf, &making(&by, "words\n"));
    std::fs::remove_file(shelf.at(id, WORDS)).unwrap();
    std::fs::create_dir(shelf.at(id, WORDS)).unwrap();

    assert_eq!(shelf.read(id), None);
    assert_eq!(shelf.swept(at(0), |_| false).unwrap(), 0);
    assert_eq!(waiting(&shelf), BTreeSet::from([id]));
}

#[test]
fn a_file_whose_id_is_not_written_the_one_way_is_ignored() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    std::fs::create_dir_all(&shelf.folder).unwrap();
    let held = card(Ulid::generate(), &by, None, "words\n", 6);
    let said = serde_json::to_vec(&held).unwrap();
    let names = [
        "80000000000000000000000001".to_string(),
        "01arz3ndektsv4rrffq69g5fav".to_string(),
    ];
    for name in &names {
        std::fs::write(shelf.folder.join(format!("{name}.{CARD}")), &said).unwrap();
        std::fs::write(shelf.folder.join(format!("{name}.{WORDS}")), "words\n").unwrap();
    }

    assert_eq!(shelf.cards().unwrap(), Vec::new());
    assert_eq!(shelf.undecided(&by).unwrap(), 0);
    assert_eq!(shelf.disowned(&by).unwrap(), 0);
    assert_eq!(shelf.swept(at(0), |_| true).unwrap(), 0);
    assert_eq!(files_in(&shelf).len(), 4);
}

#[test]
fn undecided_counts_only_what_that_plugin_has_waiting() {
    let (_dir, _paths, shelf) = desk();
    let real = published("notes");
    let first = put(&shelf, &making(&real, "one\n"));
    put(&shelf, &making(&real, "two\n"));
    put(&shelf, &making(&by_hand("notes"), "one\n"));
    put(&shelf, &making(&published("other"), "one\n"));

    assert_eq!(shelf.undecided(&real).unwrap(), 2);
    assert_eq!(shelf.undecided(&by_hand("notes")).unwrap(), 1);
    assert_eq!(shelf.undecided(&published("none")).unwrap(), 0);
    assert!(shelf.settle(first, true).unwrap());
    assert_eq!(shelf.undecided(&real).unwrap(), 1);
}

#[test]
fn asking_for_no_one_gives_one_and_a_cursor_to_go_on() {
    let all: Vec<Waits> = many().into_iter().take(3).collect();
    let state = State::default();

    let page = listed(&state, all.clone(), |_| true, None, 0);

    assert_eq!(names(&page.waits), in_order(&all)[..1]);
    assert!(page.next.is_some());
}

#[test]
fn a_yes_notes_what_it_leaves_so_the_same_words_never_join_twice() {
    let (_dir, _paths, shelf) = desk();
    let (plugin, of) = (published("one"), some_doc());
    let (base, now, text) = ("a\n\nb\n", "A\n\nb\n", "a\n\nx\n\nb\n");
    let id = put(
        &shelf,
        &changing(&plugin, &of, base, &print_of_text(base), text),
    );
    let waits = shelf.read(id).unwrap();
    let lands = lands(&waits, Some(now), &[]).unwrap();
    let (print, over) = shown(&lands);
    let shown = Shown {
        text: &print,
        over: over.as_deref(),
    };
    let agreed = shelf.agree(id, Some(now), &[], shown).unwrap().unwrap();
    assert_eq!(agreed.text, "A\n\nx\n\nb\n");
    let written = shelf.read(id).unwrap();
    assert_eq!(landing(&written, Some(&agreed.text)), Landing::There);
    let again = shelf.agree(id, Some(&agreed.text), &[], shown).unwrap();
    assert_eq!(again, Err(NotLanded::There));
    assert!(matches!(landing(&written, Some(now)), Landing::Joins(_)));
}

#[test]
fn a_yes_that_does_not_hold_notes_nothing_and_a_settled_one_takes_none() {
    let (_dir, _paths, shelf) = desk();
    let plugin = published("one");
    let id = put(&shelf, &making(&plugin, "new\n"));
    let print = print_of_text("new\n");
    let shown = |text| Shown { text, over: None };
    let other = shelf.agree(id, None, &[], shown("other")).unwrap();
    assert_eq!(other, Err(NotLanded::Changed));
    assert_eq!(shelf.read(id).unwrap().card.agreed, None);
    assert!(shelf.agree(id, None, &[], shown(&print)).unwrap().is_ok());
    assert!(shelf.settle(id, true).unwrap());
    let late = shelf.agree(id, None, &[], shown(&print)).unwrap();
    assert_eq!(late, Err(NotLanded::Settled));
    assert_eq!(files_in(&shelf), BTreeSet::from([format!("{id}.ended")]));
}

#[test]
fn who_may_not_read_it_is_kept_waiting_whatever_it_says_and_waits_once() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let doc = some_doc();
    let blind = |text, now| Asked {
        read: None,
        ..changing(&by, &doc, now, "", text)
    };

    let same = put(&shelf, &blind("now\n", "now\n"));
    let other = put(&shelf, &blind("other\n", "now\n"));

    assert_ne!(same, other);
    assert_eq!(put(&shelf, &blind("other\n", "moved\n")), other);
    let kept = shelf.read(same).unwrap();
    assert_eq!(landing(&kept, Some("now\n")), Landing::There);
    assert_eq!(kept.card.bytes, 4);
}

#[test]
fn how_one_ended_is_kept_until_heard_or_ninety_days_pass() {
    let (_dir, _paths, shelf) = desk();
    let by = published("notes");
    let doc = some_doc();
    let read = print_of_text("now\n");
    let laid = |text| Asked {
        through: Some("mirror.in"),
        taken: None,
        ..changing(&by, &doc, "now\n", &read, text)
    };
    let (heard, forgotten) = (put(&shelf, &laid("one\n")), put(&shelf, &laid("two\n")));
    let plain = put(&shelf, &changing(&by, &doc, "now\n", &read, "three\n"));
    for id in [heard, forgotten, plain] {
        shelf.settle(id, false).unwrap();
    }
    assert_eq!(shelf.became(plain, &by).unwrap(), Became::Left);
    shelf.heard(heard, &by_hand("notes")).unwrap();
    assert_eq!(shelf.became(heard, &by).unwrap(), Became::Left);
    shelf.heard(heard, &by).unwrap();
    assert_eq!(shelf.became(heard, &by).unwrap(), Became::Gone);

    let in_days = |days: i64| Timestamp::now() + SignedDuration::from_hours(24 * days);
    shelf.swept(in_days(80), |_| false).unwrap();
    assert_eq!(shelf.became(forgotten, &by).unwrap(), Became::Left);
    shelf.swept(in_days(91), |_| false).unwrap();
    assert_eq!(shelf.became(forgotten, &by).unwrap(), Became::Gone);
}

#[test]
fn an_ending_that_cannot_be_read_now_is_not_told_as_taken_back() {
    let (_dir, paths, shelf) = desk();
    let by = published("notes");
    let doc = some_doc();
    let read = print_of_text("now\n");
    let id = put(
        &shelf,
        &Asked {
            through: Some("mirror.in"),
            taken: None,
            ..changing(&by, &doc, "now\n", &read, "one\n")
        },
    );
    let part = |one: &str| paths.proposals().join(format!("{id}.{one}"));
    let card = std::fs::read(part("json")).unwrap();

    // A folder in its place opens for nobody as a file, on every system.
    std::fs::remove_file(part("json")).unwrap();
    std::fs::create_dir(part("json")).unwrap();
    assert!(shelf.became(id, &by).is_err());
    assert!(shelf.settle(id, false).is_err());

    std::fs::remove_dir(part("json")).unwrap();
    std::fs::write(part("json"), card).unwrap();
    assert_eq!(shelf.became(id, &by).unwrap(), Became::Waits);
    std::fs::remove_file(part("json")).unwrap();
    std::fs::create_dir(part("ended")).unwrap();
    assert!(shelf.became(id, &by).is_err());
}
