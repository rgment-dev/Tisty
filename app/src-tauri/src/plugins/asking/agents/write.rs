use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde_json::Value;
use tisty_core::api::documents::docs;
use tisty_core::api::syncing::agents::{self, Card, Gate, Kind, Ledger, Seen};
use tisty_core::api::syncing::linked as files;
use tisty_core::event::Whence;
use tisty_core::model::FolderId;
use tisty_core::{Op, State};
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::agents::{
    AgentsAddLead, AgentsCopyRule, AgentsCreateRule, AgentsCreateSkill, AgentsMoveSkill,
    AgentsResolveShort, AgentsSetHere, LONGEST_ABOUT, ShortAnswer,
};
use tisty_plugin::calls::{Cause, Fault, Text, json as said, read};

use super::header::{self, Header};
use super::wording::level;
use crate::answers::agent_docs::{global_folder, rule_for_all, rule_made};
use crate::answers::agent_rule_copy::{self, copying};
use crate::answers::agent_skills::{self, Moving};
use crate::answers::agents_draft::{Drafts, UNMADE};
use crate::answers::agents_drop;
use crate::answers::agents_foreseen::{self as foreseeing, Aside, Expected, Left, Touched};
use crate::answers::agents_homes::Rooms;
use crate::answers::agents_ledger;
use crate::answers::agents_readers::Written as Laid;
use crate::answers::agents_sync::{self, bodies, gated, rewritten_by};
use crate::answers::papers::writable;
use crate::plugin_bridge::Refused;
use crate::plugins::Pass;
use crate::plugins::asking::LetIn;
use crate::plugins::asking::changed::{Looked, asked_in_part, asked_whole};
use crate::plugins::kept::found::folders_up;
use crate::plugins::kept::why::because;
use crate::wiring::agents::{self as places, Homes, Stance};
use crate::wiring::skill_readers;
use crate::{Refusal, Session, held};
use odd::Odd;

#[cfg(tisty_flag = "plugin_api_next")]
mod founded;
#[cfg(tisty_flag = "plugin_api_next")]
mod mirrored;
mod odd;
#[cfg(tisty_flag = "plugin_api_next")]
mod shelved;
mod sorting;
#[cfg(tisty_flag = "plugin_api_next")]
mod worded;
#[cfg(tisty_flag = "plugin_api_next")]
pub use worded::{foretold, shown};
#[cfg(tisty_flag = "plugin_api_next")]
mod weighed;
#[cfg(tisty_flag = "plugin_api_next")]
pub use weighed::{Weighed, agreed_in, landed, named_as, opens, waits, weighed};

const DOCS: &str = "docs.read";
const OWN: &str = "tisty";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Wish {
    Here {
        file: String,
        here: bool,
    },
    Lead,
    Rule {
        to: String,
    },
    Copy {
        file: String,
        to: String,
    },
    Skill {
        name: String,
        about: String,
        to: String,
        everyone: bool,
    },
    Move {
        file: String,
        to: String,
    },
    Give {
        files: Vec<String>,
    },
    Leave {
        files: Vec<String>,
    },
    Header(Header),
    /// What a call over documents would write in those of assistants.
    #[cfg(tisty_flag = "plugin_api_next")]
    Words(worded::Asked),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Rule {
    into: Option<String>,
    was: String,
    now: String,
}

/// A file of the change that stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Untouched {
    at: String,
    why: Left,
}

#[derive(Debug, Clone, PartialEq)]
struct Change {
    wish: Wish,
    title: Option<String>,
    titles: Vec<String>,
    to: Option<String>,
    /// Every document of a skill that leaves this computer, whose copies go with it.
    quits: BTreeSet<String>,
    prints: BTreeMap<String, String>,
    loses: Vec<String>,
    touched: Vec<Touched>,
    rule: Option<Rule>,
    loose: Vec<String>,
    untouched: Vec<Untouched>,
    everywhere: bool,
    /// Tisty writes no file of an assistant after it.
    saves_only: bool,
    odd: Vec<Odd>,
    #[cfg(tisty_flag = "plugin_api_next")]
    docs: Vec<crate::plugins::asking::writing::many::Rewritten>,
    /// None of them applies on this computer.
    #[cfg(tisty_flag = "plugin_api_next")]
    elsewhere: bool,
    #[cfg(tisty_flag = "plugin_api_next")]
    beyond: Option<worded::Beyond>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind", rename = "agents")]
struct Question {
    ticket: String,
    print: String,
    does: &'static str,
    title: Option<String>,
    titles: Vec<String>,
    to: Option<String>,
    loses: Vec<String>,
    rule: Option<Looked>,
    files: Vec<Reached>,
    loose: Vec<String>,
    untouched: Vec<Untouched>,
    everywhere: bool,
    /// Tisty writes no file of an assistant after it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    saves_only: bool,
    /// What a new one says that Tisty would not write by itself.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    odd: Vec<Odd>,
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    docs: Vec<Looked>,
    /// The folder each goes to, when it goes to another.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    goes: Vec<sorting::Goes>,
    /// None of them applies on this computer.
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    elsewhere: bool,
    /// It talks or talked with an agent, so what it asks may come from one.
    #[cfg(tisty_flag = "plugin_api_next")]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    talks: bool,
}

#[derive(Debug, Serialize)]
struct Reached {
    assistant: String,
    #[serde(flatten)]
    looked: Looked,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Written {
    pub id: Option<String>,
    pub left: Vec<String>,
    /// Names what the one document it changed says now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub print: Option<String>,
}

static WAITING: Mutex<BTreeMap<String, (String, Change)>> = Mutex::new(BTreeMap::new());

struct Desk<'a> {
    session: &'a Session,
    pass: &'a Pass,
    homes: &'a Homes,
    ledger: Ledger,
    gate: Gate,
    /// Tisty itself keeps the files of assistants up to date here.
    rounds: bool,
}

impl Wish {
    const fn does(&self) -> &'static str {
        match self {
            Self::Here { here: true, .. } => "applies",
            Self::Here { here: false, .. } => "leaves",
            Self::Lead => "leads",
            Self::Rule { .. } => "makes",
            Self::Copy { .. } => "copies",
            Self::Skill { .. } => "starts",
            Self::Move { .. } => "moves",
            Self::Give { .. } | Self::Leave { .. } => "gives",
            Self::Header(_) => "heads",
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Words(_) => "words",
        }
    }

