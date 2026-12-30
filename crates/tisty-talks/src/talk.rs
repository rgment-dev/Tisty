//! A conversation as a machine: it hears lines, holds what was said and leaves the lines to send. It opens nothing.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::acp::{self, Call, Greeted};
pub use crate::acp::{Choice, Command, Offered, Wants};
use crate::agents::{Asks, Familiar};
use crate::pieces::{Attached, By, Kind, Log, Notice};
use crate::wire::{self, Answer, Heard};

/// How many messages a plugin sends one after another with nothing from the person, who pays for them.
pub const ALONE_AT_MOST: u32 = 10;
/// How many yes or no wait for the person at once. One more is a no.
pub const ASKS_AT_MOST: usize = 50;
/// What is remembered of the calls of the agent, for what it asks leave for later may only name one.
const CALLS_AT_MOST: usize = 8 * 1024 * 1024;
const CALL_AT_LEAST: usize = 256;
const CALL_AT_MOST: usize = 1024 * 1024;
const LONGEST_NAME: usize = 256;
/// The names of calls let go of that are remembered. Past it any call nobody knows may be one of those.
const FORGOTTEN_AT_MOST: usize = 100_000;
/// What a message may bring: its words with those that go beside them, and all of it with its pictures.
pub const WORDS_AT_MOST: usize = 1024 * 1024;
pub const MESSAGE_AT_MOST: usize = 32 * 1024 * 1024;
pub const BESIDE_AT_MOST: usize = 100;
const CHANGES_AT_MOST: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Errand {
    /// Only to learn whether it can be talked with, and what it takes.
    Look,
    Talk {
        folder: PathBuf,
        /// The session it goes on with, as the agent names it.
        resume: Option<String>,
        /// Whether something was left midway in it, which the agent says again as if it were whole.
        cut: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Tisty was done with it.
    Done,
    /// It ended by itself.
    Gone,
    /// It took too long to begin.
    Silent,
    /// It was told to stop and did not, or reads nothing of what it is told.
    Deaf,
    /// It sent a message there is no reading whole.
    Unreadable,
    SignedOut,
    /// It speaks no version Tisty does.
    OtherVersion,
    CannotResume,
    /// It would not begin, and did not say why in a way Tisty knows.
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Opening,
    Working,
    /// It waits for the person to say yes or no.
    Asking,
    Resting,
    Closed(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Closed,
    Busy,
    /// Tisty cannot tell now that this agent asks first, so only the person sends.
    Unchecked,
    /// The plugin sent as many as it may with nothing from the person.
    Enough,
    /// The agent takes no pictures.
    NoPictures,
    TooLong,
    Missing,
}

/// What goes with the words of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Beside {
    Text(String),
    /// Already in base64.
    Picture {
        kind: String,
        data: String,
    },
    File {
        name: String,
        uri: String,
    },
}

/// Something the agent asked leave for, still with no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// Another one as soon as what it asks for changes, so a yes is only ever to what was read.
    pub id: u64,
    pub wants: Wants,
}

#[derive(Debug)]
struct Pending {
    asked: Value,
    call: Option<String>,
    offered: Offered,
    ask: Ask,
}

