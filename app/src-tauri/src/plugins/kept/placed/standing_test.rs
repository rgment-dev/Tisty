use std::cell::Cell;

use tisty_plugin::calls::files::PlaceUse;

use super::*;
use crate::making_links::link;

const NO_LINUX: Linux<'static> = Linux {
    registered: &Vec::new,
    running: &Vec::new,
    inside: &|_| None,
};

fn none(_: &str) -> Option<PathBuf> {
    None
}

fn nothing_own(_: &Path) -> bool {
    false
}

fn ubuntu() -> Registered {
    Registered {
        name: "Ubuntu".to_owned(),
        uid: 1000,
        id: "{one}".to_owned(),
    }
}

fn placed(at: PathBuf) -> Placed {
    Placed {
        id: "notes".to_owned(),
        title: "Notes".to_owned(),
        kind: PlaceKind::Folder,
        uses: vec![PlaceUse::Read],
        real: settled(&at),
        at,
        suggested: None,
        distro: None,
        endings: Vec::new(),
    }
}

fn told(at: &str) -> Option<tisty_plugin::placed::Told> {
    Some(tisty_plugin::placed::Told {
        name: "notes".to_owned(),
        at: at.to_owned(),
        inside: false,
    })
}

fn here<'a>(home: &Path, env: &'a dyn Fn(&str) -> Option<PathBuf>) -> Here<'a> {
    Here::with(home.to_owned(), env, &nothing_own, NO_LINUX)
}

fn state(home: &Path, one: &Placed) -> PlaceState {
    here(home, &none).stands(one).state
}

#[test]
fn a_folder_that_was_not_there_counts_once_it_is() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join(".codex").join("skills");
    let one = placed(at.clone());
    assert_eq!(state(home.path(), &one), PlaceState::Missing);

    std::fs::create_dir_all(&at).unwrap();
    let stood = here(home.path(), &none).stands(&one);
    assert_eq!(stood.state, PlaceState::Ready);
    assert_eq!(stood.real, Some(at.canonicalize().unwrap()));

    std::fs::remove_dir(&at).unwrap();
    std::fs::write(&at, "a file now").unwrap();
    assert_eq!(state(home.path(), &one), PlaceState::Missing);
}

#[test]
fn one_that_came_as_a_link_elsewhere_opens_nothing() {
    let home = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let at = home.path().join("notes");
    let one = placed(at.clone());
    if !link(other.path(), &at) {
        return;
    }
    let stood = here(home.path(), &none).stands(&one);
    assert_eq!(stood, Stood::shut(PlaceState::Moved));
}

#[test]
fn one_that_was_a_link_when_it_was_chosen_is_read_where_it_led() {
    let home = tempfile::tempdir().unwrap();
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let at = home.path().join("notes");
    if !link(first.path(), &at) {
        return;
    }
    let one = placed(at.clone());
    let stood = here(home.path(), &none).stands(&one);
    assert_eq!(stood.real, Some(first.path().canonicalize().unwrap()));

    std::fs::remove_dir(&at)
        .or_else(|_| std::fs::remove_file(&at))
        .unwrap();
    if !link(second.path(), &at) {
        return;
    }
    assert_eq!(state(home.path(), &one), PlaceState::Moved);
}

#[test]
fn a_variable_that_changes_moves_it_and_it_is_still_read() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("notes");
    std::fs::create_dir(&at).unwrap();
    let one = Placed {
        suggested: told("{env:NOTES|{home}/notes}"),
        ..placed(at.clone())
    };
    let elsewhere = |_: &str| Some(home.path().join("other"));
    assert_eq!(state(home.path(), &one), PlaceState::Ready);
    let stood = here(home.path(), &elsewhere).stands(&one);
    assert_eq!(stood.state, PlaceState::Moved);
    assert_eq!(stood.real, Some(at.canonicalize().unwrap()));
}

#[test]
fn where_keys_or_tisty_itself_are_no_yes_reaches() {
    let home = tempfile::tempdir().unwrap();
    let mine = home.path().join("tisty");
    std::fs::create_dir_all(home.path().join(".ssh").join("notes")).unwrap();
    let own = |at: &Path| at.ends_with("tisty");
    let one = Here::with(home.path().to_owned(), &none, &own, NO_LINUX);
    let folder = PlaceKind::Folder;
    assert_eq!(one.reaches(&home.path().join(".ssh"), folder), None);
    assert_eq!(
        one.reaches(&home.path().join(".ssh").join("notes"), folder),
        None
    );
    assert_eq!(one.reaches(&mine, folder), None);
    assert_eq!(one.reaches(Path::new("notes"), folder), None);
    assert!(one.reaches(home.path(), folder).is_some());

    let way_in = home.path().join("way");
    if !link(&home.path().join(".ssh"), &way_in) {
        return;
    }
    assert_eq!(one.reaches(&way_in, folder), None);
}

