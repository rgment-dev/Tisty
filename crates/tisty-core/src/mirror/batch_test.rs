use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::mirror::Finish;

const HERE: &str = "dev_here";

struct Desk {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}

fn desk() -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let (home, root) = (dir.path().join("mirrors"), dir.path().join("out"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("b.md"), "old b").unwrap();
    std::fs::write(root.join("c.md"), "old c").unwrap();
    Desk {
        _dir: dir,
        home,
        root,
    }
}

impl Desk {
    fn step(&self, name: &str, was: Option<&str>, will: Option<&str>) -> Step {
        Step {
            root: self.root.clone(),
            at: self.root.join(name),
            seen: was.map(|one| printed(one.as_bytes())),
            will: will.map(|one| one.as_bytes().to_vec()),
        }
    }

    // One made in a folder of its own, one written over and one taken away.
    fn steps(&self) -> [Step; 3] {
        [
            self.step("new/a.md", None, Some("new a")),
            self.step("b.md", Some("old b"), Some("new b")),
            self.step("c.md", Some("old c"), None),
        ]
    }

    fn says(&self) -> [Option<String>; 3] {
        ["new/a.md", "b.md", "c.md"].map(|one| std::fs::read_to_string(self.root.join(one)).ok())
    }

    fn turns(&self) -> usize {
        let all = std::fs::read_dir(&self.home)
            .into_iter()
            .flatten()
            .flatten();
        all.filter(|one| one.file_name().to_string_lossy().starts_with(TURN))
            .count()
    }

    fn cut_at(&self, n: usize) {
        cut_at(n, &self.home, &self.steps());
    }
}

// The process goes off right before writing step `n`, or once all are written.
fn cut_at(n: usize, home: &Path, steps: &[Step]) {
    cut_by(n, home, steps, folder_mark);
}

fn cut_by(n: usize, home: &Path, steps: &[Step], marks: Marks) {
    fn arm(left: usize) {
        crate::cache::step_in("mirror batch", move || match left {
            0 => panic!("the light went off"),
            _ => arm(left - 1),
        });
    }
    arm(n);
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            land_by(home, steps, &|_| Ok(()), marks)
        }))
        .is_err()
    );
}

fn before() -> [Option<String>; 3] {
    [None, Some("old b".into()), Some("old c".into())]
}

fn after() -> [Option<String>; 3] {
    [Some("new a".into()), Some("new b".into()), None]
}

#[test]
fn all_of_them_land_and_nothing_is_left_behind() {
    let desk = desk();
    land(&desk.home, &desk.steps()).unwrap();
    assert_eq!((desk.says(), desk.turns()), (after(), 0));
    assert_eq!(
        crate::linked::kept(&desk.home, &desk.root.join("c.md")).len(),
        1
    );
    assert_eq!(mended(&desk.home, HERE), Mended::default());
    assert_eq!(desk.says(), after());
}

#[test]
fn one_that_cannot_be_written_leaves_all_as_they_were() {
    let desk = desk();
    let mut steps = desk.steps().to_vec();
    steps.push(desk.step("d.md", Some("never there"), Some("d")));
    let stopped = land(&desk.home, &steps).unwrap_err();
    assert_eq!((stopped.why, stopped.left), (Fault::Changed, false));
    assert_eq!((desk.says(), desk.turns()), (before(), 0));

    let outside = Step {
        at: desk.root.join("../x.md"),
        ..desk.step("x", None, Some("x"))
    };
    let [a, b, _] = desk.steps();
    assert_eq!(
        land(&desk.home, &[a, b, outside]).unwrap_err().why,
        Fault::Linked
    );
    assert_eq!(desk.says(), before());
}

#[test]
fn a_file_changed_halfway_takes_the_others_back_and_keeps_its_change() {
    let desk = desk();
    let at = desk.root.join("c.md");
    crate::cache::step_in("mirror batch", move || {
        crate::cache::step_in("mirror batch", move || std::fs::write(at, "mine").unwrap());
    });
    let stopped = land(&desk.home, &desk.steps()).unwrap_err();
    assert_eq!((stopped.why, stopped.left), (Fault::Changed, false));
    assert_eq!(
        desk.says(),
        [None, Some("old b".into()), Some("mine".into())]
    );
    assert!(
        !desk.root.join("new").exists()
            || std::fs::read_dir(desk.root.join("new"))
                .unwrap()
                .next()
                .is_none()
    );
}

#[test]
fn the_light_going_off_at_any_step_leaves_all_as_they_were() {
    for n in 0..=3 {
        let desk = desk();
        desk.cut_at(n);
        assert_eq!(mended(&desk.home, HERE), Mended::default(), "cut at {n}");
        assert_eq!((desk.says(), desk.turns()), (before(), 0), "cut at {n}");
    }
}

