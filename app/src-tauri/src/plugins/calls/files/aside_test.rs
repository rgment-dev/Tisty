use serde_json::json;
use tisty_core::api::syncing::aside;
use tisty_plugin::calls::mirror::aside::MOST_ASIDE;

use super::*;
use crate::plugins::asking::aside::tests::{Desk, LIST, NOTES, OTHER_TOKEN, TOKEN, export, give};
use crate::plugins::kept::synced::whose;

#[test]
fn another_plugin_or_a_loose_copy_gives_back_nothing_of_this_one() {
    let desk = Desk::new();
    desk.put("a.md", NOTES);
    let id = desk.takes("a.md", (Kind::Line, "export", "export A=1"));
    let mut other = desk.record.clone();
    other.id = "two.example".into();
    let mut loose = desk.record.clone();
    loose.provenance = tisty_plugin::trust::Provenance::Loose;
    for record in [&other, &loose] {
        assert_eq!(
            one_of(&desk.paths(), &whose(record), &id),
            Err(Refused::Missing)
        );
        let all = list(&desk.paths(), &whose(record), None, &|_| true).unwrap();
        assert_eq!((all.items, all.next), (Vec::new(), None));
    }
    assert!(one_of(&desk.paths(), &whose(&desk.record), &id).is_ok());
    let kept = desk.paths().plugin_places();
    std::fs::copy(kept.join("one.example.json"), kept.join("two.example.json")).unwrap();
    assert_eq!(desk.work(&other, &give(&id), "a.md"), Err(Refused::Missing));
    assert_eq!(desk.records(), 1);
}

#[test]
fn what_the_plugin_read_covered_takes_the_real_line_and_the_card_says_it_covered() {
    let desk = Desk::new();
    let was = format!("export API_TOKEN={TOKEN} OTHER_TOKEN={OTHER_TOKEN}\ntail\n");
    desk.put("a.md", &was);
    let shown = desk.shown("a.md", &was);
    let says = shown.lines().next().unwrap().to_owned();
    assert!(
        !says.contains(TOKEN) && !says.contains(OTHER_TOKEN),
        "{says}"
    );
    let guess = was.lines().next().unwrap();
    assert_eq!(
        desk.work(&desk.record, &export(guess), "a.md"),
        Err(Refused::Changed)
    );
    desk.takes("a.md", (Kind::Line, "export", &says));
    assert_eq!(desk.file("a.md"), "tail\n");
    let all = list(&desk.paths(), &whose(&desk.record), None, &|_| true).unwrap();
    assert_eq!(all.items[0].says.as_deref(), Some(says.as_str()));
    let told = serde_json::to_string(&all.items).unwrap();
    assert!(
        !told.contains(TOKEN) && !told.contains(OTHER_TOKEN),
        "{told}"
    );
}

#[test]
fn a_secret_told_by_the_line_above_is_never_said_uncovered_once_it_is_out() {
    let desk = Desk::new();
    let was = "env:\n  - name: DB_PASSWORD\n    value: Tr0ub4dor3xK\n";
    desk.put("a.md", was);
    let shown = desk.shown("a.md", was);
    let says = shown.lines().nth(2).unwrap().trim().to_owned();
    assert!(!says.contains("Tr0ub4dor3xK"), "{says}");
    desk.takes("a.md", (Kind::Line, "value", &says));
    let all = list(&desk.paths(), &whose(&desk.record), None, &|_| true).unwrap();
    assert_eq!(all.items[0].says.as_deref(), Some(says.as_str()));
}

#[test]
fn a_card_says_no_words_of_a_place_the_plugin_may_not_read() {
    let desk = Desk::new();
    desk.put("s.json", LIST);
    let id = desk.takes("s.json", (Kind::Item, "list", "\"mine\""));
    let all = list(&desk.paths(), &whose(&desk.record), None, &|place| {
        place != "notes"
    })
    .unwrap();
    let card = &all.items[0];
    assert_eq!(card.says, None);
    assert_eq!((card.aside.as_str(), card.aside_said.as_str()), (&*id, ""));
    let told = serde_json::to_value(card).unwrap();
    assert_eq!(told["of"], json!({ "place": "notes", "file": "s.json" }));
    assert_eq!(told["part"], json!({ "kind": "item", "at": "list" }));
}

fn pages(desk: &Desk, between: impl Fn(&Listed<AsideCard>)) -> (Vec<String>, Vec<usize>) {
    let (mut ids, mut sizes, mut after) = (Vec::new(), Vec::new(), None::<String>);
    loop {
        let page = list(
            &desk.paths(),
            &whose(&desk.record),
            after.as_deref(),
            &|_| true,
        )
        .unwrap();
        between(&page);
        assert!(page.items.iter().all(|one| one.says.is_some()));
        assert!(
            !page.items.is_empty() || page.next.is_none(),
            "empty with more"
        );
        sizes.push(page.items.len());
        ids.extend(page.items.into_iter().map(|one| one.aside));
        match page.next {
            Some(next) => after = Some(next),
            None => return (ids, sizes),
        }
        assert!(sizes.len() <= MOST_ASIDE, "never ends");
    }
}

#[test]
fn two_hundred_long_pieces_come_in_pages_each_exactly_once() {
    for (filler, most) in [("word ", 50), ("é é ", MOST_ON_A_PAGE)] {
        let desk = Desk::new();
        desk.seeds(MOST_ASIDE, filler);
        let (ids, sizes) = pages(&desk, |page| {
            let long: usize = page
                .items
                .iter()
                .map(|one| one.says.as_ref().map_or(0, String::len))
                .sum();
            assert!(long <= PAGE, "{long}");
        });
        let all: Vec<String> = (0..MOST_ASIDE).map(|nth| format!("{nth:026}")).collect();
        assert_eq!(ids, all);
        assert!(sizes.iter().all(|one| *one <= most), "{sizes:?}");
    }
}

#[test]
fn a_piece_given_back_between_two_pages_makes_none_be_skipped() {
    let desk = Desk::new();
    desk.seeds(120, "word ");
    let home = desk.paths().asides();
    let (ids, _) = pages(&desk, |page| {
        if let Some(next) = &page.next {
            aside::forget(&home, next).unwrap();
        }
    });
    assert_eq!(ids.len(), 120);
    assert!(ids.is_sorted_by(|one, other| one < other));
}
