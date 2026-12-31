use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tisty_core::config::COMMUNITY_PLUGINS;
use tisty_plugin::approved::is_turned_off;
use tisty_plugin::archive::{self, LIMITS, weighed};
use tisty_plugin::backing::{self, Against, Backing, Backs, backs};
use tisty_plugin::bundled::{OFFICIAL_ACCOUNT, Prints, carried};
use tisty_plugin::documents::{DocumentType, Maker, Mode, Rewrite};
use tisty_plugin::given;
use tisty_plugin::install;
use tisty_plugin::locale::Locales;
use tisty_plugin::manifest::{Permission, Reach};
use tisty_plugin::package::Package;
use tisty_plugin::permission::Class;
use tisty_plugin::record::{Grant, Installed, PACKAGES, RECORDS, Standing};
use tisty_plugin::sealed::Sealed;
use tisty_plugin::trust::{Provenance, SealFault, Trust, vouched};
use tisty_plugin::update::Paused;
use tisty_plugin::{Admission, Refusal as Refused, admit, api::SERVED};

use crate::platform::{Current, PluginFrames};
use crate::plugins::running::bundled::{backed_by, backs_at, copy_of};
use crate::plugins::running::keys::Keyring;
use crate::plugins::running::open::{as_said, locales_of};
use crate::viewing::plugin_setup::{self, Changed};
use crate::{Answer, Refusal, Session, elsewhere, held};

#[path = "plugins_asked.rs"]
mod asked;
pub use asked::{Asked, key_of};
use asked::{asked, chosen_as};
#[path = "plugins_places.rs"]
mod places;
pub use places::Places;
pub(crate) use places::{path_of, places_in};
#[path = "plugins_rows.rs"]
mod rows;
pub use rows::{Row, who};
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugins_kept.rs"]
pub mod kept;
#[cfg(tisty_flag = "plugin_api_next")]
#[path = "plugins_left.rs"]
pub mod left;
#[path = "plugins_removing.rs"]
pub mod removing;
#[path = "plugins_sites.rs"]
pub mod sites;
#[path = "plugins_updates.rs"]
pub mod updates;
use rows::{row_of, says_of};

const MOST_FILES: usize = 2_000;
const MOST_BYTES: u64 = 64 * 1024 * 1024;

/// The package last looked at, so installing takes exactly what the dialog judged.
#[derive(Default)]
pub struct Looking(Mutex<Looks>);

#[derive(Default)]
struct Looks {
    asked: u64,
    kept: u64,
    judged: Option<Judged>,
}

impl Looking {
    fn looks(&self) -> std::sync::MutexGuard<'_, Looks> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn turn(&self) -> u64 {
        let mut looks = self.looks();
        looks.asked += 1;
        looks.asked
    }

    /// A look that ends late, such as a download nobody waits for, never takes the place of a later one.
    pub fn hold(&self, turn: u64, judged: Option<Judged>) {
        let mut looks = self.looks();
        if turn >= looks.kept {
            looks.kept = turn;
            looks.judged = judged;
        }
    }

    pub fn take(&self) -> Option<Judged> {
        self.looks().judged.take()
    }

    fn give_back(&self, judged: Judged) {
        self.looks().judged = Some(judged);
    }
}

pub struct Judged {
    admission: Admission,
    package: Package,
    source: Source,
    backing: Option<Backing>,
    /// The print of the package it takes the place of.
    replaces: Option<String>,
}

// Where the judged files are taken from when installing: read again from the folder, or kept from the download.
pub enum Source {
    Folder(PathBuf),
    Held(BTreeMap<String, Vec<u8>>),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    class: &'static str,
    ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub print: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// What its author wrote as their own name, which nobody checked.
    pub author: String,
    /// Whose it is in the signed directory, when it came from there; Tisty's for one of its own.
    pub account: Option<String>,
    pub provenance: &'static str,
    pub official: bool,
    pub required: Vec<Asked>,
    pub optional: Vec<Asked>,
    pub withheld: Vec<Asked>,
    pub warned_required: Option<Warning>,
    /// The files outside Tisty the manifest names for its `linked.*` permissions: shown before installing,
    /// approved one by one only when the plugin first needs each.
    pub linked: Vec<String>,
    /// The types of document it declares, and what each holds agents to: no permission covers it, so it is told.
    pub documents: Vec<Typed>,
    /// Its name and description by language, as its package says them.
    pub locales: Locales,
    /// The version it takes the place of: then what is asked and told is only what is new.
    pub replaces: Option<String>,
    /// With `ui.open`, given now or before, it opens the links of texts it writes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub own_links: bool,
}

#[derive(PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Typed {
    kind: String,
    made_by: Maker,
    agents: &'static str,
    attach: bool,
}

