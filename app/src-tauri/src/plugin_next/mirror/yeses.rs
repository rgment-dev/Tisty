//! What a mirror keeps waiting for the person's yes, asked once for each document however many files would say the same.
//! They see it whole, with every reason it waits for, and their yes is for that alone.

use std::ops::Range;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::json;
use tisty_core::api::syncing::mirror::{
    Act, Answer as Told, Foreseen, Side, Waiting, Why, unsigned, waiting, waits, would_all,
};
use tisty_core::event::Whose;
use tisty_plugin::package::sha256;
use tisty_plugin::record::Installed;

use super::clashes::{
    Asks, Chosen, ClashTold, Kept, Spotted, Table, heard, may_answer, name, on_table, written,
};
use super::here;
use super::list::Looked;
use super::naming::ShownScript;
use super::unborn::Becomes;
use crate::plugin_next::reviews::deciding::{Looked as Compared, lines_seen, looked as compared};
use crate::{Answer, Refusal, Session};

/// Every reason, in the order they are told.
const WHYS: [&str; 7] = [
    "others",
    "elsewhere",
    "first",
    "runs",
    "file",
    "alike",
    "asks",
];
/// Those that a yes ends for the document, and not only for what it says now.
const ONCE: [&str; 2] = ["elsewhere", "first"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Named {
    /// What the person calls the folder.
    place: String,
    file: String,
}

/// Lines another program would run as it reads them.
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Run {
    kind: &'static str,
    /// The first of them, counted from one.
    at: usize,
    lines: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct YesShown {
    review: String,
    /// The name of the plugin whose mirror it is.
    by: String,
    title: String,
    asks: Asks,
    files: Vec<Named>,
    whys: Vec<&'static str>,
    runs: Vec<Run>,
    /// Those that what goes out calls.
    scripts: Vec<ShownScript>,
    /// Which of the lines compared a program would run.
    marks: Vec<usize>,
    /// The print of all they see, which the yes hands back.
    print: String,
    looked: Compared,
    /// A line that carries a secret is covered in what is shown.
    veiled: bool,
    /// There is no file yet.
    new: bool,
    /// Where its document will be, when there is none yet.
    becomes: Option<Becomes>,
    /// The file says so already.
    same: bool,
    yes: Kept,
    /// Once let out, what the person changes in it later goes with no more asking.
    after: bool,
}

/// The files of one document that a single yes is for: whoever keeps them is one, and they say the same.
struct Group<'a> {
    whose: Option<Whose>,
    waits: Waiting,
    /// Another program runs the whole file by its name.
    file: bool,
    whys: Vec<&'static str>,
    /// Of any of its files: the yes opens every folder of that mirror for the document.
    after: bool,
    becomes: Option<Becomes>,
    act: Act,
    files: Vec<(usize, &'a Foreseen, String)>,
}

impl Group<'_> {
    fn alike(&self, other: &Self) -> bool {
        let words = |one: &Option<Vec<u8>>| one.as_deref().map(plainly);
        self.whose == other.whose
            && self.waits.keep == other.waits.keep
            && self.waits.runs == other.waits.runs
            && (self.file, held(self.act)) == (other.file, held(other.act))
            && words(&self.waits.was) == words(&other.waits.was)
            && plainly(&self.waits.will) == plainly(&other.waits.will)
    }

    fn joined(&mut self, other: Self) {
        let has = |why: &&str| self.whys.contains(why) || other.whys.contains(why);
        self.whys = WHYS.into_iter().filter(has).collect();
        self.after |= other.after;
        self.files.extend(other.files);
    }

    fn print(&self) -> String {
        let files = self.files.iter();
        let files: Vec<_> = files
            .map(|(_, seen, name)| json!([name, seen.here, seen.there]))
            .collect();
        let runs: Vec<_> = self
            .waits
            .runs
            .iter()
            .map(|one| [one.start, one.end])
            .collect();
        let said = json!([
            files,
            self.waits.keep,
            self.whys,
            self.after,
            runs,
            self.waits.was.as_deref().map(sha256),
            sha256(&self.waits.will),
            held(self.act).is_some(),
            self.becomes,
        ]);
        sha256(said.to_string().as_bytes())
    }
}

fn held(act: Act) -> Option<Why> {
    match act {
        // Its passwords are asked about once the rest has their yes.
        Act::Wait(why) if why.of_keys() => None,
        Act::Wait(why) => Some(why),
        _ => None,
    }
}

/// How each file ends its lines, and whether it has a mark in front, makes no two questions of one.
fn plainly(words: &[u8]) -> String {
    let said = String::from_utf8_lossy(words);
    said.trim_start_matches('\u{feff}').replace("\r\n", "\n")
}

fn why_of(why: Why, file: bool) -> &'static str {
    match why {
        Why::Others => "others",
        Why::Elsewhere => "elsewhere",
        Why::First => "first",
        Why::Runs => "runs",
        Why::Alike => "alike",
        _ if file => "file",
        _ => "asks",
    }
}

