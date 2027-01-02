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
use tisty_plugin::calls::{Cause, Fault, Refused};

use super::super::hooks::{known_agent, misread};
use super::odd::{Odd, odd_in, stands_already};
use super::worded::{Beyond, THIS_COMPUTER, headers, hides, same_place, same_skill};
use super::{Change, Desk, Wish, Written, assistant_of, made_by};
use crate::Session;
use crate::answers::agent_docs::global_made;
use crate::answers::agent_skills;
use crate::answers::agents_draft::Drafts;
use crate::answers::agents_foreseen as foreseeing;
use crate::answers::agents_homes::{Rooms, root_made};
use crate::answers::agents_ledger;
use crate::answers::agents_sync::{bodies, root_of};
use crate::answers::papers::{Making, made_all};
use crate::plugins::Pass;
use crate::plugins::asking::writing::body;
use crate::plugins::asking::writing::many::{self, Wanted};
use crate::plugins::kept::kinds::own_kinds;
use crate::wiring::agents::{GLOBAL_FOLDER, Homes, landed};

/// A new document, as it is to be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Founding {
    pub text: String,
    /// None for the one its header asks for.
    pub folder: Option<FolderId>,
    /// What it says that Tisty would not write by itself.
    pub odd: Vec<Odd>,
}

impl Founding {
    pub fn title(&self) -> Option<String> {
        agents::shown(&self.text).map(|one| one.label)
    }
}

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
    /// New documents that assistants obey, told by their headers: Tisty names no kind of them to the plugin.
    pub(super) fn founded(&self, wish: Wish, asked: DocsCreate) -> Result<Option<Change>, Fault> {
        let (all, cards) = self.news(&asked)?;
        let mut drafts = Drafts::over(self.session);
        for (one, card) in all.iter().zip(&cards) {
            drafts = match one.folder {
                Some(at) => {
                    self.takes_in(at, card)?;
                    drafts.made(&one.text, at)
                }
                None => {
                    let (into, ops) = self.room_for(drafts.state(), card)?;
                    drafts.told(ops).made(&one.text, into)
                }
            };
        }
        let names = drafts.unmade();
        // Their yes to a rule for all of them is also the one to apply it here.
        let mut ledger = self.ledger.clone();
        for (name, _) in names
            .iter()
            .zip(&cards)
            .filter(|(_, card)| is_global_rule(card))
        {
            ledger.take_rule(name, true);
        }
        let expected = foreseeing::drafted(self.session, self.homes, &ledger, &drafts);
        self.left_taken(&expected, &names, asked.leave_taken.0 == Some(true))?;
        let expected = self.promised(expected);
        let untouched = self.untouched(&expected, &names);
        let (title, to) = match (all.as_slice(), cards.as_slice()) {
            ([one], [card]) => (one.title(), whom(card)?),
            _ => (None, None),
        };
        let mut change = self.over_files(wish, title, to, expected)?;
        change.untouched = untouched;
        change.everywhere = cards.iter().any(|card| card.computer.is_none());
        change.beyond = Some(Beyond::Founds(all));
        Ok(Some(change))
    }

    /// Each one it asks for with its card, where it may be made beside what there is and those before it.
    fn news(&self, asked: &DocsCreate) -> Result<(Vec<Founding>, Vec<Card>), Fault> {
        let mut there: Vec<Card> = bodies(self.session)
            .iter()
            .filter_map(|(_, body)| Card::of(body))
            .collect();
        let before = there.len();
        let mut all = Vec::new();
        for (said, folder) in asked.all()? {
            let text = self.here_named(&docs::settled(body(said)?));
            let (card, odd) = self.new_card(&text, &there)?;
            there.push(card);
            all.push(Founding { text, folder, odd });
        }
        Ok((all, there.split_off(before)))
    }

    /// The folder its header asks for, and what is made on the way there.
    fn room_for(&self, state: &State, card: &Card) -> Result<(FolderId, Vec<Op>), Refused> {
        if root_of(state).is_none() {
            return match self.pass.in_agents(Vec::new(), ADD) {
                true => Ok(first_room(state, self.session.store.device(), card)),
                false => Err(Refused::Missing),
            };
        }
        match card.computer {
            Some(_) => self.room_here(state, &card.level, ADD),
            None => Ok((self.globals_by(state, ADD)?, Vec::new())),
        }
    }

    /// Where new ones would go, with none made. What stands there is not told, nor whether another document has it.
    pub(super) fn founds_at(&self, asked: &DocsCreate) -> Result<Vec<PathBuf>, Fault> {
        let mut cards: Vec<Card> = Vec::new();
        for (said, folder) in asked.all()? {
            let (card, _) = self.fits(&self.here_named(&docs::settled(body(said)?)))?;
            match folder {
                Some(at) => self.takes_in(at, &card)?,
                None => drop(self.room_for(&self.session.state, &card)?),
            }
            // Only those of the call are told apart, which is no news to the plugin.
            let late = heads(&card) && !in_order(&card, &cards);
            if late || cards.iter().any(|one| same_place(one, &card)) {
                return Err(Refused::Unfit.into());
            }
            cards.push(card);
        }
        if !self.rounds {
            return Ok(Vec::new());
        }
        let readers = self.ledger.readers();
        let all = cards
            .iter()
            .flat_map(|card| landed(self.homes, &readers, card));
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

    fn new_card(&self, text: &str, there: &[Card]) -> Result<(Card, Vec<Odd>), Fault> {
        let (card, odd) = self.fits(text)?;
        let taken = there.iter().any(|one| same_place(one, &card));
        let brought = || stands_already(self.homes, &self.ledger.readers(), &card, text);
        match !taken && in_order(&card, there) && (odd.is_empty() || brought()) {
            true => Ok((card, odd)),
            false => Err(Refused::Unfit.into()),
        }
    }

    /// Whether these words may be a new one at all, whatever the person already has, and what is odd of them.
    fn fits(&self, text: &str) -> Result<(Card, Vec<Odd>), Fault> {
        let card = Card::of(text).ok_or(Refused::Unfit)?;
        let mine = card
            .computer
            .as_ref()
            .is_none_or(|one| one == self.session.store.device());
        let fits = mine && own_kinds(text, self.pass.id()) && agents::new_name(&card.name);
        if !fits {
            return Err(Refused::Unfit.into());
        }
        if secret_in(text.as_bytes()).is_some() {
            return Err(Refused::For(Cause::Secret).into());
        }
        let script = agents::rendered(text).map_err(|_| Refused::Unfit)?;
        match card.kind {
            Kind::Skill => {
                let own = heads(&card) && super::own(agents::skill_of(&card.name));
                if own || !agent_skills::whom_fits(&card.level) {
                    return Err(Refused::Unfit.into());
                }
            }
            Kind::Hook => {
                let known = |one: &agents::Trigger| one.agents.iter().all(|id| known_agent(id));
                let script = String::from_utf8_lossy(&script);
                if !card.trigger.as_ref().is_some_and(known) || misread(&card.name, &script) {
                    return Err(Refused::Unfit.into());
                }
            }
            _ => drop(assistant_of(&card.level)?),
        }
        let odd = odd_in(self.pass, text, &card)?;
        Ok((card, odd))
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

/// The folder one goes to, made on the way where there is none.
fn room_made(session: &mut Session, one: &Founding, card: &Card) -> Result<FolderId, Refused> {
    if let Some(at) = one.folder {
        return Ok(at);
    }
    if root_of(&session.state).is_none() {
        let (_, ops) = root_made(&session.state);
        session.commit_all(ops).map_err(|_| Refused::Failed)?;
    }
    if card.computer.is_none() {
        return global_made(session).map_err(|_| Refused::Failed);
    }
    let root = root_of(&session.state).ok_or(Refused::Failed)?;
    let mut rooms = Rooms::of(&session.state, root, session.store.device());
    let into = rooms.of_assistant(&session.state, &card.level);
    if !rooms.ops.is_empty() {
        session.commit_all(rooms.ops).map_err(|_| Refused::Failed)?;
    }
    Ok(into)
}

/// It is the person who makes them, with their yes: made by a plugin, no assistant would read them. All are, or none.
pub(super) fn made(
    session: &mut Session,
    pass: &Pass,
    homes: &Homes,
    here: &str,
    all: &[Founding],
    shown: &Change,
) -> Result<Written, Refused> {
    let mut ids = ulid::Generator::new();
    let mut making = Vec::with_capacity(all.len());
    let mut global = Vec::with_capacity(all.len());
    for one in all {
        let card = Card::of(&one.text).ok_or(Refused::Failed)?;
        making.push(Making {
            id: ids.generate().map_err(|_| Refused::Failed)?,
            folder: Some(room_made(session, one, &card)?),
            page_of: None,
            seed: &one.text,
        });
        global.push(is_global_rule(&card));
    }
    let made = made_all(session, &making).map_err(|_| Refused::Failed)?;
    if global.contains(&true) && !shown.saves_only {
        let mut ledger = agents_ledger::open(&session.paths, here);
        for (one, _) in made.iter().zip(&global).filter(|(_, global)| **global) {
            ledger.take_rule(&one.id, true);
        }
        // They are made by now, so failing here would make whoever tries again make others.
        let _ = ledger.keep(session.paths.data());
    }
    let left: Vec<PathBuf> = match shown.saves_only {
        true => Vec::new(),
        false => foreseeing::caught_up(session, homes, here, &shown.touched),
    };
    let (id, print) = match (made.as_slice(), all) {
        ([one], [said]) => (
            Some(one.id.clone()),
            Some(many::print_in(session, pass, &one.id, &said.text)),
        ),
        _ => (None, None),
    };
    Ok(Written {
        id,
        left: left
            .iter()
            .map(|at| at.to_string_lossy().into_owned())
            .collect(),
        print,
        docs: made.into_iter().map(|one| one.id).collect(),
    })
}
