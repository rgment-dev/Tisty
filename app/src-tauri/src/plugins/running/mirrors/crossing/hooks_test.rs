use tisty_core::Op;
use tisty_core::api::programs::scripts::{self, Kept};
use tisty_plugin::record::{Installed, RECORDS};

use super::super::Crossed;
use super::super::tests::{ALL, Lab, agents_of, machine};
use super::*;
use crate::answers::hooks_foreseen::{register, registering};
use crate::answers::hooks_original::tests::{Set, registered, set, take};
use crate::answers::user_hooks::{looked_at, none_retired, retired_at};

const NAME: &str = "guard.sh";
const OFFICIAL: &str = "reviewed-to-change-tisty";

struct Hooked {
    lab: Lab,
    place: Place,
    file: String,
}

impl Hooked {
    /// Approved in 1.61 in place of one the person had.
    fn new() -> Self {
        let mut set = set();
        registered(&mut set);
        take(&set);
        let Set {
            room, place, file, ..
        } = set;
        let lab = Lab::of(room);
        assert_eq!(lab.goes(), Crossed::Settled);
        Self { lab, place, file }
    }

    fn has(&self, record: Installed) {
        let folder = self.lab.paths().plugins().join(RECORDS);
        std::fs::create_dir_all(&folder).unwrap();
        let said = serde_json::to_vec(&record).unwrap();
        std::fs::write(folder.join("agents.json"), said).unwrap();
        *self.lab.record.borrow_mut() = Some(record);
    }

    fn keeps(&self) {
        let all: Vec<&str> = ALL.iter().copied().chain([KEEP]).collect();
        self.has(agents_of("1.1.0", OFFICIAL, &all));
    }

    fn hooks(&self) -> bool {
        let place = || Some(self.place.clone());
        self.lab.with(|one| one.hooks(&place))
    }

    fn registers(&self, print: &str) {
        let session = held(&self.lab.session);
        register(&session, &self.file, print, None, Some(&self.place)).unwrap();
    }

    fn archives(&self) {
        let mut session = held(&self.lab.session);
        let mut all = session.state.docs.iter();
        let id = *all.find(|(_, doc)| doc.file == self.file).unwrap().0;
        session.commit(Op::DocArchive { id }).unwrap();
    }

    /// What the old round does with the hooks whose document is gone.
    fn old_round(&self) {
        let mut ledger = self.lab.ledger();
        let session = held(&self.lab.session);
        let by = (session.state(), session.paths(), session.device());
        let gate = gated_on(by, &ledger);
        assert!(none_retired(&*session, &gate, &ledger));
        assert!(!retired_at(
            &session,
            &gate,
            &mut ledger,
            Some(self.place.clone())
        ));
    }

    fn told_in_the_old_book(&self) -> bool {
        self.lab.ledger().hook_yes(&self.file).is_some()
    }

    fn as_a_script(&self) -> bool {
        let home = self.lab.paths().plugins();
        matches!(scripts::kept(&home, "agents", NAME), Kept::Here(_))
    }

    fn twice(&self) -> Vec<String> {
        let paths = self.lab.paths();
        HooksWent::told_twice(paths.data(), &machine(), &paths.plugins())
    }

    /// A mirror's piece in the place of the line Tisty had there.
    fn mirrored(&self, script: &str) {
        let was = self.settings();
        let now = was
            .replace("\"run-hook\"", "\"run-script\"")
            .replace(&format!("\"{NAME}\""), &format!("\"agents:{script}\""));
        assert_ne!(now, was, "{was}");
        self.types_settings(&now);
    }

    fn types_settings(&self, said: &str) {
        let at = self.place.home.join(".claude/settings.json");
        std::fs::write(at, said).unwrap();
    }

    fn settings(&self) -> String {
        self.lab.says(".claude/settings.json").unwrap()
    }
}

#[test]
fn one_approved_before_goes_over_once_and_no_file_of_an_assistant_changes() {
    let one = Hooked::new();
    let theirs = one.lab.theirs();
    one.keeps();
    assert!(one.hooks());
    assert!(one.as_a_script() && one.told_in_the_old_book());
    assert_eq!(one.twice(), [NAME]);
    assert!(!one.hooks());
    assert_eq!(one.lab.theirs(), theirs);
}

#[test]
fn off_still_1_0_or_without_the_permission_nothing_moves_and_no_byte_changes() {
    let one = Hooked::new();
    let all: Vec<&str> = ALL.iter().copied().chain([KEEP]).collect();
    for record in [
        agents_of("1.0.0", OFFICIAL, &all),
        agents_of("1.1.0", OFFICIAL, ALL),
        agents_of("1.1.0", "loose", &all),
    ] {
        one.has(record);
        let was = one.lab.files();
        assert!(!one.hooks());
        assert_eq!(one.lab.files(), was);
    }
    *one.lab.record.borrow_mut() = None;
    let was = one.lab.files();
    assert!(!one.hooks());
    assert_eq!(one.lab.files(), was);
}

