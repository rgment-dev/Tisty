use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use serde_json::{Value, json as said};
use tauri::{AppHandle, Manager};
use tisty_core::api::documents::entries::{self, By as Cut};
use tisty_core::api::documents::{docs, history, policy};
use tisty_core::api::programs::held_drafts::{
    self, Base, By, Draft, HeldDrafts, Holding, Landing, Sent, Stands, To, Twin,
};
use tisty_core::model::Kept;
use tisty_markdown::diagrams::{Place, Seek, as_read, sought_in, still_sought};
use tisty_plugin::calls::drafts::{
    DraftCard, DraftFor, DraftState, DraftsDrop, DraftsGet, DraftsHold, DraftsSave, LONGEST_HELD,
    TheBlock, WhenClosed,
};
use tisty_plugin::calls::things::{Outcome, Settled, Thing};
use tisty_plugin::calls::{Fault, Listed, Refused, read};
use tisty_plugin::record::Installed;

use super::Asked;
use crate::plugin_bridge::{Approved, doc_judged, doc_named, doc_writable, json};
use crate::plugin_docs::drafted::{Drafted, may, sayable};
use crate::plugin_docs::{self, Hand, HandAt, Written};
use crate::viewing::known_block::is_doubtful;
use crate::viewing::plugin_window::{self, Put};
use crate::viewing::{Fenced, Paper, Views};
use crate::{Session, held};

const DOCS: &str = "docs.write";
const BLOCKS: &str = "blocks.write";
/// What every call of the family moves for who watches it.
const AREA: &str = "drafts";
const LOOSE: &str = "~loose";

/// The one keeper of what plugins hold on this computer: two of them would not know what the other told a page.
pub struct Drafts {
    app: AppHandle,
    held: HeldDrafts,
    /// One save at a time: two of the same draft would each write it.
    saves: Mutex<()>,
    /// Those whose drafts of the run before were looked at.
    begun: Mutex<BTreeSet<String>>,
    /// The windows the person closed without saving, with the plugins whose words went: one still on its way goes too.
    unsaved: Mutex<BTreeMap<String, BTreeSet<String>>>,
}

impl Drafts {
    pub fn of(app: AppHandle, paths: &tisty_core::Paths) -> Self {
        Self {
            app,
            held: HeldDrafts::at(paths),
            saves: Mutex::default(),
            begun: Mutex::default(),
            unsaved: Mutex::default(),
        }
    }

    fn unwanted(&self, label: &str) -> Vec<String> {
        let of = writer(label, None);
        let went = self.held.unwanted(|page| page.starts_with(&of));
        went.unwrap_or_else(|why| {
            untold("words the person let go of are still held", Some(why));
            Vec::new()
        })
    }

    fn left_unsaved(&self, label: &str) {
        let went = self.unwanted(label);
        let mut unsaved = self.unsaved.lock().unwrap_or_else(PoisonError::into_inner);
        unsaved.entry(label.to_owned()).or_default().extend(went);
    }

    /// Whose words went with that window, once it is gone and says nothing more.
    fn let_go(&self, label: &str) -> BTreeSet<String> {
        let taken = {
            let mut unsaved = self.unsaved.lock().unwrap_or_else(PoisonError::into_inner);
            unsaved.get_mut(label).map(std::mem::take)
        };
        let Some(mut went) = taken else {
            return BTreeSet::new();
        };
        went.extend(self.unwanted(label));
        went
    }

    /// Tisty is about to close, and its pages with it. What does not fit in that while is saved at the next start.
    pub fn all_gone(&self, within: Duration) {
        let app = self.app.clone();
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            gone(&app, |_| true);
            let _ = done.send(());
        });
        let _ = ended.recv_timeout(within);
    }
}

/// One installed by hand can take any id, so it never reads what the published one holds.
fn key_of(record: &Installed) -> String {
    match crate::plugin_synced::whose(record).loose {
        true => loose(&record.id),
        false => record.id.clone(),
    }
}

fn loose(id: &str) -> String {
    format!("{id}{LOOSE}")
}

/// The plugin that name is of.
pub fn id_in(key: &str) -> &str {
    key.strip_suffix(LOOSE).unwrap_or(key)
}

/// All a plugin holds by now, each by its name.
pub fn held_by(paths: &tisty_core::Paths, id: &str) -> Result<Vec<String>, held_drafts::Refused> {
    let drafts = HeldDrafts::at(paths);
    let mut all = Vec::new();
    for key in [id.to_owned(), loose(id)] {
        all.extend(drafts.all(&key, "")?.into_iter().map(|one| one.id));
    }
    Ok(all)
}

/// A plugin that is gone leaves its words to the person, apart from any plugin that takes its id later. Asked again before
/// one is installed: whoever was there may have been removed by a Tisty that knew nothing of them, or cut halfway.
pub fn left_behind(private: &Path, id: &str) {
    let drafts = HeldDrafts::of(tisty_core::Paths::plugin_drafts_in(private));
    for key in [id.to_owned(), loose(id)] {
        untold(
            "the words a removed plugin held stay where it left them",
            drafts.left_behind(&key).err(),
        );
    }
}

