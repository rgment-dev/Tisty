use std::ops::Range;

use crate::entries::{By, Entry, PieceKind, entries};
use crate::entries_changed::{At, Lines, found, parts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unplaced {
    /// The document has no such entry.
    Gone,
    /// It cannot go there: that is no place among those of its kind, or it is inside of it.
    Nowhere,
    /// The days go by their date, and words that are no note go with what they are in.
    Fixed,
    /// Another entry would no longer be what it was.
    Breaks,
}

/// What an entry is made of, to tell whether one still says what it did wherever it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Head {
        said: String,
        level: Option<u8>,
    },
    Piece {
        kind: PieceKind,
        said: String,
    },
    /// Two of them side by side are read as one, so only their lines count.
    Words(Vec<String>),
}

fn parts_of(lines: &Lines<'_>, entry: &Entry, by: By) -> Vec<Part> {
    let head = (by != By::Notes && entry.heading.is_some()).then(|| Part::Head {
        said: lines.said(&(entry.lines.start..entry.words)).to_owned(),
        level: entry.level,
    });
    let pieces = entry.pieces.iter().map(|one| {
        let said = lines.said(&one.lines);
        match one.kind {
            PieceKind::Words => Part::Words(worded(said)),
            kind => Part::Piece {
                kind,
                said: said.to_owned(),
            },
        }
    });
    head.into_iter().chain(pieces).collect()
}

fn worded(said: &str) -> Vec<String> {
    let lines = said.lines().filter(|line| !line.trim().is_empty());
    lines.map(str::to_owned).collect()
}

fn together(all: impl IntoIterator<Item = Part>) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    for one in all {
        match (out.last_mut(), one) {
            (Some(Part::Words(had)), Part::Words(more)) => had.extend(more),
            (_, one) => out.push(one),
        }
    }
    out
}

/// Where an entry of the document that comes was before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Here(At),
    /// Among those taken out of it once, by its place then.
    Back(At),
    New,
}

type Tagged = Vec<(Part, From)>;

/// The document that comes, and which of the entries before each one of it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub whole: String,
    pub from: Vec<(From, At)>,
}

impl Placed {
    fn same(cut: &Cut<'_>) -> Self {
        let from = cut.tagged(From::Here).into_iter().map(|(_, from)| from);
        let at = |from: From| match from {
            From::Here(at) | From::Back(at) => Some((from, at)),
            From::New => None,
        };
        Self {
            whole: cut.lines.body().to_owned(),
            from: from.filter_map(at).collect(),
        }
    }
}

/// A document cut in its entries, each with what it is made of.
struct Cut<'a> {
    lines: Lines<'a>,
    all: Vec<Entry>,
    parts: Vec<Vec<Part>>,
    by: By,
}

impl<'a> Cut<'a> {
    fn of(body: &'a str, by: By) -> Self {
        let lines = Lines::of(body);
        let all = entries(body, by);
        let parts = all.iter().map(|one| parts_of(&lines, one, by)).collect();
        Self {
            lines,
            all,
            parts,
            by,
        }
    }

    fn place(&self, entry: usize, nth: usize) -> At {
        let headed = self.headed(entry);
        let whole = nth < headed || (self.by == By::Notes && self.all[entry].heading.is_some());
        At {
            entry,
            piece: (!whole).then(|| nth - headed),
        }
    }

    /// How many of its parts are its heading: one, or none.
    fn headed(&self, entry: usize) -> usize {
        self.parts[entry].len() - self.all[entry].pieces.len()
    }

    fn tagged_of(&self, entry: usize, from: impl Fn(At) -> From) -> Tagged {
        let parts = self.parts[entry].iter().cloned().enumerate();
        parts
            .map(|(nth, one)| (one, from(self.place(entry, nth))))
            .collect()
    }

    fn tagged(&self, from: impl Fn(At) -> From + Copy) -> Tagged {
        let all = 0..self.all.len();
        all.flat_map(|entry| self.tagged_of(entry, from)).collect()
    }

    /// That text, when it is cut in just those, with the same before the first of them.
    fn reads(&self, whole: String, then: Tagged) -> Option<Placed> {
        let now = Cut::of(&whole, self.by);
        let noted = tisty_markdown::front::noted;
        let still = now.head() == self.head() && noted(&whole) == noted(self.lines.body());
        let from = still.then(|| along(&then, &now)).flatten()?;
        Some(Placed { whole, from })
    }

