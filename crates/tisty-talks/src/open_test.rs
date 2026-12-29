use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde_json::{Value, json};

use super::*;
use crate::agents::Way;
use crate::pieces::{By, Kind};

const PLAYING: &str = "open::tests::playing_an_agent";
const PART: &str = "TISTY_TALKS_PART";
const LONG: Duration = Duration::from_secs(30);

const WAY: Way = Way {
    client: "a-test",
    program: "",
    args: &["--exact", PLAYING, "--ignored", "--nocapture"],
    named: &[],
    asks: None,
};

struct Told(Arc<AtomicBool>);

impl Leash for Told {}

impl Drop for Told {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

struct Trial {
    open: Open,
    let_go: Arc<AtomicBool>,
    turns: Arc<AtomicUsize>,
    _room: tempfile::TempDir,
}

fn trial(part: &'static str, errand: fn(&Path) -> Errand, patience: Patience) -> Trial {
    let room = tempfile::tempdir().unwrap();
    let let_go = Arc::new(AtomicBool::new(false));
    let turns = Arc::new(AtomicUsize::new(0));
    let opening = Opening {
        way: &WAY,
        program: std::env::current_exe().unwrap(),
        room: room.path().to_path_buf(),
        errand: errand(room.path()),
        patience,
    };
    let leash = Arc::clone(&let_go);
    let begin = |mut command: Command| {
        let child = command.env(PART, part).spawn()?;
        let leash = Box::new(Told(Arc::clone(&leash)));
        Ok(Held { child, leash })
    };
    let counted = Arc::clone(&turns);
    let tell = Box::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    Trial {
        open: Open::begin(opening, &begin, tell).unwrap(),
        let_go,
        turns,
        _room: room,
    }
}

fn talk(room: &Path) -> Errand {
    Errand::Talk {
        folder: room.to_path_buf(),
        resume: None,
        cut: false,
    }
}

fn quick() -> Patience {
    Patience {
        begins: LONG,
        stops: Duration::from_millis(200),
        says_goodbye: Duration::from_millis(200),
        obeys: LONG,
        leaves: Duration::from_millis(300),
    }
}

fn until(open: &Open, ready: impl Fn(&Talk) -> bool) {
    let began = Instant::now();
    while !open.read(&ready) {
        assert!(began.elapsed() < LONG, "still {:?}", open.read(Talk::state));
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
#[ignore = "an agent the other tests start, in a process of its own"]
fn playing_an_agent() {
    let Ok(part) = std::env::var(PART) else {
        return;
    };
    let say = |said: Value| {
        let mut out = std::io::stdout().lock();
        writeln!(out, "{said}").unwrap();
        out.flush().unwrap();
    };
    eprintln!("{}", "a word for nobody ".repeat(20_000));
    for line in std::io::stdin().lines() {
        let Ok(asked) = line.map(|line| serde_json::from_str::<Value>(&line).unwrap()) else {
            break;
        };
        let answer =
            |result: Value| say(json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result }));
        match (asked["method"].as_str().unwrap_or_default(), &*part) {
            ("initialize", "silent") => {}
            ("initialize", "too deep") => {
                let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
                let mut out = std::io::stdout().lock();
                writeln!(out, r#"{{"jsonrpc":"2.0","id":1,"result":{deep}}}"#).unwrap();
            }
            ("initialize", "endless") => {
                let mut out = std::io::stdout().lock();
                let much = vec![b'x'; 1 << 20];
                while out.write_all(&much).is_ok() {}
                return;
            }
            ("initialize", _) => answer(json!({ "protocolVersion": 1,
                "agentCapabilities": { "sessionCapabilities": { "close": {} } } })),
            ("session/new", "refuses and leaves") => {
                say(json!({ "jsonrpc": "2.0", "id": asked["id"], "error": { "code": -32000 } }));
                std::process::exit(3);
            }
            ("session/new", _) => answer(json!({ "sessionId": "s1" })),
            ("session/prompt", "stubborn") => {}
            ("session/prompt", _) => {
                for word in ["one ", "two ", "three"] {
                    say(
                        json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "s1",
                        "update": { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": word } } } }),
                    );
                }
                answer(json!({ "stopReason": "end_turn" }));
            }
            ("session/close", "stubborn") => {}
            ("session/close", _) => answer(json!({})),
            _ => {}
        }
    }
    if part == "stubborn" || part == "silent" {
        std::thread::sleep(LONG);
    }
}

#[test]
fn what_it_says_is_all_there_with_nobody_watching() {
    let one = trial("polite", talk, quick());
    until(&one.open, |talk| talk.state() == State::Resting);

    one.open
        .with(|talk| talk.say(By::Person, "hello", &[]))
        .unwrap();
    until(&one.open, |talk| talk.state() == State::Resting);

    let said = |talk: &Talk| talk.log().pieces().last().map(|last| last.kind.clone());
    assert_eq!(
        one.open.read(said),
        Some(Kind::Said("one two three".into()))
    );
    assert!(one.turns.load(Ordering::SeqCst) > 3);
}

#[test]
fn a_polite_agent_leaves_before_it_is_made_to() {
    let patience = Patience {
        leaves: LONG,
        ..quick()
    };
    let one = trial("polite", talk, patience);
    until(&one.open, |talk| talk.state() == State::Resting);
    let asked = Instant::now();

    one.open.close();

    assert!(asked.elapsed() < Duration::from_secs(10));
    assert!(one.let_go.load(Ordering::SeqCst));
    assert_eq!(one.open.read(Talk::state), State::Closed(Why::Done));
}

#[test]
fn a_stubborn_one_is_let_go_of_all_the_same_and_closing_twice_is_once() {
    let one = trial("stubborn", talk, quick());
    until(&one.open, |talk| talk.state() == State::Resting);
    one.open
        .with(|talk| talk.say(By::Person, "hello", &[]))
        .unwrap();
    let asked = Instant::now();

    std::thread::scope(|both| {
        both.spawn(|| one.open.close());
        both.spawn(|| one.open.close());
    });

    assert!(asked.elapsed() < Duration::from_secs(10));
    assert!(one.let_go.load(Ordering::SeqCst));
    assert!(!one.open.is_running());
}

#[test]
fn one_that_never_answers_is_given_up_on() {
    let patience = Patience {
        begins: Duration::from_millis(300),
        ..quick()
    };
    let one = trial("silent", talk, patience);

    one.open.wait();

    assert_eq!(one.open.read(Talk::state), State::Closed(Why::Silent));
    assert!(one.let_go.load(Ordering::SeqCst));
}

#[test]
fn a_line_with_no_end_is_not_kept_reading() {
    let one = trial("endless", talk, quick());

    one.open.wait();

    assert_eq!(one.open.read(Talk::state), State::Closed(Why::Gone));
}

#[test]
fn a_message_there_is_no_reading_whole_ends_it() {
    let one = trial("too deep", talk, quick());

    one.open.wait();

    assert_eq!(one.open.read(Talk::state), State::Closed(Why::Unreadable));
}

#[test]
fn why_it_left_is_heard_even_when_it_leaves_at_once() {
    let one = trial("refuses and leaves", talk, quick());

    one.open.wait();

    assert_eq!(one.open.read(Talk::state), State::Closed(Why::SignedOut));
}

#[test]
fn a_look_ends_by_itself() {
    let one = trial("polite", |_| Errand::Look, quick());

    one.open.wait();

    assert_eq!(one.open.read(Talk::state), State::Closed(Why::Done));
    assert!(one.let_go.load(Ordering::SeqCst));
}

#[test]
fn what_names_another_session_does_not_reach_it_and_what_is_the_persons_does() {
    let gone = OF_ANOTHER_SESSION;

    assert!(gone.contains(&"CLAUDECODE"));
    for theirs in [
        "CLAUDE_CONFIG_DIR",
        "CLAUDE_CODE_EXECUTABLE",
        "ANTHROPIC_API_KEY",
        "PATH",
    ] {
        assert!(!gone.contains(&theirs), "{theirs}");
    }
}

#[test]
fn one_told_to_stop_that_goes_on_is_ended() {
    let patience = Patience {
        obeys: Duration::from_millis(300),
        ..quick()
    };
    let one = trial("stubborn", talk, patience);
    until(&one.open, |talk| talk.state() == State::Resting);
    one.open
        .with(|talk| talk.say(By::Person, "hello", &[]))
        .unwrap();

    one.open.with(Talk::stop);
    one.open.wait();

    assert_eq!(one.open.read(Talk::state), State::Closed(Why::Deaf));
    assert!(one.let_go.load(Ordering::SeqCst));
}

#[test]
fn whoever_is_told_may_close_it() {
    let room = tempfile::tempdir().unwrap();
    let opening = Opening {
        way: &WAY,
        program: std::env::current_exe().unwrap(),
        room: room.path().to_path_buf(),
        errand: talk(room.path()),
        patience: Patience {
            begins: Duration::from_millis(200),
            ..quick()
        },
    };
    let begin = |mut command: Command| {
        let child = command.env(PART, "silent").spawn()?;
        let leash = Box::new(Told(Arc::default()));
        Ok(Held { child, leash })
    };
    let slot: Arc<Mutex<Option<Arc<Open>>>> = Arc::default();
    let (closed, waits) = channel();
    let seen = Arc::clone(&slot);
    let tell = Box::new(move || {
        let open = held(&seen).clone();
        if let Some(open) = open.filter(|open| open.read(super::closed)) {
            open.close();
            let _ = closed.send(());
        }
    });

    let open = Arc::new(Open::begin(opening, &begin, tell).unwrap());
    *held(&slot) = Some(Arc::clone(&open));

    waits.recv_timeout(LONG).unwrap();
    held(&slot).take();
}
