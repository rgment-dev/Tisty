use super::*;
use crate::targets::{DENIED, DENIED_ENDINGS, DENIED_FOLDERS};

fn at(path: &str, is_folder: bool) -> Option<Shut> {
    super::path(Path::new(path), is_folder)
}

#[test]
fn all_that_was_shut_before_still_is_for_one_reason_or_the_other() {
    for one in DENIED {
        assert!(file(one).is_some(), "{one}");
    }
    for one in DENIED_ENDINGS {
        assert!(file(&format!("a.{one}")).is_some(), "{one}");
    }
    for one in DENIED_FOLDERS {
        assert!(folder(one).is_some(), "{one}");
    }
}

#[test]
fn keys_are_told_from_what_runs() {
    for one in [
        "id_rsa",
        "ID_ED25519_SK",
        ".netrc",
        "Login Data",
        "mine.KDBX",
        ".npmrc",
        ".env",
        ".ENV.local",
        ".env-shared",
        "prod.env",
        ".envrc",
        "server.pem",
        "Server.KEY",
        "server.der",
        "AuthKey.p8",
        "server.pk8",
    ] {
        assert_eq!(file(one), Some(Shut::Keys), "{one}");
    }
    for one in ["config.toml", "settings.json", "run.sh", ".gitconfig"] {
        assert_eq!(file(one), Some(Shut::Runs), "{one}");
    }
    for one in [
        "notes.md",
        "id_card.png",
        "session.jsonl",
        "cookies.md",
        ".environment",
        "keys.csv",
    ] {
        assert_eq!(file(one), None, "{one}");
    }
}

#[test]
fn a_path_is_shut_by_any_folder_on_the_way() {
    assert_eq!(at("/home/me/.ssh/notes.md", false), Some(Shut::Keys));
    assert_eq!(at("/home/me/.ssh", true), Some(Shut::Keys));
    assert_eq!(
        at(
            "/home/me/AppData/Local/Google/Chrome/User Data/Default",
            true
        ),
        Some(Shut::Keys)
    );
    assert_eq!(
        at("/Users/me/Library/Keychains/login.db", false),
        Some(Shut::Keys)
    );
    assert_eq!(at("/home/me/code/.git/HEAD", false), Some(Shut::Runs));
    assert_eq!(at("/home/me/.git/.ssh/x", false), Some(Shut::Keys));
    for one in [
        "/home/me/.config/gh",
        "/home/me/.config/github-copilot",
        "/home/me/AppData/Local/github-copilot",
        "/home/me/AppData/Roaming/GitHub CLI",
        "/home/me/.config/rclone",
        "/home/me/AppData/Local/Google/Chrome SxS/User Data",
        "/home/me/.var/app/com.google.Chrome/config",
        "/home/me/snap/chromium/common",
    ] {
        assert_eq!(at(one, true), Some(Shut::Keys), "{one}");
    }
    assert_eq!(at("/home/me/.codex/sessions", true), None);
    assert_eq!(at("/home/me/Google/notes", true), None);
    assert_eq!(at("/", true), None);
    assert_eq!(at("/", false), None);
}

#[test]
fn a_stream_of_a_file_of_keys_is_as_shut_as_the_file() {
    for one in [
        "credentials::$DATA",
        "id_rsa:Zone.Identifier",
        "Login Data::$DATA",
    ] {
        assert_eq!(file(one), Some(Shut::Keys), "{one}");
    }
    assert_eq!(folder(".ssh::$INDEX_ALLOCATION"), Some(Shut::Keys));
    assert_eq!(file("notes.txt:Zone.Identifier"), None);
}

#[test]
fn a_web_page_is_obeyed_in_any_folder_unless_it_is_shut_for_more() {
    for one in [
        "/home/me/site/index.html",
        "/home/me/site/INDEX.HTM",
        "/home/me/site/a.xhtml",
        "/home/me/site/a.xht",
        "/home/me/site/a.mhtml",
        "/home/me/site/a.Mht",
        "/home/me/site/a.shtml",
        "/home/me/site/logo.SVG",
        "/home/me/.config/app/index.html",
    ] {
        assert_eq!(at(one, false), Some(Shut::Obeys), "{one}");
    }
    for one in ["html", "a.html.md", "ahtml", "a.htmlx"] {
        assert_eq!(file(one), None, "{one}");
    }
    assert_eq!(at("/home/me/site/index.html", true), None);
    assert_eq!(file(".env.html"), Some(Shut::Keys));
    assert_eq!(at("/home/me/.ssh/index.html", false), Some(Shut::Keys));
    assert_eq!(at("/home/me/.git/index.html", false), Some(Shut::Runs));
}

#[test]
fn what_is_obeyed_is_told_by_its_name_or_by_a_folder_under_a_dot() {
    for one in [
        "/home/me/code/AGENTS.md",
        "/home/me/code/AGENTS.override.md",
        "/home/me/notes/SKILL.md",
        "/home/me/notes/\u{17f}kill.md",
        "/home/me/notes/style.mdc",
        "/home/me/notes/rust.instructions.md",
        "/home/me/notes/ship.prompt.md",
        "/home/me/notes/judge.agent.md",
        "/home/me/code/.cursorrules",
        "/home/me/.claude/rules/mine/notes.md",
        "/home/me/.codex/prompts/ship.markdown",
        "/home/me/.gemini/commands/git/ship.toml",
        "/home/me/.codex/rules/notes.txt",
        "/home/me/.claude/skills/review/words.csv",
    ] {
        assert_eq!(at(one, false), Some(Shut::Obeys), "{one}");
    }
    for one in [
        "/home/me/notes/trip.md",
        "/home/me/.config/app/data.csv",
        "/home/me/notes/.trip.md",
        "/home/me/notes/commands/ship.toml",
        "/home/me/commands/.app/ship.toml",
    ] {
        assert_eq!(at(one, false), None, "{one}");
    }
    for one in [
        "/home/me/.codex/rules/default.rules",
        "/srv/codex/rules/mine/a.RULES",
    ] {
        assert_eq!(at(one, false), Some(Shut::Runs), "{one}");
    }
    assert_eq!(at("/home/me/notes/chess.rules", false), None);
    assert_eq!(at("/home/me/.claude/rules", true), None);
    assert_eq!(at("/home/me/.vscode/AGENTS.md", false), Some(Shut::Runs));
    assert_eq!(at("/home/me/.ssh/AGENTS.md", false), Some(Shut::Keys));
}

#[test]
fn what_builds_a_project_runs_only_for_who_writes_with_the_next_api() {
    for one in BUILD_FILES {
        let at = Path::new("/home/me/code").join(one.to_uppercase());
        assert_eq!(written(&at), Some(Shut::Runs), "{one}");
        assert_eq!(path(&at, false), None, "{one}");
        let linked = format!("{{home}}/code/app/{one}");
        assert!(crate::targets::parse(&linked).is_some(), "{one}");
    }
    for one in ["main.rs", "notes.toml", "my-compose.yml", "pom.xml.md"] {
        assert_eq!(written(&Path::new("/home/me/code").join(one)), None);
    }
    let keys = Path::new("/home/me/.ssh/Cargo.toml");
    assert_eq!(written(keys), Some(Shut::Keys));
    let page = Path::new("/home/me/site/index.html");
    assert_eq!(written(page), Some(Shut::Obeys));
}
