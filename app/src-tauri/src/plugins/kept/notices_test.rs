use super::*;

#[test]
fn notices_turned_off_say_by_whom_and_where_to_turn_them_on() {
    let told = |quiet, shows| {
        lacking(quiet, || shows).map(|one| (one.why().word(), one.permission, one.ask))
    };
    assert_eq!(told(false, Shows::Yes), None);
    assert_eq!(
        told(false, Shows::Off),
        Some(("barred", NOTIFICATIONS, Ask::Settings))
    );
    assert_eq!(
        told(false, Shows::Unasked),
        Some(("barred", NOTIFICATIONS, Ask::Now))
    );
    assert_eq!(
        told(true, Shows::Yes),
        Some(("denied", NOTIFICATIONS, Ask::Settings))
    );
}

#[test]
fn only_a_system_never_asked_is_asked() {
    let asks = |quiet, shows| lacking(quiet, || shows).is_some_and(unasked);

    assert!(asks(false, Shows::Unasked));
    assert!(!asks(false, Shows::Off));
    assert!(!asks(false, Shows::Yes));
    assert!(!asks(true, Shows::Unasked));
}

#[test]
fn a_person_who_turned_them_off_in_tisty_keeps_the_system_from_being_asked() {
    lacking(true, || unreachable!("the system is not asked"));
}

fn told(plugin: &str, now: Instant, today: Date) -> Result<(), Refused> {
    noted(plugin, Leads::Plugin(None), now, today).map(|_| ())
}

#[test]
fn one_plugin_is_held_to_one_every_thirty_seconds_and_another_is_not_held_by_it() {
    let (now, today) = (Instant::now(), jiff::civil::date(2026, 12, 21));
    let late = now + APART;

    assert_eq!(told("apart-one", now, today), Ok(()));
    assert_eq!(
        told("apart-one", late - Duration::from_millis(1), today),
        Err(Refused::Busy)
    );
    assert_eq!(told("apart-two", now, today), Ok(()));
    assert_eq!(told("apart-one", late, today), Ok(()));
}

#[test]
fn a_plugin_past_its_share_of_the_day_waits_for_the_next() {
    let (mut at, today) = (Instant::now(), jiff::civil::date(2026, 12, 21));
    for _ in 0..MOST_A_DAY {
        assert_eq!(told("all-day", at, today), Ok(()));
        at += APART;
    }

    assert_eq!(told("all-day", at, today), Err(Refused::Full));
    assert_eq!(told("all-day", at, today.tomorrow().unwrap()), Ok(()));
}

#[test]
fn a_notice_that_was_not_shown_leaves_the_one_before_as_it_stood() {
    let (now, today) = (Instant::now(), jiff::civil::date(2026, 12, 21));
    let last = || LAST.lock().unwrap().get("not-shown").cloned();
    let open = |id: &str| Leads::Plugin(Some(Opens::Task(id.to_owned())));

    let (_, none) = noted("not-shown", open("a"), now, today).unwrap();
    unnoted("not-shown", none);
    assert_eq!(last(), None);

    noted("not-shown", open("a"), now, today).unwrap();
    let standing = last();
    let (_, before) = noted("not-shown", open("b"), now + APART, today).unwrap();
    unnoted("not-shown", before);
    assert_eq!(last(), standing);
    assert_eq!(standing.unwrap().leads, open("a"));
}

#[test]
fn the_heading_always_says_it_is_a_plugin_whatever_its_name() {
    for lang in ["en", "es", "fr"] {
        let said = heading(lang, "Tisty\u{202e}");
        assert!(
            said.contains("Tisty") && !said.contains('\u{202e}'),
            "{said}"
        );
        assert!(
            said.chars().count() > "«Tisty»".chars().count() + 5,
            "{said}"
        );
    }
}

fn link(id: &str) -> String {
    format!("tisty://notice?id={id}")
}

#[test]
fn an_address_names_a_plugin_only_by_the_id_of_the_last_notice_it_showed() {
    let now = Instant::now();
    let today = crate::today();
    let (first, _) = noted("told-of", Leads::Plugin(None), now, today).unwrap();
    assert_eq!(whose(&link(&first.to_string())).as_deref(), Some("told-of"));
    let (second, _) = noted("told-of", Leads::Plugin(None), now + APART, today).unwrap();
    assert_eq!(whose(&link(&first.to_string())), None);
    assert_eq!(
        whose(&link(&second.to_string())).as_deref(),
        Some("told-of")
    );
    for said in [
        link(&Ulid::generate().to_string()),
        link("told-of"),
        link(""),
        format!("tisty://task?id={second}"),
        format!("https://notice?id={second}"),
        second.to_string(),
    ] {
        assert_eq!(whose(&said), None, "{said}");
    }
}
