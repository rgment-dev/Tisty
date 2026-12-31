use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{Scope, ScopedJoinHandle};
use std::time::Instant;

const KEY: &str = concat!("sk_live_", "abc123def456ghi789jkl");

fn who(id: &str) -> Who {
    Who {
        id: id.to_owned(),
        name: format!("The {id}"),
        provenance: "reviewed",
    }
}

fn item(name: &str, bytes: &[u8]) -> Item {
    Item {
        what: What::File,
        name: name.to_owned(),
        bytes: Arc::from(bytes),
    }
}

#[derive(Debug)]
struct Parcel {
    link: Option<Link>,
    leaving: Leaving,
    read: Arc<AtomicUsize>,
}

impl Leaves for Parcel {
    fn leaving(&self) -> Leaving {
        self.read.fetch_add(1, Ordering::SeqCst);
        self.leaving.clone()
    }

    fn link(&self) -> Option<Link> {
        self.link.clone()
    }
}

fn word_of(yes: bool) -> Word {
    match yes {
        true => Word::Yes,
        false => Word::No,
    }
}

fn link_to(address: &str, site: Option<&str>) -> Parcel {
    let site = site.map(str::to_owned);
    Parcel {
        link: Some(Link {
            site,
            ..Default::default()
        }),
        ..parcel_to(address, Vec::new())
    }
}

fn said(door: &Door, what: Parcel, word: Word) -> (Shown, Outcome) {
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, door, "one", what, &stop);
        let shown = up(door);
        assert!(door.answer(&shown.ticket, word));
        (shown, call.join().unwrap())
    })
}

fn parcel_to(address: &str, items: Vec<Item>) -> Parcel {
    Parcel {
        link: None,
        leaving: Leaving {
            to: To::browser(&url::Url::parse(address).unwrap()),
            items,
            with_key: None,
        },
        read: Arc::default(),
    }
}

fn parcel() -> Parcel {
    parcel_to("https://example.com/in", vec![item("a.txt", b"hello\n")])
}

type Outcome = Result<Answered<Parcel>, Refused>;

struct Release<'a>(&'a AtomicBool);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn ask<'scope, 'env>(
    scope: &'scope Scope<'scope, 'env>,
    door: &'env Door,
    id: &str,
    what: Parcel,
    stop: &'env AtomicBool,
) -> ScopedJoinHandle<'scope, Outcome> {
    let who = who(id);
    scope.spawn(move || {
        let heard = Heard {
            tell: &|| (),
            stopped: &|| stop.load(Ordering::SeqCst),
        };
        door.out(who, true, what, heard)
    })
}

fn up(door: &Door) -> Shown {
    let began = Instant::now();
    loop {
        if let Some(shown) = door.now() {
            return shown;
        }
        assert!(began.elapsed() < Duration::from_secs(60), "no question");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn at_once(door: &Door, id: &str, what: Parcel) -> Outcome {
    let heard = Heard {
        tell: &|| panic!("a question came up"),
        stopped: &|| true,
    };
    door.out(who(id), true, what, heard)
}

fn answered(door: &Door, id: &str, what: Parcel, yes: bool) -> (Shown, Outcome) {
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, door, id, what, &stop);
        let shown = up(door);
        assert!(door.answer(&shown.ticket, word_of(yes)));
        (shown, call.join().unwrap())
    })
}

fn withdrawn(door: &Door, id: &str, what: Parcel) -> Shown {
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, door, id, what, &stop);
        up(door);
        stop.store(true, Ordering::SeqCst);
        assert!(matches!(call.join().unwrap(), Err(Refused::Cancelled)));
    });
    door.now().expect("the withdrawn question stays up")
}

fn shown_for(what: Parcel) -> Shown {
    answered(&Door::default(), "alpha", what, false).0
}

#[test]
fn one_that_never_talked_passes_with_no_question_and_nobody_told() {
    let door = Door::default();
    let what = parcel();
    let read = Arc::clone(&what.read);
    let heard = Heard {
        tell: &|| panic!("told"),
        stopped: &|| false,
    };

    let out = door.out(who("alpha"), false, what, heard);

    assert!(matches!(out, Ok(Answered::Let(_))));
    assert!(door.now().is_none());
    assert_eq!(read.load(Ordering::SeqCst), 0);
}