/// The same plugin, installed by hand until now and published from here on, takes along what it holds.
pub fn turned(paths: &tisty_core::Paths, was: &Installed, now: &Installed) {
    let (from, to) = (key_of(was), key_of(now));
    if from != to {
        let taken = HeldDrafts::at(paths).taken_along(&from, &to);
        untold(
            "the words an updated plugin held stay where it left them",
            taken.err(),
        );
    }
}

/// A document deleted for good takes with it what plugins hold for it.
pub fn purged(paths: &tisty_core::Paths, file: &str) {
    let gone = HeldDrafts::at(paths).purged(file);
    untold("what plugins held for a deleted document stays", gone.err());
}

fn untold(what: &'static str, why: Option<held_drafts::Refused>) {
    use tisty_core::witness::{Fact, channel, warn};
    if let Some(why) = why {
        warn(
            channel::STORE,
            what,
            &[("why", Fact::Why(format!("{why:?}")))],
        );
    }
}

fn refused(why: held_drafts::Refused) -> Fault {
    match why {
        held_drafts::Refused::Invalid => Fault::invalid("draft"),
        held_drafts::Refused::Missing => Refused::Missing.into(),
        held_drafts::Refused::TooBig => Refused::TooBig.into(),
        held_drafts::Refused::Full => Refused::Full.into(),
        held_drafts::Refused::Unkept(_) => Refused::Failed.into(),
    }
}

/// What a page gets back, and what the windows have to hear of.
struct Saved {
    settled: Settled,
    did: Option<Did>,
}

enum Did {
    Written(Written),
    Put(Put),
}

/// Who asks, over what this computer holds.
struct Desk<'a> {
    session: &'a Mutex<Session>,
    drafts: &'a HeldDrafts,
    saves: &'a Mutex<()>,
    record: &'a Installed,
    key: String,
    writer: &'a str,
    /// Where the person is typing right now, as the window saw it.
    hand: Option<&'a HandAt>,
    chosen: &'a dyn Fn(&HandAt) -> bool,
    stopped: &'a dyn Fn() -> bool,
    blocks: Blocks,
}

/// Which blocks may be told of: the one the window has open, or any of the plugin's once its window is gone.
enum Blocks {
    None,
    Open(Box<Fenced>),
    Any,
}

/// What a place says now, or none once it is gone.
type Now = Option<String>;

