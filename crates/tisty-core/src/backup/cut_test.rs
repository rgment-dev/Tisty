use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::event::TaskAdd;
use crate::{Config, Op, State, Store, backup};

type Tree = BTreeMap<PathBuf, Vec<u8>>;

fn tree(at: &Path, under: &Path, into: &mut Tree) {
    for one in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let path = one.path();
        match path.is_dir() {
            true => tree(&path, under, into),
            false => {
                let name = path.strip_prefix(under).unwrap().to_owned();
                into.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
}

struct Computer {
    room: tempfile::TempDir,
    paths: Paths,
}

impl Computer {
    fn new() -> Self {
        let room = tempfile::tempdir().unwrap();
        let paths = Paths::new(room.path().join("data"), room.path().join("config"));
        Self { room, paths }
    }

    fn says(&self, title: &str) {
        let config = Config::load_or_init(&self.paths).unwrap();
        let mut store = Store::open(self.paths.store(), config.device_id).unwrap();
        let d = TaskAdd::new(title, "a0");
        store
            .append(Op::TaskAdd {
                id: ulid::Ulid::generate(),
                d,
            })
            .unwrap();
    }

    fn writes(&self, name: &str, body: &str) {
        let at = self.paths.data().join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, body).unwrap();
    }

    fn copied(&self) -> PathBuf {
        let zip = self.room.path().join("copy.zip");
        backup::write(self.paths.data(), &zip, self.paths.cache(), None).unwrap();
        zip
    }

    /// Everything the person has here, settings included.
    fn stands(&self) -> Tree {
        let mut all = Tree::new();
        for folder in brought_back() {
            let at = self.paths.data().join(folder);
            tree(&at, self.paths.data(), &mut all);
        }
        all.retain(|name, _| !name.to_string_lossy().contains("lock"));
        all.insert(
            "config".into(),
            std::fs::read(self.paths.config_file()).unwrap(),
        );
        all
    }

    fn titles(&self) -> Vec<String> {
        let all = store::read_all(self.paths.store()).unwrap();
        let state = State::replay(&all);
        let mut titles: Vec<_> = state.tasks.values().map(|one| one.title.clone()).collect();
        titles.sort();
        titles
    }

    /// As the window does on opening: what was left is put back first, and only then swept.
    fn opens(&self) {
        mended(&self.paths).unwrap();
        for at in backup::leftovers(self.paths.data()) {
            std::fs::remove_dir_all(at).unwrap();
        }
    }
}

/// One with a copy that holds less than it does now, and another with more: what each step finds differs.
fn before_restoring(more_in_the_copy: bool) -> (Computer, PathBuf) {
    let one = Computer::new();
    one.says("in the copy");
    one.writes("docs/uno.md", "the copy's");
    if more_in_the_copy {
        one.writes("attachments/foto.png", "a picture");
        one.writes("originals/uno.md", "one step back");
    }
    let zip = one.copied();
    if more_in_the_copy {
        std::fs::remove_dir_all(one.paths.data().join("attachments")).unwrap();
        let _ = std::fs::remove_dir_all(one.paths.data().join("originals"));
    } else {
        one.writes("attachments/nueva.png", "since the copy");
    }
    one.says("since the copy");
    one.writes("docs/uno.md", "mine");
    (one, zip)
}

fn restores(one: &Computer, zip: &Path) {
    backup::read(&one.paths, zip).unwrap();
}

fn cut_after(seam: &'static str, steps: usize) {
    crate::cache::step_in(seam, move || match steps {
        0 => panic!("cut"),
        left => cut_after(seam, left - 1),
    });
}

fn is_cut(what: impl FnOnce()) -> bool {
    let cut = catch_unwind(AssertUnwindSafe(what)).is_err();
    crate::cache::step_in("swapping", || {});
    crate::cache::step_in("putting back", || {});
    crate::cache::seam("swapping");
    crate::cache::seam("putting back");
    cut
}

#[test]
fn a_restore_cut_at_any_step_goes_back_whole_when_it_opens_again() {
    for more in [false, true] {
        let mut cuts = 0;
        loop {
            let (one, zip) = before_restoring(more);
            let was = one.stands();
            cut_after("swapping", cuts);
            if !is_cut(|| restores(&one, &zip)) {
                assert_eq!(one.titles(), ["in the copy"]);
                break;
            }

            one.opens();

            assert_eq!(
                one.stands(),
                was,
                "cut at step {cuts}, more in the copy: {more}"
            );
            assert!(set_aside_in(one.paths.data()).is_empty());
            backup::read(&one.paths, &zip).unwrap();
            assert_eq!(
                one.titles(),
                ["in the copy"],
                "and it can be restored after"
            );
            cuts += 1;
        }
        assert!(cuts >= 6, "only {cuts} steps were cut");
    }
}

#[test]
fn putting_back_can_be_cut_at_any_step_too() {
    for more in [false, true] {
        for swapped in 0..6 {
            let mut cuts = 0;
            loop {
                let (one, zip) = before_restoring(more);
                let was = one.stands();
                cut_after("swapping", swapped);
                assert!(is_cut(|| restores(&one, &zip)));
                cut_after("putting back", cuts);
                let cut = is_cut(|| mended(&one.paths).unwrap());
                one.opens();
                assert_eq!(one.stands(), was, "{more} {swapped} {cuts}");
                if !cut {
                    break;
                }
                cuts += 1;
            }
            assert!(cuts > 3, "{cuts}");
        }
    }
}

#[test]
fn an_empty_store_another_program_began_meanwhile_never_takes_its_place() {
    let (one, zip) = before_restoring(false);
    let was = one.stands();
    cut_after("swapping", 1);
    assert!(is_cut(|| restores(&one, &zip)));
    assert!(!one.paths.store().exists());
    one.says("from an assistant");

    one.opens();

    assert_eq!(one.stands(), was);
}

#[test]
fn what_cannot_be_put_back_is_neither_opened_over_nor_swept() {
    let (one, zip) = before_restoring(false);
    let was = one.stands();
    cut_after("swapping", 2);
    assert!(is_cut(|| restores(&one, &zip)));
    let old = set_aside_in(one.paths.data()).remove(0);
    let hidden = one.room.path().join("hidden");
    std::fs::rename(old.join("docs"), &hidden).unwrap();

    let left = not_put_back(mended(&one.paths).unwrap_err());

    assert_eq!((left.cause, &left.at), (Cause::Stuck, &old));
    assert!(!backup::leftovers(one.paths.data()).contains(&old));
    std::fs::rename(&hidden, old.join("docs")).unwrap();
    one.opens();
    assert_eq!(one.stands(), was);
}

#[test]
fn a_restore_still_under_way_is_left_alone() {
    let (one, _) = before_restoring(false);
    let (_, old) = free_places(one.paths.data());
    let replacing = Replacing::begun(&one.paths, old.clone()).unwrap();

    assert!(matches!(mended(&one.paths), Err(Error::AlreadyRunning)));

    replacing.done(&one.paths).unwrap();
    drop(replacing);
    mended(&one.paths).unwrap();
    assert!(backup::leftovers(one.paths.data()).contains(&old));
}

#[test]
fn a_note_cut_as_it_was_written_says_nothing_had_moved() {
    let (one, _) = before_restoring(false);
    let was = one.stands();
    let old = one.paths.data().join(format!("{REPLACED}7"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join(BEFORE), b"{\"had\":[\"st").unwrap();

    one.opens();

    assert_eq!(one.stands(), was);
    assert!(!old.exists());
}

#[test]
fn what_a_restore_could_not_sweep_never_comes_back_over_a_later_one() {
    let (one, zip) = before_restoring(false);
    let left = one
        .paths
        .data()
        .join(format!("{REPLACED}{}", std::process::id()));
    std::fs::create_dir_all(left.join("docs")).unwrap();
    std::fs::write(left.join("docs/uno.md"), "stale").unwrap();
    std::fs::write(left.join(BEFORE), b"").unwrap();
    let was = one.stands();
    cut_after("swapping", 3);

    assert!(is_cut(|| restores(&one, &zip)));
    one.opens();

    assert_eq!(one.stands(), was);
}

#[test]
fn a_strangers_copy_is_still_refused_after_one_cut_halfway() {
    let (one, zip) = before_restoring(false);
    let (_other, theirs) = before_restoring(false);
    let was = one.stands();
    cut_after("swapping", 1);
    assert!(is_cut(|| restores(&one, &zip)));

    let refused = backup::read(&one.paths, &theirs);

    assert!(
        matches!(refused, Err(Error::OtherStore { .. })),
        "{refused:?}"
    );
    assert_eq!(one.stands(), was);
}

#[test]
fn settings_that_cannot_be_saved_leave_nothing_to_put_back_later() {
    let (one, zip) = before_restoring(false);
    let config = one.paths.config_file();
    let said = std::fs::read(&config).unwrap();
    let paths = one.paths.clone();
    crate::cache::step_in("saving", move || {
        std::fs::remove_file(paths.config_file()).unwrap();
        std::fs::create_dir_all(paths.config_file().join("in the way")).unwrap();
    });

    assert!(backup::read(&one.paths, &zip).is_err());

    std::fs::remove_dir_all(&config).unwrap();
    std::fs::write(&config, said).unwrap();
    one.opens();
    assert_eq!(one.titles(), ["in the copy", "since the copy"]);
}

#[test]
fn settings_that_never_changed_are_not_written_again_to_go_back() {
    let (one, _) = before_restoring(false);
    let was = one.stands();
    let (_, old) = free_places(one.paths.data());
    drop(Replacing::begun(&one.paths, old).unwrap());
    let config = one.paths.config_file();
    let mut only_read = std::fs::metadata(&config).unwrap().permissions();
    let writable = only_read.clone();
    only_read.set_readonly(true);
    std::fs::set_permissions(&config, only_read).unwrap();

    let put = mended(&one.paths);

    std::fs::set_permissions(&config, writable).unwrap();
    put.unwrap();
    assert_eq!(one.stands(), was);
}

/// As Tisty 1.61.0 leaves it, with no note: `out` set aside and `copy` still to land.
fn left_with_no_note(one: &Computer, out: &[&str], copy: &[&str]) {
    let data = one.paths.data();
    for (under, folders) in [(".replaced-9", out), (".restoring-9", copy)] {
        for folder in folders {
            one.writes(&format!("{under}/{folder}/uno.md"), "stale");
            std::fs::copy(
                data.join("store").join(store::MARKER),
                data.join(under).join(folder).join(store::MARKER),
            )
            .unwrap();
        }
    }
}

const NO_NOTE: [(&[&str], &[&str]); 7] = [
    (&["store"], &["store", "docs"]),
    (&["store", "docs", "attachments"], &["store", "docs"]),
    (&["store", "docs", "attachments"], &["docs"]),
    (&["store", "docs", "attachments"], &[]),
    (&["docs"], &["store", "docs"]),
    (&["store"], &["attachments"]),
    (&[], &["store"]),
];

fn everything_in(data: &Path) -> Tree {
    let mut all = Tree::new();
    tree(data, data, &mut all);
    all
}

/// Those remains do not say what happened, so opening does with them what 1.61.0 did: nothing first, and then sweep.
#[test]
fn what_has_no_note_is_neither_moved_nor_written_in_and_is_swept_whole() {
    for (out, copy) in NO_NOTE {
        for gone in [false, true] {
            let (one, _) = before_restoring(false);
            left_with_no_note(&one, out, copy);
            if gone {
                std::fs::remove_dir_all(one.paths.store()).unwrap();
            }
            let was = everything_in(one.paths.data());

            mended(&one.paths).unwrap();

            assert_eq!(everything_in(one.paths.data()), was, "{out:?} {copy:?}");
            let stands = one.stands();
            one.opens();
            assert_eq!(one.stands(), stands, "{out:?} {copy:?}");
            let left = std::fs::read_dir(one.paths.data()).unwrap().flatten();
            let mut left = left.map(|one| one.file_name().into_string().unwrap());
            assert!(
                !left.any(|name| name.starts_with(".re")),
                "{out:?} {copy:?}"
            );
        }
    }
}

const DAMAGED: [&[u8]; 5] = [
    b"{\"v\":1,\"had\":[\"st",
    b"not a note",
    b"[]",
    b"{\"v\":1}",
    &[0u8; 40],
];

fn not_put_back(refused: Error) -> NotPutBack {
    match refused {
        Error::StoreNotPutBack(left) => left,
        other => panic!("{other:?}"),
    }
}

/// It cannot tell whether what is here is whole, and a mix would go on to the other computers.
fn stays_closed(one: &Computer) -> Error {
    let was = everything_in(one.paths.data());
    let refused = mended(&one.paths).unwrap_err();
    assert_eq!(everything_in(one.paths.data()), was);
    for at in set_aside_in(one.paths.data()) {
        assert!(!backup::leftovers(one.paths.data()).contains(&at));
    }
    refused
}

#[test]
fn a_damaged_note_with_something_set_aside_opens_nothing_and_moves_nothing() {
    for note in DAMAGED {
        for (out, copy) in NO_NOTE {
            let (one, _) = before_restoring(false);
            left_with_no_note(&one, out, copy);
            let old = one.paths.data().join(".replaced-9");
            std::fs::create_dir_all(&old).unwrap();
            std::fs::write(old.join(BEFORE), note).unwrap();
            if out.is_empty() {
                let was = one.stands();
                one.opens();
                assert_eq!(one.stands(), was, "{note:?}");
                assert!(!old.exists(), "{note:?}");
                continue;
            }

            let left = not_put_back(stays_closed(&one));

            assert_eq!((left.cause, &left.at), (Cause::Damaged, &old), "{note:?}");
        }
    }
}

#[test]
fn a_note_damaged_at_any_step_opens_nothing_and_moves_nothing() {
    for back in [false, true] {
        for steps in 0..12 {
            let (one, zip) = before_restoring(true);
            cut_after("swapping", if back { 3 } else { steps });
            if !is_cut(|| restores(&one, &zip)) {
                break;
            }
            if back {
                cut_after("putting back", steps);
                if !is_cut(|| mended(&one.paths).unwrap()) {
                    break;
                }
            }
            let old = set_aside_in(one.paths.data()).remove(0);
            if alone(&old) {
                continue;
            }
            std::fs::write(old.join(BEFORE), b"damaged").unwrap();

            let left = not_put_back(stays_closed(&one));

            assert_eq!((left.cause, &left.at), (Cause::Damaged, &old));
        }
    }
}

#[test]
fn a_note_of_a_newer_version_is_never_guessed_at() {
    for out in [&["store", "docs"][..], &[]] {
        let (one, _) = before_restoring(false);
        left_with_no_note(&one, out, &["docs"]);
        let old = one.paths.data().join(".replaced-9");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(
            old.join(BEFORE),
            br#"{"v":2,"had":["store"],"config":null}"#,
        )
        .unwrap();

        let left = not_put_back(stays_closed(&one));

        assert_eq!((left.cause, &left.at), (Cause::Newer, &old), "{out:?}");
        let newer = Error::UnsupportedVersion {
            version: 2,
            device: String::new(),
        };
        assert_eq!(left.why, newer.to_string());
    }
}

fn cut_halfway() -> (Computer, Tree, PathBuf) {
    let (one, zip) = before_restoring(false);
    let was = one.stands();
    cut_after("swapping", 2);
    assert!(is_cut(|| restores(&one, &zip)));
    let old = set_aside_in(one.paths.data()).remove(0);
    (one, was, old)
}

#[test]
fn a_note_this_account_may_not_write_is_denied_until_it_may() {
    let (one, was, old) = cut_halfway();
    let note = old.join(BEFORE);
    let mut only_read = std::fs::metadata(&note).unwrap().permissions();
    let writable = only_read.clone();
    only_read.set_readonly(true);
    std::fs::set_permissions(&note, only_read).unwrap();

    let left = not_put_back(stays_closed(&one));

    std::fs::set_permissions(&note, writable).unwrap();
    assert_eq!((left.cause, &left.at), (Cause::Denied, &old));
    one.opens();
    assert_eq!(one.stands(), was);
    assert!(!old.exists());
}

#[test]
fn a_damaged_note_made_good_again_puts_everything_back() {
    let (one, was, old) = cut_halfway();
    let note = old.join(BEFORE);
    let good = std::fs::read(&note).unwrap();
    std::fs::write(&note, b"not a note").unwrap();

    let left = not_put_back(stays_closed(&one));

    assert_eq!((left.cause, &left.at), (Cause::Damaged, &old));
    std::fs::write(&note, good).unwrap();
    one.opens();
    assert_eq!(one.stands(), was);
    assert!(!old.exists());
}

#[test]
fn the_technical_reason_is_kept_for_the_log_and_never_said() {
    let (one, _, old) = cut_halfway();
    std::fs::write(old.join(BEFORE), b"not a note").unwrap();

    let refused = mended(&one.paths).unwrap_err();

    let told = refused.told();
    assert!(
        told.iter().any(|(name, fact)| *name == "why"
            && matches!(fact, Fact::Why(why) if why.contains("line 1 column"))),
        "{told:?}"
    );
    let said = refused.to_string();
    assert!(!said.contains("line 1 column"), "{said}");
}

#[test]
fn an_empty_note_is_over_and_only_swept() {
    for (out, copy) in NO_NOTE {
        let (one, _) = before_restoring(false);
        left_with_no_note(&one, out, copy);
        let old = one.paths.data().join(".replaced-9");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join(BEFORE), b"").unwrap();
        let was = one.stands();

        one.opens();

        assert_eq!(one.stands(), was, "{out:?}");
        assert!(!old.exists(), "{out:?}");
    }
}

/// Something nobody expected stands where a folder of the copy goes, so the restore fails with no cut.
fn in_the_way_of_the_documents(data: PathBuf) {
    crate::cache::step_in("swapping", move || {
        if there(&data.join("docs")) {
            return in_the_way_of_the_documents(data);
        }
        std::fs::create_dir_all(data.join("docs/in the way")).unwrap();
    });
}

/// A page saves the first version of a document while the restore reads both histories.
#[test]
fn what_is_begun_while_a_restore_that_fails_was_reading_is_still_here() {
    let (one, zip) = before_restoring(false);
    let data = one.paths.data().to_owned();
    assert!(!data.join("history").exists());
    let first = data.join("history/uno/first.md");
    crate::cache::step_in("saving", move || {
        std::fs::create_dir_all(first.parent().unwrap()).unwrap();
        std::fs::write(first, "what it said before").unwrap();
    });
    in_the_way_of_the_documents(data.clone());

    let failed = backup::read(&one.paths, &zip);

    assert!(matches!(failed, Err(Error::Io(_))), "{failed:?}");
    one.opens();
    assert!(data.join("history/uno/first.md").exists());
    assert_eq!(one.titles(), ["in the copy", "since the copy"]);
}

/// A power cut right after must not find the copy still on its way to the disk and what it replaced gone.
#[test]
fn every_file_of_the_copy_is_on_the_disk_before_the_note_is_emptied() {
    let (one, zip) = before_restoring(true);
    crate::counting::flushes_from_now();

    let files = backup::read(&one.paths, &zip).unwrap().files as u64;

    assert!(files > 2 && crate::counting::flushes_from_now() > files);
}
