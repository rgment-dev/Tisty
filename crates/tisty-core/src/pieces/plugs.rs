//! The names that connect a program to an agent over MCP. No permission opens them, so no piece is put under one nor
//! holds one. What the person has of it in the same file is theirs and stops nothing, but for who keeps the whole file.

use std::ops::Range;
use std::path::Path;

use super::json;
use super::tree::{Kids, Node};

/// What people read, where the name of it connects nothing.
const PROSE: [&str; 8] = ["md", "markdown", "mdc", "txt", "csv", "html", "htm", "ics"];
/// What is run and holds no settings, where a name about it is only what the code is for.
const CODE: [&str; 14] = [
    "py", "js", "mjs", "cjs", "jsx", "ts", "tsx", "rs", "go", "rb", "sh", "ps1", "java", "cs",
];
const SETTINGS: [&str; 7] = [
    "json",
    "jsonc",
    "json5",
    "code-workspace",
    "toml",
    "yaml",
    "yml",
];

const KNOWN: [&str; 6] = [
    "context_server",
    "context-server",
    "contextserver",
    "contextprotocol",
    "context_protocol",
    "context-protocol",
];

/// Whether the file, or a name on the way to the piece, is one of them.
pub fn on_the_way(file: &Path, steps: &[String]) -> bool {
    let name = file.file_name().map(|one| one.to_string_lossy());
    name.is_none_or(|one| names_it(&one)) || steps.iter().any(|one| connects(one))
}

/// Whether a whole file is one of them by its name, or by a folder of servers it is in, `root` or any below.
pub fn named(root: &Path, at: &Path) -> bool {
    let inside = at.strip_prefix(root).unwrap_or(at);
    let below = inside.parent().into_iter().flat_map(Path::iter);
    let mut folders = root.file_name().into_iter().chain(below);
    let file = at.file_name().map(|one| one.to_string_lossy());
    !ends_in(at, &PROSE)
        && (file.is_none_or(|one| names_it(&one) && !ends_in(at, &CODE))
            || folders.any(|one| of_servers(&one.to_string_lossy())))
}

// A skill or a project may be about MCP and call its folder after it, and its files connect nothing.
fn of_servers(folder: &str) -> bool {
    let letters = folder.chars().filter(char::is_ascii_alphanumeric);
    let said = letters.collect::<String>().to_ascii_lowercase();
    ["mcpserver", "mcpservers", "contextserver", "contextservers"].contains(&said.as_str())
}

/// Whether a file is of those that hold settings, by the end of its name.
pub fn holds_settings(at: &Path) -> bool {
    ends_in(at, &SETTINGS)
}

/// Whether what a whole file says connects one, whatever it is called.
pub fn said(at: &Path, file: &[u8]) -> bool {
    let settings = !(ends_in(at, &PROSE) || ends_in(at, &CODE));
    let Some(text) = std::str::from_utf8(file).ok().filter(|_| settings) else {
        return false;
    };
    let text = text.trim_start_matches(super::BOM);
    if let Some(node) = json::read(text) {
        return within(&node);
    }
    if let Ok(table) = text.parse::<toml::Table>() {
        return in_table(&table, &connects);
    }
    // Nobody here reads it whole, and the program it is for may.
    holds_settings(at) && spelled(text, |text| words(text).any(connects))
}

/// What a program would do as it reads a text of prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// It would connect to a server.
    Connects,
    /// It would run something.
    Runs,
}

/// Whether the words a plugin puts on top of a file would connect a program or have one run something.
pub fn declared(head: &str) -> bool {
    told(head).is_some()
}

/// The same of a whole file: only together its words and what a plugin puts on top of them may be a header.
pub fn does(at: &Path, file: &[u8]) -> Option<Does> {
    told(&prose_of(at, file)?)
}

