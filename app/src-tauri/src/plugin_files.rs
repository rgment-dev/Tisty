//! What a plugin lists and reads of the places the person let it read, and of what is kept in Tisty. Every word that
//! leaves here goes through the veil first, whatever the form it is asked in.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use serde_json::{Value, json};
use tisty_core::api::sharing::shaped::{self, Seals, Unshaped};
use tisty_core::api::sharing::veiled::{
    Found, Hides, Seal, Stopped, VeilKey, Veiled, says_more, text_of, veiled, veiled_while,
};
use tisty_core::api::syncing::{holes, linked};
use tisty_core::api::tasks::ics;
use tisty_plugin::calls::files::{
    FileContent, FileEvent, FileForm, FileRead, FilesList, FilesRead, MOST_LISTED, PlaceKind,
    PlaceState,
};
use tisty_plugin::calls::scripts::SCRIPTS_AT_MOST;
use tisty_plugin::calls::things::{Inside, LONGEST_PATH, Thing};
use tisty_plugin::calls::{Cause, Fault, Lacks, Listed, Maybe, Refused, json as said};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::media;
use tisty_plugin::placed::Placed;
use tisty_plugin::record::Installed;

use crate::platform::{Current, Facts};
use crate::plugin_next::Asked;
use crate::plugin_passing::{self, Holding, Source, SourceKind, Toward, Word};
use crate::plugins::kept::os_folders::Doors;
use crate::plugins::kept::placed;
use crate::plugins::kept::placed::standing::{
    Here, Stood, on_this_computer, same, shown as shown_plain,
};

mod adding;
mod attached;
mod picture;
mod wording;

pub use adding::{Added, add};

/// How much one call goes through before it hands back what it has, with where to go on.
const MOST_LOOKED: usize = 20_000;
const DEEPEST: usize = 32;
const TEXT_AT_MOST: u64 = 32 * 1024 * 1024;
const BYTES_AT_MOST: u64 = 20 * 1024 * 1024;
/// How long one part of a text is. The window takes 32 million characters, and one of these may be written as six.
const PART: usize = 5_000_000;
/// Turned into rows or values it takes many times its size.
const SHAPED_AT_MOST: u64 = 8 * 1024 * 1024;
/// The window lets go of a list that takes longer than a few seconds, and it would start again from nothing.
const LISTS_WITHIN: Duration = Duration::from_secs(4);
/// Past this a file is read alone: the veil holds it several times over.
const HEAVY: usize = 4 * 1024 * 1024;
const LOOKS_EVERY: Duration = Duration::from_millis(20);

pub(crate) type Unasked<'a> = &'a dyn Fn(&Path) -> Option<Lacks>;

fn place_of(of: &Thing) -> Result<(&str, Option<&str>), Refused> {
    match of {
        Thing::Place {
            place,
            file,
            version: None,
        } => Ok((place.as_str(), file.as_ref().map(Inside::as_str))),
        _ => Err(Refused::Unfit),
    }
}

/// Where a file or a folder of a place is, judged as it stands now: nothing below the place may be a link, and what
/// keeps passwords or keys, or is Tisty's, is shut though the place holds it.
pub(crate) fn reached(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    unasked: Unasked<'_>,
) -> Result<PathBuf, Refused> {
    let stood = here.stands(place);
    let mut at = match (stood.state, stood.real) {
        (PlaceState::Ready | PlaceState::Moved, Some(real)) => real,
        (state, _) => return Err(unopened(state)),
    };
    let Some(inside) = inside else {
        return Ok(at);
    };
    // There a colon names another content of the same file, which no list tells of.
    if place.kind == PlaceKind::Files || (Current::BACKSLASH_PATHS && inside.contains(':')) {
        return Err(Refused::Missing);
    }
    // Step by step, and shut before it is looked for: whether something is there is told of nothing past a link, nor
    // of what is shut.
    for step in inside.split('/') {
        at.push(step);
        if Current::BACKSLASH_PATHS && reads_as_another(step) && !is_listed(&at) {
            // By its name alone, there or not.
            let keys = [true, false].map(|folder| closed::path(&at, folder) == Some(Shut::Keys));
            return Err(match keys.contains(&true) {
                true => Refused::Unfit,
                false => Refused::Missing,
            });
        }
        let told = std::fs::symlink_metadata(&at);
        let shut = |kind| here.barred(&at, kind);
        let barred = match &told {
            Ok(told) if told.is_dir() => shut(PlaceKind::Folder),
            Ok(_) => shut(PlaceKind::Files),
            Err(_) => shut(PlaceKind::Folder) || shut(PlaceKind::Files),
        };
        if barred {
            return Err(Refused::Unfit);
        }
        if let Some(lacks) = unasked(&at) {
            return Err(Refused::Lacks(lacks));
        }
        let told = told.map_err(|why| missed(&why))?;
        if told.is_symlink() || std::fs::read_link(&at).is_ok() {
            return Err(Refused::For(Cause::Link));
        }
    }
    // Another way to write it is refused as a link is: only one way is judged.
    match same(&at.canonicalize().map_err(|why| missed(&why))?, &at) {
        true => Ok(at),
        false => Err(Refused::For(Cause::Link)),
    }
}

