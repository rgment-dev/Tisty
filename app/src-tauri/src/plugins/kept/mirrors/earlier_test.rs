use std::cell::RefCell;

use tisty_core::api::programs::scripts::{Manner, Wanted};
use tisty_core::api::syncing::agents::{Event, Tools};
use tisty_core::api::syncing::mirror::{Given, Shell, signed};

use super::*;
use crate::answers::hooks_original::tests::{Set, registered, set};
use crate::wiring::user_hooks::with;

const NAME: &str = "guard.sh";
const THEIRS: &str = "bash ~/.claude/hooks/guard.sh";

thread_local! {
    static HOME: RefCell<Option<Place>> = const { RefCell::new(None) };
}

/// A hook approved and registered as in 1.61, beside one of the person.
struct Old {
    set: Set,
    before: HooksBefore,
}

impl Old {
    fn new() -> Self {
        let mut set = set();
        registered(&mut set);
        let session = &set.room.session;
        let places = BTreeMap::from([("home".to_owned(), None)]);
        let earlier = HooksBefore::of(&session.paths, &session.state, places.clone());
        assert!(format!("{earlier:?}").contains(NAME));
        HOME.set(Some(set.place.clone()));
        let yes = crate::answers::agents_ledger::open(&session.paths, &agents_sync::here())
            .hook_yes(&set.file)
            .unwrap()
            .clone();
        let before = HooksBefore {
            scripts: session.paths.plugins(),
            places,
            approved: vec![Approved {
                distro: None,
                yes,
                doc: Some(doc_of(&set)),
            }],
            unsure: BTreeSet::new(),
            home: |_| HOME.with_borrow(Clone::clone),
        };
        Self { set, before }
    }

    fn script(&self, name: &str, of: DocId) {
        self.script_of(name, Some(Thing::Doc(of)));
    }

    fn script_of(&self, name: &str, of: Option<Thing>) {
        let wanted = Wanted {
            owner: OWNER.to_owned(),
            name: name.to_owned(),
            script: "exit 0\n".to_owned(),
            place: None,
            distro: None,
            seconds: 30,
            manner: Manner {
                of,
                ..Manner::default()
            },
        };
        scripts::approve(&self.before.scripts, &wanted, jiff::Timestamp::now()).unwrap();
    }

    fn says(&self) -> String {
        std::fs::read_to_string(&self.set.settings).unwrap()
    }

    fn goes(&self, script: &str, agent: &str, text: &str) -> Result<Option<String>, Why> {
        self.goes_from(&from(), &self.set.settings, (script, agent), text)
    }

    fn goes_from(
        &self,
        from: &str,
        at: &Path,
        (script, agent): (&str, &str),
        text: &str,
    ) -> Result<Option<String>, Why> {
        let one = Called {
            instead: "{run}".to_owned(),
            script: script.to_owned(),
            line: Some(agent.to_owned()),
            windows: Shell::default(),
            gives: None,
            within: false,
        };
        self.before
            .without(from, at, text, &[(one, Given::Text(String::new()))])
    }
}

fn doc_of(set: &Set) -> DocId {
    let mut all = set.room.session.state.docs.iter();
    *all.find(|(_, doc)| doc.file == set.file).unwrap().0
}

fn from() -> String {
    signed("agents/claude-hook", "home")
}

fn yes_of(agent: &str) -> HookYes {
    HookYes {
        print: String::new(),
        name: NAME.to_owned(),
        script: String::new(),
        event: Event::BeforeTool.word().to_owned(),
        tools: Tools::Shell.word().to_owned(),
        timeout: 20,
        agents: vec![agent.to_owned()],
    }
}

fn line(kind: hooks::Kind, place: &Place, yes: &HookYes) -> String {
    let (hook, _) = running(Some(yes), None).unwrap();
    with(kind, "", place, &hook).unwrap()
}

#[test]
fn its_line_goes_and_what_the_person_had_stays() {
    let old = Old::new();
    old.script(NAME, doc_of(&old.set));
    let was = old.says();
    assert!(was.contains("run-hook") && was.contains(THEIRS));
    let now = old.goes(NAME, "claude-code", &was).unwrap().unwrap();
    assert!(!now.contains("run-hook") && now.contains(THEIRS));
    assert_eq!(old.goes(NAME, "claude-code", &now), Ok(None));
}

#[test]
fn a_script_of_the_same_document_takes_it_by_another_name_and_one_of_another_never_does() {
    let old = Old::new();
    let was = old.says();
    old.script("named-anew.sh", doc_of(&old.set));
    let now = old.goes("named-anew.sh", "claude-code", &was).unwrap();
    assert!(now.is_some_and(|now| !now.contains("run-hook")));
    for name in [NAME, "other.sh"] {
        old.script(name, DocId::generate());
        assert_eq!(old.goes(name, "claude-code", &was), Ok(None), "{name}");
    }
}

#[test]
fn only_for_that_assistant_in_its_own_file_and_for_agents() {
    let old = Old::new();
    old.script(NAME, doc_of(&old.set));
    let was = old.says();
    let goes = |from: &str, at: &Path| old.goes_from(from, at, (NAME, "claude-code"), &was);
    assert_eq!(old.goes(NAME, "codex", &was), Ok(None));
    assert_eq!(
        goes(&from(), &old.set.place.home.join("a/settings.json")),
        Ok(None)
    );
    for from in [
        signed("another.one/claude-hook", "home"),
        signed("agents/claude-hook", "elsewhere"),
    ] {
        assert_eq!(goes(&from, &old.set.settings), Ok(None), "{from}");
    }
}

