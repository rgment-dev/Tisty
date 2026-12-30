use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;

const SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const FILES_PER_FORMAT: usize = 260;
const PIECES_PER_FILE: usize = 8;

const NAMES: &[&str] = &["a", "b", "theme", "list", "tool", "é", "with.dot", "mine"];
const NEW_NAMES: &[&str] = &["fresh", "other", "né.w"];
const TEXTS: &[&str] = &[
    "x",
    "é 漢 🎉",
    "say \"hi\"",
    "it's // not /* a */ comment",
    "# not one, [nor] {this},",
    "back\\slash",
    "a long text that goes on and on, with 'quotes', \"more quotes\" and 🧵🧵🧵 to the end",
];

struct Dice(u64);

impl Dice {
    fn below(&mut self, many: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % many as u64) as usize
    }

    fn one_in(&mut self, many: usize) -> bool {
        self.below(many) == 0
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

struct Sample {
    text: String,
    keys: Vec<(Vec<String>, String)>,
    lists: Vec<(Vec<String>, Vec<String>)>,
}

fn way(steps: &[String]) -> String {
    let said: Vec<String> = steps
        .iter()
        .map(|one| match one.contains('.') {
            true => serde_json::Value::from(one.as_str()).to_string(),
            false => one.clone(),
        })
        .collect();
    said.join(".")
}

fn ended(dice: &mut Dice, text: String) -> String {
    let text = match dice.below(4) {
        0 => text.trim_end_matches('\n').to_owned(),
        _ => text,
    };
    let text = match dice.below(3) {
        0 => text.replace('\n', "\r\n"),
        1 => text
            .split_inclusive('\n')
            .map(|line| match line.strip_suffix('\n') {
                Some(line) if dice.one_in(2) => format!("{line}\r\n"),
                _ => line.to_owned(),
            })
            .collect(),
        _ => text,
    };
    match dice.one_in(5) {
        true => format!("\u{feff}{text}"),
        false => text,
    }
}

fn quoted(dice: &mut Dice, said: &str) -> String {
    match dice.one_in(6) {
        true => {
            let mut all = said.chars();
            let first = all.next().map_or(0, u32::from);
            let rest = serde_json::Value::from(all.as_str()).to_string();
            format!("\"\\u{first:04x}{}", &rest[1..])
        }
        false => serde_json::Value::from(said).to_string(),
    }
}

fn json_scalar(dice: &mut Dice) -> String {
    match dice.below(4) {
        0 => dice.below(100).to_string(),
        1 => "true".to_owned(),
        2 => "null".to_owned(),
        _ => serde_json::Value::from(*dice.of(TEXTS)).to_string(),
    }
}

struct Json<'a> {
    dice: &'a mut Dice,
    loose: bool,
    flat: bool,
    step: &'static str,
    keys: Vec<(Vec<String>, String)>,
    lists: Vec<(Vec<String>, Vec<String>)>,
}

