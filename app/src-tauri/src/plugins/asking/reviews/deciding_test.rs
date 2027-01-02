use super::super::{became, made};
use serde_json::json;
use tisty_core::Op;
use tisty_core::api::documents::awaiting::Became;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::event::{Thing, Whose};
use tisty_plugin::manifest::Reach;
use tisty_plugin::trust::Provenance;

use super::super::PROPOSE;
use super::shown::Stands;
use super::*;
use crate::plugins::calls::reviews::tests::{
    DOS, OTHER_RULE, Page, RULE, Room, TOKEN, TRES, UNO, WHO, all_of_it, blind_among_assistants,
    granted, id_of, let_into_assistants, over, record, room,
};
use crate::plugins::door::pass::LETS_IN;
use crate::plugins::door::pass::testing::passing;
use crate::plugins::kept::synced::whose;

const BASE: &str = "# Acta\n\nalfa\n\nbeta\n\ngama\n";
const THEIRS: &str = "# Acta\n\nALFA\n\nbeta\n\ngama\n";
const MINE_BELOW: &str = "# Acta\n\nalfa\n\nbeta\n\nGAMA\n";
const BOTH: &str = "# Acta\n\nALFA\n\nbeta\n\nGAMA\n";
const MINE_ABOVE: &str = "# Acta\n\nalpha\n\nbeta\n\ngama\n";

fn look(room: &Room, who: Option<&Installed>, id: Ulid) -> ReviewShown {
    shown(&crate::held(&room.session), (LETS_IN, who), id, &[], false).unwrap()
}

fn saw(shown: &ReviewShown) -> Seen {
    let leaves = shown.leaves.as_ref().unwrap();
    Seen {
        text: leaves.text.clone(),
        over: leaves.over.clone(),
    }
}

fn take(
    room: &Room,
    who: Option<&Installed>,
    id: Ulid,
    picks: &[Pick],
    seen: &Seen,
) -> Result<bool, String> {
    taken(
        &mut crate::held(&room.session),
        (LETS_IN, who),
        id,
        picks,
        seen,
    )
    .map(|stirred| stirred.is_some())
    .map_err(|refusal| refusal.code.to_string())
}

/// Whose the words of a document are told to be, as its card and its versions say it.
fn whose_words(room: &Room, id: Ulid) -> serde_json::Value {
    let now = crate::held(&room.session);
    let wrote = crate::plugins::kept::hands::wrote_now(&now.state, WHO, &now.state.docs[&id]);
    serde_json::to_value(wrote).unwrap()
}

fn waits(room: &Room, id: Ulid) -> bool {
    Shelf::of(&room.paths()).read(id).is_some()
}

fn docs_in(room: &Room) -> usize {
    crate::held(&room.session).state.docs.len()
}

fn changing(room: &Room, was: &str, will: &str) -> (Page, Ulid) {
    let page = room.page(was);
    let id = id_of(&room.lay_on(&page, was, will, 1));
    (page, id)
}

#[test]
fn an_untouched_document_takes_exactly_what_was_shown() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let shown = look(&room, Some(&who), id);
    assert_eq!(shown.stands, Stands::Takes);
    assert_eq!(shown.shut.as_ref().map(|one| one.code), None);
    let seen = saw(&shown);
    assert_eq!(seen.over, Some(print_of_text(UNO)));

    assert_eq!(take(&room, Some(&who), id, &[], &seen), Ok(true));

    assert_eq!(room.body(&page), DOS);
    assert_eq!(print_of_text(&room.body(&page)), seen.text);
    assert_eq!(
        whose_words(&room, page.id),
        json!({ "kind": "plugin", "name": WHO })
    );
    assert!(!waits(&room, id));
}

#[test]
fn what_somebody_wrote_elsewhere_since_is_joined() {
    let room = room();
    let (page, id) = changing(&room, BASE, THEIRS);
    room.file_says(&page, MINE_BELOW);
    let who = all_of_it();
    let shown = look(&room, Some(&who), id);
    assert_eq!(shown.stands, Stands::Joins);
    let seen = saw(&shown);
    assert_eq!(seen.text, print_of_text(BOTH));
    assert_eq!(seen.over, Some(print_of_text(MINE_BELOW)));

    assert_eq!(take(&room, Some(&who), id, &[], &seen), Ok(true));

    assert_eq!(room.body(&page), BOTH);
}

