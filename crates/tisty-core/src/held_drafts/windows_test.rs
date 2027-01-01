use std::collections::BTreeSet;
use std::path::Path;

use super::*;

const PLUGIN: &str = "app.example.notes";
const START: &str = "p0\n\np1\n\np2\n\np3";
/// Nobody types in it, and its blank lines are seen.
const STAYS: &str = "\n\n\n<pre>\nq\n\n\n\nq\n</pre>\n";

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }
}

struct Window {
    name: String,
    text: String,
    /// Of the last text it took.
    print: String,
    /// The last of the place it read.
    base: Base,
    draft: Option<String>,
    taken_out: Vec<String>,
}

/// A save, from its deciding to its landing.
struct Out {
    id: String,
    text: String,
    over: Option<Base>,
    whole: String,
    sent: bool,
}

struct Room<'a> {
    at: &'a Path,
    drafts: HeldDrafts,
    to: To,
    dice: Dice,
    place: String,
    /// The place ends its lines in two bytes, and a window in one.
    crlf: bool,
    windows: Vec<Window>,
    out: Option<Out>,
    count: usize,
    /// Every word somebody was told is safe, and nobody took out.
    owed: BTreeSet<String>,
    gone: BTreeSet<String>,
    story: Vec<String>,
}

fn words(text: &str) -> BTreeSet<String> {
    let all = text.split_whitespace().filter(|one| one.starts_with('w'));
    all.map(str::to_owned).collect()
}