    fn head(&self) -> Vec<String> {
        let from = self
            .all
            .first()
            .map_or(self.lines.count(), |one| one.lines.start);
        worded(self.lines.said(&(0..from)))
    }

    /// The words over the first heading or note, when there are.
    fn opening(&self) -> Option<usize> {
        let first = self.all.first()?;
        first.heading.is_none().then_some(0)
    }

    /// The first line of words from there on, or none when only blanks are left.
    fn next(&self, line: usize) -> Option<usize> {
        self.lines.worded_from(line)
    }

    /// An entry goes with the sections under it, or they would hang from another.
    fn under(&self, entry: usize) -> Range<usize> {
        let level = match self.by {
            By::Headings => self.all[entry].level,
            By::Days | By::Notes => None,
        };
        let deeper =
            |one: &&Entry| level.is_some_and(|level| one.level.is_some_and(|its| its > level));
        entry..entry + 1 + self.all[entry + 1..].iter().take_while(deeper).count()
    }

    fn end_of(&self, entry: usize) -> usize {
        self.all[entry].lines.end
    }
}

// Two runs of words side by side are read as one, so of those only the first is told apart.
fn along(then: &Tagged, now: &Cut<'_>) -> Option<Vec<(From, At)>> {
    let is = now.tagged(From::Here);
    let whole = |all: &Tagged| together(all.iter().map(|(part, _)| part.clone()));
    if whole(then) != whole(&is) {
        return None;
    }
    let words = |one: &(Part, From)| matches!(one.0, Part::Words(_));
    let runs = |all: &Tagged| -> Vec<Vec<From>> {
        let runs = all.chunk_by(|one, other| words(one) && words(other));
        runs.map(|run| run.iter().map(|(_, from)| *from).collect())
            .collect()
    };
    let mut from = Vec::with_capacity(is.len());
    for (was, now) in runs(then).into_iter().zip(runs(&is)) {
        let alike = was.len() == now.len();
        let pairs = was.into_iter().zip(now);
        for (was, now) in pairs.take(if alike { usize::MAX } else { 1 }) {
            if let From::Here(at) = now {
                from.push((was, at));
            }
        }
    }
    Some(from)
}

/// The document with those words before that line, or at its end, and a blank line on each side of them.
fn put(lines: &Lines<'_>, before: Option<usize>, said: &str) -> String {
    let body = lines.body();
    let ending = lines.ending(before.unwrap_or(lines.count()));
    let apart = ending.repeat(2);
    let from = before.map_or(body.len(), |line| lines.begins(line));
    // The blanks that end the last line of words are its own.
    let up = lines
        .last_worded(0..before.unwrap_or(lines.count()))
        .map_or(0, |line| lines.ends(line));
    let (above, gap, below) = (&body[..up], &body[up..from], &body[from..]);
    match (above.is_empty(), below.is_empty()) {
        (true, true) => [said, ending].concat(),
        (true, false) => [gap, said, &apart, below].concat(),
        (false, true) => {
            let gap = if gap.is_empty() { ending } else { gap };
            [above, &apart, said, gap].concat()
        }
        (false, false) if parts(gap) => [above, gap, said, &apart, below].concat(),
        (false, false) => [above, gap, ending, said, &apart, below].concat(),
    }
}

/// What moves, and the line it goes before; without one it goes at the end.
struct Way {
    from: Range<usize>,
    before: Option<usize>,
    then: Tagged,
}

/// The document with that entry before the other, or after them all, and no byte of the others changed.
pub fn moved(body: &str, by: By, at: At, before: Option<At>) -> Result<Placed, Unplaced> {
    let cut = Cut::of(body, by);
    let (entry, piece) = found(&cut.all, at).map_err(|_| Unplaced::Gone)?;
    if let Some(before) = before {
        found(&cut.all, before).map_err(|_| Unplaced::Gone)?;
    }
    let way = match piece {
        Some(piece) if by != By::Notes => {
            if piece.kind != PieceKind::Note {
                return Err(Unplaced::Fixed);
            }
            piece_way(&cut, at, before)?
        }
        _ if entry.heading.is_none() || by == By::Days => return Err(Unplaced::Fixed),
        _ => whole_way(&cut, at.entry, before)?,
    };
    let Way { from, before, then } = way;
    if before == Some(from.start) || before == cut.next(from.end) {
        return Ok(Placed::same(&cut));
    }
    let said = cut.lines.said(&unblank(&cut.lines, from.clone()));
    let with = put(&cut.lines, before, said);
    let grown = with.split_inclusive('\n').count() - cut.lines.count();
    let shift = match before {
        Some(line) if line <= from.start => grown,
        _ => 0,
    };
    let whole = Lines::of(&with).without(&(from.start + shift..from.end + shift));
    cut.reads(whole, then).ok_or(Unplaced::Breaks)
}

