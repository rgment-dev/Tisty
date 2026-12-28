use std::collections::HashSet;

use tisty_core::api::links::links::{Citing, Under};
use tisty_core::event::{DeviceId, Event, TaskAdd};
use tisty_core::model::TaskId;
use tisty_core::{Op, State};

use super::{GLANCE_AT_MOST, glanced, shown_here, together, without};

const TRIPS: &str = "---\ntags: [x]\n---\n# Trips\n\nWhere we went.\n\n## Hotels\n\nThe one by the sea.\n\n### Rooms\n\nTwo beds.\n\n## Food\n\nFish.\n";

#[test]
fn a_heading_glances_at_its_own_section_and_the_ones_under_it() {
    let said = glanced(TRIPS, Some("hotels"));

    assert_eq!(said.title, "Trips");
    assert_eq!(said.heading.as_deref(), Some("Hotels"));
    assert!(said.html.contains("The one by the sea."), "{}", said.html);
    assert!(said.html.contains("Two beds."), "{}", said.html);
    assert!(!said.html.contains("Fish."), "{}", said.html);
    assert!(!said.html.contains(">Hotels<"), "the heading is said apart");
    assert!(!said.more);
}

#[test]
fn no_heading_or_one_gone_glances_at_the_first_words_past_the_title() {
    for at in [None, Some("gone")] {
        let said = glanced(TRIPS, at);

        assert_eq!(said.heading, None);
        assert!(said.html.contains("Where we went."), "{}", said.html);
        assert!(!said.html.contains(">Trips<"), "{}", said.html);
        assert!(!said.html.contains("tags"), "{}", said.html);
    }
}

#[test]
fn a_long_section_is_cut_where_a_paragraph_ends() {
    let paragraph = "word ".repeat(60);
    let body = format!("# Long\n\n{}", [paragraph.trim(); 10].join("\n\n"));

    let said = glanced(&body, None);

    assert!(said.more);
    let kept = said.html.matches("<p").count();
    assert!(
        kept > 0 && kept * paragraph.len() <= GLANCE_AT_MOST + paragraph.len(),
        "{kept} paragraphs"
    );
}

#[test]
fn a_cut_never_splits_a_letter() {
    let body = format!("# Ñ\n\n{}", "ñ".repeat(GLANCE_AT_MOST));

    let said = glanced(&body, None);

    assert!(said.more);
    assert!(said.html.contains('ñ'));
}

fn citing(id: &str) -> Citing {
    Citing {
        id: id.to_owned(),
        kind: "task".to_owned(),
        title: "Review the change".to_owned(),
        state: None,
        card: false,
        under: Vec::new(),
    }
}

#[test]
fn a_copy_shown_inside_its_twin_is_left_out_of_what_links_here() {
    let (kept, copy) = (TaskId::from_parts(1, 1), TaskId::from_parts(2, 2));
    let all = vec![
        citing(&kept.to_string()),
        citing(&copy.to_string()),
        citing("dev_a-7"),
    ];

    let said = without(all, &HashSet::from([copy]));

    let ids: Vec<String> = said.into_iter().map(|one| one.id).collect();
    assert_eq!(ids, [kept.to_string(), "dev_a-7".to_owned()]);
}

#[test]
fn a_task_asks_for_its_copy_too_and_a_copy_only_for_itself() {
    let (kept, copy) = (TaskId::from_parts(1, 1), TaskId::from_parts(2, 2));
    let mut state = State::default();
    for (device, id) in [("dev_desk", kept), ("dev_laptop", copy)] {
        let mut d = TaskAdd::new("Review the change", "a0");
        d.source = Some("https://github.com/ana/calendar/pull/7".into());
        let who = DeviceId(device.into());
        let mut event = Event::new(who, jiff::Timestamp::now(), Op::TaskAdd { id, d });
        event.via = Some(tisty_core::agent::through_plugin("kanban-board"));
        state.apply(&event);
    }
    let asked = |id: &str| shown_here(&state, id.to_owned());

    let (kept, copy) = (kept.to_string(), copy.to_string());
    assert_eq!(asked(&kept), [kept.clone(), copy.clone()]);
    assert_eq!(asked(&copy), std::slice::from_ref(&copy));
    assert_eq!(asked("dev_a-7"), ["dev_a-7"]);
}

#[test]
fn what_links_to_the_copy_is_told_once_beside_what_links_to_its_task() {
    let (kept, copy) = (
        TaskId::from_parts(1, 1).to_string(),
        TaskId::from_parts(2, 2).to_string(),
    );
    let doc = |id: &str, title: &str, card: bool, head: &str| Citing {
        kind: "doc".to_owned(),
        title: title.to_owned(),
        card,
        under: vec![Under {
            id: head.to_owned(),
            title: head.to_owned(),
        }],
        ..citing(id)
    };
    let each = vec![
        vec![doc("dev_a-7", "Trips", false, "hotels"), citing(&copy)],
        vec![
            doc("dev_a-9", "agenda", false, "monday"),
            doc("dev_a-7", "Trips", true, "food"),
            citing(&kept),
        ],
    ];

    let said = together(each, &[kept, copy]);

    let ids: Vec<&str> = said.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["dev_a-9", "dev_a-7"]);
    let heads: Vec<&str> = said[1].under.iter().map(|one| one.id.as_str()).collect();
    assert_eq!((said[1].card, heads), (true, vec!["hotels", "food"]));
}
