use std::io::{BufRead, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde_json::{Value, json};
use tisty_talks::agents::Asks;

use super::*;
use crate::platform::{Current, Lead as _};
use crate::plugin_next::talks::told;

const PLAYING: &str = "plugin_next::talks::held::tests::playing_an_agent";
const PART: &str = "TISTY_TALKS_AGENT";
const ALIVE: &str = "TISTY_TALKS_ALIVE";
const LONG: Duration = Duration::from_secs(40);

static WAY: Way = Way {
    client: "a-test",
    program: "",
    args: &["--exact", PLAYING, "--ignored", "--nocapture"],
    named: &["a-test"],
    asks: Some(Asks {
        option: "mode",
        modes: &["default"],
    }),
};

#[test]
#[ignore = "an agent the other tests start, in a process of its own"]
fn playing_an_agent() {
    let Ok(alive) = std::env::var(ALIVE) else {
        return;
    };
    if std::env::var(PART).is_ok_and(|part| part == "a server") {
        for at in 0..400 {
            std::fs::write(&alive, at.to_string()).unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }
        return;
    }
    let mode = json!([{ "id": "mode", "currentValue": "default", "options": [{ "value": "default" }] },
        { "id": "model", "currentValue": "a", "options": [{ "value": "a" }] }]);
    for line in std::io::stdin().lock().lines() {
        let Ok(asked) = line.map(|line| serde_json::from_str::<Value>(&line).unwrap()) else {
            return;
        };
        let say = |said: Value| {
            let mut out = std::io::stdout().lock();
            writeln!(out, "{said}").unwrap();
            out.flush().unwrap();
        };
        let answer =
            |result: Value| say(json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result }));
        match asked["method"].as_str().unwrap_or_default() {
            "initialize" => answer(
                json!({ "protocolVersion": 1, "agentInfo": { "name": "a-test" },
                "agentCapabilities": { "loadSession": true } }),
            ),
            "session/new" => answer(json!({ "sessionId": "theirs-1", "configOptions": mode })),
            "session/load" => answer(json!({ "configOptions": mode })),
            "session/prompt" => {
                let words = asked["params"]["prompt"][0]["text"].as_str().unwrap();
                let chunk = json!({ "sessionUpdate": "agent_message_chunk",
                    "content": { "type": "text", "text": format!("heard {words}\nand") } });
                say(json!({ "jsonrpc": "2.0", "method": "session/update",
                    "params": { "sessionId": "theirs-1", "update": chunk } }));
                if words != "stay" {
                    answer(json!({ "stopReason": "end_turn" }));
                    continue;
                }
                let mut server = std::process::Command::new(std::env::current_exe().unwrap());
                server.args(WAY.args).env(PART, "a server");
                server.stdin(Stdio::null()).stdout(Stdio::null());
                #[expect(clippy::zombie_processes, reason = "it is there to be left behind")]
                server.spawn().unwrap();
                let id = asked["id"].clone();
                std::thread::spawn(move || {
                    let _never_answered = id;
                });
            }
            "session/cancel" => say(json!({ "jsonrpc": "2.0", "id": 4,
                "result": { "stopReason": "cancelled" } })),
            _ => {}
        }
    }
}

struct Trial {
    talks: Talks,
    places: Places,
    open: Arc<AtomicBool>,
    send: Arc<AtomicBool>,
    room: tempfile::TempDir,
}

impl Trial {
    fn new() -> Self {
        let room = tempfile::tempdir().unwrap();
        Self {
            talks: Talks::default(),
            places: Places {
                private: room.path().join("private"),
                rooms: room.path().join("rooms"),
            },
            open: Arc::new(true.into()),
            send: Arc::new(true.into()),
            room,
        }
    }

    fn alive(&self) -> PathBuf {
        self.room.path().join("alive")
    }

    fn begin(&self, plugin: &str, earlier: Option<Earlier>) -> Result<Arc<Talking>, Refused> {
        let asked = Asked {
            plugin: plugin.to_owned(),
            way: &WAY,
            program: std::env::current_exe().unwrap(),
            name: "A test".to_owned(),
            title: None,
            of: None,
            earlier,
            folder: None,
            patience: Patience::default(),
        };
        let alive = self.alive();
        let lead = |mut command: Command| {
            command.env(ALIVE, &alive);
            Current.led(command)
        };
        let (open, send) = (Arc::clone(&self.open), Arc::clone(&self.send));
        let judge = Arc::new(move |_: &str| Rights {
            open: open.load(Ordering::SeqCst),
            send: send.load(Ordering::SeqCst),
            keys: false,
        });
        self.talks
            .begin(asked, &self.places, &lead, judge, Box::new(|| {}))
    }

    fn at_rest(&self) -> Arc<Talking> {
        let one = self.begin("one", None).unwrap();
        until("it rests", || rests(&one));
        one
    }
}

fn rests(one: &Talking) -> bool {
    one.open.read(Talk::state) == tisty_talks::talk::State::Resting
}