fn typed(one: &DocumentType) -> Typed {
    let agents = match (one.write.mode, one.write.rewrite) {
        (Mode::None, _) => "nothing",
        (_, Rewrite::No) => "add",
        _ => "write",
    };
    Typed {
        kind: one.kind.clone(),
        made_by: one.made_by,
        agents,
        attach: one.write.attach,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Looked {
    Card(Box<Card>),
    Refused {
        code: &'static str,
        about: Option<String>,
    },
}

/// Two starts in a row failed and community plugins wait, or ended with the window held and all do; the one it is laid on
/// goes by its name.
#[derive(Serialize)]
pub struct SafeStart {
    all: bool,
    suspect: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    community: bool,
    safe: Option<SafeStart>,
    mermaid: Option<String>,
    plugins: Vec<Row>,
}

/// Every refusal of the core lands on a word the window has a text for: a new one does not build until it does.
pub fn code(refused: &Refused) -> (&'static str, Option<String>) {
    match refused {
        Refused::OtherTisty(first) => ("tistyOther", Some(first.clone())),
        Refused::TistyEnds(said) => ("tistyEnds", Some(said.clone())),
        Refused::OtherSystem(systems) => ("systemOther", Some(systems.clone())),
        Refused::MissingField(field) => ("missing", Some(field.clone())),
        Refused::BadLicense(license) => ("license", Some(license.clone())),
        Refused::UnknownLibrary(library) => ("library", Some(library.clone())),
        Refused::NotLent { library, .. } => ("libraryLent", Some((*library).to_owned())),
        Refused::CarriesProgram(file) => ("program", Some(file.clone())),
        Refused::OwnFolder(files) => ("ownFolder", Some(files.clone())),
        Refused::NoManifest
        | Refused::BadPath(_)
        | Refused::SamePath(_)
        | Refused::BadHash(_)
        | Refused::Unreadable(_)
        | Refused::BadId(_)
        | Refused::BadName(_)
        | Refused::BadDescription
        | Refused::BadVersion(_)
        | Refused::BadField(_)
        | Refused::BundlesShared(_)
        | Refused::BundlesUnasked
        | Refused::ApiUnreadable(_)
        | Refused::ApiBehind { .. }
        | Refused::MustBeOptional(_)
        | Refused::Unfitting { .. }
        | Refused::BadHost(_)
        | Refused::HomeHost(_)
        | Refused::BadTarget(_)
        | Refused::TooManyTargets(_)
        | Refused::Repeated(_)
        | Refused::EmptyTheme
        | Refused::UnknownToken(_)
        | Refused::BadColor { .. }
        | Refused::PartPalette(_)
        | Refused::LowContrast { .. }
        | Refused::GuideMissing
        | Refused::GuideUnasked
        | Refused::BadGuide { .. }
        | Refused::BadStart { .. }
        | Refused::ContributionUnasked { .. }
        | Refused::TooManyContributions { .. }
        | Refused::BadContribution { .. }
        | Refused::BadLocale { .. }
        | Refused::EntryMissing(_) => ("malformed", None),
        Refused::ArchiveUnreadable(_) => ("unreadable", None),
        Refused::ArchiveLink(_) | Refused::ArchiveTooBig(_) => ("tooMuch", None),
        Refused::ApiMajor(version) => ("apiOther", Some(version.to_string())),
        Refused::ApiAhead(version) => ("apiAhead", Some(version.to_string())),
        Refused::UnknownPermission(id) => ("unknownPermission", Some(id.clone())),
        Refused::ReservedId(name) | Refused::TistysName(name) => ("reserved", Some(name.clone())),
        Refused::ReviewedFence(language) => ("reviewedFence", Some((*language).to_owned())),
        Refused::WarningUnread(id) => ("warningUnread", Some(id.clone())),
        Refused::AlreadyInstalled(id) => ("alreadyInstalled", Some(id.clone())),
        Refused::NotOffered(id) => ("notOffered", Some(id.clone())),
        Refused::OtherPlugin(_) | Refused::NotNewer(_) => ("notAnUpdate", None),
        Refused::LowerProvenance { .. } => ("lowerProvenance", None),
        Refused::OtherAuthor(name) => ("otherAuthor", Some(name.clone())),
        Refused::Seal(SealFault::Expired) => ("sealExpired", None),
        Refused::Seal(SealFault::Revoked) => ("sealRevoked", None),
        Refused::Seal(SealFault::TakenBack) => ("sealTakenBack", None),
        Refused::Seal(_) => ("seal", None),
        Refused::OverCeiling { id, .. } => ("overCeiling", Some(id.clone())),
        Refused::NotYet(id) => ("notYet", Some(id.clone())),
    }
}

fn told(refused: &Refused) -> Refusal {
    let (code, about) = code(refused);
    Refusal::told(code, about)
}

const fn class_name(class: Class) -> &'static str {
    match class {
        Class::Minimal => "minimal",
        Class::Medium => "medium",
        Class::Risky => "risky",
        Class::Critical => "critical",
    }
}

pub(crate) const fn provenance_name(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::Loose => "loose",
        Provenance::Listed => "listed",
        Provenance::Reviewed => "reviewed",
        Provenance::ReviewedToChangeTisty => "reviewedToChangeTisty",
    }
}

fn warning<'a>(
    official: bool,
    permissions: impl Iterator<Item = &'a Permission>,
) -> Option<Warning> {
    if official {
        return None;
    }
    let warned: Vec<&Permission> = permissions
        .filter(|one| one.rule.class >= Class::Risky)
        .collect();
    let class = warned.iter().map(|one| one.rule.class).max()?;
    Some(Warning {
        class: class_name(class),
        ids: warned.iter().map(|one| one.rule.id.to_owned()).collect(),
    })
}

fn refused(refusal: &Refused) -> Looked {
    let (code, about) = code(refusal);
    Looked::Refused { code, about }
}

fn spoken(code: &'static str) -> Looked {
    Looked::Refused { code, about: None }
}

fn read_folder(root: &Path) -> std::io::Result<Option<BTreeMap<String, Vec<u8>>>> {
    let mut found = BTreeMap::new();
    let mut weighed = 0u64;
    let mut waiting = vec![root.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Ok(None);
            }
            let path = entry.path();
            if kind.is_dir() {
                waiting.push(path);
                continue;
            }
            if found.len() >= MOST_FILES {
                return Ok(None);
            }
            let Ok(inside) = path.strip_prefix(root) else {
                return Ok(None);
            };
            let named: Vec<&str> = inside
                .components()
                .filter_map(|part| part.as_os_str().to_str())
                .collect();
            if named.len() != inside.components().count() {
                return Ok(None);
            }
            let room = MOST_BYTES - weighed;
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(
                &mut std::io::Read::take(std::fs::File::open(&path)?, room + 1),
                &mut bytes,
            )?;
            weighed += bytes.len() as u64;
            if weighed > MOST_BYTES {
                return Ok(None);
            }
            found.insert(named.join("/"), bytes);
        }
    }
    Ok(Some(found))
}

fn records_at(cache: &Path) -> PathBuf {
    cache.join(RECORDS)
}

