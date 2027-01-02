//! Conversations between a plugin and an agent of the person's. Those that ask the person first are the window's to
//! begin, so from here they are not there.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::Manager;
use tisty_plugin::bridge::{Method, holds};
use tisty_plugin::calls::secrets::PASS;
use tisty_plugin::calls::talks::{
    AgentReady, AgentTakes, TalkAgent, TalkCard, TalkRead, TalkState, TalksCheck, TalksClose,
    TalksFill, TalksGet, TalksList, TalksSend, TalksStop,
};
use tisty_plugin::calls::things::{Opened, Outcome, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::record::Installed;
use tisty_talks::agents::FAMILIAR;
use tisty_talks::open::{Open, Opening, Patience};
use tisty_talks::pieces::By;
use tisty_talks::talk::{self, Beside, Errand, State, Why};

use super::Called;
use crate::Session;
use crate::platform::{Current, Lead};
use crate::plugin_passing::{self, Holding, Reading, Source, SourceKind, Toward, Word};
use crate::plugins::kept::approved::Approved;
use crate::plugins::kept::who::who;
use crate::wiring::talkers::found;

pub mod added;
mod covering;
mod held;
pub mod kept;
pub mod opening;
pub mod settling;
mod told;

use added::{Added, All};
pub use held::Talks;
use held::{Field, Judge, May, Places, Rights, Talking};

/// Long enough for one to begin and say who it is, with the person waiting for the list.
const LOOKED_WITHIN: Duration = Duration::from_secs(20);

pub fn answer(asked: &Called<'_>) -> Result<Value, Fault> {
    let rights = Rights::of(asked.pass.whole());
    if !rights.open {
        return Err(Refused::Off.into());
    }
    let talks = asked.app.state::<Talks>();
    let own = asked.pass.whole().id.as_str();
    let Places { private, rooms } = places(&crate::held(&asked.app.state::<Mutex<Session>>()));
    let args = asked.args;
    match asked.door.name {
        "talks.check" => {
            let TalksCheck {} = read(args)?;
            check(own, &private, &rooms, asked.stopped)
        }
        "talks.list" => list(&talks, own, &private, &read(args)?),
        "talks.get" => get(&talks, own, &read(args)?, &|one, all| {
            passing(asked, one, all)
        }),
        "talks.fill" => fill(&talks, own, read(args)?),
        "talks.send" => {
            let brought = |thing: &Thing| brought(asked, thing);
            let with = Sending {
                private: &private,
                brought: &brought,
                stopped: asked.stopped,
            };
            send(&talks, own, rights, read(args)?, &with)
        }
        "talks.stop" => stop(&talks, own, &read(args)?),
        "talks.close" => close(&talks, own, &private, &read(args)?),
        _ => Err(Refused::Unknown.into()),
    }
}

fn said(value: impl serde::Serialize) -> Result<Value, Fault> {
    serde_json::to_value(value).map_err(|_| Refused::Failed.into())
}

fn done() -> Result<Value, Fault> {
    said(Opened {
        answer: Outcome::Done,
    })
}

fn list(
    talks: &Talks,
    own: &str,
    private: &std::path::Path,
    asked: &TalksList,
) -> Result<Value, Fault> {
    if asked.after.0.is_some() {
        return Err(Fault::invalid("after"));
    }
    let open = talks.of(own);
    let mut all: Vec<TalkCard> = open.iter().map(|one| card(one)).collect();
    let earlier = kept::earlier(private, own);
    let earlier = earlier
        .into_iter()
        .filter(|one| open.iter().all(|open| open.id != one.talk));
    all.extend(earlier.map(|one| TalkCard {
        talk: one.talk,
        agent: one.name,
        title: one.title,
        of: one.of,
        state: TalkState::Closed,
        asks: false,
        resumes: true,
        at: one.at,
    }));
    all.sort_by(|one, other| other.at.cmp(&one.at));
    said(Listed::whole(all))
}

fn card(one: &Talking) -> TalkCard {
    let (state, resumes) = one.open.read(|talk| (talk.state(), talk.can_be_resumed()));
    TalkCard {
        talk: one.id,
        agent: one.name.clone(),
        title: one.title.clone(),
        of: one.of.clone(),
        state: told::state(state),
        asks: one.asks(),
        resumes,
        at: one.at(),
    }
}

/// What the person says of the passwords in those pieces of a conversation.
fn passing(asked: &Called<'_>, one: &Talking, all: &[told::Held]) -> Result<Vec<Word>, Refused> {
    let holding: Vec<Holding> = all
        .iter()
        .map(|held| Holding {
            about: format!("talk {}.{} {}", one.id.0, one.run, held.at),
            title: String::new(),
            found: held.found.clone(),
            keys: Default::default(),
        })
        .collect();
    let from = Source {
        toward: Toward::Read,
        place: format!("talk {}", one.id.0),
        title: one.title.clone().unwrap_or_else(|| one.name.clone()),
        mark: String::new(),
        kind: SourceKind::Talk,
        stays: false,
    };
    let reading = Reading {
        app: asked.app,
        who: who(asked.pass.whole()),
        print: &asked.pass.whole().print,
        passes: holds(asked.pass.whole(), PASS),
        page: asked.page,
        stopped: asked.stopped,
        asking: asked.asking,
    };
    plugin_passing::said_of(reading, &holding, &from)
}

type Says<'a> = &'a dyn Fn(&Talking, &[told::Held]) -> Result<Vec<Word>, Refused>;

fn get(talks: &Talks, own: &str, asked: &TalksGet, says: Says<'_>) -> Result<Value, Fault> {
    let one = talks.one(own, asked.talk)?;
    let after = match &asked.after.0 {
        Some(after) => told_until(after.as_str()).ok_or_else(|| Fault::invalid("after"))?,
        None => (one.run, 0),
    };
    // Opened again since, it is all told from its beginning.
    let then = if after.0 == one.run { after.1 } else { 0 };
    let part = one.open.read(|talk| told::Part::since(talk, then));
    let cover = covering::Cover::new(one.id.0);
    let mut told = part.told(&cover, &|_| Word::Covered);
    let words = says(&one, &told.holding)?;
    if words.iter().any(|word| *word != Word::Covered) {
        let words: HashMap<_, _> = std::iter::zip(&told.holding, words)
            .map(|(held, word)| (held.at, word))
            .collect();
        told = part.told(&cover, &|at| {
            words.get(&at).copied().unwrap_or(Word::Covered)
        });
    }
    let mut value = said(TalkRead {
        talk: one.id,
        state: told.state,
        asks: told.asks && one.asks(),
        items: told.items,
        options: told.options,
        veiled: told.veiled,
        next: told.next.map(|then| format!("{}.{then}", one.run)),
    })?;
    // The window puts them in the person's language and takes this out, before the plugin has it.
    for item in value["items"].as_array_mut().into_iter().flatten() {
        let word = told.said_by_tisty.iter().find(|(id, _)| item["id"] == **id);
        if let Some((_, word)) = word {
            item["word"] = json!(word);
        }
    }
    Ok(value)
}

fn told_until(after: &str) -> Option<(i64, u64)> {
    let (run, then) = after.split_once('.')?;
    Some((run.parse().ok()?, then.parse().ok()?))
}

fn running(one: &Talking) -> Result<(), Refused> {
    match one.open.is_running() {
        true => Ok(()),
        false => Err(Refused::NotRunning),
    }
}

fn fill(talks: &Talks, own: &str, asked: TalksFill) -> Result<Value, Fault> {
    let one = talks.one(own, asked.talk)?;
    running(&one)?;
    one.fill(Field {
        text: asked.text.as_str().to_owned(),
        things: asked.things.0.unwrap_or_default().into_iter().collect(),
    });
    done()
}

struct Sending<'a> {
    private: &'a std::path::Path,
    brought: &'a dyn Fn(&Thing) -> Result<Beside, Fault>,
    stopped: &'a dyn Fn() -> bool,
}

