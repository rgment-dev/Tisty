//! New files of a mirror that asks before each one, from what the plugin is told of them to the yes of the person.

use serde_json::Value;
use tisty_plugin::calls::mirror::{MirrorCard, MirrorMay, MirrorState};

use super::*;
use crate::plugins::kept::mirrors::list;
use crate::plugins::kept::mirrors::pausing::{self, Who};
use crate::plugins::running::mirrors::answering;
use crate::plugins::running::mirrors::in_settings;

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
        let (record, asked) = (holding("one.example", permissions), json!({}));
        let asked = serde_json::from_value(asked).unwrap();
        list::list(&self.session, &record, asked).unwrap().items
    }

    fn review(&self) -> String {
        let [card] = &self.cards(EVERY)[..] else {
            panic!()
        };
        card.review.clone().unwrap()
    }

    fn shown(&self) -> Value {
        let wanted = |_: &list::Looked| vec![every_way(&whose())];
        json!(answering::shown(&self.session, wanted, (&self.review(), false)).unwrap())
    }

    fn says_yes(&self, shown: &Value) -> Result<Option<String>, &'static str> {
        let said = |key: &str| shown[key].as_str().unwrap();
        let wanted = |_: &list::Looked| vec![every_way(&whose())];
        answering::let_go(&self.session, wanted, (said("review"), said("print")))
            .map_err(|refusal| refusal.code)
    }

    /// The person's word on what the window named: to leave it out, or to be asked again.
    fn leaves_out(&self, shown: &Value, paused: bool) -> Result<bool, &'static str> {
        let what = serde_json::from_value(shown["becomes"]["leaves"].clone()).unwrap();
        in_settings::says_so(&self.session, &every_way(&whose()), what, paused)
            .map_err(|refusal| refusal.code)
    }

    fn in_settings(&self) -> in_settings::KeptMirror {
        let record = every_way(&whose());
        let told = in_settings::told_of(&self.session, &record, |_| vec![record.clone()]);
        told.unwrap().remove(0)
    }

    /// What Settings says is paused apart: the name of each.
    fn left_out(&self) -> Vec<Option<String>> {
        let mirror = self.in_settings();
        let parts = mirror.parts.iter();
        parts
            .map(|one| one.doc.as_ref().unwrap().title.clone())
            .collect()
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

        let told = shore.in_settings();
        assert_eq!((told.reviews, told.decides), (vec![shore.review()], true));

        let shown = shore.shown();
        assert_eq!(
            (&shown["asks"], &shown["whys"]),
            (&json!("in"), &json!(["asks"]))
        );
        assert_eq!(shown["title"], "One");
        assert_eq!(shown["becomes"]["folder"], "Notes");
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
}