    /// What opens those documents to it beside being let read them.
    #[cfg(tisty_flag = "plugin_api_next")]
    const fn opens(&self) -> Option<&'static str> {
        match self {
            Self::Words(asked) => Some(asked.opens()),
            _ => None,
        }
    }

    fn method(&self) -> Method {
        match self {
            Self::Here { .. } => Method::AgentsSetHere,
            Self::Lead => Method::AgentsAddLead,
            Self::Rule { .. } => Method::AgentsCreateRule,
            Self::Copy { .. } => Method::AgentsCopyRule,
            Self::Skill { .. } => Method::AgentsCreateSkill,
            Self::Move { .. } => Method::AgentsMoveSkill,
            Self::Give { .. } | Self::Leave { .. } => Method::AgentsResolveShort,
            Self::Header(_) => Method::AgentsSetHeader,
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::Words(asked) => asked.method,
        }
    }
}

pub const fn answers(method: Method) -> bool {
    matches!(
        method,
        Method::AgentsSetHere
            | Method::AgentsAddLead
            | Method::AgentsCreateRule
            | Method::AgentsCopyRule
            | Method::AgentsCreateSkill
            | Method::AgentsMoveSkill
            | Method::AgentsResolveShort
            | Method::AgentsSetHeader
    )
}

pub fn answered(
    session: &Mutex<Session>,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    method: Method,
    args: &Value,
) -> Result<Value, Fault> {
    let mut session = held(session);
    session.reload().map_err(|_| Refused::Failed)?;
    let wish = wished(method, args)?;
    let desk = Desk::over(&session, pass, homes, here);
    let Some(change) = desk.worked_out(wish)? else {
        return Ok(said(&Looked::Settled)?);
    };
    let ticket = ulid::Ulid::generate().to_string();
    #[cfg_attr(not(tisty_flag = "plugin_api_next"), expect(unused_mut))]
    let mut question = question(&ticket, homes, &change)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        question.talks = pass.converses();
    }
    waiting().insert(pass.id().to_owned(), (ticket, change));
    Ok(said(&question)?)
}

fn assistant_of(to: &str) -> Result<Option<String>, Refused> {
    if to == agents::GLOBAL {
        return Ok(None);
    }
    let one = places::assistant(to).ok_or(Refused::Invalid)?;
    Ok(Some(one.name.to_owned()))
}

fn wished(method: Method, args: &Value) -> Result<Wish, Fault> {
    Ok(match method {
        Method::AgentsSetHere => {
            let AgentsSetHere { id, here } = read(args)?;
            Wish::Here {
                file: id.into_string(),
                here,
            }
        }
        Method::AgentsAddLead => {
            let AgentsAddLead {} = read(args)?;
            Wish::Lead
        }
        Method::AgentsCreateRule => {
            let AgentsCreateRule { to } = read(args)?;
            Wish::Rule {
                to: to.into_string(),
            }
        }
        Method::AgentsCopyRule => {
            let AgentsCopyRule { id, to } = read(args)?;
            Wish::Copy {
                file: id.into_string(),
                to: to.into_string(),
            }
        }
        Method::AgentsCreateSkill => {
            let asked: AgentsCreateSkill = read(args)?;
            Wish::Skill {
                name: asked.name.into_string(),
                about: asked.about,
                to: level(asked.to).to_owned(),
                everyone: asked.everyone.0.unwrap_or(true),
            }
        }
        // One at a time: the person reads what moves of a skill, and a list would hide the second behind the first.
        Method::AgentsMoveSkill => {
            let AgentsMoveSkill { id: file, to } = read(args)?;
            Wish::Move {
                file: file.into_string(),
                to: level(to).to_owned(),
            }
        }
        Method::AgentsResolveShort => {
            let AgentsResolveShort { ids, answer } = read(args)?;
            let files: Vec<String> = ids.into_iter().map(Text::into_string).collect();
            let each: BTreeSet<&String> = files.iter().collect();
            if files.is_empty() || each.len() != files.len() {
                return Err(Fault::invalid("ids"));
            }
            match answer {
                ShortAnswer::Give => Wish::Give { files },
                ShortAnswer::Leave => Wish::Leave { files },
            }
        }
        Method::AgentsSetHeader => Wish::Header(Header::asked(args)?),
        #[cfg(tisty_flag = "plugin_api_next")]
        method if worded::answers(method) => Wish::Words(worded::Asked {
            tries: false,
            method,
            args: args.clone(),
        }),
        _ => return Err(Refused::Unknown.into()),
    })
}

