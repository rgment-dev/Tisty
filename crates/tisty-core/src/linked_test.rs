use std::path::Path;

use super::*;
use crate::agents::{Ledger, Refused};

// A junction on Windows and a symlink elsewhere, asked through the platform's facts.
pub(crate) fn linked_folder(from: &Path, to: &Path) {
    use tisty_platform::{Current, Facts};
    let made = match Current::BACKSLASH_PATHS {
        true => std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(from)
            .arg(to)
            .output(),
        false => std::process::Command::new("ln")
            .arg("-s")
            .arg(to)
            .arg(from)
            .output(),
    }
    .unwrap();
    assert!(made.status.success(), "{made:?}");
}

struct Place {
    base: tempfile::TempDir,
    root: tempfile::TempDir,
}

impl Place {
    fn new() -> Self {
        Self {
            base: tempfile::tempdir().unwrap(),
            root: tempfile::tempdir().unwrap(),
        }
    }

    fn base(&self) -> &Path {
        self.base.path()
    }

    fn root(&self) -> &Path {
        self.root.path()
    }

    fn file(&self) -> std::path::PathBuf {
        self.root.path().join("app").join("settings.json")
    }
}

fn put(place: &Place, book: &mut Written, bytes: &[u8]) {
    write(place.base(), book, place.root(), &place.file(), bytes, None).unwrap();
}

#[test]
fn a_file_nobody_wrote_is_written() {
    let p = Place::new();
    let book = Written::default();
    assert_eq!(stand(&book, p.root(), &p.file(), b"{}\n"), Ok(Stand::Write));
}

#[test]
fn a_file_written_and_untouched_is_up_to_date() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"one");
    assert_eq!(
        stand(&book, p.root(), &p.file(), b"one"),
        Ok(Stand::UpToDate)
    );
}

#[test]
fn new_bytes_over_what_was_written_are_written() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"one");
    assert_eq!(stand(&book, p.root(), &p.file(), b"two"), Ok(Stand::Write));
}

#[test]
fn a_change_outside_with_nothing_new_is_brought_in() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"one");
    std::fs::write(p.file(), b"outside").unwrap();
    assert_eq!(
        stand(&book, p.root(), &p.file(), b"one"),
        Ok(Stand::Outside {
            now: b"outside".to_vec()
        })
    );
}

#[test]
fn a_change_on_both_sides_is_for_the_person() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"one");
    std::fs::write(p.file(), b"outside").unwrap();
    assert_eq!(
        stand(&book, p.root(), &p.file(), b"two"),
        Ok(Stand::Both {
            now: b"outside".to_vec()
        })
    );
}

#[test]
fn a_disk_that_already_holds_what_is_wanted_agrees() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"one");
    std::fs::write(p.file(), b"two").unwrap();
    assert_eq!(stand(&book, p.root(), &p.file(), b"two"), Ok(Stand::Agreed));
}

#[test]
fn a_file_taken_away_outside_is_gone() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"one");
    std::fs::remove_file(p.file()).unwrap();
    assert_eq!(stand(&book, p.root(), &p.file(), b"one"), Ok(Stand::Gone));
}

#[test]
fn a_write_records_its_print_and_keeps_what_it_covered() {
    let p = Place::new();
    let mut book = Written::default();
    std::fs::create_dir_all(p.file().parent().unwrap()).unwrap();
    std::fs::write(p.file(), b"before").unwrap();
    put(&p, &mut book, b"after");
    assert_eq!(std::fs::read(p.file()).unwrap(), b"after");
    assert_eq!(book.written(&p.file()), Some(printed(b"after").as_str()));
    let all = kept(p.base(), &p.file());
    assert_eq!(all.len(), 1);
    assert!(all[0].pinned);
    assert_eq!(read_kept(p.base(), &p.file(), all[0].n).unwrap(), b"before");
    assert!(p.base().join("kept").is_dir());
}