#[test]
fn one_whose_document_says_another_script_now_stays_to_be_asked() {
    let one = Hooked::new();
    one.lab.types("exit 0", "exit 2");
    one.keeps();
    assert!(!one.hooks());
    assert!(!one.as_a_script() && one.told_in_the_old_book());
}

#[test]
fn one_the_person_takes_back_leaves_its_assistant_and_what_they_had_returns() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    assert!(one.settings().contains("run-hook"));
    scripts::forget(&one.lab.paths().plugins(), "agents", NAME).unwrap();
    assert!(one.hooks());
    let now = one.settings();
    assert!(!now.contains("run-hook") && now.contains("bash ~/.claude/hooks/guard.sh"));
    assert!(!one.told_in_the_old_book() && one.twice().is_empty());
}

#[test]
fn while_its_plugin_may_not_have_scripts_an_earlier_tisty_would_not_run_it() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    one.has(agents_of("1.1.0", OFFICIAL, ALL));
    one.hooks();
    assert!(!one.told_in_the_old_book() && one.as_a_script());
    one.keeps();
    one.hooks();
    assert!(one.told_in_the_old_book() && one.as_a_script());
}

#[test]
fn back_with_an_agents_of_before_the_old_book_answers_again() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    one.has(agents_of("1.0.0", OFFICIAL, ALL));
    one.hooks();
    assert!(one.told_in_the_old_book() && !one.as_a_script());
    assert!(one.twice().is_empty());
}

#[test]
fn paused_and_its_document_gone_it_leaves_whole_and_what_they_had_comes_back_only_then() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    let home = one.lab.paths().plugins();
    scripts::pause(&home, "agents", NAME, true).unwrap();
    one.hooks();
    assert!(!one.told_in_the_old_book() && one.as_a_script());

    one.archives();
    one.old_round();
    let now = one.settings();
    assert!(now.contains("run-hook") && !now.contains("bash ~/.claude/hooks/guard.sh"));

    assert!(one.hooks());
    let now = one.settings();
    assert!(!now.contains("run-hook") && now.contains("bash ~/.claude/hooks/guard.sh"));
    assert!(!one.as_a_script() && !one.told_in_the_old_book());
    assert!(!one.hooks());
}

#[test]
fn registering_one_they_paused_says_that_it_resumes_and_their_yes_does_it() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    let home = one.lab.paths().plugins();
    let asked = || registering(&held(&one.lab.session), &one.file, None, Some(&one.place)).unwrap();
    assert!(!asked().paused, "it runs");

    scripts::pause(&home, "agents", NAME, true).unwrap();
    one.hooks();
    let coming = asked();
    assert!(coming.paused && !coming.settled);
    one.hooks();
    assert!(
        scripts::was_paused(&home, "agents", NAME),
        "asking lifts nothing"
    );

    one.registers(&coming.look.print);
    one.hooks();
    assert!(one.as_a_script() && one.told_in_the_old_book());
    assert!(!scripts::was_paused(&home, "agents", NAME));
    assert!(!asked().paused);
}

#[test]
fn a_pause_the_old_book_was_not_told_yet_ends_with_their_yes_too() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    let home = one.lab.paths().plugins();
    scripts::pause(&home, "agents", NAME, true).unwrap();
    assert!(one.told_in_the_old_book());
    let look = registering(&held(&one.lab.session), &one.file, None, Some(&one.place)).unwrap();
    one.registers(&look.look.print);
    one.hooks();
    assert!(one.as_a_script() && one.told_in_the_old_book());
    assert!(!scripts::was_paused(&home, "agents", NAME));
}

#[test]
fn one_they_paused_says_so_too_once_its_script_was_dropped_and_their_yes_ends_it() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    let home = one.lab.paths().plugins();
    scripts::pause(&home, "agents", NAME, true).unwrap();
    one.hooks();
    assert!(scripts::dropped(&home, "agents", NAME).unwrap());
    one.hooks();
    one.hooks();
    let asked = || registering(&held(&one.lab.session), &one.file, None, Some(&one.place)).unwrap();
    let coming = asked();
    assert!(coming.paused);

    one.registers(&coming.look.print);
    assert!(!scripts::was_paused(&home, "agents", NAME));
    one.hooks();
    assert!(one.as_a_script() && one.told_in_the_old_book());
}