#[test]
fn torn_lines_write_what_the_person_picked_for_them() {
    for (picked, expected, whose) in [
        (Pick::Mine, MINE_ABOVE, "person"),
        (Pick::Theirs, THEIRS, "plugin"),
    ] {
        let room = room();
        let (page, id) = changing(&room, BASE, THEIRS);
        room.file_says(&page, MINE_ABOVE);
        let who = all_of_it();
        let unpicked = look(&room, Some(&who), id);
        assert_eq!(unpicked.stands, Stands::Torn);
        assert_eq!(unpicked.torn.len(), 1);
        assert_eq!(unpicked.leaves, None);
        let picks = [picked];
        let shown = shown(
            &crate::held(&room.session),
            (LETS_IN, Some(&who)),
            id,
            &picks,
            false,
        )
        .unwrap();
        let seen = saw(&shown);
        assert_eq!(seen.text, print_of_text(expected));
        let none = take(&room, Some(&who), id, &[], &seen);
        assert_eq!(none, Err("cannotWeave".to_owned()));

        let taken = take(&room, Some(&who), id, &picks, &seen);

        assert!(taken.is_ok(), "{taken:?}");
        assert_eq!(room.body(&page), expected);
        assert_eq!(whose_words(&room, page.id)["kind"], whose);
        assert!(!waits(&room, id));
    }
}

#[test]
fn a_document_that_says_it_already_is_there_and_the_yes_settles_it() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    room.file_says(&page, DOS);
    let who = all_of_it();
    let shown = look(&room, Some(&who), id);
    assert_eq!(shown.stands, Stands::There);
    assert_eq!(shown.leaves, None);
    let seen = Seen {
        text: print_of_text(DOS),
        over: Some(print_of_text(DOS)),
    };

    assert_eq!(take(&room, Some(&who), id, &[], &seen), Ok(false));

    assert!(!waits(&room, id));
    assert_eq!(room.body(&page), DOS);
}

#[test]
fn a_change_to_what_is_gone_is_lost_and_stays() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let seen = saw(&look(&room, Some(&who), id));
    room.commit(Op::DocDelete { id: page.id });

    let shown = look(&room, Some(&who), id);

    assert_eq!(shown.stands, Stands::Lost);
    assert_eq!(shown.leaves, None);
    assert_eq!(
        take(&room, Some(&who), id, &[], &seen),
        Err("noSuchDoc".to_owned())
    );
    assert!(waits(&room, id));
}

#[test]
fn a_yes_over_other_words_than_shown_writes_nothing() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let good = saw(&look(&room, Some(&who), id));
    let wrong = [
        Seen {
            text: print_of_text(TRES),
            over: good.over.clone(),
        },
        Seen {
            text: good.text.clone(),
            over: Some(print_of_text(TRES)),
        },
        Seen {
            text: good.text.clone(),
            over: None,
        },
    ];

    for seen in wrong {
        assert_eq!(
            take(&room, Some(&who), id, &[], &seen),
            Err("reviewChanged".to_owned()),
            "{seen:?}"
        );
    }

    assert_eq!(room.body(&page), UNO);
    assert!(waits(&room, id));
    assert_eq!(Shelf::of(&room.paths()).read(id).unwrap().card.agreed, None);
}

#[test]
fn a_yes_that_was_written_is_told_as_taken_though_what_waited_stayed_there() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let seen = saw(&look(&room, Some(&who), id));
    let shown = Shown {
        text: &seen.text,
        over: seen.over.as_deref(),
    };
    let shelf = Shelf::of(&room.paths());
    shelf.agree(id, Some(UNO), &[], shown).unwrap().unwrap();
    room.file_says(&page, DOS);

    left(&crate::held(&room.session), id, &print_of_text(DOS)).unwrap();

    let name = awaiting::Name::Proposed(id).to_string();
    assert_eq!(ended(&room, &who, &name), Became::Taken);
}

#[test]
fn a_document_that_changed_after_it_was_shown_is_not_written_over() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let seen = saw(&look(&room, Some(&who), id));
    room.file_says(&page, TRES);

    let taken = take(&room, Some(&who), id, &[Pick::Theirs], &seen);
    let unpicked = take(&room, Some(&who), id, &[], &seen);

    assert_eq!(taken, Err("reviewChanged".to_owned()));
    assert!(unpicked.is_err(), "{unpicked:?}");
    assert_eq!(room.body(&page), TRES);
    assert!(waits(&room, id));
}

