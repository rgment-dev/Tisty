use tisty_core::api::syncing::mirror::Pause;

use super::*;
use crate::plugins::kept::found::doc_named;
use crate::plugins::kept::mirrors::here::tests::{EVERY, Room, holding, of_docs};
use crate::plugins::kept::synced::whose;

#[test]
fn a_mirror_that_goes_takes_nothing_away_and_its_name_brings_back_no_pause_of_the_person() {
    let mut room = Room::new();
    let record = holding(EVERY);
    let doc = room.doc("Trip");
    let at = room.folder("notes");
    room.gives("notes", &at, &["out", "in"]);
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    room.keeps(&record, union);
    room.rounds(&record);
    let file = at.join("Trip.md");
    assert!(file.exists());

    let looked = Looked::of(&room.session);
    let name = mirror_of(&whose(&record), "notes");
    let one = |place: &str| Pause {
        mirror: name.clone(),
        doc: None,
        place: Some(place.to_owned()),
    };
    Book::change(&looked.home(), looked.machine().unwrap(), |book| {
        book.pause(one("a"), true);
        book.pause_aside(one("b"), true);
    })
    .unwrap();

    let out = Pause {
        mirror: name.clone(),
        doc: Some(doc_named(&looked.state, &doc).unwrap().id.to_string()),
        place: None,
    };
    crate::plugins::kept::mirrors::pausing::release(
        &room.session,
        &record,
        std::slice::from_ref(&out),
    )
    .unwrap();
    assert!(looked.book().unwrap().stands_still(&out));

    let missing = |key: &str| drop(&room.session, &record, key).unwrap_err().why;
    assert_eq!(missing("other"), Refused::Missing);
    drop(&room.session, &record, "notes").unwrap();
    assert_eq!(missing("notes"), Refused::Missing);

    let (state, paths) = room.now();
    assert_eq!(state.mirrors().count(), 0);
    let written = tisty_core::docs::resolve(&paths.docs(), &doc).unwrap();
    assert!(file.exists() && written.exists());
    assert!(state.docs.values().any(|one| one.file == doc));
    let book = looked.book().unwrap();
    assert!(book.stands_still(&one("a")) && !book.stands_still(&one("b")));
    assert!(!book.stands_still(&out));
    let union = of_docs(&room, &[&doc], "{title}.md", (true, true));
    room.keeps(&record, union);
    assert!(room.now().0.released().out.is_empty());
}
