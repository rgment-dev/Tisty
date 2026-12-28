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
        for at in backup::leftovers(&self.paths) {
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

    let refused = mended(&one.paths);

    assert!(
        matches!(refused, Err(Error::StoreNotPutBack(_))),
        "{refused:?}"
    );
    assert!(!backup::leftovers(&one.paths).contains(&old));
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

    replacing.done().unwrap();
    drop(replacing);
    mended(&one.paths).unwrap();
    assert!(backup::leftovers(&one.paths).contains(&old));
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

/// As 1.60.0 leaves it: no note, and `moved` folders set aside of the two there are.
fn cut_by_an_earlier_one(one: &Computer, moved: &[&str]) -> (PathBuf, PathBuf) {
    let data = one.paths.data();
    let (old, copy) = (data.join(".replaced-9"), data.join(".restoring-9"));
    std::fs::create_dir_all(&old).unwrap();
    for folder in ["store", "docs", "originals"] {
        std::fs::create_dir_all(copy.join(folder)).unwrap();
        std::fs::write(copy.join(folder).join("theirs"), "the copy's").unwrap();
    }
    std::fs::copy(
        data.join("store").join(store::MARKER),
        copy.join("store").join(store::MARKER),
    )
    .unwrap();
    for folder in moved {
        std::fs::rename(data.join(folder), old.join(folder)).unwrap();
    }
    (old, copy)
}

#[test]
fn what_an_earlier_tisty_left_aside_comes_back_whole_wherever_it_was_cut() {
    let (one, _) = before_restoring(false);
    let all = held(one.paths.data());
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let lands = ["store", "docs", "originals"];
    for (out, landed) in (1..=all.len())
        .map(|n| (n, 0))
        .chain([(all.len(), 1), (all.len(), 2)])
    {
        for cuts in 0..12 {
            let (one, _) = before_restoring(false);
            let was = one.stands();
            let (old, copy) = cut_by_an_earlier_one(&one, &all[..out]);
            for folder in &lands[..landed] {
                std::fs::rename(copy.join(folder), one.paths.data().join(folder)).unwrap();
            }
            cut_after("putting back", cuts);
            let cut = is_cut(|| mended(&one.paths).unwrap());

            one.opens();
            one.opens();

            assert_eq!(
                one.stands(),
                was,
                "{out} set aside, {landed} landed, {cuts}"
            );
            assert!(!old.exists() && !copy.exists());
            if !cut {
                break;
            }
        }
    }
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
fn remains_with_no_note_are_never_taken_for_the_pair_of_a_later_copy() {
    let (one, zip) = before_restoring(false);
    let left = one
        .paths
        .data()
        .join(format!("{REPLACED}{}", std::process::id()));
    std::fs::create_dir_all(left.join("docs")).unwrap();
    std::fs::write(left.join("docs/uno.md"), "stale").unwrap();
    let was = one.stands();
    cut_after("swapping", 0);

    assert!(is_cut(|| restores(&one, &zip)));
    one.opens();

    assert_eq!(one.stands(), was);
}

#[test]
fn a_note_begun_late_is_whole_or_not_there() {
    let (one, _) = before_restoring(false);
    let was = one.stands();
    let (old, _) = cut_by_an_earlier_one(&one, &["store"]);
    std::fs::create_dir_all(old.join(BEFORE)).unwrap();
    assert!(noted_late(one.paths.data(), &old).is_err());
    let left = std::fs::read_dir(&old).unwrap().flatten();
    let names: Vec<_> = left.map(|one| one.file_name()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    std::fs::remove_dir(old.join(BEFORE)).unwrap();

    one.opens();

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

/// Remains a restore left where nobody could sweep them, under a name both of two in one process take.
fn piled(one: &Computer, under: &str, folders: &[&str]) {
    let named = std::fs::read_to_string(one.paths.store().join(store::MARKER)).unwrap();
    for folder in folders {
        one.writes(&format!("{under}/{folder}/uno.md"), "stale");
    }
    if folders.contains(&"store") {
        one.writes(&format!("{under}/store/{}", store::MARKER), &named);
    }
}

#[test]
fn remains_of_two_that_nobody_could_sweep_never_take_the_place_of_a_store_in_use() {
    for (old, copy, swept) in [
        (&["store", "docs"][..], &["store"][..], true),
        (&["store", "docs"], &["docs"], false),
        (&["store"], &["attachments"], false),
        (&["attachments"], &["attachments"], false),
        (&["docs"], &["store", "docs"], false),
    ] {
        let (one, _) = before_restoring(false);
        let was = one.stands();
        piled(&one, ".replaced-9", old);
        piled(&one, ".restoring-9", copy);

        one.opens();
        one.opens();

        assert_eq!(one.stands(), was, "{old:?} beside {copy:?}");
        let left = set_aside_in(one.paths.data()).is_empty();
        assert_eq!(left, swept, "{old:?} beside {copy:?}");
    }
}

#[test]
fn a_finished_one_cut_as_it_was_swept_never_comes_back() {
    for old in [&["store", "docs"][..], &["store"], &["docs"]] {
        let (one, _) = before_restoring(false);
        piled(&one, ".replaced-9", old);
        // It took a new name, and has not written with it yet.
        let mut config = Config::load_or_init(&one.paths).unwrap();
        config.device_id = crate::DeviceId(crate::config::new_device_id());
        config.save(&one.paths).unwrap();
        let was = one.stands();

        one.opens();

        assert_eq!(one.stands(), was, "{old:?}");
        assert!(set_aside_in(one.paths.data()).is_empty());
    }
}

/// A new computer had no name for its store until the copy brought one.
#[test]
fn the_store_a_copy_brought_to_a_new_computer_is_not_taken_for_one_another_program_began() {
    let (one, _) = before_restoring(false);
    let was = one.stands();
    piled(&one, ".replaced-9", &["store"]);
    std::fs::remove_file(
        one.paths
            .data()
            .join(".replaced-9/store")
            .join(store::MARKER),
    )
    .unwrap();
    piled(&one, ".restoring-9", &["store"]);

    one.opens();

    assert_eq!(one.stands(), was);
}

#[test]
fn remains_nobody_can_write_in_do_not_keep_tisty_closed() {
    let (one, _) = before_restoring(false);
    piled(&one, ".replaced-9", &["store", "docs"]);
    piled(&one, ".restoring-9", &["store"]);
    std::fs::create_dir_all(one.paths.data().join(".replaced-9").join(TURN)).unwrap();

    mended(&one.paths).unwrap();
}

#[test]
fn an_empty_store_begun_after_an_earlier_one_was_cut_does_not_pass_for_one_in_use() {
    let (one, _) = before_restoring(false);
    let was = one.stands();
    cut_by_an_earlier_one(&one, &["store", "docs"]);
    one.says("from an assistant");

    one.opens();

    assert_eq!(one.stands(), was);
}

/// What 1.61.0 does up to `steps` renames, with its own order: settings, the diary said in the copy, and no note.
fn cut_by_1_61(one: &Computer, zip: &Path, steps: usize) -> bool {
    let data = one.paths.data();
    let (old, copy) = (data.join(".replaced-9"), data.join(".restoring-9"));
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    backup::unpack(&mut zip, &copy, backup::AT_MOST).unwrap();
    let mut config = Config::load_or_init(&one.paths).unwrap();
    config.device_id = crate::DeviceId(crate::config::new_device_id());
    backup::diary_kept_as_it_stood(&one.paths, &copy.join("store"), &config.device_id).unwrap();
    config.save(&one.paths).unwrap();
    std::fs::create_dir_all(&old).unwrap();
    cut_after("swapping", steps);
    is_cut(|| backup::swap(data, &copy, &old).unwrap())
}

/// Everything but the settings, which 1.61.0 had no note of.
fn kept(one: &Computer) -> Tree {
    let mut all = one.stands();
    all.remove(Path::new("config"));
    all
}

#[test]
fn a_cut_of_1_61_that_had_said_the_diary_in_the_copy_comes_back_whole() {
    let mut lost = Vec::new();
    // Six is whole in its place: that one is over.
    for steps in 1..6 {
        let (one, _) = before_restoring(false);
        one.writes("attachments/foto.png", "a picture");
        let config = Config::load_or_init(&one.paths).unwrap();
        let mut store = Store::open(one.paths.store(), config.device_id).unwrap();
        store.append(Op::DiaryAgents { open: false }).unwrap();
        drop(store);
        let zip = one.copied();
        one.says("after the copy");
        let was = kept(&one);
        if !cut_by_1_61(&one, &zip, steps) {
            break;
        }
        one.opens();
        let now = kept(&one);
        if now != was {
            let gone: Vec<_> = was.keys().filter(|name| !now.contains_key(*name)).collect();
            lost.push(format!("step {steps}: gone {gone:?}"));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_cut_while_1_61_was_undoing_keeps_what_had_not_gone_back_yet() {
    let (one, _) = before_restoring(false);
    let was = kept(&one);
    let data = one.paths.data().to_owned();
    let (old, _) = cut_by_an_earlier_one(&one, &["store", "docs", "attachments"]);
    std::fs::rename(old.join("store"), data.join("store")).unwrap();

    one.opens();

    assert_eq!(kept(&one), was);
}
