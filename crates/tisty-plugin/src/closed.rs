//! What of the person's computer stays shut, and why: where a program keeps passwords or keys is never read, and
//! what another program runs or obeys is only written by who may. The one list of each: no other file keeps one.

use std::path::Path;

use crate::targets::{Case, denied, folder_denied};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shut {
    /// Words that who writes for the person takes as orders, or a page whose scripts a browser follows. The names known
    /// are never all there are.
    Obeys,
    Runs,
    Keys,
}

const KEY_FILES: &[&str] = &[
    ".claude.json",
    ".envrc",
    "auth.json",
    ".credentials.json",
    "credentials.json",
    "credentials",
    "oauth_creds.json",
    "token.json",
    "authorized_keys",
    ".netrc",
    "_netrc",
    ".git-credentials",
    ".npmrc",
    ".yarnrc",
    ".yarnrc.yml",
    ".pypirc",
    ".wgetrc",
    ".curlrc",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    ".pgpass",
    "pgpass.conf",
    ".my.cnf",
    ".vault-token",
    "wallet.dat",
    "key3.db",
    "key4.db",
    "logins.json",
    "logins-backup.json",
    "signons.sqlite",
    "cookies.sqlite",
    "login data",
    "login data for account",
    "web data",
    "cookies",
];

// What builds a project or starts its services. A 1.0 plugin still links these, so `targets::DENIED` holds none of them.
const BUILD_FILES: &[&str] = &[
    "docker-compose.yml",
    "docker-compose.yaml",
    "docker-compose.override.yml",
    "docker-compose.override.yaml",
    "compose.yml",
    "compose.yaml",
    "compose.override.yml",
    "compose.override.yaml",
    "containerfile",
    ".gitlab-ci.yml",
    ".travis.yml",
    ".drone.yml",
    ".cirrus.yml",
    ".appveyor.yml",
    "appveyor.yml",
    "azure-pipelines.yml",
    "azure-pipelines.yaml",
    "bitbucket-pipelines.yml",
    "cloudbuild.yaml",
    "cloudbuild.yml",
    "jenkinsfile",
    "cmakelists.txt",
    "cmakepresets.json",
    "cmakeuserpresets.json",
    "meson.build",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pom.xml",
    "build.xml",
    "build.sbt",
    "build.rs",
    "cargo.toml",
    "pyproject.toml",
    "setup.cfg",
    "tox.ini",
    "composer.json",
    "taskfile.yml",
    "taskfile.yaml",
    "taskfile.dist.yml",
    "taskfile.dist.yaml",
];

const ORDERS: &[&str] = &[
    "agents.md",
    "agents.override.md",
    "agent.md",
    "claude.md",
    "claude.local.md",
    "gemini.md",
    "skill.md",
    "copilot-instructions.md",
    ".cursorrules",
    ".windsurfrules",
    ".clinerules",
];

const ORDER_ENDINGS: &[&str] = &[".mdc", ".instructions.md", ".prompt.md", ".agent.md"];

const WEB_PAGE_ENDINGS: &[&str] = &[
    "html", "htm", "xhtml", "xht", "mhtml", "mht", "shtml", "svg",
];

const KEY_ENDINGS: &[&str] = &[
    "kdbx",
    "kdb",
    "ppk",
    "pfx",
    "p12",
    "jks",
    "keystore",
    "keychain",
    "keychain-db",
    "agilekeychain",
    "opvault",
    "gpg",
    "pem",
    "der",
    "p8",
    "pk8",
    "key",
    "env",
];

// Under one of these, beneath a dot, a program takes any file as its orders, whatever its ending.
const ORDER_FOLDERS: &[&str] = &[
    "rules",
    "commands",
    "prompts",
    "agents",
    "skills",
    "instructions",
    "steering",
    "workflows",
];

const KEY_FOLDERS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".password-store",
    "gcloud",
    "keychains",
    "keyrings",
    "kwalletd",
    "1password",
    "bitwarden",
    "keepassxc",
    "lastpass",
    "dashlane",
    ".mozilla",
    "github cli",
    "rclone",
    ".terraform.d",
    "com.google.chrome",
    "com.brave.browser",
    "com.microsoft.edge",
    "org.chromium.chromium",
    "org.mozilla.firefox",
];