#[test]
fn a_yes_to_a_new_file_with_a_password_brings_it_covered() {
    for (ways, at) in [(BOTH, WHERE), (IN_ALONE, "")] {
        let shore = Shore::asking(ways, at);
        let key = format!("{}token = ghp_{}\n", said("One"), "a1B2".repeat(9));
        shore.leaves("ana/One.md", key);
        let before = shore.outside();
        let shown = shore.shown();
        assert!(!shown.to_string().contains("ghp_"), "{shown}");
        assert!(shore.says_yes(&shown).is_ok());
        assert!(shore.round().born);
        let [body] = &shore.bodies()[..] else {
            panic!()
        };
        assert!(
            body.contains("token = ") && !body.contains("ghp_"),
            "{body}"
        );
        assert_eq!(shore.outside(), before);
        for _ in 0..2 {
            let told = shore.in_settings();
            assert_eq!((told.covered, told.covers.len()), (1, 1));
            assert_eq!(shore.acts(), [Act::Rest]);
        }
    }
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

#[test]
fn a_new_file_left_out_stays_out_until_the_person_lets_it_be_asked_again() {
    for (ways, at) in [(BOTH, WHERE), (IN_ALONE, "")] {
        let shore = Shore::asking(ways, at);
        let words = said("One");
        shore.leaves("ana/One.md", &words);
        let shown = shore.shown();
        assert!(shore.says_yes(&shown).is_ok());
        assert_eq!(shore.leaves_out(&shown, true), Ok(true));
        for _ in 0..2 {
            assert_eq!(shore.acts(), [Act::Wait(Why::Paused)]);
        }
        assert_eq!(shore.left_out(), [Some("ana/One.md".to_owned())]);
        assert_eq!(shore.cards(EVERY)[0].review, None);
        assert!(shore.in_settings().reviews.is_empty());

        let file = shore.out.join("ana/One.md");
        std::fs::remove_file(&file).unwrap();
        assert!(shore.left_out().is_empty(), "there is nothing to go on");
        assert_eq!(shore.leaves_out(&shown, true), Err("gone"));
        shore.leaves("ana/One.md", said("One") + "Again.\n");
        assert_eq!(shore.acts(), [Act::Wait(Why::Paused)]);
        assert_eq!(shore.left_out(), [Some("ana/One.md".to_owned())]);

        shore.leaves("ana/One.md", &words);
        assert_eq!(shore.leaves_out(&shown, false), Ok(true));
        assert!(shore.left_out().is_empty());
        assert_eq!(
            shore.acts(),
            [Act::Wait(Why::Asks)],
            "the yes before it is no more"
        );
        assert!(shore.docs().is_empty());
    }
}

#[test]
fn a_new_file_left_out_is_still_listed_once_it_could_be_no_document() {
    let shore = Shore::asking(BOTH, WHERE);
    shore.leaves("ana/One.md", said("One"));
    let shown = shore.shown();
    assert_eq!(shore.leaves_out(&shown, true), Ok(true));
    for unfit in [&b" \n"[..], &b"\xff\xfe\xfa"[..]] {
        shore.leaves("ana/One.md", unfit);
        assert_eq!(shore.left_out(), [Some("ana/One.md".to_owned())]);
        assert_eq!(shore.leaves_out(&shown, false), Ok(true));
        assert!(shore.left_out().is_empty());
        assert_eq!(shore.leaves_out(&shown, true), Ok(true));
    }
}

#[test]
fn only_the_person_leaves_out_a_new_file_and_only_one_of_that_mirror() {
    let shore = Shore::asking(BOTH, WHERE);
    shore.leaves("ana/One.md", said("One"));
    let shown = shore.shown();
    let leaves = &shown["becomes"]["leaves"];
    let asked = json!({
        "mirror": leaves["mirror"], "of": { "doc": leaves["doc"] },
        "place": leaves["place"], "paused": true,
    });
    let asked = serde_json::from_value(asked).unwrap();
    let by_plugin = pausing::pause(&shore.session, &every_way(&whose()), &asked, Who::Plugin);
    assert!(by_plugin.is_err());

    let mut other = shown.clone();
    other["becomes"]["leaves"]["doc"] = json!(tisty_core::model::DocId::generate());
    assert_eq!(shore.leaves_out(&other, true), Err("gone"));
    assert_eq!(shore.acts(), [Act::Wait(Why::Asks)]);
}

#[test]
fn a_new_file_with_the_name_of_an_earlier_document_makes_another_and_leaves_that_one() {
    let shore = Shore::asking(BOTH, WHERE);
    shore.leaves("ana/One.md", said("One"));
    assert!(shore.says_yes(&shore.shown()).is_ok());
    assert!(shore.round().born);
    let earlier = shore.docs().remove(0);
    let d = Filed {
        folder: Some(None),
        page_of: None,
        order: None,
    };
    shore.commits(Op::DocMove { id: earlier.id, d });
    shore.round();
    // Taken out as the plugin may, by where its folder leads as the book has it: the temp folder of a Mac is a link.
    let at = Room::shown(&shore).join("ana/One.md");
    std::fs::remove_file(&at).unwrap();
    Book::change(&shore.home(), &shore.machine, |book| book.forget(&*at)).unwrap();

    let words = said("One") + "Another.\n";
    shore.leaves("ana/One.md", &words);
    for _ in 0..2 {
        assert_eq!(shore.acts(), [Act::Wait(Why::Alike)]);
    }
    let [card] = &shore.cards(EVERY)[..] else {
        panic!()
    };
    assert_eq!((&card.of, card.state), (&None, MirrorState::Waiting));
    let blind = &shore.cards(&["mirror.out", "mirror.in"])[0];
    assert_eq!((blind.state, &blind.review), (MirrorState::Unknown, &None));

    let shown = shore.shown();
    assert_eq!(shown["whys"], json!(["alike"]));
    assert_eq!(lines(&shown), words);
    let was = shore.body(earlier.id);
    assert!(shore.says_yes(&shown).is_ok());
    assert!(shore.round().born);
    let docs = shore.docs();
    assert_eq!(docs.len(), 2);
    let kept = docs.iter().find(|one| one.id == earlier.id).unwrap();
    assert_eq!((kept.folder, &kept.title), (None, &earlier.title));
    assert_eq!(shore.body(earlier.id), was);
    let new = docs.iter().find(|one| one.id != earlier.id).unwrap();
    assert_eq!(new.folder, Some(shore.folder));
    assert_eq!(shore.body(new.id), words);
    quiet(&shore);
}
