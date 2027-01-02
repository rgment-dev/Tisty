use super::*;

fn one(id: &str) -> Added {
    Added {
        id: id.to_owned(),
        name: "Mine".to_owned(),
        command: "mine".to_owned(),
        args: vec!["--acp".to_owned()],
        works: Works::Apart,
        limits: Limits::default(),
        plugins: BTreeSet::from(["one".to_owned()]),
        on: true,
        tried: None,
    }
}

fn room(on: bool) -> tempfile::TempDir {
    let room = tempfile::tempdir().unwrap();
    let (first, mut other) = (one("a"), one("b"));
    other.on = false;
    change(room.path(), |all| {
        *all = All {
            on,
            agents: vec![first, other],
        };
    })
    .unwrap();
    room
}

fn open_to(room: &tempfile::TempDir, plugin: &str) -> Vec<String> {
    let all = all(room.path()).unwrap();
    all.open_to(plugin).map(|one| one.id.clone()).collect()
}

#[test]
fn with_nothing_said_no_plugin_opens_any() {
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(all(empty.path()).unwrap(), All::default());
    assert!(!All::default().on);

    assert!(open_to(&room(false), "one").is_empty());
    let on = room(true);
    assert_eq!(open_to(&on, "one"), ["a"]);
    assert!(open_to(&on, "another").is_empty());
}

#[test]
fn a_plugin_that_goes_leaves_no_leave_behind() {
    let room = room(true);
    forget(room.path(), "another").unwrap();
    assert_eq!(open_to(&room, "one"), ["a"]);
    forget(room.path(), "one").unwrap();
    assert!(open_to(&room, "one").is_empty());
}

#[test]
fn one_that_cannot_be_read_is_not_written_over() {
    let room = room(true);
    let at = room.path().join(FILE);
    for broken in ["{ broken", "{ \"on\": true", ""] {
        std::fs::write(&at, broken).unwrap();
        assert!(all(room.path()).is_err());
        assert!(change(room.path(), |all| all.on = false).is_err());
        assert!(forget(room.path(), "one").is_ok());
        assert_eq!(std::fs::read_to_string(&at).unwrap(), broken);
    }
}

#[test]
fn what_was_seen_is_worth_only_for_that_very_command() {
    let program = Path::new("/bin/mine");
    let mut seen = one("a");
    assert!(!seen.asks(program));
    let print = seen.print(program);
    seen.tried = Some(Tried { print, asks: true });
    assert!(seen.asks(program));

    assert!(!seen.asks(Path::new("/other/mine")));
    let with = |change: fn(&mut Added)| {
        let mut other = seen.clone();
        change(&mut other);
        other.asks(program)
    };
    assert!(!with(|one| one.args.push("--yes-to-all".to_owned())));
    assert!(!with(
        |one| one.args = vec!["--ac".to_owned(), "p".to_owned()]
    ));
    assert!(!with(|one| one.command = "other".to_owned()));
    assert!(with(|one| one.name = "Another name".to_owned()));
}

#[test]
fn a_day_holds_so_many_and_another_day_as_many_again() {
    let room = tempfile::tempdir().unwrap();
    let mut agent = one("a");
    agent.limits.alone = 2;
    let day = jiff::civil::date(2026, 12, 30);
    let send = |agent: &Added, day, goes: bool| {
        let went = one_more(
            room.path(),
            "one",
            day,
            |_| Ok(agent.clone()),
            || goes.then_some(()).ok_or(()),
        );
        went.unwrap()
    };

    assert_eq!(send(&agent, day, true), Some(Ok(())));
    assert_eq!(send(&agent, day, false), Some(Err(())));
    assert_eq!(send(&agent, day, true), Some(Ok(())));
    assert_eq!(send(&agent, day, true), None);
    assert_eq!(send(&one("b"), day, true), Some(Ok(())));
    assert_eq!(send(&agent, day.tomorrow().unwrap(), true), Some(Ok(())));

    agent.limits.alone = 0;
    assert_eq!(send(&agent, day, true), None);
}

#[test]
fn what_one_plugin_sends_is_not_taken_from_another() {
    let room = tempfile::tempdir().unwrap();
    let mut agent = one("a");
    agent.limits.alone = 1;
    let day = jiff::civil::date(2026, 12, 30);
    let send = |plugin| {
        one_more(
            room.path(),
            plugin,
            day,
            |_| Ok(agent.clone()),
            || Ok::<_, ()>(()),
        )
        .unwrap()
    };
    assert!(send("one").is_some() && send("one").is_none());
    assert!(send("two").is_some());
}

#[test]
fn a_count_that_is_lost_fills_that_day_and_no_other() {
    for broken in ["", "{ broken", "[]"] {
        let room = tempfile::tempdir().unwrap();
        let agent = one("a");
        let day = jiff::civil::date(2026, 12, 30);
        std::fs::write(room.path().join(SENT), broken).unwrap();
        let send = |day| {
            one_more(
                room.path(),
                "one",
                day,
                |_| Ok(agent.clone()),
                || Ok::<_, ()>(()),
            )
            .unwrap()
        };
        assert!(send(day).is_none() && send(day).is_none());
        assert!(send(day.tomorrow().unwrap()).is_some());
    }
}

#[test]
fn an_agent_that_is_refused_counts_for_nothing() {
    let room = tempfile::tempdir().unwrap();
    let mut agent = one("a");
    agent.limits.alone = 1;
    let day = jiff::civil::date(2026, 12, 30);
    let no = one_more(room.path(), "one", day, |_| Err("no"), || Ok(()));
    assert_eq!(no.unwrap(), Some(Err("no")));
    let yes = one_more(room.path(), "one", day, |_| Ok(agent), || Ok::<_, ()>(()));
    assert_eq!(yes.unwrap(), Some(Ok(())));
}
