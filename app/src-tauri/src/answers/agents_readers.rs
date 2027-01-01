use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tisty_core::api::syncing::agents::{self, GLOBAL, Kind, Ledger};

use super::agents_chosen::{left_to_them, of_no_mirror, written_over};
use super::agents_ledger;
use super::agents_sync::{asked_to_write, gated, here, homes, joined_here, refused, round_now};
use crate::session::{Aside, Reads};
use crate::wiring::agents::{self as places, Homes};
use crate::wiring::skill_readers;
use crate::{Answer, Refusal, Session, held};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderSaid {
    pub id: String,
    pub named: String,
    pub folder: String,
    pub said: &'static str,
    pub clashes: Vec<String>,
}

pub(crate) fn readers_said(session: &impl Reads, homes: &Homes, here: &str) -> Vec<ReaderSaid> {
    let ledger = agents_ledger::open(session.paths(), here);
    if !ledger.consented() {
        return Vec::new();
    }
    let gate = gated(session, &ledger);
    let given = gate.admitted().iter().any(|one| {
        !agents::builtin(one.file()) && one.card().level == GLOBAL && one.card().kind == Kind::Skill
    });
    if !given {
        return Vec::new();
    }
    skill_readers::detected_dedicated(homes)
        .into_iter()
        .map(|(id, _, skills)| ReaderSaid {
            id: id.to_string(),
            named: skill_readers::reader_name(id).unwrap_or(id).to_string(),
            folder: skills.to_string_lossy().into_owned(),
            said: match ledger.reader_said(id) {
                None => "unasked",
                Some(true) => "yes",
                Some(false) => "notNow",
            },
            clashes: places::theirs_in(homes, &gate, &ledger, id),
        })
        .collect()
}

#[tauri::command]
pub fn agents_skill_readers(session: tauri::State<'_, Mutex<Session>>) -> Answer<Vec<ReaderSaid>> {
    let homes = homes()?;
    let seen = Aside::of(&held(&session));
    Ok(readers_said(&seen, &homes, &here()))
}

pub(crate) fn reader_let(
    session: &Session,
    homes: &Homes,
    here: &str,
    id: &str,
    yes: bool,
) -> Answer<Vec<ReaderSaid>> {
    let id = skill_readers::dedicated_id(id)
        .ok_or_else(|| Refusal::about("cannotWrite", id.to_string()))?;
    let mut ledger = agents_ledger::open(&session.paths, here);
    ledger.let_read(id, yes);
    ledger.keep(session.paths.data()).map_err(refused)?;
    if yes {
        round_now(session, homes, &mut ledger);
    }
    Ok(readers_said(session, homes, here))
}

#[tauri::command(async)]
pub fn agents_skill_reader_let(
    session: tauri::State<'_, Mutex<Session>>,
    id: String,
    yes: bool,
) -> Answer<Vec<ReaderSaid>> {
    let homes = homes()?;
    let mut session = held(&session);
    joined_here(&mut session)?;
    reader_let(&session, &homes, &here(), &id, yes)
}

fn files_in(folder: &Path) -> Option<Vec<PathBuf>> {
    let mut out = Vec::new();
    for one in std::fs::read_dir(folder).ok()?.flatten() {
        let kind = one.file_type().ok()?;
        if kind.is_symlink() {
            return None;
        }
        match kind.is_dir() {
            true => out.extend(files_in(&one.path())?),
            false => out.push(one.path()),
        }
    }
    Some(out)
}

/// The folder of a skill the assistant already had where one of Tisty's would go.
struct Theirs {
    folder: PathBuf,
    assistant: String,
    root: PathBuf,
}

fn theirs_at(
    session: &Session,
    homes: &Homes,
    ledger: &Ledger,
    at: &Path,
) -> Answer<Option<Theirs>> {
    let gate = gated(session, ledger);
    Ok(places::targets(homes, &gate, ledger)
        .into_iter()
        .filter(|one| agents::same_file(&one.target.at, at))
        .find_map(|one| {
            let card = one.target.pieces.first()?.card().clone();
            let (folder, _) =
                places::theirs_of(ledger, &card, &one.target.at, &one.target.assistant)?;
            Some(Theirs {
                folder,
                assistant: one.target.assistant,
                root: one.target.root,
            })
        }))
}