#[test]
fn a_write_over_a_file_that_changed_since_it_was_seen_is_refused() {
    let p = Place::new();
    let mut book = Written::default();
    std::fs::create_dir_all(p.file().parent().unwrap()).unwrap();
    std::fs::write(p.file(), b"seen").unwrap();
    let seen = Some(printed(b"seen"));
    std::fs::write(p.file(), b"moved on").unwrap();
    let done = write(
        p.base(),
        &mut book,
        p.root(),
        &p.file(),
        b"mine",
        Some(&seen),
    );
    assert_eq!(done, Err(Fault::Changed));
    assert_eq!(std::fs::read(p.file()).unwrap(), b"moved on");
    assert_eq!(book.written(&p.file()), None);
}

#[test]
fn a_write_over_a_file_as_seen_goes_through() {
    let p = Place::new();
    let mut book = Written::default();
    let seen = None;
    write(
        p.base(),
        &mut book,
        p.root(),
        &p.file(),
        b"mine",
        Some(&seen),
    )
    .unwrap();
    assert_eq!(std::fs::read(p.file()).unwrap(), b"mine");
}

#[test]
fn the_first_backup_is_pinned_and_survives_the_cap() {
    let p = Place::new();
    let at = p.file();
    keep(p.base(), &at, b"original", None).unwrap();
    for i in 0..(KEPT_AT_MOST + 5) {
        keep(p.base(), &at, format!("copy {i}").as_bytes(), None).unwrap();
    }
    let all = kept(p.base(), &at);
    assert_eq!(all.len(), KEPT_AT_MOST + 1);
    let pinned: Vec<_> = all.iter().filter(|one| one.pinned).collect();
    assert_eq!(pinned.len(), 1);
    assert_eq!(read_kept(p.base(), &at, pinned[0].n).unwrap(), b"original");
    // The oldest others went; the newest stays.
    let newest = all.first().unwrap();
    assert_eq!(
        read_kept(p.base(), &at, newest.n).unwrap(),
        format!("copy {}", KEPT_AT_MOST + 4).as_bytes()
    );
    assert!(read_kept(p.base(), &at, 2).is_err());
}

#[test]
fn the_same_bytes_twice_add_no_backup() {
    let p = Place::new();
    let at = p.file();
    let one = keep(p.base(), &at, b"same", None).unwrap();
    let two = keep(p.base(), &at, b"same", None).unwrap();
    assert_eq!(one, two);
    assert_eq!(kept(p.base(), &at).len(), 1);
}

#[test]
fn a_missing_backup_is_no_such_backup() {
    let p = Place::new();
    assert_eq!(read_kept(p.base(), &p.file(), 7), Err(Fault::NoSuchBackup));
}

#[test]
fn a_path_outside_the_root_escapes() {
    let p = Place::new();
    let other = tempfile::tempdir().unwrap();
    assert!(escapes(p.root(), &other.path().join("x.json")));
    assert!(!escapes(p.root(), &p.file()));
}

#[test]
fn a_step_up_escapes() {
    let p = Place::new();
    let at = p.root().join("app").join("..").join("x.json");
    assert!(escapes(p.root(), &at));
}

#[test]
fn a_relative_root_escapes() {
    assert!(escapes(Path::new("rel"), Path::new("rel/app/x.json")));
}

#[test]
fn a_link_inside_the_root_is_refused_and_nothing_goes_through_it() {
    let p = Place::new();
    let elsewhere = tempfile::tempdir().unwrap();
    linked_folder(&p.root().join("app"), elsewhere.path());
    let at = p.file();
    let mut book = Written::default();
    assert_eq!(stand(&book, p.root(), &at, b"x"), Err(Fault::Linked));
    assert_eq!(
        write(p.base(), &mut book, p.root(), &at, b"x", None),
        Err(Fault::Linked)
    );
    assert_eq!(
        remove(p.base(), &mut book, p.root(), &at, None),
        Err(Fault::Linked)
    );
    assert!(!elsewhere.path().join("settings.json").exists());
    assert_eq!(book, Written::default());
}

