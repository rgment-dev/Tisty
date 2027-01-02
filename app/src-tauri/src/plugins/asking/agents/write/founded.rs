use std::path::PathBuf;

use tisty_core::api::documents::docs;
use tisty_core::api::mcp::agent::secret_in;
use tisty_core::api::syncing::agents::{self, Card, Kind};
use tisty_core::event::DeviceId;
use tisty_core::model::FolderId;
use tisty_core::{Op, State};
use tisty_markdown::front;
use tisty_plugin::bridge::ADD;
use tisty_plugin::calls::docs::{DocsAppend, DocsCreate};
use tisty_plugin::calls::{Cause, Fault};

use super::super::header::Header;
use super::super::hooks::{known_agent, misread};
use super::worded::{Beyond, THIS_COMPUTER, headers, hides, same_place, same_skill};
use super::{Change, Desk, Wish, Written, assistant_of, made_by};
use crate::Session;
use crate::answers::agent_docs::global_made;
use crate::answers::agents_draft::{Drafts, UNMADE};
use crate::answers::agents_foreseen as foreseeing;
use crate::answers::agents_homes::{Rooms, root_made};
use crate::answers::agents_ledger;
use crate::answers::agents_sync::{bodies, root_of};
use crate::answers::{agent_skills, papers};
use crate::plugin_bridge::Refused;
use crate::plugins::Pass;
use crate::plugins::asking::writing::body;
use crate::plugins::asking::writing::many::{self, Wanted};
use crate::plugins::kept::kinds::own_kinds;
use crate::wiring::agents::{GLOBAL_FOLDER, Homes, landed};

fn is_global_rule(card: &Card) -> bool {
    card.level == agents::GLOBAL && card.kind == Kind::Rule
}

fn leaf_of(card: &Card) -> &str {
    card.name.rsplit('/').next().unwrap_or(&card.name)
}

fn heads(card: &Card) -> bool {
    leaf_of(card).eq_ignore_ascii_case(agent_skills::SKILL_FILE)
}

/// The file that says what a skill is comes first, and any other only beside it.
fn in_order(card: &Card, there: &[Card]) -> bool {
    if card.kind != Kind::Skill {
        return true;
    }
    let mut same = there.iter().filter(|one| same_skill(one, card)).peekable();
    match heads(card) {
        true => same.peek().is_none(),
        false => same.peek().is_some() && same.all(|one| one.level == card.level),
    }
}

