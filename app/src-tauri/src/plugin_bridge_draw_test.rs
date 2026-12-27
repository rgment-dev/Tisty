use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::json;
use tisty_core::Paths;
use tisty_core::event::{DocAdd, Op};
use tisty_plugin::bridge::Method;
use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;
use ulid::Ulid;

use super::*;
use crate::Session;
use crate::plugin_bridge::call_until;

const PHOTO: &str = "attachments/lake-1a2b3c4d.jpg";

struct Room {
    session: Mutex<Session>,
    tmp: tempfile::TempDir,
}

impl Room {
    fn with(body: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        std::fs::write(paths.docs().join("pc-1.md"), body).unwrap();
        let mut session = Session::at(paths).unwrap();
        let d = DocAdd {
            file: "pc-1".into(),
            order: "a0".into(),
            said: Some(tisty_core::event::Said::of(body)),
            ..DocAdd::default()
        };
        let id = Ulid::generate();
        session.commit(Op::DocAdd { id, d }).unwrap();
        Self {
            session: Mutex::new(session),
            tmp,
        }
    }

    fn laid(&self, reference: &str, bytes: &[u8]) {
        let at = self.tmp.path().join("data").join(reference);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }

    fn body(&self) -> String {
        std::fs::read_to_string(self.tmp.path().join("data/docs/pc-1.md")).unwrap()
    }

    fn asked(&self, by: &Installed, more: Value) -> Result<Value, Refused> {
        self.until(by, more, &|| false)
    }