#[test]
fn removing_takes_the_file_with_a_backup_and_forgets_it() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"mine");
    assert!(book.written(&p.file()).is_some());
    assert_eq!(
        remove(p.base(), &mut book, p.root(), &p.file(), None),
        Ok(true)
    );
    assert!(!p.file().exists());
    assert_eq!(book.written(&p.file()), None);
    let all = kept(p.base(), &p.file());
    assert_eq!(all.len(), 1);
    assert_eq!(read_kept(p.base(), &p.file(), all[0].n).unwrap(), b"mine");
    // The folder right under the root stays.
    assert!(p.root().join("app").is_dir());
}

#[test]
fn removing_clears_emptied_folders_but_not_the_one_under_the_root() {
    let p = Place::new();
    let mut book = Written::default();
    let at = p.root().join("app").join("a").join("b").join("f.txt");
    write(p.base(), &mut book, p.root(), &at, b"x", None).unwrap();
    assert_eq!(remove(p.base(), &mut book, p.root(), &at, None), Ok(true));
    assert!(!p.root().join("app").join("a").exists());
    assert!(p.root().join("app").is_dir());
}

#[test]
fn removing_a_folder_that_still_holds_something_leaves_it() {
    let p = Place::new();
    let mut book = Written::default();
    let at = p.root().join("app").join("a").join("f.txt");
    write(p.base(), &mut book, p.root(), &at, b"x", None).unwrap();
    std::fs::write(p.root().join("app").join("a").join("other"), b"y").unwrap();
    assert_eq!(remove(p.base(), &mut book, p.root(), &at, None), Ok(true));
    assert!(p.root().join("app").join("a").is_dir());
}

#[test]
fn removing_nothing_says_so() {
    let p = Place::new();
    let mut book = Written::default();
    assert_eq!(
        remove(p.base(), &mut book, p.root(), &p.file(), None),
        Ok(false)
    );
}

#[test]
fn restoring_puts_a_backup_back_and_keeps_what_it_covered() {
    let p = Place::new();
    let mut book = Written::default();
    std::fs::create_dir_all(p.file().parent().unwrap()).unwrap();
    std::fs::write(p.file(), b"first").unwrap();
    put(&p, &mut book, b"second");
    let n = kept(p.base(), &p.file())[0].n;
    restore(p.base(), p.root(), &p.file(), n).unwrap();
    assert_eq!(std::fs::read(p.file()).unwrap(), b"first");
    let all = kept(p.base(), &p.file());
    assert_eq!(all.len(), 2);
    assert_eq!(read_kept(p.base(), &p.file(), all[0].n).unwrap(), b"second");
    assert_eq!(
        restore(p.base(), p.root(), &p.file(), 99),
        Err(Fault::NoSuchBackup)
    );
}

#[test]
fn a_file_over_a_mebibyte_is_too_big() {
    let p = Place::new();
    std::fs::create_dir_all(p.file().parent().unwrap()).unwrap();
    std::fs::write(p.file(), vec![b'a'; 1024 * 1024 + 1]).unwrap();
    assert_eq!(on_disk(&p.file()), Err(Fault::TooBig));
    let book = Written::default();
    assert_eq!(stand(&book, p.root(), &p.file(), b"x"), Err(Fault::TooBig));
    assert_eq!(on_disk(&p.root().join("nothing")), Ok(None));
}

#[test]
fn a_ledger_kept_by_the_previous_version_still_loads_and_weighs() {
    let data = tempfile::tempdir().unwrap();
    let p = Place::new();
    let at = p.file();
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, b"settled").unwrap();
    let key = at.to_string_lossy().into_owned();
    let json = serde_json::json!({
        "machine": "desk",
        "consented": true,
        "wrote": { key.clone(): printed(b"settled") },
        "applied": { key: ["doc-1"] },
    });
    let folder = data.path().join("agents");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("ledger.json"), json.to_string()).unwrap();

    let ledger = Ledger::open(data.path(), "desk");
    let book: &dyn Book = &ledger;
    assert_eq!(book.written(&at), Some(printed(b"settled").as_str()));
    assert_eq!(
        stand(&ledger, p.root(), &at, b"settled"),
        Ok(Stand::UpToDate)
    );
    assert_eq!(stand(&ledger, p.root(), &at, b"newer"), Ok(Stand::Write));
}