impl Json<'_> {
    fn gap(&mut self, pad: &str) -> String {
        match self.flat {
            true => self.dice.of(&["", " "]).to_string(),
            false => format!("\n{pad}"),
        }
    }

    fn comment(&mut self, pad: &str) -> String {
        if !self.loose || !self.dice.one_in(5) {
            return String::new();
        }
        match self.flat || self.dice.one_in(2) {
            true => " /* note é */".to_owned(),
            false => format!("\n{pad}// note, \"with\" {{marks}}"),
        }
    }

    fn value(&mut self, deep: usize, steps: &mut Vec<String>, listed: bool) -> (String, String) {
        let kind = match deep {
            0 => 0,
            1 | 2 => self.dice.below(4),
            _ => 3,
        };
        match kind {
            0 => self.object(deep, steps, listed),
            1 => self.list(deep, steps, listed),
            _ => {
                let one = json_scalar(self.dice);
                (one.clone(), one)
            }
        }
    }

    fn object(&mut self, deep: usize, steps: &mut Vec<String>, listed: bool) -> (String, String) {
        let pad = self.step.repeat(deep + 1);
        let many = self.dice.below(4);
        let (mut text, mut bare) = ("{".to_owned(), Vec::new());
        let mut used: Vec<String> = Vec::new();
        for nth in 0..many {
            let name = match !used.is_empty() && self.dice.one_in(9) {
                true => self.dice.of(&used).to_string(),
                false => self.dice.of(NAMES).to_string(),
            };
            used.push(name.clone());
            steps.push(name.clone());
            let (said, short) = self.value(deep + 1, steps, listed);
            if !listed {
                self.keys.push((steps.clone(), short.clone()));
            }
            steps.pop();
            text.push_str(&self.comment(&pad));
            text.push_str(&self.gap(&pad));
            text.push_str(&quoted(self.dice, &name));
            text.push_str(if self.flat { ":" } else { ": " });
            text.push_str(&said);
            if nth + 1 < many || (self.loose && self.dice.one_in(3)) {
                text.push(',');
            }
            text.push_str(&self.comment(&pad));
            bare.push(format!("{}:{short}", serde_json::Value::from(name)));
        }
        self.shut(text, deep, many, '}', (bare, '{'))
    }

    fn list(&mut self, deep: usize, steps: &mut Vec<String>, listed: bool) -> (String, String) {
        let pad = self.step.repeat(deep + 1);
        let many = self.dice.below(4);
        let (mut text, mut bare) = ("[".to_owned(), Vec::new());
        for nth in 0..many {
            let (said, short) = self.value(deep + 1, steps, true);
            text.push_str(&self.comment(&pad));
            text.push_str(&self.gap(&pad));
            text.push_str(&said);
            if nth + 1 < many || (self.loose && self.dice.one_in(3)) {
                text.push(',');
            }
            text.push_str(&self.comment(&pad));
            bare.push(short);
        }
        if !listed {
            self.lists.push((steps.clone(), bare.clone()));
        }
        self.shut(text, deep, many, ']', (bare, '['))
    }

    fn shut(
        &mut self,
        mut text: String,
        deep: usize,
        many: usize,
        mark: char,
        short: (Vec<String>, char),
    ) -> (String, String) {
        if many > 0 {
            let pad = self.step.repeat(deep);
            text.push_str(&self.gap(&pad));
        } else if self.dice.one_in(3) {
            let blank = self.dice.of(&[" ", "\n", "  \n\n"]);
            text.push_str(blank);
        }
        text.push(mark);
        let bare = format!("{}{}{mark}", short.1, short.0.join(","));
        (text, bare)
    }
}

fn json(dice: &mut Dice, loose: bool) -> Sample {
    if dice.one_in(12) {
        let text = (*dice.of(&["", " ", "\n", "\u{feff}", "\r\n\r\n", "{}", "{ }\n"])).to_owned();
        return Sample {
            text,
            keys: Vec::new(),
            lists: Vec::new(),
        };
    }
    let (flat, step) = (dice.one_in(5), *dice.of(&["  ", "    ", "\t"]));
    let mut one = Json {
        dice,
        loose,
        flat,
        step,
        keys: Vec::new(),
        lists: Vec::new(),
    };
    let (mut text, _) = one.object(0, &mut Vec::new(), false);
    if loose && one.dice.one_in(4) {
        text = format!("// head\n{text}\n/* tail */");
    }
    text.push('\n');
    let (keys, lists) = (one.keys, one.lists);
    Sample {
        text: ended(dice, text),
        keys,
        lists,
    }
}

fn prose(dice: &mut Dice) -> Sample {
    const LINES: &[&str] = &[
        "",
        "",
        "words of mine é 🎉 \"q\"",
        "# Title",
        "## Rules",
        "### Sub",
        "## Other",
        "export A=1",
        "plugins=(git)",
        "  export B=2  ",
        "@notes.md",
        "```",
        "~~~",
        "````",
        "<!-- a block",
        "-->",
        "- item",
        "be kind",
        "trailing   ",
        "## Rules\n\nbe kind\n## Other",
    ];
    let mut text = String::new();
    if dice.one_in(8) {
        text.push_str("---\ntitle: x\n---\n");
    }
    if !dice.one_in(10) {
        for _ in 0..dice.below(10) {
            text.push_str(dice.of(LINES));
            text.push('\n');
        }
    }
    Sample {
        text: ended(dice, text),
        keys: Vec::new(),
        lists: Vec::new(),
    }
}

