use serde_json::json;
use tisty_core::api::documents::awaiting::{self, After, By, Kind, Name, Shelf, Waits};
use tisty_core::api::mcp::agent::through_plugin;
use tisty_core::event::Thing as Kept;
use tisty_core::witness::{self, Fact, channel};
use tisty_plugin::calls::reviews::{ReviewCard, ReviewComputer, ReviewKind, ReviewsList};
use tisty_plugin::calls::things::{MadeBy, Maker, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused};

use super::answer::{Desk, mirrors};
use super::notes::Words;
use super::weighed;
use crate::answers::agent_changes::veiled_text;
use crate::plugins::asking::reviews::{
    Place, follows, goes_into, headers_told, is_own, may_read, place_of, shown, shown_to,
    told_print, told_there, waits, with_agents,
};
use crate::plugins::kept::cards;
use crate::plugins::kept::found::{doc_named, folders_up};
use crate::plugins::kept::hands::named_to;
use crate::plugins::kept::mirrors::list::{Torn, torn};
use crate::plugins::kept::why::failed;
use crate::{Session, held, native};

const A_PAGE: usize = 50;
impl Desk<'_> {
    pub(super) fn listed(&self, asked: ReviewsList) -> Result<Listed<ReviewCard>, Fault> {
        let after = match &asked.after.0 {
            Some(said) => Some(
                said.as_str()
                    .parse::<After>()
                    .map_err(|()| Fault::invalid("after"))?,
            ),
            None => None,
        };
        let with_fields = asked.fields.0 == Some(true);
        let kinds: Option<Vec<ReviewKind>> = asked.kinds.0.map(|all| all.into_iter().collect());
        let shelf = Shelf::of(&held(self.session).paths);
        let proposed = shelf.cards().map_err(failed)?;
        let clashes = (kinds.as_ref()).is_none_or(|all| all.contains(&ReviewKind::Clash));
        // The files are looked at with nothing held.
        let torn = match clashes {
            true if mirrors(self.pass) => torn(self.session, self.pass),
            _ => Ok(Vec::new()),
        };
        let only_those = (kinds.as_ref()).is_some_and(|all| *all == [ReviewKind::Clash]);
        let torn = match torn {
            // A book of mirrors nobody can read hides nothing else that waits.
            Err(why) if !only_those => {
                let why = Fact::Why(format!("{why:?}"));
                witness::warn(
                    channel::STORE,
                    "what clashes in the mirrors of a plugin could not be listed",
                    &[("why", why)],
                );
                Vec::new()
            }
            torn => torn?,
        };
        let (cards, next) = {
            let now = held(self.session);
            let (only, told) = match &asked.of.0 {
                Some(of) => self.only(&now, of).map(|(only, told)| (Some(only), told))?,
                None => (None, true),
            };
            let calls = shown_to(&now, self.pass).map_err(failed)?;
            let called = |one: &Waits| match one.name {
                Name::Called(id) => calls.iter().find(|call| call.id == id),
                _ => None,
            };
            let may_see = |one: &Waits| {
                if let Some(call) = called(one) {
                    return kinds
                        .as_ref()
                        .is_none_or(|all| all.contains(&kind_said(one.kind)))
                        && only.as_ref().is_none_or(|only| only.holds_any(&now, call));
                }
                place_of(&now, one).is_some_and(|place| {
                    kinds
                        .as_ref()
                        .is_none_or(|all| all.contains(&kind_said(one.kind)))
                        && only.as_ref().is_none_or(|only| only.holds(&now, place))
                }) && shown(&now, self.pass, one)
            };
            let mut all = with_agents(&now, proposed);
            all.extend(
                calls
                    .iter()
                    .map(|call| waits(&now, self.pass, call.clone())),
            );
            all.extend(torn.iter().filter_map(torn_waits));
            // With no reading, whether that is there is told only of what it proposed something for.
            let unread = only.as_ref().filter(|_| !told);
            let there = |only: &Only, one: &Waits| {
                if let Some(call) = called(one) {
                    return only.holds_any(&now, call);
                }
                place_of(&now, one).is_some_and(|place| only.holds(&now, place))
                    && shown(&now, self.pass, one)
            };
            if unread.is_some_and(|only| !all.iter().any(|one| there(only, one))) {
                return Err(Refused::Missing.into());
            }
            let page = awaiting::listed(&now.state, all, may_see, after.as_ref(), A_PAGE);
            let cards = page.waits.into_iter().map(|one| {
                let (mut card, words) = self.card(&now, &one)?;
                if let Some(one) = torn.iter().find(|torn| torn.review == card.review) {
                    card.of = Some(one.of.clone());
                    card.mirror = Some(one.mirror.clone());
                    card.place = Some(one.place.clone());
                }
                Ok((card, words, one))
            });
            (cards.collect::<Result<Vec<_>, Fault>>()?, page.next)
        };
        // The words are read with nothing held: many long ones take a while.
        let mut items = Vec::new();
        for (mut card, words, one) in cards {
            if (self.stopped)() {
                return Err(Refused::Cancelled.into());
            }
            let (notes, kind) = words.told(&shelf, self.pass.id());
            card.notes = notes;
            if card.kind == ReviewKind::New {
                card.doc_kind = Some(kind);
            }
            if with_fields {
                (card.fields, card.words_fields) = headers_told(self.session, self.pass, &one);
            }
            let file = torn.iter().find(|torn| torn.review == card.review);
            (card.before, card.signs) = match file {
                Some(torn) => (None, torn.file.as_ref().and_then(weighed::of_a_file)),
                None => weighed::of_words(self.session, self.pass, &one),
            };
            items.push(card);
        }
        Ok(Listed {
            items,
            next: next.map(|next| next.to_string()),
        })
    }

    /// Also whether it is told of all that waits there, and not only of its own.
    fn only(&self, now: &Session, of: &Thing) -> Result<(Only, bool), Fault> {
        let (only, place) = match of {
            Thing::Doc {
                doc,
                entry: None,
                version: None,
            } => {
                let kept = doc_named(&now.state, doc.as_str()).ok_or(Refused::Missing)?;
                (Only::Doc(kept.id), Place::In(kept))
            }
            Thing::Folder { folder } => (
                Only::Folder(folder.0.to_string()),
                Place::Into(Some(folder.0)),
            ),
            _ => return Err(Refused::Unfit.into()),
        };
        let told = told_there(now, self.pass, place);
        match told || follows(now, self.pass, place) {
            true => Ok((only, told)),
            false => Err(Refused::Missing.into()),
        }
    }

    /// Its notes are told apart, once its words are read.
    fn card(&self, now: &Session, one: &Waits) -> Result<(ReviewCard, Words), Fault> {
        let lang = native::lang(now.locale.as_deref());
        let place = place_of(now, one);
        let title = Some(veiled_text(&one.title)).filter(|title| !title.trim().is_empty());
        let kept = match place {
            Some(Place::In(kept)) => {
                Some(kept).filter(|kept| may_read(&now.state, self.pass, kept))
            }
            _ => None,
        };
        let called = kept.and_then(|kept| kept.title.as_deref().map(veiled_text));
        let called = called.or_else(|| title.clone());
        let called = called.unwrap_or_else(|| native::text(lang, "reviewUntitled").to_owned());
        let key = match one.kind {
            Kind::New => "reviewNew",
            Kind::Clash => "reviewClash",
            Kind::Change | Kind::Leaving => "reviewChange",
        };
        let card = ReviewCard {
            review: one.name.to_string(),
            kind: kind_said(one.kind),
            doc_kind: kept.map(|kept| cards::kind(&now.state, self.pass.id(), kept)),
            of: place.map(thing).transpose()?.flatten(),
            by: made_by(self.pass.id(), &one.by),
            computer: computer_of(now, &one.by),
            at: one.at.to_string(),
            said: native::with(lang, key, &[("name", &called)]),
            title,
            // With no key it is still told that it waits, with a print that opens nothing.
            print: told_print(now, one).unwrap_or_default(),
            why: one.why.as_deref().map(veiled_text),
            notes: Vec::new(),
            mine: is_own(self.pass, one),
            mirror: None,
            place: None,
            fields: None,
            words_fields: None,
            before: None,
            signs: None,
        };
        Ok((card, Words::of(now, self.pass, one, kept, lang)))
    }
}