fn send(
    talks: &Talks,
    own: &str,
    rights: Rights,
    asked: TalksSend,
    with: &Sending<'_>,
) -> Result<Value, Fault> {
    if !rights.send {
        return Err(Refused::Off.into());
    }
    let one = talks.one(own, asked.talk)?;
    running(&one)?;
    let things: Vec<Thing> = asked.things.0.unwrap_or_default().into_iter().collect();
    let beside = things
        .iter()
        .map(with.brought)
        .collect::<Result<Vec<_>, _>>()?;
    // Asked at the very moment it goes: a leave taken back while it waited for its turn is no leave.
    let agent = |all: &All| -> Result<Added, Refused> {
        let mut theirs = all.open_to(own);
        let agent = theirs.find(|now| now.id == one.agent).ok_or(Refused::Off)?;
        let asks = agent.asks(&one.program);
        asks.then(|| agent.clone()).ok_or(Refused::Unfit)
    };
    let text = asked.text.as_str();
    let go = || {
        // Only read first: what is refused is no use of it, and does not keep it open.
        one.open
            .read(|talk| talk.may_say(By::Plugin, text, &beside))
            .map_err(not_sent)?;
        one.open.with(|talk| match (with.stopped)() {
            true => Err(Refused::Cancelled),
            false => talk.say(By::Plugin, text, &beside).map_err(not_sent),
        })
    };
    let now = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system());
    let day = now.date();
    let went = added::one_more(with.private, own, day, agent, go).map_err(|_| Refused::Failed)?;
    went.ok_or(Refused::Full)??;
    done()
}