#[derive(Clone)]
struct Asked {
    one: Piece,
    words: String,
    other: String,
}

fn list_value(dice: &mut Dice) -> String {
    match dice.below(5) {
        0 => json_scalar(dice),
        1 => format!("{}", 100 + dice.below(100)),
        2 => "{\n  \"z\": [1, \"é\"],\n  \"w\": {}\n}".to_owned(),
        3 => "[]".to_owned(),
        _ => format!("{{\"z\": {}}}", dice.below(9)),
    }
}

fn some_way(dice: &mut Dice, known: &[Vec<String>]) -> Vec<String> {
    let mut steps = match known.is_empty() || dice.one_in(4) {
        true => vec![dice.of(NEW_NAMES).to_string()],
        false => dice.of(known).clone(),
    };
    match dice.below(5) {
        0 => steps.push(dice.of(NEW_NAMES).to_string()),
        1 => {
            steps.pop();
            steps.push(dice.of(NEW_NAMES).to_string());
        }
        2 if steps.len() > 1 => drop(steps.pop()),
        _ => {}
    }
    steps
}

fn asked_item(dice: &mut Dice, made: &Sample) -> Asked {
    let known: Vec<Vec<String>> = made.lists.iter().map(|one| one.0.clone()).collect();
    let steps = some_way(dice, &known);
    let there = made.lists.iter().find(|one| one.0 == steps);
    let words = match there {
        Some((_, all)) if !all.is_empty() && dice.one_in(3) => dice.of(all).clone(),
        _ => list_value(dice),
    };
    Asked {
        one: piece(Kind::Item, &way(&steps)),
        words,
        other: format!("{}", 300 + dice.below(100)),
    }
}

fn asked_key(dice: &mut Dice, made: &Sample) -> Asked {
    let known: Vec<Vec<String>> = made.keys.iter().map(|one| one.0.clone()).collect();
    let steps = some_way(dice, &known);
    let there = made.keys.iter().find(|one| one.0 == steps);
    let words = match there {
        Some(one) if !dice.one_in(3) => one.1.clone(),
        _ => list_value(dice),
    };
    Asked {
        one: piece(Kind::Key, &way(&steps)),
        words,
        other: format!("{}", 200 + dice.below(100)),
    }
}

fn asked_line(dice: &mut Dice) -> Asked {
    let at = *dice.of(&["export A=", "export B=", "@notes.md", "@new.md", "be"]);
    let words = match at {
        "export A=" if dice.one_in(2) => "export A=1".to_owned(),
        "export B=" if dice.one_in(2) => "export B=2".to_owned(),
        "@notes.md" | "@new.md" => at.to_owned(),
        "be" => "be kind".to_owned(),
        _ => format!("{at}{}", dice.below(100)),
    };
    let other = match at.ends_with('=') {
        true => format!("{at}é"),
        false => format!("{at} more é"),
    };
    Asked {
        one: piece(Kind::Line, at),
        words,
        other,
    }
}

