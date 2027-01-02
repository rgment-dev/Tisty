//! What stops for good: writing that the person did not allow, and an old book nobody can tell what it says.

use serde_json::json;
use tisty_core::api::syncing::mirror::{Act, Grant, Stood, Why};
use tisty_plugin::keeping::{CHOSEN, FOLDER, folder_keeper};
use tisty_plugin::record::RECORDS;

use super::tests::{ALL, Cut, Lab, agents_of, cut, from_1_61, machine, next};
use super::*;
use crate::answers::agents_chosen::as_led;
use crate::answers::agents_sync::tests::put;
use crate::answers::agents_sync::{consented_here, turned, waits_marked};
use crate::plugins::kept::mirrors::waking::Heard;
use crate::plugins::running::agents_folder::agents_unwritten;
use crate::plugins::running::mirrors::stopped::told;
use crate::plugins::running::went::plugins_run_here;

impl Lab {
    /// As the person has it now, for the mirrors and on the disk that the old round goes by.
    fn has(&self, record: Installed) {
        let at = self.paths().plugins().join(RECORDS).join("agents.json");
        std::fs::write(at, serde_json::to_vec(&record).unwrap()).unwrap();
        *self.record.borrow_mut() = Some(record);
        assert_ne!(self.unwritten().as_deref(), Some("pluginWentAgents"));
    }

    /// A community plugin the person chose to show the folder of the agents.
    fn keeps_the_folder(&self, id: &str) {
        let mut record = agents_of("1.0.0", "listed", &["docs.read", "ui.cards"]);
        record.id = id.to_owned();
        let paths = self.paths();
        let at = paths.plugins().join(RECORDS).join(format!("{id}.json"));
        std::fs::write(at, serde_json::to_vec(&record).unwrap()).unwrap();
        let chosen = json!({ "kinds": { FOLDER: id }, "answered": [FOLDER] });
        put(&paths.private().join(CHOSEN), &chosen.to_string());
        let keeper = folder_keeper(&paths.plugins(), &paths.private(), true);
        assert_eq!(keeper.unwrap().id, id);
    }

    fn unwritten(&self) -> Option<String> {
        agents_unwritten(&self.paths(), true).map(|why| why.code.to_string())
    }

    fn is_told(&self, crossed: Crossed) -> Option<&'static str> {
        let mut said = None;
        told((self.paths().data(), &machine()), crossed, |one| {
            said = Some(one);
            Heard::Done
        });
        said
    }

    fn damages_the_book(&self) -> Vec<u8> {
        self.has(next());
        let was = std::fs::read(self.ledger_at()).unwrap();
        std::fs::write(self.ledger_at(), &was[..was.len() / 2]).unwrap();
        was
    }

    /// Until it is put aside, with the old round going on meanwhile.
    fn gives_up(&self) {
        for _ in 1..TRIES {
            assert_eq!(self.goes(), Crossed::Again);
            assert!(self.waits());
            if plugins_run_here() {
                self.old_round();
            }
            self.mirrors();
        }
        assert_eq!(self.goes(), Crossed::Anew);
        assert!(!self.waits());
    }

    fn says_yes(&self) {
        self.on(&mut |here| {
            let now = held(&self.session);
            let records = [next()];
            let judge = Judge::of(
                here,
                &now.paths,
                (as_it_stands, &records),
                named(&now.state),
            );
            let grants: Vec<_> = (now.state.mirrors())
                .map(|one| {
                    let to = one.union.iter().flat_map(|union| &union.to);
                    let root = |place: &str| judge.root(&whose(), place);
                    let roots = to.filter_map(|to| Some((to.place.clone(), root(&to.place)?)));
                    let grant = Grant {
                        said: one.print(),
                        roots: roots.collect(),
                        ..Grant::default()
                    };
                    (one.name(), grant)
                })
                .collect();
            Book::change(&now.paths.mirrors(), &machine(), |book| {
                for (name, grant) in grants {
                    book.grant(&name, Some(grant));
                }
            })
            .unwrap();
        });
    }
}

const CLAUDE: &str = ".claude/CLAUDE.md";
const CODEX: &str = ".codex/AGENTS.md";

#[test]
fn who_denied_writing_is_told_once_and_no_file_changes() {
    if !plugins_run_here() {
        return;
    }
    for lacks in ["mirror.out", "mirror.obeyed"] {
        let lab = from_1_61();
        lab.has(without(lacks));
        let was = lab.theirs();
        assert_eq!(lab.unwritten().as_deref(), Some("agentsDenied"));

        assert_eq!(lab.goes(), Crossed::Denied);
        assert_eq!(lab.is_told(Crossed::Denied), Some("agentsStoppedDenied"));
        lab.types("Tests first.", "Tests last.");
        for _ in 0..=TRIES {
            assert_eq!(lab.goes(), Crossed::Denied);
            assert_eq!(lab.is_told(Crossed::Denied), None, "only once");
            lab.old_round();
            lab.mirrors();
        }
        assert!(lab.theirs() == was);
        assert!(!lab.over());

        lab.has(next());
        assert_eq!(lab.unwritten(), None);
        assert_eq!(lab.goes(), Crossed::Settled);
        assert!(lab.over(), "once let, it goes over with no other question");
        lab.mirrors();
        assert_eq!(lab.says(CLAUDE).unwrap(), "# Claude\nTests last.\n");
    }
}