const fn not_sent(why: talk::Refused) -> Refused {
    match why {
        talk::Refused::Closed => Refused::NotRunning,
        talk::Refused::Busy => Refused::Busy,
        talk::Refused::Unchecked => Refused::Unfit,
        talk::Refused::Enough => Refused::Full,
        talk::Refused::NoPictures => Refused::Absent,
        talk::Refused::TooLong => Refused::TooBig,
        talk::Refused::Missing => Refused::Missing,
    }
}

/// What a thing says, read as the plugin itself would read it: naming one gives no right over it.
fn brought(asked: &Called<'_>, thing: &Thing) -> Result<Beside, Fault> {
    let (method, args) = match thing {
        Thing::Text { text } => return Ok(Beside::Text(text.as_str().to_owned())),
        Thing::Doc {
            doc,
            entry: None,
            version: None,
        } => (Method::DocsGet, json!({ "id": doc })),
        Thing::Task { task } => (Method::TasksGet, json!({ "id": task })),
        _ => return Err(Refused::Absent.into()),
    };
    let session = asked.app.state::<Mutex<Session>>();
    let read = crate::plugin_bridge::call_until(
        &session,
        asked.pass.whole(),
        method,
        &args,
        asked.stopped,
    )?;
    Ok(Beside::Text(read.to_string()))
}

fn stop(talks: &Talks, own: &str, asked: &TalksStop) -> Result<Value, Fault> {
    let one = talks.one(own, asked.talk)?;
    running(&one)?;
    // With nothing being answered it would only say no, in the person's place, to what the agent asks them.
    if one.open.read(|talk| talk.answers().is_some()) {
        one.open.with(|talk| {
            if talk.answers().is_some() {
                talk.stop();
            }
        });
    }
    done()
}

fn close(
    talks: &Talks,
    own: &str,
    private: &std::path::Path,
    asked: &TalksClose,
) -> Result<Value, Fault> {
    match talks.one(own, asked.talk) {
        Ok(one) => one.open.close(),
        Err(_)
            if kept::earlier(private, own)
                .iter()
                .any(|one| one.talk == asked.talk) => {}
        Err(why) => return Err(why.into()),
    }
    done()
}

/// Each one is started for a moment, only to hear who it is and whether the person is in.
fn check(
    own: &str,
    private: &std::path::Path,
    rooms: &std::path::Path,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    let known = added::all(private).map_err(|_| Refused::Failed)?;
    // Empty and of this look alone: what is found where an agent starts tells it how to behave.
    let room = rooms.join(format!("look-{}", ulid::Ulid::generate()));
    std::fs::create_dir_all(&room).map_err(|_| Refused::Failed)?;
    let mut all = Vec::new();
    for one in known.open_to(own) {
        if stopped() {
            break;
        }
        all.push(checked(one, &room, stopped));
    }
    let _ = std::fs::remove_dir_all(&room);
    if stopped() {
        return Err(Refused::Cancelled.into());
    }
    let words: Vec<&str> = all.iter().map(|(_, word)| *word).collect();
    let agents: Vec<&TalkAgent> = all.iter().map(|(agent, _)| agent).collect();
    let mut value = json!({ "items": agents, "next": null });
    for (at, word) in words.into_iter().enumerate() {
        value["items"][at]["word"] = json!(word);
    }
    Ok(value)
}