#[test]
fn something_new_is_made_once_in_its_folder_under_the_id_of_its_proposal() {
    let room = room();
    let folder = room.folder("notes");
    let id = id_of(&room.lay_new(Some(folder), UNO, 1));
    let shelf = room.paths().proposals();
    let parts = ["json", "text"].map(|part| shelf.join(format!("{id}.{part}")));
    let kept = parts.each_ref().map(|at| std::fs::read(at).unwrap());
    let who = all_of_it();
    let shown = look(&room, Some(&who), id);
    assert!(shown.new);
    assert_eq!(shown.folder.as_deref(), Some("notes"));
    let seen = saw(&shown);

    assert_eq!(take(&room, Some(&who), id, &[], &seen), Ok(true));

    let made = crate::held(&room.session).state.docs[&id].clone();
    assert_eq!(made.folder, Some(folder));
    assert_eq!(whose_words(&room, id)["kind"], "plugin");
    let body = tisty_core::docs::read(&room.paths().docs(), &made.file).unwrap();
    assert_eq!(print_of_text(&body), seen.text);
    assert_eq!(
        take(&room, Some(&who), id, &[], &seen),
        Err("reviewGone".to_owned())
    );
    for (at, said) in parts.iter().zip(kept) {
        std::fs::write(at, said).unwrap();
    }
    assert_eq!(look(&room, Some(&who), id).stands, Stands::There);
    assert_eq!(take(&room, Some(&who), id, &[], &seen), Ok(false));
    assert_eq!(docs_in(&room), 1);
    assert!(!waits(&room, id));
}

fn refused(room: &Room, who: Option<&Installed>, id: Ulid, seen: &Seen, code: &str) {
    let shown = look(room, who, id);
    assert_eq!(shown.shut.as_ref().map(|one| one.code), Some(code));
    assert_eq!(take(room, who, id, &[], seen), Err(code.to_owned()));
    assert!(waits(room, id));
}

#[test]
fn a_plugin_gone_or_one_of_the_same_id_put_by_hand_takes_nothing() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let seen = saw(&look(&room, Some(&all_of_it()), id));
    let mut by_hand = all_of_it();
    by_hand.provenance = Provenance::Loose;

    refused(&room, None, id, &seen, "reviewByNobody");
    refused(&room, Some(&by_hand), id, &seen, "reviewByNobody");

    assert_eq!(room.body(&page), UNO);
}

#[test]
fn a_plugin_turned_off_is_told_from_one_that_is_gone() {
    let room = room();
    let (_, id) = changing(&room, UNO, DOS);
    let who = (all_of_it(), false);
    let session = crate::held(&room.session);

    let shown = shown(&session, (LETS_IN, Some(&who)), id, &[], false).unwrap();

    assert_eq!(shown.shut.unwrap().code, "reviewByOff");
    assert_eq!(shown.by, who.0.name);
    assert_eq!(shown.from.unwrap().id, who.0.id);
}

#[test]
fn a_plugin_installed_again_takes_nothing_of_what_it_proposed_before() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let seen = saw(&look(&room, Some(&who), id));

    crate::plugins::running::installing::tests::installed_and_removed(&room.paths(), &who);

    refused(&room, Some(&who), id, &seen, "reviewByNobody");
    let shown = look(&room, Some(&who), id);
    assert_eq!((shown.by, shown.from), (who.id.clone(), None));
    assert_eq!(room.body(&page), UNO);
}

#[test]
fn a_reach_taken_back_refuses_the_yes_and_the_proposal_stays() {
    let room = room();
    let (mine, other) = (room.folder("mine"), room.folder("other"));
    let page = room.page_in(UNO, Some(mine));
    let change = id_of(&room.lay_on(&page, UNO, DOS, 1));
    let new = id_of(&room.lay_new(Some(mine), TRES, 2));
    let nothing = record(WHO, Provenance::Reviewed, Vec::new());

    for id in [change, new] {
        let seen = saw(&look(&room, Some(&over(mine)), id));
        refused(&room, Some(&over(other)), id, &seen, "reviewOutOfReach");
        refused(&room, Some(&nothing), id, &seen, "reviewOutOfReach");
    }
    assert_eq!(room.body(&page), UNO);
    assert_eq!(docs_in(&room), 1);
}

#[test]
fn a_document_locked_after_it_was_shown_refuses_the_yes() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let seen = saw(&look(&room, Some(&who), id));
    room.commit(Op::DocLock { id: page.id });

    let taken = take(&room, Some(&who), id, &[], &seen);

    assert!(taken.is_err(), "{taken:?}");
    assert_eq!(room.body(&page), UNO);
    assert!(waits(&room, id));
}

