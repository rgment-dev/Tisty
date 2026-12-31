//! The rows that ask for documents by what they say, turned each time into the documents that say it now.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use tisty_core::api::documents::selecting::{self, Headers, Picked, Selection};
use tisty_core::cache::Cache;
use tisty_core::model::{DocId, Kept};
use tisty_core::text::folded;
use tisty_core::{DeviceId, State};
use tisty_markdown::front;
use tisty_plugin::calls::Fault;
use tisty_plugin::calls::trees::{
    MOST_ROWS, TreeDocs, TreeNote, TreeNoteOf, TreeRow, TreeSort, as_a_name,
};

use super::{Ground, ROWS, Sight};
use crate::plugin_next::selected::selection;

/// Whether every one asks for something Tisty can look for.
pub fn fits(rows: &[TreeRow]) -> Result<(), Fault> {
    rows.iter().try_for_each(|row| match row {
        TreeRow::Docs(docs) => looked_for(docs).map(|_| ()),
        row => fits(row.rows()),
    })
}

/// The rows an earlier Tisty knows.
pub fn without(rows: Vec<TreeRow>) -> Vec<TreeRow> {
    rows.into_iter()
        .filter(|row| !matches!(row, TreeRow::Docs(_)))
        .map(|row| row.holding(without))
        .collect()
}

pub fn any(rows: &[TreeRow]) -> bool {
    rows.iter()
        .any(|row| matches!(row, TreeRow::Docs(_)) || any(row.rows()))
}

fn looked_for(docs: &TreeDocs) -> Result<Selection, Fault> {
    let filter = serde_json::from_value(docs.filter.clone()).map_err(|_| Fault::invalid(ROWS))?;
    // Only the document whose pages are asked for is looked up, and a row asks for none.
    selection(filter, &|_| None, ROWS)
}

/// Why a document that a row asks for is after the rows and not in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Apart {
    /// Nobody could read what it says on this computer.
    Unread,
    /// It says something the row does not know, or two things that cannot both be.
    Strange,
    /// The tree has all the rows it may.
    Full,
}

pub struct Answered {
    pub rows: Vec<TreeRow>,
    /// By the file of the document.
    pub apart: BTreeMap<String, Apart>,
}

/// The rows with each document once: where a row names it, and otherwise in the first that asks for it.
pub fn answered(sight: &Sight<'_>, (paths, computer): Ground<'_>, rows: Vec<TreeRow>) -> Answered {
    if !any(&rows) {
        let apart = BTreeMap::new();
        return Answered { rows, apart };
    }
    let mut named = BTreeSet::new();
    let many = counted(&rows, &mut named);
    let state = sight.state;
    let reached = state.papers().filter(|kept| sight.sees(kept));
    let mut answering = Answering {
        state,
        reached: reached.map(|kept| kept.id).collect(),
        headers: Headers::default(),
        docs: &paths.docs(),
        // Without it each header is read from its file.
        cache: Cache::open(paths.cache()).ok().flatten(),
        computer,
        plugin: &sight.record.id,
        taken: named,
        left: MOST_ROWS.saturating_sub(many),
        apart: BTreeMap::new(),
    };
    let rows = answering.rows(rows);
    let Answering {
        mut apart, taken, ..
    } = answering;
    apart.retain(|file, _| !taken.contains(file));
    Answered { rows, apart }
}

fn counted(rows: &[TreeRow], named: &mut BTreeSet<String>) -> usize {
    rows.iter()
        .map(|row| {
            if let TreeRow::Doc { id, .. } = row {
                named.insert(id.clone());
            }
            usize::from(!matches!(row, TreeRow::Docs(_))) + counted(row.rows(), named)
        })
        .sum()
}

struct Answering<'a> {
    state: &'a State,
    reached: BTreeSet<DocId>,
    headers: Headers,
    docs: &'a Path,
    cache: Option<Cache>,
    computer: &'a DeviceId,
    plugin: &'a str,
    /// The files of the documents a row has already.
    taken: BTreeSet<String>,
    left: usize,
    apart: BTreeMap<String, Apart>,
}

struct Entry<'a> {
    kept: &'a Kept,
    head: bool,
    row: TreeRow,
}

/// Where a group goes: those said to go first in that order, and the others by their names.
type Place = Vec<(usize, String, String)>;

