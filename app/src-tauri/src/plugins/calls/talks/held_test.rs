use std::io::{BufRead, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde_json::{Value, json};
use tisty_talks::agents::Asks;

use super::*;
use crate::platform::{Current, Lead as _};
use crate::plugins::calls::talks::told;
use crate::plugins::kept::talks::added;

const PLAYING: &str = "plugins::calls::talks::held::tests::playing_an_agent";
const PART: &str = "TISTY_TALKS_AGENT";
const ALIVE: &str = "TISTY_TALKS_ALIVE";
const LONG: Duration = Duration::from_secs(40);

const ARGS: [&str; 4] = ["--exact", PLAYING, "--ignored", "--nocapture"];

static KNOWS: [Familiar; 1] = [Familiar {
    named: "a-test",
    client: "a-test",
    asks: Asks {
        option: "mode",
        modes: &["default"],
    },
}];

fn mine() -> Added {
    let program = std::env::current_exe().unwrap();
    let mut one = Added {
        id: "mine".to_owned(),
        name: "A test".to_owned(),
        command: program.to_string_lossy().into_owned(),
        args: ARGS.map(str::to_owned).to_vec(),
        works: added::Works::Apart,
        limits: Limits::default(),
        plugins: ["one", "two"].map(str::to_owned).into(),
        on: true,
        tried: None,
    };
    let print = one.print(&program);
    one.tried = Some(added::Tried { print, asks: true });
    one
}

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
                server.args(ARGS).env(PART, "a server");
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
        let private = room.path().join("private");
        added::change(&private, |all| {
            all.on = true;
            all.agents.push(mine());
        })
        .unwrap();
        Self {
            talks: Talks::default(),
            places: Places {
                private,
                rooms: room.path().join("rooms"),
            },
            open: Arc::new(true.into()),
            send: Arc::new(true.into()),
            room,
        }
    }

    fn person(&self, changes: impl FnOnce(&mut Added)) {
        added::change(&self.places.private, |all| changes(&mut all.agents[0])).unwrap();
    }

    fn alive(&self) -> PathBuf {
        self.room.path().join("alive")
    }

    fn begin(&self, plugin: &str, earlier: Option<Earlier>) -> Result<Arc<Talking>, Refused> {
        let asked = Asked {
            plugin: plugin.to_owned(),
            agent: mine(),
            program: std::env::current_exe().unwrap(),
            knows: &KNOWS,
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
        let private = self.places.private.clone();
        let judge = Arc::new(move |one: &Talking| {
            let all = added::all(&private).unwrap();
            let agent = all.open_to(&one.plugin).next().cloned();
            let rights = Rights {
                open: open.load(Ordering::SeqCst),
                send: send.load(Ordering::SeqCst),
            };
            May { rights, agent }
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
    let cover = crate::plugins::calls::talks::covering::Cover::new(ulid::Ulid::nil());
    let told = part.told(&cover, &|_| crate::plugins::kept::passing::Word::AsIs);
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
    assert!(crate::plugins::kept::talked::ever(
        &trial.places.private,
        "one"
    ));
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
    let earlier = || earlier::earlier(&trial.places.private, "one");
    until("it is kept", || !earlier().is_empty());
    let still = trial.begin("one", Some(earlier().remove(0)));
    assert_eq!(still.err(), Some(Refused::Busy));
    one.open.close();

    let kept = earlier().remove(0);
    assert_eq!((kept.talk, &*kept.session), (one.id, "theirs-1"));
    let again = trial.begin("one", Some(kept)).unwrap();

    until("it rests again", || rests(&again));
    std::thread::sleep(4 * LOOKED_AFTER);
    assert!(again.folder.is_dir() && again.start.is_dir());
    assert_eq!(again.id, one.id);
    assert_eq!(again.folder, one.folder);
}

#[test]
fn sending_is_nothing_without_the_leave_to_open() {
    let rights = |given: &'static [&str]| Rights::told(|id| given.contains(&id));
    let both = rights(&["talks.open", "talks.send"]);
    assert!(both.open && both.send);
    let only = rights(&["talks.send", "secrets.pass"]);
    assert!(!only.open && !only.send);
}

#[test]
fn it_begins_where_nothing_was_left_though_it_is_gone_on_with() {
    let trial = Trial::new();
    let one = trial.at_rest();
    let earlier = || earlier::earlier(&trial.places.private, "one");
    until("it is kept", || !earlier().is_empty());
    std::fs::write(one.start.join("node.cmd"), "@echo left by the agent").unwrap();
    one.open.close();

    let again = trial.begin("one", Some(earlier().remove(0))).unwrap();
    until("it rests again", || rests(&again));
    assert_ne!(again.start, one.start);
    assert_eq!(std::fs::read_dir(&again.start).unwrap().count(), 0);
}

#[test]
fn an_agent_the_person_removes_ends_what_is_open_and_leaves_the_earlier_ones_told() {
    let trial = Trial::new();
    let one = trial.at_rest();
    let earlier = || earlier::earlier(&trial.places.private, "one");
    until("it is kept", || !earlier().is_empty());
    added::change(&trial.places.private, |all| all.agents.clear()).unwrap();
    goes(&one);

    until("it is let go", || trial.talks.of("one").is_empty());
    let asked = tisty_plugin::calls::read(&json!({})).unwrap();
    let told = super::super::list(&trial.talks, "one", &trial.places.private, &asked).unwrap();
    assert!(told.to_string().contains(&one.id.0.to_string()), "{told}");
    let all = added::all(&trial.places.private).unwrap();
    assert_eq!(all.open_to("one").count(), 0);
}

fn goes(one: &Talking) {
    until("it goes", || !one.open.is_running());
}

#[test]
fn an_agent_the_person_takes_from_the_plugin_or_turns_off_ends_at_once() {
    let ways: [fn(&mut Added); 2] = [
        |one| {
            one.plugins.remove("one");
        },
        |one| one.on = false,
    ];
    for way in ways {
        let trial = Trial::new();
        let one = trial.at_rest();
        one.open
            .with(|talk| talk.say(By::Person, "stay", &[]))
            .unwrap();
        until("what it started is there", || trial.alive().exists());
        trial.person(way);
        goes(&one);
        let left = std::fs::read(trial.alive()).ok();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(std::fs::read(trial.alive()).ok(), left);
    }
}

#[test]
fn with_another_command_only_the_person_goes_on() {
    let trial = Trial::new();
    let one = trial.at_rest();
    assert!(one.asks());
    trial.person(|one| one.args.push("--more".to_owned()));
    until("it is told", || !one.asks());
    assert!(one.open.is_running());
    assert!(
        one.open
            .with(|talk| talk.say(By::Person, "hello", &[]))
            .is_ok()
    );
}

#[test]
fn what_it_waits_for_the_person_neither_counts_nor_begins_again() {
    let start = Instant::now();
    let after = |minutes: u64| start + Duration::from_secs(60 * minutes);
    let seen = |before, working, minutes| Some(Works::seen(before, 7, working, after(minutes)));

    let one = seen(seen(None, true, 0), true, 9);
    let waited = seen(seen(one, false, 9), false, 60);
    let on = seen(waited, true, 61).unwrap();
    assert_eq!(on.spent, Duration::from_secs(60 * 10));
    assert_eq!(
        Works::seen(Some(on), 8, true, after(70)).spent,
        Duration::ZERO
    );
}

#[test]
fn an_answer_too_long_is_cut_and_one_nobody_goes_on_with_closes() {
    let trial = Trial::new();
    let one = trial.at_rest();
    one.open
        .with(|talk| talk.say(By::Person, "hello", &[]))
        .unwrap();
    until("it answers", || rests(&one));
    one.open
        .with(|talk| talk.say(By::Person, "stay", &[]))
        .unwrap();
    trial.person(|one| one.limits.answers = 0);
    until("it is cut", || rests(&one));
    assert!(one.open.is_running());
    trial.person(|one| one.limits.rests = 0);
    goes(&one);
    assert_eq!(earlier::earlier(&trial.places.private, "one").len(), 1);
}

mod answers {
    use super::super::super::{Sending, close, get, list, send, stop};
    use super::*;
    use crate::plugins::kept::passing::Word;
    use tisty_plugin::calls::{Fault, read};
    use tisty_talks::talk::Beside;

    const OPENS: Rights = Rights {
        open: true,
        send: false,
    };
    const SENDS: Rights = Rights {
        send: true,
        ..OPENS
    };

    fn covered(_: &Talking, all: &[told::Held]) -> Result<Vec<Word>, Refused> {
        Ok(vec![Word::Covered; all.len()])
    }

    fn nothing(_: &Thing) -> Result<Beside, Fault> {
        Err(Refused::Missing.into())
    }

    fn sent(trial: &Trial, own: &str, may: Rights, args: &Value) -> Option<Refused> {
        let asked = read(args).unwrap();
        let with = Sending {
            private: &trial.places.private,
            brought: &nothing,
            stopped: &|| false,
        };
        let done = send(&trial.talks, own, may, asked, &with);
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
    fn a_plugin_sends_so_many_a_day_and_none_to_one_nobody_saw_ask() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let args = json!({ "talk": one.id, "text": "hello" });
        trial.person(|one| one.limits.alone = 1);
        assert_eq!(sent(&trial, "one", SENDS, &args), None);
        until("it answers", || rests(&one));
        assert_eq!(sent(&trial, "one", SENDS, &args), Some(Refused::Full));

        trial.person(|one| {
            one.limits.alone = 9;
            one.tried = None;
        });
        assert_eq!(sent(&trial, "one", SENDS, &args), Some(Refused::Unfit));
    }

    #[test]
    fn an_agent_taken_away_while_what_goes_along_was_read_hears_nothing() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let asked = json!({ "talk": one.id, "text": "hello", "things": [{ "task": one.id }] });
        let slow = |_: &Thing| {
            trial.person(|one| {
                one.plugins.remove("one");
            });
            Ok(Beside::Text("a document".to_owned()))
        };
        let with = Sending {
            private: &trial.places.private,
            brought: &slow,
            stopped: &|| false,
        };
        let done = send(&trial.talks, "one", SENDS, read(&asked).unwrap(), &with);
        assert_eq!(done.err().map(|fault| fault.why), Some(Refused::Off));
        assert!(said(&one).is_empty());
    }

    #[test]
    fn stopping_what_is_not_answering_does_not_count_as_using_it() {
        let trial = Trial::new();
        let one = trial.at_rest();
        std::thread::sleep(Duration::from_millis(300));
        let before = one.at();
        stop(
            &trial.talks,
            "one",
            &read(&json!({ "talk": one.id })).unwrap(),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(one.at(), before);
    }

    #[test]
    fn a_message_that_waits_for_the_registry_is_judged_by_what_it_says_after() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let private = trial.places.private.clone();
        let (tell, told) = std::sync::mpsc::channel();
        let person = std::thread::spawn(move || {
            added::change(&private, |all| {
                tell.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(400));
                all.agents[0].plugins.remove("one");
            })
            .unwrap();
        });
        told.recv().unwrap();
        let args = json!({ "talk": one.id, "text": "hello" });
        assert_eq!(sent(&trial, "one", SENDS, &args), Some(Refused::Off));
        person.join().unwrap();
        assert!(said(&one).is_empty());
    }

    #[test]
    fn a_message_that_is_refused_does_not_count_as_using_it() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let args = json!({ "talk": one.id, "text": "hello" });
        while sent(&trial, "one", SENDS, &args).is_none() {
            until("it answers", || rests(&one));
        }
        std::thread::sleep(Duration::from_millis(400));
        let before = one.at();
        assert_eq!(sent(&trial, "one", SENDS, &args), Some(Refused::Full));
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(one.at(), before);
    }

    #[test]
    fn a_leave_taken_back_while_the_message_waited_is_no_leave() {
        let trial = Trial::new();
        let one = trial.at_rest();
        let asked = read(&json!({ "talk": one.id, "text": "hello" })).unwrap();

        let with = Sending {
            private: &trial.places.private,
            brought: &nothing,
            stopped: &|| true,
        };
        let done = send(&trial.talks, "one", SENDS, asked, &with);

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
            get(&trial.talks, "one", &read(&asked).unwrap(), &covered).unwrap()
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
            why(get(&trial.talks, "two", &read(&its).unwrap(), &covered)),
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
        until("it is kept", || {
            !earlier::earlier(private, "one").is_empty()
        });
        let its = json!({ "talk": one.id });

        let mut heard = get(&trial.talks, "one", &read(&its).unwrap(), &covered)
            .unwrap()
            .to_string();
        close(&trial.talks, "one", private, &read(&its).unwrap()).unwrap();
        let all = list(&trial.talks, "one", private, &read(&json!({})).unwrap()).unwrap();
        assert_eq!(all["items"].as_array().unwrap().len(), 1);
        heard.push_str(&all.to_string());

        let room = trial.room.path().file_name().unwrap().to_str().unwrap();
        assert!(!heard.contains("theirs-1") && !heard.contains(room));
    }

    #[test]
    fn what_is_said_of_a_piece_with_a_password_decides_how_it_is_read() {
        let trial = Trial::new();
        let one = trial.at_rest();
        one.open
            .with(|talk| talk.say(By::Person, "password=hunter2hunter2", &[]))
            .unwrap();
        until("it answers", || rests(&one) && !said(&one).is_empty());
        let asked = json!({ "talk": one.id });
        let heard = |word: Word| {
            let asks = |_: &Talking, all: &[told::Held]| {
                assert!(!all.is_empty());
                Ok(vec![word; all.len()])
            };
            let read = get(&trial.talks, "one", &read(&asked).unwrap(), &asks).unwrap();
            let items = read["items"].as_array().unwrap();
            let answer = items.iter().find(|one| {
                let text = one["text"].as_str().unwrap_or_default();
                one["kind"] == "said" || text.starts_with("heard")
            });
            answer.unwrap_or_else(|| panic!("{read}"))["text"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert!(heard(Word::AsIs).contains("hunter2hunter2"));
        assert!(!heard(Word::Covered).contains("hunter2"));
        assert_eq!(heard(Word::LeftOut), "\u{2022}".repeat(8));
    }
}