#[test]
fn one_the_person_changed_turned_off_or_that_is_nowhere_to_be_found_stays_and_the_piece_waits() {
    let old = Old::new();
    old.script(NAME, doc_of(&old.set));
    let was = old.says();
    let piped = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"x; tisty run-hook --name guard.sh --agent claude-code | tee log"}]}]}}"#;
    assert_eq!(old.goes(NAME, "claude-code", piped), Err(Why::Repeated));
    HOME.set(None);
    assert_eq!(old.goes(NAME, "claude-code", &was), Err(Why::Repeated));
    HOME.set(Some(old.set.place.clone()));
    assert_eq!(old.goes(NAME, "claude-code", "{ \"run-hook\": "), Ok(None));
}

#[test]
fn one_turned_off_by_hand_is_never_turned_on_by_a_piece() {
    let mut old = Old::new();
    old.script(NAME, doc_of(&old.set));
    old.before.approved[0].yes = yes_of("antigravity");
    let place = old.set.place.clone();
    let text = line(hooks::Kind::Antigravity, &place, &yes_of("antigravity"));
    let at = place.home.join(".gemini/config/hooks.json");
    let goes = |text: &str| old.goes_from(&from(), &at, (NAME, "antigravity"), text);
    assert!(goes(&text).unwrap().is_some());
    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    doc["tisty-guard.sh"]["enabled"] = false.into();
    assert_eq!(goes(&doc.to_string()), Err(Why::Repeated));
}

#[test]
fn inside_a_linux_the_script_says_which_one_it_is_of() {
    let mut old = Old::new();
    let name = "wsl.ubuntu.guard.sh";
    old.script(name, doc_of(&old.set));
    let linux = Some("Ubuntu".to_owned());
    let was = old.says();
    assert!(old.goes(name, "claude-code", &was).unwrap().is_some());
    old.before.places.insert("home".to_owned(), linux.clone());
    old.before.approved[0].distro = Some("Debian".to_owned());
    let now = old.goes(name, "claude-code", &was).unwrap();
    assert!(now.is_some(), "no book of that one tells of it");
    old.before.approved[0].distro = linux;
    assert!(old.goes(name, "claude-code", &was).unwrap().is_some());
    assert_eq!(
        old.goes("wsl.debian.guard.sh", "claude-code", &was),
        Ok(None)
    );
}

#[test]
fn what_the_person_made_of_it_stays_and_where_tisty_was_then_does_not_matter() {
    let mut old = Old::new();
    old.script(NAME, doc_of(&old.set));
    for (agent, kind, at) in [
        ("claude-code", hooks::Kind::Claude, ".claude/settings.json"),
        ("cursor", hooks::Kind::Cursor, ".cursor/hooks.json"),
        ("copilot", hooks::Kind::Copilot, ".copilot/hooks/tisty.json"),
        (
            "antigravity",
            hooks::Kind::Antigravity,
            ".gemini/config/hooks.json",
        ),
    ] {
        old.before.approved[0].yes = yes_of(agent);
        let here = old.set.place.clone();
        let at = here.home.join(at);
        let goes = |text: &str| old.goes_from(&from(), &at, (NAME, agent), text);
        let moved = Place {
            command: "/elsewhere/tisty".to_owned(),
            ..here.clone()
        };
        assert!(goes(&line(kind, &moved, &yes_of(agent))).unwrap().is_some());
        for made in [
            HookYes {
                timeout: 90,
                ..yes_of(agent)
            },
            HookYes {
                tools: Tools::Any.word().to_owned(),
                ..yes_of(agent)
            },
            HookYes {
                event: Event::AfterTool.word().to_owned(),
                ..yes_of(agent)
            },
        ] {
            let text = line(kind, &here, &made);
            assert_eq!(goes(&text), Err(Why::Repeated), "{agent} {made:?}");
        }
    }
}

#[test]
fn while_nobody_can_tell_what_was_approved_the_piece_waits() {
    let mut old = Old::new();
    old.script(NAME, doc_of(&old.set));
    let was = old.says();
    let (paths, state) = (&old.set.room.session.paths, &old.set.room.session.state);
    let places = BTreeMap::from([("home".to_owned(), None)]);
    let book = tisty_core::api::syncing::agents::folder(paths.data()).join("ledger.json");
    std::fs::write(&book, "{ half").unwrap();
    let EarlierHere(Some(read)) = HooksBefore::of(paths, state, places) else {
        panic!("nobody knows of the old ones");
    };
    let line = Called {
        instead: "{run}".to_owned(),
        script: NAME.to_owned(),
        line: Some("claude-code".to_owned()),
        windows: Shell::default(),
        gives: None,
        within: false,
    };
    let at = &old.set.settings;
    let goes = |text: &str| {
        read.without(
            &from(),
            at,
            text,
            &[(line.clone(), Given::Text(String::new()))],
        )
    };
    assert_eq!(goes(&was), Err(Why::Unread));
    assert_eq!(goes("{}"), Ok(None));
    old.script_of("unclear.sh", None);
    old.before.approved[0].yes.name = "unclear.sh".to_owned();
    let unclear = was.replace(NAME, "unclear.sh");
    assert_eq!(
        old.goes("unclear.sh", "claude-code", &unclear),
        Err(Why::Repeated)
    );
}