#[derive(Debug, Default)]
struct Known {
    call: Call,
    /// Whether some of what was said of it is gone.
    partial: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waits {
    Greeting,
    Who,
    Session,
    Mode,
    Turn(By),
    Set,
    /// The answer to a change of what says whether it asks first.
    Guard,
    Goodbye,
}

#[derive(Debug)]
pub struct Talk {
    knows: &'static [Familiar],
    errand: Errand,
    state: State,
    can: Greeted,
    session: Option<String>,
    choices: Vec<Choice>,
    /// The last it said of its mode, wherever it said it.
    mode: Option<String>,
    offered: Vec<String>,
    /// Whether it said a mode since it was last asked for one.
    moved: bool,
    log: Log,
    asks: Vec<Pending>,
    calls: HashMap<String, Known>,
    calls_weigh: usize,
    forgotten: HashSet<u64>,
    voice: Option<String>,
    waits: HashMap<u64, Waits>,
    /// The last change of what says whether it asks first that it answered.
    guard_told: u64,
    stopping: bool,
    alone: u32,
    next: u64,
    out: Vec<String>,
}

impl Talk {
    pub fn begin(knows: &'static [Familiar], errand: Errand) -> Self {
        let mut talk = Self {
            knows,
            log: Log::of(matches!(errand, Errand::Talk { cut: true, .. })),
            errand,
            state: State::Opening,
            can: Greeted::default(),
            session: None,
            choices: Vec::new(),
            mode: None,
            offered: Vec::new(),
            moved: false,
            asks: Vec::new(),
            calls: HashMap::new(),
            calls_weigh: 0,
            forgotten: HashSet::new(),
            guard_told: 0,
            voice: None,
            waits: HashMap::new(),
            stopping: false,
            alone: 0,
            next: 0,
            out: Vec::new(),
        };
        // Neither files, terminals nor signing in: Tisty runs nothing for the agent.
        let can = json!({ "session": { "compaction": {}, "notices": {}, "configOptions": { "boolean": {} } } });
        let who =
            json!({ "name": "tisty", "title": "Tisty", "version": env!("CARGO_PKG_VERSION") });
        talk.ask(
            Waits::Greeting,
            "initialize",
            json!({ "protocolVersion": acp::VERSION, "clientInfo": who, "clientCapabilities": can }),
        );
        talk
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn log(&self) -> &Log {
        &self.log
    }

    /// What the agent calls this conversation, to go on with it another day. Never for a plugin.
    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    pub fn takes_pictures(&self) -> bool {
        self.can.images
    }

    pub fn can_be_resumed(&self) -> bool {
        self.can.loads || self.can.resumes
    }

    pub fn waiting(&self) -> impl Iterator<Item = &Ask> {
        self.asks.iter().map(|one| &one.ask)
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Whether that choice is what says if it asks first, which no plugin may touch.
    pub fn guards(&self, choice: &str) -> bool {
        self.how_it_asks().is_some_and(|asks| asks.option == choice) || choice == "mode"
    }

    /// Whether Tisty can tell, now, that the agent asks before it acts.
    pub fn asks_first(&self) -> bool {
        self.mode.as_deref().is_some_and(|mode| self.asks_in(mode))
    }

    fn asks_in(&self, mode: &str) -> bool {
        self.how_it_asks()
            .is_some_and(|asks| asks.modes.contains(&mode))
    }

    /// Which of its answers is going on, to tell it from the one before.
    pub fn turn(&self) -> Option<u64> {
        let turn = |one: &Waits| matches!(one, Waits::Turn(_));
        self.waits
            .iter()
            .find_map(|(id, one)| turn(one).then_some(*id))
    }

    /// Whose message it is answering now.
    pub fn answers(&self) -> Option<By> {
        self.waits.values().find_map(|one| match one {
            Waits::Turn(by) => Some(*by),
            _ => None,
        })
    }

    /// Whether it is an agent of which Tisty knows how to tell if it asks first.
    pub fn can_be_checked(&self) -> bool {
        self.known().is_some()
    }

    /// What it calls itself. Its own word, and nothing else is known of who it is.
    pub fn name(&self) -> Option<&str> {
        self.can.name.as_deref()
    }

    /// The client it is in Tisty's own list, when it is one Tisty knows.
    pub fn client(&self) -> Option<&'static str> {
        self.known().map(|one| one.client)
    }

    fn known(&self) -> Option<&'static Familiar> {
        let name = self.name()?;
        self.knows.iter().find(|one| one.named == name)
    }

    fn how_it_asks(&self) -> Option<Asks> {
        self.known().map(|one| one.asks)
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping
    }

    /// The lines to send, in order. Whoever holds this takes them after each call.
    pub fn to_send(&mut self) -> Vec<String> {
        std::mem::take(&mut self.out)
    }