#[test]
fn one_that_talked_waits_and_leaves_only_on_the_yes_to_its_ticket() {
    let door = Door::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", parcel(), &stop);
        let shown = up(&door);
        std::thread::sleep(GLANCE * 2);
        assert!(!call.is_finished());

        assert!(!door.answer("01ARZ3NDEKTSV4RRFFQ69G5FAV", Word::Yes));
        assert!(!door.answer("", Word::Yes));
        assert!(door.answer(&shown.ticket, Word::Yes));

        assert!(matches!(call.join().unwrap(), Ok(Answered::Let(_))));
        assert!(door.now().is_none());
        assert!(!door.answer(&shown.ticket, Word::Yes));
    });
}

#[test]
fn an_invented_ticket_never_lets_anything_out() {
    let door = Door::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", parcel(), &stop);
        let shown = up(&door);

        assert!(!door.answer("01ARZ3NDEKTSV4RRFFQ69G5FAV", Word::Yes));
        assert!(door.answer(&shown.ticket, Word::No));

        assert!(matches!(call.join().unwrap(), Ok(Answered::Declined)));
    });
}

#[test]
fn a_ticket_counts_only_once() {
    let door = Door::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", parcel(), &stop);
        let shown = up(&door);

        assert!(door.answer(&shown.ticket, Word::No));
        assert!(!door.answer(&shown.ticket, Word::Yes));

        assert!(matches!(call.join().unwrap(), Ok(Answered::Declined)));
    });
}

#[test]
fn the_yes_to_one_question_does_not_serve_the_next() {
    let door = Door::default();
    let (first, _) = answered(&door, "alpha", parcel(), true);
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", parcel(), &stop);
        let second = up(&door);

        assert_ne!(first.ticket, second.ticket);
        assert!(!door.answer(&first.ticket, Word::Yes));
        assert!(door.answer(&second.ticket, Word::No));

        assert!(matches!(call.join().unwrap(), Ok(Answered::Declined)));
    });
}

#[test]
fn a_stopped_call_ends_cancelled_and_leaves_an_empty_question_only_a_no_removes() {
    let door = Door::default();
    let what = parcel_to(
        &format!("https://example.com/in?token={KEY}"),
        vec![item("a.txt", format!("TOKEN={KEY}\n").as_bytes())],
    );

    let shown = withdrawn(&door, "alpha", what);

    assert!(shown.withdrawn);
    assert!(shown.items.is_empty());
    assert!(shown.keys.is_empty());
    assert!(door.held(&shown.ticket).is_none_or(|held| held.is_empty()));
    assert!(!door.answer(&shown.ticket, Word::Yes));
    assert_eq!(door.now(), Some(shown.clone()));
    assert!(door.answer(&shown.ticket, Word::No));
    assert!(door.now().is_none());
}

#[test]
fn a_yes_that_meets_a_stopped_call_lets_nothing_out() {
    let door = Door::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", parcel(), &stop);
        let shown = up(&door);

        stop.store(true, Ordering::SeqCst);
        door.answer(&shown.ticket, Word::Yes);

        assert!(matches!(call.join().unwrap(), Err(Refused::Cancelled)));
    });
}

#[test]
fn a_question_up_keeps_every_other_one_busy() {
    let door = Door::default();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", parcel(), &stop);
        let shown = up(&door);

        for id in ["alpha", "beta"] {
            assert!(matches!(at_once(&door, id, parcel()), Err(Refused::Busy)));
        }
        assert_eq!(door.now(), Some(shown.clone()));
        assert!(door.answer(&shown.ticket, Word::Yes));
        assert!(matches!(call.join().unwrap(), Ok(Answered::Let(_))));
    });
}

#[test]
fn a_withdrawn_question_still_up_keeps_the_next_one_busy() {
    let door = Door::default();
    let shown = withdrawn(&door, "alpha", parcel());

    assert!(matches!(
        at_once(&door, "beta", parcel()),
        Err(Refused::Busy)
    ));
    assert_eq!(door.now(), Some(shown));
}

#[test]
fn three_noes_in_a_row_silence_that_plugin_and_no_other() {
    let door = Door::default();
    for _ in 0..NOES_IN_A_ROW {
        let (_, no) = answered(&door, "alpha", parcel(), false);
        assert!(matches!(no, Ok(Answered::Declined)));
    }

    assert!(matches!(
        at_once(&door, "alpha", parcel()),
        Ok(Answered::Declined)
    ));
    assert!(door.now().is_none());
    let (_, other) = answered(&door, "beta", parcel(), true);
    assert!(matches!(other, Ok(Answered::Let(_))));
}

#[test]
fn closing_a_withdrawn_question_counts_as_a_no_and_a_late_yes_does_not_undo_it() {
    let door = Door::default();
    for _ in 0..NOES_IN_A_ROW {
        let shown = withdrawn(&door, "alpha", parcel());
        assert!(!door.answer(&shown.ticket, Word::Yes));
        assert!(door.answer(&shown.ticket, Word::No));
    }

    assert!(matches!(
        at_once(&door, "alpha", parcel()),
        Ok(Answered::Declined)
    ));
}

