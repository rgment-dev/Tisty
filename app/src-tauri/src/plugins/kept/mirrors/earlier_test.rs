use std::cell::RefCell;

use tisty_core::api::programs::scripts::{Manner, Wanted};
use tisty_core::api::syncing::agents::{Event, Tools};
use tisty_core::api::syncing::mirror::{Shell, signed};

use super::*;
use crate::answers::hooks_original::tests::{Set, registered, set};
use crate::wiring::user_hooks::{Hook, with};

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
        let earlier = HooksBefore::of(&session.paths, &session.state, places);
        assert!(format!("{earlier:?}").contains(NAME));
        HOME.set(Some(set.place.clone()));
        let before = HooksBefore {
            scripts: session.paths.plugins(),
            places: BTreeMap::from([("home".to_owned(), None)]),
            approved: vec![Approved {
                distro: None,
                name: NAME.to_owned(),
                agents: vec!["claude-code".to_owned()],
                doc: doc_of(&set),
            }],
            home: |_| HOME.with_borrow(Clone::clone),
        };
        Self { set, before }
    }

    fn script(&self, name: &str, of: DocId) {
        let wanted = Wanted {
            owner: OWNER.to_owned(),
            name: name.to_owned(),
            script: "exit 0\n".to_owned(),
            place: None,
            distro: None,
            seconds: 30,
            manner: Manner {
                of: Some(Thing::Doc(of)),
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
        };
        self.before.without(from, at, text, &[(one, String::new())])
    }
}

fn doc_of(set: &Set) -> DocId {
    let mut all = set.room.session.state.docs.iter();
    *all.find(|(_, doc)| doc.file == set.file).unwrap().0
}

fn from() -> String {
    signed("agents/claude-hook", "home")
}

fn line(kind: hooks::Kind, place: &Place, name: &str) -> String {
    let hook = Hook {
        name,
        event: Event::BeforeTool,
        tools: Tools::Any,
        timeout: 20,
        wsl: None,
    };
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
    old.before.approved[0].agents = vec!["antigravity".to_owned()];
    let place = old.set.place.clone();
    let text = line(hooks::Kind::Antigravity, &place, NAME);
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