fn checked(
    one: &Added,
    room: &std::path::Path,
    stopped: &dyn Fn() -> bool,
) -> (TalkAgent, &'static str) {
    let mut agent = TalkAgent {
        agent: one.id.clone(),
        name: one.name.clone(),
        ready: AgentReady::Lacking,
        takes: Vec::new(),
        asks: false,
        said: String::new(),
    };
    let Some(program) = found(&one.command) else {
        return (agent, "lacking");
    };
    let Some(seen) = Seen::of(program.clone(), &one.args, room, stopped) else {
        return (agent, "not-started");
    };
    // The plugin is told so only when the person tried this very command and saw it too.
    agent.asks = seen.asks && one.asks(&program);
    agent
        .takes
        .extend(seen.resumes.then_some(AgentTakes::Resume));
    let line = |client| tisty_core::api::mcp::resuming::clients().any(|one| one == client);
    let line = seen.resumes && seen.client.is_some_and(line);
    agent.takes.extend(line.then_some(AgentTakes::HandOff));
    agent
        .takes
        .extend(seen.images.then_some(AgentTakes::Images));
    let (ready, word) = seen.stands();
    agent.ready = ready;
    (agent, word)
}

/// What an agent says of itself when it is started for a moment, with no message spent.
struct Seen {
    state: State,
    name: Option<String>,
    client: Option<&'static str>,
    resumes: bool,
    images: bool,
    /// Whether Tisty knows how to tell that it asks first.
    asks: bool,
}

impl Seen {
    fn of(
        program: std::path::PathBuf,
        args: &[String],
        room: &std::path::Path,
        stopped: &dyn Fn() -> bool,
    ) -> Option<Self> {
        let opening = Opening {
            knows: &FAMILIAR,
            program,
            args: args.to_vec(),
            room: room.to_path_buf(),
            errand: Errand::Look,
            patience: Patience {
                begins: LOOKED_WITHIN,
                ..Patience::default()
            },
        };
        let lead = |command| Current.led(command);
        let open = Open::begin(opening, &lead, Box::new(|| {})).ok()?;
        while open.is_running() {
            if stopped() {
                open.end();
                open.wait();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Some(open.read(|talk| Self {
            state: talk.state(),
            name: talk.name().map(str::to_owned),
            client: talk.client(),
            resumes: talk.can_be_resumed(),
            images: talk.takes_pictures(),
            asks: talk.can_be_checked(),
        }))
    }

    const fn stands(&self) -> (AgentReady, &'static str) {
        match self.state {
            State::Closed(Why::Done) => (AgentReady::Unsure, "unsure"),
            State::Closed(Why::SignedOut) => (AgentReady::SignedOut, "signed-out"),
            _ => (AgentReady::Lacking, "not-started"),
        }
    }
}

/// Goes with the rest of what the plugin keeps, and never before.
pub fn forget(private: &std::path::Path, plugin: &str) -> std::io::Result<()> {
    kept::forget(private, plugin)?;
    added::forget(private, plugin)
}

/// Another package takes its place. Unless both were reviewed it may be of anybody, so it begins with no agent. Gives back
/// those the one before had, for when it stays after all.
pub fn replaced(
    private: &std::path::Path,
    was: &Installed,
    by: &Installed,
) -> std::io::Result<Vec<String>> {
    let rule = tisty_plugin::permission::rule_of("talks.open");
    let reviewed = |one: &Installed| rule.is_some_and(|rule| one.provenance.allows(rule));
    if reviewed(was) && reviewed(by) {
        return Ok(Vec::new());
    }
    added::taken_from(private, &by.id)
}

/// The one that was to be replaced stays, with the agents it had.
pub fn stayed(private: &std::path::Path, plugin: &str, had: &[String]) {
    if !had.is_empty() {
        let _ = added::change(private, |all| {
            for one in all.agents.iter_mut().filter(|one| had.contains(&one.id)) {
                one.plugins.insert(plugin.to_owned());
            }
        });
    }
}

/// Where each conversation keeps what it needs, on this computer alone.
fn places(session: &Session) -> Places {
    Places {
        private: session.paths.private(),
        rooms: session.paths.plugin_talks(),
    }
}

/// What a plugin may do now, by what the person let it and not by what it had when it began.
fn judge(app: &tauri::AppHandle, private: std::path::PathBuf) -> Judge {
    let app = app.clone();
    // Read while the person writes it, it may fail for a moment, and that takes nothing back.
    let last = Mutex::new(added::all(&private).unwrap_or_default());
    Arc::new(move |one| {
        let record: Option<Installed> = app.state::<Approved>().record(&one.plugin);
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Ok(now) = added::all(&private) {
            *last = now;
        }
        May {
            rights: record.as_ref().map(Rights::of).unwrap_or_default(),
            agent: with(&last, one),
        }
    })
}

fn with(all: &All, one: &Talking) -> Option<Added> {
    let mut theirs = all.open_to(&one.plugin);
    theirs.find(|now| now.id == one.agent).cloned()
}