impl Desk<'_> {
    /// A new document that an assistant obeys, told by its header: Tisty names no kind of it to the plugin.
    pub(super) fn founded(&self, wish: Wish, asked: DocsCreate) -> Result<Option<Change>, Fault> {
        let text = self.here_named(&docs::settled(body(&asked.text)?));
        let card = self.new_card(&text)?;
        let folder = asked.folder.0.map(|at| at.0);
        let drafts = Drafts::over(self.session);
        let drafts = match folder {
            Some(at) => {
                self.takes_in(at, &card)?;
                drafts.made(&text, at)
            }
            None => {
                let (into, ops) = self.room_for(&card)?;
                drafts.told(ops).made(&text, into)
            }
        };
        // Their yes to a rule for all of them is also the one to apply it here.
        let mut ledger = self.ledger.clone();
        if is_global_rule(&card) {
            ledger.take_rule(UNMADE, true);
        }
        let one = foreseeing::drafted(self.session, self.homes, &ledger, &drafts);
        self.left_taken(&one, &[UNMADE], asked.leave_taken.0 == Some(true))?;
        let one = self.promised(one);
        let untouched = self.untouched(&one, &[UNMADE]);
        let title = agents::shown(&text).map(|one| one.label);
        let mut change = self.over_files(wish, title, whom(&card)?, one)?;
        change.untouched = untouched;
        change.everywhere = card.computer.is_none();
        change.beyond = Some(Beyond::Founds { text, folder });
        Ok(Some(change))
    }

    /// The folder its header asks for, and what is made on the way there.
    fn room_for(&self, card: &Card) -> Result<(FolderId, Vec<Op>), Refused> {
        let state = &self.session.state;
        if root_of(state).is_none() {
            return match self.pass.in_agents(Vec::new(), ADD) {
                true => Ok(first_room(state, self.session.store.device(), card)),
                false => Err(Refused::Missing),
            };
        }
        match card.computer {
            Some(_) => self.room_here(&card.level, ADD),
            None => Ok((self.globals_by(ADD)?, Vec::new())),
        }
    }

    /// Where a new one would go, with none made. What stands there is not told, nor whether another document has it.
    pub(super) fn founds_at(&self, asked: &DocsCreate) -> Result<Vec<PathBuf>, Fault> {
        let card = self.fits(&self.here_named(&docs::settled(body(&asked.text)?)))?;
        match asked.folder.0.map(|at| at.0) {
            Some(at) => self.takes_in(at, &card)?,
            None => drop(self.room_for(&card)?),
        }
        if !self.rounds {
            return Ok(Vec::new());
        }
        let readers = self.ledger.readers();
        let all = landed(self.homes, &readers, &card);
        let mut at: Vec<PathBuf> = all
            .filter(|(assistant, _)| self.ledger.syncs(assistant))
            .map(|(_, at)| at)
            .collect();
        at.sort();
        at.dedup();
        Ok(at)
    }

    /// More words at the end of one the person approved: never of what runs, nor of what an assistant remembers.
    pub(super) fn added(&self, wish: Wish, asked: &DocsAppend) -> Result<Option<Change>, Fault> {
        let more = body(&asked.text)?;
        let wanted = [Wanted {
            id: asked.id.as_str(),
            print: None,
            into: None,
            make: Box::new(|was| Ok(docs::appended(was, more))),
        }];
        let all = many::to_show(self.session, self.pass, ADD, &wanted)?;
        let [one] = all.as_slice() else {
            return Err(Refused::Failed.into());
        };
        let card = Card::of(&one.was).ok_or(Refused::Unfit)?;
        self.stands(&one.file)?;
        if !matches!(card.kind, Kind::Rule | Kind::Skill)
            || headers(&one.was) != headers(&one.whole)
        {
            return Err(Refused::Unfit.into());
        }
        if secret_in(more.as_bytes()).is_some() || hides(&one.was, &one.whole) {
            return Err(Refused::For(Cause::Secret).into());
        }
        agents::rendered(&one.whole).map_err(|_| Refused::Unfit)?;
        let expected = self.expected(&Drafts::over(self.session).rewritten(&one.file, &one.whole));
        let expected = self.promised(expected);
        let untouched = self.untouched(&expected, &[&one.file]);
        let title = Some(self.called(&one.file));
        let mut change = self.over_files(wish, title, whom(&card)?, expected)?;
        change.untouched = untouched;
        change.everywhere = card.computer.is_none();
        change.docs = all;
        change.beyond = Some(Beyond::Adds);
        Ok(Some(change))
    }

    /// This computer by its id, where the header asks for the one it is written on. The words keep theirs.
    fn here_named(&self, text: &str) -> String {
        let me = &self.session.store.device().0;
        let own = front::span(text).map_or(0, |at| at.end);
        let (header, words) = text.split_at(own);
        [&header.replace(THIS_COMPUTER, me), words].concat()
    }

    fn new_card(&self, text: &str) -> Result<Card, Fault> {
        let card = self.fits(text)?;
        let there: Vec<Card> = bodies(self.session)
            .iter()
            .filter_map(|(_, body)| Card::of(body))
            .collect();
        let taken = there.iter().any(|one| same_place(one, &card));
        match taken || !in_order(&card, &there) {
            true => Err(Refused::Unfit.into()),
            false => Ok(card),
        }
    }

    /// Whether these words may be a new one at all, whatever the person already has.
    fn fits(&self, text: &str) -> Result<Card, Fault> {
        let card = Card::of(text).ok_or(Refused::Unfit)?;
        let mine = card
            .computer
            .as_ref()
            .is_none_or(|one| one == self.session.store.device());
        let fits = mine
            && own_kinds(text, self.pass.id())
            && card.kind != Kind::Memory
            && agents::new_name(&card.name);
        if !fits {
            return Err(Refused::Unfit.into());
        }
        if secret_in(text.as_bytes()).is_some() {
            return Err(Refused::For(Cause::Secret).into());
        }
        let script = agents::rendered(text).map_err(|_| Refused::Unfit)?;
        match card.kind {
            Kind::Skill => self.of_a_skill(text, &card)?,
            Kind::Hook => {
                let known = |one: &agents::Trigger| one.agents.iter().all(|id| known_agent(id));
                let script = String::from_utf8_lossy(&script);
                if !card.trigger.as_ref().is_some_and(known) || misread(&card.name, &script) {
                    return Err(Refused::Unfit.into());
                }
            }
            _ => drop(assistant_of(&card.level)?),
        }
        Ok(card)
    }

    fn of_a_skill(&self, text: &str, card: &Card) -> Result<(), Fault> {
        if !agent_skills::whom_fits(&card.level) {
            return Err(Refused::Unfit.into());
        }
        if !heads(card) {
            return Ok(());
        }
        let name = agents::skill_of(&card.name);
        if super::own(name) || !agent_skills::name_fits(name) {
            return Err(Refused::Unfit.into());
        }
        let inner = front::inner(text).map_or("", |at| &text[at..]);
        let fields = front::fields(inner);
        let says = |key: &str| {
            let mut all = fields
                .iter()
                .filter(|one| one.key.eq_ignore_ascii_case(key));
            all.next().and_then(|one| one.values.first()).cloned()
        };
        let (named, about) = (says("name"), says("description"));
        if named.as_deref() != Some(name) || about.is_none() {
            return Err(Refused::Unfit.into());
        }
        Header::of_words(named, about)
            .over(self.pass, card, text)
            .map(|_| ())
            .map_err(|fault| match fault.why {
                Refused::Invalid => Refused::Unfit.into(),
                _ => fault,
            })
    }

    /// A folder the plugin names has to be one of assistants, for the same computer the header says.
    fn takes_in(&self, at: FolderId, card: &Card) -> Result<(), Refused> {
        let state = &self.session.state;
        if !agents::holds_folder(state, at) {
            return Err(Refused::Unfit);
        }
        made_by(state, self.pass, at, ADD)?;
        let same = agents::computer_of(state, Some(at)) == card.computer;
        match same && !agents::roots(state).contains(&at) {
            true => Ok(()),
            false => Err(Refused::Unfit),
        }
    }
}