fn looked(ticket: &str, at: &Path, sides: (Option<&[u8]>, Option<&[u8]>)) -> Looked {
    let does = match sides {
        (None, _) => "makes",
        (Some(_), Some(_)) => "changes",
        (Some(_), None) => "removes",
    };
    // A copy as Tisty wrote it, kept as a backup: its length is no reason to refuse to take it away.
    match sides.1 {
        None => asked_in_part(ticket, does, at, None, sides),
        Some(_) => asked_whole(ticket, does, at, None, sides),
    }
}

/// What writing Tisty's skill over the one the assistant had would do, file by file.
pub(super) fn replacing(
    ticket: &str,
    title: &str,
    assistant: &str,
    all: &[Laid],
) -> impl Serialize + use<> {
    let print = all
        .iter()
        .map(|one| format!("{:?}", (&one.at, &one.was, &one.will)));
    Question {
        ticket: ticket.to_owned(),
        print: files::printed(print.collect::<Vec<_>>().join("\0").as_bytes()),
        does: "replaces",
        title: Some(title.to_owned()),
        titles: Vec::new(),
        to: Some(called(assistant)),
        loses: Vec::new(),
        rule: None,
        files: all
            .iter()
            .map(|one| {
                let sides = (one.was.as_deref(), one.will.as_deref());
                Reached {
                    assistant: called(&one.assistant),
                    looked: looked(ticket, &one.at, sides).with_veils(),
                }
            })
            .collect(),
        loose: Vec::new(),
        untouched: Vec::new(),
        everywhere: false,
        saves_only: false,
        odd: Vec::new(),
        goes: Vec::new(),
        #[cfg(tisty_flag = "plugin_api_next")]
        docs: Vec::new(),
        #[cfg(tisty_flag = "plugin_api_next")]
        elsewhere: false,
        #[cfg(tisty_flag = "plugin_api_next")]
        talks: false,
    }
}

fn question(ticket: &str, homes: &Homes, change: &Change) -> Result<Question, Refused> {
    let touched = change.touched.iter();
    let files = touched
        .map(|one| {
            let sides = (one.was.as_deref(), one.will.as_deref());
            Reached {
                assistant: called(&one.assistant),
                looked: looked(ticket, &one.at, sides),
            }
        })
        .collect();
    let rule = match &change.rule {
        Some(rule) => {
            let words = |body: &str| match Card::of(body).filter(|card| card.kind == Kind::Hook) {
                Some(card) => Ok(header::runs(&card).into_bytes()),
                None => agents::rendered(body).map_err(|_| Refused::Unfit),
            };
            let (was, now) = (words(&rule.was)?, words(&rule.now)?);
            let sides = (Some(was.as_slice()), Some(now.as_slice()));
            let whole = asked_whole(ticket, "takes", Path::new(""), None, sides);
            let too_long = matches!(whole, Looked::Ask { whole: Some(_), .. });
            Some(match (&change.wish, too_long) {
                // Read whole, the one line that changes would go by unseen.
                (Wish::Header(_), true) => {
                    let sides = (Some(header::above(&was)), Some(header::above(&now)));
                    asked_in_part(ticket, "takes", Path::new(""), None, sides)
                }
                _ => whole,
            })
        }
        #[cfg(tisty_flag = "plugin_api_next")]
        None => worded::whole(ticket, change),
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        None => None,
    };
    let print = printed(homes, change);
    Ok(Question {
        ticket: ticket.to_owned(),
        print,
        does: match (&change.rule, change.quits.is_empty()) {
            (_, false) => "quits",
            (Some(rule), _) if is_hook(&rule.now) => "retimes",
            #[cfg(tisty_flag = "plugin_api_next")]
            _ if change.beyond.is_some() => {
                change.beyond.as_ref().map_or("words", worded::Beyond::does)
            }
            _ => change.wish.does(),
        },
        title: change.title.clone(),
        titles: change.titles.clone(),
        to: change.to.clone(),
        loses: change.loses.clone(),
        rule,
        files,
        loose: change.loose.clone(),
        untouched: change.untouched.clone(),
        everywhere: change.everywhere,
        saves_only: change.saves_only,
        odd: change.odd.clone(),
        #[cfg(tisty_flag = "plugin_api_next")]
        docs: worded::looks(ticket, change),
        goes: sorting::told(change).to_vec(),
        #[cfg(tisty_flag = "plugin_api_next")]
        elsewhere: change.elsewhere,
        #[cfg(tisty_flag = "plugin_api_next")]
        talks: false,
    })
}