#[test]
fn a_rule_with_words_nobody_approved_is_not_written_over() {
    let room = room();
    let rule = room.page_in(RULE, Some(room.assistants()));
    let id = id_of(&room.lay_on(&rule, RULE, OTHER_RULE, 1));
    let who = let_into_assistants();
    let seen = saw(&look(&room, Some(&who), id));

    refused(&room, Some(&who), id, &seen, "agentProposalOverUnagreed");

    assert_eq!(room.body(&rule), RULE);
}

#[test]
fn taken_over_an_approved_rule_leaves_its_words_approved() {
    let room = room();
    let rule = room.page_in(RULE, Some(room.assistants()));
    crate::held(&room.session).retell_written(&rule.file, RULE, None);
    let id = id_of(&room.lay_on(&rule, RULE, OTHER_RULE, 1));
    let who = let_into_assistants();
    let shown = look(&room, Some(&who), id);
    assert_eq!(shown.shut.as_ref().map(|one| one.code), None);

    assert_eq!(take(&room, Some(&who), id, &[], &saw(&shown)), Ok(true));

    assert_eq!(room.body(&rule), OTHER_RULE);
    assert_eq!(
        crate::held(&room.session).state.docs[&rule.id].agreed,
        Some(print_of_text(OTHER_RULE))
    );
}

#[test]
fn the_history_keeps_what_the_document_said_before() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let who = all_of_it();
    let seen = saw(&look(&room, Some(&who), id));

    assert_eq!(take(&room, Some(&who), id, &[], &seen), Ok(true));

    let now = crate::held(&room.session);
    let was = crate::answers::earlier::read(&now, &page.file, &print_of_text(UNO));
    assert_eq!(was.ok().as_deref(), Some(UNO));
}

#[test]
fn leaving_takes_out_only_the_words_the_person_saw() {
    let room = room();
    let (page, id) = changing(&room, UNO, DOS);
    let now = || crate::held(&room.session);

    let other = left(&now(), id, &print_of_text(TRES)).err().unwrap();
    assert_eq!(other.code, "reviewChanged");
    assert!(waits(&room, id));

    assert!(left(&now(), id, &print_of_text(DOS)).is_ok());
    assert!(!waits(&room, id));
    let again = left(&now(), id, &print_of_text(DOS)).err().unwrap();
    assert_eq!(again.code, "reviewGone");
    assert_eq!(room.body(&page), UNO);
}

#[test]
fn what_is_told_is_of_one_document_one_folder_or_of_none() {
    let room = room();
    let folder = room.folder("notes");
    let page = room.page_in(UNO, Some(folder));
    let first = room.lay_on(&page, UNO, DOS, 1);
    let painter = Whose {
        plugin: "painter".to_owned(),
        loose: false,
    };
    let second = room.lay(&painter, Some(Thing::Doc(page.id)), Some(UNO), TRES, 2);
    let into = room.lay_new(Some(folder), DOS, 3);
    let loose = room.lay_new(None, TRES, 4);
    let tell = |doc: Option<&str>, folder: Option<FolderId>| {
        told(&crate::held(&room.session), |_| None, doc, folder)
            .ok()
            .unwrap()
            .into_iter()
            .map(|one| (one.review, one.by))
            .collect::<Vec<_>>()
    };
    let by = |review: &String, by: &str| (review.clone(), by.to_owned());

    assert_eq!(
        tell(Some(&page.file), None),
        [by(&second, "painter"), by(&first, WHO)]
    );
    assert_eq!(tell(None, Some(folder)), [by(&into, WHO)]);
    assert_eq!(tell(None, None), [by(&loose, WHO)]);
    let unknown = told(
        &crate::held(&room.session),
        |_| None,
        Some("nothing.md"),
        None,
    );
    assert_eq!(unknown.err().unwrap().code, "noSuchDoc");
}

fn all_said(shown: &ReviewShown) -> String {
    serde_json::to_string(shown).unwrap()
}

#[test]
fn a_secret_comes_covered_until_the_person_bares_it() {
    let room = room();
    let will = format!("# Acta\n\ntoken: {TOKEN}\n");
    let (_page, id) = changing(&room, UNO, &will);
    let who = all_of_it();
    let look_at = |bared| {
        shown(
            &crate::held(&room.session),
            (LETS_IN, Some(&who)),
            id,
            &[],
            bared,
        )
        .unwrap()
    };

    let covered = look_at(false);
    let bared = look_at(true);

    assert!(covered.veiled);
    assert!(
        !all_said(&covered).contains(TOKEN),
        "{}",
        all_said(&covered)
    );
    assert!(!bared.veiled);
    assert!(all_said(&bared).contains(TOKEN), "{}", all_said(&bared));
    assert_eq!(saw(&covered).text, print_of_text(&will));
    assert_eq!(saw(&bared).text, print_of_text(&will));
}

