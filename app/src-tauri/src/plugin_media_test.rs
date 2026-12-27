use super::*;

fn laid(name: &str, bytes: &[u8]) -> (tempfile::TempDir, Shown) {
    let room = tempfile::tempdir().unwrap();
    let at = room.path().join(name);
    std::fs::write(&at, bytes).unwrap();
    let shown = Shown::new(at, room.path());
    (room, shown)
}

fn of(name: &str, bytes: usize) -> (tempfile::TempDir, Shown) {
    laid(name, &vec![7; bytes])
}

fn reply(shown: &Shown, range: Option<&str>) -> Response<Vec<u8>> {
    shown.clone().lent(&asked(range)).unwrap()
}

fn asked(range: Option<&str>) -> Request<Vec<u8>> {
    let asked = Request::builder().uri("http://localhost/diary/@media/x");
    range
        .into_iter()
        .fold(asked, |asked, said| asked.header(header::RANGE, said))
        .body(Vec::new())
        .unwrap()
}

fn told<'a>(reply: &'a Response<Vec<u8>>, name: &str) -> &'a str {
    reply.headers()[name].to_str().unwrap()
}

#[test]
fn a_player_gets_the_stretch_it_asks_for_and_no_page_may_read_it() {
    let (_room, at) = of("walk-0a1b2c3d.mp4", 10);
    let reply = reply(&at, Some("bytes=2-5"));
    assert_eq!(reply.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(told(&reply, "content-range"), "bytes 2-5/10");
    assert_eq!(told(&reply, "content-type"), "video/mp4");
    assert_eq!(reply.body().len(), 4);
    assert!(!reply.headers().contains_key("access-control-allow-origin"));
}

#[test]
fn a_long_film_comes_a_stretch_at_a_time() {
    let (_room, at) = of("walk-0a1b2c3d.webm", 3 * 1024 * 1024);
    let first = reply(&at, Some("bytes=0-"));
    assert_eq!(first.body().len() as u64, STRETCH);
    let last = reply(&at, Some("bytes=-100"));
    assert_eq!(
        told(&last, "content-range"),
        "bytes 3145628-3145727/3145728"
    );
}

#[test]
fn a_range_the_file_does_not_have_is_refused() {
    let (_room, at) = of("song-0a1b2c3d.mp3", 10);
    for range in ["bytes=10-", "bytes=5-2", "lines=1-2", "bytes=a-b"] {
        let said = reply(&at, Some(range));
        assert_eq!(said.status(), StatusCode::RANGE_NOT_SATISFIABLE, "{range}");
    }
    let whole = reply(&at, None);
    assert_eq!((whole.status(), whole.body().len()), (StatusCode::OK, 10));
}

#[test]
fn a_picture_goes_whole_and_still_with_no_leave_to_read_it() {
    let (_room, at) = laid("lake-0a1b2c3d.svg", b"<svg/>");
    let reply = reply(&at, None);
    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(reply.body(), b"<svg/>");
    assert_eq!(told(&reply, "content-type"), "image/svg+xml");
    assert_eq!(told(&reply, "content-security-policy"), STILL);
    assert_eq!(told(&reply, "x-content-type-options"), "nosniff");
    assert!(!reply.headers().contains_key("access-control-allow-origin"));
}

#[test]
fn what_is_neither_shown_nor_played_is_not_lent() {
    let (_room, at) = of("notes-0a1b2c3d.pdf", 10);
    assert!(at.lent(&asked(None)).is_none());
}

#[test]
fn nothing_that_is_lent_stays_in_the_engine() {
    let (_room, film) = of("walk-0a1b2c3d.mp4", 10);
    let (_other, picture) = laid("lake-0a1b2c3d.svg", b"<svg/>");
    for (shown, range) in [(&film, None), (&film, Some("bytes=2-5")), (&picture, None)] {
        let said = reply(shown, range);
        let kept: Vec<_> = said.headers().get_all("cache-control").iter().collect();
        assert_eq!(kept, ["no-store"], "{range:?}");
    }
}

#[test]
fn a_refused_range_does_not_stay_in_the_engine_either() {
    let (_room, film) = of("walk-0a1b2c3d.mp4", 10);
    let said = reply(&film, Some("bytes=10-"));
    assert_eq!(said.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    let kept: Vec<_> = said.headers().get_all("cache-control").iter().collect();
    assert_eq!(kept, ["no-store"]);
}

#[test]
fn a_file_the_system_let_go_of_is_not_read() {
    for name in ["walk-0a1b2c3d.mp4", "lake-0a1b2c3d.png"] {
        let (room, shown) = of(name, 10);
        let away = room.path().join(format!(".{name}.icloud"));
        std::fs::write(&away, "").unwrap();
        assert!(shown.clone().lent(&asked(None)).is_none(), "{name}");
        std::fs::remove_file(&away).unwrap();
        assert!(shown.lent(&asked(None)).is_some(), "{name}");
    }
}