impl Answering<'_> {
    fn rows(&mut self, rows: Vec<TreeRow>) -> Vec<TreeRow> {
        rows.into_iter()
            .flat_map(|row| match row {
                TreeRow::Docs(docs) => self.docs(&docs),
                row => vec![row.holding(|rows| self.rows(rows))],
            })
            .collect()
    }

    fn docs(&mut self, docs: &TreeDocs) -> Vec<TreeRow> {
        let Ok(wanted) = looked_for(docs) else {
            return Vec::new();
        };
        let reached = &self.reached;
        let sight = selecting::Sight {
            state: self.state,
            root: self.docs,
            cache: self.cache.as_ref(),
            computer: self.computer,
            plugin: self.plugin,
            reaches: &|kept| reached.contains(&kept.id),
        };
        let selected = wanted.over_read(&sight, &mut self.headers);
        for (all, why) in [
            (&selected.unread, Apart::Unread),
            (&selected.strange, Apart::Strange),
        ] {
            self.leaves(all, why);
        }
        let mut picked = selected.picked;
        picked.retain(|one| !self.taken.contains(&one.kept.file));
        if !docs.by.is_empty() || docs.state.is_some() || docs.note.is_some() {
            let kept: Vec<&Kept> = picked.iter().map(|one| one.kept).collect();
            (self.headers).read(self.docs, self.cache.as_ref(), &kept);
            let shut = |kept: &&Kept| self.headers.of(kept.id).is_none();
            let unread: Vec<&Kept> = kept.into_iter().filter(shut).collect();
            self.leaves(&unread, Apart::Unread);
        }
        let mut groups: BTreeMap<Place, (String, Vec<Entry<'_>>)> = BTreeMap::new();
        for one in &picked {
            let said = Said::of(one, &self.headers);
            let Some((place, name)) = placed(docs, &said) else {
                continue;
            };
            let entry = Entry {
                kept: one.kept,
                head: one.head,
                row: row_of(docs, one.kept, &said),
            };
            let group = groups.entry(place).or_insert_with(|| (name, Vec::new()));
            group.1.push(entry);
        }
        let heads = !wanted.head.is_empty();
        (groups.into_values())
            .flat_map(|(name, entries)| self.group(docs, name, entries, heads))
            .collect()
    }

    fn leaves(&mut self, docs: &[&Kept], why: Apart) {
        let files = docs.iter().map(|kept| kept.file.clone());
        self.apart.extend(files.map(|file| (file, why)));
    }

    fn group(
        &mut self,
        docs: &TreeDocs,
        name: String,
        mut entries: Vec<Entry<'_>>,
        heads: bool,
    ) -> Vec<TreeRow> {
        sorted(docs.sort, &mut entries);
        let bare = docs.by.is_empty() || (heads && entries.len() == 1);
        let own = usize::from(!bare);
        let room = self.left.saturating_sub(own).min(entries.len());
        let over: Vec<&Kept> = (entries.split_off(room).iter())
            .map(|one| one.kept)
            .collect();
        self.leaves(&over, Apart::Full);
        if entries.is_empty() {
            return Vec::new();
        }
        self.left -= entries.len() + own;
        (self.taken).extend(entries.iter().map(|one| one.kept.file.clone()));
        let rows = entries.into_iter().map(|one| one.row).collect();
        match bare {
            true => rows,
            false => vec![TreeRow::Group {
                name,
                note: None,
                rows,
            }],
        }
    }
}

/// What a document says by the name of a part or of a field, the part first.
struct Said<'a> {
    parts: &'a BTreeMap<String, String>,
    fields: Vec<front::Field>,
}

impl<'a> Said<'a> {
    fn of(one: &'a Picked<'_>, headers: &Headers) -> Self {
        let header = headers.of(one.kept.id);
        Self {
            parts: &one.parts,
            fields: header.map(front::fields).unwrap_or_default(),
        }
    }

    /// Of a field with several values, the first.
    fn by(&self, name: &str) -> Option<&str> {
        let field = || {
            let mut named = self.fields.iter();
            let one = named.find(|one| one.key.eq_ignore_ascii_case(name))?;
            one.values.first()
        };
        self.parts.get(name).or_else(field).map(String::as_str)
    }
}

fn called(docs: &TreeDocs, said: &str) -> Option<String> {
    as_a_name(docs.names.get(said).map_or(said, String::as_str))
}

/// Where its group goes and what it is called, or nothing for one that lacks what says so.
fn placed(docs: &TreeDocs, said: &Said<'_>) -> Option<(Place, String)> {
    let mut place = Place::new();
    let mut name = String::new();
    for by in &docs.by {
        let value = said.by(by)?;
        name = called(docs, value)?;
        let first = docs.first.iter().position(|one| one == value);
        place.push((first.unwrap_or(usize::MAX), folded(&name), value.to_owned()));
    }
    Some((place, name))
}

fn row_of(docs: &TreeDocs, kept: &Kept, said: &Said<'_>) -> TreeRow {
    let note = |note: &TreeNoteOf| {
        let name = match &note.from {
            Some(from) => Some(called(docs, said.by(from)?)?),
            None => None,
        };
        Some(TreeNote {
            id: note.id.clone(),
            name,
        })
    };
    TreeRow::Doc {
        id: kept.file.clone(),
        state: (docs.state.as_ref()).and_then(|from| as_a_name(said.by(from)?)),
        note: docs.note.as_ref().and_then(note),
        icon: docs.icon.clone(),
    }
}

fn sorted(sort: TreeSort, entries: &mut [Entry<'_>]) {
    let title = |kept: &Kept| folded(kept.title.as_deref().unwrap_or(&kept.file));
    match sort {
        TreeSort::Order => entries.sort_by(|one, two| one.kept.order.cmp(&two.kept.order)),
        TreeSort::Title => entries.sort_by_cached_key(|one| title(one.kept)),
        TreeSort::Changed => entries.sort_by_key(|one| Reverse(one.kept.wrote)),
        TreeSort::Made => entries.sort_by_key(|one| Reverse(one.kept.made)),
    }
    entries.sort_by_key(|one| !one.head);
}