    pub fn say(&mut self, by: By, words: &str, beside: &[Beside]) -> Result<(), Refused> {
        self.may_say(by, words, beside)?;
        let session = self.session.clone().ok_or(Refused::Closed)?;
        let mut prompt = vec![json!({ "type": "text", "text": words })];
        prompt.extend(beside.iter().map(|one| match one {
            Beside::Text(text) => json!({ "type": "text", "text": text }),
            Beside::Picture { kind, data } => {
                json!({ "type": "image", "mimeType": kind, "data": data })
            }
            Beside::File { name, uri } => {
                json!({ "type": "resource_link", "name": name, "uri": uri })
            }
        }));
        self.alone = match by {
            By::Person => 0,
            By::Plugin => self.alone + 1,
        };
        self.voice = None;
        let attached = beside.iter().map(|one| match one {
            Beside::Text(text) => Attached::Text(text.clone()),
            Beside::Picture { .. } => Attached::Picture,
            Beside::File { name, uri } => Attached::File {
                name: name.clone(),
                uri: uri.clone(),
            },
        });
        self.log.add(Kind::Sent {
            text: words.to_owned(),
            by,
            beside: attached.collect(),
        });
        self.state = State::Working;
        self.ask(
            Waits::Turn(by),
            "session/prompt",
            json!({ "sessionId": session, "prompt": prompt }),
        );
        Ok(())
    }

    /// Whether that would be said now, and why not.
    pub fn may_say(&self, by: By, words: &str, beside: &[Beside]) -> Result<(), Refused> {
        match self.state {
            State::Resting => {}
            State::Closed(_) => return Err(Refused::Closed),
            _ => return Err(Refused::Busy),
        }
        if by == By::Plugin && !self.asks_first() {
            return Err(Refused::Unchecked);
        }
        if by == By::Plugin && self.alone >= ALONE_AT_MOST {
            return Err(Refused::Enough);
        }
        let picture = |one: &Beside| matches!(one, Beside::Picture { .. });
        if !self.can.images && beside.iter().any(picture) {
            return Err(Refused::NoPictures);
        }
        if !fits(words, beside) {
            return Err(Refused::TooLong);
        }
        self.session.as_ref().map(|_| ()).ok_or(Refused::Closed)
    }

    /// Cuts the answer short and leaves the conversation open. What it asked leave for is a no.
    pub fn stop(&mut self) {
        if self.stopping {
            return;
        }
        self.withdraw();
        // It may ask leave for something it left running, with no answer of its own to cut short.
        if !self.in_turn() {
            return;
        }
        self.stopping = true;
        self.log.stops(true);
        if let Some(session) = &self.session {
            let session = json!({ "sessionId": session });
            self.out.push(wire::telling("session/cancel", session));
        }
    }

    /// What the person said to something it asked leave for.
    pub fn answer(&mut self, ask: u64, yes: bool) -> Result<(), Refused> {
        let at = self.asks.iter().position(|one| one.ask.id == ask);
        let at = at.ok_or(Refused::Missing)?;
        // A yes that may not be given stays with no answer, for the person to say no.
        if yes && !self.asks[at].ask.wants.may_be_granted() {
            return Err(Refused::Missing);
        }
        let one = self.asks.remove(at);
        let chosen = match yes {
            true => one.ask.wants.offered.once.map(|(option, _)| option),
            false => one.ask.wants.offered.no,
        };
        self.out.push(settled(&one.asked, chosen));
        self.alone = 0;
        self.rested_from_asking();
        Ok(())
    }

    /// Asks the agent to change one of its choices. Whoever calls has the person's yes.
    pub fn choose(&mut self, choice: &str, value: &str) -> Result<(), Refused> {
        let session = match self.state {
            State::Closed(_) | State::Opening => return Err(Refused::Closed),
            _ => self.session.clone().ok_or(Refused::Closed)?,
        };
        let one = self.choices.iter().find(|one| one.id == choice);
        let one = one.ok_or(Refused::Missing)?;
        if !one.values.iter().any(|offered| offered.value == value) {
            return Err(Refused::Missing);
        }
        let changes = self.waits.values();
        let changes = changes.filter(|one| matches!(one, Waits::Set | Waits::Guard));
        if changes.count() >= CHANGES_AT_MOST {
            return Err(Refused::Busy);
        }
        let said = option_set(&session, one, value);
        let guards = self.guards(choice);
        // Until it says which it is in, nobody knows.
        if guards && !self.asks_in(value) {
            self.in_mode(None);
        }
        let what = if guards { Waits::Guard } else { Waits::Set };
        self.ask(what, "session/set_config_option", said);
        Ok(())
    }

