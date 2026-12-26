use std::collections::HashMap;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

use super::System;
use crate::CloudFolders;
use crate::contracts::clouds::cloud::{
    DRIVE, DROPBOX, FILEN, ICLOUD, ONEDRIVE, PCLOUD, PROTON, RESILIO, SYNC_COM, SYNCTHING, TRESORIT,
};
use crate::contracts::clouds::{here, mine, told_by};

const SYNC_ROOTS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager";

const ON_A_LETTER: [&str; 3] = [DRIVE, TRESORIT, FILEN];

// A network drive that is gone can hold its answer for a minute.
const ANSWERS_WITHIN: Duration = Duration::from_secs(2);

impl CloudFolders for System {
    fn ordered(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (DRIVE, "Google Drive"),
            (ONEDRIVE, "OneDrive"),
            (DROPBOX, "Dropbox"),
            (ICLOUD, "iCloud Drive"),
            (PROTON, "Proton Drive"),
            (TRESORIT, "Tresorit"),
            (FILEN, "Filen"),
            (PCLOUD, "pCloud"),
            (SYNC_COM, "Sync.com"),
            (SYNCTHING, "Syncthing"),
            (RESILIO, "Resilio Sync"),
        ]
    }

    fn found(&self, key: &str, home: &Path) -> Option<PathBuf> {
        folders_of(&[key], home, None).pop().flatten()
    }

    fn all_found(
        &self,
        home: &Path,
        around: Option<&Path>,
    ) -> Vec<(&'static str, &'static str, Option<PathBuf>)> {
        let ordered = self.ordered();
        let keys: Vec<_> = ordered.iter().map(|(key, _)| *key).collect();
        ordered
            .into_iter()
            .zip(folders_of(&keys, home, around))
            .map(|((key, named), at)| (key, named, at))
            .collect()
    }

    fn away(&self, at: &Path) -> bool {
        let said = at.as_os_str().to_string_lossy();
        said.starts_with("\\\\") || said.starts_with("//")
    }
}

fn folders_of(keys: &[&str], home: &Path, around: Option<&Path>) -> Vec<Option<PathBuf>> {
    let until = Instant::now() + ANSWERS_WITHIN;
    let (lettered, settled): (Vec<&str>, Vec<&str>) =
        keys.iter().partition(|key| ON_A_LETTER.contains(key));

    let google = google_is_here();
    let letters = if lettered.is_empty() {
        Vec::new()
    } else {
        letters_for(around)
    };
    let roots = letters
        .into_iter()
        .map(|letter| PathBuf::from(format!("{}:\\", letter as char)));
    let drives = asking(roots.map(|root| move || drive_at(root, google)));
    let folders = asking(settled.into_iter().map(|key| {
        let (key, home) = (key.to_string(), home.to_path_buf());
        move || settled_at(&key, &home).map(|at| (key, at))
    }));

    let mut drives = answered(&drives, until);
    drives.sort_by(|one, other| one.root.cmp(&other.root));
    let folders: HashMap<_, _> = answered(&folders, until).into_iter().flatten().collect();

    keys.iter()
        .map(|key| lettered_at(key, &drives).or_else(|| folders.get(*key).cloned()))
        .collect()
}

