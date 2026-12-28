use super::*;
use tisty_core::event::{Event, FolderAdd, Name};

fn with_agents() -> (State, ulid::Ulid) {
    let mut state = State::default();
    let root = ulid::Ulid::generate();
    state.apply(&Event::new(
        tisty_core::DeviceId("dev_desk".into()),
        jiff::Timestamp::from_millisecond(1).unwrap(),
        Op::FolderAdd {
            id: root,
            d: FolderAdd {
                name: tisty_core::agents::FOLDER.into(),
                order: "a0".into(),
                parent: None,
                icon: Some(tisty_core::agents::ICON.into()),
                color: None,
                computer: None,
            },
        },
    ));
    (state, root)
}

#[test]
fn the_window_says_agents_stays_instead_of_seeming_to_rename_it() {
    let (state, root) = with_agents();
    let renamed = Op::FolderRename {
        id: root,
        d: Name {
            name: "Notes".into(),
        },
    };
    assert_eq!(
        stays_hooked(&state, &[renamed]).unwrap_err().code,
        "agentsRootStays"
    );
    let named_again = Op::FolderRename {
        id: root,
        d: Name {
            name: tisty_core::agents::FOLDER.into(),
        },
    };
    assert!(stays_hooked(&state, &[named_again]).is_ok());
}

fn diagrams_made(session: &mut Session, keeps_it: bool) -> tisty_core::model::FolderId {
    let folder = ulid::Ulid::generate();
    session
        .commit(Op::FolderAdd {
            id: folder,
            d: FolderAdd {
                name: "Diagramas".into(),
                order: "a0".into(),
                parent: None,
                icon: Some("shapes".into()),
                color: Some("purple".into()),
                computer: None,
            },
        })
        .unwrap();
    let doc = ulid::Ulid::generate();
    session
        .commit(Op::DocAdd {
            id: doc,
            d: tisty_core::event::DocAdd {
                file: doc.to_string(),
                order: "a0".into(),
                folder: Some(folder),
                ..Default::default()
            },
        })
        .unwrap();
    if !keeps_it {
        session
            .commit(Op::DocMove {
                id: doc,
                d: tisty_core::event::Filed {
                    folder: Some(None),
                    page_of: None,
                    order: None,
                },
            })
            .unwrap();
    }
    folder
}

fn windowed(keeps_it: bool) -> (tempfile::TempDir, tauri::App<tauri::test::MockRuntime>) {
    use tauri::Manager;
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let mut session = Session::at(paths).unwrap();
    diagrams_made(&mut session, keeps_it);
    let app = tauri::test::mock_app();
    app.manage(Mutex::new(session));
    (tmp, app)
}

#[test]
fn a_plugin_is_offered_the_diagrams_folder_only_while_it_holds_something() {
    use tauri::Manager;
    for keeps_it in [false, true] {
        let (_tmp, app) = windowed(keeps_it);

        let places = crate::answers::plugins::plugin_places(app.state()).unwrap();

        let told = serde_json::to_string(&places).unwrap();
        assert_eq!(told.contains("Diagramas"), keeps_it, "{told}");
    }
}

#[test]
fn renaming_or_shelving_the_diagrams_folder_keeps_it_without_a_look() {
    use tauri::Manager;
    for how in ["renamed", "put away"] {
        let (_tmp, app) = windowed(true);
        let folder = *held(&app.state::<Mutex<Session>>())
            .state
            .folders
            .keys()
            .next()
            .unwrap();

        match how {
            "renamed" => folder_rename(app.state(), folder.to_string(), "Bocetos".into()).unwrap(),
            _ => folder_away(app.state(), folder.to_string(), true).unwrap(),
        }

        let state = app.state::<Mutex<Session>>();
        let session = held(&state);
        let paths = session.paths.clone();
        let read = State::replay(&tisty_core::store::read_all(paths.store()).unwrap());
        let kept = &read.folders[&folder];
        assert_eq!((&kept.icon, &kept.color), (&None, &None), "{how}");
    }
}