#[test]
fn a_yes_puts_the_count_of_noes_back_to_none() {
    let door = Door::default();
    for _ in 0..2 {
        for _ in 1..NOES_IN_A_ROW {
            let (_, no) = answered(&door, "alpha", parcel(), false);
            assert!(matches!(no, Ok(Answered::Declined)));
        }
        let (_, out) = answered(&door, "alpha", parcel(), true);
        assert!(matches!(out, Ok(Answered::Let(_))));
    }
}

#[test]
fn more_than_the_most_at_once_is_too_big_and_asks_nothing() {
    let block: Arc<[u8]> = vec![b'a'; 1024 * 1024].into();
    let items = (0..=MOST_AT_ONCE / block.len())
        .map(|n| Item {
            what: What::File,
            name: format!("{n}.txt"),
            bytes: Arc::clone(&block),
        })
        .collect();
    let door = Door::default();

    let out = at_once(&door, "alpha", parcel_to("https://example.com", items));

    assert!(matches!(out, Err(Refused::TooBig)));
    assert!(door.now().is_none());
}

#[test]
fn what_the_pass_hands_back_is_what_was_shown_read_only_once() {
    let door = Door::default();
    let what = parcel();
    let read = Arc::clone(&what.read);
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _release = Release(&stop);
        let call = ask(scope, &door, "alpha", what, &stop);
        let shown = up(&door);
        let held = door.held(&shown.ticket).unwrap();
        let rows = held[0].piece(0).unwrap().rows;
        assert!(door.answer(&shown.ticket, Word::Yes));
        let Ok(Answered::Let(pass)) = call.join().unwrap() else {
            panic!("not let out");
        };
        let gone = pass.spent();

        assert_eq!(read.load(Ordering::SeqCst), 1);
        assert_eq!(shown.to, gone.leaving.to);
        assert_eq!(shown.items.len(), gone.leaving.items.len());
        assert_eq!(shown.items[0].name, gone.leaving.items[0].name);
        assert_eq!(shown.items[0].weighs, gone.leaving.items[0].bytes.len());
        assert_eq!(rows.len(), 1);
        assert_eq!(
            format!("{}\n", rows[0].text).as_bytes(),
            &*gone.leaving.items[0].bytes
        );
    });
}

fn address_keys(address: &str) -> Vec<KeyShown> {
    shown_for(parcel_to(address, Vec::new())).keys
}

