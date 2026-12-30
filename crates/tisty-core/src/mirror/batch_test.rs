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
    fn arm(left: usize) {
        crate::cache::step_in("mirror batch", move || match left {
            0 => panic!("the light went off"),
            _ => arm(left - 1),
        });
    }
    arm(n);
    assert!(catch_unwind(AssertUnwindSafe(|| land(home, steps))).is_err());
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