#[test]
fn what_the_person_changed_after_the_cut_stays() {
    let desk = desk();
    desk.cut_at(3);
    std::fs::write(desk.root.join("b.md"), "mine").unwrap();
    let told = mended(&desk.home, HERE);
    assert_eq!(
        told,
        Mended {
            left: vec![Left(desk.root.join("b.md"))],
            ..Mended::default()
        }
    );
    assert_eq!(
        desk.says(),
        [None, Some("mine".into()), Some("old c".into())]
    );
}

#[test]
fn a_disk_that_is_away_is_waited_for() {
    let desk = desk();
    desk.cut_at(3);
    let away = desk.root.with_file_name("away");
    std::fs::rename(&desk.root, &away).unwrap();
    let told = mended(&desk.home, HERE);
    assert!(told.stuck.is_some());
    assert_eq!(told.waits, desk.steps().map(|one| one.at));
    assert_eq!(desk.turns(), 1);
    std::fs::rename(&away, &desk.root).unwrap();
    assert_eq!(mended(&desk.home, HERE), Mended::default());
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_turn_that_never_began_or_was_done_touches_nothing_and_one_of_a_newer_tisty_waits() {
    let desk = desk();
    for note in [None, Some(""), Some("{\"v\":1,\"st")] {
        let folder = desk.home.join("turn-x");
        std::fs::create_dir_all(&folder).unwrap();
        if let Some(note) = note {
            std::fs::write(folder.join(NOTE), note).unwrap();
        }
        assert_eq!(mended(&desk.home, HERE), Mended::default());
        assert_eq!((desk.says(), desk.turns()), (before(), 0));
    }
    let folder = desk.home.join("turn-y");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(NOTE), r#"{"v":2,"steps":[]}"#).unwrap();
    assert!(mended(&desk.home, HERE).stuck.is_some());
    assert_eq!(desk.turns(), 1);
}

#[test]
fn a_disk_that_is_away_does_not_keep_the_other_folders_halfway() {
    let desk = desk();
    let disk = desk.root.with_file_name("disk");
    std::fs::create_dir_all(&disk).unwrap();
    let there = Step {
        root: disk.clone(),
        at: disk.join("z.md"),
        seen: None,
        will: Some(b"z".to_vec()),
    };
    let [a, b, c] = desk.steps();
    let steps = [a, b, c, there];
    cut_at(4, &desk.home, &steps);
    let away = disk.with_file_name("away");
    std::fs::rename(&disk, &away).unwrap();
    let told = mended(&desk.home, HERE);
    assert!(told.stuck.is_some());
    assert_eq!(told.waits, [disk.join("z.md")], "and no other one");
    assert_eq!((desk.says(), desk.turns()), (before(), 1));
    std::fs::rename(&away, &disk).unwrap();
    assert_eq!(mended(&desk.home, HERE), Mended::default());
    assert!(!disk.join("z.md").exists());
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_file_still_in_the_cloud_stops_the_batch_before_it_writes_beside_it() {
    let desk = desk();
    std::fs::write(desk.root.join(".new.md.icloud"), "").unwrap();
    let [_, b, c] = desk.steps();
    let stopped = land(&desk.home, &[b, c, desk.step("new.md", None, Some("new"))]).unwrap_err();
    assert_eq!(
        (stopped.at, stopped.left),
        (desk.root.join("new.md"), false)
    );
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_turn_that_waits_for_its_disk_never_undoes_a_later_one_that_ended() {
    let desk = desk();
    let disk = desk.root.with_file_name("disk");
    std::fs::create_dir_all(&disk).unwrap();
    let there = Step {
        root: disk.clone(),
        at: disk.join("z.md"),
        seen: None,
        will: Some(b"z".to_vec()),
    };
    let [a, b, c] = desk.steps();
    cut_at(4, &desk.home, &[a, b, c, there]);
    let away = disk.with_file_name("away");
    std::fs::rename(&disk, &away).unwrap();
    assert!(mended(&desk.home, HERE).stuck.is_some());
    land(&desk.home, &desk.steps()).unwrap();
    std::fs::rename(&away, &disk).unwrap();
    let again = Step {
        root: disk.clone(),
        at: disk.join("z.md"),
        seen: Some(printed(b"z")),
        will: Some(b"more".to_vec()),
    };
    let why = land(&desk.home, std::slice::from_ref(&again)).unwrap_err();
    assert!(!why.left && why.at == again.at, "it is still to go back");
    assert_eq!(mended(&desk.home, HERE), Mended::default());
    assert_eq!(desk.says(), after());
    assert!(!disk.join("z.md").exists());
    assert_eq!(desk.turns(), 0);
}

#[test]
fn a_file_a_newer_tisty_has_yet_to_put_back_is_not_written() {
    let desk = desk();
    let steps = desk.steps();
    let turn = desk.home.join(format!("{TURN}later"));
    std::fs::create_dir_all(&turn).unwrap();
    let note =
        serde_json::json!({ "v": 9, "more": 1, "steps": [{ "at": steps[1].at, "new": true }] });
    std::fs::write(turn.join(NOTE), note.to_string()).unwrap();
    let why = land(&desk.home, &steps).unwrap_err();
    assert_eq!(why.at, steps[1].at);
    let told = mended(&desk.home, HERE);
    assert_eq!(told.waits, [steps[1].at.clone()]);
    assert_eq!(desk.says(), before());
}

#[test]
fn a_file_put_back_after_a_cut_opens_to_whom_it_did() {
    let desk = desk();
    let taken = desk.steps().into_iter().find(|one| one.will.is_none());
    let at = taken.unwrap().at;
    let may = || std::fs::metadata(&at).unwrap().permissions();
    let was = may();
    cut_at(3, &desk.home, &desk.steps());
    assert!(!at.exists());
    mended(&desk.home, HERE);
    assert_eq!(may(), was);
}

fn agreed(desk: &Desk, name: &str, words: &str) {
    let print = printed(words.as_bytes());
    let at = desk.root.join(name);
    let known = |book: &mut Book| book.known(&at, "d", "m/out", &print, Finish::default());
    Book::change(&desk.home, HERE, known).unwrap();
}

fn known(desk: &Desk) -> [bool; 2] {
    let book = Book::open(&desk.home, HERE).unwrap();
    ["b.md", "c.md"].map(|one| book.row(&desk.root.join(one)).is_some())
}

#[test]
fn what_was_agreed_of_a_file_changed_after_the_cut_is_forgotten_though_others_still_wait() {
    let desk = desk();
    agreed(&desk, "b.md", "old b");
    agreed(&desk, "c.md", "old c");
    let disk = desk.root.with_file_name("disk");
    std::fs::create_dir_all(&disk).unwrap();
    let there = Step {
        root: disk.clone(),
        at: disk.join("z.md"),
        seen: None,
        will: Some(b"z".to_vec()),
    };
    let [a, b, c] = desk.steps();
    cut_at(4, &desk.home, &[a, b, c, there]);
    std::fs::write(desk.root.join("b.md"), "mine").unwrap();
    std::fs::rename(&disk, disk.with_file_name("away")).unwrap();
    let told = mended(&desk.home, HERE);
    assert_eq!(told.left, [Left(desk.root.join("b.md"))]);
    assert_eq!(told.waits, [disk.join("z.md")]);
    assert_eq!(known(&desk), [false, true]);
    assert_eq!(mended(&desk.home, HERE).left, [], "it is told once");
}

#[test]
fn a_file_changed_after_the_cut_is_told_again_while_the_book_cannot_forget_it() {
    let desk = desk();
    desk.cut_at(3);
    std::fs::write(desk.root.join("b.md"), "mine").unwrap();
    let book = desk.home.join("book.json");
    std::fs::write(&book, r#"{"v":9}"#).unwrap();
    let told = mended(&desk.home, HERE);
    assert_eq!(told.waits, [desk.root.join("b.md")]);
    assert!(told.left.is_empty() && told.stuck.is_some());
    std::fs::remove_file(&book).unwrap();
    assert_eq!(mended(&desk.home, HERE).left.len(), 1);
}

fn unmarked(_: &Path) -> Option<FolderMark> {
    None
}

fn born(at: &Path, born: Option<u64>) -> Option<FolderMark> {
    folder_mark(at).map(|one| FolderMark { born, ..one })
}

fn dated(at: &Path) -> Option<FolderMark> {
    born(at, Some(7))
}

fn undated(at: &Path) -> Option<FolderMark> {
    born(at, None)
}

/// With other numbers for their disks, as some systems give after a restart.
fn renumbered(one: FolderMark) -> FolderMark {
    FolderMark {
        mark: format!("f{}", one.mark),
        ..one
    }
}

fn dated_anew(at: &Path) -> Option<FolderMark> {
    dated(at).map(renumbered)
}

fn undated_anew(at: &Path) -> Option<FolderMark> {
    undated(at).map(renumbered)
}

/// Another folder that was given the index of one that is gone.
fn made_later(at: &Path) -> Option<FolderMark> {
    born(at, Some(8))
}

/// A folder with a `.disk` in it is where another disk begins.
fn disks(at: &Path) -> Option<FolderMark> {
    let inner = at.ancestors().any(|up| up.join(".disk").exists());
    let one = folder_mark(at)?;
    let (_, index) = one.mark.split_once(':')?;
    let mark = format!("{}:{index}", if inner { 2 } else { 1 });
    Some(FolderMark { mark, ..one })
}

/// Its disk goes, and leaves the folder it was mounted on.
fn unmounted(folder: &Path) -> PathBuf {
    let away = folder.with_file_name("away");
    std::fs::rename(folder, &away).unwrap();
    std::fs::create_dir(folder).unwrap();
    away
}

fn mounted(away: &Path, folder: &Path) {
    std::fs::remove_dir(folder).unwrap();
    std::fs::rename(away, folder).unwrap();
}

fn before_step(n: usize, what: impl FnOnce() + 'static) {
    crate::cache::step_in("mirror batch", move || match n {
        0 => what(),
        _ => before_step(n - 1, what),
    });
}

fn empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).unwrap().next().is_none()
}

#[test]
fn an_empty_folder_a_disk_left_during_the_call_takes_nothing_back() {
    for marks in [folder_mark as Marks, unmarked] {
        let desk = desk();
        let root = desk.root.clone();
        before_step(1, move || drop(unmounted(&root)));
        let [a, b, c] = desk.steps();
        let stopped = land_by(&desk.home, &[c, b, a], &|_| Ok(()), marks).unwrap_err();
        assert!(stopped.left);
        assert!(empty(&desk.root));
        let told = mended_by(&desk.home, HERE, marks);
        assert!(told.stuck.is_some() && told.left.is_empty());
        assert!(empty(&desk.root) && desk.turns() == 1);
        mounted(&desk.root.with_file_name("away"), &desk.root);
        assert_eq!(mended_by(&desk.home, HERE, marks), Mended::default());
        assert_eq!((desk.says(), desk.turns()), (before(), 0));
    }
}

/// Another mark each time it is asked, as a cloud drive may give.
fn unsteady(at: &Path) -> Option<FolderMark> {
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    at.exists().then(|| FolderMark {
        mark: format!("1:{n:x}"),
        born: Some(7),
    })
}

#[test]
fn a_folder_that_changes_its_mark_and_keeps_its_files_is_still_the_same() {
    let desk = desk();
    land_by(&desk.home, &desk.steps(), &|_| Ok(()), unsteady).unwrap();
    assert_eq!((desk.says(), desk.turns()), (after(), 0));

    let desk = self::desk();
    let [_, b, c] = desk.steps();
    let no = |n| if n == 1 { Err(Fault::Changed) } else { Ok(()) };
    let stopped = land_by(&desk.home, &[c, b], &no, unsteady).unwrap_err();
    assert!(!stopped.left);
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_new_file_is_never_made_in_the_empty_folder_a_disk_left() {
    let desk = desk();
    let root = desk.root.clone();
    before_step(0, move || drop(unmounted(&root)));
    let [a, ..] = desk.steps();
    let stopped = land(&desk.home, &[a]).unwrap_err();
    assert!(!stopped.left && empty(&desk.root));
}

#[test]
fn an_empty_folder_a_disk_left_before_a_restart_takes_nothing_back() {
    for marks in [folder_mark as Marks, dated_anew, undated_anew, unmarked] {
        let desk = desk();
        agreed(&desk, "b.md", "old b");
        desk.cut_at(3);
        let away = unmounted(&desk.root);
        let told = mended_by(&desk.home, HERE, marks);
        assert!(told.stuck.is_some() && told.left.is_empty());
        assert_eq!(told.waits, desk.steps().map(|one| one.at));
        assert!(empty(&desk.root) && desk.turns() == 1);
        mounted(&away, &desk.root);
        assert_eq!(mended_by(&desk.home, HERE, marks), Mended::default());
        assert_eq!((desk.says(), desk.turns()), (before(), 0));
    }
}

/// The only files of the folder, all of them taken.
fn all_taken(desk: &Desk) -> [Step; 2] {
    [("b.md", "old b"), ("c.md", "old c")].map(|(one, was)| desk.step(one, Some(was), None))
}

#[test]
fn a_folder_emptied_by_the_turn_itself_has_its_files_back() {
    let desk = desk();
    let [b, c] = all_taken(&desk);
    let last = |n| if n == 2 { Err(Fault::Changed) } else { Ok(()) };
    let steps = [b.clone(), c.clone(), desk.step("z.md", None, Some("z"))];
    let stopped = land_while(&desk.home, &steps, &last).unwrap_err();
    assert!(!stopped.left);
    assert_eq!((desk.says(), desk.turns()), (before(), 0));

    cut_at(2, &desk.home, &[b, c]);
    assert!(empty(&desk.root));
    assert_eq!(mended(&desk.home, HERE), Mended::default());
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn an_empty_folder_nobody_can_tell_apart_waits_until_something_known_is_in_it() {
    // Without a date on both sides, the number of the disk still counts.
    let pairs: [[Marks; 2]; 4] = [
        [undated, undated_anew],
        [undated, dated_anew],
        [dated, undated_anew],
        [dated, made_later],
    ];
    for [then, now] in pairs {
        let desk = desk();
        agreed(&desk, "d.md", "old d");
        let taken = all_taken(&desk);
        cut_by(2, &desk.home, &taken, then);
        let told = mended_by(&desk.home, HERE, now);
        assert_eq!(told.waits, taken.map(|one| one.at));
        assert!(empty(&desk.root) && desk.turns() == 1);
        std::fs::write(desk.root.join("d.md"), "old d").unwrap();
        assert_eq!(mended_by(&desk.home, HERE, now), Mended::default());
        assert_eq!((desk.says(), desk.turns()), (before(), 0));
    }
}

#[test]
fn a_folder_whose_disk_goes_by_another_number_has_all_its_files_back() {
    let desk = desk();
    cut_by(2, &desk.home, &all_taken(&desk), dated);
    assert!(empty(&desk.root));
    let away = unmounted(&desk.root);
    let told = mended_by(&desk.home, HERE, dated_anew);
    assert!(told.stuck.is_some(), "another folder with the same name");
    assert!(empty(&desk.root) && desk.turns() == 1);
    mounted(&away, &desk.root);
    assert_eq!(mended_by(&desk.home, HERE, dated_anew), Mended::default());
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_turn_noted_with_no_date_goes_back_by_the_number_of_its_disk() {
    let desk = desk();
    cut_by(2, &desk.home, &all_taken(&desk), dated);
    let turns = std::fs::read_dir(&desk.home).unwrap().flatten();
    let mut turns = turns.filter(|one| one.file_name().to_string_lossy().starts_with(TURN));
    let note = turns.next().unwrap().path().join(NOTE);
    let mut said: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
    for one in said["steps"].as_array_mut().unwrap() {
        assert!(one.as_object_mut().unwrap().remove("born").is_some());
    }
    std::fs::write(&note, said.to_string()).unwrap();
    assert!(mended_by(&desk.home, HERE, dated_anew).stuck.is_some());
    assert_eq!(mended_by(&desk.home, HERE, dated), Mended::default());
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_file_made_in_the_empty_folder_a_disk_left_does_not_bring_the_others_there() {
    let desk = desk();
    let root = desk.root.clone();
    before_step(1, move || drop(unmounted(&root)));
    let [a, b, c] = desk.steps();
    let stopped = land_by(&desk.home, &[c, a, b], &|_| Ok(()), unmarked).unwrap_err();
    assert!(stopped.left);
    assert_eq!(desk.says(), [None, None, None]);
    std::fs::remove_dir(desk.root.join("new")).unwrap();
    mounted(&desk.root.with_file_name("away"), &desk.root);
    assert_eq!(mended_by(&desk.home, HERE, unmarked), Mended::default());
    assert_eq!((desk.says(), desk.turns()), (before(), 0));
}

#[test]
fn a_disk_mounted_further_in_is_waited_for_though_the_rest_of_the_folder_is_here() {
    let desk = desk();
    let inner = desk.root.join("deep/inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join(".disk"), "").unwrap();
    std::fs::write(inner.join("x.md"), "old x").unwrap();
    let x = desk.step("deep/inner/x.md", Some("old x"), None);
    let [_, b, c] = desk.steps();
    let at = inner.clone();
    before_step(2, move || drop(unmounted(&at)));
    let no = |n| if n == 2 { Err(Fault::Changed) } else { Ok(()) };
    let stopped = land_by(&desk.home, &[x.clone(), b, c], &no, disks).unwrap_err();
    assert!(stopped.left && empty(&inner));
    assert_eq!(desk.says(), before());
    assert_eq!(
        mended_by(&desk.home, HERE, disks).waits,
        std::slice::from_ref(&x.at)
    );
    assert!(empty(&inner));
    mounted(&inner.with_file_name("away"), &inner);
    assert_eq!(mended_by(&desk.home, HERE, disks), Mended::default());
    assert_eq!(std::fs::read_to_string(&x.at).unwrap(), "old x");
}