fn kind_of(lines: &[String]) -> &'static str {
    match lines.first() {
        Some(first) if first.contains("```!") => "block",
        Some(first) if lines.len() == 1 && first.contains("!`") => "line",
        _ => "header",
    }
}

fn runs_of((was, will): (&str, &[u8]), runs: &[Range<usize>], bared: bool) -> (Vec<Run>, bool) {
    let text = plainly(will).replace('\r', "\n");
    let shown = |bared| lines_seen(&text, was, bared);
    let (bare, seen) = (shown(true), shown(bared));
    let mut veiled = false;
    let run = |one: &Range<usize>| {
        let mut lines = seen.get(one.clone())?.to_vec();
        veiled |= lines != bare[one.clone()];
        while lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.pop();
        }
        Some(Run {
            kind: kind_of(&bare[one.clone()][..lines.len()]),
            at: one.start + 1,
            lines,
        })
    };
    let runs = runs.iter().filter_map(run).collect();
    (runs, veiled)
}

/// Where those lines are among the ones compared.
fn marks_of(looked: &Compared, will: &[u8], runs: &[Range<usize>]) -> Vec<usize> {
    // A lone return ends a line for the program and not for who compares, so they would not be the same lines.
    if plainly(will).contains('\r') {
        return Vec::new();
    }
    let mut at = 0;
    let mut marks = Vec::new();
    for (nth, line) in looked.lines.iter().enumerate() {
        if line.side == "tisty" {
            continue;
        }
        if runs.iter().any(|one| one.contains(&at)) {
            marks.push(nth);
        }
        at += 1;
    }
    marks
}

