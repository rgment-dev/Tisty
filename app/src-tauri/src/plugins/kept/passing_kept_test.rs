use std::path::Path;

use super::super::SourceKind;
use super::super::readers::{Reader, Way};
use super::*;

const ID: &str = "home-board";

const ALL: &[Word] = &[Word::Covered, Word::LeftOut, Word::AsIs];

fn from(toward: Toward, place: &str) -> Source {
    Source {
        toward,
        place: place.to_owned(),
        title: "Notes".to_owned(),
        mark: "there".to_owned(),
        kind: SourceKind::Folder,
        stays: true,
    }
}

fn file_of(about: &str) -> Holding {
    Holding {
        about: about.to_owned(),
        title: about.to_owned(),
        found: Vec::new(),
        keys: [about.to_owned()].into(),
    }
}

fn notes() -> Source {
    from(Toward::Read, "notes")
}

fn kept(word: Word, readers: &Readers) -> tempfile::TempDir {
    let private = tempfile::tempdir().unwrap();
    let one = Kept::of(&notes(), None, word, readers);
    keep(private.path(), ID, vec![one]).unwrap();
    private
}

fn heard(private: &Path, now: &Readers) -> Option<Word> {
    said(private, ID, &notes(), None, (now, ALL))
}

fn grown() -> Vec<Readers> {
    let mut way = Readers::default();
    way.own.ways.insert(Way::Sites);
    let mut site = Readers::default();
    site.own.sites.insert("example.org".to_owned());
    let mut other = Readers::default();
    other.others.insert("other".to_owned(), Reader::default());
    let agents = Readers {
        agents: true,
        ..Readers::default()
    };
    let travels = Readers {
        travels: true,
        ..Readers::default()
    };
    vec![way, site, other, agents, travels]
}

#[test]
fn what_was_said_of_a_place_comes_back() {
    for word in [Word::Covered, Word::LeftOut, Word::AsIs] {
        let private = kept(word, &Readers::default());
        assert_eq!(heard(private.path(), &Readers::default()), Some(word));
        let nobody = Readers::default();
        assert_eq!(
            all(private.path(), ID).unwrap(),
            [Kept::of(&notes(), None, word, &nobody)]
        );
        for other in [from(Toward::Read, "another"), from(Toward::In, "notes")] {
            assert_eq!(said(private.path(), ID, &other, None, (&nobody, ALL)), None);
        }
    }
}

#[test]
fn a_place_that_leads_elsewhere_is_forgotten() {
    for word in [Word::Covered, Word::LeftOut, Word::AsIs] {
        let private = kept(word, &Readers::default());
        let now = Readers::default();
        let elsewhere = Source {
            mark: "elsewhere".to_owned(),
            ..notes()
        };
        assert_eq!(
            said(private.path(), ID, &elsewhere, None, (&now, ALL)),
            None
        );
        assert!(all(private.path(), ID).unwrap().is_empty());
    }
}

#[test]
fn as_it_is_is_forgotten_for_good_the_first_time_a_reader_or_a_way_is_new() {
    for now in grown() {
        let private = kept(Word::AsIs, &Readers::default());
        assert_eq!(heard(private.path(), &now), None, "{now:?}");
        assert!(all(private.path(), ID).unwrap().is_empty(), "{now:?}");
        assert_eq!(heard(private.path(), &Readers::default()), None);
    }
}

#[test]
fn as_it_is_stays_while_fewer_read_it() {
    let mut then = Readers {
        travels: true,
        ..Readers::default()
    };
    then.own.sites.insert("example.org".to_owned());
    then.others.insert("other".to_owned(), Reader::default());
    let private = kept(Word::AsIs, &then);
    assert_eq!(heard(private.path(), &Readers::default()), Some(Word::AsIs));
    assert_eq!(heard(private.path(), &then), Some(Word::AsIs));
}

#[test]
fn covered_and_left_out_hold_whoever_comes_to_read() {
    for word in [Word::Covered, Word::LeftOut] {
        for now in grown() {
            let private = kept(word, &Readers::default());
            assert_eq!(heard(private.path(), &now), Some(word), "{now:?}");
            assert!(!all(private.path(), ID).unwrap().is_empty());
        }
    }
}

#[test]
fn a_file_nobody_can_read_says_nothing_and_is_written_anew() {
    let private = kept(Word::AsIs, &Readers::default());
    std::fs::write(file(private.path(), ID), b"{ no").unwrap();
    assert!(all(private.path(), ID).is_err());
    assert_eq!(heard(private.path(), &Readers::default()), None);

    let new = Kept::of(&notes(), None, Word::LeftOut, &Readers::default());
    keep(private.path(), ID, vec![new]).unwrap();
    assert_eq!(
        heard(private.path(), &Readers::default()),
        Some(Word::LeftOut)
    );
}

