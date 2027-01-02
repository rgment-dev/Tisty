use super::*;
use crate::plugins::kept::passing::{Holding, Readers, Source, SourceKind};
use tisty_core::api::sharing::veiled::Found;

fn thing(about: &str) -> Holding {
    Holding {
        about: about.to_owned(),
        title: about.to_owned(),
        found: vec![Found {
            named: "password".to_owned(),
            line: 1,
        }],
        keys: [about.to_owned()].into(),
    }
}

fn source(place: &str, stays: bool) -> Source {
    Source {
        toward: Toward::Read,
        place: place.to_owned(),
        title: place.to_owned(),
        mark: "there".to_owned(),
        kind: if stays {
            SourceKind::Folder
        } else {
            SourceKind::Talk
        },
        stays,
    }
}

fn mirrored(toward: Toward) -> Source {
    Source {
        toward,
        ..source("notes", true)
    }
}

#[test]
fn each_place_is_shown_once_in_each_sense_with_how_many_files_were_said_apart() {
    let nobody = Readers::default();
    let one = |toward, about: Option<&str>, word| {
        let file = about.map(thing);
        Kept::of(&mirrored(toward), file.as_ref(), word, &nobody)
    };
    let shown = by_place(vec![
        one(Toward::Out, Some("a"), Word::AsIs),
        one(Toward::In, Some("a"), Word::AsIs),
        one(Toward::In, None, Word::Covered),
        one(Toward::In, Some("b"), Word::LeftOut),
    ]);
    let rows: Vec<_> = shown
        .iter()
        .map(|row| (row.toward, row.word, row.files))
        .collect();
    assert_eq!(
        rows,
        [(Toward::In, Some(Word::Covered), 2), (Toward::Out, None, 1)]
    );
    assert_eq!(
        (shown[0].place.as_str(), shown[0].title.as_str()),
        ("notes", "notes")
    );
}