#[test]
fn a_fault_maps_one_to_one_onto_a_refusal() {
    assert_eq!(Refused::from(Fault::TooBig), Refused::TooBig);
    assert_eq!(Refused::from(Fault::Linked), Refused::Linked);
    assert_eq!(Refused::from(Fault::Changed), Refused::Changed);
    assert_eq!(Refused::from(Fault::NoSuchBackup), Refused::NoSuchBackup);
    assert_eq!(
        Refused::from(Fault::Io("x".into())),
        Refused::Io("x".into())
    );
}

#[test]
fn a_file_that_no_longer_reads_as_seen_is_not_taken_away() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"mine");
    let seen = Some(printed(b"mine"));
    std::fs::write(p.file(), b"outside").unwrap();

    let gone = remove(p.base(), &mut book, p.root(), &p.file(), Some(&seen));
    assert_eq!(gone, Err(Fault::Changed));
    assert_eq!(std::fs::read(p.file()).unwrap(), b"outside");
    assert!(book.written(&p.file()).is_some());

    std::fs::write(p.file(), b"mine").unwrap();
    let gone = remove(p.base(), &mut book, p.root(), &p.file(), Some(&seen));
    assert_eq!(gone, Ok(true));
}

#[test]
fn a_file_written_over_stays_open_to_whoever_it_was() {
    let p = Place::new();
    let mut book = Written::default();
    put(&p, &mut book, b"mine");
    let before = std::fs::metadata(p.file()).unwrap().permissions();

    write_over(p.base(), &p.file(), b"new", None).unwrap();
    assert_eq!(std::fs::metadata(p.file()).unwrap().permissions(), before);
}

fn shelf_of(p: &Place) -> std::path::PathBuf {
    let mut all = std::fs::read_dir(p.base().join("kept")).unwrap();
    all.next().unwrap().unwrap().path()
}

fn copy_file(p: &Place, n: u64) -> std::path::PathBuf {
    shelf_of(p).join(format!("{n:010}"))
}

fn numbers(p: &Place) -> Vec<u64> {
    kept(p.base(), &p.file()).iter().map(|one| one.n).collect()
}

fn copies(p: &Place, cap: Cap, from: usize, count: usize) {
    for turn in from..from + count {
        let body = format!("copy {turn}");
        keep_within(p.base(), &p.file(), body.as_bytes(), None, cap).unwrap();
    }
}

#[test]
fn a_named_copy_outlives_the_backups_cap_and_the_others_still_rotate() {
    let p = Place::new();
    copies(&p, Cap::BACKUPS, 0, 3);
    name(p.base(), &p.file(), 2, "signed").unwrap();

    copies(&p, Cap::BACKUPS, 3, KEPT_AT_MOST + 5);

    let left = numbers(&p);
    assert_eq!(left.len(), KEPT_AT_MOST + 2);
    assert!(left.contains(&1) && left.contains(&2));
    assert!(!left.contains(&3));
    let all = kept(p.base(), &p.file());
    let named = all.iter().find(|one| one.n == 2).unwrap();
    assert_eq!(named.name.as_deref(), Some("signed"));
}

#[test]
fn what_is_asked_for_rotates_the_first_too_and_keeps_the_named() {
    let p = Place::new();
    copies(&p, Cap::ASKED, 0, 3);
    name(p.base(), &p.file(), 2, "signed").unwrap();

    copies(&p, Cap::ASKED, 3, Cap::ASKED.copies + 2);

    let left = numbers(&p);
    assert_eq!(left.len(), Cap::ASKED.copies + 1);
    assert!(left.contains(&2));
    assert!(!left.contains(&1) && !left.contains(&3));
}

#[test]
fn the_newest_copy_stays_even_when_it_alone_is_over_the_bytes() {
    let p = Place::new();
    let cap = Cap {
        bytes: 4,
        ..Cap::ASKED
    };

    copies(&p, cap, 0, 3);

    assert_eq!(numbers(&p), vec![3]);
}