fn printed(homes: &Homes, change: &Change) -> String {
    let side = |bytes: &Option<Vec<u8>>| bytes.as_deref().map(files::printed).unwrap_or_default();
    let mut all = vec![format!("{:?}", change.wish)];
    for one in &change.touched {
        all.extend([
            places::shown_home(homes, &one.at),
            side(&one.was),
            side(&one.will),
        ]);
    }
    if let Some(rule) = &change.rule {
        all.push(docs::print_of_text(&rule.now));
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    for one in &change.docs {
        all.push(docs::print_of_text(&one.whole));
    }
    all.extend(sorting::told(change).iter().map(|one| format!("{one:?}")));
    files::printed(all.join("\0").as_bytes())
}

fn called(id: &str) -> String {
    places::assistant(id)
        .map(|one| one.name)
        .or_else(|| skill_readers::reader_name(id))
        .unwrap_or(id)
        .to_owned()
}

impl<'a> Desk<'a> {
    fn over(session: &'a Session, pass: &'a Pass, homes: &'a Homes, here: &str) -> Self {
        let mut ledger = agents_ledger::open(&session.paths, here);
        let gate = gated(session, &ledger);
        let rounds = agents_sync::agents_write(session) && ledger.consented();
        // Never kept: without it, nobody would be told that other words stand where a document goes.
        ledger.consent(true);
        Self {
            session,
            pass,
            homes,
            ledger,
            gate,
            rounds,
        }
    }

    fn kept_up(&self) -> Result<(), Fault> {
        match self.rounds {
            true => Ok(()),
            false => Err(Refused::AgentsOff.into()),
        }
    }

    fn worked_out(&self, wish: Wish) -> Result<Option<Change>, Fault> {
        if answers(wish.method()) {
            self.kept_up()?;
        }
        Ok(match wish.clone() {
            Wish::Here { file, here } => self.choice(wish, &file, here)?,
            Wish::Lead => self.lead(wish)?,
            Wish::Rule { to } => Some(self.made(wish, &to)?),
            Wish::Copy { file, to } => Some(self.copy(wish, &file, &to)?),
            Wish::Skill {
                name,
                about,
                to,
                everyone,
            } => Some(self.skill(wish, &name, &about, &to, everyone)?),
            Wish::Move { file, to } => self.moved(wish, &[file], &to)?,
            Wish::Give { files } => {
                self.falls_short(&files)?;
                self.moved(wish, &files, agents::GLOBAL)?
            }
            Wish::Leave { files } => {
                self.falls_short(&files)?;
                None
            }
            Wish::Header(asked) => self.headed(wish, &asked)?,
            #[cfg(tisty_flag = "plugin_api_next")]
            Wish::Words(asked) => self.worded(wish, &asked)?,
        })
    }

    fn choice(&self, wish: Wish, file: &str, here: bool) -> Result<Option<Change>, Refused> {
        let card = self.carried(file)?;
        if matches!(card.kind, Kind::Hook | Kind::Memory) {
            return Err(Refused::Unfit);
        }
        self.awake(&card.level)?;
        let seen = self.gate.seen(file).ok_or(Refused::Missing)?;
        if !stands_here(seen) {
            return Err(Refused::Unfit);
        }
        let goes = || places::stance(self.homes, &self.gate, &self.ledger, file) == Stance::Goes;
        if !here && card.kind == Kind::Skill && seen == Seen::Admitted && goes() {
            return self.quits(wish, file).map(Some);
        }
        let one = foreseeing::here(self.session, self.homes, &self.ledger, file, here);
        if here && one.held.contains(file) {
            return Err(Refused::Unfit);
        }
        let already = match here {
            true => seen == Seen::Admitted,
            false => seen == Seen::DeclinedHere,
        };
        if already && one.touched.is_empty() {
            return Ok(None);
        }
        let title = Some(agent_skills::whole_called(self.session, file));
        let one = one.into();
        let untouched = match here {
            true => self.untouched(&one, &[file]),
            false => Vec::new(),
        };
        let mut change = self.over_files(wish, title, None, one)?;
        change.untouched = untouched;
        Ok(Some(change))
    }

    // An applied skill leaves whole, and the copies nobody changed go with it.
    fn quits(&self, wish: Wish, file: &str) -> Result<Change, Refused> {
        let (session, homes) = (self.session, self.homes);
        let mine = places::sides(homes, &self.gate, file).mine;
        for doc in &mine {
            self.carried(doc)?;
        }
        let one = foreseeing::without(session, homes, &self.ledger, &mine);
        let after = one.after().clone();
        let (freed, stays) = match self.ledger.went_over() {
            true => (Vec::new(), Vec::new()),
            false => {
                let freed = agents_drop::freed_by(session, homes, &after, &mine);
                let stays = agents_drop::staying(session, homes, &after, &mine, &freed);
                (freed, stays)
            }
        };
        let title = Some(agent_skills::whole_called(self.session, file));
        let mut change = self.over_files(wish, title, None, one.into())?;
        for doc in &mine {
            change.prints.insert(doc.clone(), self.print_of(doc)?);
        }
        for (one, target) in freed {
            if one.changed {
                change.untouched.push(self.stays(&target.at, Left::Changed));
                continue;
            }
            change.touched.push(Touched {
                was: Some(std::fs::read(&target.at).map_err(|_| Refused::Failed)?),
                will: None,
                assistant: target.assistant,
                at: target.at,
            });
        }
        #[cfg(tisty_flag = "plugin_api_next")]
        mirrored::told(self, &mine, &mut change)?;
        for (at, paused) in stays {
            match paused {
                true => change.untouched.push(self.stays(&at, Left::Paused)),
                false => change.loose.push(places::shown_home(homes, &at)),
            }
        }
        change.quits = mine;
        Ok(change)
    }

    fn stays(&self, at: &Path, why: Left) -> Untouched {
        Untouched {
            at: places::shown_home(self.homes, at),
            why,
        }
    }

    fn lead(&self, wish: Wish) -> Result<Option<Change>, Refused> {
        let one = foreseeing::led_again(self.session, self.homes, &self.ledger);
        match one.touched.is_empty() {
            true => Ok(None),
            false => self.over_files(wish, None, None, one.into()).map(Some),
        }
    }

    fn made(&self, wish: Wish, to: &str) -> Result<Change, Refused> {
        let level = self.rules_of(to)?;
        self.globals_reached()?;
        if to != agents::GLOBAL && rule_for_all(self.session, to).is_none() {
            return Err(Refused::Unfit);
        }
        Ok(Change {
            wish,
            title: None,
            titles: Vec::new(),
            to: level,
            quits: BTreeSet::new(),
            prints: BTreeMap::new(),
            loses: Vec::new(),
            touched: Vec::new(),
            rule: None,
            loose: Vec::new(),
            untouched: Vec::new(),
            everywhere: false,
            saves_only: !self.rounds,
            odd: Vec::new(),
            #[cfg(tisty_flag = "plugin_api_next")]
            docs: Vec::new(),
            #[cfg(tisty_flag = "plugin_api_next")]
            elsewhere: false,
            #[cfg(tisty_flag = "plugin_api_next")]
            beyond: None,
        })
    }

    fn copy(&self, wish: Wish, file: &str, to: &str) -> Result<Change, Fault> {
        self.carried(file)?;
        if !self.gate.seen(file).is_some_and(stands_here) {
            return Err(Refused::Unfit.into());
        }
        let level = self.rules_of(to)?;
        let copying =
            copying(self.session, self.homes, file, to).map_err(|why| match why.code {
                "agentNoPlace" => Refused::Missing.into(),
                "cannotWrite" => Refused::Failed.into(),
                _ => because(Refused::Unfit, why),
            })?;
        let drafts = match &copying.into {
            Some(into) => {
                self.carried(into)?;
                self.free(into)?;
                Drafts::over(self.session).rewritten(into, &copying.now)
            }
            None => Drafts::over(self.session).made(&copying.now, self.globals_reached()?),
        };
        let one = self.expected(&drafts);
        let untouched = self.untouched(&one, &[copying.into.as_deref().unwrap_or(UNMADE)]);
        let mut change = self.over_files(wish, Some(self.called(file)), level, one)?;
        change.untouched = untouched;
        for one in std::iter::once(file).chain(copying.into.as_deref()) {
            change.prints.insert(one.to_owned(), self.print_of(one)?);
        }
        change.rule = Some(Rule {
            into: copying.into,
            was: copying.was,
            now: copying.now,
        });
        Ok(change)
    }

    fn skill(
        &self,
        wish: Wish,
        name: &str,
        about: &str,
        to: &str,
        everyone: bool,
    ) -> Result<Change, Fault> {
        let level = self.rules_of(to)?;
        let seed = seeded(self.session, name, about, to, everyone)?;
        let drafts = Drafts::over(self.session);
        let drafts = match everyone {
            true => drafts.made(&seed, self.globals_reached()?),
            false => {
                let (into, ops) = self.room_here(to, DOCS)?;
                drafts.told(ops).made(&seed, into)
            }
        };
        let one = self.expected(&drafts);
        // Where other words stand under that name, they would stay and the skill would start apart from them.
        let of_it = |one: &&Aside| one.files.iter().any(|file| file == UNMADE);
        let mut places = one.aside.iter().filter(of_it);
        if places.any(|one| one.why == Left::Asks) {
            return Err(Refused::Unfit.into());
        }
        let untouched = self.untouched(&one, &[UNMADE]);
        let mut change = self.over_files(wish, Some(name.to_owned()), level, one)?;
        change.untouched = untouched;
        change.everywhere = everyone;
        Ok(change)
    }

    // Where a skill for this computer alone goes, and what is made on the way there.
    fn room_here(
        &self,
        to: &str,
        permission: &'static str,
    ) -> Result<(FolderId, Vec<Op>), Refused> {
        let state = &self.session.state;
        let root = agents_sync::root_of(state).ok_or(Refused::Missing)?;
        let mut rooms = Rooms::of(state, root, self.session.store.device());
        let into = rooms.of_assistant(state, to);
        let there = |at: &FolderId| state.folders.contains_key(at);
        let nearest = [into, rooms.own].into_iter().find(there).unwrap_or(root);
        made_by(state, self.pass, nearest, permission)?;
        Ok((into, rooms.ops))
    }

    fn falls_short(&self, files: &[String]) -> Result<(), Refused> {
        for file in files {
            self.carried(file)?;
        }
        let short = agent_skills::short_of_claude(self.session, self.homes);
        let all = |file: &String| short.iter().any(|one| one.file == *file);
        match files.iter().all(all) {
            true => Ok(()),
            false => Err(Refused::Missing),
        }
    }

    fn moved(&self, wish: Wish, files: &[String], to: &str) -> Result<Option<Change>, Fault> {
        let mut drafts = Drafts::over(self.session);
        let mut moving = Vec::new();
        for file in files {
            if self.carried(file)?.kind != Kind::Skill {
                return Err(Refused::Unfit.into());
            }
            assistant_of(to)?;
            let one =
                agent_skills::moving(self.session, file, to).map_err(|why| match why.code {
                    "agentSkillTaken" => because(Refused::Unfit, why),
                    _ => Refused::Invalid.into(),
                })?;
            let Some(one) = one else {
                continue;
            };
            for (doc, _) in &one.docs {
                self.carried(doc)?;
                self.free(doc)?;
            }
            let ops = agent_skills::rehomed(self.session, &one, to);
            self.room_free(&ops)?;
            drafts = one
                .rewrites
                .iter()
                .fold(drafts, |all, (doc, now)| all.rewritten(doc, now))
                .told(ops);
            moving.push((file, one));
        }
        if moving.is_empty() {
            return Ok(None);
        }
        let expected = self.expected(&drafts);
        let docs: Vec<&str> = moving
            .iter()
            .flat_map(|(_, one)| one.docs.iter().map(|(doc, _)| doc.as_str()))
            .collect();
        let untouched = self.untouched(&expected, &docs);
        let titles: Vec<String> = moving
            .iter()
            .map(|(file, _)| agent_skills::whole_called(self.session, file))
            .collect();
        let gives = matches!(wish, Wish::Give { .. });
        let title = titles.first().filter(|_| !gives).cloned();
        let mut change = self.over_files(wish, title, assistant_of(to)?, expected)?;
        change.untouched = untouched;
        change.titles = if gives { titles } else { Vec::new() };
        for doc in docs {
            change.prints.insert(doc.to_owned(), self.print_of(doc)?);
        }
        let loose: BTreeSet<String> = moving
            .iter()
            .flat_map(|(_, one)| self.left_loose(one, to))
            .collect();
        change.loose = loose.into_iter().collect();
        change.everywhere = moving.iter().any(|(_, one)| one.card.computer.is_none());
        Ok(Some(change))
    }

    fn headed(&self, wish: Wish, asked: &Header) -> Result<Option<Change>, Fault> {
        let file = asked.file.as_str();
        let card = self.carried(file)?;
        writable(&self.session.state, file).map_err(|_| Refused::Locked)?;
        let runs = matches!(
            self.gate.seen(file),
            Some(Seen::HookWaiting | Seen::HookRegistered)
        );
        if !runs {
            self.free(file)?;
        }
        let was = docs::read(&self.session.paths.docs(), file).map_err(|_| Refused::Failed)?;
        if docs::print_of_text(&was) != asked.print {
            return Err(Refused::Changed.into());
        }
        let now = asked.over(self.pass, &card, &was)?;
        if now == was {
            return Ok(None);
        }
        let one = self.expected(&Drafts::over(self.session).rewritten(file, &now));
        let untouched = self.untouched(&one, &[file]);
        let mut change = self.over_files(wish, Some(self.called(file)), None, one)?;
        change.untouched = untouched;
        change
            .prints
            .insert(file.to_owned(), docs::print_of_text(&was));
        change.everywhere = card.computer.is_none();
        change.rule = Some(Rule {
            into: Some(file.to_owned()),
            was,
            now,
        });
        Ok(Some(change))
    }

    fn untouched(&self, expected: &Expected, docs: &[&str]) -> Vec<Untouched> {
        let of_them = |file: &String| docs.contains(&file.as_str());
        expected
            .aside
            .iter()
            .filter(|one| one.files.iter().any(of_them))
            .map(|one| Untouched {
                at: places::shown_home(self.homes, &one.at),
                why: one.why,
            })
            .collect()
    }

    fn left_loose(&self, one: &Moving, to: &str) -> Vec<String> {
        let (name, from) = (agents::skill_of(&one.card.name), one.card.level.as_str());
        agent_skills::plan(self.homes, &self.ledger.readers(), name, Some(from), to)
            .into_iter()
            .filter(|row| row.change == "-")
            .map(|row| row.folder)
            .collect()
    }

    fn room_free(&self, ops: &[Op]) -> Result<(), Refused> {
        let state = &self.session.state;
        let into = ops.iter().find_map(|op| match op {
            Op::DocMove { d, .. } => d.folder.flatten(),
            _ => None,
        });
        match into.filter(|at| state.folders.contains_key(at)) {
            Some(at) => crate::folder_open(state, at, true).map_err(|_| Refused::Locked),
            None => Ok(()),
        }
    }

    fn expected(&self, drafts: &Drafts) -> Expected {
        foreseeing::drafted(self.session, self.homes, &self.ledger, drafts)
    }

    fn over_files(
        &self,
        wish: Wish,
        title: Option<String>,
        to: Option<String>,
        one: Expected,
    ) -> Result<Change, Refused> {
        let told: BTreeSet<&str> = one
            .files
            .iter()
            .chain(&one.loses)
            .map(String::as_str)
            .chain(
                one.touched
                    .iter()
                    .flat_map(|it| self.ledger.applied_at(&it.at)),
            )
            .filter(|file| !agents::builtin(file) && self.kept(file))
            .collect();
        #[cfg(tisty_flag = "plugin_api_next")]
        let opens = |file: &str| wish.opens().is_some_and(|one| self.opened(file, one));
        #[cfg(not(tisty_flag = "plugin_api_next"))]
        let opens = |_: &str| false;
        if !told.iter().all(|file| self.reached(file) || opens(file)) {
            return Err(Refused::Missing);
        }
        let mut prints = BTreeMap::new();
        for file in told {
            if self.gate.seen(file) == Some(Seen::NotAgreed) {
                return Err(Refused::Unfit);
            }
            prints.insert(file.to_owned(), self.print_of(file)?);
        }
        Ok(Change {
            wish,
            title,
            titles: Vec::new(),
            to,
            quits: BTreeSet::new(),
            prints,
            loses: one
                .loses
                .iter()
                .filter(|file| self.kept(file))
                .map(|file| crate::answers::agent_docs::called_by(self.session, file))
                .collect(),
            touched: one.touched,
            rule: None,
            loose: Vec::new(),
            untouched: Vec::new(),
            everywhere: false,
            saves_only: !self.rounds,
            odd: Vec::new(),
            #[cfg(tisty_flag = "plugin_api_next")]
            docs: Vec::new(),
            #[cfg(tisty_flag = "plugin_api_next")]
            elsewhere: false,
            #[cfg(tisty_flag = "plugin_api_next")]
            beyond: None,
        })
    }

    // A file keeps the record of the document that wrote it after the person deletes that document.
    fn kept(&self, file: &str) -> bool {
        let mut all = self.session.state.docs.values();
        all.any(|kept| kept.file == file)
    }

    fn reached(&self, file: &str) -> bool {
        let mut all = self.session.state.docs.values();
        all.any(|kept| kept.file == file && self.pass.reads(&self.session.state, kept))
    }

    fn carried(&self, file: &str) -> Result<Card, Refused> {
        if !self.reached(file) {
            return Err(Refused::Missing);
        }
        let mut all = bodies(self.session).into_iter();
        all.find(|(one, _)| one == file)
            .and_then(|(_, body)| Card::of(&body))
            .ok_or(Refused::Missing)
    }

    fn free(&self, file: &str) -> Result<(), Refused> {
        writable(&self.session.state, file).map_err(|_| Refused::Locked)?;
        match self.gate.seen(file).is_some_and(stands_here) {
            true => Ok(()),
            false => Err(Refused::Unfit),
        }
    }

    fn awake(&self, level: &str) -> Result<(), Refused> {
        match level == agents::GLOBAL || self.ledger.syncs(level) {
            true => Ok(()),
            false => Err(Refused::AgentsOff),
        }
    }

    fn rules_of(&self, to: &str) -> Result<Option<String>, Refused> {
        let named = assistant_of(to)?;
        self.awake(to)?;
        Ok(named)
    }

    // The folder shared by all, or the one it will be made in.
    fn globals_reached(&self) -> Result<FolderId, Refused> {
        self.globals_by(DOCS)
    }

    fn globals_by(&self, permission: &'static str) -> Result<FolderId, Refused> {
        let state = &self.session.state;
        let root = agents_sync::root_of(state).ok_or(Refused::Missing)?;
        let at = global_folder(state, root).unwrap_or(root);
        made_by(state, self.pass, at, permission).map(|()| at)
    }

    fn print_of(&self, file: &str) -> Result<String, Refused> {
        docs::read(&self.session.paths.docs(), file)
            .map(|body| docs::print_of_text(&body))
            .map_err(|_| Refused::Failed)
    }

    fn called(&self, file: &str) -> String {
        crate::answers::agent_docs::called(self.session, file)
    }
}

/// Whether the plugin may make a document in that folder of AGENTS. The root itself is closed to nobody: what is made
/// goes to a folder of its own under it.
// With nobody keeping the folder, what the person approves here would be written once and never brought up to date.
pub fn kept_up(session: &Session) -> Result<(), Refused> {
    match agents_sync::agents_write(session) {
        true => Ok(()),
        false => Err(Refused::AgentsOff),
    }
}

pub(super) fn made_in(state: &State, pass: &Pass, at: FolderId) -> Result<(), Refused> {
    made_by(state, pass, at, DOCS)
}

fn made_by(
    state: &State,
    pass: &Pass,
    at: FolderId,
    permission: &'static str,
) -> Result<(), Refused> {
    let own = agents_sync::root_of(state) != Some(at);
    if own && crate::folder_open(state, at, true).is_err() {
        return Err(Refused::Locked);
    }
    let folders = folders_up(state, Some(at));
    match pass.in_agents(folders, permission) {
        true => Ok(()),
        false => Err(Refused::Missing),
    }
}

/// The document a new skill starts as, refused for a plugin where its name or its line do not fit.
fn seeded(
    session: &Session,
    name: &str,
    about: &str,
    to: &str,
    everyone: bool,
) -> Result<String, Fault> {
    let one_line = !about.contains(['\n', '\r']) && about.chars().count() <= LONGEST_ABOUT;
    if !one_line || !agent_skills::name_fits(name) {
        return Err(Refused::Invalid.into());
    }
    if own(name) {
        return Err(Refused::Unfit.into());
    }
    if tisty_core::api::mcp::agent::secret_in(about.as_bytes()).is_some() {
        return Err(Refused::For(Cause::Secret).into());
    }
    let me = session.store.device();
    let seed = agent_skills::seeded(session, name, about, to, (!everyone).then_some(me));
    let seed = seed.map_err(|why| match why.code {
        "agentSkillTaken" => because(Refused::Unfit, why),
        "cannotWrite" => Refused::Failed.into(),
        _ => Refused::Invalid.into(),
    })?;
    match everyone {
        true => Ok(seed),
        false => agents::meant_for(&seed, Some(me)).ok_or_else(|| Refused::Invalid.into()),
    }
}

fn is_hook(body: &str) -> bool {
    Card::of(body).is_some_and(|card| card.kind == Kind::Hook)
}

// Tisty ships skills under these names, and takes back its own.
pub(super) fn own(name: &str) -> bool {
    let name = name.to_lowercase();
    name == OWN
        || name
            .strip_prefix(OWN)
            .is_some_and(|rest| rest.starts_with('-'))
        || agents::shipped()
            .iter()
            .any(|one| one.skill.eq_ignore_ascii_case(&name))
}

const fn stands_here(seen: Seen) -> bool {
    matches!(
        seen,
        Seen::Admitted | Seen::WaitingHere | Seen::DeclinedHere
    )
}

pub fn said_yes(
    session: &Mutex<Session>,
    (plugin, let_in): (&str, LetIn<'_>),
    ticket: &str,
) -> Result<Written, Refused> {
    let homes = agents_sync::homes().map_err(|_| Refused::Failed)?;
    write(
        session,
        (plugin, let_in),
        &homes,
        &agents_sync::here(),
        ticket,
    )
}

pub(crate) fn write(
    session: &Mutex<Session>,
    (plugin, let_in): (&str, LetIn<'_>),
    homes: &Homes,
    here: &str,
    ticket: &str,
) -> Result<Written, Refused> {
    let mut session = held(session);
    let shown = waiting()
        .get(plugin)
        .filter(|(one, _)| one == ticket)
        .map(|(_, change)| change.clone())
        .ok_or(Refused::Missing)?;
    let pass = let_in(shown.wish.method()).inspect_err(|_| disown(plugin))?;
    session.reload().map_err(|_| Refused::Failed)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    let was = agents_ledger::open(&session.paths, here);
    let from = Whence::default().talking(pass.converses());
    let done = session.words_from(from, |now| done(now, &pass, homes, here, &shown));
    if done != Err(Refused::Failed) {
        waiting().remove(plugin);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    if let (Ok(done), Wish::Here { file, here: goes }) = (&done, &shown.wish) {
        let (at, said) = ((here, &was), (file.as_str(), *goes));
        let choice = mirrored::Choice::between(&session, Some(homes), at, said);
        drop(session);
        return mirrored::followed(choice, &shown, done.clone());
    }
    done
}

fn done(
    session: &mut Session,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    shown: &Change,
) -> Result<Written, Refused> {
    let failed = |_: Refusal| Refused::Failed;
    agents_sync::joined_here(session).map_err(failed)?;
    let now = Desk::over(session, pass, homes, here)
        .worked_out(shown.wish.clone())
        .map_err(|fault| fault.why)?;
    // What was worked out now is what is written: a folder still to be made has another id each time.
    let shown = now
        .as_ref()
        .filter(|now| *now == shown)
        .ok_or(Refused::Changed)?;
    let ledger = agents_ledger::open(&session.paths, here);
    let (id, left) = match &shown.wish {
        Wish::Here { .. } if !shown.quits.is_empty() => {
            let one = foreseeing::without(session, homes, &ledger, &shown.quits);
            let mut left = foreseeing::done(session, homes, here, one).map_err(failed)?;
            let data = session.paths.data();
            let mut ledger = agents_ledger::open(&session.paths, here);
            let going = |at: &Path| {
                let mut all = shown.touched.iter().filter(|one| one.will.is_none());
                all.any(|one| agents::same_file(&one.at, at))
            };
            let freed = match ledger.went_over() {
                true => Vec::new(),
                false => agents_drop::freed_by(session, homes, &ledger, &shown.quits),
            };
            for (one, target) in freed {
                if !going(&target.at) {
                    continue;
                }
                let taken = agents_drop::taken_away(data, &mut ledger, &one, &target);
                if taken.is_err() || std::fs::symlink_metadata(&target.at).is_ok() {
                    left.push(target.at);
                }
            }
            (None, left)
        }
        Wish::Here { file, here: on } => {
            let one = foreseeing::here(session, homes, &ledger, file, *on);
            (
                None,
                foreseeing::done(session, homes, here, one).map_err(failed)?,
            )
        }
        Wish::Lead => {
            let one = foreseeing::led_again(session, homes, &ledger);
            (
                None,
                foreseeing::done(session, homes, here, one).map_err(failed)?,
            )
        }
        Wish::Rule { to } => {
            let made = match to == agents::GLOBAL {
                true => agent_rule_copy::global_rule_made(session, here),
                false => rule_made(session, to),
            };
            (Some(made.map_err(failed)?.id), Vec::new())
        }
        Wish::Copy { file, to } => {
            let one = copying(session, homes, file, to).map_err(failed)?;
            let made = agent_rule_copy::copied(session, &one).map_err(failed)?;
            let left = foreseeing::caught_up(session, homes, here, &shown.touched);
            (Some(made.id), left)
        }
        Wish::Skill {
            name,
            about,
            to,
            everyone,
        } => {
            let made =
                agent_skills::skill_made(session, name, about, to, !everyone).map_err(failed)?;
            let left = foreseeing::caught_up(session, homes, here, &shown.touched);
            (Some(made.id), left)
        }
        Wish::Move { file, to } => {
            agent_skills::whom_changed(session, file, to).map_err(failed)?;
            (
                None,
                foreseeing::caught_up(session, homes, here, &shown.touched),
            )
        }
        Wish::Give { files } => {
            let given = files
                .iter()
                .try_for_each(|file| agent_skills::whom_changed(session, file, agents::GLOBAL));
            // Those given before one that failed take their copies all the same.
            let left = foreseeing::caught_up(session, homes, here, &shown.touched);
            given.map_err(failed)?;
            (None, left)
        }
        Wish::Leave { .. } => (None, Vec::new()),
        #[cfg(tisty_flag = "plugin_api_next")]
        Wish::Words(_) => return worded::written(session, pass, homes, here, shown),
        Wish::Header(asked) => {
            let rule = shown.rule.as_ref().ok_or(Refused::Failed)?;
            rewritten_by(session, &asked.file, &rule.now, None).map_err(failed)?;
            (
                None,
                foreseeing::caught_up(session, homes, here, &shown.touched),
            )
        }
    };
    Ok(Written {
        id,
        left: left
            .iter()
            .map(|at| at.to_string_lossy().into_owned())
            .collect(),
        print: None,
    })
}

fn waiting() -> std::sync::MutexGuard<'static, BTreeMap<String, (String, Change)>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn disown(plugin: &str) {
    waiting().remove(plugin);
}

#[cfg(test)]
#[path = "write_test.rs"]
mod tests;