// Every byte that was there stays, around one block and, where the one before needs it, one comma.
fn inserted_only(was: &str, now: &str) -> bool {
    let around = |was: &str, now: &str| {
        let head = was
            .bytes()
            .zip(now.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let tail = was
            .bytes()
            .rev()
            .zip(now.bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        now.len() >= was.len() && head + tail >= was.len()
    };
    around(was, now)
        || (0..=was.len())
            .filter(|at| was.is_char_boundary(*at))
            .any(|at| around(&format!("{},{}", &was[..at], &was[at..]), now))
}

enum Went {
    Refused,
    Adopted,
    Written {
        changed: bool,
        moved: Option<String>,
    },
}

fn tried(asked: &Asked, file: &str, text: &str) -> Result<Went, (&'static str, String)> {
    let Asked { one, words, other } = asked;
    let path = Path::new(file);
    let Ok((now, left)) = one.put(path, text, None, words) else {
        return Ok(Went::Refused);
    };
    if left.made.is_none() {
        if now != text {
            return Err(("adopted but the text changed", now));
        }
        let took = one.take(path, &now, &left);
        if took != Err(Refused::NotOurs) {
            return Err(("take of what was there", format!("{took:?}")));
        }
        return match one.put(path, &now, Some(&left), other) {
            Ok((then, kept)) if then != text || kept.made.is_some() => {
                Err(("put changed what was there", then))
            }
            _ => Ok(Went::Adopted),
        };
    }
    let moved = (!inserted_only(text, &now)).then(|| format!("{now:?}"));
    let back = one.take(path, &now, &left);
    if back.as_deref() != Ok(text) {
        return Err(("take after put", format!("{now:?} then {back:?}")));
    }
    let second = one.put(path, &now, Some(&left), words);
    if second.as_ref() != Ok(&(now.clone(), left.clone())) {
        return Err(("second put", format!("{now:?} then {second:?}")));
    }
    let Ok((then, kept)) = one.put(path, &now, Some(&left), other) else {
        return Ok(Went::Written {
            changed: false,
            moved,
        });
    };
    let back = one.take(path, &then, &kept);
    if back.as_deref() != Ok(text) {
        return Err((
            "take after change",
            format!("{now:?} then {then:?} then {back:?}"),
        ));
    }
    Ok(Went::Written {
        changed: true,
        moved,
    })
}

#[derive(Default, Debug)]
struct Count {
    written: usize,
    changed: usize,
    adopted: usize,
    refused: usize,
}

// format, fewest written, changed, adopted, taken after an edit, taken among others
const FLOORS: &[(&str, [usize; 5])] = &[
    ("strict.json", [1350, 1350, 150, 1250, 200]),
    ("loose.jsonc", [1350, 1350, 100, 1250, 200]),
    ("notes.md", [1500, 1500, 180, 0, 0]),
    ("notes.txt", [1500, 1500, 200, 0, 0]),
];

// Only the person writes between putting and taking: the piece goes and nothing of theirs, or nothing does.
fn meddled(dice: &mut Dice, asked: &Asked, file: &str, text: &str) -> Result<bool, String> {
    let path = Path::new(file);
    let Ok((now, left)) = asked.one.put(path, text, None, &asked.words) else {
        return Ok(false);
    };
    let all = edits(&now);
    if left.made.is_none() || all.is_empty() {
        return Ok(false);
    }
    let edited = dice.of(&all);
    let Ok(back) = asked.one.take(path, edited, &left) else {
        return Ok(false);
    };
    match lost(&asked.one, &asked.words, text, edited, &back) {
        Some(why) => Err(format!("{why}\n    edited {edited:?}\n    back {back:?}")),
        None => Ok(true),
    }
}

fn together(dice: &mut Dice, made: &Sample) -> Result<bool, String> {
    let mut chosen: Vec<(Asked, Vec<String>)> = Vec::new();
    let mut now = made.text.clone();
    let path = Path::new("a.json");
    for _ in 0..6 {
        let asked = match dice.one_in(2) {
            true => asked_key(dice, made),
            false => asked_item(dice, made),
        };
        let Ok(steps) = asked.one.steps() else {
            continue;
        };
        // One inside what another holds would be an edit of that other.
        let overlaps = chosen.iter().any(|(other, way)| {
            let both = asked.one.kind == Kind::Item && other.one.kind == Kind::Item;
            (way.starts_with(&steps) || steps.starts_with(way)) && !(both && *way == steps)
        });
        if overlaps {
            continue;
        }
        match asked.one.put(path, &now, None, &asked.words) {
            Ok((then, left)) if left.made.is_some() => {
                now = then;
                chosen.push((asked, steps));
            }
            _ => {}
        }
        if chosen.len() == 3 {
            break;
        }
    }
    if chosen.len() < 2 {
        return Ok(false);
    }
    let pieces: Vec<(Kind, &str, &str)> = chosen
        .iter()
        .map(|(one, _)| (one.one.kind, one.one.at.as_str(), one.words.as_str()))
        .collect();
    let all = orders(pieces.len());
    let order = dice.of(&all);
    match gone_in(&made.text, &pieces, order) {
        Some(why) => Err(format!("{pieces:?} taken {order:?}: {why}")),
        None => Ok(true),
    }
}

type Wrong<'a> = BTreeMap<(&'a str, &'a str), (usize, usize, String)>;

fn failed<'a>(wrong: &mut Wrong<'a>, file: &'a str, check: &'a str, made: &Sample, got: String) {
    let size = made.text.len() + got.len();
    let said = format!("text {:?}\n    {got}", made.text);
    let one = wrong
        .entry((file, check))
        .or_insert((0, size, said.clone()));
    one.0 += 1;
    if size < one.1 {
        (one.1, one.2) = (size, said);
    }
}

#[test]
fn random_files_give_back_their_bytes_whatever_is_put_in_them() {
    let mut dice = Dice(SEED);
    let mut among: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    let mut counts: BTreeMap<&str, Count> = BTreeMap::new();
    let mut wrong: Wrong = BTreeMap::new();
    for (file, _) in FLOORS {
        for _ in 0..FILES_PER_FORMAT {
            let sheet = file.ends_with(".json") || file.ends_with(".jsonc");
            let made = match *file {
                "strict.json" => json(&mut dice, false),
                "loose.jsonc" => json(&mut dice, true),
                _ => prose(&mut dice),
            };
            if sheet {
                match catch_unwind(AssertUnwindSafe(|| together(&mut dice, &made))) {
                    Ok(Ok(done)) => among.entry(*file).or_default()[1] += usize::from(done),
                    Ok(Err(got)) => failed(&mut wrong, file, "taken among others", &made, got),
                    Err(_) => failed(&mut wrong, file, "panic among others", &made, String::new()),
                }
            }
            for _ in 0..PIECES_PER_FILE {
                let asked = match sheet {
                    true if dice.one_in(2) => asked_key(&mut dice, &made),
                    true => asked_item(&mut dice, &made),
                    false => asked_line(&mut dice),
                };
                let went = catch_unwind(AssertUnwindSafe(|| tried(&asked, file, &made.text)))
                    .unwrap_or_else(|_| Err(("panic", String::new())));
                let count = counts.entry(*file).or_default();
                if sheet {
                    match catch_unwind(AssertUnwindSafe(|| {
                        meddled(&mut dice, &asked, file, &made.text)
                    })) {
                        Ok(Ok(done)) => among.entry(*file).or_default()[0] += usize::from(done),
                        Ok(Err(got)) => {
                            let got = format!("{:?} {:?} {got}", asked.one.at, asked.words);
                            failed(&mut wrong, file, "lost after an edit", &made, got);
                        }
                        Err(_) => failed(&mut wrong, file, "panic on edit", &made, String::new()),
                    }
                }
                let broke = match went {
                    Ok(Went::Refused) => {
                        count.refused += 1;
                        None
                    }
                    Ok(Went::Adopted) => {
                        count.adopted += 1;
                        None
                    }
                    Ok(Went::Written { changed, moved }) => {
                        count.written += 1;
                        count.changed += usize::from(changed);
                        moved.map(|got| ("bytes outside the piece moved", got))
                    }
                    Err(failed) => Some(failed),
                };
                let Some((check, got)) = broke else {
                    continue;
                };
                let got = format!(
                    "at {:?} words {:?} other {:?}: {got}",
                    asked.one.at, asked.words, asked.other
                );
                failed(&mut wrong, file, check, &made, got);
            }
        }
    }
    let short: Vec<String> = FLOORS
        .iter()
        .filter(|(file, floors)| {
            let count = counts.get(file);
            let others = among.get(file).copied().unwrap_or_default();
            let got = count.map_or([0; 5], |one| {
                [one.written, one.changed, one.adopted, others[0], others[1]]
            });
            got.iter().zip(floors).any(|(got, floor)| got < floor)
        })
        .map(|one| format!("too few accepted: {one:?}"))
        .collect();
    let said: Vec<String> = wrong
        .iter()
        .map(|((file, check), (many, _, said))| format!("{file} {check} x{many}\n    {said}"))
        .collect();
    assert!(
        said.is_empty() && short.is_empty(),
        "{}\n{}\n{counts:?}\n{among:?}",
        said.join("\n"),
        short.join("\n")
    );
}

const WRITTEN: &[&str] = &[
    "",
    "",
    "words of mine é 🎉 \"q\"",
    "# Title",
    "## Rules",
    "### Sub",
    "## Other",
    "Setext\n---",
    "- item",
    "  indented",
    "    code",
    "> quoted",
    "| a |\n|---|\n| 1 |",
    "```\n## Rules\n```",
    "<!--\n## Notes\n-->",
    "see [x]",
    "trailing   ",
];

fn markdown(dice: &mut Dice) -> Sample {
    let mut text = String::new();
    if dice.one_in(8) {
        text.push_str("---\ntitle: x\n---\n");
    }
    for _ in 0..dice.below(10) {
        text.push_str(dice.of(WRITTEN));
        text.push('\n');
    }
    Sample {
        text: ended(dice, text),
        keys: Vec::new(),
        lists: Vec::new(),
    }
}

fn said_by_the_person(text: &str) -> Vec<String> {
    text.trim_start_matches(BOM)
        .lines()
        .map(|one| one.trim_end().to_owned())
        .filter(|one| !one.is_empty())
        .collect()
}

fn edited_elsewhere(dice: &mut Dice, text: &str, now: &str, heading: &str) -> (String, String) {
    let end = newline(now);
    let (mut was, mut is) = (text.to_owned(), now.to_owned());
    match dice.below(3) {
        0 => {
            let more = format!("{end}# Mine{end}{end}mine é");
            was.push_str(&more);
            is.push_str(&more);
        }
        1 => {
            is = match is.contains('\r') {
                true => is.replace("\r\n", "\n"),
                false => is.replace('\n', "\r\n"),
            };
        }
        _ => {
            let at = |one: &str| one.len() - one.trim_start_matches(BOM).len();
            if !header(&was).is_empty() {
                return (was, is);
            }
            let more = format!("mine above{end}{end}");
            if !is.trim_start_matches(BOM).starts_with(heading) {
                was.insert_str(at(&was), &more);
                is.insert_str(at(&is), &more);
            }
        }
    }
    (was, is)
}

fn header(text: &str) -> &str {
    super::prose::header(text)
}

#[test]
fn random_markdown_keeps_every_line_of_the_person_around_a_section() {
    let mut dice = Dice(SEED);
    let path = Path::new("notes.md");
    let (mut written, mut changed, mut edited) = (0, 0, 0);
    let mut wrong = Vec::new();
    for _ in 0..600 {
        let made = markdown(&mut dice);
        let at = *dice.of(&["Rules", "## Notes", "Reglas é"]);
        let one = piece(Kind::Section, at);
        let words = *dice.of(&[
            "ours",
            "ours\n\nmore of ours",
            "    ours",
            "### ours\n\n- ours",
        ]);
        let other = *dice.of(&["ours é", "ours\nand ours", "```\nours\n```"]);
        let Ok((now, left)) = one.put(path, &made.text, None, words) else {
            continue;
        };
        if left.made.is_none() {
            continue;
        }
        written += 1;
        let case = |why: &str| format!("{why}: {at:?} {words:?} {:?} -> {now:?}", made.text);
        if one.take(path, &now, &left).as_deref() != Ok(made.text.as_str()) {
            wrong.push(case("take after put"));
        }
        let (now, left) = match one.put(path, &now, Some(&left), other) {
            Ok((then, kept)) => {
                changed += 1;
                if one.take(path, &then, &kept).as_deref() != Ok(made.text.as_str()) {
                    wrong.push(case("take after change"));
                }
                (then, kept)
            }
            Err(_) => (now.clone(), left.clone()),
        };
        let heading = at.trim_start_matches(['#', ' ']);
        let (was, is) = edited_elsewhere(&mut dice, &made.text, &now, &format!("## {heading}"));
        match one.take(path, &is, &left) {
            Ok(back) if said_by_the_person(&back) == said_by_the_person(&was) => edited += 1,
            back => wrong.push(format!("after an edit: {at:?} {is:?} -> {back:?}")),
        }
    }
    let many = wrong.len();
    wrong.truncate(6);
    assert!(wrong.is_empty(), "{many} wrong:\n{}", wrong.join("\n"));
    assert!(
        written >= 300 && changed >= 300 && edited >= 300,
        "too few accepted: {written} {changed} {edited}"
    );
}