fn unopened(state: PlaceState) -> Refused {
    match state {
        PlaceState::Moved => Refused::For(Cause::Link),
        PlaceState::Stopped => Refused::NotRunning,
        PlaceState::Barred => Refused::Barred,
        _ => Refused::Missing,
    }
}

/// Windows takes a short name for the long one, and drops the dots a name ends with: a file is there under its own alone.
fn reads_as_another(name: &str) -> bool {
    name.contains('~') || name.ends_with(['.', ' '])
}

fn is_listed(at: &Path) -> bool {
    let all = at
        .parent()
        .and_then(|folder| std::fs::read_dir(folder).ok());
    all.is_some_and(|all| all.flatten().any(|one| same(&one.path(), at)))
}

fn missed(why: &std::io::Error) -> Refused {
    match why.kind() {
        ErrorKind::PermissionDenied => Refused::Barred,
        _ => Refused::Missing,
    }
}

/// One file of a list. The window says its size, its date and its type in the person's language.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    of: Thing,
    name: String,
    media: &'static str,
    bytes: u64,
    changed_at: Option<String>,
}

fn card(place: &str, inside: Option<&str>, at: &Path) -> Option<Card> {
    let told = std::fs::symlink_metadata(at)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    let name = at.file_name()?.to_str()?.to_owned();
    let of = match inside {
        Some(file) => json!({ "place": place, "file": file }),
        None => json!({ "place": place }),
    };
    let changed = told.modified().ok();
    Some(Card {
        // One that cannot be named the way a plugin names it is not there for it.
        of: serde_json::from_value(of).ok()?,
        media: media::of(&name),
        bytes: told.len(),
        changed_at: changed
            .and_then(|at| jiff::Timestamp::try_from(at).ok())
            .map(|at| at.to_string()),
        name,
    })
}

struct Walk<'a> {
    here: &'a Here<'a>,
    place: &'a str,
    endings: Option<Vec<String>>,
    deep: bool,
    after: Vec<String>,
    /// Folders the system would ask the person about, only for looking into them.
    unasked: Unasked<'a>,
    until: Instant,
    stopped: &'a dyn Fn() -> bool,
    found: Vec<Card>,
    looked: usize,
    last: Vec<String>,
}

impl Walk<'_> {
    /// Whether it ended before the end: the page is full, or it looked at enough.
    fn through(&mut self, folder: &Path, way: &mut Vec<String>) -> bool {
        let Ok(all) = std::fs::read_dir(folder) else {
            return false;
        };
        // Put in its place since it was looked at, a link would have led this elsewhere.
        if !folder.canonicalize().is_ok_and(|real| same(&real, folder)) {
            return false;
        }
        let mut names: Vec<String> = all
            .flatten()
            .filter_map(|one| one.file_name().into_string().ok())
            .filter(|name| nameable(name))
            .collect();
        names.sort();
        for name in names {
            way.push(name);
            let full = self.one(folder, way);
            way.pop();
            if full {
                return true;
            }
        }
        false
    }

    fn one(&mut self, folder: &Path, way: &mut Vec<String>) -> bool {
        // On the way to the last one told, it is only gone through again.
        let on_the_way = self.after.starts_with(way);
        if !on_the_way && way.as_slice() < self.after.as_slice() {
            return false;
        }
        if (self.stopped)() {
            return true;
        }
        let Some(name) = way.last().cloned() else {
            return false;
        };
        let at = folder.join(&name);
        let Ok(told) = std::fs::symlink_metadata(&at) else {
            return false;
        };
        let kind = match told.is_dir() {
            true => PlaceKind::Folder,
            false => PlaceKind::Files,
        };
        // A list stops only at what it tells of.
        if self.here.barred(&at, kind) {
            return false;
        }
        if !on_the_way {
            let late = self.looked > 0 && Instant::now() >= self.until;
            let full = self.found.len() >= MOST_LISTED || self.looked >= MOST_LOOKED;
            if full || late {
                return true;
            }
            // What comes after could not be asked for from here.
            if way.iter().map(|one| one.chars().count() + 1).sum::<usize>() > LONGEST_PATH {
                return false;
            }
            self.looked += 1;
            self.last.clone_from(way);
        }
        if told.is_dir() {
            // A junction says it is a folder, and still leads elsewhere.
            let led = std::fs::read_link(&at).is_ok();
            let goes = self.deep && way.len() < DEEPEST && !led && (self.unasked)(&at).is_none();
            return goes && self.through(&at, way);
        }
        if told.is_file()
            && *way != self.after
            && wants(self.endings.as_deref(), &name)
            && let Some(card) = card(self.place, Some(&way.join("/")), &at)
        {
            self.found.push(card);
        }
        false
    }
}