    fn until(
        &self,
        by: &Installed,
        more: Value,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Value, Refused> {
        let mut args = json!({ "id": "pc-1", "print": print_of_text(&self.body()) });
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        call_until(&self.session, by, Method::DocsDraw, &args, stopped).map_err(|fault| fault.why)
    }

    fn drawn(&self, more: Value) -> Value {
        self.asked(&reader(), more).unwrap()
    }
}

fn reader() -> Installed {
    holding("docs.read", Reach::Everything)
}

fn holding(id: &str, reach: Reach) -> Installed {
    let granted = vec![Grant {
        id: id.to_owned(),
        required: false,
        reach,
        within: None,
    }];
    Installed {
        id: "pages".to_owned(),
        name: "Pages".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Listed,
        sealed_by: None,
        declared: granted.clone(),
        granted,
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

fn a_photo(wide: u32, tall: u32) -> Vec<u8> {
    let mut seed = 7_u32;
    let pixels = image::RgbImage::from_fn(wide, tall, |_, _| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        image::Rgb([seed as u8, (seed >> 8) as u8, (seed >> 16) as u8])
    });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(pixels)
        .write_to(
            &mut std::io::Cursor::new(&mut out),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    out
}

fn html(said: &Value, nth: usize) -> &str {
    said["items"][nth]["html"].as_str().unwrap()
}

const DECEMBER: &str = "---\nkind: diary\n---\n\n# December\n\n## Saturday 26\n\nMine, [here](https://example.org).\n\n> [!IDEA] 2026-12-26 10:11 · pink\n> Buy **stamps**\n\n**2026-12-26 11:30** · Helper\n\nDone.\n\n## Day 31\n\nLast.\n";

#[test]
fn a_day_is_drawn_piece_by_piece_without_its_heading() {
    let room = Room::with(DECEMBER);
    let said = room.drawn(json!({ "entries": ["0"] }));
    let day = html(&said, 0);
    assert_eq!(said["items"].as_array().unwrap().len(), 1);
    assert_eq!(said["next"], Value::Null);
    assert!(!day.contains("Saturday"), "{day}");
    let cut: Vec<&str> = day.split("<section data-entry=").skip(1).collect();
    assert_eq!(cut.len(), 3, "{day}");
    assert!(cut[0].starts_with("\"0.0\">") && cut[0].contains("Mine"));
    assert!(cut[1].starts_with("\"0.1\">") && cut[1].contains("<strong>stamps</strong>"));
    assert!(cut[1].contains("data-callout=\"idea\"") && cut[1].contains("data-hue=\"pink\""));
    assert!(cut[2].starts_with("\"0.2\">") && cut[2].contains("Done."));
    let at = DECEMBER.find("[here]").unwrap();
    assert!(day.contains(&format!("<a data-link=\"{at}\">here</a>")));
}

#[test]
fn a_note_of_a_sheet_of_notes_comes_without_its_paper() {
    let room = Room::with("---\nview: notes\n---\n\n# Trip\n\n> [!IDEA] pink\n> Buy **stamps**\n");
    let said = room.drawn(json!({}));
    let note = html(&said, 0);
    assert!(note.contains("<strong>stamps</strong>"), "{note}");
    assert!(!note.contains("blockquote"), "{note}");
}

#[test]
fn one_piece_can_be_asked_for_alone_and_every_entry_comes_when_none_is_named() {
    let room = Room::with(DECEMBER);
    let one = room.drawn(json!({ "entries": ["1.0", "0.1"] }));
    assert_eq!(one["items"][0]["entry"], "1.0");
    assert!(html(&one, 0).contains("Last."));
    assert!(html(&one, 1).contains("stamps") && !html(&one, 1).contains("Mine"));
    let all = room.drawn(json!({}));
    let named: Vec<&Value> = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["entry"])
        .collect();
    assert_eq!(named, [&json!("0"), &json!("1")]);
}

#[test]
fn what_the_document_has_not_and_what_it_said_before_are_refused() {
    let room = Room::with(DECEMBER);
    for wrong in ["7", "0.9", "00", "+0", "0.", "x", ""] {
        let said = room.asked(&reader(), json!({ "entries": [wrong] }));
        assert_eq!(said, Err(Refused::Invalid), "{wrong}");
    }
    let said = room.asked(&reader(), json!({ "print": "old" }));
    assert_eq!(said, Err(Refused::Changed));
}

#[test]
fn a_document_out_of_reach_is_not_drawn() {
    let room = Room::with("# Trip\n\n## Bus\n\nAt nine.\n");
    let diarist = holding("docs.private", Reach::Type("diary".to_owned()));
    assert_eq!(room.asked(&diarist, json!({})), Err(Refused::Missing));
    let none = holding("tasks.read", Reach::Everything);
    assert!(room.asked(&none, json!({})).is_err());
}

#[test]
fn a_photo_goes_inside_reduced_and_one_that_is_not_here_is_a_link() {
    let room = Room::with(&format!(
        "# Trip\n\n![The lake]({PHOTO}) ![gone](attachments/gone-1a2b3c4d.png)\n"
    ));
    room.laid(PHOTO, &a_photo(2_000, 1_000));
    let said = room.drawn(json!({}));
    let day = html(&said, 0);
    let data = day
        .split("data:image/jpeg;base64,")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).unwrap();
    let drawn = image::load_from_memory(&bytes).unwrap();
    assert_eq!((drawn.width(), drawn.height()), (1_280, 640));
    assert!(day.contains("alt=\"The lake\""));
    assert!(day.contains(">gone</a>"));
    assert!(!day.contains("attachments/"));
}

#[test]
fn a_file_that_is_no_attachment_is_never_shown() {
    let room = Room::with("# T\n\n![a](docs/secret.png) ![b](../b.png)\n");
    room.laid("docs/secret.png", &a_photo(20, 20));
    let said = room.drawn(json!({}));
    assert!(!html(&said, 0).contains("<img"), "{said}");
}

#[test]
fn twenty_entries_go_at_once_and_next_brings_the_rest() {
    let days: String = (0..45).map(|n| format!("\n## S{n}\n\nw{n}\n")).collect();
    let room = Room::with(&format!("# Long\n{days}"));
    let mut seen = Vec::new();
    let mut more = json!({});
    for _ in 0..3 {
        let said = room.drawn(more);
        let items = said["items"].as_array().unwrap().clone();
        assert!(items.len() <= MOST_DRAWN);
        seen.extend(items.iter().map(|one| one["entry"].clone()));
        more = json!({ "after": said["next"] });
    }
    assert_eq!(more["after"], Value::Null);
    let all: Vec<Value> = (0..45).map(|n| json!(n.to_string())).collect();
    assert_eq!(seen, all);
}

#[test]
fn what_does_not_fit_goes_on_and_an_entry_too_big_for_one_answer_keeps_links() {
    let photo = a_photo(1_200, 1_200);
    let room = Room::with("");
    let mut body = String::from("# Trip\n");
    let mut weight = 0;
    let mut count = 0;
    while weight < MOST_DRAWN_CHARACTERS + 2_000_000 {
        let at = format!("attachments/p{count}-1a2b3c4d.jpg");
        room.laid(&at, &photo);
        if weight == 0 {
            let data = room.tmp.path().join("data");
            weight = files::shrunk(&at, &data, None, LONGEST_PICTURE)
                .unwrap()
                .len();
        } else {
            weight += weight / count;
        }
        count += 1;
        body.push_str(&format!("\n![p{count}]({at})\n"));
    }
    let apart = body.replace("\n![", "\n## S\n\n![");
    let room_apart = Room::with(&apart);
    for n in 0..count {
        room_apart.laid(&format!("attachments/p{n}-1a2b3c4d.jpg"), &photo);
    }
    std::fs::write(room.tmp.path().join("data/docs/pc-1.md"), &body).unwrap();

    let whole = room.drawn(json!({}));
    let first = room_apart.drawn(json!({}));
    let rest = room_apart.drawn(json!({ "after": first["next"] }));

    let one = html(&whole, 0);
    assert!(one.len() < MOST_DRAWN_CHARACTERS + 10_000);
    assert!(one.contains("<img") && one.contains("<a data-link="));
    let (first, rest) = (
        first["items"].as_array().unwrap(),
        rest["items"].as_array().unwrap(),
    );
    assert!(!first.is_empty() && !rest.is_empty());
    for item in first.iter().chain(rest) {
        assert!(item["html"].as_str().unwrap().contains("<img"));
    }
    assert_eq!(first.len() + rest.len(), count);
}

#[test]
fn a_call_given_up_draws_no_more() {
    let room = Room::with(&format!("# T\n\n![a]({PHOTO})\n"));
    let said = room.until(&reader(), json!({}), &|| true);
    assert_eq!(said, Err(Refused::Cancelled));
}
