use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tisty_core::config::COMMUNITY_PLUGINS;
use tisty_plugin::archive::{self, LIMITS, weighed};
use tisty_plugin::backing::Backing;
use tisty_plugin::bundled::{OFFICIAL_ACCOUNT, Prints, carried};
use tisty_plugin::documents::{DocumentType, Maker, Mode, Rewrite};
use tisty_plugin::locale::Locales;
use tisty_plugin::manifest::Permission;
use tisty_plugin::package::Package;
use tisty_plugin::permission::Class;
use tisty_plugin::sealed::Sealed;
use tisty_plugin::trust::{Trust, vouched};
use tisty_plugin::{Admission, Refusal as Refused, admit};

use crate::platform::{Current, PluginFrames};
use crate::plugins::kept::asked::{Asked, asked, class_name};
use crate::plugins::kept::community::community_on;
use crate::plugins::kept::record::installed;
use crate::plugins::kept::who::provenance_name;
use crate::plugins::running::bundled::{backed_by, copy_of};
use crate::plugins::running::keys::Keyring;
use crate::plugins::running::news;
use crate::plugins::running::refusals::code;
use crate::plugins::running::setup;
use crate::{Answer, Refusal, Session, elsewhere, held};

pub(crate) const MOST_FILES: usize = 2_000;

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

    pub(crate) fn give_back(&self, judged: Judged) {
        self.looks().judged = Some(judged);
    }
}

pub struct Judged {
    pub(crate) admission: Admission,
    pub(crate) package: Package,
    pub(crate) source: Source,
    pub(crate) backing: Option<Backing>,
    /// The print of the package it takes the place of.
    pub(crate) replaces: Option<String>,
}

// Where the judged files are taken from when installing: read again from the folder, or kept from the download.
pub enum Source {
    Folder(PathBuf),
    Held(BTreeMap<String, Vec<u8>>),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub(crate) class: &'static str,
    pub(crate) ids: Vec<String>,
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

pub(crate) fn typed(one: &DocumentType) -> Typed {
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

pub(crate) fn warning<'a>(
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

pub(crate) fn refused(refusal: &Refused) -> Looked {
    let (code, about) = code(refusal);
    Looked::Refused { code, about }
}

pub(crate) fn spoken(code: &'static str) -> Looked {
    Looked::Refused { code, about: None }
}

pub(crate) fn read_folder(root: &Path) -> std::io::Result<Option<BTreeMap<String, Vec<u8>>>> {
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

pub(crate) fn read_zip(at: &Path) -> std::io::Result<Result<BTreeMap<String, Vec<u8>>, Refused>> {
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

pub(crate) fn looked_at(at: &Path, community: bool, cache: &Path) -> (Looked, Option<Judged>) {
    looked_trusting(at, community, cache, Keyring::at(cache).trust())
}

pub(crate) fn looked_trusting(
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

pub(crate) fn card_of(admission: &Admission) -> Card {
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
    if let Some(own) = crate::plugins::kept::linked_approved::only_own(&manifest.linked) {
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
pub(crate) fn carded(mut found: Judged, cache: &Path, judged: &mut Option<Judged>) -> Looked {
    let id = &found.admission.manifest().id;
    let was = installed(cache).into_iter().find(|one| one.id == *id);
    let card = match &was {
        Some(was) => match news::card(cache, was, &found.admission) {
            Ok(card) => card,
            Err(looked) => return looked,
        },
        None => card_of(&found.admission),
    };
    found.replaces = was.map(|one| one.print);
    *judged = Some(found);
    Looked::Card(Box::new(card))
}

pub(crate) fn judged_own(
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
    setup::main_or_its_own(&window, &id)?;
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

/// Closing the dialog without installing lets go of what it judged.
#[tauri::command]
pub fn plugin_forget(looking: tauri::State<'_, Looking>) {
    looking.take();
}