/// What writing Tisty's skill over that folder does: the files it writes, and the ones there it takes away.
struct Over {
    ours: Vec<agents::Target>,
    extra: Vec<agents::Target>,
}

fn over(session: &Session, homes: &Homes, ledger: &mut Ledger, theirs: &Theirs) -> Answer<Over> {
    ledger.keep_theirs(&theirs.folder, false);
    if !ledger.syncs(&theirs.assistant) {
        return Err(refused(agents::Refused::Off));
    }
    let gate = gated(session, ledger);
    let ours: Vec<agents::Target> = places::targets(homes, &gate, ledger)
        .into_iter()
        .map(|one| one.target)
        .filter(|target| target.at.starts_with(&theirs.folder))
        .collect();
    if ours.is_empty() || ours.iter().any(agents::Target::held) {
        return Err(refused(agents::Refused::Held));
    }
    let extra = files_in(&theirs.folder)
        .ok_or_else(|| refused(agents::Refused::Linked))?
        .into_iter()
        .filter(|file| !ours.iter().any(|one| agents::same_file(&one.at, file)))
        .map(|file| gate.target(ledger, theirs.root.clone(), file, &theirs.assistant))
        .collect();
    Ok(Over { ours, extra })
}

/// A file as it is, and as it would be left: none once it is taken away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Written {
    pub(crate) at: PathBuf,
    pub(crate) assistant: String,
    pub(crate) was: Option<Vec<u8>>,
    pub(crate) will: Option<Vec<u8>>,
}

/// What keeping the assistant's skill there, or writing Tisty's over it, would do; none where it has none of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TheirsForeseen {
    pub(crate) folder: PathBuf,
    pub(crate) assistant: String,
    pub(crate) files: Vec<Written>,
    /// The documents behind what would be written.
    pub(crate) docs: BTreeSet<String>,
}

pub(crate) fn theirs_foreseen(
    session: &Session,
    homes: &Homes,
    here: &str,
    at: &Path,
    keep: bool,
) -> Answer<Option<TheirsForeseen>> {
    let mut ledger = agents_ledger::open(&session.paths, here);
    let Some(theirs) = theirs_at(session, homes, &ledger, at)? else {
        return Ok(None);
    };
    let mut files = Vec::new();
    let mut docs = BTreeSet::new();
    if !keep {
        let Over { ours, extra } = over(session, homes, &mut ledger, &theirs)?;
        let on_disk = |at: &Path| match std::fs::read(at) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(Refusal::about("cannotWrite", why.to_string())),
        };
        for target in &ours {
            docs.extend(target.files().map(str::to_owned));
            files.push(Written {
                was: on_disk(&target.at)?,
                will: Some(agents::wanted(target).map_err(|(_, why)| refused(why))?),
                at: target.at.clone(),
                assistant: target.assistant.clone(),
            });
        }
        for target in extra {
            files.push(Written {
                was: on_disk(&target.at)?,
                will: None,
                at: target.at,
                assistant: target.assistant,
            });
        }
    }
    Ok(Some(TheirsForeseen {
        folder: theirs.folder,
        assistant: theirs.assistant,
        files,
        docs,
    }))
}

pub(crate) fn theirs_chosen(
    session: &Session,
    homes: &Homes,
    here: &str,
    at: &Path,
    keep: bool,
) -> Answer<()> {
    if !keep {
        asked_to_write(session)?;
    }
    let data = session.paths.data();
    let mut ledger = agents_ledger::open(&session.paths, here);
    let theirs = theirs_at(session, homes, &ledger, at)?
        .ok_or_else(|| Refusal::about("cannotWrite", at.to_string_lossy().into_owned()))?;
    if keep {
        ledger.keep_theirs(&theirs.folder, true);
        if ledger.went_over() {
            left_to_them(session, &theirs.folder)?;
        }
        return ledger.keep(data).map_err(refused);
    }
    let Over { ours, extra } = over(session, homes, &mut ledger, &theirs)?;
    if ledger.went_over() {
        written_over(session, &theirs.folder, &ours)?;
        ledger.keep(data).map_err(refused)?;
    } else {
        for target in &ours {
            agents::overwrite(data, &mut ledger, target).map_err(refused)?;
        }
    }
    for target in extra {
        let target = of_no_mirror(&session.paths, target);
        agents::removed(data, &mut ledger, &target).map_err(refused)?;
    }
    round_now(session, homes, &mut ledger);
    Ok(())
}