fn unblank(lines: &Lines<'_>, at: Range<usize>) -> Range<usize> {
    let end = lines
        .last_worded(at.clone())
        .map_or(at.start, |one| one + 1);
    at.start..end
}

fn whole_way(cut: &Cut<'_>, entry: usize, before: Option<At>) -> Result<Way, Unplaced> {
    let goes = cut.under(entry);
    let to = match before {
        None => cut.all.len(),
        Some(At { entry, piece }) => {
            let there = &cut.all[entry];
            let whole = piece.is_none() || cut.by == By::Notes;
            if !whole || there.heading.is_none() || goes.contains(&entry) && entry != goes.start {
                return Err(Unplaced::Nowhere);
            }
            // Before a deeper one, it would take the sections that follow from the one they are under.
            if cut.by == By::Headings && there.level > cut.all[goes.start].level {
                return Err(Unplaced::Nowhere);
            }
            entry
        }
    };
    let mut then = Tagged::new();
    for nth in 0..=cut.all.len() {
        if nth == to {
            then.extend(goes.clone().flat_map(|one| cut.tagged_of(one, From::Here)));
        }
        if nth < cut.all.len() && !goes.contains(&nth) {
            then.extend(cut.tagged_of(nth, From::Here));
        }
    }
    Ok(Way {
        from: cut.all[goes.start].lines.start..cut.end_of(goes.end - 1),
        before: cut.all.get(to).map(|one| one.lines.start),
        then,
    })
}

// A note is moved among the pieces of the entries of its document, or to the end of the one it is in.
fn piece_way(cut: &Cut<'_>, at: At, before: Option<At>) -> Result<Way, Unplaced> {
    let nth = at.piece.ok_or(Unplaced::Gone)?;
    let headed = |entry: usize| cut.headed(entry);
    let (to, place, line) = match before {
        None => (
            at.entry,
            cut.parts[at.entry].len(),
            cut.next(cut.end_of(at.entry)),
        ),
        Some(At {
            entry,
            piece: Some(piece),
        }) => {
            let line = cut.all[entry].pieces[piece].lines.start;
            (entry, headed(entry) + piece, Some(line))
        }
        Some(At { piece: None, .. }) => return Err(Unplaced::Nowhere),
    };
    let gone = (at.entry, headed(at.entry) + nth);
    let moving = cut.tagged_of(gone.0, From::Here).swap_remove(gone.1);
    let mut then = Tagged::new();
    for entry in 0..cut.all.len() {
        let all = cut.tagged_of(entry, From::Here);
        for nth in 0..=all.len() {
            if (entry, nth) == (to, place) {
                then.push(moving.clone());
            }
            if let Some(one) = all.get(nth).filter(|_| (entry, nth) != gone) {
                then.push(one.clone());
            }
        }
    }
    Ok(Way {
        from: cut.all[at.entry].pieces[nth].lines.clone(),
        before: line,
        then,
    })
}

/// The words of an entry to come, as the document writes one of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct New<'a> {
    /// The words over it: the heading of a section, or the title of a note.
    pub heading: Option<&'a str>,
    pub text: &'a str,
    pub hue: Option<&'a str>,
}