// A drive that is gone cannot slow down the question of who keeps a folder on another one.
pub(crate) fn letters_for(around: Option<&Path>) -> Vec<u8> {
    let every = b'C'..=b'Z';
    let Some(at) = around else {
        return every.collect();
    };
    match at.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => every
                .filter(|one| letter.eq_ignore_ascii_case(one))
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn asking<T, Ask>(asks: impl Iterator<Item = Ask>) -> Receiver<T>
where
    T: Send + 'static,
    Ask: FnOnce() -> T + Send + 'static,
{
    let (tell, heard) = mpsc::channel();
    for ask in asks {
        let tell = tell.clone();
        let _ = thread::Builder::new().spawn(move || {
            let _ = tell.send(ask());
        });
    }
    heard
}

fn answered<T>(heard: &Receiver<T>, until: Instant) -> Vec<T> {
    std::iter::from_fn(|| {
        heard
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .ok()
    })
    .collect()
}

pub(crate) struct Drive {
    root: PathBuf,
    share: Option<(String, String)>,
    google: Option<PathBuf>,
}

fn drive_at(root: PathBuf, google: bool) -> Drive {
    Drive {
        share: std::fs::canonicalize(&root)
            .ok()
            .and_then(|behind| shared_as(&behind)),
        google: google.then(|| mine(&root)).flatten(),
        root,
    }
}

fn google_is_here() -> bool {
    std::env::var_os("LOCALAPPDATA")
        .is_some_and(|local| PathBuf::from(local).join("Google").join("DriveFS").is_dir())
}

// A cloud that mounts a drive letter is told by the share the letter stands for.
pub(crate) fn lettered_at(key: &str, drives: &[Drive]) -> Option<PathBuf> {
    let shared = |is: fn(&str, &str) -> bool| {
        drives
            .iter()
            .find(|one| {
                one.share
                    .as_ref()
                    .is_some_and(|(server, share)| is(server, share))
            })
            .map(|one| one.root.clone())
    };
    match key {
        DRIVE => drives.iter().find_map(|one| one.google.clone()),
        TRESORIT => {
            shared(|server, _| server.to_ascii_lowercase().ends_with(".drive.tresorit.com"))
        }
        FILEN => shared(|server, share| {
            server.eq_ignore_ascii_case("Filen") && share.eq_ignore_ascii_case("Filen")
        }),
        _ => None,
    }
}

fn settled_at(key: &str, home: &Path) -> Option<PathBuf> {
    match key {
        ONEDRIVE => ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
            .iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .find(|at| at.is_dir()),
        DROPBOX => ["LOCALAPPDATA", "APPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|at| PathBuf::from(at).join("Dropbox").join("info.json"))
            .find_map(|at| told_by(&at)),
        ICLOUD => here(home.join("iCloudDrive")),
        PROTON => shallowest(synced_roots("ProtonDrive!")),
        PCLOUD => {
            let kept = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("pCloud")
                .join("data.db");
            here(drive_of(&stored_root(&kept)?)?)
        }
        SYNC_COM => shallowest(synced_roots("SyncCom!")),
        SYNCTHING => {
            let kept = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("Syncthing")
                .join("config.xml");
            only(syncthing_folders(
                &std::fs::read_to_string(kept).ok()?,
                home,
            ))
        }
        RESILIO => only(resilio_shares(&home.join("Resilio Sync"))),
        _ => None,
    }
}

fn synced_roots(starting: &str) -> Vec<PathBuf> {
    let Ok(all) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(SYNC_ROOTS, KEY_READ)
    else {
        return Vec::new();
    };
    all.enum_keys()
        .filter_map(Result::ok)
        .filter(|named| named.starts_with(starting))
        .filter_map(|named| {
            all.open_subkey_with_flags(format!(r"{named}\UserSyncRoots"), KEY_READ)
                .ok()
        })
        .flat_map(|users| {
            users
                .enum_values()
                .filter_map(Result::ok)
                .map(|(_, value)| value.to_string())
                .collect::<Vec<_>>()
        })
        .map(PathBuf::from)
        .filter(|at| at.is_dir())
        .collect()
}

// Other computers' backups sit deeper than the folder every machine shares.
pub(crate) fn shallowest(roots: Vec<PathBuf>) -> Option<PathBuf> {
    roots.into_iter().min_by_key(|at| at.components().count())
}

pub(crate) fn stored_root(kept: &Path) -> Option<String> {
    let opened = rusqlite::Connection::open_with_flags(
        kept,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    opened
        .query_row("SELECT value FROM setting WHERE id = 'fsroot'", [], |row| {
            row.get(0)
        })
        .ok()
}

// These keep several folders, each shared with whoever the person chose: with more than one, only the person knows which.
pub(crate) fn only(mut folders: Vec<PathBuf>) -> Option<PathBuf> {
    folders.retain(|at| at.is_dir());
    match folders.as_slice() {
        [_] => folders.pop(),
        _ => None,
    }
}

pub(crate) fn syncthing_folders(config: &str, home: &Path) -> Vec<PathBuf> {
    let Ok(read) = roxmltree::Document::parse(config) else {
        return Vec::new();
    };
    read.root_element()
        .children()
        .filter(|one| one.has_tag_name("folder"))
        .filter(|one| matches!(one.attribute("type"), None | Some("sendreceive")))
        .filter(|one| {
            !one.children()
                .any(|said| said.has_tag_name("paused") && said.text() == Some("true"))
        })
        // This computer is one of the devices, so a folder with no other goes nowhere.
        .filter(|one| {
            one.children()
                .filter(|said| said.has_tag_name("device"))
                .count()
                > 1
        })
        .filter_map(|one| one.attribute("path"))
        .filter(|at| !at.is_empty())
        .map(|at| match at.strip_prefix('~') {
            Some(rest) => home.join(rest.trim_start_matches(['\\', '/'])),
            None => PathBuf::from(at),
        })
        .collect()
}

// Resilio syncs each share, never the folder that holds them, so a file left beside them would stay here.
pub(crate) fn resilio_shares(root: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|one| one.path())
        .filter(|at| at.join(".sync").join("ID").is_file())
        .collect()
}

// Without a stored letter pCloud takes P:, but nothing tells its P: from another program's.
pub(crate) fn drive_of(stored: &str) -> Option<PathBuf> {
    let mut said = stored.chars();
    match (said.next(), said.next()) {
        (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => {
            Some(PathBuf::from(format!("{}:\\", letter.to_ascii_uppercase())))
        }
        _ => None,
    }
}

pub(crate) fn shared_as(at: &Path) -> Option<(String, String)> {
    match at.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => Some((
                server.to_string_lossy().into_owned(),
                share.to_string_lossy().into_owned(),
            )),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
#[path = "clouds_test.rs"]
mod tests;