    /// Tisty is leaving: what it does is cut short, and nothing more is asked of it.
    pub fn leave(&mut self) {
        self.stop();
        self.withdraw();
    }

    /// Tells the agent it may let go of the session, and says whether an answer is to come.
    pub fn goodbye(&mut self) -> bool {
        match (&self.session, self.can.closes, self.state) {
            (_, _, State::Closed(_)) | (None, _, _) | (_, false, _) => false,
            (Some(session), true, _) => {
                let session = json!({ "sessionId": session });
                self.ask(Waits::Goodbye, "session/close", session);
                true
            }
        }
    }

    pub fn waits_for_goodbye(&self) -> bool {
        self.waits.values().any(|one| *one == Waits::Goodbye)
    }

    /// Nothing changes it after this.
    pub fn over(&mut self, why: Why) {
        if matches!(self.state, State::Closed(_)) {
            return;
        }
        self.asks.clear();
        self.waits.clear();
        self.log.said_all(false);
        self.log.unfinished_failed();
        if self.state == State::Opening {
            self.doubt();
        }
        self.state = State::Closed(why);
    }

    pub fn hear(&mut self, heard: Heard) {
        if matches!(self.state, State::Closed(_)) {
            return;
        }
        match heard {
            Heard::Answered { id, answer } => {
                let Some(what) = self.waits.remove(&id) else {
                    return;
                };
                if what == Waits::Guard {
                    self.guard_told = self.guard_told.max(id);
                }
                // Asked before the last change it answered, it names the mode it was in before that.
                let sets = matches!(what, Waits::Set | Waits::Guard);
                if sets
                    && id < self.guard_told
                    && let Ok(said) = &answer
                {
                    return self.said_late(said);
                }
                self.answered(what, answer);
            }
            Heard::Asked { id, method, params } => self.asked(id, &method, &params),
            Heard::Told { method, params } => self.told(&method, &params),
        }
    }

    /// One line as it came. What there is no reading whole ends it.
    pub fn hear_line(&mut self, line: &[u8]) {
        match wire::read(line) {
            Ok(Some(heard)) => self.hear(heard),
            Ok(None) => {}
            Err(wire::Unreadable) => self.over(Why::Unreadable),
        }
    }

    fn ask(&mut self, what: Waits, method: &str, params: Value) {
        self.next += 1;
        self.waits.insert(self.next, what);
        self.out.push(wire::asking(self.next, method, params));
    }

    fn answered(&mut self, what: Waits, answer: Answer) {
        match (what, answer) {
            (Waits::Turn(_), answer) => self.turn_ended(answer),
            (Waits::Goodbye, _) => {}
            // It would not go into that mode, which is known by what it says of itself and not by this.
            (Waits::Mode, answer) => {
                if let Ok(said) = answer {
                    self.mode_set(&said);
                }
                self.state = State::Resting;
            }
            (Waits::Set | Waits::Guard, Ok(said)) => self.chosen(&said),
            (Waits::Set | Waits::Guard, Err(_)) => {
                self.log.add(Kind::Notice(Notice::Failed));
            }
            (Waits::Greeting | Waits::Session, Err(wire::SIGNED_OUT)) => self.over(Why::SignedOut),
            (Waits::Greeting | Waits::Session, Err(_)) => self.over(Why::Refused),
            (Waits::Greeting, Ok(said)) => self.greeted(&said),
            (Waits::Who, Ok(said)) if acp::signed_out(&said) => self.over(Why::SignedOut),
            (Waits::Who, _) => self.enter(),
            (Waits::Session, Ok(said)) => self.opened(&said),
        }
    }

    fn greeted(&mut self, said: &Value) {
        self.can = acp::greeted(said);
        if self.can.version != Some(acp::VERSION) {
            return self.over(Why::OtherVersion);
        }
        match self.can.tells_who {
            true => self.ask(Waits::Who, "auth/status", json!({})),
            false => self.enter(),
        }
    }