fn until(what: &str, ready: impl Fn() -> bool) {
    let began = Instant::now();
    while !ready() {
        assert!(began.elapsed() < LONG, "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn said(one: &Talking) -> Vec<String> {
    let part = one.open.read(|talk| told::Part::since(talk, 0));
    let told = part.told(&crate::plugin_next::talks::covering::Cover::new(
        true,
        ulid::Ulid::nil(),
    ));
    let texts = told.items.into_iter().filter_map(|one| match one {
        tisty_plugin::calls::talks::TalkPiece::Said { text, .. } => Some(text),
        _ => None,
    });
    texts.collect()
}

#[test]
fn with_only_the_leave_to_open_a_conversation_goes_from_end_to_end() {
    let trial = Trial::new();
    trial.send.store(false, Ordering::SeqCst);
    let one = trial.at_rest();

    one.open
        .with(|talk| talk.say(By::Person, "hello", &[]))
        .unwrap();
    until("it answers", || rests(&one));

    assert_eq!(said(&one), ["heard hello\nand"]);
    one.open.close();
    assert!(!one.open.is_running());
    assert!(
        trial.talks.one("one", one.id).is_ok(),
        "it can still be read"
    );
}

#[test]
fn taking_back_the_leave_to_send_stops_what_the_plugin_sent_and_closes_nothing() {
    let trial = Trial::new();
    let one = trial.at_rest();
    one.open
        .with(|talk| talk.say(By::Plugin, "stay", &[]))
        .unwrap();
    until("it works", || trial.alive().exists());

    trial.send.store(false, Ordering::SeqCst);

    until("it is told to stop", || {
        one.open.read(Talk::is_stopping) || rests(&one)
    });
    assert!(one.open.is_running());
}

#[test]
fn taking_back_the_leave_to_open_ends_it_midway_with_all_it_started() {
    let trial = Trial::new();
    let one = trial.at_rest();
    one.open
        .with(|talk| talk.say(By::Person, "stay", &[]))
        .unwrap();
    until("its server runs", || trial.alive().exists());

    trial.open.store(false, Ordering::SeqCst);

    until("it ended", || !one.open.is_running());
    assert_eq!(trial.talks.one("one", one.id).err(), Some(Refused::Missing));
    let beat = || std::fs::read_to_string(trial.alive()).unwrap();
    let last = beat();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(beat(), last, "its server goes on");
    assert!(crate::plugin_talked::ever(&trial.places.private, "one"));
}

#[test]
fn a_plugin_neither_sees_nor_ends_what_another_opened_and_none_opens_too_many() {
    let trial = Trial::new();
    let one = trial.at_rest();

    assert_eq!(trial.talks.one("two", one.id).err(), Some(Refused::Missing));
    assert!(trial.talks.of("two").is_empty());
    for _ in 1..OPEN_EACH_AT_MOST {
        trial.begin("one", None).unwrap();
    }
    assert_eq!(trial.begin("one", None).err(), Some(Refused::Full));
    assert!(trial.begin("two", None).is_ok());
}

#[test]
fn the_ones_that_stay_to_be_read_are_those_that_ended_last() {
    let trial = Trial::new();
    let first = trial.at_rest();
    for _ in 0..=OVER_EACH_AT_MOST {
        let other = trial.begin("one", None).unwrap();
        until("it rests", || rests(&other));
        other.open.close();
    }
    first.open.close();

    let room = trial.places.rooms.join(first.id.0.to_string());
    until("its folders go", || !room.exists());
    until("only the last stay", || {
        trial.talks.of("one").len() == OVER_EACH_AT_MOST
    });
    assert!(trial.talks.one("one", first.id).is_ok());
}

#[test]
fn one_ended_is_gone_on_with_by_its_name_and_what_the_agent_calls_it_stays_here() {
    let trial = Trial::new();
    let one = trial.at_rest();
    let earlier = || kept::earlier(&trial.places.private, "one");
    until("it is kept", || !earlier().is_empty());
    let still = trial.begin("one", Some(earlier().remove(0)));
    assert_eq!(still.err(), Some(Refused::Busy));
    one.open.close();

    let kept = earlier().remove(0);
    assert_eq!((kept.talk, &*kept.session), (one.id, "theirs-1"));
    let again = trial.begin("one", Some(kept)).unwrap();

    until("it rests again", || rests(&again));
    std::thread::sleep(4 * LOOKED_AFTER);
    assert!(again.folder.is_dir() && again.own.join("start").is_dir());
    assert_eq!(again.id, one.id);
    assert_eq!(again.folder, one.folder);
}

#[test]
fn only_one_tisty_reviewed_talks_whatever_it_was_given() {
    let record = |provenance: &str| {
        let record = json!({
            "id": "kanban-board", "name": "Kanban", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": provenance, "declared": [], "granted": [],
        });
        Installed::read(record.to_string().as_bytes()).unwrap()
    };
    for (provenance, talks) in [
        ("loose", false),
        ("listed", false),
        ("reviewed", true),
        ("reviewed-to-change-tisty", true),
    ] {
        let rights = Rights::told(&record(provenance), |_| true);
        assert_eq!((rights.open, rights.send), (talks, talks), "{provenance}");
    }
    let rights = Rights::told(&record("reviewed"), |id| id == "talks.send");
    assert!(!rights.open && !rights.send);
}

mod answers {
    use super::super::super::{close, get, list, send, stop};
    use super::*;
    use tisty_plugin::calls::{Fault, read};
    use tisty_talks::talk::Beside;

    const OPENS: Rights = Rights {
        open: true,
        send: false,
        keys: true,
    };
    const SENDS: Rights = Rights {
        send: true,
        ..OPENS
    };

    fn nothing(_: &Thing) -> Result<Beside, Fault> {
        Err(Refused::Missing.into())
    }

    fn sent(trial: &Trial, own: &str, may: Rights, args: &Value) -> Option<Refused> {
        let asked = read(args).unwrap();
        let done = send(&trial.talks, own, may, asked, &nothing, &|| false);
        done.err().map(|fault| fault.why)
    }

    #[test]
    fn a_message_goes_only_with_its_own_leave_to_its_own_conversation_and_with_all_it_names() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let args = json!({ "talk": one.id, "text": "hello" });

        assert_eq!(sent(&trial, "one", OPENS, &args), Some(Refused::Off));
        assert_eq!(sent(&trial, "two", SENDS, &args), Some(Refused::Missing));
        let mut with = args.clone();
        with["things"] = json!([{ "task": one.id }]);
        assert_eq!(sent(&trial, "one", SENDS, &with), Some(Refused::Missing));
        assert!(said(&one).is_empty());

        assert_eq!(sent(&trial, "one", SENDS, &args), None);
        until("it answers", || rests(&one));
        assert_eq!(said(&one), ["heard hello\nand"]);
    }

    #[test]
    fn a_leave_taken_back_while_the_message_waited_is_no_leave() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let asked = read(&json!({ "talk": one.id, "text": "hello" })).unwrap();

        let done = send(&trial.talks, "one", SENDS, asked, &nothing, &|| true);

        assert_eq!(done.err().map(|fault| fault.why), Some(Refused::Cancelled));
        assert!(rests(&one));
    }

    #[test]
    fn what_was_heard_before_it_was_opened_again_does_not_hide_what_is_said_now() {
        let trial = Trial::new();
        let one = trial.at_rest();
        one.open
            .with(|talk| talk.say(By::Person, "hello", &[]))
            .unwrap();
        until("it answers", || rests(&one) && !said(&one).is_empty());
        let heard = |after: &Value| {
            let mut asked = json!({ "talk": one.id });
            if !after.is_null() {
                asked["after"] = after.clone();
            }
            get(&trial.talks, "one", OPENS, &read(&asked).unwrap()).unwrap()
        };
        let next = heard(&Value::Null)["next"].clone();
        assert_eq!(heard(&next)["items"], json!([]));

        let (_, then) = next.as_str().unwrap().split_once('.').unwrap();
        let before = heard(&json!(format!("1.{then}")));
        assert_ne!(before["items"], json!([]));
    }

    #[test]
    fn another_plugin_gets_nothing_of_it_and_can_neither_stop_nor_close_it() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let private = &trial.places.private;
        let its = json!({ "talk": one.id });
        let why = |done: Result<Value, Fault>| done.err().map(|fault| fault.why);

        let missing = Some(Refused::Missing);
        assert_eq!(
            why(get(&trial.talks, "two", SENDS, &read(&its).unwrap())),
            missing
        );
        assert_eq!(
            why(stop(&trial.talks, "two", &read(&its).unwrap())),
            missing
        );
        let closed = close(&trial.talks, "two", private, &read(&its).unwrap());
        assert_eq!(why(closed), missing);
        let theirs = list(&trial.talks, "two", private, &read(&json!({})).unwrap());
        assert_eq!(theirs.unwrap()["items"], json!([]));
        assert!(one.open.is_running());
    }

    #[test]
    fn what_a_plugin_hears_never_carries_the_agents_own_name_for_it_nor_where_it_is() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let private = &trial.places.private;
        until("it is kept", || !kept::earlier(private, "one").is_empty());
        let its = json!({ "talk": one.id });

        let mut heard = get(&trial.talks, "one", OPENS, &read(&its).unwrap())
            .unwrap()
            .to_string();
        close(&trial.talks, "one", private, &read(&its).unwrap()).unwrap();
        let all = list(&trial.talks, "one", private, &read(&json!({})).unwrap()).unwrap();
        assert_eq!(all["items"].as_array().unwrap().len(), 1);
        heard.push_str(&all.to_string());

        let room = trial.room.path().file_name().unwrap().to_str().unwrap();
        assert!(!heard.contains("theirs-1") && !heard.contains(room));
    }
}