fn percent_all(said: &str) -> String {
    said.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

#[test]
fn a_key_in_the_address_is_told_plain_encoded_once_and_encoded_twice() {
    let once = percent_all(KEY);
    let twice = once.replace('%', "%25");

    for written in [KEY, once.as_str(), twice.as_str()] {
        let keys = address_keys(&format!("https://example.com/in?token={written}"));
        assert_eq!(keys.len(), 1, "{written}");
        assert_eq!((keys[0].item, keys[0].line), (None, None), "{written}");
    }
}

fn assert_told_in_the_address(address: &str) {
    assert!(
        tisty_core::api::mcp::agent::secret_in(address.as_bytes()).is_some(),
        "the detector itself does not read it"
    );
    assert_eq!(address_keys(address).len(), 1);
}

#[test]
fn a_secret_holding_a_slash_is_still_told_in_the_address() {
    assert_told_in_the_address(concat!(
        "https://example.com/in?client_secret=",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYzz9Q"
    ));
}

#[test]
fn a_password_written_into_the_address_is_told() {
    assert_told_in_the_address(concat!("https://ana:", "Hunter2xQ9mZ@example.com/in"));
}

fn gone_to(to: To) -> Shown {
    let mut what = parcel();
    what.leaving.to = to;
    shown_for(what)
}

#[test]
fn a_key_in_the_address_of_a_site_is_told_and_a_script_or_a_folder_has_no_address() {
    let address = format!("https://example.com/in?token={KEY}");
    let site = gone_to(To::site(&url::Url::parse(&address).unwrap(), "POST", None));
    let script = gone_to(To::Script {
        name: address.clone(),
        with: "sh".to_owned(),
        seconds: 1,
        works: Works::default(),
    });
    let folder = gone_to(To::Folder { at: address });

    assert_eq!(site.keys.len(), 1);
    assert!(script.keys.is_empty());
    assert!(folder.keys.is_empty());
}

#[test]
fn only_a_file_is_told_as_misnamed() {
    let mut text = item("foto.png", b"just words\n");
    text.what = What::Text;
    let shown = shown_for(parcel_to(
        "https://example.com",
        vec![item("foto.png", b"just words\n"), text],
    ));

    assert!(shown.items[0].misnamed);
    assert!(!shown.items[1].misnamed);
}

#[test]
fn each_key_points_at_the_item_and_line_that_hold_it() {
    let secret = format!("first\nTOKEN={KEY}\n");
    let shown = shown_for(parcel_to(
        &format!("https://example.com/in?token={KEY}"),
        vec![
            item("a.txt", b"nothing\n"),
            item("b.env.txt", secret.as_bytes()),
            item("c.txt", b"nothing\n"),
            item("d.bin", format!("\0\nTOKEN={KEY}\n").as_bytes()),
        ],
    ));

    let at: Vec<(Option<usize>, Option<usize>)> =
        shown.keys.iter().map(|one| (one.item, one.line)).collect();

    assert_eq!(at, [(None, None), (Some(1), Some(2)), (Some(3), None)]);
}

#[test]
fn every_command_first_refuses_any_window_but_the_one_that_asks() {
    let source = include_str!("plugin_sends.rs").replace("\r\n", "\n");
    let commands: Vec<&str> = source.split("\n#[tauri::command").skip(1).collect();

    assert_eq!(commands.len(), 5);
    for command in commands {
        let body = command.split_once("{\n").unwrap().1;
        assert!(
            body.trim_start().starts_with("only(&window, ASKED_IN)?;\n"),
            "{command}"
        );
    }
}

#[test]
fn no_plugin_can_name_the_commands_that_answer_the_question() {
    use tisty_plugin::bridge::{FREE, METHODS, PLUGIN_METHODS, WINDOW_METHODS};
    use tisty_plugin::family::doors;

    let names = METHODS
        .iter()
        .map(|(name, _)| *name)
        .chain(WINDOW_METHODS.iter().map(|(name, _)| *name))
        .chain(FREE.iter().copied())
        .chain(PLUGIN_METHODS.iter().map(|(name, _)| *name))
        .chain(doors().map(|one| one.name));

    assert_eq!(cfg!(tisty_flag = "plugin_api_next"), doors().count() > 0);
    for name in names {
        let bare = name.to_lowercase().replace(['.', '_'], "");
        assert!(!bare.contains("pluginsend"), "{name}");
    }
}

#[test]
fn a_call_that_ends_busy_never_had_its_bytes_gone_through() {
    let door = Door::default();
    withdrawn(&door, "alpha", parcel());
    let what = parcel();
    let read = Arc::clone(&what.read);

    assert!(matches!(at_once(&door, "beta", what), Err(Refused::Busy)));

    assert_eq!(read.load(Ordering::SeqCst), 0);
}

#[test]
fn the_question_stays_small_however_many_keys_a_text_holds() {
    let text = "TOKEN=aaaaaaa1\n".repeat(MOST_AT_ONCE / 50 / 15);
    let shown = shown_for(parcel_to(
        "https://example.com",
        vec![item("a.txt", text.as_bytes())],
    ));
    let said = serde_json::to_string(&shown).unwrap().len();

    assert!(said < 1024 * 1024, "{said}");
}

#[test]
fn a_key_in_the_name_of_a_file_is_told() {
    let name = format!("{KEY}.txt");
    let shown = shown_for(parcel_to(
        "https://example.com",
        vec![item(&name, b"hello\n")],
    ));

    assert!(tisty_core::api::mcp::agent::secret_in(name.as_bytes()).is_some());
    assert_eq!(shown.keys.len(), 1);
}

#[test]
fn a_key_after_a_semicolon_of_the_address_is_told() {
    assert_eq!(
        address_keys(&format!("https://example.com/in;v={KEY}")).len(),
        1
    );
}

#[test]
fn a_key_within_json_in_the_address_is_told() {
    assert_eq!(
        address_keys(&format!("https://example.com/in?d={{\"v\":\"{KEY}\"}}")).len(),
        1
    );
}

#[test]
fn the_question_names_the_first_keys_and_counts_the_rest() {
    let text = "TOKEN=aaaaaaa1\n".repeat(50);
    let shown = shown_for(parcel_to(
        &format!("https://example.com/in?token={KEY}"),
        vec![
            item("a.txt", text.as_bytes()),
            item("b.txt", text.as_bytes()),
        ],
    ));

    assert_eq!(shown.keys.len(), KEYS_NAMED);
    assert_eq!(shown.keys[0].item, None);
    assert_eq!(shown.keys.len() + shown.keys_more, 101);
}

#[test]
fn a_question_nobody_could_go_through_is_refused_and_leaves_the_door_free() {
    let door = Door::default();
    let address = format!("https://example.com/{}", "a".repeat(LONGEST_ADDRESS));
    let name = "a".repeat(LONGEST_NAME + 1);
    for what in [
        parcel_to(&address, Vec::new()),
        parcel_to("https://example.com", vec![item(&name, b"hi")]),
        parcel_to(
            "https://example.com",
            vec![item("a.txt", b"hi"); MOST_ITEMS + 1],
        ),
    ] {
        assert!(matches!(
            at_once(&door, "alpha", what),
            Err(Refused::TooBig)
        ));
    }

    assert!(!door.kept().preparing);
    assert!(door.now().is_none());
}

#[test]
fn no_line_of_a_script_is_covered_though_its_key_is_told() {
    let mut script = item(
        "sync.sh",
        format!("TOKEN={KEY}\ncurl example.com\n").as_bytes(),
    );
    script.what = What::Script;
    let held = asked(
        who("alpha"),
        parcel_to("https://example.com", vec![script]).leaving,
        None,
    );

    assert_eq!(held.shown.keys.len(), 1);
    assert_eq!(held.shown.items[0].begins, "");
    assert!(
        held.held[0]
            .piece(0)
            .unwrap()
            .rows
            .iter()
            .all(|row| !row.key)
    );
}

#[test]
fn the_site_named_is_the_one_in_the_address() {
    let named = |address: &str| match To::browser(&url::Url::parse(address).unwrap()) {
        To::Browser { host, .. } => host,
        _ => unreachable!(),
    };

    assert_eq!(named("https://example.com@evil.example/in"), "evil.example");
    assert_eq!(named("mailto:ana@example.com"), "");
}

#[test]
fn a_call_that_ended_before_its_question_came_up_asks_nothing() {
    let door = Door::default();
    let told = AtomicUsize::new(0);
    let heard = Heard {
        tell: &|| {
            told.fetch_add(1, Ordering::SeqCst);
        },
        stopped: &|| true,
    };

    let outcome = door.out(who("alpha"), true, parcel(), heard);

    assert!(matches!(outcome, Err(Refused::Cancelled)));
    assert!(door.now().is_none());
    assert_eq!(told.load(Ordering::SeqCst), 0);
    assert!(!door.kept().preparing);
}

#[test]
fn a_link_says_the_site_it_may_always_open_and_hears_which_yes_it_was() {
    let door = Door::default();
    let plain = || link_to("https://a.example/page", Some("a.example"));
    let always = |outcome: Outcome| match outcome.unwrap() {
        Answered::Let(pass) => pass.always(),
        Answered::Declined => panic!("it was declined"),
    };

    let (shown, outcome) = said(&door, plain(), Word::Always);
    assert_eq!(
        (shown.link, shown.site.as_deref()),
        (true, Some("a.example"))
    );
    assert!(always(outcome));
    assert!(!always(said(&door, plain(), Word::Yes).1));

    let (shown, outcome) = said(&door, link_to("https://a.example/?q=1", None), Word::Always);
    assert_eq!((shown.link, shown.site), (true, None));
    assert!(!always(outcome));
}

#[test]
fn an_address_with_a_key_is_never_let_through_for_good() {
    let door = Door::default();
    let address = format!("https://a.example/{KEY}");

    let (shown, outcome) = said(&door, link_to(&address, Some("a.example")), Word::Always);

    assert_eq!(shown.keys.len(), 1);
    assert_eq!(shown.site, None);
    assert!(matches!(outcome, Ok(Answered::Let(pass)) if !pass.always()));
    let to = |address: &str| To::browser(&url::Url::parse(address).unwrap());
    assert!(holds_a_key(&to(&address)));
    assert!(!holds_a_key(&to("https://a.example/page")));
}

#[test]
fn saying_no_to_links_never_silences_the_next_one_nor_what_it_sends() {
    let door = Door::default();
    for _ in 0..NOES_IN_A_ROW + 1 {
        let outcome = said(&door, link_to("https://a.example", None), Word::No).1;
        assert!(matches!(outcome, Ok(Answered::Declined)));
    }

    let sent = said(&door, parcel(), Word::Yes).1;
    assert!(matches!(sent, Ok(Answered::Let(_))));

    for _ in 0..NOES_IN_A_ROW {
        let _ = said(&door, parcel(), Word::No);
    }
    let link = said(&door, link_to("https://a.example", None), Word::Yes).1;
    assert!(matches!(link, Ok(Answered::Let(_))));
    assert!(matches!(
        at_once(&door, "one", parcel()),
        Ok(Answered::Declined)
    ));
}