#[test]
fn a_secret_in_torn_lines_or_in_the_title_comes_covered() {
    let room = room();
    let theirs = BASE.replace("alfa", &format!("token: {TOKEN}"));
    let (page, id) = changing(&room, BASE, &theirs);
    room.file_says(&page, MINE_ABOVE);
    let new = room.lay_new(None, &format!("# token: {TOKEN}\n"), 2);
    let who = all_of_it();

    let torn = look(&room, Some(&who), id);
    let titled = look(&room, Some(&who), id_of(&new));
    let listed = told(&crate::held(&room.session), |_| None, None, None)
        .ok()
        .unwrap();

    assert_eq!(torn.stands, Stands::Torn);
    assert!(torn.veiled);
    assert!(!all_said(&torn).contains(TOKEN), "{}", all_said(&torn));
    assert!(!all_said(&titled).contains(TOKEN), "{}", all_said(&titled));
    assert!(!serde_json::to_string(&listed).unwrap().contains(TOKEN));
}

fn numbered(many: usize) -> String {
    (0..many).map(|n| format!("line {n}\n")).collect()
}

fn looked_at(room: &Room, was: &str, will: &str) -> ReviewShown {
    let (_, id) = changing(room, was, will);
    look(room, Some(&all_of_it()), id)
}

#[test]
fn all_that_would_go_from_a_long_document_is_shown() {
    let was = numbered(5_000);
    let kept = numbered(2_000);

    let shown = looked_at(&room(), &was, &kept);

    let looked = shown.leaves.unwrap().looked;
    let long = looked.long.unwrap();
    assert_eq!(long.goes, was[kept.len()..].trim_end());
    assert_eq!(long.comes, "");
    assert!(looked.lines.is_empty());
}

#[test]
fn a_small_change_far_down_a_long_document_is_shown_beside_what_stays() {
    let was = numbered(4_000);
    let will = was.replace("line 3990\n", "another\n");

    let looked = looked_at(&room(), &was, &will).leaves.unwrap().looked;

    assert!(looked.long.is_none());
    let moved = looked.lines.iter().filter(|one| one.side != "same");
    let moved: Vec<_> = moved.map(|one| (one.side, one.text.as_str())).collect();
    assert_eq!(moved, [("tisty", "line 3990"), ("file", "another")]);
    assert_eq!(looked.lines.len(), 4_001);
}

#[test]
fn a_small_change_in_a_book_is_shown_alone() {
    let was = numbered(20_000);
    let will = was.replace("line 3990\n", "another\n");

    let long = looked_at(&room(), &was, &will).leaves.unwrap().looked.long;

    let long = long.unwrap();
    assert_eq!(
        (long.goes.as_str(), long.comes.as_str()),
        ("line 3990", "another")
    );
}

#[test]
fn a_secret_is_covered_among_what_is_too_long_to_compare() {
    let room = room();
    let was = numbered(5_000);
    let (_, id) = changing(&room, &was, &format!("token {TOKEN}\n"));
    let who = all_of_it();
    let seen = |bared| {
        shown(
            &crate::held(&room.session),
            (LETS_IN, Some(&who)),
            id,
            &[],
            bared,
        )
        .unwrap()
    };

    let (covered, bared) = (seen(false), seen(true));

    assert!(covered.veiled && !bared.veiled);
    let comes = |one: ReviewShown| one.leaves.unwrap().looked.long.unwrap().comes;
    assert!(!comes(covered).contains(TOKEN));
    assert!(comes(bared).contains(TOKEN));
}

#[test]
fn only_line_endings_are_told_as_such() {
    let looked = looked_at(&room(), UNO, &UNO.replace('\n', "\r\n"));

    let looked = looked.leaves.unwrap().looked;
    assert!(looked.only_endings && looked.lines.is_empty() && looked.long.is_none());
}

