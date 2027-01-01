use serde_json::json;
use tisty_core::api::syncing::mirror::Grant;
use tisty_plugin::placed::Placed;

use super::*;
use crate::plugins::asking::placed::testing::*;
use crate::plugins::kept::placed::carried::used_here;
use crate::plugins::kept::placed::standing::{Linux, same};
use crate::plugins::kept::placed::{MIRRORS, lasting, taken_away};

const ALL: &[&str] = &[
    "mirror.in",
    "mirror.out",
    "mirror.obeyed",
    "mirror.runnable",
    "platform.wsl",
];
const DISTRO: &str = "{0a1b-2c}";

struct Before {
    lab: Lab,
    data: tempfile::TempDir,
    private: tempfile::TempDir,
    machine: String,
    record: Installed,
}

fn agents(granted: &[&str]) -> Installed {
    let mut record = serde_json::to_value(holding(granted)).unwrap();
    record["id"] = json!("agents");
    record["provenance"] = json!("reviewed-to-change-tisty");
    Installed::read(record.to_string().as_bytes()).unwrap()
}

impl Before {
    fn new() -> Self {
        let mut lab = Lab::new();
        let registered = |name: &str, id: &str| Registered {
            name: name.to_owned(),
            uid: 1000,
            id: id.to_owned(),
        };
        lab.distros = vec![
            (registered("Ubuntu", DISTRO), true),
            (registered("Debian", "{0d}"), false),
        ];
        Self {
            lab,
            data: tempfile::tempdir().unwrap(),
            private: tempfile::tempdir().unwrap(),
            machine: tisty_core::machine::here().unwrap(),
            record: agents(ALL),
        }
    }

    fn at(&self, file: &str) -> PathBuf {
        let at = self.lab.home.path();
        file.split('/').fold(at.to_owned(), |at, one| at.join(one))
    }

    fn wrote(&self, ledger: &mut Ledger, files: &[&str]) {
        for file in files {
            let at = self.at(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(&at, "Be brief.").unwrap();
            ledger.applied_to(&at, ["a-document.md".to_owned()]);
        }
        ledger.keep(self.data.path()).unwrap();
    }

    fn ledger(&self) -> Ledger {
        let mut ledger = Ledger::open(self.data.path(), &self.machine);
        ledger.consent(true);
        ledger
    }

    fn inside(&self, id: &str) -> Ledger {
        let mut ledger = Ledger::of_distro(self.data.path(), &self.machine, id).unwrap();
        ledger.consent(true);
        ledger
    }

    fn keep_on(&self, here: &Here<'_>) -> Vec<String> {
        let mirrors = self.private.path().join(MIRRORS);
        let books = Books {
            data: self.data.path(),
            mirrors: &mirrors,
            machine: &self.machine,
        };
        let used = worked(here, &self.record, books).unwrap();
        let mut kept = used_here(here, &self.record, (self.private.path(), CALLED), &used).unwrap();
        kept.sort();
        kept
    }

    fn keep(&self) -> Vec<String> {
        self.lab.here(|here| self.keep_on(here))
    }

    fn place(&self, id: &str) -> Placed {
        let all = lasting(self.private.path(), &self.record.id).unwrap();
        all.get(id).unwrap().clone()
    }
}

#[test]
fn each_folder_of_before_becomes_its_place() {
    let before = Before::new();
    let mut ledger = before.ledger();
    ledger.let_read("kiro", true);
    let files = [
        ".claude/CLAUDE.md",
        ".claude/projects/one/memory/it.md",
        ".codex/rules/tisty.rules",
        ".gemini/config/rules/tone.md",
        ".kiro/skills/review/SKILL.md",
    ];
    before.wrote(&mut ledger, &files);
    std::fs::create_dir_all(before.at(".cursor")).unwrap();
    assert_eq!(
        before.keep(),
        ["antigravity", "claude", "codex", "kiro"],
        "none for a folder with nothing written, nor for the one around another"
    );
    let claude = before.place("claude");
    assert!(same(&claude.at, &before.at(".claude")));
    let common = [PlaceUse::Out, PlaceUse::In, PlaceUse::Obeyed];
    assert_eq!(claude.uses, common);
    let runs = [common.as_slice(), &[PlaceUse::Runnable]].concat();
    assert_eq!(before.place("codex").uses, runs);

    assert!(before.keep().is_empty(), "twice adds nothing");
    assert_eq!(before.place("claude"), claude);
}

#[test]
fn a_folder_its_program_was_told_of_by_a_variable_becomes_its_place() {
    let before = Before::new();
    before.wrote(&mut before.ledger(), &["moved/CLAUDE.md"]);
    std::fs::create_dir_all(before.at(".claude")).unwrap();
    let led = |to: &'static str| {
        let env = |name: &str| (name == "CLAUDE_CONFIG_DIR").then(|| before.at(to));
        let linux = Linux {
            registered: &Vec::new,
            running: &Vec::new,
            inside: &|_| None,
        };
        let home = before.lab.home.path().to_owned();
        before.keep_on(&Here::with(home, &env, &|_| false, linux))
    };
    assert!(before.keep().is_empty(), "the usual one was never written");
    assert!(led(".claude").is_empty());
    assert_eq!(led("moved"), ["claude"]);
    assert!(same(&before.place("claude").at, &before.at("moved")));
}