fn wants(endings: Option<&[String]>, name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    endings.is_none_or(|all| {
        ending.is_some_and(|ending| all.iter().any(|one| one.eq_ignore_ascii_case(ending)))
    })
}

/// Whether a plugin can name it back: what is trimmed or refused in what it says would be another file, or none.
fn nameable(name: &str) -> bool {
    name.trim() == name && !name.contains(|one: char| one.is_control() || one == '\\')
}

struct Wanted {
    endings: Option<Vec<String>>,
    deep: bool,
    after: Option<String>,
}

fn listed(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    wanted: Wanted,
    unasked: Unasked<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<Listed<Card>, Refused> {
    let until = Instant::now() + LISTS_WITHIN;
    let at = reached(here, place, inside, unasked)?;
    if !at.is_dir() {
        let one = card(&place.id, inside, &at).ok_or(Refused::Missing)?;
        return Ok(Listed::whole(vec![one]));
    }
    let mut walk = Walk {
        here,
        place: &place.id,
        endings: wanted.endings,
        deep: wanted.deep,
        after: match &wanted.after {
            Some(said) => way_of(said.strip_prefix('/').ok_or(Refused::Invalid)?),
            None => Vec::new(),
        },
        unasked,
        until,
        stopped,
        found: Vec::new(),
        looked: 0,
        last: Vec::new(),
    };
    let mut way = inside.map(way_of).unwrap_or_default();
    let more = walk.through(&at, &mut way);
    if stopped() {
        return Err(Refused::Cancelled);
    }
    let next = more.then(|| format!("/{}", walk.last.join("/")));
    Ok(Listed {
        items: walk.found,
        next,
    })
}

fn way_of(said: &str) -> Vec<String> {
    said.split('/').map(str::to_owned).collect()
}

pub fn list(asked: &Asked<'_>) -> Result<Value, Fault> {
    let args = tisty_plugin::calls::read::<FilesList>(asked.args)?;
    let endings = args.endings.0.map(|all| {
        let bare = |one: &str| one.trim_start_matches('.').to_owned();
        all.into_iter().map(|one| bare(one.as_str())).collect()
    });
    let wanted = Wanted {
        endings,
        deep: args.deep.0.unwrap_or(true),
        after: args.after.0.map(|one| one.into_string()),
    };
    if !matches!(args.of, Thing::Place { .. }) {
        let session = tauri::Manager::state::<Mutex<crate::Session>>(asked.app);
        return Ok(said(&kept_in(asked, &session).list(&args.of, &wanted)?)?);
    }
    let (named, inside) = place_of(&args.of)?;
    let all = in_a_place(asked, named, |here, place, unasked| {
        listed(here, place, inside, wanted, unasked, asked.stopped)
    })?;
    Ok(said(&all)?)
}

/// Looks in a place the person gave, and hands back what it found only while it still is theirs to be read: taken
/// back, or gone with its page meanwhile, it gives nothing.
fn in_a_place<T>(
    asked: &Asked<'_>,
    named: &str,
    look: impl FnOnce(&Here<'_>, &Placed, Unasked<'_>) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let given = || placed::to_read(asked.app, asked.label, asked.record, named);
    let place = given()?;
    let found = looking(&private_of(asked), &place, |here, unasked| {
        look(here, &place, unasked)
    })?;
    match given()? == place {
        true => Ok(found),
        false => Err(Refused::Changed),
    }
}

/// One file of a place, for whoever needs more of it than what it says now. Where it is never reaches a plugin.
pub(crate) struct Within<'a> {
    here: &'a Here<'a>,
    pub(crate) place: &'a Placed,
    inside: Option<&'a str>,
    unasked: Unasked<'a>,
    stood: Stood,
}