fn prose_of(at: &Path, file: &[u8]) -> Option<String> {
    let prose = !(ends_in(at, &SETTINGS) || ends_in(at, &CODE));
    let text = std::str::from_utf8(file).ok().filter(|_| prose)?;
    Some(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// The lines of it a program would run, counted from the first, to show them to whoever says yes. All of a header, which
/// may say it in a roundabout way, and all of a block.
pub fn runs_in(at: &Path, file: &[u8]) -> Vec<Range<usize>> {
    prose_of(at, file).map_or_else(Vec::new, |text| running(&text))
}

/// Those of `now` that `was` had not: each line counts once, as in `adds`.
pub fn new_in(at: &Path, was: &str, now: &str) -> Vec<Range<usize>> {
    let all = |text: &str| prose_of(at, text.as_bytes()).unwrap_or_default();
    let (was, now) = (all(was), all(now));
    let mut had = said_in(&was, running(&was));
    let mut told = running(&now);
    told.retain(|one| {
        let lines = said_in(&now, [one.clone()]);
        let new = any_new(had.clone(), lines.clone());
        for line in lines {
            if let Some(at) = had.iter().position(|one| *one == line) {
                had.swap_remove(at);
            }
        }
        new
    });
    told
}

/// What the file does once it says `now` that it did not when it said `was`: what somebody had in it and stays as it
/// was is not of who writes the rest.
pub fn adds(at: &Path, was: &str, now: &str) -> Option<Does> {
    let (was, now) = (prose_of(at, was.as_bytes())?, prose_of(at, now.as_bytes())?);
    let connecting = |text: &str| {
        let connects = names_in_header(top(text), connects);
        said_in(text, connects.then(|| header(text)))
    };
    if any_new(connecting(&was), connecting(&now)) {
        return Some(Does::Connects);
    }
    let running = |text: &str| said_in(text, running(text));
    any_new(running(&was), running(&now)).then_some(Does::Runs)
}

/// Each line counts once, so one said again is a new one.
fn any_new(mut had: Vec<String>, now: Vec<String>) -> bool {
    now.into_iter()
        .any(|line| match had.iter().position(|one| *one == line) {
            Some(at) => {
                had.swap_remove(at);
                false
            }
            None => true,
        })
}

/// The lines of those that say something.
fn said_in(text: &str, lines: impl IntoIterator<Item = Range<usize>>) -> Vec<String> {
    let all: Vec<&str> = text.split('\n').collect();
    let told = lines.into_iter().flat_map(|one| &all[one]);
    told.filter(|one| !one.trim().is_empty())
        .map(|one| (*one).to_owned())
        .collect()
}

fn top(text: &str) -> &str {
    text.trim_start_matches(super::BOM).trim_start()
}

/// The lines of what opens the text, down to the one that closes it, or all of them.
fn header(text: &str) -> Range<usize> {
    let top = top(text);
    let from = text[..text.len() - top.len()].matches('\n').count();
    let fence = top.get(..3).unwrap_or_default();
    let ends = text.split('\n').skip(from + 1).position(|one| one == fence);
    from..ends.map_or_else(|| text.split('\n').count(), |many| from + many + 2)
}

fn running(text: &str) -> Vec<Range<usize>> {
    let all: Vec<&str> = text.split('\n').collect();
    let mut told = Vec::new();
    let mut at = 0;
    if runs_on_top(top(text)) {
        let header = header(text);
        at = header.end;
        told.push(header);
    }
    while at < all.len() {
        let from = at;
        at += 1;
        if all[from].contains("```!") {
            let ends = all[at..]
                .iter()
                .position(|one| one.trim_start().starts_with("```"));
            at = ends.map_or(all.len(), |many| at + many + 1);
        } else if !all[from].contains("!`") {
            continue;
        }
        told.push(from..at);
    }
    told
}

fn runs_on_top(top: &str) -> bool {
    in_code(top) || names_in_header(top, |name| name.eq_ignore_ascii_case("hooks"))
}

/// In a header, by what it declares, and anywhere, by what some programs run as they read it.
fn told(text: &str) -> Option<Does> {
    if names_in_header(top(text), connects) {
        return Some(Does::Connects);
    }
    let marked = text.contains("!`") || text.contains("```!");
    (marked || runs_on_top(top(text))).then_some(Does::Runs)
}

fn names_in_header(top: &str, is: impl Fn(&str) -> bool) -> bool {
    let within = |fence: &str| {
        let all = top.strip_prefix(fence)?;
        // Only what every reader takes for its end ends it.
        let ends = format!("\n{fence}");
        let mut cuts = all.match_indices(&ends).map(|(at, _)| at);
        let cut =
            cuts.find(|at| matches!(all[at + ends.len()..].chars().next(), None | Some('\n')));
        Some((&all[..cut.unwrap_or(all.len())], cut.is_some()))
    };
    let any = |text: &str| spelled(text, |text| words(text).any(&is));
    match (within("---"), within("+++")) {
        (Some((yaml, true)), _) if !roundabout(yaml) => spelled(yaml, |text| keys(text).any(&is)),
        (_, Some((toml, true))) => match toml.parse::<toml::Table>() {
            Ok(table) => in_table(&table, &is),
            Err(_) => any(toml),
        },
        (Some((all, _)), _) | (_, Some((all, _))) => any(all),
        // Some programs take JSON for a header too, which never opens as the marks of a template do.
        _ => {
            let json = |rest: &str| !rest.trim_start().starts_with(['{', '%']);
            (top.starts_with(';') || top.strip_prefix('{').is_some_and(json)) && any(top)
        }
    }
}

/// Whether a header says it is in a language other than those of data: some readers run it to know what it says.
fn in_code(top: &str) -> bool {
    let opens = top.lines().next().unwrap_or_default();
    let fence = ["---", "+++", ";;;"]
        .iter()
        .find_map(|one| opens.strip_prefix(one));
    let named = fence
        .map(|one| one.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let named =
        Some(named).filter(|one| one.starts_with(char::is_alphabetic) && !one.contains([' ', ':']));
    named.is_some_and(|one| !["yaml", "yml", "toml", "json"].contains(&one.as_str()))
}

/// Whether it is found in a text nobody here reads whole, however that is written.
fn spelled(text: &str, found: impl Fn(&str) -> bool) -> bool {
    found(text) || escapes(text) || found(&joined(text, true)) || found(&joined(text, false))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|one: char| !(one.is_alphanumeric() || "_-".contains(one)))
}

/// The words of a header that name something in it, and not those that only talk of it.
fn keys(text: &str) -> impl Iterator<Item = &str> {
    const QUOTES: [char; 2] = ['"', '\''];
    words(text).filter(move |one| {
        let at = one.as_ptr() as usize - text.as_ptr() as usize;
        let (before, after) = (&text[..at], &text[at + one.len()..]);
        let mut after = after.trim_start_matches(QUOTES).trim_start();
        while after.starts_with('#') {
            after = after
                .split_once('\n')
                .map_or("", |(_, rest)| rest.trim_start());
        }
        after.starts_with(':') || before.trim_end_matches(QUOTES).trim_end().ends_with('?')
    })
}

/// Whether a header may name something away from its `:`, by an alias, a tag or a name told apart.
fn roundabout(text: &str) -> bool {
    let mut all = text.split(|one: char| one.is_whitespace() || "[]{},:".contains(one));
    all.any(|one| ["?", "!"].contains(&one) || (one.len() > 1 && one.starts_with(['&', '*', '!'])))
}

/// The text with no backslash, since one may cut a name in two: some readers keep the letter after it, others drop both,
/// and a line that ends in one goes on in the next, for some past its blanks.
fn joined(text: &str, keeps: bool) -> String {
    let mut all = text.chars().peekable();
    let mut said = String::with_capacity(text.len());
    while let Some(one) = all.next() {
        if one != '\\' {
            said.push(one);
            continue;
        }
        match all.next() {
            Some('\r' | '\n' | '\u{2028}' | '\u{2029}') => {
                while all
                    .next_if(|one| "\r\n".contains(*one) || (!keeps && " \t".contains(*one)))
                    .is_some()
                {}
            }
            Some(letter) if keeps => said.push(letter),
            _ => {}
        }
    }
    said
}

fn ends_in(at: &Path, all: &[&str]) -> bool {
    let ending = at.extension().and_then(|one| one.to_str());
    ending.is_some_and(|one| all.contains(&one.to_ascii_lowercase().as_str()))
}

fn in_table(table: &toml::Table, is: &dyn Fn(&str) -> bool) -> bool {
    table
        .iter()
        .any(|(name, held)| is(name) || held_in(held, is))
}

fn held_in(held: &toml::Value, is: &dyn Fn(&str) -> bool) -> bool {
    match held {
        toml::Value::Table(table) => in_table(table, is),
        toml::Value::Array(all) => all.iter().any(|one| held_in(one, is)),
        _ => false,
    }
}

// A letter written by its number, which could be one of the name.
fn escapes(text: &str) -> bool {
    text.split('\\').skip(1).any(|after| {
        let mut all = after.chars();
        let long = match all.next() {
            Some('x') => 2,
            Some('u') => 4,
            Some('U') => 8,
            _ => return false,
        };
        all.take(long).filter(char::is_ascii_hexdigit).count() == long
    })
}

pub fn within(node: &Node) -> bool {
    match &node.kids {
        Kids::Object(all) => all
            .iter()
            .any(|one| connects(&one.name) || within(&one.node)),
        Kids::List(all) => all.iter().any(within),
        Kids::None => false,
    }
}

fn connects(name: &str) -> bool {
    // The moments of a call, as `beforeMCPExecution`, only listen.
    names_it(name) && !name.to_ascii_lowercase().ends_with("execution")
}

fn names_it(said: &str) -> bool {
    let low = said.to_ascii_lowercase();
    // `streamCpu` holds the three letters and is no name of it, while many disks take `mCp.json` for `mcp.json`.
    let named = low.match_indices("mcp").any(|(at, _)| {
        let across = &said[at..at + 3] == "mCp" && said[..at].ends_with(char::is_alphabetic);
        !across || low[at + 3..].contains("server")
    });
    named || KNOWN.iter().any(|one| low.contains(one))
}
