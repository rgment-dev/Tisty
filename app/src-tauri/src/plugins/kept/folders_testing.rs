use std::collections::BTreeMap;

use tisty_core::api::syncing::agents;
use tisty_core::model::{Folder, FolderId};
use tisty_core::{Paths, State};
use tisty_plugin::record::{Installed, RECORDS};
use tisty_plugin::trees;
use tisty_plugin::trust::Provenance;

use super::{Chosen, Given, choose, follow};
use crate::Answer;

pub const INSTALLED: [&str; 2] = ["recipes", "clients"];

pub struct Room {
    pub state: State,
    pub paths: Paths,
    _tmp: tempfile::TempDir,
}

pub fn grant(id: &str) -> tisty_plugin::record::Grant {
    tisty_plugin::record::Grant {
        id: id.to_owned(),
        required: false,
        reach: tisty_plugin::manifest::Reach::Everything,
        within: None,
    }
}

pub fn record(id: &str) -> Installed {
    Installed {
        id: id.to_owned(),
        name: format!("Name of {id}"),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Listed,
        sealed_by: None,
        declared: Vec::new(),
        granted: vec![grant(trees::PERMISSION)],
        guides: BTreeMap::new(),
        linked: Vec::new(),
        stated: tisty_plugin::runs::Stated::default(),
    }
}

pub fn room() -> Room {
    let tmp = tempfile::tempdir().unwrap();
    let room = Room {
        state: State::default(),
        paths: Paths::new(tmp.path().join("data"), tmp.path().join("config")),
        _tmp: tmp,
    };
    let records = room.paths.plugins().join(RECORDS);
    std::fs::create_dir_all(&records).unwrap();
    for id in INSTALLED {
        let at = records.join(format!("{id}.json"));
        std::fs::write(at, serde_json::to_vec(&record(id)).unwrap()).unwrap();
    }
    room
}

impl Room {
    pub fn folder(&mut self, name: &str, parent: Option<FolderId>) -> FolderId {
        let mut folder = Folder::new(FolderId::generate(), name, name);
        folder.parent = parent;
        let id = folder.id;
        self.state.folders.insert(id, folder);
        id
    }

    pub fn agents(&mut self) -> FolderId {
        let id = self.folder(agents::FOLDER, None);
        self.state.folders.get_mut(&id).unwrap().icon = Some(agents::ICON.to_owned());
        id
    }

    pub fn choose(&self, folder: FolderId, plugin: Option<&str>) -> Answer<()> {
        self.choose_among(&INSTALLED.map(record), folder, plugin)
    }

    pub fn choose_among(
        &self,
        offered: &[Installed],
        folder: FolderId,
        plugin: Option<&str>,
    ) -> Answer<()> {
        choose(
            &self.paths.private(),
            &self.state,
            offered,
            &folder.to_string(),
            plugin.map(str::to_owned),
        )
    }

    pub fn follow(&self, folder: FolderId) {
        follow(&self.paths.private(), &self.state, &folder.to_string()).unwrap();
    }

    pub fn shows(&self, folder: FolderId) -> Option<String> {
        let given = Given::read(&self.state, &self.paths.private(), &self.paths.plugins());
        given.over(folder).map(|(_, plugin)| plugin.to_owned())
    }

    pub fn nothing_said(&self) -> bool {
        Chosen::read(&self.paths.private()) == Chosen::default()
    }
}