#[test]
fn a_distribution_that_is_stopped_or_another_is_never_looked_in() {
    let home = tempfile::tempdir().unwrap();
    let looked = Cell::new(0);
    let inside = |_: &Registered| {
        looked.set(looked.get() + 1);
        Some(home.path().to_owned())
    };
    let one = Placed {
        distro: Some(Distro {
            name: "Ubuntu".to_owned(),
            id: "{one}".to_owned(),
        }),
        suggested: told("{home}").map(|told| tisty_plugin::placed::Told {
            inside: true,
            ..told
        }),
        ..placed(home.path().to_owned())
    };
    let asked = |registered: Vec<Registered>, running: Vec<String>, one: &Placed| {
        let (registered, running) = (|| registered.clone(), || running.clone());
        Here::with(
            home.path().to_owned(),
            &none,
            &nothing_own,
            Linux {
                registered: &registered,
                running: &running,
                inside: &inside,
            },
        )
        .stands(one)
    };
    let up = || vec!["Ubuntu".to_owned()];
    let shut = Stood::shut;
    assert_eq!(
        asked(vec![ubuntu()], vec![], &one),
        shut(PlaceState::Stopped)
    );
    assert_eq!(asked(vec![], vec![], &one), shut(PlaceState::Unset));
    let anew = Registered {
        id: "{two}".to_owned(),
        ..ubuntu()
    };
    assert_eq!(asked(vec![anew], up(), &one), shut(PlaceState::Unset));
    assert_eq!(looked.get(), 0);

    assert_eq!(asked(vec![ubuntu()], up(), &one).state, PlaceState::Ready);
    assert_eq!(looked.get(), 1);
}

#[test]
fn a_way_into_a_distribution_is_told_by_its_words_and_those_of_its_links() {
    let root = std::env::temp_dir();
    let link = |at: &Path| {
        let to = |one: &str| root.join(one);
        match at.strip_prefix(&root).ok()?.to_str()? {
            ".codex" => Some(PathBuf::from("dot").join("codex")),
            "dot" => Some(PathBuf::from("//wsl.localhost/Ubuntu/home/me")),
            "round" => Some(to("about")),
            "about" => Some(to("round")),
            _ => None,
        }
    };
    let into = |at: &str| leads_into(&root.join(at), &link);
    assert_eq!(into("notes"), None);
    assert_eq!(into("dot/notes").as_deref(), Some("ubuntu"));
    assert_eq!(into(".codex/skills").as_deref(), Some("ubuntu"));
    assert_eq!(into("round/x"), None);
    let said = |at: &str| leads_into(Path::new(at), &|_| None);
    assert_eq!(said(r"\\wsl$\Debian\home").as_deref(), Some("debian"));
    assert_eq!(said("//WSL.localhost/Debian").as_deref(), Some("debian"));
    let resolved = said(r"\\?\UNC\wsl.localhost\Ubuntu\home\me");
    assert_eq!(resolved.as_deref(), Some("ubuntu"));
}

#[test]
fn one_that_leads_into_a_distribution_nobody_tied_it_to_is_never_looked_at() {
    let home = tempfile::tempdir().unwrap();
    let at = PathBuf::from(r"\\wsl.localhost\Ubuntu\home\me");
    let one = Placed {
        real: at.clone(),
        at,
        ..placed(home.path().to_owned())
    };
    let stood = here(home.path(), &none).stands(&one);
    assert_eq!(stood, Stood::shut(PlaceState::Moved));
}

#[test]
fn a_path_is_shown_as_a_person_writes_it() {
    assert_eq!(shown(Path::new(r"\\?\C:\Users\me")), r"C:\Users\me");
    assert_eq!(
        shown(Path::new(r"\\?\UNC\wsl.localhost\Ubuntu\home")),
        r"\\wsl.localhost\Ubuntu\home"
    );
    assert_eq!(shown(Path::new("/home/me")), "/home/me");
}