    fn enter(&mut self) {
        let Errand::Talk { folder, resume, .. } = self.errand.clone() else {
            return self.over(Why::Done);
        };
        let folder = folder.to_string_lossy();
        // The agent brings the servers the person gave it, Tisty's among them.
        let Some(session) = resume else {
            let new = json!({ "cwd": folder, "mcpServers": [] });
            return self.ask(Waits::Session, "session/new", new);
        };
        let method = match (self.can.loads, self.can.resumes) {
            // Loading says again all that was said, which is what whoever draws it needs.
            (true, _) => "session/load",
            (false, true) => "session/resume",
            (false, false) => return self.over(Why::CannotResume),
        };
        let again = json!({ "sessionId": session, "cwd": folder, "mcpServers": [] });
        self.session = Some(session);
        self.ask(Waits::Session, method, again);
    }

    fn opened(&mut self, said: &Value) {
        if let Some(session) = acp::session(said) {
            self.session = Some(session);
        }
        let Some(session) = self.session.clone() else {
            return self.over(Why::Refused);
        };
        // What was said again of an earlier day may name the mode of that day.
        (self.mode, self.offered) = acp::modes(said);
        self.chosen(said);
        self.log.said_all(true);
        self.log.unfinished_failed();
        self.doubt();
        self.voice = None;
        // Even one gone on with is put in it: it comes back in the mode it was left in.
        let asks = self.how_it_asks().filter(|_| !self.asks_first());
        let Some((asks, mode)) = asks.and_then(|asks| Some((asks, *asks.modes.first()?))) else {
            self.state = State::Resting;
            return;
        };
        let option = self.choices.iter().find(|one| one.id == asks.option);
        if let Some(option) = option {
            let set = option_set(&session, option, mode);
            self.ask(Waits::Mode, "session/set_config_option", set);
        } else if self.offered.iter().any(|one| one == mode) {
            let set = json!({ "sessionId": session, "modeId": mode });
            self.moved = false;
            self.ask(Waits::Mode, "session/set_mode", set);
        } else {
            self.state = State::Resting;
        }
    }

    fn doubt(&mut self) {
        if matches!(self.errand, Errand::Talk { cut: true, .. }) {
            self.log.doubted();
        }
    }

    pub fn is_midway_at_rest(&self) -> bool {
        self.state == State::Resting && self.log.is_speaking()
    }

    /// What it said with nobody asking is said to its end, once it has been quiet for a while.
    pub fn settle(&mut self) {
        if self.state == State::Resting {
            self.log.said_all(true);
        }
    }

    // With options it says them all again, and is believed by those. With modes alone it says nothing, so the yes is it,
    // unless it named another since.
    fn mode_set(&mut self, said: &Value) {
        if !said["configOptions"].is_null() {
            self.chosen(said);
        } else if self.choices.is_empty() && !self.moved && (said.is_object() || said.is_null()) {
            let mode = self.how_it_asks().and_then(|asks| asks.modes.first());
            self.in_mode(mode.map(|mode| (*mode).to_owned()));
        }
    }

    // Only that it no longer asks is worth believing of one that comes late.
    fn said_late(&mut self, said: &Value) {
        let mode = self
            .how_it_asks()
            .and_then(|asks| acp::only_value(said, asks.option));
        if mode.as_deref().is_some_and(|mode| !self.asks_in(mode)) {
            self.in_mode(mode);
        }
    }

    fn chosen(&mut self, said: &Value) {
        if said["configOptions"].is_null() {
            return;
        }
        self.choices = acp::choices(said).unwrap_or_default();
        let Some(asks) = self.how_it_asks() else {
            return;
        };
        // One that no longer says its mode, or says two, says none.
        self.in_mode(acp::only_value(said, asks.option));
    }

