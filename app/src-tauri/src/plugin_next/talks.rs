//! Conversations between a plugin and an agent of the person's. Those that ask the person first are the window's to
//! begin, so from here they are not there.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::Manager;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::talks::{
    AgentReady, AgentTakes, TalkAgent, TalkCard, TalkRead, TalkState, TalksCheck, TalksClose,
    TalksFill, TalksGet, TalksList, TalksSend, TalksStop,
};
use tisty_plugin::calls::things::{Opened, Outcome, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::record::Installed;
use tisty_talks::open::{Open, Opening, Patience};
use tisty_talks::pieces::By;
use tisty_talks::talk::{self, Beside, Errand, State, Why};

use super::Asked;
use crate::Session;
use crate::platform::{Current, Lead};
use crate::plugin_bridge::Approved;
use crate::wiring::talkers::{Talker, talkers};

mod covering;
mod held;
pub mod kept;
pub mod opening;
mod told;

pub use held::Talks;
use held::{Field, Places, Rights, Talking};

/// Long enough for one to begin and say who it is, with the person waiting for the list.
const LOOKED_WITHIN: Duration = Duration::from_secs(20);

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let rights = Rights::of(asked.record);
    if !rights.open {
        return Err(Refused::Off.into());
    }
    let talks = asked.app.state::<Talks>();
    let own = asked.record.id.as_str();
    let Places { private, rooms } = places(&crate::held(&asked.app.state::<Mutex<Session>>()));
    let args = asked.args;
    match asked.door.name {
        "talks.check" => {
            let TalksCheck {} = read(args)?;
            check(&rooms, asked.stopped)
        }
        "talks.list" => list(&talks, own, &private, &read(args)?),
        "talks.get" => get(&talks, own, rights, &read(args)?),
        "talks.fill" => fill(&talks, own, read(args)?),
        "talks.send" => {
            let brought = |thing: &Thing| brought(asked, thing);
            send(&talks, own, rights, read(args)?, &brought, asked.stopped)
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
    let (state, asks, resumes) = one
        .open
        .read(|talk| (talk.state(), talk.asks_first(), talk.can_be_resumed()));
    TalkCard {
        talk: one.id,
        agent: one.name.clone(),
        title: one.title.clone(),
        of: one.of.clone(),
        state: told::state(state),
        asks,
        resumes,
        at: one.at(),
    }
}

fn get(talks: &Talks, own: &str, rights: Rights, asked: &TalksGet) -> Result<Value, Fault> {
    let one = talks.one(own, asked.talk)?;
    let after = match &asked.after.0 {
        Some(after) => told_until(after.as_str()).ok_or_else(|| Fault::invalid("after"))?,
        None => (one.run, 0),
    };
    // Opened again since, it is all told from its beginning.
    let then = if after.0 == one.run { after.1 } else { 0 };
    let part = one.open.read(|talk| told::Part::since(talk, then));
    let told = part.told(&covering::Cover::new(rights.keys, one.id.0));
    let mut value = said(TalkRead {
        talk: one.id,
        state: told.state,
        asks: told.asks,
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

fn send(
    talks: &Talks,
    own: &str,
    rights: Rights,
    asked: TalksSend,
    brought: &dyn Fn(&Thing) -> Result<Beside, Fault>,
    stopped: &dyn Fn() -> bool,
) -> Result<Value, Fault> {
    if !rights.send {
        return Err(Refused::Off.into());
    }
    let one = talks.one(own, asked.talk)?;
    running(&one)?;
    let things: Vec<Thing> = asked.things.0.unwrap_or_default().into_iter().collect();
    let beside = things.iter().map(brought).collect::<Result<Vec<_>, _>>()?;
    // Asked at the very moment it goes: a leave taken back while it waited for its turn is no leave.
    one.open.with(|talk| match stopped() {
        true => Err(Refused::Cancelled),
        false => talk
            .say(By::Plugin, asked.text.as_str(), &beside)
            .map_err(not_sent),
    })?;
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
fn brought(asked: &Asked<'_>, thing: &Thing) -> Result<Beside, Fault> {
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
    let read =
        crate::plugin_bridge::call_until(&session, asked.record, method, &args, asked.stopped)?;
    Ok(Beside::Text(read.to_string()))
}

fn stop(talks: &Talks, own: &str, asked: &TalksStop) -> Result<Value, Fault> {
    let one = talks.one(own, asked.talk)?;
    running(&one)?;
    // With nothing being answered it would only say no, in the person's place, to what the agent asks them.
    one.open.with(|talk| {
        if talk.answers().is_some() {
            talk.stop();
        }
    });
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
fn check(rooms: &std::path::Path, stopped: &dyn Fn() -> bool) -> Result<Value, Fault> {
    // Empty and of this look alone: what is found where an agent starts tells it how to behave.
    let room = rooms.join(format!("look-{}", ulid::Ulid::generate()));
    std::fs::create_dir_all(&room).map_err(|_| Refused::Failed)?;
    let mut all = Vec::new();
    for one in talkers() {
        if stopped() {
            break;
        }
        all.push(checked(&one, &room, stopped));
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
    one: &Talker,
    room: &std::path::Path,
    stopped: &dyn Fn() -> bool,
) -> (TalkAgent, &'static str) {
    let mut agent = TalkAgent {
        agent: one.way.client.to_owned(),
        name: one.name.clone(),
        ready: AgentReady::Lacking,
        takes: Vec::new(),
        asks: false,
        said: String::new(),
    };
    let Some(program) = one.program.clone() else {
        return (agent, "lacking");
    };
    let opening = Opening {
        way: one.way,
        program,
        room: room.to_path_buf(),
        errand: Errand::Look,
        patience: Patience {
            begins: LOOKED_WITHIN,
            ..Patience::default()
        },
    };
    let Ok(open) = Open::begin(opening, &|command| Current.led(command), Box::new(|| {})) else {
        return (agent, "not-started");
    };
    while open.is_running() {
        if stopped() {
            open.end();
            open.wait();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let (state, resumes, images, asks) = open.read(|talk| {
        (
            talk.state(),
            talk.can_be_resumed(),
            talk.takes_pictures(),
            talk.can_be_checked(),
        )
    });
    agent.asks = asks;
    agent.takes.extend(resumes.then_some(AgentTakes::Resume));
    let line = tisty_core::api::mcp::resuming::clients().any(|client| client == one.way.client);
    agent
        .takes
        .extend((resumes && line).then_some(AgentTakes::HandOff));
    agent.takes.extend(images.then_some(AgentTakes::Images));
    let (ready, word) = match state {
        State::Closed(Why::Done) => (AgentReady::Unsure, "unsure"),
        State::Closed(Why::SignedOut) => (AgentReady::SignedOut, "signed-out"),
        _ => (AgentReady::Lacking, "not-started"),
    };
    agent.ready = ready;
    (agent, word)
}

/// Where each conversation keeps what it needs, on this computer alone.
fn places(session: &Session) -> Places {
    Places {
        private: session.paths.private(),
        rooms: session.paths.plugin_talks(),
    }
}

/// What a plugin may do now, by what the person let it and not by what it had when it began.
fn judge(app: &tauri::AppHandle) -> Arc<dyn Fn(&str) -> Rights + Send + Sync> {
    let app = app.clone();
    Arc::new(move |plugin| {
        let record: Option<Installed> = app.state::<Approved>().record(plugin);
        record.as_ref().map(Rights::of).unwrap_or_default()
    })
}
