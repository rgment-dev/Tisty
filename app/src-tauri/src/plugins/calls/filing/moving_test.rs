use serde_json::json;
use tisty_core::Op;
use tisty_core::model::{DocId, FolderId, Kept};

use super::super::answer::tests::{Room, holding, organizer, room, within};
use super::*;
use crate::plugins::asking::writing::moving::filed;
use crate::plugins::door::pass::testing::passing;
use tisty_plugin::record::Installed;

fn moves(room: &Room, who: &Installed, args: Value) -> Result<Went, Fault> {
    moved(&room.session, &passing(who), read(&args).unwrap(), &|| {
        false
    })
}

fn seen(room: &Room, folder: Option<FolderId>) -> Vec<String> {
    let now = held(&room.session);
    let mut all: Vec<&Kept> = now
        .state
        .docs
        .values()
        .filter(|one| one.folder == folder && !one.archived)
        .collect();
    all.sort_by(|a, b| a.order.cmp(&b.order).then(a.id.cmp(&b.id)));
    all.iter().map(|one| one.file.clone()).collect()
}

fn five(room: &Room, folder: Option<FolderId>) -> Vec<String> {
    (0..5)
        .map(|nth| room.doc_in(&format!("# Doc {nth}\n"), folder).1)
        .collect()
}

#[test]
fn many_go_to_a_folder_in_the_order_they_were_told_and_all_come_back() {
    let room = room();
    let at = room.folder_in("Trips", None);
    let docs = five(&room, None);
    let there = five(&room, Some(at));
    let was = seen(&room, None);
    let ids = [&docs[3], &docs[0]];
    let args = json!({ "ids": ids, "folder": at.to_string(), "before": there[2] });

    let (files, titles, moved) = moves(&room, &organizer(), args).unwrap();

    assert_eq!(files, [docs[3].clone(), docs[0].clone()]);
    assert_eq!(titles, ["Doc 3", "Doc 0"]);
    let order = [&there[0], &there[1], &docs[3], &docs[0], &there[2]];
    assert_eq!(seen(&room, Some(at))[..5].iter().collect::<Vec<_>>(), order);
    undone(&room.session, &moved).unwrap();
    assert_eq!(seen(&room, None), was);
    assert_eq!(seen(&room, Some(at)), there);
}

#[test]
fn squeezed_in_the_same_place_again_and_again_the_order_holds() {
    let room = room();
    let docs = five(&room, None);
    for nth in 0..60 {
        let (one, other) = (&docs[1 + nth % 2], &docs[2 - nth % 2]);
        let args = json!({ "ids": [one], "before": other });
        moves(&room, &organizer(), args).unwrap();
        let now = seen(&room, None);
        let at = |id: &String| now.iter().position(|one| one == id).unwrap();
        assert_eq!(at(one) + 1, at(other), "{nth}");
        assert_eq!(now.len(), 5);
    }
}

#[test]
fn one_that_cannot_go_keeps_all_of_them_where_they_are() {
    let room = room();
    let at = room.folder_in("Trips", None);
    let other = room.folder_in("Mine", None);
    let (inside, locked) = (
        room.doc_in("In.\n", Some(at)).1,
        room.doc_in("Shut.\n", Some(at)),
    );
    let outside = room.doc("Out.\n");
    room.does(Op::DocLock { id: locked.0 });
    let who = holding(&json!({ "folder": at.to_string() }), &["docs.locked"]);
    let to = |ids: Value, folder: Value| json!({ "ids": ids, "folder": folder });
    for (why, args) in [
        (
            Refused::Missing,
            to(json!([inside, outside]), json!(at.to_string())),
        ),
        (
            Refused::Missing,
            to(json!([inside]), json!(other.to_string())),
        ),
        (Refused::Missing, to(json!([inside]), json!(null))),
        (
            Refused::Locked,
            to(json!([inside, locked.1]), json!(at.to_string())),
        ),
        (
            Refused::Invalid,
            to(json!([inside, inside]), json!(at.to_string())),
        ),
        (Refused::Invalid, json!({ "ids": [] })),
        (
            Refused::Invalid,
            json!({ "ids": [inside], "before": inside }),
        ),
    ] {
        assert_eq!(
            moves(&room, &who, args.clone()).unwrap_err().why,
            why,
            "{args}"
        );
    }
    assert_eq!(seen(&room, Some(at)).len(), 2);
    assert_eq!(seen(&room, None), [outside]);
    let shut = moves(
        &room,
        &within(at),
        to(json!([locked.1]), json!(at.to_string())),
    );
    assert_eq!(shut.unwrap_err().why, Refused::Missing);
}

#[test]
fn put_away_and_taken_out_again_and_undone_only_as_it_was_left() {
    let room = room();
    let (id, file) = room.doc_in("Old.\n", None);
    let who = holding(&json!("everything"), &["docs.locked"]);
    let (_, _, moved) = moves(&room, &who, json!({ "ids": [file], "archived": true })).unwrap();
    let archived = || held(&room.session).state.docs[&id].archived;
    assert!(archived());
    let (_, _, none) = moves(&room, &who, json!({ "ids": [file], "archived": true })).unwrap();
    assert!(none.is_empty(), "it was away already");
    room.does(Op::DocUnarchive { id });
    assert_eq!(
        undone(&room.session, &moved).unwrap_err().code,
        "undoChanged"
    );
    let (_, _, moved) = moves(&room, &who, json!({ "ids": [file], "archived": true })).unwrap();
    undone(&room.session, &moved).unwrap();
    assert!(!archived());
}

#[test]
fn a_move_never_brings_a_document_within_what_the_plugin_may_not_read_or_write() {
    let room = room();
    let (at, other) = (room.folder_in("Trips", None), room.folder_in("Mine", None));
    let secret = room.doc_in("Mine.\n", Some(other)).1;
    let open = room.doc_in("Trip.\n", Some(at)).1;
    for permission in ["docs.read", "docs.write"] {
        let mut who = organizer();
        let mut narrow = within(at).granted.remove(0);
        narrow.id = permission.to_owned();
        who.declared.push(narrow.clone());
        who.granted.push(narrow);
        let into =
            |id: &str, folder: FolderId| json!({ "ids": [id], "folder": folder.to_string() });
        let why = moves(&room, &who, into(&secret, at))
            .expect_err(permission)
            .why;
        assert_eq!(why, Refused::Unfit, "{permission}");
        let (_, _, moved) = moves(&room, &who, into(&open, other)).unwrap();
        undone(&room.session, &moved).unwrap();
    }
    assert_eq!(seen(&room, Some(other)), [secret]);
}

#[test]
fn two_that_stand_at_the_same_key_are_told_apart_and_one_put_away_is_no_place_to_go_before() {
    let room = room();
    let docs: Vec<(DocId, String)> = (0..3).map(|_| room.doc_in("x\n", None)).collect();
    for (nth, order) in ["V", "V", "X"].into_iter().enumerate() {
        room.does(filed(docs[nth].0, None, Some(order.to_owned())));
    }
    let args = json!({ "ids": [docs[2].1], "before": docs[1].1 });
    moves(&room, &organizer(), args).unwrap();
    let wanted = [&docs[0].1, &docs[2].1, &docs[1].1];
    assert_eq!(seen(&room, None).iter().collect::<Vec<_>>(), wanted);

    room.does(Op::DocArchive { id: docs[0].0 });
    let who = holding(&json!("everything"), &["docs.locked"]);
    let args = json!({ "ids": [docs[2].1], "before": docs[0].1 });
    assert_eq!(moves(&room, &who, args).unwrap_err().why, Refused::Invalid);
}