/// Hands that file to `look`, there or not.
pub(crate) fn within<T>(
    private: &Path,
    place: &Placed,
    inside: Option<&str>,
    look: impl FnOnce(&Within<'_>) -> T,
) -> Result<T, Refused> {
    looking(private, place, |here, unasked| {
        Ok(look(&Within {
            here,
            place,
            inside,
            unasked,
            stood: here.stands(place),
        }))
    })
}

impl Within<'_> {
    /// Where the place is, as all that Tisty keeps of its files says it. One that does not open is not looked at.
    pub(crate) fn root(&self) -> PathBuf {
        let real = self.stood.real.as_deref().unwrap_or(&self.place.real);
        PathBuf::from(shown_plain(real))
    }

    pub(crate) fn at(&self) -> PathBuf {
        let steps = self.inside.into_iter().flat_map(|inside| inside.split('/'));
        steps.fold(self.root(), |at, step| at.join(step))
    }

    /// Why nothing of the place can be looked at now, if nothing can.
    pub(crate) fn away(&self) -> Option<Refused> {
        self.stood
            .real
            .is_none()
            .then(|| unopened(self.stood.state))
    }

    /// Whether it may be asked for, by its name and by where it is. One that is gone may.
    pub(crate) fn judged(&self) -> Result<(), Refused> {
        let folder = self.place.kind == PlaceKind::Folder;
        let named = self.inside.is_some();
        let stream = || self.inside.is_some_and(|one| one.contains(':'));
        if folder != named || (Current::BACKSLASH_PATHS && stream()) {
            return Err(match folder {
                true if !named => Refused::Unfit,
                _ => Refused::Missing,
            });
        }
        if closed::path(&self.at(), false) == Some(Shut::Keys) {
            return Err(Refused::Unfit);
        }
        if self.away().is_some() {
            return Ok(());
        }
        match reached(self.here, self.place, self.inside, self.unasked) {
            Ok(_) => Ok(()),
            Err(Refused::Missing) => self.gone_as_said(),
            Err(why) => Err(why),
        }
    }

    // What is there on its way has to be written in the only way it is judged by.
    fn gone_as_said(&self) -> Result<(), Refused> {
        let at = self.at();
        let there = at
            .ancestors()
            .find_map(|one| Some((one, one.canonicalize().ok()?)));
        match there.is_some_and(|(said, real)| same(Path::new(&shown_plain(&real)), said)) {
            true => Ok(()),
            false => Err(Refused::For(Cause::Link)),
        }
    }

    /// What it says now, or none when it is not there.
    pub(crate) fn says(&self) -> Result<Option<Vec<u8>>, Refused> {
        if let Some(why) = self.away() {
            return Err(why);
        }
        match taken(
            self.here,
            self.place,
            self.inside,
            linked::READ_AT_MOST,
            self.unasked,
        ) {
            Ok((_, bytes)) => Ok(Some(bytes)),
            Err(Refused::Missing) => self.gone_as_said().map(|()| None),
            Err(why) => Err(why),
        }
    }
}

/// The words of a file with all it hides under marks, and how many those are; nothing when they cannot be covered.
pub(crate) fn covered(
    name: &str,
    bytes: &[u8],
    seal: &Seal,
    stopped: Stopped<'_>,
) -> Result<(String, usize), Refused> {
    let text = text_of(bytes).ok_or(Refused::Unfit)?;
    let shown = veiled_while(&text, Hides::of(name), seal, stopped).ok_or(Refused::Cancelled)?;
    match says_more(bytes, Some(&shown.text), stopped).ok_or(Refused::Cancelled)? {
        true => Err(Refused::Unfit),
        false => Ok((shown.text, shown.found.len())),
    }
}