fn of_all(private: &Path) -> Vec<(Toward, String, Option<String>)> {
    let all = all(private, ID).unwrap().into_iter();
    all.map(|one| (one.toward, one.place, one.about)).collect()
}

#[test]
fn a_place_let_go_takes_its_files_and_leaves_the_others() {
    let private = tempfile::tempdir().unwrap();
    let nobody = Readers::default();
    let all = [
        (Toward::In, "notes", None),
        (Toward::In, "notes", Some("a")),
        (Toward::Out, "notes", Some("a")),
        (Toward::In, "other", None),
    ];
    let new = |(toward, place, about): (Toward, &str, Option<&str>)| {
        let file = about.map(file_of);
        Kept::of(&from(toward, place), file.as_ref(), Word::LeftOut, &nobody)
    };
    keep(private.path(), ID, all.map(new).into()).unwrap();

    let_go(private.path(), ID, "notes", Some(Toward::In)).unwrap();
    let out = (Toward::Out, "notes".to_owned(), Some("a".to_owned()));
    let other = (Toward::In, "other".to_owned(), None);
    assert_eq!(of_all(private.path()), [out, other.clone()]);

    let_go(private.path(), ID, "notes", None).unwrap();
    assert_eq!(of_all(private.path()), [other]);
}

#[test]
fn what_was_said_of_a_file_goes_before_what_was_said_of_its_place() {
    let private = tempfile::tempdir().unwrap();
    let nobody = Readers::default();
    let inward = from(Toward::In, "notes");
    let of = |about| {
        let file = file_of(about);
        said(private.path(), ID, &inward, Some(&file), (&nobody, ALL))
    };
    let place = Kept::of(&inward, None, Word::Covered, &nobody);
    let file = Kept::of(&inward, Some(&file_of("a")), Word::AsIs, &nobody);
    keep(private.path(), ID, vec![place, file]).unwrap();

    assert_eq!(of("a"), Some(Word::AsIs));
    assert_eq!(of("b"), Some(Word::Covered));
    let again = Kept::of(&inward, Some(&file_of("a")), Word::LeftOut, &nobody);
    keep(private.path(), ID, vec![again]).unwrap();
    assert_eq!(of("a"), Some(Word::LeftOut));
    assert_eq!(all(private.path(), ID).unwrap().len(), 2);
}

#[test]
fn a_file_stays_as_it_is_though_who_was_told_could_send_it_and_until_somebody_new_does() {
    let mut then = Readers {
        agents: true,
        ..Readers::default()
    };
    then.own.ways.insert(Way::Sites);
    let inward = from(Toward::In, "notes");
    let of = |now: &Readers, offered| {
        let private = tempfile::tempdir().unwrap();
        let file = Kept::of(&inward, Some(&file_of("a")), Word::AsIs, &then);
        keep(private.path(), ID, vec![file]).unwrap();
        let word = said(
            private.path(),
            ID,
            &inward,
            Some(&file_of("a")),
            (now, offered),
        );
        (word, all(private.path(), ID).unwrap().len())
    };
    assert_eq!(of(&then, ALL), (Some(Word::AsIs), 1));
    let mut more = then.clone();
    more.others.insert("other".to_owned(), Reader::default());
    assert_eq!(of(&more, ALL), (None, 0));
    let without_the_permission = &[Word::Covered, Word::LeftOut];
    assert_eq!(of(&then, without_the_permission), (None, 0));
}

#[test]
fn past_so_many_files_of_a_place_the_oldest_is_forgotten() {
    let private = tempfile::tempdir().unwrap();
    let nobody = Readers::default();
    let outward = from(Toward::Out, "notes");
    let place = Kept::of(&outward, None, Word::LeftOut, &nobody);
    let files = (0..=MOST_FILES).map(|nth| {
        Kept::of(
            &outward,
            Some(&file_of(&nth.to_string())),
            Word::AsIs,
            &nobody,
        )
    });
    keep(
        private.path(),
        ID,
        [place].into_iter().chain(files).collect(),
    )
    .unwrap();

    let left = all(private.path(), ID).unwrap();
    assert_eq!(left.len(), MOST_FILES + 1);
    assert_eq!(left[0].about, None);
    assert_eq!(left[1].about.as_deref(), Some("1"));
}

