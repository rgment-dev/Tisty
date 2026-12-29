//! A conversation as a machine: it hears lines, holds what was said and leaves the lines to send. It opens nothing.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::acp::{self, Choice, Greeted, Wants};
use crate::agents::Way;
use crate::pieces::{By, Kind, Log, Notice, Tool};
use crate::wire::{self, Answer, Heard};

/// How many messages a plugin sends one after another with nothing from the person, who pays for them.
pub const ALONE_AT_MOST: u32 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Errand {
    /// Only to learn whether it can be talked with, and what it takes.
    Look,
    Talk {
        folder: PathBuf,
        /// The session it goes on with, as the agent names it.
        resume: Option<String>,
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
    pub id: u64,
    pub wants: Wants,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waits {
    Greeting,
    Who,
    Session,
    Mode,
    Turn(By),
    Set,
    Goodbye,
}

#[derive(Debug)]
pub struct Talk {
    way: Way,
    errand: Errand,
    state: State,
    can: Greeted,
    session: Option<String>,
    choices: Vec<Choice>,
    /// The last it said of its mode, wherever it said it.
    mode: Option<String>,
    offered: Vec<String>,
    commands: Vec<Command>,
    log: Log,
    asks: Vec<(Value, Ask)>,
    given: HashMap<String, String>,
    voice: Option<String>,
    waits: HashMap<u64, Waits>,
    stopping: bool,
    alone: u32,
    next: u64,
    out: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub text: String,
}

impl Talk {
    pub fn begin(way: &Way, errand: Errand) -> Self {
        let mut talk = Self {
            way: *way,
            errand,
            state: State::Opening,
            can: Greeted::default(),
            session: None,
            choices: Vec::new(),
            mode: None,
            offered: Vec::new(),
            commands: Vec::new(),
            log: Log::default(),
            asks: Vec::new(),
            given: HashMap::new(),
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

    pub fn commands(&self) -> &[Command] {
        &self.commands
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
        self.asks.iter().map(|(_, ask)| ask)
    }

    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Whether that choice is what says if it asks first, which no plugin may touch.
    pub fn guards(&self, choice: &str) -> bool {
        self.way.asks.is_some_and(|asks| asks.option == choice) || choice == "mode"
    }

    /// Whether Tisty can tell, now, that the agent asks before it acts.
    pub fn asks_first(&self) -> bool {
        self.known()
            && self.way.asks.is_some_and(|asks| {
                self.mode
                    .as_deref()
                    .is_some_and(|mode| asks.modes.contains(&mode))
            })
    }

    fn known(&self) -> bool {
        self.can
            .name
            .as_deref()
            .is_some_and(|name| self.way.named.contains(&name))
    }

    /// The lines to send, in order. Whoever holds this takes them after each call.
    pub fn to_send(&mut self) -> Vec<String> {
        std::mem::take(&mut self.out)
    }

    pub fn say(&mut self, by: By, words: &str, beside: &[Beside]) -> Result<(), Refused> {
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
        self.log.add(Kind::Sent {
            text: words.to_owned(),
            by,
        });
        self.state = State::Working;
        self.ask(
            Waits::Turn(by),
            "session/prompt",
            json!({ "sessionId": session, "prompt": prompt }),
        );
        Ok(())
    }

    /// Cuts the answer short and leaves the conversation open. What it asked leave for is a no.
    pub fn stop(&mut self) {
        if !matches!(self.state, State::Working | State::Asking) || self.stopping {
            return;
        }
        self.stopping = true;
        self.withdraw();
        if let Some(session) = &self.session {
            let session = json!({ "sessionId": session });
            self.out.push(wire::telling("session/cancel", session));
        }
    }

    /// What the person said to something it asked leave for.
    pub fn answer(&mut self, ask: u64, yes: bool) -> Result<(), Refused> {
        let at = self.asks.iter().position(|(_, one)| one.id == ask);
        let at = at.ok_or(Refused::Missing)?;
        // A yes it gave no way to say for this once stays with no answer, for the person to say no.
        if yes && self.asks[at].1.wants.once.is_none() {
            return Err(Refused::Missing);
        }
        let (id, one) = self.asks.remove(at);
        let chosen = match yes {
            true => one.wants.once,
            false => one.wants.no,
        };
        self.out.push(settled(&id, chosen));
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
        let said = option_set(&session, one, value);
        self.ask(Waits::Set, "session/set_config_option", said);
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
        self.log.unfinished_failed();
        self.state = State::Closed(why);
    }

    pub fn hear(&mut self, line: &[u8]) {
        if matches!(self.state, State::Closed(_)) {
            return;
        }
        match wire::read(line) {
            Some(Heard::Answered { id, answer }) => {
                if let Some(what) = self.waits.remove(&id) {
                    self.answered(what, answer);
                }
            }
            Some(Heard::Asked { id, method, params }) => self.asked(id, &method, &params),
            Some(Heard::Told { method, params }) => self.told(&method, &params),
            None => {}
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
            (Waits::Set, Ok(said)) => self.chosen(&said),
            (Waits::Set, Err(_)) => {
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
        let Errand::Talk { folder, resume } = self.errand.clone() else {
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
        if let Some(session) = said["sessionId"].as_str() {
            self.session = Some(session.to_owned());
        }
        let Some(session) = self.session.clone() else {
            return self.over(Why::Refused);
        };
        let (mode, offered) = acp::modes(said);
        self.mode = mode.or(self.mode.take());
        self.offered = offered;
        self.chosen(said);
        self.log.unfinished_failed();
        self.voice = None;
        // Even one gone on with is put in it: it comes back in the mode it was left in.
        let asks = self.way.asks.filter(|_| self.known() && !self.asks_first());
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
            self.ask(Waits::Mode, "session/set_mode", set);
        } else {
            self.state = State::Resting;
        }
    }

    // With options it says them all again, and is believed by those; with modes alone it says nothing, so the yes is it.
    fn mode_set(&mut self, said: &Value) {
        if said["configOptions"].is_array() {
            self.chosen(said);
        } else if !self.offered.is_empty() && self.choices.is_empty() {
            self.mode = self
                .way
                .asks
                .and_then(|asks| asks.modes.first())
                .map(|mode| (*mode).to_owned());
        }
    }

    fn chosen(&mut self, said: &Value) {
        let Some(choices) = acp::choices(said) else {
            return;
        };
        self.choices = choices;
        let asks = self.way.asks.map_or("mode", |asks| asks.option);
        if let Some(mode) = self.choices.iter().find(|one| one.id == asks) {
            let mode = mode.value.clone();
            self.in_mode(mode);
        }
    }

    fn in_mode(&mut self, mode: String) {
        let asked = self.asks_first();
        self.mode = Some(mode);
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
        self.stopping = false;
        self.voice = None;
        self.given.clear();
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
        if method != "session/request_permission" {
            self.out.push(wire::unknown(&id));
            return;
        }
        let ours = params["sessionId"].as_str() == self.session.as_deref();
        let open = matches!(self.state, State::Working | State::Asking | State::Resting);
        if !ours || !open || self.stopping {
            self.out.push(settled(&id, None));
            return;
        }
        let known = params["toolCall"]["toolCallId"].as_str().and_then(|call| {
            let tool = self.log.tool(call)?;
            Some((tool, self.given.get(call).cloned()))
        });
        self.next += 1;
        let ask = Ask {
            id: self.next,
            wants: acp::wants(params, known),
        };
        self.asks.push((id, ask));
        if self.state == State::Working {
            self.state = State::Asking;
        }
    }

    fn told(&mut self, method: &str, params: &Value) {
        match method {
            "session/update" => {
                // While it opens the session may have no name yet; after that, another's is not this conversation.
                let whose = params["sessionId"].as_str();
                if self.session.is_none() || whose == self.session.as_deref() {
                    self.updated(&params["update"]);
                }
            }
            "$/cancel_request" => {
                self.asks.retain(|(id, _)| *id != params["requestId"]);
                self.rested_from_asking();
            }
            _ => {}
        }
    }

    fn updated(&mut self, said: &Value) {
        match said["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => self.voiced(said, Kind::Said),
            "agent_thought_chunk" => self.voiced(said, Kind::Thought),
            // Its own words come back only in what is said again of an earlier day.
            "user_message_chunk" if self.state == State::Opening => {
                self.voiced(said, |text| Kind::Sent {
                    text,
                    by: By::Person,
                });
            }
            "user_message_chunk" => {}
            "tool_call" | "tool_call_update" => self.tool(said),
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
                let one = |one: &Value| {
                    let said = |key: &str| one[key].as_str().map(str::to_owned);
                    Some(Command {
                        name: said("name")?,
                        text: said("description").unwrap_or_default(),
                    })
                };
                let all = said["availableCommands"].as_array().into_iter().flatten();
                self.commands = all.filter_map(one).collect();
            }
            "current_mode_update" => {
                if let Some(mode) = said["currentModeId"].as_str() {
                    self.in_mode(mode.to_owned());
                }
            }
            "config_option_update" => self.chosen(said),
            "compaction_update" => {
                if said["status"].as_str() == Some("completed") {
                    self.log.add(Kind::Notice(Notice::Compacted));
                }
            }
            "notice" => {
                let words = ["title", "description"]
                    .iter()
                    .filter_map(|key| said[*key].as_str());
                let words = words.collect::<Vec<_>>().join("\n");
                self.log.add(Kind::Notice(Notice::Told(words)));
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
        let anew = message.is_some() && message != self.voice.as_deref();
        self.voice = message.map(str::to_owned);
        self.log.go_on(words, anew, voice);
    }

    fn tool(&mut self, said: &Value) {
        let Some(call) = said["toolCallId"].as_str() else {
            return;
        };
        if let Some(with) = acp::arguments(said) {
            self.given.insert(call.to_owned(), with);
        }
        let id = self
            .log
            .named(&tool_name(call), || Kind::Did(acp::no_tool()));
        self.log.change(id, |kind| {
            if let Kind::Did(tool) = kind {
                acp::tool_told(tool, said);
            }
        });
    }

    /// What it asked leave for and nobody answered is a no.
    fn withdraw(&mut self) {
        for (id, _) in std::mem::take(&mut self.asks) {
            self.out.push(settled(&id, None));
        }
        self.rested_from_asking();
    }

    fn rested_from_asking(&mut self) {
        if self.state == State::Asking && self.asks.is_empty() {
            self.state = State::Working;
        }
    }
}

impl Log {
    fn tool(&self, call: &str) -> Option<Tool> {
        match &self.called(&tool_name(call))?.kind {
            Kind::Did(tool) => Some(tool.clone()),
            _ => None,
        }
    }
}

// The agent picks these names, so they are kept apart from Tisty's own.
fn tool_name(call: &str) -> String {
    format!("tool {call}")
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