/// This computer as a place is looked at on it, and what the system would ask the person about.
pub(crate) fn looking<T>(
    private: &Path,
    place: &Placed,
    look: impl FnOnce(&Here<'_>, Unasked<'_>) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let doors = Doors::here(private);
    on_this_computer(|here| {
        // Choosing a folder the system guards already asked about it, so only others are asked about here.
        let guarded = |at: &Path| doors.unasked(Some(&here.home), at);
        let chosen = guarded(&place.real).is_some();
        let unasked = |at: &Path| guarded(at).filter(|_| !chosen);
        look(here, &unasked)
    })
    .ok_or(Refused::Failed)?
}

/// Whose marks a file of a place carries, for that plugin.
fn about(plugin: &str, place: &str, inside: &str) -> String {
    format!("{plugin}\0{place}\0{inside}")
}

/// The words of a file as `files.read` covers them for that plugin.
pub(crate) fn covered_as_read(
    key: &VeilKey,
    (plugin, place, inside): (&str, &str, &str),
    text: &str,
) -> String {
    let name = inside.rsplit('/').next().unwrap_or(inside);
    let seal = key.seal(about(plugin, place, inside));
    veiled(text, Hides::of(name), &seal).text
}

fn private_of(asked: &Asked<'_>) -> PathBuf {
    use tauri::Manager;
    let session = asked.app.state::<std::sync::Mutex<crate::Session>>();
    crate::held(&session).paths.private()
}

/// The bytes of a file, through one handle. It is judged again once they are here: what was swapped in meanwhile, by
/// a link or by another file, is given to nobody.
fn taken(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    most: u64,
    unasked: Unasked<'_>,
) -> Result<(PathBuf, Vec<u8>), Refused> {
    let at = reached(here, place, inside, unasked)?;
    let told = std::fs::symlink_metadata(&at).map_err(|why| missed(&why))?;
    if !told.is_file() {
        return Err(Refused::Missing);
    }
    if told.len() > most {
        return Err(Refused::TooBig);
    }
    // Reading one a cloud left behind would bring it down, and nobody asked for that.
    if holes::a_hole(&at) {
        return Err(Refused::Behind);
    }
    let file = std::fs::File::open(&at).map_err(|why| missed(&why))?;
    let opened = file.metadata().map_err(|_| Refused::Missing)?;
    let mut bytes = Vec::new();
    file.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| missed(&why))?;
    if bytes.len() as u64 > most {
        return Err(Refused::TooBig);
    }
    let again = reached(here, place, inside, unasked)?;
    let now = std::fs::symlink_metadata(&again).map_err(|_| Refused::Changed)?;
    let still = again == at
        && now.is_file()
        && opened.is_file()
        && now.len() == opened.len()
        && now.modified().ok() == opened.modified().ok();
    still.then_some((at, bytes)).ok_or(Refused::Changed)
}

struct Given {
    content: FileContent,
    veiled: usize,
    /// Those of them that have a name and a line.
    found: Vec<Found>,
    unchecked: bool,
    next: Option<String>,
}

