use super::*;

fn stood(doc: &str, at: &str, act: Act) -> Stood {
    Stood {
        doc: doc.into(),
        at: at.into(),
        part: None,
        act,
    }
}

fn did(all: &[(&str, &str, Act)]) -> Did {
    let mut did = Did::default();
    for (doc, at, act) in all {
        did.more(Did::of(&stood(doc, at, *act), "Notes").unwrap());
    }
    did
}

fn one(did: Did) -> Alone {
    [(("one.example".to_owned(), "notes".to_owned()), did)].into()
}

#[test]
fn it_says_how_many_and_where_and_never_which() {
    let wrote = did(&[
        ("a", "secret.md", Act::Write),
        ("b", "secret.md", Act::Leave),
    ]);
    assert_eq!(
        wrote.said("en"),
        "Brought “Notes” up to date without asking you. Files changed: 1."
    );
    let both = did(&[("a", "one.md", Act::Weave), ("b", "two.md", Act::Write)]);
    assert!(
        both.said("en")
            .ends_with("Files changed: 2. Documents changed: 1.")
    );
    assert_eq!(Did::of(&stood("a", "one.md", Act::Note), "Notes"), None);
}

#[test]
fn what_could_not_be_told_yet_goes_in_the_next_one() {
    let mut telling = Telling::default();
    let wait = Duration::from_secs(30);
    let first = did(&[("a", "one.md", Act::Write)]);
    let held = telling.go(Some(one(first)), |_, _, _| Heard::Later(Some(wait)));
    assert_eq!(held, Some(wait));
    let mut told = Vec::new();
    let more = did(&[("b", "two.md", Act::Write), ("a", "one.md", Act::Write)]);
    let mut tells = |_: &str, _: &str, did: &Did| {
        told.push(did.files.len());
        Heard::Done
    };
    assert_eq!(telling.go(Some(one(more)), &mut tells), None);
    assert_eq!(telling.go(None, &mut tells), None);
    assert_eq!(told, [2]);
}

#[test]
fn what_waits_is_kept_until_its_time_and_let_go_once_the_person_wants_no_more_of_it() {
    let wait = Duration::from_secs(30);
    let holding = || {
        let mut telling = Telling::default();
        let first = did(&[("a", "one.md", Act::Write)]);
        telling.go(Some(one(first)), |_, _, _| Heard::Later(Some(wait)));
        telling
    };
    let told = |telling: &mut Telling, new| {
        let mut told = 0;
        telling.go(new, |_, _, _| {
            told += 1;
            Heard::Done
        });
        told
    };
    assert_eq!(told(&mut holding(), None), 1);
    assert_eq!(told(&mut holding(), Some(one(Did::default()))), 1);
    let mut silenced = holding();
    assert_eq!(told(&mut silenced, Some(Alone::new())), 0);
    assert_eq!(told(&mut silenced, None), 0);
}