pub(crate) use tisty_plugin::approved::installed;

pub fn installed_versions(cache: &Path) -> BTreeMap<String, String> {
    installed(cache)
        .into_iter()
        .map(|one| (one.id, one.version))
        .collect()
}

/// The person let them in, and nothing a frame of theirs asks for could reach the network.
pub(crate) fn community_on(session: &Session) -> bool {
    session.config.community_plugins() && Current.frames_kept_off_the_network()
}

/// Whether this start opens a plugin Tisty did not make: only then can one be the reason it fails.
pub(crate) fn community_waits(session: &Session) -> bool {
    let home = session.paths.plugins();
    community_on(session)
        && installed(&home)
            .iter()
            .any(|record| !record.is_official() && !is_turned_off(&home, &record.id))
}

fn read_zip(at: &Path) -> std::io::Result<Result<BTreeMap<String, Vec<u8>>, Refused>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(at)?
        .take(LIMITS.packed_bytes + 1)
        .read_to_end(&mut bytes)?;
    Ok(archive::contents(&bytes, LIMITS)
        .and_then(slashed)
        .map(unwrapped))
}

fn slashed(contents: BTreeMap<String, Vec<u8>>) -> Result<BTreeMap<String, Vec<u8>>, Refused> {
    let mut named = BTreeMap::new();
    for (path, bytes) in contents {
        if path.ends_with('\\') && bytes.is_empty() {
            continue;
        }
        let path = path.replace('\\', "/");
        if named.contains_key(&path) {
            return Err(Refused::SamePath(path));
        }
        named.insert(path, bytes);
    }
    Ok(named)
}

fn unwrapped(mut contents: BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    use tisty_plugin::package::MANIFEST;
    contents.retain(|path, _| {
        !path.starts_with("__MACOSX/") && path.rsplit('/').next() != Some(".DS_Store")
    });
    if contents.contains_key(MANIFEST) {
        return contents;
    }
    let Some(top) = contents
        .keys()
        .next()
        .and_then(|path| path.split_once('/'))
        .map(|(top, _)| format!("{top}/"))
    else {
        return contents;
    };
    if !contents.contains_key(&format!("{top}{MANIFEST}"))
        || !contents.keys().all(|path| path.starts_with(&top))
    {
        return contents;
    }
    contents
        .into_iter()
        .map(|(path, bytes)| (path[top.len()..].to_owned(), bytes))
        .collect()
}

fn looked_at(at: &Path, community: bool, cache: &Path) -> (Looked, Option<Judged>) {
    looked_trusting(at, community, cache, Keyring::at(cache).trust())
}

fn looked_trusting(
    at: &Path,
    community: bool,
    cache: &Path,
    trust: Trust<'_>,
) -> (Looked, Option<Judged>) {
    let mut judged = None;
    let looked = judging(at, community, cache, trust, &mut judged);
    (looked, judged)
}

fn judging(
    at: &Path,
    community: bool,
    cache: &Path,
    trust: Trust<'_>,
    judged: &mut Option<Judged>,
) -> Looked {
    let folder = (!at.is_file()).then_some(at);
    let read = match folder {
        Some(folder) => read_folder(folder).map(|found| {
            let contents = found.ok_or(Refused::ArchiveTooBig("files"))?;
            weighed(&contents, LIMITS)?;
            Ok(contents)
        }),
        None => read_zip(at),
    };
    let contents = match read {
        Ok(Ok(contents)) => contents,
        Ok(Err(why)) => return refused(&why),
        Err(_) => return spoken("unreadable"),
    };
    let looking = LookingAt {
        seal: None,
        list: None,
        trust,
        expected: None,
        community,
        cache,
    };
    judged_from(contents, folder, &looking, judged)
}

pub struct LookingAt<'a> {
    pub seal: Option<&'a [u8]>,
    pub list: Option<&'a Sealed>,
    pub trust: Trust<'a>,
    pub expected: Option<(&'a str, &'a str)>,
    pub community: bool,
    pub cache: &'a Path,
}

fn card_of(admission: &Admission) -> Card {
    let manifest = admission.manifest();
    let official = admission.is_official();
    let ours = admission.came_with_tisty();
    let locales = admission.locales();
    let asked = |one: &Permission| asked(one, manifest, locales);
    Card {
        print: admission.print().to_owned(),
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.to_string(),
        description: manifest.description.clone(),
        author: manifest.author.name.clone(),
        account: official.then(|| OFFICIAL_ACCOUNT.to_owned()),
        provenance: provenance_name(admission.provenance()),
        official,
        required: admission.required().map(asked).collect(),
        optional: admission.optional().map(asked).collect(),
        withheld: admission.withheld().iter().map(asked).collect(),
        warned_required: warning(ours, admission.required()),
        linked: manifest.linked.clone(),
        documents: manifest.documents.iter().map(typed).collect(),
        locales: locales.clone(),
        replaces: None,
        own_links: manifest.speaks_next(),
    }
}

pub fn judged_from(
    contents: BTreeMap<String, Vec<u8>>,
    folder: Option<&Path>,
    at: &LookingAt<'_>,
    judged: &mut Option<Judged>,
) -> Looked {
    let source = folder.map_or_else(
        || Source::Held(contents.clone()),
        |folder| Source::Folder(folder.to_path_buf()),
    );
    let package = match Package::from_contents(contents) {
        Ok(package) => package,
        Err(why) => return refused(&why),
    };
    let judging = vouched(&package, at.seal, at.trust).and_then(|by| admit(&package, by));
    let admission = match judging {
        Ok(admission) => admission,
        Err(why) => return refused(&why),
    };
    let manifest = admission.manifest();
    if let Some((id, version)) = at.expected
        && (manifest.id != id
            || semver::Version::parse(version).ok().as_ref() != Some(&manifest.version))
    {
        return spoken("notThatOne");
    }
    if let Some(own) = crate::plugin_bridge::only_own(&manifest.linked) {
        return refused(&Refused::OwnFolder(own));
    }
    if !admission.is_official() && !at.community {
        return spoken("communityOff");
    }
    let backing = at.seal.zip(at.list).and_then(|(seal, keys)| {
        Some(Backing {
            keys: keys.clone(),
            seal: serde_json::from_slice(seal).ok()?,
        })
    });
    let found = Judged {
        admission,
        package,
        source,
        backing,
        replaces: None,
    };
    carded(found, at.cache, judged)
}