impl Desk<'_> {
    fn docs(&self) -> Drafted<'_> {
        Drafted {
            session: self.session,
            record: self.record,
            stopped: self.stopped,
        }
    }

    fn hold(&self, asked: DraftsHold) -> Result<DraftCard, Fault> {
        let DraftsHold {
            draft,
            to,
            text,
            print,
            was,
            when_closed,
        } = asked;
        if text.chars().count() > LONGEST_HELD {
            return Err(Refused::TooBig.into());
        }
        if !sayable(&text) {
            return Err(Fault::invalid("text"));
        }
        if print.0.is_some() && was.0.is_some() {
            return Err(Fault::invalid("was"));
        }
        let draft = draft.0.map(|one| one.into_string());
        let there = draft.as_deref();
        let there = there.and_then(|id| self.drafts.one(&self.key, id).ok());
        let aside = there.as_ref().is_some_and(|one| self.is_aside(one, &to));
        let (to, now) = match (self.place(&to), &there) {
            // What is typed as the document is locked or put away is held with the rest, and waits for it to come back.
            (Err(_), Some(there)) if aside => (there.to.clone(), None),
            // A name takes the words of its place along, so it is judged as those are.
            (placed, Some(there)) => {
                self.now_of(there)?;
                placed?
            }
            (placed, None) => placed?,
        };
        let over = was.0.as_deref().map(docs::print_of_text);
        let print = print.0.as_deref();
        if let Some(now) = now.as_deref().filter(|_| matches!(to, To::Doc { .. })) {
            let now = docs::print_of_text(now);
            if over.as_deref().or(print) == Some(&now) {
                self.drafts.undone(&self.key, self.writer, &to, &now);
            }
        }
        let after = match (&to, &was.0) {
            (To::Doc { .. }, None) => self
                .drafts
                .after_landing(&self.key, self.writer, &to, print),
            _ => None,
        };
        let base = match (&was.0, print, &now) {
            // Of what is not there yet, nothing was there before.
            _ if to.is_new() => None,
            _ if after.is_some() => after.flatten(),
            (Some(was), _, _) => Some(Base::of(was)),
            (None, Some(print), Some(now)) => self.said_then(&to, print, now),
            (None, None, Some(now)) if matches!(to, To::Block { .. }) => Some(Base::of(now)),
            (None, None, Some(_)) if draft.is_none() => return Err(Fault::invalid("print")),
            _ => None,
        };
        let base = base.map(|base| self.with_twin(base));
        // What the page says was there may be words of its own that never got to the block.
        let there = |base: &&Base| now.as_deref().map(as_read) == Some(as_read(&base.text));
        let says = base.as_ref().filter(there);
        if let (Some(id), To::Block { .. }, None, Some(says)) = (&draft, &to, print, says) {
            let put = self.drafts.put_by(&self.key, self.writer, id, says);
            put.map_err(refused)?;
        }
        let said = Holding {
            draft: draft.as_deref(),
            to: &to,
            text: &text,
            print: print.or(over.as_deref()),
            base: base.as_ref(),
            closed: closing(when_closed.0.unwrap_or_default()),
            by: By {
                hand: self.hand.map(|at| at.kind.clone()),
                shown: self.hand.and_then(|at| at.doc.clone()),
                talks: plugin_docs::converses(self.record),
            },
        };
        let held = self
            .drafts
            .hold(&self.key, self.writer, said, Timestamp::now())
            .map_err(refused)?;
        let now = match self.now_of(&held.draft) {
            Err(_) if aside => None,
            now => now?,
        };
        self.card(held.draft, now.as_deref())
    }

    /// Whether the document of a draft is still one the plugin writes, only locked, put away or in the trash.
    fn is_aside(&self, there: &Draft, to: &DraftFor) -> bool {
        let To::Doc { doc: file } = &there.to else {
            return false;
        };
        let DraftFor::Of {
            of:
                Thing::Doc {
                    doc,
                    entry: None,
                    version: None,
                },
        } = to
        else {
            return false;
        };
        let now = held(self.session);
        doc.as_str() == file
            && may(self.record, &[DOCS]).is_ok()
            && doc_named(&now.state, file)
                .is_none_or(|kept| doc_judged(&now.state, self.record, kept, DOCS, false))
    }

    /// Which of the blocks that said the same is the one of the window, while it is the one written over.
    fn with_twin(&self, base: Base) -> Base {
        let Blocks::Open(open) = &self.blocks else {
            return base;
        };
        if base.text != open.was {
            return base;
        }
        let all = sought_in(&open.knew, Seek::Fence(&open.language));
        let same = || all.iter().filter(|one| one.source == open.was);
        let nth = same().position(|one| one.at.start == open.place.at);
        let twin = nth.map(|nth| Twin {
            nth,
            of: same().count(),
            all: all.len(),
        });
        Base { twin, ..base }
    }

    /// What the document said under that print, now or before: a page may have read it right before it changed.
    fn said_then(&self, to: &To, print: &str, now: &str) -> Option<Base> {
        let text = match docs::print_of_text(now) == print {
            true => now.to_owned(),
            false => {
                let To::Doc { doc } = to else {
                    return None;
                };
                let data = held(self.session).paths.data().to_owned();
                history::read(&data, doc, print)?
            }
        };
        Some(Base {
            print: print.to_owned(),
            ..Base::of(&text)
        })
    }

    /// Where words are to go, judged as a write there, and what it says now.
    fn place(&self, to: &DraftFor) -> Result<(To, Now), Fault> {
        match to {
            DraftFor::Of {
                of:
                    Thing::Doc {
                        doc,
                        entry: None,
                        version: None,
                    },
            } => {
                let doc = doc.as_str().to_owned();
                let now = self.docs().open(&doc)?;
                Ok((To::Doc { doc }, Some(now)))
            }
            // Entries have no lasting name yet, and one by its place would take the words of another.
            DraftFor::Of {
                of: Thing::Doc { version: None, .. },
            } => {
                may(self.record, &[DOCS])?;
                Err(Refused::Unfit.into())
            }
            DraftFor::Of { .. } => Err(Fault::invalid("to")),
            DraftFor::Block {
                block: TheBlock::Open,
            } => {
                may(self.record, &[BLOCKS])?;
                let Blocks::Open(fenced) = &self.blocks else {
                    return Err(Refused::Missing.into());
                };
                let to = To::Block {
                    doc: fenced.paper.file.clone(),
                    language: fenced.language.clone(),
                    nth: fenced.place.nth,
                };
                // As the window knows it: what it says by now is weighed once it is saved.
                Ok((to, Some(fenced.was.clone())))
            }
            DraftFor::New { kind, title, note } => {
                self.docs().takes(kind.as_str(), title.is_some(), *note)?;
                let to = To::New {
                    kind: kind.as_str().to_owned(),
                    title: title.as_ref().map(|one| one.as_str().to_owned()),
                    note: *note,
                    fields: Default::default(),
                };
                Ok((to, None))
            }
        }
    }

    /// What the place of a draft says now, for a plugin that may still write there. To any other it is not there.
    fn now_of(&self, draft: &Draft) -> Result<Now, Fault> {
        let missing = || Fault::from(Refused::Missing);
        match &draft.to {
            To::Doc { doc } => {
                may(self.record, &[DOCS]).map_err(|_| missing())?;
                let now = held(self.session);
                let Some(kept) = doc_named(&now.state, doc) else {
                    return Ok(None);
                };
                if !doc_writable(&now.state, self.record, kept) {
                    return Err(missing());
                }
                let root = now.paths.docs();
                // One that cannot be read just now is still there, saying who knows what.
                Ok(match docs::read(&root, doc) {
                    Err(why) if why.held_open() => Some(String::new()),
                    now => now.ok(),
                })
            }
            To::Block { doc, .. } => {
                may(self.record, &[BLOCKS]).map_err(|_| missing())?;
                let body = self.body(doc);
                let at = body
                    .as_ref()
                    .and_then(|body| held_drafts::block_at(draft, body));
                match &self.blocks {
                    Blocks::None => return Err(missing()),
                    Blocks::Open(open) if !is_of(open, &draft.to, body.as_deref(), at.as_ref()) => {
                        return Err(missing());
                    }
                    _ => {}
                }
                Ok(at.map(|one| one.says))
            }
            To::New {
                kind, title, note, ..
            } => self
                .docs()
                .takes(kind, title.is_some(), *note)
                .map(|_| None)
                .map_err(|_| missing()),
            To::Entry { .. } => Err(missing()),
        }
    }

    fn body(&self, doc: &str) -> Option<String> {
        let now = held(self.session);
        doc_named(&now.state, doc)?;
        docs::read(&now.paths.docs(), doc).ok()
    }

    fn ever_read(&self, doc: &str, print: &str) -> bool {
        let data = held(self.session).paths.data().to_owned();
        !print.is_empty() && history::read(&data, doc, print).is_some()
    }

    fn card(&self, draft: Draft, now: Option<&str>) -> Result<DraftCard, Fault> {
        let to = match &draft.to {
            To::Doc { doc } => said!({ "of": { "doc": doc } }),
            To::Entry { doc, entry } => said!({ "of": { "doc": doc, "entry": entry } }),
            To::Block { .. } => said!({ "block": "open" }),
            To::New {
                kind,
                title: None,
                note,
                ..
            } => said!({ "kind": kind, "note": note }),
            To::New {
                kind, title, note, ..
            } => said!({ "kind": kind, "title": title, "note": note }),
        };
        Ok(DraftCard {
            print: draft.print(),
            state: match held_drafts::stands(&draft, now) {
                Stands::Same => DraftState::Same,
                Stands::Changed => DraftState::Changed,
                Stands::Lost => DraftState::Lost,
            },
            when_closed: match draft.closed {
                held_drafts::WhenClosed::Save => WhenClosed::Save,
                held_drafts::WhenClosed::Keep => WhenClosed::Keep,
                held_drafts::WhenClosed::Ask => WhenClosed::Ask,
            },
            to: serde_json::from_value(to).map_err(|_| Refused::Failed)?,
            draft: draft.id,
            text: draft.text,
            at: draft.at.to_string(),
        })
    }

    /// The last one written goes last.
    fn get(&self, asked: DraftsGet) -> Result<Listed<DraftCard>, Fault> {
        let of = match asked.of.0 {
            None => None,
            Some(Thing::Doc {
                doc,
                entry,
                version: None,
            }) => Some((doc.into_string(), entry.map(|one| one.into_string()))),
            Some(_) => return Err(Fault::invalid("of")),
        };
        let mut all = self.drafts.all(&self.key, self.writer).map_err(refused)?;
        all.reverse();
        let wanted = |to: &To| match (&of, to) {
            (None, _) => true,
            (
                Some((doc, Some(entry))),
                To::Entry {
                    doc: at,
                    entry: one,
                },
            ) => doc == at && entry == one,
            (Some((_, Some(_))), _) => false,
            (Some((doc, None)), to) => to.doc() == Some(doc),
        };
        let mut items = Vec::new();
        for draft in all.into_iter().filter(|one| wanted(&one.to)) {
            if let Ok(now) = self.now_of(&draft) {
                items.push(self.card(draft, now.as_deref())?);
            }
        }
        Ok(Listed::whole(items))
    }

    fn found(&self, name: &str) -> Result<(Draft, Now), Fault> {
        let draft = self.drafts.one(&self.key, name).map_err(refused)?;
        let now = self.now_of(&draft)?;
        Ok((draft, now))
    }

    /// With nothing of it to write: the page may not know that its place says those words already.
    fn at_rest(&self, name: &str) -> Option<Draft> {
        let gone = matches!(
            self.drafts.one(&self.key, name),
            Err(held_drafts::Refused::Missing)
        );
        gone.then(|| self.drafts.at_rest(&self.key, name)).flatten()
    }

    fn save(&self, name: &str) -> Result<Saved, Fault> {
        let _alone = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
        if let Ok((draft, _)) = self.found(name)
            && draft.sent.as_ref().is_some_and(|sent| self.reads(sent))
        {
            self.landed(&draft);
        }
        if let Some(draft) = self.at_rest(name) {
            let now = self.now_of(&draft)?;
            let settled = match &draft.to {
                To::Doc { doc } => {
                    now.ok_or(Refused::Missing)?;
                    done(doc, self.drafts.told_by(&self.key, self.writer, name))?
                }
                To::Block { doc, .. } => done(doc, None)?,
                To::Entry { .. } | To::New { .. } => nothing(Outcome::Done),
            };
            return Ok(Saved { settled, did: None });
        }
        let (draft, now) = self.found(name)?;
        let draft = match (&draft.to, &now) {
            (To::Block { .. }, Some(now)) => {
                let now = self.with_twin(Base::of(now));
                let put = self.drafts.put_by(&self.key, self.writer, name, &now);
                put.map_err(refused)?;
                self.drafts.one(&self.key, name).map_err(refused)?
            }
            _ => draft,
        };
        match &draft.to {
            To::Doc { doc } => {
                let saved = self.in_doc(&draft, doc, now)?;
                // Nobody goes on from what Tisty saves by itself.
                if let Some(print) = saved
                    .settled
                    .print
                    .as_deref()
                    .filter(|_| !self.writer.is_empty())
                {
                    self.drafts.saved_by(&self.key, self.writer, name, print);
                }
                Ok(saved)
            }
            To::Block { .. } => self.in_block(&draft, now),
            // The rest of one that is there already goes in it, and not in another that says it all again.
            To::New { .. } if draft.is_half_in() => Ok(Saved {
                settled: waiting(),
                did: None,
            }),
            To::New {
                kind, title, note, ..
            } => self.anew(&draft, kind, title.as_deref(), *note),
            To::Entry { .. } => Err(Refused::Unfit.into()),
        }
    }

    fn hand_of(&self, draft: &Draft) -> Hand {
        let By { hand, shown, .. } = &draft.by;
        let at = hand.clone().map(|kind| HandAt {
            kind,
            doc: shown.clone(),
        });
        Hand {
            chosen: at.as_ref().is_some_and(self.chosen),
            sheet: hand.clone(),
            doc: shown.clone(),
            captured: None,
            talked: draft.by.talks,
        }
    }

    fn sending(&self, draft: &Draft, doc: &str, print: String, had: usize) -> Result<(), Fault> {
        let sent = Sent {
            text: draft.text.clone(),
            doc: doc.to_owned(),
            print,
            to: draft.to.clone(),
            had,
            at: Some(Timestamp::now()),
        };
        let sent = self.drafts.sending(&self.key, &draft.id, sent);
        sent.map_err(refused)
    }

    fn landed(&self, draft: &Draft) {
        // Written already: refused now, the page would write it twice. The next run finds it landed.
        let landed = self.drafts.landed(&self.key, &draft.id);
        untold("a saved draft is held a while longer", landed.err());
    }

    fn in_doc(&self, draft: &Draft, doc: &str, now: Now) -> Result<Saved, Fault> {
        let mut stays = None;
        let will = match held_drafts::landing(draft, now.as_deref()) {
            Landing::Takes(whole) => docs::print_of_text(&docs::settled(&whole)),
            _ => String::new(),
        };
        let read_so = self.ever_read(doc, &will);
        // Looked up before the document is in hand; for another text than that one, what it was is not known.
        let had = |print: &str| usize::from(read_so || print != will);
        let written =
            self.docs()
                .written(doc, &self.hand_of(draft), |was| match held_drafts::landing(
                    draft,
                    Some(was),
                ) {
                    Landing::Takes(whole) => {
                        let whole = docs::settled(&whole);
                        if whole.trim().is_empty() {
                            return Err(Fault::invalid("text"));
                        }
                        let print = docs::print_of_text(&whole);
                        let had = had(&print);
                        self.sending(draft, doc, print, had)?;
                        Ok(whole)
                    }
                    Landing::There => {
                        self.sending(draft, doc, docs::print_of_text(was), 0)?;
                        stays = Some(done(doc, Some(docs::print_of_text(was)))?);
                        Err(Refused::Changed.into())
                    }
                    Landing::Waits | Landing::Lost => {
                        stays = Some(waiting());
                        Err(Refused::Changed.into())
                    }
                });
        if let Some(settled) = stays {
            if settled.answer == Outcome::Done {
                self.landed(draft);
            }
            return Ok(Saved { settled, did: None });
        }
        let written = written?;
        self.landed(draft);
        let print = written.said["print"].as_str().map(str::to_owned);
        Ok(Saved {
            settled: done(doc, print)?,
            did: Some(Did::Written(written)),
        })
    }

    fn anew(
        &self,
        draft: &Draft,
        kind: &str,
        title: Option<&str>,
        note: bool,
    ) -> Result<Saved, Fault> {
        let mut asked = said!({ "kind": kind, "text": draft.text, "note": note });
        if let Some(title) = title {
            asked["title"] = title.into();
        }
        // The document is not known until it is written, so what tells that it was is one more time that it says them.
        let written = self
            .docs()
            .added(&read(&asked)?, &self.hand_of(draft), &|doc, was| {
                let had = times(was, kind, &draft.text);
                self.sending(draft, doc, docs::print_of_text(was), had)
            })?;
        self.landed(draft);
        let print = written.said["print"].as_str().map(str::to_owned);
        Ok(Saved {
            settled: done(&written.doc, print)?,
            did: Some(Did::Written(written)),
        })
    }

    fn in_block(&self, draft: &Draft, now: Now) -> Result<Saved, Fault> {
        let To::Block { doc, language, .. } = &draft.to else {
            return Err(Refused::Unfit.into());
        };
        let now = now.ok_or(Refused::Missing)?;
        let (fenced, sure) = self.fenced(draft, doc, language).ok_or(Refused::Missing)?;
        let words = match held_drafts::landing(draft, Some(&now)) {
            _ if fenced.was != now || !sure => {
                return Ok(Saved {
                    settled: waiting(),
                    did: None,
                });
            }
            Landing::Takes(words) => words,
            Landing::There => {
                let print = docs::print_of_text(&self.body(doc).ok_or(Refused::Missing)?);
                self.sending(draft, doc, print, 0)?;
                self.landed(draft);
                return Ok(Saved {
                    settled: done(doc, None)?,
                    did: None,
                });
            }
            Landing::Waits | Landing::Lost => {
                return Ok(Saved {
                    settled: waiting(),
                    did: None,
                });
            }
        };
        let unsent = std::cell::Cell::new(None);
        let about = |body: &str| {
            self.sending(draft, doc, docs::print_of_text(body), 1)
                .map_err(|fault| {
                    unsent.set(Some(fault));
                    crate::Refusal::of("unwritable")
                })
        };
        let put = plugin_window::put_drafted(
            self.session,
            self.record,
            fenced,
            &words,
            draft.by.talks || plugin_docs::converses(self.record),
            &about,
        );
        if let Some(fault) = unsent.take() {
            return Err(fault);
        }
        let put = put.map_err(plugin_docs::drafted::kept_shut)?;
        let settled = match put.says {
            Some(_) => waiting(),
            None => {
                self.landed(draft);
                done(doc, None)?
            }
        };
        Ok(Saved {
            settled,
            did: Some(Did::Put(put)),
        })
    }

    /// The block as a window over it would know it, read anew.
    fn fenced(&self, draft: &Draft, doc: &str, language: &str) -> Option<(Fenced, bool)> {
        let body = self.body(doc)?;
        let held_drafts::Block { nth, says, sure } = held_drafts::block_at(draft, &body)?;
        let seek = Seek::Fence(language);
        let at = sought_in(&body, seek).get(nth)?.at.start;
        let doubted = matches!(&self.blocks, Blocks::Open(open)
            if is_doubtful(&open.knew, open.place, &body, seek, &open.was));
        let paper = match &self.blocks {
            Blocks::Open(open) => open.paper.clone(),
            _ => {
                let now = held(self.session);
                let kept = doc_named(&now.state, doc)?;
                Paper {
                    id: kept.id.to_string(),
                    file: doc.to_owned(),
                    title: kept.title.clone().unwrap_or_default(),
                    place: String::new(),
                }
            }
        };
        let fenced = Fenced {
            paper,
            place: Place { at, nth },
            was: says,
            knew: body.into(),
            language: language.to_owned(),
            plugin: self.record.id.clone(),
        };
        Some((fenced, sure && !doubted))
    }

    fn drop(&self, name: &str) -> Result<Settled, Fault> {
        if self.at_rest(name).is_none() {
            self.found(name)?;
            self.drafts.drop(&self.key, name).map_err(refused)?;
        }
        Ok(nothing(Outcome::Done))
    }

    fn answered(&self, name: &str, args: &Value) -> Result<(Value, Option<Did>), Fault> {
        let value = match name {
            "drafts.hold" => json(&self.hold(read(args)?)?)?,
            "drafts.get" => json(&self.get(read(args)?)?)?,
            "drafts.save" => {
                let DraftsSave { draft } = read(args)?;
                let Saved { settled, did } = self.save(draft.as_str())?;
                return Ok((json(&settled)?, did));
            }
            "drafts.drop" => {
                let DraftsDrop { draft } = read(args)?;
                json(&self.drop(draft.as_str())?)?
            }
            _ => return Err(Refused::Unknown.into()),
        };
        Ok((value, None))
    }

    /// What the run before left: a save it did not live to tell of, and what was to be saved once its page closed.
    fn begin(&self) -> Result<Vec<Did>, Fault> {
        // An update cut halfway: nobody can say any more that they are this one's.
        let id = &self.record.id;
        let other = match self.key == *id {
            true => loose(id),
            false => id.clone(),
        };
        self.drafts.left_behind(&other).map_err(refused)?;
        let reads = |sent: &Sent| self.reads(sent);
        let left = self.drafts.settled(&self.key, reads).map_err(refused)?;
        let left = left.iter().map(|one| one.id.as_str());
        Ok(self.closed(left))
    }

    fn closed<'i>(&self, left: impl Iterator<Item = &'i str>) -> Vec<Did> {
        let saves = |id: &&str| {
            let draft = self.drafts.one(&self.key, id);
            draft.is_ok_and(|one| one.closed == held_drafts::WhenClosed::Save && !one.is_half_in())
        };
        // One that cannot go in stays held, and is there when a page asks.
        let saved = left.filter(saves).filter_map(|id| self.save(id).ok());
        saved.filter_map(|saved| saved.did).collect()
    }

    fn reads(&self, sent: &Sent) -> bool {
        if !sent.to.is_new() {
            let now = self.body(&sent.doc);
            let now = now.is_some_and(|body| docs::print_of_text(&body) == sent.print);
            // Somebody may have written over it since: what they took out does not come back.
            return now || (sent.had == 0 && self.ever_read(&sent.doc, &sent.print));
        }
        let To::New { kind, .. } = &sent.to else {
            return false;
        };
        let now = held(self.session);
        let root = now.paths.docs();
        // The document that took it may not have been there when it was said.
        let of = |kept: &&Kept| match sent.doc.is_empty() {
            true => {
                let made = |at| kept.made.is_some_and(|made| made >= at);
                let since = sent.at.is_none_or(made);
                since && policy::class_unread(&now.state, kept) == kind
            }
            false => kept.file == sent.doc,
        };
        let files: Vec<String> = now
            .state
            .papers()
            .filter(of)
            .map(|one| one.file.clone())
            .collect();
        let data = now.paths.data().to_owned();
        drop(now);
        let says = |body: &str| times(body, kind, &sent.text) > sent.had;
        files.iter().any(|file| {
            docs::read(&root, file).is_ok_and(|body| says(&body))
                || said_since(&data, file, sent.at, says)
        })
    }
}