/// What a file says in that form. The whole of it goes through the veil each time, and is cut only then: a secret
/// that lies over the cut would show on both sides of it.
fn given(
    name: &str,
    bytes: &[u8],
    form: FileForm,
    after: Option<&str>,
    print: &str,
    seals: Seals<'_>,
    stopped: Stopped<'_>,
) -> Result<Given, Refused> {
    let whole = |content, veiled, unchecked| {
        Ok(Given {
            content,
            veiled,
            found: Vec::new(),
            unchecked,
            next: None,
        })
    };
    if after.is_some() && !matches!(form, FileForm::Text | FileForm::Markdown) {
        return Err(Refused::Invalid);
    }
    if form == FileForm::Preview {
        return whole(picture::of(name, bytes)?, 0, true);
    }
    let hides = Hides::of(name);
    let text = text_of(bytes);
    let shown = text
        .as_ref()
        .map(|text| wording::covered(text, hides, &seals(0), stopped))
        .transpose()?;
    // Better no file at all than one whose other half says what this one covers.
    let covered = shown.as_ref().map(|one| one.text.as_str());
    let more = seals(0).hides() && says_more(bytes, covered, stopped).ok_or(Refused::Cancelled)?;
    if more || (covered.is_none() && hides == Hides::Every) {
        return Err(Refused::Unfit);
    }
    let veiled = shown.as_ref().map_or(0, |one| one.found.len());
    let found = shown.as_ref().map(|one| one.found.clone());
    let raw = text.as_deref().ok_or(Refused::Unfit);
    let made = match (form, shown) {
        (FileForm::Table, _) => {
            let one = shaped::table(raw?, name, seals, stopped).map_err(unshaped)?;
            whole(FileContent::Table { rows: one.given }, one.veiled, false)
        }
        (FileForm::Data, _) => {
            let one = shaped::data(raw?, name, seals, stopped).map_err(unshaped)?;
            whole(FileContent::Data { value: one.given }, one.veiled, false)
        }
        (FileForm::Events, _) => {
            let now = jiff::ZonedDateTime::now();
            let one = shaped::events(raw?, name, seals, &now, stopped).map_err(unshaped)?;
            let items = one.given.into_iter().map(event).collect();
            whole(FileContent::Events { items }, one.veiled, false)
        }
        (FileForm::Markdown, shown) => {
            let shown = wording::markdown(name, bytes, shown, seals, stopped)?;
            in_parts(&shown, after, print, |text| FileContent::Markdown { text })
        }
        (FileForm::Text, Some(shown)) => {
            in_parts(&shown, after, print, |text| FileContent::Text { text })
        }
        (FileForm::Text, None) => Err(Refused::Unfit),
        (FileForm::Bytes, shown) => {
            // With nothing to hide it goes as it is, to the last byte.
            let given = match &shown {
                Some(shown) if veiled > 0 => shown.text.as_bytes(),
                _ => bytes,
            };
            // Covered, it may be longer than it was.
            if given.len() as u64 > BYTES_AT_MOST {
                return Err(Refused::TooBig);
            }
            let content = FileContent::Bytes {
                bytes: STANDARD.encode(given),
            };
            whole(content, veiled, shown.is_none())
        }
        (FileForm::Preview, _) => Err(Refused::Unfit),
    }?;
    Ok(Given {
        found: found.unwrap_or_default(),
        ..made
    })
}

fn unshaped(why: Unshaped) -> Refused {
    match why {
        Unshaped::Unfit => Refused::Unfit,
        Unshaped::TooMuch => Refused::TooBig,
        Unshaped::Stopped => Refused::Cancelled,
    }
}

pub fn event(day: ics::Day) -> FileEvent {
    let some = |said: String| (!said.is_empty()).then_some(said);
    FileEvent {
        id: day.id,
        title: day.title,
        starts_at: day.starts,
        ends_at: day.ends,
        location: some(day.place),
        text: some(day.text),
    }
}

fn in_parts(
    shown: &Veiled,
    after: Option<&str>,
    print: &str,
    content: impl Fn(String) -> FileContent,
) -> Result<Given, Refused> {
    let from = match after {
        Some(after) => went_on(after, print)?,
        None => 0,
    };
    let (part, next) = part(&shown.text, from)?;
    Ok(Given {
        content: content(part.to_owned()),
        veiled: shown.found.len(),
        found: Vec::new(),
        unchecked: false,
        next: next.map(|at| format!("{at}.{print}")),
    })
}

fn went_on(after: &str, print: &str) -> Result<usize, Refused> {
    let (at, then) = after.split_once('.').ok_or(Refused::Invalid)?;
    let at = at.parse().map_err(|_| Refused::Invalid)?;
    match then == print {
        true => Ok(at),
        false => Err(Refused::Changed),
    }
}

/// From there on, cut at the end of a line when there is one.
fn part(text: &str, from: usize) -> Result<(&str, Option<usize>), Refused> {
    let rest = text.get(from..).ok_or(Refused::Invalid)?;
    if rest.len() <= PART {
        return Ok((rest, None));
    }
    let most = rest.floor_char_boundary(PART);
    let cut = rest[..most].rfind('\n').map_or(most, |at| at + 1);
    Ok((&rest[..cut], Some(from + cut)))
}

fn kept_in<'a>(asked: &Asked<'a>, session: &'a Mutex<crate::Session>) -> attached::Kept<'a> {
    attached::Kept {
        session,
        record: asked.record,
        stopped: asked.stopped,
        within: LISTS_WITHIN,
    }
}

/// What a window of Tisty's made for a plugin, kept as what the plugin brings itself.
pub fn kept_from_window(
    session: &Mutex<crate::Session>,
    record: &Installed,
    name: &str,
    bytes: &[u8],
) -> tisty_core::Result<tisty_core::api::documents::attach::Brought> {
    let seen = attached::Kept {
        session,
        record,
        stopped: &|| false,
        within: LISTS_WITHIN,
    };
    adding::bring_in(&seen, name, bytes)
}