impl Table<'_> {
    /// Whether what it names waits for a yes, and not for a choice.
    pub(super) fn asks(&self, review: &str) -> bool {
        self.asked(review).is_some()
    }

    fn asked(&self, review: &str) -> Option<&Foreseen> {
        let mut all = self.seen.iter().zip(&self.things);
        all.find(|(seen, one)| waits(seen) && name(one.from, seen) == review)
            .map(|(seen, _)| seen)
    }

    fn groups(&self, doc: &str) -> Vec<Group<'_>> {
        let all = self.seen.iter().enumerate();
        let all: Vec<_> = all
            .filter(|(_, seen)| seen.doc == doc && waits(seen))
            .filter_map(|(nth, seen)| {
                Some((nth, seen, waiting(self.book, &self.things[nth], seen)?))
            })
            .collect();
        if all.is_empty() {
            return Vec::new();
        }
        let said: Vec<_> = all
            .iter()
            .map(|(nth, seen, one)| (*nth, *seen, one.keep))
            .collect();
        let acts = would_all(&self.looked.home(), self.book, &self.things, &said);
        let mut groups: Vec<Group<'_>> = Vec::new();
        for ((nth, seen, waits), act) in all.into_iter().zip(acts) {
            let one = self.group(nth, seen, waits, act);
            match groups.iter_mut().find(|other| other.alike(&one)) {
                Some(other) => other.joined(one),
                None => groups.push(one),
            }
        }
        groups
    }

    fn group<'s>(&self, nth: usize, seen: &'s Foreseen, waits: Waiting, act: Act) -> Group<'s> {
        let one = &self.things[nth];
        let file = waits.keep == Side::Doc && here::runs(&one.at);
        let act = match act {
            Act::Bring => {
                let will = std::str::from_utf8(&waits.will).ok();
                self.takes_in(one, will).map_or_else(Act::Wait, |()| act)
            }
            act => act,
        };
        let why = |why: &Why| why_of(*why, file);
        let whys: Vec<_> = waits.whys.iter().map(why).collect();
        Group {
            whose: unsigned(one.from).map(|(by, _, _)| by),
            file,
            after: waits.keep == Side::Doc
                && ONCE.iter().any(|one| whys.contains(one))
                && !whys.contains(&"asks"),
            whys,
            becomes: self.becomes(one, &waits.will),
            waits,
            act,
            files: vec![(nth, seen, name(one.from, seen))],
        }
    }

    fn group_of(&self, review: &str) -> Answer<Group<'_>> {
        let gone = || Refusal::of("clashGone");
        let doc = &self.asked(review).ok_or_else(gone)?.doc;
        let mut all = self.groups(doc).into_iter();
        all.find(|one| one.files.iter().any(|(_, _, name)| name == review))
            .ok_or_else(|| Refusal::of("reviewChanged"))
    }

    pub(super) fn yes_shown(&self, review: &str, bared: bool) -> Answer<YesShown> {
        let group = self.group_of(review)?;
        let (first, seen, _) = &group.files[0];
        let waits = &group.waits;
        let said = |words: &[u8]| String::from_utf8_lossy(words).into_owned();
        let was = waits.was.as_deref().map(said).unwrap_or_default();
        let will = said(&waits.will);
        let looked = match compared(&was, &will, bared) {
            // Nothing moves in the file, and the yes is for these words all the same.
            looked if looked.lines.is_empty() && !looked.is_long() => looked.whole(&will, bared),
            looked => looked,
        };
        let (runs, covered) = runs_of((&was, &waits.will), &waits.runs, bared);
        let named = |(nth, _, _): &(usize, &Foreseen, String)| {
            let (place, file) = self.place(*nth);
            Named { place, file }
        };
        Ok(YesShown {
            review: review.to_owned(),
            by: self.by(*first),
            title: match &group.becomes {
                Some(new) => new.title.clone(),
                None => self.title(&seen.doc),
            },
            asks: asks_of(waits.keep),
            files: group.files.iter().map(named).collect(),
            whys: group.whys.clone(),
            marks: marks_of(&looked, &waits.will, &waits.runs),
            runs,
            scripts: self.scripts(*first),
            print: group.print(),
            veiled: looked.veiled() || covered,
            looked,
            new: waits.was.is_none(),
            becomes: group.becomes.clone(),
            same: waits.was.as_ref() == Some(&waits.will),
            yes: Kept {
                may: held(group.act).is_none(),
                why: held(group.act).map(|_| self.says(group.act)),
            },
            after: group.after,
        })
    }

    /// What to write down of a yes, only while all of it is as the person saw it.
    fn let_go(&self, review: &str, print: &str) -> Answer<Chosen> {
        let group = self.group_of(review)?;
        if group.print() != print {
            return Err(Refusal::of("reviewChanged"));
        }
        if held(group.act).is_some() {
            return Err(Refusal::of("clashNotThat"));
        }
        let told = |(_, seen, _): &(usize, &Foreseen, String)| {
            let answer = Told {
                keep: group.waits.keep,
                here: seen.here.clone()?,
                there: seen.there.clone(),
                anew: false,
            };
            Some((Spotted::of(seen), answer))
        };
        Ok(Chosen {
            told: group.files.iter().filter_map(told).collect(),
            tells: group.files.iter().find_map(|(nth, _, _)| self.tells(*nth)),
        })
    }

    /// One for each question there is about a document.
    pub(super) fn yeses(&self, doc: &str) -> Vec<ClashTold> {
        let told = |group: Group<'_>| {
            let (nth, _, review) = &group.files[0];
            ClashTold {
                review: review.clone(),
                by: self.by(*nth),
                file: self.place(*nth).1,
                asks: asks_of(group.waits.keep),
                covered: 0,
            }
        };
        self.groups(doc).into_iter().map(told).collect()
    }
}

fn asks_of(keep: Side) -> Asks {
    match keep {
        Side::Doc => Asks::Out,
        Side::File => Asks::In,
    }
}

#[tauri::command(async)]
pub fn waiting_let(
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    review: String,
    print: String,
) -> Answer<()> {
    use tauri::Manager;
    may_answer(&window, &session, &review)?;
    let tells = settled(&session, Looked::wanted, (&review, &print))?;
    heard(window.app_handle(), tells);
    Ok(())
}

/// Written down alone: the next round looks at all of it again and does it.
pub(crate) fn settled(
    session: &Mutex<Session>,
    wanted: impl FnOnce(&Looked) -> Vec<Installed>,
    (review, print): (&str, &str),
) -> Answer<Option<String>> {
    let chosen = on_table(session, wanted, |table| table.let_go(review, print))?;
    written(session, chosen)
}

#[cfg(test)]
#[path = "yeses_test.rs"]
mod tests;