fn flat(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn stays(text: &str) -> bool {
    flat(text).ends_with(STAYS)
}

fn typed(dice: &mut Dice, text: &str, word: &str) -> String {
    let head = text.strip_suffix(STAYS).unwrap();
    let mut parts: Vec<String> = head.split("\n\n").map(str::to_owned).collect();
    let at = dice.roll(parts.len());
    match dice.roll(6) {
        0 => parts.insert(at, word.to_owned()),
        1 => parts[at] = format!("{word} {}", parts[at]),
        _ => parts[at] = format!("{} {word}", parts[at]),
    }
    parts.join("\n\n") + STAYS
}

fn without(text: &str, word: &str) -> String {
    let head = text.strip_suffix(STAYS).unwrap();
    let parts = head.split("\n\n").map(|part| {
        let kept: Vec<&str> = part.split(' ').filter(|one| *one != word).collect();
        kept.join(" ")
    });
    let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
    parts.join("\n\n") + STAYS
}

impl Room<'_> {
    fn new_word(&mut self) -> String {
        self.count += 1;
        format!("w{}", self.count)
    }

    fn ended(&self, text: &str) -> String {
        match self.crlf {
            true => flat(text).replace('\n', "\r\n"),
            false => text.to_owned(),
        }
    }

    fn opens(&mut self) {
        self.count += 1;
        let mut window = Window {
            name: format!("window{}", self.count),
            text: flat(&self.place),
            print: crate::docs::print_of_text(&self.place),
            base: Base::of(&self.place),
            draft: None,
            taken_out: Vec::new(),
        };
        let kept = self.drafts.all(PLUGIN).unwrap();
        for one in &kept {
            self.drafts.given(PLUGIN, &window.name, &one.id).unwrap();
        }
        if !kept.is_empty() && self.dice.roll(2) == 0 {
            let one = &kept[self.dice.roll(kept.len())];
            window.text = flat(&one.text);
            window.print = one.print();
            window.draft = Some(one.id.clone());
        }
        let (name, draft, text) = (&window.name, &window.draft, &window.text);
        self.story.push(format!("{name} opens {draft:?} {text:?}"));
        self.windows.push(window);
    }

    fn types(&mut self, at: usize) {
        for _ in 0..=self.dice.roll(2) {
            let word = self.new_word();
            let window = &mut self.windows[at];
            window.text = typed(&mut self.dice, &window.text, &word);
        }
        let window = &mut self.windows[at];
        let there: Vec<String> = words(&window.text).into_iter().collect();
        if self.dice.roll(5) == 0 {
            let out = &there[self.dice.roll(there.len())];
            window.text = without(&window.text, out);
            window.taken_out.push(out.clone());
        }
        let (name, text) = (&window.name, &window.text);
        self.story.push(format!("{name} types {text:?}"));
    }

    fn holds(&mut self, at: usize) {
        let window = &mut self.windows[at];
        let said = Holding {
            draft: window.draft.as_deref(),
            to: &self.to,
            text: &window.text,
            print: Some(&window.print),
            base: Some(&window.base).filter(|base| base.print == window.print),
            closed: WhenClosed::Save,
            whole: false,
            by: By::default(),
        };
        let held = self
            .drafts
            .hold(PLUGIN, &window.name, said, Timestamp::UNIX_EPOCH);
        let held = held.unwrap();
        self.gone.extend(window.taken_out.drain(..));
        self.owed.extend(words(&window.text));
        let (name, text, id) = (&window.name, &held.draft.text, &held.draft.id);
        let base = held.draft.base.as_ref().map(|base| &base.text);
        let story = format!("{name} holds, {id} over {base:?} says {text:?}");
        self.story.push(story);
        window.draft = Some(held.draft.id.clone());
        if self.dice.roll(3) > 0 {
            window.print = held.draft.print();
            window.text = flat(&held.draft.text);
            self.story.push("and takes it".into());
        }
    }

    fn sends(&mut self, at: usize) {
        let Some(id) = self.windows[at].draft.clone() else {
            return;
        };
        let Ok(draft) = self.drafts.one(PLUGIN, &id) else {
            return;
        };
        let landing = landing(&draft, Some(&self.place));
        self.story.push(format!("{id} goes out: {landing:?}"));
        let whole = match landing {
            Landing::There => self.place.clone(),
            Landing::Takes(whole) => whole,
            Landing::Waits | Landing::Lost => return,
        };
        self.out = Some(Out {
            id,
            text: draft.text,
            over: draft.base,
            whole,
            sent: false,
        });
    }

    fn lands(&mut self) {
        let Some(mut out) = self.out.take() else {
            return;
        };
        if !out.sent {
            let sent = Sent {
                text: out.text.clone(),
                doc: "d1".into(),
                print: crate::docs::print_of_text(&out.whole),
                to: self.to.clone(),
                had: 0,
                at: None,
                over: out.over.clone(),
            };
            out.sent = self.drafts.sending(PLUGIN, &out.id, sent).is_ok();
            self.story.push(format!("{} sent {}", out.id, out.sent));
            self.out = Some(out).filter(|out| out.sent);
            return;
        }
        let id = out.id;
        self.place = out.whole;
        let left = self.drafts.landed(PLUGIN, &id, None).unwrap();
        let left = left.map(|left| left.text);
        self.story
            .push(format!("{id} landed, {:?}, left {left:?}", self.place));
        for window in &mut self.windows {
            // Only one with nothing of its own left out of it: the rest would be words it took out.
            let whole = words(&window.text).is_subset(&words(&self.place));
            if whole && window.draft.as_deref() == Some(&id) && self.dice.roll(2) == 0 {
                window.text = flat(&self.place);
                window.taken_out.clear();
                window.base = Base::of(&self.place);
                window.print.clone_from(&window.base.print);
                let story = format!("{} starts from it again", window.name);
                self.story.push(story);
            }
        }
    }

    fn cut(&mut self) {
        if let Some(out) = self.out.take()
            && out.sent
            && self.dice.roll(2) == 0
        {
            self.place = out.whole;
        }
        self.story.push(format!("cut, with {:?}", self.place));
        self.windows.clear();
        self.drafts = HeldDrafts::of(self.at.to_owned());
        let print = crate::docs::print_of_text(&self.place);
        let settled = self.drafts.settled(PLUGIN, |sent| sent.print == print);
        settled.unwrap();
    }

    fn step(&mut self) {
        let many = self.windows.len();
        let at = self.dice.roll(many.max(1));
        match self.dice.roll(40) {
            0..3 if many < 3 => self.opens(),
            _ if many == 0 => self.opens(),
            0..16 => self.types(at),
            16..29 => self.holds(at),
            29..32 if self.out.is_none() => self.sends(at),
            29..36 => self.lands(),
            36 if self.out.is_none() => {
                let word = self.new_word();
                let whole = typed(&mut self.dice, &flat(&self.place), &word);
                self.place = self.ended(&whole);
                self.owed.insert(word);
                self.story
                    .push(format!("somebody else writes {:?}", self.place));
            }
            37 => {
                let gone = self.windows.remove(at);
                self.drafts.closed(|who| who == gone.name);
                self.story.push(format!("{} closes", gone.name));
            }
            38 => self.cut(),
            _ => {}
        }
    }

    fn all_there(&self) -> bool {
        let mut all = words(&self.place);
        let kept = HeldDrafts::of(self.at.to_owned()).all(PLUGIN);
        let kept = kept.unwrap();
        let whole = kept.iter().all(|one| stays(&one.text));
        if !whole || !stays(&self.place) || self.place != self.ended(&self.place) {
            return false;
        }
        all.extend(kept.iter().flat_map(|one| words(&one.text)));
        self.owed
            .difference(&self.gone)
            .all(|word| all.contains(word))
    }
}

