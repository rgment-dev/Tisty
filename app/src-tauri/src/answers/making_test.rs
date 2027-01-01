use tisty_core::docs::BODY_AT_MOST;

use super::*;

fn session() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let session = Session::at(paths).unwrap();
    (tmp, session)
}

fn at_the_top(seed: &str) -> Making<'_> {
    Making {
        id: ulid::Ulid::generate(),
        folder: None,
        page_of: None,
        seed,
    }
}

fn files(session: &Session) -> Vec<String> {
    let all = std::fs::read_dir(session.paths.docs()).unwrap();
    all.map(|one| one.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .collect()
}

#[test]
fn several_are_made_in_their_order_after_what_was_there_and_with_one_write() {
    let (_tmp, mut session) = session();
    made_with(&mut session, None, None, "# First\n").unwrap();
    let writes = session.writes();
    let all = [at_the_top("# Second\n"), at_the_top("# Third\n")];
    made_all(&mut session, &all).unwrap();
    assert_eq!(session.writes(), writes + 1);
    let mut kept: Vec<_> = session.state.docs.values().collect();
    kept.sort_by(|one, other| one.order.cmp(&other.order));
    let titles: Vec<_> = kept.iter().filter_map(|one| one.title.as_deref()).collect();
    assert_eq!(titles, ["First", "Second", "Third"]);
}

#[test]
fn with_one_that_cannot_be_written_none_is_made_and_no_file_stays() {
    let (_tmp, mut session) = session();
    let long = "a".repeat(BODY_AT_MOST as usize + 1);
    let all = [at_the_top("# Second\n"), at_the_top(&long)];
    assert!(made_all(&mut session, &all).is_err());
    assert!(session.state.docs.is_empty());
    assert!(files(&session).is_empty());
}