#[test]
fn a_removed_plugin_takes_what_was_said_of_it_along() {
    let private = kept(Word::AsIs, &Readers::default());
    forget(private.path(), ID).unwrap();
    assert!(!file(private.path(), ID).exists());
    assert!(all(private.path(), ID).unwrap().is_empty());
    forget(private.path(), ID).unwrap();
}

#[test]
fn another_key_in_a_file_goes_by_its_place_and_never_further_than_the_file_did() {
    let nobody = Readers::default();
    let inward = from(Toward::In, "notes");
    for (file, place, goes) in [
        (Word::LeftOut, Word::AsIs, None),
        (Word::LeftOut, Word::Covered, None),
        (Word::LeftOut, Word::LeftOut, Some(Word::LeftOut)),
        (Word::Covered, Word::AsIs, None),
        (Word::Covered, Word::Covered, Some(Word::Covered)),
        (Word::Covered, Word::LeftOut, Some(Word::LeftOut)),
        (Word::AsIs, Word::Covered, Some(Word::Covered)),
    ] {
        let private = tempfile::tempdir().unwrap();
        let of = |file: &Holding| said(private.path(), ID, &inward, Some(file), (&nobody, ALL));
        let of_file = Kept::of(&inward, Some(&file_of("a")), file, &nobody);
        let of_place = Kept::of(&inward, None, place, &nobody);
        keep(private.path(), ID, vec![of_file, of_place]).unwrap();
        let mut more = file_of("a");
        more.keys.insert("another".to_owned());
        assert_eq!(of(&more), goes, "{file:?} in {place:?}");
        assert_eq!(of(&more), goes, "{file:?} in {place:?}");
        assert_eq!(of(&file_of("b")), Some(place));
        if file != Word::AsIs {
            assert_eq!(of(&file_of("a")), Some(file));
        }
    }
}

#[test]
fn one_left_out_that_is_forgotten_for_room_takes_as_it_is_from_its_place() {
    let nobody = Readers::default();
    let outward = from(Toward::Out, "notes");
    let other = Kept::of(&from(Toward::In, "notes"), None, Word::AsIs, &nobody);
    for (first, left) in [(Word::LeftOut, false), (Word::AsIs, true)] {
        let private = tempfile::tempdir().unwrap();
        let mut new = vec![
            other.clone(),
            Kept::of(&outward, Some(&file_of("first")), first, &nobody),
        ];
        new.extend((0..MOST_FILES).map(|nth| {
            let file = file_of(&nth.to_string());
            Kept::of(&outward, Some(&file), Word::AsIs, &nobody)
        }));
        new.push(Kept::of(&outward, None, Word::AsIs, &nobody));
        keep(private.path(), ID, new).unwrap();
        let kept = all(private.path(), ID).unwrap();
        let of_places: Vec<_> = kept.iter().filter(|one| one.about.is_none()).collect();
        assert_eq!(of_places.len(), 1 + usize::from(left));
        assert_eq!(of_places[0], &other);
    }
}

#[test]
fn what_no_longer_holds_is_forgotten_and_not_what_was_said_since() {
    let private = kept(Word::AsIs, &Readers::default());
    let read = all(private.path(), ID).unwrap();
    let new = Kept::of(&notes(), None, Word::LeftOut, &Readers::default());
    keep(private.path(), ID, vec![new.clone()]).unwrap();
    let_go_of(private.path(), ID, |was| *was == read[0]).unwrap();
    assert_eq!(all(private.path(), ID).unwrap(), [new]);
}

#[test]
fn a_file_is_left_out_by_the_last_word_said_of_it_or_else_of_its_place() {
    use Word::{AsIs, Covered, LeftOut};
    for (of_it, of_all, out) in [
        (None, None, false),
        (None, Some(LeftOut), true),
        (Some(LeftOut), Some(Covered), true),
        (Some(Covered), Some(LeftOut), false),
        (Some(AsIs), Some(LeftOut), true),
        (Some(AsIs), None, false),
    ] {
        let private = tempfile::tempdir().unwrap();
        let (place, nobody) = (from(Toward::In, "notes"), Readers::default());
        let file = file_of("a");
        let said = [(Some(&file), of_it), (None, of_all)];
        let all = said
            .into_iter()
            .filter_map(|(one, word)| Some(Kept::of(&place, one, word?, &nobody)));
        keep(private.path(), ID, all.collect()).unwrap();
        let left = |from: &Source| left_out(private.path(), ID, from, "a");
        assert_eq!(left(&place), out, "{of_it:?} {of_all:?}");
        let moved = Source {
            mark: "elsewhere".to_owned(),
            ..place
        };
        assert!(!left(&moved));
    }
}