/// What a plugin asked to be told of, already in its reach.
enum Only {
    Doc(tisty_core::model::DocId),
    Folder(String),
}

impl Only {
    /// A call is of every document it would change, and of where it puts them.
    fn holds_any(&self, now: &Session, call: &awaiting::Called) -> bool {
        let mut docs = call.docs.keys().filter_map(|id| now.state.docs.get(id));
        docs.any(|kept| self.holds(now, Place::In(kept)))
            || goes_into(now, call).is_some_and(|at| self.holds(now, Place::Into(Some(at))))
    }

    fn holds(&self, now: &Session, place: Place<'_>) -> bool {
        match (self, place) {
            (Self::Doc(id), Place::In(kept)) => kept.id == *id,
            (Self::Doc(_), Place::Into(_)) => false,
            (Self::Folder(at), place) => {
                let folder = match place {
                    Place::In(kept) => kept.folder,
                    Place::Into(folder) => folder,
                };
                folders_up(&now.state, folder).contains(at)
            }
        }
    }
}

/// One of a mirror, as its list tells it: nothing else names one so.
fn torn_waits(one: &Torn) -> Option<Waits> {
    Some(Waits {
        name: one.review.parse().ok()?,
        kind: Kind::Clash,
        of: one.doc.map(Kept::Doc),
        by: By::Outside,
        at: one.at,
        print: one.print.clone(),
        title: one.title.clone().unwrap_or_default(),
        why: None,
    })
}

fn kind_said(kind: Kind) -> ReviewKind {
    match kind {
        Kind::Change => ReviewKind::Change,
        Kind::New => ReviewKind::New,
        Kind::Clash => ReviewKind::Clash,
        Kind::Leaving => ReviewKind::Leaving,
    }
}

fn thing(place: Place<'_>) -> Result<Option<Thing>, Fault> {
    let said = match place {
        Place::In(kept) => json!({ "doc": kept.file }),
        Place::Into(Some(folder)) => json!({ "folder": folder.to_string() }),
        Place::Into(None) => return Ok(None),
    };
    serde_json::from_value(said).map_err(|_| Refused::Failed.into())
}

fn made_by(plugin: &str, by: &By) -> MadeBy {
    let (kind, via) = match by {
        By::Plugin(whose) => (Maker::Plugin, Some(through_plugin(&whose.plugin))),
        // One removed is another, even to a plugin that came later under its id.
        By::Removed(_) => (Maker::Plugin, None),
        By::Agent { via, .. } => (Maker::Agent, via.clone()),
        By::Outside => (Maker::Outside, None),
    };
    MadeBy {
        kind,
        name: via.and_then(|via| named_to(plugin, &via)),
    }
}

/// What a plugin proposes waits only where it ran; an assistant says which computer it lives on.
fn computer_of(now: &Session, by: &By) -> Option<ReviewComputer> {
    let on = match by {
        By::Plugin(_) | By::Removed(_) => return Some(ReviewComputer::This),
        By::Agent { on, .. } => now.state.hosts.get(on)?,
        By::Outside => return None,
    };
    Some(match *on == now.config.device_id {
        true => ReviewComputer::This,
        false => ReviewComputer::Another,
    })
}