#[test]
fn a_link_to_the_real_folder_becomes_the_place_it_leads_to() {
    let before = Before::new();
    let real = before.lab.folder("dotfiles");
    if !crate::making_links::link(&real, &before.at(".claude")) {
        return;
    }
    before.wrote(&mut before.ledger(), &[".claude/CLAUDE.md"]);
    assert_eq!(before.keep(), ["claude"]);
    let claude = before.place("claude");
    assert!(same(&claude.at, &before.at(".claude")));
    assert!(same(&claude.real, &real.canonicalize().unwrap()));
}

#[test]
fn a_distribution_that_runs_has_its_own_and_a_stopped_one_waits() {
    let mut before = Before::new();
    before.wrote(
        &mut before.inside(DISTRO),
        &["wsl/Ubuntu/.claude/CLAUDE.md"],
    );
    before.wrote(
        &mut before.inside("{0d}"),
        &["wsl/Debian/.claude/CLAUDE.md"],
    );
    // Only Windows has them, whatever a plugin holds.
    if !holds(&before.record, WSL) {
        assert!(before.keep().is_empty());
        return;
    }
    assert_eq!(before.keep(), ["claude@Ubuntu"]);
    let place = before.place("claude@Ubuntu");
    assert_eq!(place.uses, [PlaceUse::Out, PlaceUse::Obeyed]);
    assert_eq!(place.distro.unwrap().id, DISTRO);

    let mut debian = before.inside("{0d}");
    before.lab.distros[1].1 = true;
    debian.turn("claude", false);
    debian.keep(before.data.path()).unwrap();
    assert!(before.keep().is_empty(), "turned off inside it");
    debian.turn("claude", true);
    debian.keep(before.data.path()).unwrap();
    assert_eq!(before.keep(), ["claude@Debian"]);
    taken_away(before.private.path(), "agents", "claude@Ubuntu").unwrap();
    assert!(before.keep().is_empty(), "the person took it away");

    // Removed and back, what the person lets out again says nothing of a distribution.
    super::super::forget(before.private.path(), "agents").unwrap();
    grants(&before, "claude");
    assert!(before.keep().is_empty());

    let fresh = Before {
        record: agents(&ALL[..4]),
        private: tempfile::tempdir().unwrap(),
        ..before
    };
    assert!(fresh.keep().is_empty());
}

#[test]
fn a_folder_with_no_yes_or_whose_yes_was_taken_back_gets_no_place() {
    let before = Before::new();
    let mut ledger = before.ledger();
    ledger.let_read("kiro", false);
    let skills = [".kiro/skills/review/SKILL.md", ".cline/skills/a/SKILL.md"];
    before.wrote(&mut ledger, &skills);
    let own = before.at(".agents/skills/tisty-task/SKILL.md");
    std::fs::create_dir_all(own.parent().unwrap()).unwrap();
    std::fs::write(&own, "Theirs.").unwrap();
    ledger.applied_to(&own, [format!("{}tisty-task", agents::BUILTIN)]);
    ledger.keep(before.data.path()).unwrap();
    assert!(before.keep().is_empty());

    before.wrote(&mut ledger, &[".claude/CLAUDE.md", ".codex/AGENTS.md"]);
    ledger.consent(false);
    ledger.keep(before.data.path()).unwrap();
    assert!(before.keep().is_empty());

    ledger.consent(true);
    ledger.keep(before.data.path()).unwrap();
    assert_eq!(before.keep(), ["claude", "codex"]);
    taken_away(before.private.path(), "agents", "claude").unwrap();
    assert!(before.keep().is_empty());
    super::super::forget(before.private.path(), "agents").unwrap();
    assert!(before.keep().is_empty());
}

#[test]
fn a_yes_that_counts_in_the_new_book_is_not_one_taken_back() {
    let before = Before::new();
    before.wrote(&mut before.ledger(), &[".claude/CLAUDE.md"]);
    grants(&before, "claude");
    assert_eq!(before.keep(), ["claude"]);
}

fn grants(before: &Before, place: &str) {
    let mirrors = before.private.path().join(MIRRORS);
    let names = mirrors_to(&agents::links(), &whose(&before.record), place);
    assert!(!names.is_empty());
    Book::change(&mirrors, &before.machine, |book| {
        for name in &names {
            book.never_began(name, None);
            book.grant(name, Some(Grant::default()));
        }
    })
    .unwrap();
}

#[test]
fn a_folder_the_person_left_out_or_with_nothing_of_agents_left_gets_no_place() {
    let before = Before::new();
    let mut ledger = before.ledger();
    let files = [".claude/CLAUDE.md", ".codex/AGENTS.md", ".gemini/GEMINI.md"];
    before.wrote(&mut ledger, &files);
    ledger.stay(&before.at(files[0]));
    ledger.keep(before.data.path()).unwrap();
    std::fs::remove_file(before.at(files[1])).unwrap();
    let mirrors = before.private.path().join(MIRRORS);
    let names = mirrors_to(&agents::links(), &whose(&before.record), "gemini");
    Book::change(&mirrors, &before.machine, |book| {
        book.leave_out(&names[0], "gemini");
    })
    .unwrap();
    assert!(before.keep().is_empty());
}

#[test]
fn the_book_of_another_computer_says_nothing_here() {
    let before = Before::new();
    let mut other = Ledger::open(before.data.path(), "another-computer");
    other.consent(true);
    before.wrote(&mut other, &[".claude/CLAUDE.md"]);
    let mut inside = Ledger::of_distro(before.data.path(), "another-computer", DISTRO).unwrap();
    inside.consent(true);
    before.wrote(&mut inside, &["wsl/Ubuntu/.claude/CLAUDE.md"]);
    assert!(before.keep().is_empty());
}
