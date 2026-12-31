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
    let asked = Request::builder().uri("http://localhost/@media/diary/x");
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

fn a_photo(room: &Path, name: &str) -> PathBuf {
    let at = room.join(name);
    image::RgbImage::from_pixel(60, 40, image::Rgb([20, 90, 160]))
        .save(&at)
        .unwrap();
    at
}

/// What the window lets stay in the page as an address of Tisty's, as `entriesDrawn.ts` says it.
fn window_keeps(src: &str, framed: bool) -> bool {
    const PLAYS: &str = r"const PLAYS = /^\/@media\/[a-z0-9-]+\/[\w-]+$/;";
    const FRAMED: &str = r"const FRAMED = /^\/([a-z0-9-]+)\/@player\/[\w-]+$/;";
    for shape in [PLAYS, FRAMED] {
        assert!(
            include_str!("../../../../src/plugins/entriesDrawn.ts").contains(shape),
            "the window knows the address of a file by another shape: say it here too"
        );
    }
    let parts: Vec<_> = src.split('/').collect();
    let ["", first, second, ticket] = parts[..] else {
        return false;
    };
    let (segment, plugin) = match framed {
        true => (second, first),
        false => (first, second),
    };
    let named = |one: char| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '-';
    let drawn = |one: char| one.is_ascii_alphanumeric() || one == '_' || one == '-';
    segment == if framed { PLAYER } else { SEGMENT }
        && !plugin.is_empty()
        && plugin.chars().all(named)
        && !ticket.is_empty()
        && ticket.chars().all(drawn)
}

#[test]
fn a_photo_lent_to_a_plugin_is_kept_by_the_window_and_comes_whole_at_its_address() {
    let room = tempfile::tempdir().unwrap();
    let live = Live::default();
    assert!(live.open("diary", room.path().to_path_buf()));
    for nth in 0..64 {
        let at = a_photo(room.path(), &format!("lake-{nth:08x}.png"));
        let lent = lent_to(&live, "diary", at.clone(), room.path()).unwrap();
        assert_eq!((lent.wide, lent.tall), (Some(60), Some(40)));
        assert!(window_keeps(&lent.src, false), "{}", lent.src);

        let asked = Request::builder()
            .uri(format!(
                "{}{}",
                crate::plugins::running::frame::origin_at("diary"),
                lent.src
            ))
            .body(Vec::new())
            .unwrap();
        let reply = crate::plugins::running::frame::serve(
            &live,
            &crate::plugins::running::frame::Shelf::EMPTY,
            &asked,
        );

        assert_eq!(reply.status(), StatusCode::OK);
        assert_eq!(told(&reply, "content-type"), "image/png");
        assert_eq!(reply.body(), &std::fs::read(&at).unwrap());
    }
}

#[test]
fn a_sound_and_a_film_are_lent_in_a_frame_only_where_players_come_in_one() {
    let room = tempfile::tempdir().unwrap();
    let live = Live::default();
    assert!(live.open("diary", room.path().to_path_buf()));
    for name in ["song-0a1b2c3d.mp3", "walk-0a1b2c3d.mp4"] {
        let at = room.path().join(name);
        std::fs::write(&at, [7; 10]).unwrap();
        let lent = lent_to(&live, "diary", at, room.path()).unwrap();
        assert_eq!(lent.framed, Current.players_come_in_a_frame(), "{name}");
        assert!(window_keeps(&lent.src, lent.framed), "{name}");
    }
}

#[test]
fn a_photo_no_page_can_draw_is_lent_only_where_this_computer_draws_it() {
    let room = tempfile::tempdir().unwrap();
    let live = Live::default();
    assert!(live.open("diary", room.path().to_path_buf()));
    let at = room.path().join("lake-0a1b2c3d.HEIC");
    std::fs::write(&at, [7; 10]).unwrap();
    let lent = lent_to(&live, "diary", at, room.path());
    assert_eq!(lent.is_some(), drawn::draws_heic());
}

#[test]
fn a_player_may_load_its_file_and_run_nothing() {
    let from = "http://localhost/@played/Zk3_uQ-9";
    for (name, tag) in [
        ("walk-0a1b2c3d.mp4", "<video "),
        ("song-0a1b2c3d.mp3", "<audio "),
    ] {
        let (_room, shown) = of(name, 10);
        let page = shown.player(from).unwrap();
        let policy = told(&page, "content-security-policy");
        assert!(policy.starts_with("default-src 'none'; "), "{policy}");
        assert!(
            policy.contains(&format!("; media-src {from}; ")),
            "{policy}"
        );
        assert!(policy.ends_with("; sandbox allow-scripts"), "{policy}");
        assert!(!policy.contains("script-src"), "{policy}");
        assert_eq!(told(&page, "cache-control"), "no-store");
        assert!(!page.headers().contains_key("access-control-allow-origin"));
        let words = String::from_utf8(page.into_body()).unwrap();
        assert!(words.contains(tag) && !words.contains("<script"), "{words}");
    }
    let (_room, picture) = of("lake-0a1b2c3d.png", 10);
    assert!(picture.player(from).is_none());
}

#[test]
fn a_film_asked_for_whole_comes_whole_and_never_as_a_stretch() {
    let room = tempfile::tempdir().unwrap();
    let ask = |long: u64| {
        let at = room.path().join("walk-0a1b2c3d.mp4");
        std::fs::File::create(&at).unwrap().set_len(long).unwrap();
        Shown::new(at, room.path()).lent(&Request::new(Vec::new()))
    };
    let long = STRETCH + 1;

    let reply = ask(long).unwrap();

    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(reply.body().len() as u64, long);
    assert!(!reply.headers().contains_key("content-range"));
    assert!(ask(WHOLE_AT_MOST + 1).is_none());
}

#[test]
fn photos_wait_their_turn_and_those_to_convert_wait_apart() {
    let (_room, photo) = laid("lake-0a1b2c3d.jpg", b"");
    let (_other, drawn) = laid("lake-0a1b2c3d.HEIC", b"");
    let (_third, film) = of("walk-0a1b2c3d.mp4", 10);
    let waits = |file: &Shown, range| file.waits(&asked(range));

    assert!(std::ptr::eq(waits(&photo, None).unwrap(), &READING));
    assert!(std::ptr::eq(waits(&drawn, None).unwrap(), &DRAWING));
    assert!(std::ptr::eq(waits(&film, None).unwrap(), &READING));
    assert!(waits(&film, Some("bytes=0-")).is_none());
}