pub fn read(asked: &Asked<'_>) -> Result<Value, Fault> {
    let args = tisty_plugin::calls::read::<FilesRead>(asked.args)?;
    let Opened { given, print, .. } = opened(asked, &args, Goes::ToThePlugin)?;
    Ok(said(&FileRead {
        of: args.of,
        content: given.content,
        print,
        veiled: count(given.veiled),
        unchecked: given.unchecked,
        next: given.next,
    })?)
}

/// A file on its way out for a plugin: what the plugin itself would be given and no more, its keys always covered.
pub struct Leaving {
    pub name: String,
    pub bytes: Vec<u8>,
    pub veiled: u32,
}

pub fn to_send(asked: &Asked<'_>, of: &Thing) -> Result<Leaving, Fault> {
    let args = FilesRead {
        of: of.clone(),
        form: FileForm::Bytes,
        after: Maybe(None),
    };
    let Opened { given, name, .. } = opened(asked, &args, Goes::Away)?;
    let FileContent::Bytes { bytes } = given.content else {
        return Err(Refused::Failed.into());
    };
    Ok(Leaving {
        name,
        bytes: STANDARD.decode(bytes).map_err(|_| Refused::Failed)?,
        veiled: count(given.veiled),
    })
}

/// Whether the plugin would be given that file now. Nothing of it is read.
pub fn still_given(asked: &Asked<'_>, of: &Thing) -> Result<(), Fault> {
    let Thing::Attached {
        attached,
        version: None,
    } = of
    else {
        let (named, _) = place_of(of)?;
        placed::to_read(asked.app, asked.label, asked.record, named)?;
        return Ok(());
    };
    let session = tauri::Manager::state::<Mutex<crate::Session>>(asked.app);
    kept_in(asked, &session).given(attached)
}

fn count(veiled: usize) -> u32 {
    u32::try_from(veiled).unwrap_or(u32::MAX)
}

struct Opened {
    name: String,
    given: Given,
    print: String,
}

/// Whom a file is read for.
#[derive(Clone, Copy)]
enum Goes {
    ToThePlugin,
    /// To a site. Its yes was to be read, and none was asked for this, so it goes covered whatever was said.
    Away,
}

fn opened(asked: &Asked<'_>, args: &FilesRead, goes: Goes) -> Result<Opened, Fault> {
    let most = match args.form {
        FileForm::Bytes => BYTES_AT_MOST,
        FileForm::Preview => picture::AT_MOST,
        FileForm::Table | FileForm::Data | FileForm::Events => SHAPED_AT_MOST,
        _ => TEXT_AT_MOST,
    };
    let key = VeilKey::here(&private_of(asked)).map_err(|_| Refused::Failed)?;
    match &args.of {
        Thing::Attached {
            attached,
            version: None,
        } => {
            let session = tauri::Manager::state::<Mutex<crate::Session>>(asked.app);
            let about = format!("{}\0\0{}", asked.record.id, attached.as_str());
            kept_in(asked, &session).read(attached, args.form, most, |name, bytes| {
                let from = Source {
                    toward: Toward::Read,
                    place: ATTACHED.to_owned(),
                    title: String::new(),
                    mark: String::new(),
                    kind: SourceKind::Attached,
                    stays: true,
                };
                shown(
                    asked,
                    args,
                    (name, bytes, name),
                    (&key, &about),
                    (&from, goes),
                )
            })
        }
        _ => {
            let (named, inside) = place_of(&args.of)?;
            let about = about(&asked.record.id, named, inside.unwrap_or(""));
            Ok(in_a_place(asked, named, |here, place, unasked| {
                let (at, bytes) = taken(here, place, inside, most, unasked)?;
                let name = at.file_name().unwrap_or_default().to_string_lossy();
                let from = Source {
                    toward: Toward::Read,
                    place: plugin_passing::kept::source_of(named),
                    title: place.title.clone(),
                    mark: place.real.to_string_lossy().into_owned(),
                    kind: SourceKind::Folder,
                    stays: placed::stays(asked.app, &asked.record.id, named),
                };
                let title = inside.unwrap_or(&name);
                shown(
                    asked,
                    args,
                    (&name, &bytes, title),
                    (&key, &about),
                    (&from, goes),
                )
            })?)
        }
    }
}

/// A script the plugin names by its file, for the person to read, and where it is. The plugin is told nothing of it.
pub fn script(asked: &Asked<'_>, of: &Thing) -> Result<(String, PathBuf), Refused> {
    let (named, inside) = place_of(of)?;
    in_a_place(asked, named, |here, place, unasked| {
        script_in(here, place, inside, unasked)
    })
}