// What it shows is only what is new when it takes the place of one already here.
fn carded(mut found: Judged, cache: &Path, judged: &mut Option<Judged>) -> Looked {
    let id = &found.admission.manifest().id;
    let was = installed(cache).into_iter().find(|one| one.id == *id);
    let card = match &was {
        Some(was) => match updates::card(cache, was, &found.admission) {
            Ok(card) => card,
            Err(looked) => return looked,
        },
        None => card_of(&found.admission),
    };
    found.replaces = was.map(|one| one.print);
    *judged = Some(found);
    Looked::Card(Box::new(card))
}

fn judged_own(
    contents: BTreeMap<String, Vec<u8>>,
    prints: Prints<'_>,
    cache: &Path,
    judged: &mut Option<Judged>,
) -> Looked {
    let package = match Package::from_contents(contents.clone()) {
        Ok(package) => package,
        Err(why) => return refused(&why),
    };
    let admission = match carried(&package, prints) {
        Ok(admission) => admission,
        Err(why) => return refused(&why),
    };
    let found = Judged {
        admission,
        package,
        source: Source::Held(contents),
        backing: None,
        replaces: None,
    };
    carded(found, cache, judged)
}

/// One of Tisty's own, from the copy the installer carries: to install it again, or to answer what its new version asks.
#[tauri::command]
pub async fn plugin_look_own(
    id: String,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    looking: tauri::State<'_, Looking>,
) -> Answer<Looked> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    let resources = app
        .path()
        .resource_dir()
        .map_err(|_| Refusal::of("unreadable"))?;
    let cache = held(&session).paths.plugins();
    let turn = looking.turn();
    let (looked, judged) = elsewhere(move || {
        let mut judged = None;
        let looked = match copy_of(&resources, &id) {
            Some(contents) => judged_own(contents, backed_by(), &cache, &mut judged),
            None => spoken("unreadable"),
        };
        (looked, judged)
    })
    .await?;
    looking.hold(turn, judged);
    Ok(looked)
}

#[tauri::command]
pub async fn plugin_look(
    at: String,
    session: tauri::State<'_, Mutex<Session>>,
    looking: tauri::State<'_, Looking>,
) -> Answer<Looked> {
    if !Current.frames_held_apart() {
        return Ok(spoken("unsupported"));
    }
    if !COMMUNITY_PLUGINS {
        return Ok(spoken("communityOff"));
    }
    if !Current.frames_kept_off_the_network() {
        return Ok(spoken("communityNeedsNewerMac"));
    }
    let (community, cache) = {
        let now = held(&session);
        (community_on(&now), now.paths.plugins())
    };
    let at = PathBuf::from(at);
    let turn = looking.turn();
    let (looked, judged) = elsewhere(move || looked_at(&at, community, &cache)).await?;
    looking.hold(turn, judged);
    Ok(looked)
}

const UNBACKED: &str = "unbacked";

#[derive(Default, Deserialize)]
pub struct Marked {
    taken: Vec<String>,
    accepted: Vec<String>,
    within: BTreeMap<String, String>,
    #[serde(default)]
    unverified: bool,
}

fn grants_of(admission: &Admission, keys: &[String]) -> Answer<Vec<Grant>> {
    let offered: Vec<Grant> = admission.offered().iter().map(Grant::of).collect();
    keys.iter()
        .map(|key| {
            let one = offered.iter().find(|it| key_of(&it.id, &it.reach) == *key);
            one.cloned().ok_or_else(|| Refusal::of("notOffered"))
        })
        .collect()
}

fn narrow(grant: &mut Grant, picked: Option<&String>, state: &tisty_core::State) -> Answer<()> {
    let Some(kind) = chosen_as(&grant.id, &grant.reach) else {
        return Ok(());
    };
    let exists = |id: &str| match kind {
        "list" => id
            .parse()
            .is_ok_and(|id| state.lists.get(&id).is_some_and(|list| !list.archived)),
        _ => id.parse().is_ok_and(|id| {
            state
                .folders
                .get(&id)
                .is_some_and(|folder| !folder.archived)
        }),
    };
    match (picked, &grant.reach) {
        (Some(id), _) if exists(id) => grant.within = Some(id.clone()),
        (Some(_), _) => return Err(Refusal::of("scopeGone")),
        (None, Reach::Everything) => {}
        (None, _) => return Err(Refusal::of("scopeMissing")),
    }
    Ok(())
}

fn narrowed(
    record: &mut Installed,
    within: &BTreeMap<String, String>,
    state: &tisty_core::State,
) -> Answer<()> {
    record
        .granted
        .iter_mut()
        .try_for_each(|grant| narrow(grant, within.get(&key_of(&grant.id, &grant.reach)), state))
}

fn changed() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "the folder changed since it was looked at",
    )
}

// Each file is read again and held to the hash the dialog judged, so a folder changed since installs nothing.
fn copied(part: &Path, judged: &Judged) -> std::io::Result<()> {
    for (file, hash) in judged.package.files() {
        let bytes = match &judged.source {
            Source::Folder(folder) => std::fs::read(folder.join(file)).map_err(|why| {
                if why.kind() == std::io::ErrorKind::NotFound {
                    changed()
                } else {
                    why
                }
            })?,
            Source::Held(contents) => contents.get(file).cloned().ok_or_else(changed)?,
        };
        if tisty_plugin::package::sha256(&bytes) != *hash {
            return Err(changed());
        }
        let to = part.join(file);
        if let Some(up) = to.parent() {
            std::fs::create_dir_all(up)?;
        }
        std::fs::write(&to, bytes)?;
    }
    Ok(())
}