#[test]
fn an_unseen_character_in_place_of_its_own_name_is_told_as_a_change() {
    let was = "# Marks\n\nIt is written ⟨U+202E⟩ here\n";
    let will = was.replace("⟨U+202E⟩", "\u{202e}");

    let looked = looked_at(&room(), was, &will).leaves.unwrap().looked;

    let sides: Vec<_> = looked.lines.iter().map(|one| one.side).collect();
    assert_eq!(sides, ["same", "same", "tisty", "file"]);
    assert_ne!(looked.lines[2].text, looked.lines[3].text);
}

#[test]
fn what_a_plugin_that_converses_proposed_stays_marked_as_such() {
    for permissions in [all_of_it(), talking()] {
        let room = room();
        let (page, id) = changing(&room, UNO, DOS);
        let seen = saw(&look(&room, Some(&permissions), id));

        take(&room, Some(&permissions), id, &[], &seen).unwrap();

        let now = crate::held(&room.session);
        assert_eq!(now.state.talked_in(&page.file), converses(&permissions));
    }
}

fn talking() -> Installed {
    let mut who = all_of_it();
    let talks = tisty_plugin::record::Grant {
        id: "talks.open".to_owned(),
        ..who.granted[0].clone()
    };
    who.declared.push(talks.clone());
    who.granted.push(talks);
    who
}

#[test]
fn a_proposal_is_named_after_who_made_it_and_never_after_another_under_its_id() {
    let room = room();
    let page = room.page(UNO);
    let id = id_of(&room.lay_on(&page, UNO, DOS, 1));
    let titled = |provenance| {
        let mut one = record(WHO, provenance, all_of_it().granted);
        one.name = "Minutes keeper".to_owned();
        one
    };
    let (theirs, by_hand) = (titled(Provenance::Reviewed), titled(Provenance::Loose));

    for (here, name) in [(&theirs, "Minutes keeper"), (&by_hand, WHO)] {
        let session = crate::held(&room.session);
        let told = told(&session, |_| Some(here.clone()), Some(&page.file), None);
        assert_eq!(told.ok().unwrap()[0].by, name);
        assert_eq!(
            shown(&session, (LETS_IN, Some(here)), id, &[], false)
                .unwrap()
                .by,
            name
        );
    }
}

#[test]
fn what_a_blind_proposal_could_not_be_is_said_to_the_person_and_never_written() {
    let room = room();
    let rule = room.page_in(RULE, Some(room.assistants()));
    let reach = tisty_plugin::manifest::Reach::Root(tisty_plugin::manifest::Root::Agents);
    let mut who = blind_among_assistants();
    who.granted
        .retain(|one| one.reach == reach && one.id == PROPOSE);
    let moved = RULE.replace("rule/a.md", "rule/b.md");
    let id = id_of(&room.lay_on(&rule, RULE, &moved, 1));

    let shown = look(&room, Some(&who), id);
    assert_eq!(shown.shut.as_ref().map(|why| why.code), Some("reviewUnfit"));
    assert!(take(&room, Some(&who), id, &[], &saw(&shown)).is_err());

    assert_eq!(room.body(&rule), RULE);
}

fn ended(room: &Room, who: &Installed, name: &str) -> Became {
    became(&crate::held(&room.session), &whose(who), name).unwrap()
}

#[test]
fn a_no_to_a_plugin_is_a_no_whatever_the_document_says_by_then() {
    let room = room();
    let page = room.page(UNO);
    let name = room.lay_on(&page, UNO, DOS, 1);
    room.file_says(&page, DOS);

    left(
        &crate::held(&room.session),
        id_of(&name),
        &print_of_text(DOS),
    )
    .unwrap();

    assert_eq!(ended(&room, &all_of_it(), &name), Became::Left);
}

#[test]
fn who_proposed_a_new_document_is_told_which_one_it_became_if_it_may_read_it() {
    let room = room();
    let name = room.lay_new(None, DOS, 1);
    let outcome = |who: &Installed| room.ok(who, "reviews.outcome", json!({ "review": name }));
    assert_eq!(outcome(&all_of_it())["things"], json!([]));

    let seen = saw(&look(&room, Some(&all_of_it()), id_of(&name)));
    take(&room, Some(&all_of_it()), id_of(&name), &[], &seen).unwrap();

    let told = outcome(&all_of_it());
    assert_eq!(told["answer"], "done");
    let is = made(&crate::held(&room.session), &passing(&all_of_it()), &name).unwrap();
    assert_eq!(told["things"], json!(is));
    assert_eq!(is.len(), 1);
    let blind = outcome(&granted(&[(PROPOSE, Reach::Everything)]));
    assert_eq!(
        (&blind["answer"], &blind["things"]),
        (&json!("done"), &json!([]))
    );
}