// Names that say nothing alone, one folder in another.
const KEY_PATHS: &[&[&str]] = &[
    &["google", "chrome"],
    &["google", "chrome beta"],
    &["google", "chrome dev"],
    &["google", "chrome sxs"],
    &["google", "chrome canary"],
    &[".config", "google-chrome-beta"],
    &[".config", "google-chrome-unstable"],
    &[".config", "gh"],
    &[".config", "github-copilot"],
    &["local", "github-copilot"],
    &[".config", "op"],
    &["snap", "chromium"],
    &["snap", "firefox"],
    &[".config", "google-chrome"],
    &[".config", "chromium"],
    &["chromium", "user data"],
    &["application support", "chromium"],
    &["microsoft", "edge"],
    &["application support", "microsoft edge"],
    &[".config", "microsoft-edge"],
    &["bravesoftware", "brave-browser"],
    &["mozilla", "firefox"],
    &["application support", "firefox"],
    &["firefox", "profiles"],
    &["opera software"],
    &["vivaldi", "user data"],
    &["microsoft", "credentials"],
    &["microsoft", "protect"],
    &["microsoft", "vault"],
    &["microsoft", "crypto"],
    &["library", "cookies"],
];

fn wide(name: &str) -> String {
    name.to_uppercase().to_lowercase()
}

// Windows takes `credentials::$DATA` for credentials.
fn itself(name: &str) -> &str {
    name.split_once(':').map_or(name, |(name, _)| name)
}

pub fn file(name: &str) -> Option<Shut> {
    let quiet = wide(itself(name));
    let ending = quiet.rsplit_once('.').map_or("", |(_, ending)| ending);
    let keys = KEY_FILES.contains(&quiet.as_str())
        || KEY_ENDINGS.contains(&ending)
        || (quiet.starts_with("id_") && !quiet.contains('.'))
        || variables(&quiet);
    match keys {
        true => Some(Shut::Keys),
        false if denied(name, Case::Folded) => Some(Shut::Runs),
        false => (orders(&quiet) || WEB_PAGE_ENDINGS.contains(&ending)).then_some(Shut::Obeys),
    }
}

// `.env`, and each copy of it for one place or another.
fn variables(quiet: &str) -> bool {
    let rest = quiet.strip_prefix(".env");
    rest.is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
}

fn orders(quiet: &str) -> bool {
    ORDERS.contains(&quiet) || ORDER_ENDINGS.iter().any(|one| quiet.ends_with(one))
}

// Those programs keep what they obey in a folder of their own, under a dot, by whatever name. One says there too which
// programs run with no question.
fn told_apart(folders: &[String], file: &str) -> Option<Shut> {
    if file.ends_with(".rules") && folders.iter().any(|one| one == "rules") {
        return Some(Shut::Runs);
    }
    let own = folders.iter().position(|one| one.starts_with('.'))?;
    let markdown = [".md", ".markdown"].iter().any(|one| file.ends_with(one));
    let ordering = (folders[own..].iter()).any(|one| ORDER_FOLDERS.contains(&one.as_str()));
    (markdown || ordering).then_some(Shut::Obeys)
}

pub fn folder(name: &str) -> Option<Shut> {
    match KEY_FOLDERS.contains(&wide(itself(name)).as_str()) {
        true => Some(Shut::Keys),
        false => folder_denied(name, Case::Folded).then_some(Shut::Runs),
    }
}

/// What a whole path is shut for, links followed by whoever asks. The last name is a folder's when `is_folder`.
pub fn path(at: &Path, is_folder: bool) -> Option<Shut> {
    let names: Vec<String> = at
        .components()
        .filter_map(|one| match one {
            std::path::Component::Normal(name) => Some(wide(&name.to_string_lossy())),
            _ => None,
        })
        .collect();
    let kept = KEY_PATHS.iter().any(|path| {
        names
            .windows(path.len())
            .any(|some| some.iter().zip(*path).all(|(one, other)| one == other))
    });
    if kept {
        return Some(Shut::Keys);
    }
    let folders = names.len() - usize::from(!is_folder && !names.is_empty());
    let above = names[..folders].iter().filter_map(|one| folder(one)).max();
    let own = names[folders..].iter().filter_map(|one| file(one)).max();
    let told = names[folders..]
        .iter()
        .find_map(|one| told_apart(&names[..folders], one));
    above.max(own).max(told)
}

/// What a file is shut for when a plugin of the next API writes it: what a project is built with runs too.
pub fn written(at: &Path) -> Option<Shut> {
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    let builds = BUILD_FILES.contains(&wide(itself(&name)).as_str());
    path(at, false).max(builds.then_some(Shut::Runs))
}

#[cfg(test)]
#[path = "closed_test.rs"]
mod tests;