fn whom(card: &Card) -> Result<Option<String>, Refused> {
    match card.kind {
        Kind::Hook => Ok(None),
        _ => assistant_of(&card.level),
    }
}

/// The folder one goes to where the person has no AGENTS yet, with AGENTS first.
fn first_room(state: &State, me: &DeviceId, card: &Card) -> (FolderId, Vec<Op>) {
    let (root, mut ops) = root_made(state);
    if card.computer.is_none() {
        return (agents::sub_id(root, GLOBAL_FOLDER), ops);
    }
    let mut rooms = Rooms::of(state, root, me);
    let into = rooms.of_assistant(state, &card.level);
    ops.extend(rooms.ops);
    (into, ops)
}

/// It is the person who makes it, with their yes: made by a plugin, no assistant would read it.
pub(super) fn made(
    session: &mut Session,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    (text, folder): (&str, Option<FolderId>),
    shown: &Change,
) -> Result<Written, Refused> {
    let card = Card::of(text).ok_or(Refused::Failed)?;
    if folder.is_none() && root_of(&session.state).is_none() {
        let (_, ops) = root_made(&session.state);
        session.commit_all(ops).map_err(|_| Refused::Failed)?;
    }
    let folder = match folder {
        Some(at) => at,
        None if card.computer.is_none() => global_made(session).map_err(|_| Refused::Failed)?,
        None => {
            let root = root_of(&session.state).ok_or(Refused::Failed)?;
            let mut rooms = Rooms::of(&session.state, root, session.store.device());
            let into = rooms.of_assistant(&session.state, &card.level);
            if !rooms.ops.is_empty() {
                session.commit_all(rooms.ops).map_err(|_| Refused::Failed)?;
            }
            into
        }
    };
    let made = papers::made_with(session, Some(folder), None, text).map_err(|_| Refused::Failed)?;
    if is_global_rule(&card) && !shown.saves_only {
        let mut ledger = agents_ledger::open(&session.paths, here);
        ledger.take_rule(&made.id, true);
        // It is made by now, so failing here would make whoever tries again make another.
        let _ = ledger.keep(session.paths.data());
    }
    let left: Vec<PathBuf> = match shown.saves_only {
        true => Vec::new(),
        false => foreseeing::caught_up(session, homes, here, &shown.touched),
    };
    let print = many::print_in(session, pass, &made.id, text);
    Ok(Written {
        id: Some(made.id),
        left: left
            .iter()
            .map(|at| at.to_string_lossy().into_owned())
            .collect(),
        print: Some(print),
    })
}