fn played(seed: u64, to: To, steps: usize) -> Result<(), String> {
    let room = tempfile::tempdir().unwrap();
    let mut room = Room {
        at: room.path(),
        drafts: HeldDrafts::of(room.path().to_owned()),
        to,
        dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        place: String::new(),
        crlf: seed.is_multiple_of(3),
        windows: Vec::new(),
        out: None,
        count: 0,
        owed: BTreeSet::new(),
        gone: BTreeSet::new(),
        story: Vec::new(),
    };
    room.place = room.ended(&format!("{START}{STAYS}"));
    for _ in 0..steps {
        room.step();
        if !room.all_there() {
            return Err(format!(
                "{seed}\n{}\nowed {:?}",
                room.story.join("\n"),
                room.owed
            ));
        }
    }
    Ok(())
}

fn no_word_is_lost(to: &To) {
    let asked = |name: &str, or: u64| std::env::var(name).map_or(or, |said| said.parse().unwrap());
    let from = asked("TISTY_TEST_WINDOWS_FROM", 1);
    let many = asked("TISTY_TEST_WINDOWS", 300);
    let mut lost: Vec<(u64, String)> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..8)
            .map(|hand| {
                let to = to.clone();
                let mine = (from..from + many).filter(move |seed| seed % 8 == hand);
                scope.spawn(move || {
                    mine.filter_map(|seed| Some((seed, played(seed, to.clone(), 60).err()?)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hands
            .into_iter()
            .flat_map(|hand| hand.join().unwrap())
            .collect()
    });
    lost.sort_by_key(|(_, story)| story.len());
    assert!(
        lost.is_empty(),
        "{:?} of {many} lost words; the shortest: {}",
        lost.iter().map(|(seed, _)| seed).collect::<Vec<_>>(),
        lost[0].1
    );
}

#[test]
fn windows_crossing_over_a_document_lose_no_word() {
    no_word_is_lost(&To::Doc { doc: "d1".into() });
}

#[test]
fn windows_crossing_over_a_block_lose_no_word() {
    no_word_is_lost(&To::Block {
        doc: "d1".into(),
        language: "board".into(),
        nth: 0,
    });
}

#[test]
fn a_window_given_a_draft_and_then_its_document_loses_no_word() {
    played(1602, To::Doc { doc: "d1".into() }, 60).unwrap();
}