/// The document with a new entry before that one, or after them all, and where it is now.
pub fn added(
    body: &str,
    by: By,
    new: &New<'_>,
    before: Option<At>,
) -> Result<(Placed, At), Unplaced> {
    let cut = Cut::of(body, by);
    let to = match before {
        None => cut.all.len(),
        Some(at) => {
            let (there, _) = found(&cut.all, at).map_err(|_| Unplaced::Gone)?;
            if there.heading.is_none() || (at.piece.is_some() && by != By::Notes) {
                return Err(Unplaced::Nowhere);
            }
            at.entry
        }
    };
    let ending = cut.lines.ending(cut.lines.count());
    let said = match by {
        By::Days => return Err(Unplaced::Fixed),
        By::Notes => noted(new),
        By::Headings => {
            let near = cut.all.get(to).or_else(|| {
                let mut headed = cut.all.iter().filter(|one| one.level.is_some());
                headed.by_ref().min_by_key(|one| one.level)
            });
            let level = near.and_then(|one| one.level).unwrap_or(2);
            sectioned(new, level)
        }
    };
    let said = said.lines().collect::<Vec<_>>().join(ending);
    let line = cut.all.get(to).map(|one| one.lines.start);
    let whole = put(&cut.lines, line, &said);
    let at = At {
        entry: to,
        piece: None,
    };
    let now = Cut::of(&whole, by);
    // The sections in its own words are entries too, all of them under it.
    let came = now.all.len().saturating_sub(cut.all.len());
    if came == 0 || now.under(to).len() < came || (by == By::Notes && came != 1) {
        return Err(Unplaced::Breaks);
    }
    let here = |all: Range<usize>| all.flat_map(|one| cut.tagged_of(one, From::Here));
    let its = (to..to + came).flat_map(|one| now.tagged_of(one, |_| From::New));
    let then = here(0..to).chain(its).chain(here(to..cut.all.len()));
    let then: Tagged = then.collect();
    let words = lines_in(&now, to..to + came);
    let named = by == By::Notes || now.all[to].heading.as_deref() == new.heading.map(str::trim);
    let placed = (named && words == worded(&said))
        .then(|| cut.reads(whole.clone(), then))
        .flatten();
    placed.map(|placed| (placed, at)).ok_or(Unplaced::Breaks)
}

fn lines_in(cut: &Cut<'_>, all: Range<usize>) -> Vec<String> {
    let lines = cut.all[all.start].lines.start..cut.end_of(all.end - 1);
    worded(cut.lines.said(&lines))
}

fn unlined(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.trim_end().trim_start_matches('\n').to_owned()
}

fn noted(new: &New<'_>) -> String {
    // Its first line says a colour or a title, never both, and words that read as one of the others are no title.
    let named = |title: &&str| !tisty_markdown::idea_parts(title).says_any();
    let title = new.heading.filter(|_| new.hue.is_none()).filter(named);
    let head = match new.hue.or(title) {
        Some(said) => format!("> [!IDEA] {said}"),
        None => "> [!IDEA]".to_owned(),
    };
    let title = new.heading.filter(|_| title.is_none());
    let text = unlined(new.text);
    let under = title.into_iter().flat_map(str::lines).chain(text.lines());
    let quoted = under.map(|line| format!("> {line}").trim_end().to_owned());
    std::iter::once(head)
        .chain(quoted)
        .collect::<Vec<_>>()
        .join("\n")
}

fn sectioned(new: &New<'_>, level: u8) -> String {
    let marks = "#".repeat(usize::from(level));
    let head = format!("{marks} {}", new.heading.unwrap_or_default());
    let text = unlined(new.text);
    match text.is_empty() {
        true => head,
        false => format!("{head}\n\n{text}"),
    }
}

/// The document without those entries, and with no word that none of them named gone.
pub fn taken(body: &str, by: By, all: &[At]) -> Result<Placed, Unplaced> {
    let cut = Cut::of(body, by);
    let each = apart(&cut, all)?;
    let mut whole = body.to_owned();
    // The last first, and each by where it was at the start: what is before it is still there.
    for at in each.iter().rev() {
        let (entry, piece) = found(&cut.all, *at).map_err(|_| Unplaced::Gone)?;
        let lines = piece.map_or(&entry.lines, |one| &one.lines);
        // Without the blanks under it, which may have gone with the one that came next.
        let words = unblank(&cut.lines, lines.clone());
        let without = Lines::of(&whole).without(&words);
        whole = without;
    }
    let then = cut.tagged(From::Here).into_iter();
    let then = then.filter(|(_, from)| !goes(&each, *from)).collect();
    cut.reads(whole, then).ok_or(Unplaced::Breaks)
}

fn goes(each: &[At], from: From) -> bool {
    let From::Here(at) = from else {
        return false;
    };
    each.iter()
        .any(|one| one.entry == at.entry && (one.piece.is_none() || one.piece == at.piece))
}