fn replaced() -> Hooked {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    one.mirrored(NAME);
    assert!(one.hooks());
    assert!(!one.told_in_the_old_book() && one.as_a_script());
    assert!(!one.hooks());
    one
}

#[test]
fn back_with_an_agents_of_before_one_a_mirror_runs_is_asked_again_and_what_they_had_returns() {
    let one = replaced();
    one.has(agents_of("1.0.0", OFFICIAL, ALL));
    assert!(one.hooks());
    assert!(!one.told_in_the_old_book() && !one.as_a_script());
    let now = one.settings();
    assert!(!now.contains("run-hook") && now.contains("bash ~/.claude/hooks/guard.sh"));
    assert!(!one.hooks());
}

#[test]
fn back_with_an_agents_of_before_one_paused_stays_out_and_nothing_returns() {
    let one = replaced();
    scripts::pause(&one.lab.paths().plugins(), "agents", NAME, true).unwrap();
    one.has(agents_of("1.0.0", OFFICIAL, ALL));
    let was = one.settings();
    one.hooks();
    assert!(!one.told_in_the_old_book() && one.as_a_script());
    assert_eq!(one.settings(), was);
}

#[test]
fn with_a_file_that_does_not_read_the_old_book_goes_on_as_it_was() {
    let one = Hooked::new();
    one.keeps();
    one.hooks();
    one.mirrored(NAME);
    let said = one.settings();
    one.types_settings(&said[..said.len() / 2]);
    one.hooks();
    assert!(one.told_in_the_old_book() && one.as_a_script());
}

#[test]
fn nothing_is_registered_beside_the_entry_of_a_mirror_that_runs_it_already() {
    let one = replaced();
    let session = held(&one.lab.session);
    let there = Some(&one.place);
    let print = looked_at(&session, &one.file, there).unwrap().print;
    let was = one.lab.files();
    for why in [
        registering(&session, &one.file, None, there).err().unwrap(),
        register(&session, &one.file, &print, None, there)
            .err()
            .unwrap(),
    ] {
        let said = serde_json::to_value(&why).unwrap();
        assert_eq!(said["code"], "agentHookRunsAlready");
        assert!(
            said["name"].as_str().unwrap().ends_with("settings.json"),
            "{said}"
        );
    }
    assert_eq!(one.lab.files(), was);
}

#[test]
fn one_a_mirror_runs_and_they_paused_is_registered_again_only_where_nothing_else_resumes_it() {
    let one = replaced();
    let home = one.lab.paths().plugins();
    scripts::pause(&home, "agents", NAME, true).unwrap();
    let asked = || registering(&held(&one.lab.session), &one.file, None, Some(&one.place));
    assert!(asked().is_err());

    one.has(agents_of("1.0.0", OFFICIAL, ALL));
    one.hooks();
    one.registers(&asked().unwrap().look.print);
    one.hooks();
    assert!(one.told_in_the_old_book() && !one.as_a_script());
}

#[test]
fn the_book_of_a_linux_lets_go_of_what_a_mirror_runs_there_and_of_nothing_else() {
    const LINUX: &str = "00000000-1111-2222-3333-444444444444";
    let one = Hooked::new();
    let (paths, home) = (one.lab.paths(), one.lab.paths().plugins());
    let data = paths.data();
    let script = "wsl.ubuntu.guard.sh";
    let yes = one.lab.ledger().hook_yes(&one.file).cloned().unwrap();
    let book = || Ledger::of_distro(data, &machine(), LINUX).unwrap();
    let mut far = book();
    far.register_hook(&one.file, yes);
    far.keep(data).unwrap();
    let wanted = scripts::Wanted {
        owner: OWNER.to_owned(),
        name: script.to_owned(),
        script: "exit 0\n".to_owned(),
        place: None,
        distro: None,
        seconds: 30,
        manner: Default::default(),
    };
    scripts::approve(&home, &wanted, jiff::Timestamp::now()).unwrap();
    let lets_go = || {
        let session = held(&one.lab.session);
        let its = Its {
            home: &home,
            state: &session.state,
            distro: Some("Ubuntu"),
        };
        let mut far = book();
        let replaced = its.replaced(&one.place, &far);
        its.lets_go(data, replaced, &mut far)
    };
    assert!(!lets_go() && book().hook_yes(&one.file).is_some());

    one.mirrored(script);
    assert!(lets_go() && book().hook_yes(&one.file).is_none());
    assert!(matches!(scripts::kept(&home, OWNER, script), Kept::Absent));
    assert!(
        one.told_in_the_old_book(),
        "the one of this computer is its own"
    );
}
