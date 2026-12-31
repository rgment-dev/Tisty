//! New files of a mirror that asks before each one, from what the plugin is told of them to the yes of the person.

use serde_json::Value;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorMay, MirrorState};

use super::*;
use crate::plugin_next::mirror::{clashes, list, yeses};

const EVERY: &[&str] = &["docs.read", "mirror.out", "mirror.in"];

impl Shore {
    /// On this very computer, as the window looks at it.
    fn asking(ways: Ways, at: &str) -> Self {
        let shore = Self(Housed::new(|within| {
            let mut room = Room::given_a_place(within, ways);
            room.machine = tisty_core::machine::here().unwrap();
            room
        }));
        let mut union = shore.union();
        union.to[0].at = at.into();
        union.comes = true;
        union.asks.back = true;
        if ways == IN_ALONE {
            union.of = Selection::default();
        }
        shore.sets(Some(union));
        shore.lands(Some(shore.folder));
        shore
    }

    fn cards(&self, permissions: &[&str]) -> Vec<MirrorCard> {
        list::all(&self.session, &holding("one.example", permissions)).unwrap()
    }

    fn review(&self) -> String {
        let [card] = &self.cards(EVERY)[..] else {
            panic!()
        };
        card.review.clone().unwrap()
    }

    fn shown(&self) -> Value {
        let wanted = |_: &list::Looked| vec![every_way(&whose())];
        json!(clashes::shown(&self.session, wanted, (&self.review(), false)).unwrap())
    }

    fn says_yes(&self, shown: &Value) -> Result<Option<String>, &'static str> {
        let said = |key: &str| shown[key].as_str().unwrap();
        let wanted = |_: &list::Looked| vec![every_way(&whose())];
        yeses::settled(&self.session, wanted, (said("review"), said("print")))
            .map_err(|refusal| refusal.code)
    }
}

fn lines(shown: &Value) -> String {
    let lines = shown["looked"]["lines"].as_array().unwrap().iter();
    let lines = lines.map(|one| format!("{}\n", one["text"].as_str().unwrap()));
    lines.collect()
}

#[test]
fn a_new_file_that_waits_is_shown_whole_and_a_yes_brings_those_very_words() {
    for (ways, at) in [(BOTH, WHERE), (IN_ALONE, "")] {
        let shore = Shore::asking(ways, at);
        let words = said("One");
        shore.leaves("ana/One.md", &words);
        assert_eq!(shore.acts(), [Act::Wait(Why::Asks)]);
        let [card] = &shore.cards(EVERY)[..] else {
            panic!()
        };
        assert_eq!((&card.of, card.state), (&None, MirrorState::Waiting));
        assert!(card.may.contains(&MirrorMay::Review));

        let shown = shore.shown();
        assert_eq!(
            (&shown["asks"], &shown["whys"]),
            (&json!("in"), &json!(["asks"]))
        );
        assert_eq!(shown["title"], "One");
        assert_eq!(shown["becomes"], json!({ "folder": "Notes" }));
        assert_eq!(shown["yes"]["may"], true);
        assert_eq!(lines(&shown), words);

        let before = shore.outside();
        assert_eq!(shore.says_yes(&shown), Ok(Some("one.example".into())));
        assert!(shore.docs().is_empty(), "saying it makes nothing");
        assert!(shore.round().born);
        assert_eq!(shore.bodies(), [words]);
        assert_eq!(shore.docs()[0].folder, Some(shore.folder));
        assert_eq!(shore.outside(), before);
        quiet(&shore);
    }
}

#[test]
fn a_yes_is_no_yes_to_a_new_file_that_changed_since() {
    let shore = Shore::asking(BOTH, WHERE);
    shore.leaves("ana/One.md", said("One"));
    let shown = shore.shown();
    shore.leaves("ana/One.md", said("One") + "More.\n");
    assert_eq!(shore.says_yes(&shown), Err("reviewChanged"));

    let shown = shore.shown();
    assert!(shore.says_yes(&shown).is_ok());
    shore.leaves("ana/One.md", said("One") + "Late.\n");
    assert_eq!(shore.acts(), [Act::Wait(Why::Asks)]);
    assert!(shore.docs().is_empty());
}

#[test]
fn a_new_file_that_could_be_no_document_takes_no_yes() {
    let shore = Shore::asking(BOTH, WHERE);
    shore.leaves(
        "ana/One.md",
        said("One").replace("where:", "diary: on\nwhere:"),
    );
    let shown = shore.shown();
    assert_eq!(shown["yes"]["may"], false);
    assert!(shown["yes"]["why"].is_string());
    assert_eq!(shore.says_yes(&shown), Err("clashNotThat"));

    let key = format!("{}token = ghp_{}\n", said("One"), "a1B2".repeat(9));
    shore.leaves("ana/One.md", key);
    let [card] = &shore.cards(EVERY)[..] else {
        panic!()
    };
    assert_eq!((card.state, &card.review), (MirrorState::Cannot, &None));
}

#[test]
fn who_may_not_read_documents_is_told_nothing_of_a_new_file() {
    for (ways, at) in [(BOTH, WHERE), (IN_ALONE, "")] {
        let shore = Shore::asking(ways, at);
        let blind = || json!(shore.cards(&["mirror.out", "mirror.in"]));
        shore.leaves("ana/One.md", said("One"));
        let told = blind();
        assert!(!told.to_string().contains("One"), "{told}");
        assert!(
            told.as_array()
                .unwrap()
                .iter()
                .all(|one| one["review"].is_null())
        );
    }
}
