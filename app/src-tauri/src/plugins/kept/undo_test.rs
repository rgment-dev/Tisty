use std::cell::Cell;

use super::*;

fn done(title: &str) -> Vec<Done> {
    vec![Done::new(Did::DocMoved, title)]
}

#[test]
fn each_offer_is_undone_with_its_own_way_back() {
    let offers = Offers::default();
    let first = offers.add("album", done("One"), 1);
    let second = offers.add("album", done("Two"), 2);
    let ran = Cell::new(0);
    let run = |back: &i32| {
        ran.set(*back);
        Ok(())
    };

    offers.undone(&second.ticket, run).unwrap();
    assert_eq!(ran.get(), 2);
    offers.undone(&first.ticket, run).unwrap();
    assert_eq!(ran.get(), 1);
}

#[test]
fn what_was_undone_once_is_never_undone_again() {
    let offers = Offers::default();
    let offered = offers.add("album", done("One"), ());
    offers.undone(&offered.ticket, |()| Ok(())).unwrap();

    let again = offers.undone(&offered.ticket, |()| panic!("undone twice"));

    assert_eq!(again.unwrap_err().code, "undoGone");
}

#[test]
fn a_second_press_while_it_runs_finds_nothing_to_undo() {
    let offers = Offers::default();
    let offered = offers.add("album", done("One"), ());

    let said = offers.undone(&offered.ticket, |()| {
        let second = offers.undone(&offered.ticket, |()| panic!("undone twice"));
        assert_eq!(second.unwrap_err().code, "undoGone");
        Ok(())
    });

    assert!(said.is_ok());
}

#[test]
fn one_that_failed_can_be_tried_again() {
    let offers = Offers::default();
    let offered = offers.add("album", done("One"), ());

    let failed = offers.undone(&offered.ticket, |()| Err(Refusal::of("storeBusy")));

    assert_eq!(failed.unwrap_err().code, "storeBusy");
    assert!(offers.undone(&offered.ticket, |()| Ok(())).is_ok());
}

#[test]
fn what_the_person_let_go_of_is_forgotten_alone() {
    let offers = Offers::default();
    let gone = offers.add("album", done("One"), ());
    let kept = offers.add("album", done("Two"), ());

    offers.forget(std::slice::from_ref(&gone.ticket));

    assert!(offers.undone(&gone.ticket, |()| Ok(())).is_err());
    assert!(offers.undone(&kept.ticket, |()| Ok(())).is_ok());
}

#[test]
fn a_plugin_that_never_stops_pushes_out_only_its_own() {
    let offers = Offers::default();
    let other = offers.add("recipes", done("Soup"), ());
    let first = offers.add("album", done("0"), ());
    let last = (1..=MOST_EACH)
        .map(|nth| offers.add("album", done(&nth.to_string()), ()))
        .last()
        .unwrap();

    assert!(offers.undone(&first.ticket, |()| Ok(())).is_err());
    assert!(offers.undone(&last.ticket, |()| Ok(())).is_ok());
    assert!(offers.undone(&other.ticket, |()| Ok(())).is_ok());
}

#[test]
fn a_run_of_light_changes_leaves_what_was_closed_before_it_to_be_undone() {
    let one = |did| vec![Done::new(did, "Water the plants")];
    let offers = Offers::default();
    let closed = offers.add("album", one(Did::TaskClosed), ());
    let both = vec![
        Done::new(Did::TaskChanged, "Water the plants"),
        Done::new(Did::DocArchived, "Plants"),
    ];
    let archived = offers.add("album", both, ());
    let light: Vec<_> = (0..=MOST_EACH)
        .map(|_| offers.add("album", one(Did::TaskChanged), ()))
        .collect();

    assert!(offers.undone(&closed.ticket, |()| Ok(())).is_ok());
    assert!(offers.undone(&archived.ticket, |()| Ok(())).is_ok());
    assert!(offers.undone(&light[0].ticket, |()| Ok(())).is_err());
    assert!(offers.undone(&light[1].ticket, |()| Ok(())).is_ok());
}

#[test]
fn a_title_is_one_short_line_that_reads_as_it_is_written() {
    let said = Done::new(Did::FileKept, "photo\u{202e}gpj.\u{200b}exe\n second line");
    assert_eq!(said.title, "photogpj.exe second line");

    let long = Done::new(Did::FileKept, &"a".repeat(500));
    assert!(long.title.len() < 200);
}
