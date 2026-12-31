use super::testing::{
    MAC, Shut, barring, bases, letting, missing, open, refusal, shut_inside, shut_on_top, untouched,
};
use super::*;

const NOTES: &str = "{home}/Documents/notes/**";
const SKILLS: &str = "{home}/.claude/skills/**";

fn system(ask: Ask) -> Lacks {
    Lacks::system(ask)
}

#[test]
fn each_folder_with_a_yes_of_its_own_is_told_apart() {
    let home = Path::new("/Users/ana");
    let of = |at: &str| guarded(MAC, Some(home), Path::new(at));
    assert_eq!(
        of("/Users/ana/Documents/notes/a.md"),
        Some(home.join("Documents"))
    );
    assert_eq!(of("/Users/ana/Documents"), Some(home.join("Documents")));
    assert_eq!(
        of("/Users/ana/documents/a.md"),
        Some(home.join("Documents"))
    );
    assert_eq!(
        of("/Users/ana/Library/CloudStorage/Dropbox/a/b.md"),
        Some(home.join("Library").join("CloudStorage").join("Dropbox"))
    );
    assert_eq!(of("/Users/ana/Library/CloudStorage"), None);
    assert_eq!(of("/Users/ana/Documentos/a.md"), None);
    assert_eq!(of("/Users/ana/.claude/skills/a.md"), None);
    assert_eq!(
        of("/Volumes/Disk/a/b.md"),
        Some(Path::new("/Volumes").join("Disk"))
    );
    assert_eq!(of("/Volumes"), None);
}

#[test]
fn a_home_on_a_drive_is_still_the_home() {
    let home = Path::new("/Volumes/Work/ana");
    assert_eq!(
        guarded(MAC, Some(home), &home.join(".claude/a.md")),
        None,
        "its own folders bring up no question"
    );
    assert_eq!(
        guarded(MAC, Some(home), &home.join("Documents/a.md")),
        Some(home.join("Documents"))
    );
}

#[test]
fn a_folder_never_asked_for_is_told_without_a_look() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    assert_eq!(
        untouched(room.path()).lacking(Some(home), &home.join("Documents/a.md")),
        Some(system(Ask::Now))
    );
}

#[test]
fn once_asked_for_a_folder_is_told_as_it_stands_today() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    let at = home.join("Documents/a.md");

    barring(room.path()).knock(Some(home), [at.clone()]);

    assert_eq!(
        barring(room.path()).lacking(Some(home), &at),
        Some(system(Ask::Settings)),
        "a no is changed only in the system's settings"
    );
    assert_eq!(letting(room.path()).lacking(Some(home), &at), None);
    assert_eq!(
        letting(room.path()).lacking(Some(home), Path::new("/Volumes/Disk/a.md")),
        Some(system(Ask::Now)),
        "the yes to one folder is not a yes to another"
    );
}

#[test]
fn a_folder_that_is_not_there_brought_up_no_question() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    let at = home.join("Documents/a.md");

    missing(room.path()).knock(Some(home), [at.clone()]);

    assert_eq!(
        untouched(room.path()).lacking(Some(home), &at),
        Some(system(Ask::Now)),
        "once it is there it is still to be asked for"
    );
    assert_eq!(missing(room.path()).lacking(Some(home), &at), None);
}

#[test]
fn what_was_asked_on_another_computer_says_nothing_here() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    let asked = Asked {
        machine: "another".to_owned(),
        folders: BTreeSet::from([home.join("Documents")]),
    };
    std::fs::write(room.path().join(ASKED), serde_json::to_vec(&asked).unwrap()).unwrap();

    assert_eq!(
        untouched(room.path()).lacking(Some(home), &home.join("Documents/a.md")),
        Some(system(Ask::Now))
    );
}

#[test]
fn nothing_is_knocked_at_where_the_system_asks_nothing() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    letting(room.path()).knock(Some(home), [home.join(".claude/a.md")]);
    open().knock(Some(home), [home.join("Documents/a.md")]);
    assert!(!room.path().join(ASKED).exists());
}