/// Whether a document said so from then on, though it does no more: somebody took it out since.
fn said_since(
    data: &Path,
    file: &str,
    since: Option<Timestamp>,
    says: impl Fn(&str) -> bool,
) -> bool {
    let all = history::versions(data, file).into_iter();
    let later = all.filter(|one| since.is_some_and(|since| one.replaced >= since));
    let mut bodies = later.filter_map(|one| history::read(data, file, &one.print));
    bodies.any(|body| says(&body))
}

const _: () = assert!(LONGEST_HELD == held_drafts::MOST_CHARS);

/// How many times a document says these words and nothing else in their lines, as it has them and as its entries show
/// them.
fn times(body: &str, kind: &str, words: &str) -> usize {
    let words = lines_of(words.trim());
    let said = |text: &str| {
        let all = lines_of(text);
        all.windows(words.len().max(1))
            .filter(|some| *some == words)
            .count()
    };
    let shown = entries::entries(body, Cut::of(kind, body));
    let shown = shown.iter().flat_map(|one| &one.pieces);
    said(body) + shown.map(|one| said(&one.text)).sum::<usize>()
}

fn lines_of(text: &str) -> Vec<&str> {
    // A heading goes in at the depth its document gives it.
    text.lines()
        .map(|line| line.trim().trim_start_matches('#').trim_start())
        .collect()
}