    fn in_mode(&mut self, mode: Option<String>) {
        let asked = self.asks_first();
        // Said before it read the change it was asked for, it names the mode it is leaving.
        let late = !asked && self.waits.values().any(|one| *one == Waits::Guard);
        let mode = mode.filter(|mode| !(late && self.asks_in(mode)));
        self.mode = mode;
        self.moved = true;
        if asked && !self.asks_first() {
            self.log.add(Kind::Notice(Notice::AsksNoMore));
            // What the plugin sent goes no further; what the person sent is theirs to stop.
            let mut waits = self.waits.values();
            if waits.any(|one| *one == Waits::Turn(By::Plugin)) {
                self.stop();
            }
        }
    }

    fn turn_ended(&mut self, answer: Answer) {
        self.withdraw();
        let ended = answer
            .as_ref()
            .is_ok_and(|said| said["stopReason"] == "end_turn");
        self.log.said_all(ended);
        self.log.stops(false);
        self.stopping = false;
        self.voice = None;
        self.log.unfinished_failed();
        self.state = State::Resting;
        let notice = match answer {
            Ok(said) => match said["stopReason"].as_str() {
                Some("cancelled") => Notice::Stopped,
                Some("refusal") => Notice::Declined,
                Some("max_tokens" | "max_turn_requests") => Notice::CutShort,
                _ => return,
            },
            Err(wire::SIGNED_OUT) => Notice::SignedOut,
            Err(_) => Notice::Failed,
        };
        self.log.add(Kind::Notice(notice));
    }

    fn asked(&mut self, id: Value, method: &str, params: &Value) {
        let asks = method == "session/request_permission";
        // Told as if it were asked, there is no answering it, and what it says may be of the mode it is in.
        if method == "session/update" {
            return self.over(Why::Unreadable);
        }
        let ours = params["sessionId"].as_str() == self.session.as_deref();
        // Kept even of one that is refused: it is what the call is from now on.
        if asks && ours && self.session.is_some() {
            self.call_told(&params["toolCall"], false);
        }
        // An answer has to say it whole, and nobody honest has one this long.
        if !is_a_name(&id) {
            return;
        }
        if !asks {
            self.out.push(wire::unknown(&id));
            return;
        }
        let open = matches!(self.state, State::Working | State::Asking | State::Resting);
        let call = &params["toolCall"];
        let of = named(call);
        // Two under one name, or of one call, cannot be told apart by who answers, so both are a no.
        let same = |one: &Pending| same_name(&one.asked, &id) || (of.is_some() && one.call == of);
        let (twice, others): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.asks).into_iter().partition(same);
        self.asks = others;
        for one in &twice {
            self.out.push(settled(&one.asked, None));
        }
        if !ours || !open || self.stopping || !twice.is_empty() || self.asks.len() >= ASKS_AT_MOST {
            self.out.push(settled(&id, None));
            self.rested_from_asking();
            return;
        }
        let offered = acp::offered(&params["options"]);
        self.next += 1;
        self.asks.push(Pending {
            asked: id,
            ask: Ask {
                id: self.next,
                wants: self.wanted(of.as_ref(), &offered),
            },
            call: of,
            offered,
        });
        self.state = State::Asking;
    }

    fn wanted(&self, call: Option<&String>, offered: &Offered) -> Wants {
        let known = call.and_then(|call| self.calls.get(call));
        let nothing = Known {
            partial: true,
            ..Known::default()
        };
        let Known { call, partial } = known.unwrap_or(&nothing);
        acp::wants(call, offered, !partial)
    }

    /// Remembers what is said of a call, and says so to whoever has it before the person.
    fn call_told(&mut self, said: &Value, first: bool) {
        let Some(call) = named(said) else {
            return;
        };
        let partial =
            self.forgotten.len() >= FORGOTTEN_AT_MOST || self.forgotten.contains(&mark(&call));
        let known = self.calls.entry(call.clone()).or_insert_with(|| Known {
            partial,
            ..Known::default()
        });
        let was = known.call.weight;
        if first {
            known.call = Call::default();
        }
        known.call.told(said);
        if known.call.weight > CALL_AT_MOST {
            *known = Known {
                partial: true,
                ..Known::default()
            };
        }
        // The least of each once more every time it is told: near enough, and it only errs towards forgetting sooner.
        self.calls_weigh = self.calls_weigh.saturating_sub(was) + known.call.weight + CALL_AT_LEAST;
        for at in 0..self.asks.len() {
            if self.asks[at].call.as_ref() != Some(&call) {
                continue;
            }
            let wants = self.wanted(Some(&call), &self.asks[at].offered);
            if wants != self.asks[at].ask.wants {
                self.next += 1;
                let id = self.next;
                self.asks[at].ask = Ask { id, wants };
            }
        }
        self.calls_lightened(&call);
    }