#[test]
fn who_never_let_the_old_round_write_is_told_nothing() {
    let lab = from_1_61();
    std::fs::remove_file(lab.ledger_at()).unwrap();
    lab.has(agents_of(
        "1.1.0",
        "reviewed-to-change-tisty",
        &["docs.read", "ui.cards"],
    ));
    assert_eq!(lab.goes(), Crossed::Settled);
}

#[test]
fn a_damaged_book_is_put_aside_and_nothing_is_written_before_a_new_yes() {
    let lab = from_1_61();
    cut(&lab, Cut::Links);
    lab.damages_the_book();
    let damaged = std::fs::read(lab.ledger_at()).unwrap();
    lab.types("Codex rules.", "Other rules.");
    let was = lab.theirs();

    lab.gives_up();

    assert_eq!(lab.is_told(Crossed::Anew), Some("agentsStoppedAnew"));
    for _ in 0..2 {
        assert_eq!(lab.goes(), Crossed::Anew);
        assert_eq!(lab.is_told(Crossed::Anew), None, "only once");
        lab.old_round();
        lab.mirrors();
    }
    assert!(lab.theirs() == was);
    let aside = lab.ledger_at().with_extension("kept-unread");
    assert_eq!(std::fs::read(aside).unwrap(), damaged);

    lab.says_yes();
    assert_eq!(lab.goes(), Crossed::Settled, "it was answered");
    let told = lab.mirrors();
    assert!(
        lab.theirs() == was,
        "one that differs is never written over"
    );
    let act = |name: &str| {
        let at = as_led(&lab.home.join(name));
        let its = |one: &&Stood| agents::same_file(&as_led(&one.at), &at);
        told.stood.iter().find(its).unwrap().act
    };
    assert_eq!(act(CODEX), Act::Wait(Why::Stranger));

    lab.types("Tests first.", "Tests last.");
    lab.mirrors();
    assert_eq!(lab.says(CLAUDE).unwrap(), "# Claude\nTests last.\n");
    assert_eq!(lab.says(CODEX).unwrap(), "Codex rules.\n");
}

#[test]
fn a_book_damaged_after_it_went_over_asks_again_as_well() {
    let lab = from_1_61();
    lab.goes();
    lab.mirrors();
    lab.damages_the_book();
    lab.types("Codex rules.", "Other rules.");
    let was = lab.theirs();

    lab.gives_up();
    lab.mirrors();
    assert!(lab.theirs() == was);
    lab.says_yes();
    lab.mirrors();
    assert!(lab.theirs() == was);
}

#[test]
fn a_good_book_put_back_before_the_new_yes_goes_over_again() {
    for over in [false, true] {
        let lab = from_1_61();
        match over {
            true => drop((lab.goes(), lab.mirrors())),
            false => cut(&lab, Cut::Links),
        }
        let good = lab.damages_the_book();
        lab.gives_up();
        std::fs::write(lab.ledger_at(), good).unwrap();

        assert_eq!(lab.goes(), Crossed::Settled, "{over}");
        assert!(lab.over());
        lab.types("Tests first.", "Tests last.");
        lab.mirrors();
        assert_eq!(
            lab.says(CLAUDE).unwrap(),
            "# Claude\nTests last.\n",
            "{over}"
        );
        assert_eq!(lab.is_told(lab.goes()), None);
    }
}

#[test]
fn one_of_1_0_or_that_may_not_write_leaves_a_damaged_book_where_it_is() {
    let official = "reviewed-to-change-tisty";
    for record in [
        agents_of("1.0.0", official, ALL),
        agents_of("1.1.0", official, &["docs.read"]),
    ] {
        let lab = from_1_61();
        *lab.record.borrow_mut() = Some(record);
        put(&lab.ledger_at(), "{");
        let was = lab.files();
        for _ in 0..=TRIES {
            assert_eq!(lab.goes(), Crossed::Settled);
        }
        assert!(lab.files() == was);
    }
}

fn without(lacks: &str) -> Installed {
    let less: Vec<_> = (ALL.iter().copied()).filter(|one| *one != lacks).collect();
    agents_of("1.1.0", "reviewed-to-change-tisty", &less)
}

fn stops_codex(lab: &Lab) -> Result<(), String> {
    let told = turned(
        &held(&lab.session),
        &lab.homes,
        &machine(),
        Some("codex"),
        false,
    );
    told.map(drop).map_err(|why| why.code.to_string())
}

fn codex_is_paused(lab: &Lab) -> bool {
    let main = tisty_core::api::syncing::mirror::named(&whose(), "codex-main");
    lab.book().paused(&main, "any", "codex")
}