/// Whether a draft is of the very block a window has open, and not of another one of its language.
fn is_of(open: &Fenced, to: &To, body: Option<&str>, at: Option<&held_drafts::Block>) -> bool {
    let To::Block { doc, language, nth } = to else {
        return false;
    };
    if *doc != open.paper.file || *language != open.language {
        return false;
    }
    let seek = Seek::Fence(language);
    let here = body
        .and_then(|body| still_sought(body, seek, open.place, &open.was))
        .map_or(open.place.nth, |(place, _)| place.nth);
    // In doubt it is still told to the window it was typed in, where nothing is written until it is clear.
    at.is_none_or(|one| one.nth == here || (!one.sure && *nth == open.place.nth))
}

fn closing(said: WhenClosed) -> held_drafts::WhenClosed {
    match said {
        WhenClosed::Save => held_drafts::WhenClosed::Save,
        WhenClosed::Keep => held_drafts::WhenClosed::Keep,
        WhenClosed::Ask => held_drafts::WhenClosed::Ask,
    }
}

fn done(doc: &str, print: Option<String>) -> Result<Settled, Fault> {
    let thing = serde_json::from_value(said!({ "doc": doc })).map_err(|_| Refused::Failed)?;
    Ok(Settled {
        answer: Outcome::Done,
        things: vec![thing],
        print,
        review: None,
    })
}