#[test]
fn only_the_privacy_refusal_in_a_guarded_folder_sends_to_settings() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    let mac = letting(room.path());
    let said = |at: &str, why: Error| mac.refused(Some(home), &home.join(at), &why);

    assert_eq!(
        said("Documents/a.md", refusal(MAC.refuses_with)),
        Some(system(Ask::Settings))
    );
    assert_eq!(
        said("Documents/a.md", ErrorKind::PermissionDenied.into()),
        Some(system(Ask::Never)),
        "closed by its own permissions"
    );
    assert_eq!(
        said(".claude/a.md", ErrorKind::PermissionDenied.into()),
        Some(system(Ask::Never))
    );
    assert_eq!(said("Documents/a.md", ErrorKind::NotFound.into()), None);
}

#[test]
fn a_yes_to_every_cloud_knocks_at_each_one() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let clouds = home.join("Library").join("CloudStorage");
    std::fs::create_dir_all(clouds.join("Dropbox")).unwrap();
    std::fs::create_dir_all(clouds.join("OneDrive")).unwrap();
    let doors = letting(home);

    doors.knock(Some(home), [clouds.clone()]);

    assert_eq!(doors.unasked(Some(home), &clouds.join("Dropbox")), None);
    assert_eq!(doors.unasked(Some(home), &clouds.join("OneDrive")), None);
    assert!(doors.unasked(Some(home), &clouds.join("Box")).is_some());
}

#[test]
fn a_place_let_in_is_open_though_the_top_of_its_folder_cannot_be_listed() {
    let room = tempfile::tempdir().unwrap();
    let home = Path::new("/Users/ana");
    let doors = shut_on_top(room.path());
    let notes = home.join("Documents/notes");

    doors.knock(Some(home), [notes.clone()]);

    assert_eq!(doors.lacking(Some(home), &notes), None);
}

#[test]
fn the_person_is_shown_each_folder_once_and_how_it_stands() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let names = [NOTES, "{home}/Documents/else/**", SKILLS].map(str::to_owned);
    let folder = home.join("Documents").to_string_lossy().into_owned();
    let told = |doors: &Doors| bases(home, |bases| kept(&names, doors, bases));
    let one = |ask| {
        vec![FolderKept {
            folder: folder.clone(),
            ask,
        }]
    };

    assert_eq!(told(&letting(home)), one(Some(Ask::Now)));
    letting(home).knock(Some(home), [home.join("Documents/notes")]);
    assert_eq!(
        told(&letting(home)),
        one(None),
        "let in, it is told as well"
    );
    assert!(told(&barring(home)).contains(&one(Some(Ask::Settings))[0]));
}

#[test]
fn where_the_system_keeps_nothing_only_a_shut_folder_is_shown() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let skills = home.join(".claude").join("skills");
    std::fs::create_dir_all(&skills).unwrap();
    let names = [SKILLS.to_owned()];
    let told = || bases(home, |bases| kept(&names, &open(), bases));

    assert_eq!(told(), Vec::new());
    let _shut = Shut::at(&skills);
    assert_eq!(told().first().and_then(|one| one.ask), Some(Ask::Never));
}

#[test]
fn a_place_shut_by_its_own_permissions_does_not_shut_the_folder_it_is_in() {
    let room = tempfile::tempdir().unwrap();
    let home = room.path();
    let names = [NOTES, "{home}/Documents/shut/**"].map(str::to_owned);
    let doors = shut_inside(home);
    doors.knock(Some(home), [home.join("Documents/notes")]);

    let told = bases(home, |bases| kept(&names, &doors, bases));

    let said: Vec<_> = told
        .iter()
        .map(|one| (Path::new(&one.folder).to_owned(), one.ask))
        .collect();
    assert_eq!(
        said,
        [
            (home.join("Documents"), None),
            (home.join("Documents").join("shut"), Some(Ask::Never)),
        ]
    );
}