#[test]
fn a_name_over_a_note_whose_copy_was_replaced_is_not_taken_for_one() {
    let p = Place::new();
    copies(&p, Cap::ASKED, 0, 1);
    name(p.base(), &p.file(), 1, "signed").unwrap();
    std::fs::write(copy_file(&p, 1), b"an older Tisty's").unwrap();

    assert_eq!(kept(p.base(), &p.file())[0].name, None);

    let one = Cap {
        copies: 1,
        ..Cap::ASKED
    };
    copies(&p, one, 1, 1);
    assert_eq!(numbers(&p), vec![2]);
}

#[test]
fn naming_a_copy_keeps_what_it_came_from() {
    let p = Place::new();
    let docs: Origin = Some(["mac0-0001".to_string()].into());
    let n = keep(p.base(), &p.file(), b"one", Some(&docs)).unwrap();

    name(p.base(), &p.file(), n, "signed").unwrap();

    assert_eq!(kept_from(p.base(), &p.file(), n, b"one"), docs);
    assert_eq!(
        name(p.base(), &p.file(), n + 1, "no"),
        Err(Fault::NoSuchBackup)
    );
}

#[test]
fn a_dropped_copy_takes_its_note_and_its_path_is_still_told() {
    let p = Place::new();
    assert!(shelved(p.base()).is_empty());
    let n = keep(p.base(), &p.file(), b"one", None).unwrap();
    name(p.base(), &p.file(), n, "signed").unwrap();
    let note = copy_file(&p, n).with_extension("from");
    assert!(note.exists());
    assert_eq!(shelved(p.base()), vec![p.file()]);

    drop_kept(p.base(), &p.file(), n).unwrap();

    assert!(!note.exists());
    assert!(kept(p.base(), &p.file()).is_empty());
    assert_eq!(drop_kept(p.base(), &p.file(), n), Err(Fault::NoSuchBackup));
}

#[test]
fn a_copy_whose_note_cannot_be_read_is_not_taken_by_the_cap() {
    let p = Place::new();
    let one = Cap {
        copies: 1,
        ..Cap::ASKED
    };
    copies(&p, Cap::ASKED, 0, 2);
    std::fs::create_dir(copy_file(&p, 1).with_extension("from")).unwrap();

    copies(&p, one, 2, 1);

    assert_eq!(numbers(&p), vec![3, 1]);
}

#[test]
fn the_number_of_a_dropped_copy_is_never_given_again() {
    let p = Place::new();
    copies(&p, Cap::ASKED, 0, 3);
    drop_kept(p.base(), &p.file(), 2).unwrap();
    drop_kept(p.base(), &p.file(), 3).unwrap();

    copies(&p, Cap::ASKED, 3, 1);

    assert_eq!(numbers(&p), vec![4, 1]);
}

#[test]
fn a_named_copy_whose_bytes_cannot_be_read_is_not_taken_by_the_cap() {
    let p = Place::new();
    copies(&p, Cap::ASKED, 0, 1);
    name(p.base(), &p.file(), 1, "signed").unwrap();
    std::fs::remove_file(copy_file(&p, 1)).unwrap();
    std::fs::create_dir(copy_file(&p, 1)).unwrap();

    assert!(!super::kept::goes(&shelf_of(&p), 1));
}

#[test]
fn a_highest_number_nobody_can_read_never_stops_a_backup() {
    let p = Place::new();
    copies(&p, Cap::BACKUPS, 0, 2);
    for said in ["", "-1", "not a number", "18446744073709551615"] {
        std::fs::write(shelf_of(&p).join("highest.txt"), said).unwrap();
        copies(&p, Cap::BACKUPS, 10 + said.len(), 1);
    }

    assert_eq!(numbers(&p), vec![6, 5, 4, 3, 2, 1]);
}

#[test]
fn a_file_where_its_folder_should_be_is_not_taken_for_one_not_there_yet() {
    let p = Place::new();
    std::fs::write(p.root.path().join("trips"), "mine").unwrap();

    assert!(on_disk(&p.root.path().join("trips/Trip.md")).is_err());
    assert!(on_disk(&p.root.path().join("trips/2026/Trip.md")).is_err());
    assert_eq!(on_disk(&p.root.path().join("none/Trip.md")).unwrap(), None);
}