fn waiting() -> Settled {
    nothing(Outcome::Waiting)
}

fn nothing(answer: Outcome) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review: None,
    }
}

fn tell(app: &AppHandle, record: &Installed, label: Option<&str>, did: Did) {
    match did {
        Did::Written(written) => drop(plugin_docs::said(app, record, written)),
        Did::Put(put) => put.shown(app, label, &app.state::<Views>()),
    }
}

/// Each page is a hand of its own, for one window may show two of the same plugin.
fn writer(label: &str, page: Option<&str>) -> String {
    format!("{label}/{}", page.unwrap_or_default())
}

fn at_desk<T>(
    app: &AppHandle,
    record: &Installed,
    (writer, hand): (&str, Option<&HandAt>),
    blocks: Blocks,
    stopped: &dyn Fn() -> bool,
    run: impl FnOnce(&Desk<'_>) -> T,
) -> T {
    let drafts = app.state::<Drafts>();
    run(&Desk {
        session: &app.state::<Mutex<Session>>(),
        drafts: &drafts.held,
        saves: &drafts.saves,
        record,
        key: key_of(record),
        writer,
        hand,
        chosen: &|at| plugin_docs::handed(app, record, Some(at)).chosen,
        stopped,
        blocks,
    })
}

/// Before any page of a plugin asks: what it held when Tisty was cut or closed goes where it was going.
pub fn begun(app: &AppHandle, record: &Installed) {
    let drafts = app.state::<Drafts>();
    let mut begun = drafts.begun.lock().unwrap_or_else(PoisonError::into_inner);
    if !begun.insert(key_of(record)) {
        return;
    }
    let _asked = crate::UNFINISHED.after();
    let did = at_desk(app, record, ("", None), Blocks::Any, &|| false, |desk| {
        desk.begin()
    });
    // One that could not be looked at now is looked at the next time it is asked for.
    if did.is_err() {
        begun.remove(&key_of(record));
    }
    told(app, record, did.unwrap_or_default());
}

/// What Tisty saved by itself.
fn told(app: &AppHandle, record: &Installed, did: Vec<Did>) {
    if did.is_empty() {
        return;
    }
    for one in did {
        tell(app, record, None, one);
    }
    super::live::moved(app, AREA, Some(&record.id));
}

pub fn answer(asked: &Asked<'_>) -> Result<Value, Fault> {
    let (app, record) = (asked.app, asked.record);
    begun(app, record);
    let open = plugin_window::fenced_of(&app.state::<Views>(), asked.label);
    let blocks = open
        .filter(|one| one.plugin == record.id)
        .map_or(Blocks::None, |one| Blocks::Open(Box::new(one)));
    let from = writer(asked.label, asked.page);
    let from = (from.as_str(), asked.hand);
    let (value, did) = at_desk(app, record, from, blocks, asked.stopped, |desk| {
        desk.answered(asked.door.name, asked.args)
    })?;
    if let Some(did) = did {
        tell(app, record, Some(asked.label), did);
    }
    if asked.door.name != "drafts.get" {
        super::live::moved(app, AREA, Some(&record.id));
    }
    // A window that went meanwhile was told gone before this was held.
    if app.get_webview_window(asked.label).is_none() {
        window_gone(app, asked.label);
    }
    Ok(value)
}

/// The person was told that the words of a window were not saved, and closed it all the same.
pub fn left_unsaved<R: tauri::Runtime>(app: &AppHandle<R>, label: &str) {
    if let Some(drafts) = app.try_state::<Drafts>() {
        drafts.left_unsaved(label);
    }
}

/// Pages that are gone: each draft no other page has open does what its last one said.
fn gone(app: &AppHandle, pages: impl Fn(&str) -> bool) {
    let _asked = crate::UNFINISHED.after();
    let left = app.state::<Drafts>().held.closed(pages);
    for (key, id) in left {
        let name = id_in(&key);
        let record = app.state::<Approved>().record(name);
        let Some(record) = record.filter(|one| key_of(one) == key) else {
            // Closed or changing right now: looked at again once it is back.
            let drafts = app.state::<Drafts>();
            let mut begun = drafts.begun.lock().unwrap_or_else(PoisonError::into_inner);
            begun.remove(&key);
            continue;
        };
        let did = at_desk(app, &record, ("", None), Blocks::Any, &|| false, |desk| {
            desk.closed(std::iter::once(id.as_str()))
        });
        told(app, &record, did);
    }
}

/// The window says a page of its own is gone, once all the page had asked is answered.
#[tauri::command(async)]
pub fn plugin_page_gone(window: tauri::WebviewWindow, page: String) {
    let page = writer(window.label(), Some(&page));
    gone(window.app_handle(), |one| one == page);
}

/// That page was given the whole of a document again.
#[tauri::command(async)]
pub fn plugin_page_read(
    window: tauri::WebviewWindow,
    approved: tauri::State<'_, Approved>,
    drafts: tauri::State<'_, Drafts>,
    id: String,
    page: String,
    print: String,
) {
    if let Some(record) = approved.record(&id) {
        let page = writer(window.label(), Some(&page));
        drafts.held.read_again(&key_of(&record), &page, &print);
    }
}

/// A window went with all its pages, which had no time to say so. Told on the thread of the windows, which never waits.
pub fn window_gone(app: &AppHandle, label: &str) {
    let (app, window, label) = (app.clone(), label.to_owned(), writer(label, None));
    std::thread::spawn(move || {
        for key in app.state::<Drafts>().let_go(&window) {
            let id = key.strip_suffix(LOOSE).unwrap_or(&key);
            super::live::moved(&app, AREA, Some(id));
        }
        gone(&app, |one| one.starts_with(&label));
    });
}

/// What the run before left of the plugins that are open, whether or not they ask for it.
pub fn all_begun(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        for record in app.state::<Approved>().records() {
            begun(&app, &record);
        }
    });
}

#[cfg(test)]
#[path = "drafts_test.rs"]
mod tests;