    fn calls_lightened(&mut self, told: &str) {
        if self.calls_weigh <= CALLS_AT_MOST {
            return;
        }
        self.calls_let_go(told, |one| one.call.is_over());
        // Down to half, so it is not gone over again at every call.
        if self.calls_weigh > CALLS_AT_MOST / 2 {
            self.calls_let_go(told, |_| true);
        }
    }

    fn calls_let_go(&mut self, told: &str, which: fn(&Known) -> bool) {
        let (asks, forgotten) = (&self.asks, &mut self.forgotten);
        self.calls.retain(|call, known| {
            let asked = asks.iter().any(|one| one.call.as_ref() == Some(call));
            let kept = asked || call == told || !which(known);
            if !kept && forgotten.len() < FORGOTTEN_AT_MOST {
                forgotten.insert(mark(call));
            }
            kept
        });
        let each = self.calls.values();
        self.calls_weigh = each.map(|one| CALL_AT_LEAST + one.call.weight).sum();
    }

    fn told(&mut self, method: &str, params: &Value) {
        match method {
            "session/update" => {
                // Before it has a name, nothing can be told to be of this conversation.
                let whose = params["sessionId"].as_str();
                if whose.is_none() && self.session.is_some() {
                    return self.over(Why::Unreadable);
                }
                if whose.is_some() && whose == self.session.as_deref() {
                    self.updated(&params["update"]);
                }
            }
            "$/cancel_request" => {
                self.asks.retain(|one| one.asked != params["requestId"]);
                self.rested_from_asking();
            }
            _ => {}
        }
    }

    fn updated(&mut self, said: &Value) {
        match said["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => self.voiced(said, Kind::Said),
            "agent_thought_chunk" => self.voiced(said, Kind::Thought),
            // What was sent comes back only as an earlier day is said again, and any other time it is the agent's word for it.
            "user_message_chunk" if self.is_said_again() => self.voiced(said, Kind::Earlier),
            "user_message_chunk" => {}
            "tool_call" => self.tool(said, true),
            "tool_call_update" => self.tool(said, false),
            "plan" => {
                let steps = Kind::Plan(acp::plan(said));
                let id = self.log.named("plan", || steps.clone());
                self.log.change(id, |kind| *kind = steps);
            }
            "usage_update" => {
                let count = |key: &str| said[key].as_u64().unwrap_or_default();
                let usage = Kind::Usage {
                    used: count("used"),
                    size: count("size"),
                };
                let id = self.log.named("usage", || usage.clone());
                self.log.change(id, |kind| *kind = usage);
            }
            "available_commands_update" => {
                let offers = Kind::Offers(acp::commands(said));
                let id = self.log.named("offers", || offers.clone());
                self.log.change(id, |kind| *kind = offers);
            }
            "current_mode_update" => {
                self.in_mode(acp::mode(said));
            }
            "config_option_update" if said["configOptions"].is_null() => self.in_mode(None),
            "config_option_update" => self.chosen(said),
            "compaction_update" => {
                if said["status"].as_str() == Some("completed") {
                    self.log.add(Kind::Notice(Notice::Compacted));
                }
            }
            "notice" => {
                let told = Notice::Told(acp::notice(said));
                self.log.add(Kind::Notice(told));
            }
            "session_info_update" | "compaction_summary_chunk" => {}
            _ => self.unknown(),
        }
    }

    // One after another says no more than one does.
    fn unknown(&mut self) {
        if self
            .log
            .pieces()
            .last()
            .is_none_or(|last| last.kind != Kind::Unknown)
        {
            self.log.add(Kind::Unknown);
        }
    }