// In their order, and a day whose pieces all go as the day itself, which goes with the last of them.
fn apart(cut: &Cut<'_>, all: &[At]) -> Result<Vec<At>, Unplaced> {
    let mut each = Vec::with_capacity(all.len());
    for at in all {
        let (entry, piece) = found(&cut.all, *at).map_err(|_| Unplaced::Gone)?;
        let whole = piece.is_none() || cut.by == By::Notes && entry.heading.is_some();
        each.push(At {
            entry: at.entry,
            piece: at.piece.filter(|_| !whole),
        });
    }
    each.sort_by_key(|one| (one.entry, one.piece));
    let twice = each
        .windows(2)
        .any(|two| two[0].entry == two[1].entry && (two[0].piece.is_none() || two[0] == two[1]));
    if twice {
        return Err(Unplaced::Nowhere);
    }
    if cut.by == By::Headings {
        return Ok(each);
    }
    let many = |entry: usize| each.iter().filter(|one| one.entry == entry).count();
    let mut out: Vec<At> = Vec::with_capacity(each.len());
    for one in &each {
        let all_of_it = many(one.entry) == cut.all[one.entry].pieces.len();
        let one = At {
            piece: one.piece.filter(|_| !all_of_it),
            ..*one
        };
        if out.last() != Some(&one) {
            out.push(one);
        }
    }
    Ok(out)
}

/// The document with each of those taken out of what it was put back in its place, and those that no longer have one.
/// One that is there already is not put back twice.
pub fn back(was: &str, by: By, all: &[At], now: &str) -> Result<(Placed, Vec<At>), Unplaced> {
    let cut = Cut::of(was, by);
    let each = apart(&cut, all)?;
    if let Some(left) = taken(was, by, all).ok().filter(|left| left.whole == now) {
        let now_at = |at: At| {
            let mut from = left.from.iter();
            from.find(|(from, _)| *from == From::Here(at))
                .map(|(_, at)| *at)
        };
        let from = Placed::same(&cut).from.into_iter();
        let from = from.filter_map(|(from, at)| match goes(&each, from) {
            true => Some((From::Back(at), at)),
            false => now_at(at).map(|left| (From::Here(left), at)),
        });
        let placed = Placed {
            whole: was.to_owned(),
            from: from.collect(),
        };
        return Ok((placed, Vec::new()));
    }
    let mut placed = Placed::same(&Cut::of(now, by));
    let mut left = Vec::new();
    for at in each {
        if there(&cut, at, &Cut::of(&placed.whole, by)) {
            continue;
        }
        match returned(&cut, at, &placed.whole) {
            Some(next) => placed = after(&placed, next),
            None => left.push(at),
        }
    }
    Ok((placed, left))
}

fn after(before: &Placed, next: Placed) -> Placed {
    let was = |at: At| {
        let mut from = before.from.iter();
        from.find(|(_, now)| *now == at).map(|(from, _)| *from)
    };
    let from = next.from.into_iter().filter_map(|(from, at)| match from {
        From::Here(at_then) => was(at_then).map(|from| (from, at)),
        from => Some((from, at)),
    });
    Placed {
        from: from.collect(),
        whole: next.whole,
    }
}

// As many as there were when it was, so none of them is missing.
fn there(was: &Cut<'_>, at: At, is: &Cut<'_>) -> bool {
    let Some(piece) = at.piece else {
        let its = &was.parts[at.entry];
        let many = |cut: &Cut<'_>| cut.parts.iter().filter(|one| *one == its).count();
        return many(is) >= many(was);
    };
    let its = &was.parts[at.entry][was.headed(at.entry) + piece];
    let many = |parts: &[Part]| -> usize {
        let within = |one: &Part| match (one, its) {
            (Part::Words(has), Part::Words(its)) if !its.is_empty() => {
                has.windows(its.len()).filter(|some| some == its).count()
            }
            _ => usize::from(one == its),
        };
        parts.iter().map(within).sum()
    };
    let there = same(was, at.entry, is);
    there.is_some_and(|there| many(&is.parts[there]) >= many(&was.parts[at.entry]))
}

// Where the one that goes by the same name is, the first of several alike being the first.
fn same(of: &Cut<'_>, nth: usize, on: &Cut<'_>) -> Option<usize> {
    // What is above the first of them is always that.
    if of.all[nth].heading.is_none() {
        return on.opening();
    }
    let name = of.parts[nth].first()?;
    let alike = |cut: &Cut<'_>| -> Vec<usize> {
        let all = cut.parts.iter().enumerate();
        all.filter(|(nth, parts)| cut.all[*nth].heading.is_some() && parts.first() == Some(name))
            .map(|(at, _)| at)
            .collect()
    };
    let (here, there) = (alike(of), alike(on));
    let at = here.iter().position(|one| *one == nth)?;
    match here.len() == there.len() {
        true => there.get(at).copied(),
        false if there.len() == 1 && here.len() == 1 => there.first().copied(),
        false => None,
    }
}