// A plugin starts with an empty store: a call still running when the one before was removed may have left one.
fn laid_down(
    private: &Path,
    cache: &Path,
    record: &Installed,
    judged: &Judged,
) -> std::io::Result<()> {
    crate::plugins::kept::own::forget(private, &record.id)?;
    tisty_core::api::programs::scripts::forget_all(cache, &record.id)?;
    crate::plugins::kept::sites::forget(private, &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::running::placed::forget(private, &record.id)?;
    crate::plugins::kept::settings::forget(private, &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::drafts::left_behind(private, &record.id);
    #[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
    crate::plugin_next::talks::forget(private, &record.id)?;
    written(cache, record, judged)?;
    // A yes to the one before, given while this one came in, is not this one's.
    #[cfg(tisty_flag = "plugin_api_next")]
    let _ = crate::plugins::kept::given_sites::forget(private, &record.id);
    Ok(())
}

fn taken_back(record: &Installed, judged: &Judged, keyring: &Keyring) -> bool {
    let held = keyring.held();
    let against = Against {
        roots: held.roots,
        keys: held.keys,
        prints: backed_by(),
    };
    !backs(record, &judged.package, judged.backing.as_ref(), &against)
}

fn written(cache: &Path, record: &Installed, judged: &Judged) -> std::io::Result<()> {
    let home = cache.join(PACKAGES);
    let part = home.join(format!("{}.part", record.id));
    let _ = std::fs::remove_dir_all(&part);
    if let Err(why) = copied(&part, judged) {
        let _ = std::fs::remove_dir_all(&part);
        return Err(why);
    }
    let at = home.join(&record.id);
    let _ = std::fs::remove_dir_all(&at);
    std::fs::rename(&part, &at)?;
    backing::keep(cache, &record.id, judged.backing.as_ref())?;
    let records = records_at(cache);
    std::fs::create_dir_all(&records)?;
    let said = serde_json::to_vec_pretty(record)?;
    given::beside(cache, record, || {
        in_one(&records.join(format!("{}.json", record.id)), &said)
    })
}

// A script that runs reads it meanwhile, and half of it would say that the plugin is gone.
fn in_one(at: &Path, said: &[u8]) -> std::io::Result<()> {
    tisty_core::store::write_atomic(at, said).map_err(std::io::Error::other)
}

/// Closing the dialog without installing lets go of what it judged.
#[tauri::command]
pub fn plugin_forget(looking: tauri::State<'_, Looking>) {
    looking.take();
}

#[tauri::command]
pub async fn plugin_install(
    print: String,
    marked: Marked,
    app: tauri::AppHandle,
    looking: tauri::State<'_, Looking>,
) -> Answer<String> {
    use tauri::Manager;
    let judged = looking
        .take()
        .filter(|kept| kept.admission.print() == print)
        .ok_or_else(|| Refusal::of("lookAgain"))?;
    let (private, cache, chosen) = {
        let session = app.state::<Mutex<Session>>();
        let now = held(&session);
        let cache = now.paths.plugins();
        let chosen = chosen_record(&judged, &marked, community_on(&now), &cache, &now.state);
        (now.paths.private(), cache, chosen)
    };
    let record = match chosen {
        Ok(record) => record,
        Err(refusal) => {
            looking.give_back(judged);
            return Err(refusal);
        }
    };
    if taken_back(&record, &judged, &Keyring::at(&cache)) {
        return Err(Refusal::of(match judged.backing {
            Some(_) => "sealRevoked",
            None => "sealTakenBack",
        }));
    }
    let id = record.id.clone();
    let unmarked = cache.clone();
    elsewhere(move || {
        let _alone = crate::plugins::running::bundled::alone();
        #[cfg(tisty_flag = "plugin_api_next")]
        crate::plugin_next::clock::forget(&app, &record.id)?;
        laid_down(&private, &cache, &record, &judged)
    })
    .await?
    .map_err(|why| {
        Refusal::of(if why.kind() == std::io::ErrorKind::InvalidData {
            "lookAgain"
        } else {
            "unwritable"
        })
    })?;
    let _ = crate::plugins::running::bundled::unmark_removed(&unmarked, &id);
    Ok(id)
}

/// The officials the person removed, offered back from the installer's own copy, with no network.
#[tauri::command(async)]
pub fn plugins_away(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Vec<crate::plugins::running::bundled::Away> {
    use tauri::Manager;
    let Ok(resources) = app.path().resource_dir() else {
        return Vec::new();
    };
    let (cache, tongue) = {
        let now = held(&session);
        (
            now.paths.plugins(),
            crate::native::lang(now.locale.as_deref()),
        )
    };
    crate::plugins::running::bundled::away(&resources, &cache, tongue)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PausedUpdate {
    id: String,
    version: String,
}

fn paused_update(paused: &Paused) -> PausedUpdate {
    PausedUpdate {
        id: paused.record.id.clone(),
        version: paused.record.version.clone(),
    }
}

/// The plugins closed until the person answers what their new version asks for.
#[tauri::command(async)]
pub fn plugins_paused(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Vec<PausedUpdate> {
    use tauri::Manager;
    let Ok(resources) = app.path().resource_dir() else {
        return Vec::new();
    };
    let cache = held(&session).paths.plugins();
    crate::plugins::running::bundled::paused(&resources, &cache)
        .iter()
        .map(paused_update)
        .collect()
}

// A refusal here leaves the judged package in place, so the dialog can fix its choice without looking again.
fn chosen_record(
    judged: &Judged,
    marked: &Marked,
    community: bool,
    cache: &Path,
    state: &tisty_core::State,
) -> Answer<Installed> {
    let admission = &judged.admission;
    if !admission.is_official() && !community {
        return Err(Refusal::of("communityOff"));
    }
    let mut record = install::choose_each(
        admission,
        &grants_of(admission, &marked.taken)?,
        &grants_of(admission, &marked.accepted)?,
        &installed(cache),
    )
    .map_err(|why| told(&why))?;
    if admission.provenance() == Provenance::Loose && !marked.unverified {
        return Err(Refusal::of("unverified"));
    }
    narrowed(&mut record, &marked.within, state)?;
    Ok(record)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    row: Row,
    paused: Option<PausedUpdate>,
    package: Option<crate::plugins::running::open::Opened>,
}

#[tauri::command(async)]
pub fn plugin_kept(
    id: String,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Kept> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    let (cache, community) = {
        let now = held(&session);
        (now.paths.plugins(), community_on(&now))
    };
    let record = record_of(&cache, &id)?;
    let launches = crate::plugins::running::launch::read(&cache);
    let health = crate::plugins::running::health::marks(&cache);
    let paused = app.path().resource_dir().ok().and_then(|resources| {
        crate::plugins::running::bundled::paused(&resources, &cache)
            .iter()
            .find(|one| one.record.id == id)
            .map(paused_update)
    });
    let backs = backs_at(&cache);
    let (record, backed) = judged_now(&cache, record, &backs, |_| paused.is_some())?;
    Ok(Kept {
        row: Row {
            name: name_of(&app, &session, &record),
            ..row_of(
                &cache,
                &record,
                community,
                &launches,
                &health,
                backed,
                &locales_of(&cache, &record),
            )
        },
        paused,
        package: crate::plugins::running::open::opened(&cache, &record, &backs),
    })
}

#[tauri::command(async)]
pub fn plugins_listed(
    app: tauri::AppHandle,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Listed> {
    let (cache, community, mermaid) = {
        let now = held(&session);
        let mermaid = now.config.plugins_mermaid.clone();
        (now.paths.plugins(), community_on(&now), mermaid)
    };
    let tongue = crate::native::lang(held(&session).locale.as_deref());
    let launches = crate::plugins::running::launch::read(&cache);
    let safe = launches.safe();
    let health = crate::plugins::running::health::marks(&cache);
    let backs = backs_at(&cache);
    let all = installed(&cache);
    let directory = super::directory::for_accounts(&cache, &all);
    let mut plugins: Vec<Row> = all
        .into_iter()
        .filter_map(|record| {
            let waits = |id: &str| waits_for_an_answer(&app, &cache, id);
            let (record, backed) = judged_now(&cache, record, &backs, waits).ok()?;
            Some(Row {
                name: name_of(&app, &session, &record),
                says: backed
                    .then(|| says_of(&cache, &record, directory.as_ref(), tongue))
                    .flatten(),
                ..row_of(
                    &cache,
                    &record,
                    community,
                    &launches,
                    &health,
                    backed,
                    &Locales::new(),
                )
            })
        })
        .collect();
    plugins.sort_by_cached_key(|row| row.name.to_lowercase());
    let safe = safe.map(|safe| SafeStart {
        all: safe.all,
        suspect: safe
            .suspect
            .as_ref()
            .and_then(|id| plugins.iter().find(|row| row.id == *id))
            .map(|row| row.name.clone()),
    });
    Ok(Listed {
        community,
        safe,
        mermaid,
        plugins,
    })
}

// Whether it is still what its record says. A doubted one is read again once whoever writes a plugin is done, and an
// official whose new version waits for an answer keeps a package this Tisty carries no print of: that is no doubt.
fn judged_now(
    cache: &Path,
    record: Installed,
    backs: Backs<'_>,
    waits: impl FnOnce(&str) -> bool,
) -> Answer<(Installed, bool)> {
    if as_said(cache, &record, backs) || waits(&record.id) {
        return Ok((record, true));
    }
    let _alone = crate::plugins::running::bundled::alone();
    let now = record_of(cache, &record.id)?;
    let backed = as_said(cache, &now, backs);
    Ok((now, backed))
}

pub(crate) fn name_of(
    app: &tauri::AppHandle,
    session: &Mutex<Session>,
    record: &Installed,
) -> String {
    use tauri::Manager;
    let (cache, tongue) = {
        let now = held(session);
        (
            now.paths.plugins(),
            crate::native::lang(now.locale.as_deref()),
        )
    };
    let resources = app.path().resource_dir().ok();
    crate::plugins::running::bundled::named(resources.as_deref(), &cache, record, tongue)
}

fn waits_for_an_answer(app: &tauri::AppHandle, cache: &Path, id: &str) -> bool {
    use tauri::Manager;
    app.path().resource_dir().is_ok_and(|resources| {
        crate::plugins::running::bundled::paused(&resources, cache)
            .iter()
            .any(|one| one.record.id == id)
    })
}

pub(crate) fn record_of(cache: &Path, id: &str) -> Answer<Installed> {
    if !tisty_plugin::manifest::id_well_formed(id) {
        return Err(Refusal::of("invalid"));
    }
    tisty_plugin::approved::record(cache, id).ok_or_else(|| Refusal::of("gone"))
}

// Taken away whole: its secrets and its store first, so one that cannot be emptied changes nothing, and its record
// before its package. The system may refuse to let go of a secret, so that goes before anything is lost.
pub(crate) fn removed(paths: &tisty_core::Paths, record: &Installed) -> std::io::Result<()> {
    let cache = &paths.plugins();
    crate::plugins::kept::secrets::forget(&paths.private(), &record.id)?;
    // Another plugin installed under its id would find what the person approved for this one.
    tisty_core::api::programs::scripts::forget_all(cache, &record.id)?;
    // Before the mark that it talked with an agent: one left behind would be asked about with nothing to tell it.
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::reviews::calls::go_with(paths, record)?;
    crate::plugins::kept::own::forget(&paths.private(), &record.id)?;
    crate::plugins::kept::sites::forget(&paths.private(), &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::running::placed::forget(&paths.private(), &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::reviews::left(paths, record)?;
    crate::plugins::kept::settings::forget(&paths.private(), &record.id)?;
    #[cfg(all(tisty_flag = "plugin_api_next", tisty_flag = "plugin_talks"))]
    crate::plugin_next::talks::forget(&paths.private(), &record.id)?;
    crate::plugin_trees::forget(&paths.private(), &record.id);
    crate::plugins::kept::folders::forget(&paths.private(), &record.id)?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::drawers::forget(&paths.private(), &record.id)?;
    crate::plugin_bridge::proposed::disown(&paths.private(), &record.id);
    crate::plugin_agents::resolve::disown(&record.id);
    crate::plugin_agents::write::disown(&record.id);
    crate::plugin_agents::hooks::disown(&record.id);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::history::left(paths, &record.id);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::aside::disown(&record.id);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_bridge::net::forget(&record.id);
    // An official the installer carries would come back at the next start unless its removal is kept.
    if tisty_plugin::reserved(&record.id) {
        crate::plugins::running::bundled::mark_removed(cache, &record.id)?;
    }
    std::fs::remove_file(records_at(cache).join(format!("{}.json", record.id)))?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::drafts::left_behind(&paths.private(), &record.id);
    let _ = given::forget(cache, &record.id);
    // One saved meanwhile, before the record was gone, would stay in the system with no one to let go of it.
    let _ = crate::plugins::kept::secrets::forget(&paths.private(), &record.id);
    // Installed again later, it starts without the mark that stopped it, paused it or turned it off.
    let _ = crate::plugins::running::health::unmarked(cache, &record.id);
    let _ = std::fs::remove_dir_all(cache.join(PACKAGES).join(&record.id));
    let _ = backing::keep(cache, &record.id, None);
    Ok(())
}

/// Or another package that comes later under the same name would draw what the person never gave it.
#[cfg(tisty_flag = "plugin_api_next")]
pub(super) fn mermaid_forgotten(session: &Mutex<Session>, id: &str) -> Answer<()> {
    if held(session).config.plugins_mermaid.as_deref() == Some(id) {
        held(session).keep(|config| config.plugins_mermaid = None)?;
    }
    Ok(())
}

fn switched(
    mut record: Installed,
    key: &str,
    on: bool,
    warning_read: bool,
    within: Option<&String>,
    state: &tisty_core::State,
) -> Answer<Installed> {
    if on {
        let grant = record
            .off()
            .into_iter()
            .find(|one| key_of(&one.id, &one.reach) == key)
            .cloned()
            .ok_or_else(|| Refusal::of("notOffered"))?;
        let mut record =
            tisty_plugin::update::allow(record, &grant, warning_read).map_err(|why| told(&why))?;
        if let Some(taken) = record.granted.last_mut() {
            narrow(taken, within, state)?;
        }
        return Ok(record);
    }
    let before = record.clone();
    record
        .granted
        .retain(|one| key_of(&one.id, &one.reach) != key);
    if record.granted.len() == before.granted.len() {
        return Err(Refusal::of("notOffered"));
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let record = crate::plugins::door::taken_back::widening_nothing(state, &before, record, &[]);
    Ok(record)
}

#[tauri::command(async)]
pub fn plugin_grant(
    id: String,
    permission: String,
    on: bool,
    warning_read: bool,
    within: Option<String>,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    use tauri::Manager;
    plugin_setup::main_or_its_own(&window, &id)?;
    let app = window.app_handle();
    let cache = held(&session).paths.plugins();
    let judged = record_of(&cache, &id)?;
    let judged = if on {
        let waits = |id: &str| waits_for_an_answer(app, &cache, id);
        match judged_now(&cache, judged, &backs_at(&cache), waits)? {
            (judged, true) => judged,
            (_, false) => return Err(Refusal::of(UNBACKED)),
        }
    } else {
        judged
    };
    let now = held(&session);
    let record = record_of(&cache, &id)?;
    if !record.is_as_judged(&judged) {
        return Err(Refusal::of("lookAgain"));
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let before = record.clone();
    let changed = switched(
        record,
        &permission,
        on,
        warning_read,
        within.as_ref(),
        &now.state,
    )?;
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugins::kept::synced::turned(&now, &before, &changed)
        .map_err(|_| Refusal::of("unwritable"))?;
    // What the person turns on or off holds for the very next call, not only once the plugins open again.
    #[cfg(tisty_flag = "plugin_api_next")]
    let after = changed.clone();
    let record = recorded(&cache, changed);
    #[cfg(tisty_flag = "plugin_api_next")]
    if record.is_err() {
        let _ = crate::plugins::kept::synced::turned(&now, &after, &before);
    }
    let record = record?;
    if record.standing(SERVED) != Standing::Ready
        && let Some(live) = app.try_state::<crate::plugins::running::frame::Live>()
    {
        live.close(&record.id);
    }
    #[cfg(tisty_flag = "plugin_api_next")]
    let changed = record.clone();
    app.state::<crate::plugins::kept::approved::Approved>()
        .renew(record);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::live::moved(app, tisty_plugin::watching::REACH, Some(&id));
    drop(now);
    #[cfg(tisty_flag = "plugin_api_next")]
    crate::plugin_next::history::heard(&session, &changed);
    plugin_setup::tell(app, window.label(), Changed::of(&id));
    Ok(())
}

// The window asks once the person said yes; what may be approved comes from the package on disk, never from the call.
#[tauri::command(async)]
pub fn plugin_linked_approve(
    id: String,
    patterns: Vec<String>,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<()> {
    // One stopped while the person was answering is given nothing.
    let judged = approved.record(&id).ok_or_else(|| Refusal::of("gone"))?;
    let now = held(&session);
    let paths = now.paths.clone();
    if !record_of(&paths.plugins(), &id)?.is_as_judged(&judged) {
        return Err(Refusal::of(UNBACKED));
    }
    approved.renew(approved_linked(&paths.plugins(), &id, &patterns)?);
    drop(now);
    crate::plugin_bridge::knocked(&paths.private(), &patterns);
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_linked_approved(
    id: String,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<crate::plugin_bridge::Approval>> {
    let cache = held(&session).paths.plugins();
    Ok(crate::plugin_bridge::linked_approved(&record_of(
        &cache, &id,
    )?))
}

#[tauri::command(async)]
pub fn plugin_folders_kept(
    id: String,
    method: Option<String>,
    path: Option<String>,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<Vec<crate::plugin_bridge::FolderKept>> {
    let (plugins, (private, shared)) = {
        let session = held(&session);
        (
            session.paths.plugins(),
            crate::plugin_bridge::folders_of(&session),
        )
    };
    let record = record_of(&plugins, &id)?;
    crate::plugin_bridge::folders_kept(
        (&private, shared.as_deref()),
        &record,
        method.as_deref(),
        path.as_deref(),
    )
    .map_err(|_| Refusal::of("invalid"))
}

/// Taken back from the next call on, whether the plugin is open or not.
#[tauri::command]
pub fn plugin_linked_withdraw(
    id: String,
    pattern: String,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<()> {
    plugin_setup::main_or_its_own(&window, &id)?;
    let now = held(&session);
    approved.renew(withdrawn_linked(&now.paths.plugins(), &id, &pattern)?);
    drop(now);
    plugin_setup::tell(&app, window.label(), Changed::taken(&id, &pattern));
    Ok(())
}

fn withdrawn_linked(cache: &Path, id: &str, pattern: &str) -> Answer<Installed> {
    let mut record = record_of(cache, id)?;
    record.withdraw_linked(pattern).map_err(|why| told(&why))?;
    recorded(cache, record)
}

fn approved_linked(cache: &Path, id: &str, patterns: &[String]) -> Answer<Installed> {
    let mut record = record_of(cache, id)?;
    let manifest = crate::plugins::running::open::approved_manifest(cache, &record)
        .ok_or_else(|| Refusal::of("gone"))?;
    record
        .approve_linked(&manifest.linked, patterns)
        .map_err(|why| told(&why))?;
    recorded(cache, record)
}

pub fn let_go_unserved(cache: &Path) {
    for mut record in installed(cache) {
        if record.let_go_unserved() {
            let _ = recorded(cache, record);
        }
    }
}

/// Before anything weighs or opens a plugin: what a Tisty without the next minor took out of its record.
pub fn given_again(cache: &Path) {
    for mut record in installed(cache) {
        if given::put_back(cache, &mut record) {
            let _ = recorded(cache, record);
        }
    }
}

pub(crate) fn recorded(cache: &Path, record: Installed) -> Answer<Installed> {
    let unwritable = || Refusal::of("unwritable");
    let said = serde_json::to_vec_pretty(&record).map_err(|_| unwritable())?;
    let at = records_at(cache).join(format!("{}.json", record.id));
    given::beside(cache, &record, || in_one(&at, &said)).map_err(|_| unwritable())?;
    Ok(record)
}

/// The lists and folders a permission can be narrowed to, by their names now and their ids for keeps.
#[tauri::command(async)]
pub fn plugin_places(session: tauri::State<'_, Mutex<Session>>) -> Answer<Places> {
    Ok(places_in(&held(&session)))
}

#[tauri::command(async)]
pub fn plugins_met(session: tauri::State<'_, Mutex<Session>>) -> Answer<()> {
    held(&session).keep(|config| config.plugins_met = Some(true))
}

#[tauri::command]
pub fn plugins_community(
    on: bool,
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session: tauri::State<'_, Mutex<Session>>,
    approved: tauri::State<'_, crate::plugins::kept::approved::Approved>,
) -> Answer<Vec<String>> {
    use tauri::Manager;
    let live = app.try_state::<crate::plugins::running::frame::Live>();
    let closed = community_turned(on, &session, &approved, live.as_deref())?;
    plugin_setup::tell(&app, window.label(), Changed::all());
    Ok(closed)
}

/// The person picks which of their plugins draws the mermaid fences, or none to leave them to Diagrams.
#[tauri::command(async)]
pub fn plugin_draws_mermaid(
    id: Option<String>,
    session: tauri::State<'_, Mutex<Session>>,
) -> Answer<()> {
    let cache = held(&session).paths.plugins();
    mermaid_chosen(&session, id, &backs_at(&cache))
}

fn mermaid_chosen(session: &Mutex<Session>, id: Option<String>, backs: Backs<'_>) -> Answer<()> {
    let cache = held(session).paths.plugins();
    let may = |id: &String| crate::plugins::running::open::may_draw_mermaid(&cache, id, backs);
    if !id.as_ref().is_none_or(may) {
        return Err(Refusal::of("gone"));
    }
    held(session).keep(|config| config.plugins_mermaid = id)
}

// Turned off, they stop now and not at the next start: what comes back names the ones whose frames the window drops.
fn community_turned(
    on: bool,
    session: &Mutex<Session>,
    approved: &crate::plugins::kept::approved::Approved,
    live: Option<&crate::plugins::running::frame::Live>,
) -> Answer<Vec<String>> {
    if on && !COMMUNITY_PLUGINS {
        return Err(Refusal::of("communityOff"));
    }
    if on && !Current.frames_kept_off_the_network() {
        return Err(Refusal::of("communityNeedsNewerMac"));
    }
    // Held throughout, so a list being opened meanwhile never brings one back.
    let mut now = held(session);
    now.keep(|config| config.plugins_community = Some(on))?;
    if on {
        return Ok(Vec::new());
    }
    let closed = approved.close_community();
    if let Some(live) = live {
        for id in &closed {
            live.close(id);
        }
    }
    Ok(closed)
}

#[cfg(test)]
#[path = "plugins_test.rs"]
pub(crate) mod tests;