    fn voiced(&mut self, said: &Value, voice: fn(String) -> Kind) {
        let Some(words) = acp::words(&said["content"]) else {
            return self.unknown();
        };
        let message = said["messageId"].as_str();
        let message = message.filter(|message| message.len() <= LONGEST_NAME);
        let anew = message.is_some() && message != self.voice.as_deref();
        self.voice = message.map(str::to_owned);
        self.log.go_on(words, anew, voice);
    }

    fn tool(&mut self, said: &Value, first: bool) {
        let Some(call) = named(said) else {
            return self.unknown();
        };
        self.call_told(said, first);
        let name = format!("tool {call}");
        let lost = !first && self.log.called(&name).is_none();
        let id = self.log.named(&name, || Kind::Did(acp::no_tool()));
        let stopping = self.stopping;
        self.log.change(id, |kind| {
            if let Kind::Did(tool) = kind {
                if first {
                    let about = std::mem::take(&mut tool.about);
                    *tool = acp::no_tool();
                    tool.about = about;
                }
                if lost {
                    tool.about.lose();
                }
                acp::tool_told(tool, said);
                tool.unended |= stopping;
            }
        });
    }

    /// What it asked leave for and nobody answered is a no.
    fn withdraw(&mut self) {
        for one in std::mem::take(&mut self.asks) {
            self.out.push(settled(&one.asked, None));
        }
        self.rested_from_asking();
    }

    fn rested_from_asking(&mut self) {
        if self.state == State::Asking && self.asks.is_empty() {
            self.state = match self.in_turn() {
                true => State::Working,
                false => State::Resting,
            };
        }
    }

    fn is_said_again(&self) -> bool {
        let again = matches!(&self.errand, Errand::Talk { resume, .. } if resume.is_some());
        again && self.waits.values().any(|one| *one == Waits::Session)
    }

    fn in_turn(&self) -> bool {
        self.waits.values().any(|one| matches!(one, Waits::Turn(_)))
    }
}

fn fits(words: &str, beside: &[Beside]) -> bool {
    let (mut spoken, mut drawn) = (words.len(), 0);
    for one in beside {
        match one {
            Beside::Text(text) => spoken += text.len(),
            Beside::File { name, uri } => spoken += name.len() + uri.len(),
            Beside::Picture { kind, data } => drawn += kind.len() + data.len(),
        }
    }
    beside.len() <= BESIDE_AT_MOST && spoken <= WORDS_AT_MOST && spoken + drawn <= MESSAGE_AT_MOST
}

fn named(call: &Value) -> Option<String> {
    let call = call["toolCallId"].as_str()?;
    (call.len() <= LONGEST_NAME).then(|| call.to_owned())
}

// Two that mark the same only make one of them be taken as forgotten, which is a no.
fn mark(call: &str) -> u64 {
    let mut mark = DefaultHasher::new();
    call.hash(&mut mark);
    mark.finish()
}

/// The name of a request, if it is one: a number or a short word.
fn is_a_name(asked: &Value) -> bool {
    match asked {
        Value::Number(_) => true,
        Value::String(word) => word.len() <= LONGEST_NAME,
        _ => false,
    }
}

/// JavaScript takes 1 and 1.0 for the same.
fn same_name(one: &Value, other: &Value) -> bool {
    one == other || one.as_f64().is_some_and(|one| Some(one) == other.as_f64())
}

fn settled(id: &Value, chosen: Option<String>) -> String {
    let outcome = match chosen {
        Some(option) => json!({ "outcome": "selected", "optionId": option }),
        None => json!({ "outcome": "cancelled" }),
    };
    wire::answering(id, json!({ "outcome": outcome }))
}

fn option_set(session: &str, choice: &Choice, value: &str) -> Value {
    match choice.yes_or_no {
        true => {
            json!({ "sessionId": session, "configId": choice.id, "type": "boolean", "value": value == "true" })
        }
        false => json!({ "sessionId": session, "configId": choice.id, "value": value }),
    }
}

#[cfg(test)]
#[path = "talk_test.rs"]
mod tests;