/// Words that come back, and the ways they could: before which of the parts of an entry, and before which line.
struct Return {
    lines: Range<usize>,
    its: Tagged,
    ways: Vec<(usize, usize, Option<usize>)>,
}

fn returned(was: &Cut<'_>, at: At, now: &str) -> Option<Placed> {
    let is = Cut::of(now, was.by);
    let Return { lines, its, ways } = returning(was, at, &is)?;
    let said = was.lines.said(&unblank(&was.lines, lines));
    ways.into_iter().find_map(|(entry, nth, line)| {
        let whole = put(&is.lines, line, said);
        let mut then: Tagged = Tagged::new();
        for one in 0..is.all.len().max(entry + 1) {
            let there = match one < is.all.len() {
                true => is.tagged_of(one, From::Here),
                false => Tagged::new(),
            };
            let at = if one == entry { nth } else { there.len() };
            then.extend(there[..at].iter().cloned());
            if one == entry {
                then.extend(its.iter().cloned());
            }
            then.extend(there[at..].iter().cloned());
        }
        is.reads(whole, then)
    })
}

fn returning(was: &Cut<'_>, at: At, is: &Cut<'_>) -> Option<Return> {
    let entry = &was.all[at.entry];
    let its = was.tagged_of(at.entry, From::Back);
    let headed = was.headed(at.entry);
    let (lines, its) = match at.piece {
        None => (entry.lines.clone(), its),
        Some(piece) => (
            entry.pieces[piece].lines.clone(),
            vec![its[headed + piece].clone()],
        ),
    };
    let first = is.all.first().map(|one| one.lines.start);
    // With no words left over the first of them, all of it goes there again.
    if entry.heading.is_none() && (at.piece.is_none() || is.opening().is_none()) {
        let ways = vec![(0, 0, first)];
        return Some(Return { lines, its, ways });
    }
    let Some(piece) = at.piece else {
        // A day begun again is one day, so what it said goes in it.
        let begun = (was.by == By::Days)
            .then(|| begun(was, at.entry, is))
            .flatten();
        if let Some(there) = begun {
            let its = its[headed..].to_vec();
            let end = is.next(is.end_of(there));
            let start = is.all[there].pieces.first().map(|one| one.lines.start);
            let ways = vec![
                (there, is.parts[there].len(), end),
                (there, is.headed(there), start),
            ];
            let lines = entry.words..entry.lines.end;
            return Some(Return { lines, its, ways });
        }
        let next = (at.entry + 1..was.all.len()).find_map(|nth| same(was, nth, is));
        let back = || (0..at.entry).rev().find_map(|nth| same(was, nth, is));
        let place = next.or_else(|| back().map(|nth| nth + 1));
        let place = place.or_else(|| is.all.is_empty().then_some(0))?;
        let line = is.all.get(place).map(|one| one.lines.start);
        let ways = vec![(place, 0, line)];
        return Some(Return { lines, its, ways });
    };
    let there = same(was, at.entry, is)?;
    let had = &was.parts[at.entry];
    let here = &is.parts[there];
    let only = |one: &Part| {
        let mut alike = here.iter().enumerate().filter(|(_, there)| *there == one);
        alike
            .next()
            .filter(|_| alike.next().is_none())
            .map(|(at, _)| at)
    };
    let next = had[headed + piece + 1..].iter().find_map(only);
    let back = || had[headed..headed + piece].iter().rev().find_map(only);
    let place = next
        .or_else(|| back().map(|nth| nth + 1))
        .unwrap_or(here.len());
    let line = place
        .checked_sub(is.headed(there))
        .and_then(|nth| is.all[there].pieces.get(nth))
        .map(|one| one.lines.start)
        .or_else(|| is.next(is.end_of(there)));
    let ways = vec![(there, place, line)];
    Some(Return { lines, its, ways })
}

fn begun(was: &Cut<'_>, entry: usize, is: &Cut<'_>) -> Option<usize> {
    let day = Some(was.all[entry].day?);
    let many = |cut: &Cut<'_>| cut.all.iter().filter(|one| one.day == day).count();
    // With fewer than there were, it is only another of the same day.
    let again = many(is) >= many(was);
    again.then(|| is.all.iter().position(|one| one.day == day))?
}

#[cfg(test)]
#[path = "entries_placed_test.rs"]
mod tests;