fn script_in(
    here: &Here<'_>,
    place: &Placed,
    inside: Option<&str>,
    unasked: Unasked<'_>,
) -> Result<(String, PathBuf), Refused> {
    let (at, bytes) = taken(here, place, inside, SCRIPTS_AT_MOST as u64, unasked)?;
    let said = String::from_utf8(bytes).map_err(|_| Refused::Unfit)?;
    // Tisty puts the mark some programs begin a file with back where it is needed.
    let bare = said.strip_prefix('\u{feff}').unwrap_or(&said).to_owned();
    Ok((bare, at))
}

/// Each plugin and each file, by `about`, have marks and prints of their own, so neither says what two of them share.
fn shown(
    asked: &Asked<'_>,
    args: &FilesRead,
    (name, bytes, title): (&str, &[u8], &str),
    (key, about): (&VeilKey, &str),
    (from, goes): (&Source, Goes),
) -> Result<Opened, Refused> {
    let print = key.print(about, bytes);
    let after = args.after.0.as_ref().map(|one| one.as_str());
    // What goes on with one given as it is has no place in the same one covered.
    let open = format!("{print}{OPEN}");
    let went_open = after.is_some_and(|after| after.ends_with(OPEN));
    let covered = {
        let after = after.filter(|_| !went_open);
        let seals = |nth: usize| match nth {
            0 => key.seal(about),
            _ => key.seal(format!("{about}\0{nth}")),
        };
        one(asked, args.form, bytes, || {
            given(name, bytes, args.form, after, &print, &seals, asked.stopped)
        })?
    };
    let word = match covered.veiled {
        0 => Word::Covered,
        _ => {
            let holding = Holding {
                about: format!("{about}\0{print}"),
                title: title.to_owned(),
                found: covered.found.clone(),
                keys: Default::default(),
            };
            match goes {
                Goes::ToThePlugin => {
                    let said = plugin_passing::said_of(asked, &[holding], from)?;
                    said.first().copied().unwrap_or(Word::Covered)
                }
                Goes::Away if plugin_passing::left_out(asked, &holding, from) => Word::LeftOut,
                Goes::Away => Word::Covered,
            }
        }
    };
    let opened = |given| Opened {
        name: name.to_owned(),
        given,
        print: print.clone(),
    };
    match word {
        Word::LeftOut => Err(Refused::Declined),
        Word::Covered if went_open => Err(Refused::Changed),
        Word::Covered => Ok(opened(covered)),
        Word::AsIs => {
            let bare = one(asked, args.form, bytes, || {
                given(
                    name,
                    bytes,
                    args.form,
                    after,
                    &open,
                    &|_| Seal::open(),
                    asked.stopped,
                )
            })?;
            Ok(opened(bare))
        }
    }
}

/// At the end of what says where to go on, in one given as it is.
const OPEN: char = '*';

const ATTACHED: &str = "attached";

fn one<T>(
    asked: &Asked<'_>,
    form: FileForm,
    bytes: &[u8],
    make: impl FnOnce() -> Result<T, Refused>,
) -> Result<T, Refused> {
    static ONE_HEAVY: Mutex<()> = Mutex::new(());
    // What opens into another form takes many times its size, however small it is.
    let opens = !matches!(form, FileForm::Text | FileForm::Bytes);
    let _alone = (opens || bytes.len() > HEAVY)
        .then(|| alone(&ONE_HEAVY, asked.stopped))
        .transpose()?;
    if (asked.stopped)() {
        return Err(Refused::Cancelled);
    }
    make()
}

/// Its turn among those read one at a time, for as long as whoever asked still waits.
fn alone<'a>(turn: &'a Mutex<()>, stopped: Stopped<'_>) -> Result<MutexGuard<'a, ()>, Refused> {
    loop {
        match turn.try_lock() {
            Ok(mine) => return Ok(mine),
            Err(TryLockError::Poisoned(mine)) => return Ok(mine.into_inner()),
            Err(TryLockError::WouldBlock) if stopped() => return Err(Refused::Cancelled),
            Err(TryLockError::WouldBlock) => std::thread::sleep(LOOKS_EVERY),
        }
    }
}

#[cfg(test)]
#[path = "plugin_files_test.rs"]
mod tests;