#[test]
fn an_assistant_turned_off_with_the_book_damaged_stays_off_for_the_mirrors() {
    if !plugins_run_here() {
        return;
    }
    for lacks in [None, Some("mirror.out"), Some("mirror.obeyed")] {
        let lab = from_1_61();
        lab.goes();
        lab.mirrors();
        let good = lab.damages_the_book();
        let damaged = std::fs::read(lab.ledger_at()).unwrap();
        if let Some(lacks) = lacks {
            lab.has(without(lacks));
        }

        stops_codex(&lab).unwrap();

        assert_eq!(std::fs::read(lab.ledger_at()).unwrap(), damaged);
        assert!(codex_is_paused(&lab));
        lab.types("Codex rules.", "Other rules.");
        lab.old_round();
        lab.mirrors();
        assert_eq!(lab.says(CODEX).unwrap(), "Codex rules.\n");

        // With the old book back, and its yes, that assistant alone stays as it was.
        lab.has(next());
        std::fs::write(lab.ledger_at(), good).unwrap();
        lab.types("Tests first.", "Tests last.");
        lab.goes();
        lab.mirrors();
        assert_eq!(lab.says(CLAUDE).unwrap(), "# Claude\nTests last.\n");
        assert_eq!(lab.says(CODEX).unwrap(), "Codex rules.\n");
    }
}

#[test]
fn turning_off_says_it_failed_when_the_mirrors_cannot_be_told_either() {
    if !plugins_run_here() {
        return;
    }
    let lab = from_1_61();
    lab.goes();
    lab.damages_the_book();
    let damaged = std::fs::read(lab.ledger_at()).unwrap();
    let book = lab.paths().mirrors().join("book.json");
    assert!(book.is_file());
    std::fs::write(&book, "{").unwrap();

    assert_eq!(stops_codex(&lab), Err("unreadable".to_owned()));
    assert_eq!(std::fs::read(lab.ledger_at()).unwrap(), damaged);
}

#[test]
fn nothing_that_is_marked_or_answered_takes_the_place_of_a_damaged_book() {
    if !plugins_run_here() {
        return;
    }
    let lab = from_1_61();
    lab.damages_the_book();
    lab.has(without("mirror.out"));
    let damaged = std::fs::read(lab.ledger_at()).unwrap();
    let all: Vec<_> = {
        let session = held(&lab.session);
        let docs = session.state.docs.values();
        docs.map(|one| one.file.clone()).collect()
    };
    for file in all {
        waits_marked(&held(&lab.session), &machine(), &file);
    }
    for sync in [None, Some(false)] {
        let session = held(&lab.session);
        let told = consented_here(&session, &lab.homes, &machine(), sync);
        assert_eq!(told.err().unwrap().code, "agentsBookDamaged", "{sync:?}");
    }
    assert_eq!(std::fs::read(lab.ledger_at()).unwrap(), damaged);
}

#[test]
fn for_one_of_1_0_a_damaged_book_is_begun_again_as_it_always_was() {
    let lab = from_1_61();
    lab.damages_the_book();
    lab.has(agents_of("1.0.0", "reviewed-to-change-tisty", ALL));

    stops_codex(&lab).unwrap();

    assert!(!lab.ledger().syncs("codex"));
    assert!(!codex_is_paused(&lab));
}

#[test]
fn only_looks_that_found_it_damaged_count_towards_putting_it_aside() {
    let lab = from_1_61();
    lab.has(next());
    let good = std::fs::read(lab.ledger_at()).unwrap();
    let away = |lab: &Lab| {
        std::fs::remove_file(lab.ledger_at()).unwrap();
        std::fs::create_dir(lab.ledger_at()).unwrap();
    };
    away(&lab);
    for _ in 0..TRIES {
        assert_ne!(lab.goes(), Crossed::Anew);
    }
    std::fs::remove_dir(lab.ledger_at()).unwrap();
    std::fs::write(lab.ledger_at(), &good[..good.len() / 2]).unwrap();
    for _ in 1..TRIES {
        assert_ne!(lab.goes(), Crossed::Anew);
        assert!(lab.ledger_at().is_file());
    }
    assert_eq!(lab.goes(), Crossed::Anew);
}

#[test]
fn a_folder_kept_by_another_plugin_does_not_let_the_old_round_write_for_one_denied() {
    if !plugins_run_here() {
        return;
    }
    let lab = from_1_61();
    lab.has(without("mirror.out"));
    lab.keeps_the_folder("board");
    assert_eq!(lab.unwritten().as_deref(), Some("agentsDenied"));
    let was = lab.theirs();
    lab.types("Tests first.", "Tests last.");
    lab.old_round();
    assert!(lab.theirs() == was);

    lab.has(agents_of("1.0.0", "reviewed-to-change-tisty", ALL));
    assert_eq!(lab.unwritten(), None, "one of 1.0 writes as it did");
    lab.old_round();
    assert_eq!(lab.says(CLAUDE).unwrap(), "# Claude\nTests last.\n");
}
